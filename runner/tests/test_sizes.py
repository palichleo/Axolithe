"""The models whose sizes are read from the file: the same picture as the public code they come from, for each
construction, and a refusal for one that is not known.

The numbers expected were given by ComfyUI 0.46.2 (its own SeedVR2 and RIFE, on the processor, in 32 bits) for the
same weights and the same input, made by `fixed`: nothing is drawn at random, so nothing depends on the machine."""

import unittest

import torch

from runner.models import rife, seedvr2
from runner.tests import model_files


def fixed(shape, seed):
    count = torch.Size(shape).numel()
    values = torch.frac(torch.sin(torch.arange(count, dtype=torch.float64) * 12.9898 + seed) * 43758.5453)
    return values.float().reshape(shape)


def filled(model, value):
    """The model, each of its weights given by `value(its name, itself, what fixed gives it)`."""
    weights = model.state_dict()
    # (Counted among the names of the public model, which keeps the turns of each block of SeedVR2.)
    turns = [f'blocks.{i}.attn.rope.rope.freqs' for i in range(4)] if isinstance(model, seedvr2.SeedVR2) else []
    for index, name in enumerate(sorted([*weights, *turns])):
        if name in weights:
            weights[name] = value(name, weights[name], fixed(weights[name].shape, index))
    model.load_state_dict(weights)
    return model.eval()


def sizes(header, **changed):
    """A header with the shapes of `changed` (None: the tensor left out), dots written « __ »."""
    names = {name.replace('__', '.'): shape for name, shape in changed.items()}
    kept = {name: entry for name, entry in header.items() if names.get(name, True) is not None}
    return kept | {name: dict(dtype='F16', shape=shape) for name, shape in names.items() if shape is not None}


class SeedVR2SizesTests(unittest.TestCase):
    def test_the_3b_gives_what_its_public_code_gives(self):
        def value(name, held, given):
            if held.ndim >= 2:
                return given * (3 / held[0].numel()) ** 0.5
            return given * 0.5 + 1 if any(word in name for word in ('scale', 'gate', 'norm')) else given

        model = filled(seedvr2.SeedVR2(dim=128, layers=4, inner=512, shared=2), value)
        shapes = (16, 12, 18), (17, 12, 18), (58, 5120)
        latent, condition, text = (fixed(shape, seed) * 3 for seed, shape in enumerate(shapes, 1))
        given = torch.cat([latent, condition]).permute(1, 2, 0)[None]
        with torch.inference_mode():
            found = model(given, text, torch.tensor(700.0))[0].permute(2, 0, 1)
        got = [found[0, 0, 0], found[3, 5, 7], found[9, 11, 17], found[15, 2, 9], found.std(), found.mean()]
        for one, expected in zip(got, (-0.4, -0.6566, 0.0645, 3.8069, 3.079, 0.2368)):
            self.assertAlmostEqual(float(one), expected, delta=2e-3)

    def test_the_sizes_and_the_construction_are_read_from_the_file(self):
        small, large = model_files.header('seedvr2_3b'), model_files.header('seedvr2_7b_sharp')
        self.assertEqual(seedvr2.layout(small), dict(dim=2560, layers=32, inner=6912, shared=10))
        self.assertEqual(seedvr2.layout(large), dict(dim=3072, layers=36, inner=12288, shared=None))

    def test_a_construction_between_the_two_is_refused(self):
        small, large = model_files.header('seedvr2_3b'), model_files.header('seedvr2_7b_sharp')
        for held in (
            # Without its last norm, with the turns of the 7B, or a 7B with a gate: each fits a network of ours in part.
            sizes(small, vid_out_norm__weight=None),
            sizes(small, blocks__0__attn__rope__rope__freqs=[10]),
            sizes(large, blocks__0__mlp__vid__proj_in_gate__weight=[12288, 3072]),
        ):
            with self.assertRaisesRegex(ValueError, 'version de SeedVR2 qu’Axolithe ne sait pas calculer'):
                seedvr2.layout(held)
        with self.assertRaisesRegex(ValueError, 'vid_out_ada.out_scale is missing'):
            seedvr2.layout(sizes(small, vid_out_ada__out_scale=None))
        with self.assertRaisesRegex(ValueError, 'tensor size: txt_in.bias'):
            seedvr2.layout(sizes(large, txt_in__bias=[2560]))
        with self.assertRaisesRegex(ValueError, 'tensor: more.weight'):
            seedvr2.layout(sizes(large, more__weight=[1]))
        with self.assertRaisesRegex(ValueError, 'pas un modèle SeedVR2'):
            seedvr2.layout(model_files.header('span'))


class RifeSizesTests(unittest.TestCase):
    def test_each_width_gives_what_the_public_code_gives(self):
        def value(name, held, given):
            if held.ndim == 4 and held.shape[0] > 1:
                return given * (1 / held[0].numel()) ** 0.5
            return given * 0.5 + 0.5 if 'beta' in name else given * 0.1

        first, second = (fixed((1, 3, 64, 128), seed) * 0.5 + 0.5 for seed in (7, 8))
        for widths, expected in (
            ((192, 128, 96, 64, 32), (0.4966, 0.5559, 0.8151, 0.5226, 0.1402)),
            ((384, 256, 192, 128, 64), (0.4974, 0.4372, 0.7048, 0.2952, 0.1377)),
        ):
            with self.subTest(widths):
                model = filled(rife.IFNet(4, widths), value)
                self.assertEqual(rife.layout(model.state_dict()), (4, widths))
                found = rife.between(model, first, second, 0.25)[0]
                got = [found[0, 0, 0], found[1, 30, 60], found[2, 63, 127], found[0, 10, 100], found.std()]
                for one, wanted in zip(got, expected):
                    self.assertAlmostEqual(float(one), wanted, delta=2e-3)


if __name__ == '__main__':
    unittest.main()
