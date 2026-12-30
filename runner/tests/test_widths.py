"""Models written with 4, 6 and 8 bits a weight, and read back by the engine: at each width and mixed."""

import json
import tempfile
import unittest
from pathlib import Path

import torch
from safetensors.torch import load_file, save_file

from runner import convert, split, widths
from runner.models import pool as weights
from runner.models.precision import LEVELS, ROWS, STEPS, Notes, check
from runner.models.residency import open_store
from runner.tests.test_precision import processor

COLUMNS, HEIGHT = 512, 256
LAYERS = [f'blocks.{at}.fc' for at in range(3)]


class Files(unittest.TestCase):
    def setUp(self):
        torch.manual_seed(11)
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.source = self.path('original.safetensors')
        scale = torch.rand(HEIGHT, 1)
        self.plain = {layer: torch.randn(HEIGHT, COLUMNS) * scale for layer in LAYERS}
        held = {layer + '.weight': value.contiguous() for layer, value in self.plain.items()}
        save_file(held | {'out.bias': torch.randn(HEIGHT)}, self.source)

    def path(self, name):
        return str(Path(self.folder.name) / name)

    def made(self, name='made.safetensors', **how):
        target = self.path(name)
        convert.convert(self.source, target, device='cpu', report=lambda _line: None, **how)
        return target

    def answers(self, target, layer, given):
        """What the engine's own layer gives from the file at `target`."""
        store = open_store(target)
        self.addCleanup(store.close)
        pool = weights.WeightPool({'model': store})
        with torch.device('meta'):
            model = torch.nn.Sequential(torch.nn.Linear(COLUMNS, HEIGHT, bias=False))
        with processor(pool):
            return weights.load_streamed(model, {'0.weight': ('model', layer + '.weight', None)}, pool)[0](given)

    def expected(self, layer, bits, given):
        """The same, from the tensors of the rounding, given straight to comfy-kitchen's kernel."""
        import comfy_kitchen

        held = widths.Nearest().encode(layer, self.plain[layer], bits)
        if bits == 8:
            return comfy_kitchen.int8_linear(
                given, held['.weight'], held[widths.SCALE], None, given.dtype, True, widths.GROUP
            )
        return comfy_kitchen.w4a8_int8_linear(
            given,
            held['.weight'],
            held[STEPS],
            held[ROWS],
            codebook=held.get(LEVELS),
            convrot_groupsize=widths.GROUP,
            out_dtype=given.dtype,
        )

    def check_layers(self, target, chosen):
        check(target)
        given = torch.randn(3, COLUMNS).to(torch.bfloat16)
        store = open_store(target)
        self.addCleanup(store.close)
        notes = Notes(store)
        for layer, bits in chosen.items():
            with self.subTest(layer=layer, bits=bits):
                got = self.answers(target, layer, given)
                self.assertTrue(torch.equal(got, self.expected(layer, bits, given)))
                reference = given.float() @ self.plain[layer].t()
                off = float((got.float() - reference).norm() / reference.norm())
                self.assertLess(off, {4: 0.12, 6: 0.04, 8: 0.02}[bits])
                held = widths.Nearest().encode(layer, self.plain[layer], bits)
                back = notes.plain(layer + '.weight', 'cpu', torch.float32)
                self.assertTrue(torch.allclose(back, widths.decode(held, bits), atol=1e-4))


