"""The files of the models as other tools name them: the same weights, found under the names of the engine or refused."""

import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import torch
from safetensors.torch import save_file

from runner.models import enlargers, naming, rife, rrdbnet
from runner.registry import families, family
from runner.tests import model_files

RULE = {
    'prefixes': ['model.', 'other.'],
    'renames': [['block{}.sub{}.', 'blocks.{}.{}.'], ['block{}.', 'blocks.{}.last.']],
}


class RuleTests(unittest.TestCase):
    def test_a_prefix_leaves_and_the_first_beginning_that_fits_is_replaced(self):
        for prefix in ('model.', 'other.', ''):
            names = ('block12.sub3.weight', 'block4.weight', 'block.weight', 'first.block2.x')
            names = [prefix + name for name in names]
            self.assertEqual(
                list(naming.table(RULE, names).values()),
                ['blocks.12.3.weight', 'blocks.4.last.weight', 'block.weight', 'first.block2.x'],
            )
        # One prefix is taken off, the first a name begins by; what has it not keeps its name.
        self.assertEqual(list(naming.table(RULE, ['other.a', 'model.b', 'c']).values()), ['other.a', 'b', 'c'])

    def test_two_names_of_one_weight_refuse_the_file(self):
        rule = {'renames': [['block{}.last.', 'blocks.{}.'], ['block{}.', 'blocks.{}.']]}
        with self.assertRaisesRegex(ValueError, 'block1.last.x and block1.x'):
            naming.table(rule, ['block1.last.x', 'block1.x'])

    def test_what_a_header_says_of_its_layers_follows_their_names(self):
        note = json.dumps({'version': 1, 'layers': {'model.block0.sub1': {'format': 'mxfp8'}, 'model.gone': {}}})
        held = {'model.block0.sub1.weight': 1, '__metadata__': {'_quantization_metadata': note, 'by': 'x'}}
        found = naming.renamed(RULE, held)
        self.assertEqual(list(found), ['blocks.0.1.weight', '__metadata__'])
        self.assertEqual(found['__metadata__']['by'], 'x')
        said = json.loads(found['__metadata__']['_quantization_metadata'])
        self.assertEqual(said, {'version': 1, 'layers': {'blocks.0.1': {'format': 'mxfp8'}, 'model.gone': {}}})
        # What is named as the engine reads it is given back as it is, and so is a file without a rule.
        for rule, kept in ((RULE, {'blocks.0.1.weight': 1}), (None, held), ({}, held)):
            self.assertIs(naming.renamed(rule, kept), kept)
        for damaged in ('not json', '[]', '{}', '{"layers": 3}'):
            held['__metadata__']['_quantization_metadata'] = damaged
            self.assertEqual(naming.renamed(RULE, held)['__metadata__']['_quantization_metadata'], damaged)

    def test_the_rules_of_the_manifests_are_whole(self):
        found = 0
        for name, manifest in families().items():
            for role, spec in manifest['components'].items():
                rule = spec.get('naming')
                if rule is None:
                    continue
                found += 1
                with self.subTest(name + '.' + role):
                    self.assertLessEqual(set(rule), {'inside', 'prefixes', 'renames'})
                    for theirs, ours in rule.get('renames', ()):
                        self.assertLessEqual(ours.count('{}'), theirs.count('{}'))
                        # What a rule gives is not taken by another: applied to its own result, it changes nothing.
                        given = ours.replace('{}', '7') + 'weight'
                        self.assertEqual(naming.table(rule, [given]), {given: given})
        self.assertGreater(found, 5)


class PublicFilesTests(unittest.TestCase):
    def test_each_public_file_is_taken_as_what_it_is_and_as_nothing_else(self):
        # (The server gives these very answers of the same headers: rangement/essais.rs.)
        verdicts = model_files.verdicts()
        self.assertEqual(sorted(verdicts), sorted(path.stem for path in model_files.FOLDER.glob('*.json')))
        library = importlib.util.find_spec('spandrel')
        for name, taken in verdicts.items():
            if library is None and enlargers.known(model_files.header(name)):
                continue  # (An upscaler spandrel builds: read where the library is.)
            with self.subTest(name):
                found = [where for where in model_files.CHECKS if model_files.refusal(where, name) is None]
                self.assertEqual(found, taken)

    def test_a_file_the_engine_cannot_read_is_refused_with_the_real_reason(self):
        for where, name, reason in (
            ('krea2.model', 'krea2_mxfp8', 'en MXFP8, un format que ce modèle ne lit pas'),
            ('ltx25.model', 'ltx25_unsloth_int8', 'Il manque à ce fichier les couches qui relient le texte'),
            ('ltx25.textEncoder', 'ltx25_te', 'ne dit pas quel modèle il contient'),
            ('rife.interpolator', 'rife_425_lite', 'version de RIFE qu’Axolithe ne sait pas calculer'),
            ('realesrgan_image.upscaler', 'swin2sr', 'ni un autre agrandisseur'),
        ):
            self.assertIn(reason, model_files.refusal(where, name))


