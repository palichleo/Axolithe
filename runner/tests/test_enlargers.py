"""The upscalers read through spandrel: recognised, strict, tried once, and tiled as ours are. The weights are made
here: a Compact whose layers are zero gives the picture back, enlarged; one drawn at random gives noise."""

import importlib.util
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import torch
from safetensors.torch import save_file

from runner.models import enlargers, naming, precision, rrdbnet
from runner.pipelines import realesrgan
from runner.registry import family
from runner.tests import model_files

HAVE = importlib.util.find_spec('spandrel') is not None


class TilesTests(unittest.TestCase):
    def test_the_tiles_asked_come_first_then_smaller_ones(self):
        self.assertEqual(realesrgan._tiles(512, False), [512, 256, 128])
        self.assertEqual(realesrgan._tiles(0, False), [0, 512, 256, 128])
        self.assertEqual(realesrgan._tiles(200, False), [200, 128])
        self.assertEqual(realesrgan._tiles(256, True), [0, 512, 256, 128])


@unittest.skipUnless(HAVE, 'spandrel is not installed')
class EnlargerTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)
        for name in ('_rules', '_TRIED'):
            module = naming if name == '_rules' else enlargers
            held = patch.object(module, name, type(getattr(module, name))())
            held.start()
            self.addCleanup(held.stop)

    def compact(self, fill=0.0, scale=2, channels=3):
        """A Compact (SRVGG) network of 8 features and 2 layers."""
        torch.manual_seed(5)
        layers = {0: (channels, 8), 2: (8, 8), 4: (8, 8), 6: (8, channels * scale**2)}
        weights = {}
        for index, (given, made) in layers.items():
            weights[f'body.{index}.weight'] = torch.randn(made, given, 3, 3) * fill
            weights[f'body.{index}.bias'] = torch.randn(made) * fill
        return weights | {f'body.{index}.weight': torch.full((8,), 0.2) for index in (1, 3, 5)}

    def saved(self, weights, name='one.pth'):
        path = self.folder / name
        torch.save(weights, str(path)) if name.endswith('.pth') else save_file(weights, str(path))
        naming.declare(family('realesrgan_image'), {'upscaler': str(path)})
        return str(path)

    def test_the_networks_the_application_reads_are_those_of_the_library(self):
        held = json.loads(enlargers.NETWORKS.read_text(encoding='utf-8'))['upscalers']
        self.assertEqual(held, enlargers.conditions())
        self.assertEqual(list(held), list(enlargers.conditions()))

    def test_a_compact_is_loaded_from_each_kind_of_file_and_enlarges(self):
        image = torch.rand(1, 3, 40, 56)
        expected = image.repeat_interleave(2, 2).repeat_interleave(2, 3)
        prefixed = {'module.' + name: value for name, value in self.compact().items()}
        for held, name in (
            (self.compact(), 'one.pth'),
            ({'params_ema': self.compact()}, 'two.pth'),
            ({'state_dict': prefixed}, 'three.pth'),
            (self.compact(), 'four.safetensors'),
        ):
            with self.subTest(name):
                path = self.saved(held, name)
                self.assertEqual(rrdbnet.scale_of(path), 2)
                model = rrdbnet.load(path)
                self.assertFalse(isinstance(model, rrdbnet.RRDBNet))
                for tile in (0, 32):
                    found = rrdbnet.upscale(model, image, tile=tile)
                    self.assertTrue(torch.allclose(found, expected, atol=1e-6), tile)

    def test_a_model_that_does_not_give_the_picture_back_is_refused(self):
        with self.assertRaisesRegex(ValueError, 'ne rend pas l’image qu’on lui donne'):
            rrdbnet.load(self.saved(self.compact(fill=1.0)))
        # A plain colour, and numbers that are none.
        for value in (0.5, float('nan')):
            blank = lambda given, value=value: torch.full((1, 3, 128, 128), value)  # noqa: E731
            blank.parameters = lambda: iter([torch.zeros(1)])
            with self.assertRaisesRegex(ValueError, 'ne rend pas'):
                enlargers.faithful(blank)

    def test_a_file_is_tried_once_as_long_as_it_does_not_change(self):
        path = self.saved(self.compact())
        with patch.object(enlargers, 'faithful') as tried:
            rrdbnet.load(path)
            rrdbnet.load(path)
            self.assertEqual(tried.call_count, 1)
            self.saved(self.compact(scale=4))
            self.assertEqual(rrdbnet.load(path).scale, 4)
            self.assertEqual(tried.call_count, 2)

    def test_a_weight_that_has_no_place_refuses_the_file(self):
        whole = self.compact()
        lost = {name: value for name, value in whole.items() if name != 'body.2.bias'}
        for held in (lost, whole | {'more.weight': torch.zeros(1)}, whole | {'body.2.weight': torch.zeros(8, 9, 3, 3)}):
            with self.assertRaisesRegex(ValueError, 'ne vont pas tous avec'):
                rrdbnet.load(self.saved(held))
        with self.assertRaisesRegex(ValueError, 'ni un autre agrandisseur'):
            rrdbnet.load(self.saved({'a.weight': torch.zeros(1)}))
        with self.assertRaisesRegex(ValueError, 'image en couleurs'):
            rrdbnet.load(self.saved(self.compact(channels=1)))

    def test_what_16_bits_cannot_hold_is_computed_again_in_32(self):
        model = rrdbnet.load(self.saved(self.compact()))
        with torch.no_grad():
            model.network.body[4].bias.fill_(60)
            model.network.body[6].weight[:, :, 1, 1] = 1000
        image = torch.zeros(1, 3, 8, 8)
        seen = []

        def made():
            dtype = next(model.parameters()).dtype
            seen.append(dtype)
            return rrdbnet.upscale(model, image.to(dtype))

        model.to(torch.float16)
        self.assertEqual(float(precision.in_half(model, made).max()), 1)
        self.assertEqual(seen, [torch.float16, torch.float32])

    def test_a_picture_is_enlarged_by_the_pipeline(self):
        import numpy as np
        from PIL import Image

        from runner.engine import generate

        path, source = self.saved(self.compact()), self.folder / 'source.png'
        Image.fromarray(np.random.default_rng(1).integers(0, 255, (40, 60, 3), dtype=np.uint8)).save(source)
        job = dict(
            schemaVersion=1, id='job', pipeline='realesrgan_image', mediaType='image', workflowId='wf',
            workflowDigest='a' * 64, parameters={'tile': 32}, components={'upscaler': path}, loras=[],
            references=[dict(input='source', role='source_image', path=str(source))],
        )  # fmt: skip
        made = generate(job, dict(cacheRoot=str(self.folder), outputRoot=str(self.folder / 'out')), lambda **_: None)
        self.assertEqual((made['outputs'][0]['width'], made['outputs'][0]['height']), (120, 80))
        said = made['metadata']['backend'], made['metadata']['architecture']
        self.assertEqual(said, ('spandrel', 'RealESRGAN Compact'))


if __name__ == '__main__':
    unittest.main()