class Widths(Files):
    def test_each_width_and_a_mix_of_them(self):
        for bits in ({layer: 4 for layer in LAYERS}, {layer: 6 for layer in LAYERS}, dict(zip(LAYERS, (4, 6, 8)))):
            with self.subTest(bits=bits):
                target = self.made(f'{"".join(map(str, bits.values()))}.safetensors', bits=bits)
                self.check_layers(target, bits)
                self.assertTrue(torch.equal(load_file(target)['out.bias'], load_file(self.source)['out.bias']))

    def test_without_a_split_the_file_is_the_int8_file_of_before(self):
        before = self.made('before.safetensors')
        eight = self.made('eight.safetensors', bits={layer: 8 for layer in LAYERS})
        self.assertEqual(Path(before).read_bytes(), Path(eight).read_bytes())
        for layer in LAYERS:
            integers, scale = convert.quantise(convert.rotate(self.plain[layer]))
            held = load_file(before)
            self.assertTrue(torch.equal(held[layer + '.weight'], integers))
            self.assertTrue(torch.equal(held[layer + '.weight_scale'], scale))

    def test_the_names_and_notes_of_the_other_tools(self):
        held = load_file(self.made(bits=dict(zip(LAYERS, (4, 6, 8)))))
        self.assertEqual(
            sorted(key.removeprefix('blocks.0.fc.') for key in held if key.startswith('blocks.0.')),
            ['comfy_quant', 'weight', 'weight_codebook', 'weight_s_channel', 'weight_s_rel'],
        )
        note = json.loads(held['blocks.1.fc.comfy_quant'].numpy().tobytes())
        self.assertEqual(note, {'format': 'asym_w4a8_int8', 'group_size': 16, 'convrot_groupsize': 256})
        self.assertNotIn('blocks.1.fc.weight_codebook', held)

    def test_a_damaged_layer_is_refused_with_its_reason(self):
        held = load_file(self.made(bits=dict(zip(LAYERS, (4, 6, 8)))))
        cut = {
            'abîmé': ('blocks.0.fc.weight_s_rel', held['blocks.0.fc.weight_s_rel'][:, :-1]),
            'tailles': ('blocks.1.fc.weight_s_channel', held['blocks.1.fc.weight_s_channel'][:-1]),
            'blocks.0.fc': ('blocks.0.fc.weight_codebook', None),
            'W4A8': ('blocks.1.fc.weight_s_channel', None),
            'pas entiers': ('blocks.0.fc.weight_s_rel', held['blocks.0.fc.weight_s_rel'].view(torch.uint8)),
        }
        for reason, (key, value) in cut.items():
            tensors = {name: tensor.clone() for name, tensor in held.items() if name != key}
            if value is not None:
                tensors[key] = value.contiguous()
            target = self.path(f'{len(tensors)}-{reason}.safetensors')
            save_file(tensors, target)
            with self.subTest(reason), self.assertRaisesRegex(ValueError, reason):
                check(target)

    def test_a_split_that_is_not_the_models_is_refused(self):
        for bits, said in (
            ({'fc': 4}, 'plusieurs couches'),
            ({'blocks.9.fc': 4}, 'aucune couche'),
            ({'0.fc': 5}, 'pas en 5'),
        ):
            with self.subTest(said), self.assertRaisesRegex(ValueError, said):
                self.made(bits=bits)
        self.assertEqual(sorted(path.name for path in Path(self.folder.name).iterdir()), ['original.safetensors'])


class Choice(Files):
    def probe(self):
        """A probe where the second layer weighs a hundred times more on the answer than the others."""
        return {
            layer: {'n': [HEIGHT, COLUMNS]} | {f'c{bits} rtn': weight * 4.0 ** -bits for bits in widths.WIDTHS}
            for layer, weight in zip(LAYERS, (1, 100, 1))
        }

    def test_the_bytes_go_where_they_take_away_the_most(self):
        shapes = {layer: (HEIGHT, COLUMNS) for layer in LAYERS}
        small = sum(widths.size(shape, 4) for shape in shapes.values())
        more = widths.size((HEIGHT, COLUMNS), 8) - widths.size((HEIGHT, COLUMNS), 4)
        found = split.choose(self.probe(), shapes, small + more, widths.Nearest())
        self.assertEqual(found, dict(zip(LAYERS, (4, 8, 4))))
        self.assertEqual(split.choose(self.probe(), shapes, 10**9, widths.Nearest()), dict.fromkeys(LAYERS, 8))
        with self.assertRaisesRegex(ValueError, 'Même au plus petit'):
            split.choose(self.probe(), shapes, small - 1, widths.Nearest())

    def test_a_file_chosen_for_a_size_keeps_within_it(self):
        sizes = {bits: widths.size((HEIGHT, COLUMNS), bits) for bits in widths.WIDTHS}
        octets = 3 * sizes[4] + (sizes[8] - sizes[4]) + HEIGHT * 4
        target = self.made(probe=self.probe(), octets=octets)
        held = load_file(target)
        self.assertLessEqual(sum(value.numel() * value.element_size() for value in held.values()), octets)
        self.check_layers(target, dict(zip(LAYERS, (4, 8, 4))))

    def test_another_models_probe_is_refused(self):
        probe = self.probe()
        probe[LAYERS[0]]['n'] = [4, 4]
        with self.assertRaisesRegex(ValueError, 'pas celle de ce modèle'):
            self.made(probe=probe, octets=10**9)


if __name__ == '__main__':
    unittest.main()