# The layers of an upscaler outside its blocks, as ESRGAN then its second version named them.
OLD = dict(conv_first='0', conv_body='1.sub.2', conv_up1='3', conv_up2='6', conv_hr='8', conv_last='10')
OLDER = dict(conv_body='trunk_conv', conv_up1='upconv1', conv_up2='upconv2', conv_hr='HRconv')


class FileTests(unittest.TestCase):
    """Files as they are on the disk, their weights small and drawn at random."""

    def setUp(self):
        torch.manual_seed(3)
        temporary = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)
        rules = patch.object(naming, '_rules', {})
        rules.start()
        self.addCleanup(rules.stop)

    def named(self, pipeline, role, path):
        naming.declare(family(pipeline), {role: str(path)})
        return str(path)

    def test_an_upscaler_with_the_names_of_the_first_esrgan_makes_the_same_picture(self):
        model = rrdbnet.RRDBNet(4, features=8, blocks=2, growth=4).eval()
        weights = model.state_dict()
        first, second = {}, {}
        for name, value in weights.items():
            layer, _, kind = name.rpartition('.')
            parts = layer.split('.')
            if parts[0] == 'body':
                first[f'model.1.sub.{parts[1]}.RDB{parts[2][3:]}.{parts[3]}.0.{kind}'] = value
                second[f'RRDB_trunk.{parts[1]}.RDB{parts[2][3:]}.{parts[3]}.{kind}'] = value
                continue
            first[f'model.{OLD[layer]}.{kind}'] = value
            second[f'{OLDER.get(layer, layer)}.{kind}'] = value
        image = torch.rand(1, 3, 12, 20)
        expected = rrdbnet.upscale(model, image)
        files = dict(old=first, older=second, ours=weights, inside={'params_ema': dict(first)})
        for title, held in files.items():
            with self.subTest(title):
                path = self.folder / (title + '.pth')
                torch.save(held, str(path))
                loaded = rrdbnet.load(self.named('realesrgan_image', 'upscaler', path))
                self.assertTrue(torch.equal(rrdbnet.upscale(loaded, image), expected))
        # One layer less, one more, or of another size: refused, whatever the names.
        lost = {name: value for name, value in first.items() if not name.startswith('model.6.')}
        wide = first | {'model.8.weight': torch.zeros(8, 9, 3, 3)}
        more = first | {'model.12.weight': image}
        for held, reason in ((lost, 'conv_up2.weight is missing'), (more, 'tensor: model.12'), (wide, 'size: conv_hr')):
            path = self.folder / 'wrong.pth'
            torch.save(held, str(path))
            with self.assertRaisesRegex(ValueError, reason):
                rrdbnet.load(self.named('realesrgan_image', 'upscaler', path))

    def test_a_pickled_file_that_asks_for_a_program_is_refused_and_runs_nothing(self):
        import os

        ran = self.folder / 'ran'

        class Trap:
            def __reduce__(self):
                return os.mkdir, (str(ran),)

        path = self.folder / 'trap.pth'
        torch.save({'conv_first.weight': Trap()}, str(path))
        with self.assertRaisesRegex(ValueError, 'autre chose que des poids'):
            rrdbnet.load(str(path))
        self.assertFalse(ran.exists())
        path.write_bytes(b'<!doctype html>')
        with self.assertRaisesRegex(ValueError, 'Not a Real-ESRGAN'):
            rrdbnet.load(str(path))

    def test_an_interpolator_whose_blocks_are_numbered_without_a_dot_makes_the_same_frame(self):
        model = rife.IFNet(4).eval()
        path = self.folder / 'rife.safetensors'
        theirs = {'module.' + name.replace('blocks.', 'block', 1): value for name, value in model.state_dict().items()}
        save_file(theirs, path)
        frames = torch.rand(1, 3, 32, 64), torch.rand(1, 3, 32, 64)
        with self.assertRaisesRegex(ValueError, 'Not a RIFE'):
            rife.load(path)
        loaded = rife.load(self.named('rife', 'interpolator', path))
        self.assertTrue(torch.equal(rife.between(loaded, *frames, 0.5), rife.between(model, *frames, 0.5)))

    def test_every_reader_of_a_declared_file_gives_the_names_of_the_engine(self):
        from runner.models import headers, precision, residency

        path = self.folder / 'krea.safetensors'
        weights = {'first.weight': torch.ones(2, 3), 'first.bias': torch.ones(2)}
        save_file({'model.diffusion_model.' + name: value for name, value in weights.items()}, path)
        ours = ['first.bias', 'first.weight']
        with residency.open_store(str(path), resident=False) as store:
            self.assertEqual(sorted(store.keys()), ['model.diffusion_model.' + name for name in ours])
        # Read under other names since: what was kept of the file is not given back under the first.
        before = residency.Residency._stamp(str(path))
        self.named('krea2', 'model', path)
        self.assertNotEqual(residency.Residency._stamp(str(path)), before)
        for resident in (False, True):
            opened = patch.object(residency, 'RESERVE', 0)
            with opened, residency.open_store(str(path), resident=resident, pin=False) as store:
                self.assertEqual(sorted(store.keys()), ours)
                self.assertEqual(store.get_tensor('first.weight').tolist(), [[1, 1, 1], [1, 1, 1]])
                self.assertEqual(store.measure('first.weight'), (24, 2))
        self.assertEqual(sorted(headers.header(str(path))), ours)
        self.assertEqual(sorted(precision.read_file(str(path))), ours)
        self.assertEqual(sum(end - start for start, end in residency.weight_ranges(str(path), ['first.weight'])), 32)
        # A file chosen for a component without a rule keeps its own names.
        self.named('krea2', 'vae', path)
        self.assertIn('model.diffusion_model.first.bias', headers.header(str(path)))

    def test_a_format_that_is_not_read_is_refused_before_anything_is_loaded(self):
        from runner.models import precision

        path = self.folder / 'model.safetensors'
        weight, scale = torch.zeros(2, 2, dtype=torch.float8_e4m3fn), torch.ones(1)
        said = json.dumps({'layers': {'model.diffusion_model.blocks.0': {'format': 'mxfp8'}}})
        held = {'model.diffusion_model.blocks.0.weight': weight, 'model.diffusion_model.blocks.0.weight_scale': scale}
        save_file(held, path, metadata={'_quantization_metadata': said})
        with self.assertRaisesRegex(ValueError, r'MXFP8.*couche blocks\.0\)'):
            precision.check(self.named('krea2', 'model', path))
        note = torch.frombuffer(bytearray(b'{"format": "nvfp4"}'), dtype=torch.uint8)
        save_file(held | {'model.diffusion_model.blocks.0.comfy_quant': note}, path)
        with self.assertRaisesRegex(ValueError, 'NVFP4'):
            precision.check(str(path))
        note = torch.frombuffer(bytearray(b'{"format": "float8_e4m3fn"}'), dtype=torch.uint8)
        save_file(held | {'model.diffusion_model.blocks.0.comfy_quant': note}, path)
        for _ in range(2):
            precision.check(str(path))


class PreflightTests(unittest.TestCase):
    def test_the_check_before_a_creation_reads_the_files_by_the_rule_of_their_family(self):
        from types import SimpleNamespace

        from runner import engine
        from runner.models import headers

        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
            path = Path(folder) / 'krea.safetensors'
            save_file({'diffusion_model.first.weight': torch.ones(2, 3)}, path)
            seen = []
            module = SimpleNamespace(preflight=lambda job, config: seen.extend(headers.header(path)))
            job = dict(pipeline='krea2', mediaType='image', components={'model': str(path)}, loras=[], references=[])
            with (
                patch.object(naming, '_rules', {}),
                patch.object(engine, 'validate_job'),
                patch.object(engine, 'validate_config'),
                patch.object(engine, 'capabilities', return_value={'krea2': {'ready': True}}),
                patch.object(engine.hardware, 'confirm'),
                patch.object(engine, 'pipeline', return_value=module),
            ):
                engine._preflight(job, {})
            self.assertEqual(seen, ['first.weight'])


if __name__ == '__main__':
    unittest.main()
