"""The files of torchao (Unsloth's, among others): the same matrices as those of the other files, or a refusal that
says why. On the processor: the files are written here, a few kilobytes each."""

import json
import tempfile
import unittest
from pathlib import Path

import torch
from safetensors.torch import load_file, save_file

from runner.convert import convert, quantise, rotate
from runner.models import precision, torchao
from runner.models.headers import header
from runner.models.residency import open_store
from runner.tests import model_files

ROWS, COLUMNS = 16, 512
TURNED = dict(activation_rotation='convrot_hadamard_v1', activation_rotation_group=256)


def said(kind, shape, names, **more):
    block = more.pop('block_size', [1, shape[1]])
    data = dict(block_size=block, act_quant_kwargs={'_type': 'Any'}, dtype={'_type': 'torch.dtype', '_data': 'bfloat16'})
    return json.dumps({'_type': kind, '_data': data | more, '_tensor_data_names': list(names)})


def fp8(matrix):
    scale = matrix.abs().amax(dim=1, keepdim=True) / 448
    return (matrix / scale).to(torch.float8_e4m3fn), scale


class TorchaoTests(unittest.TestCase):
    def setUp(self):
        torch.manual_seed(11)
        self.matrix = torch.randn(ROWS, COLUMNS) * 0.05
        temporary = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)

    def written(self, name, tensors, metadata=None):
        path = self.folder / (name + '.safetensors')
        save_file({key: value.contiguous().clone() for key, value in tensors.items()}, str(path), metadata=metadata)
        return str(path)

    def layer(self, stored, scale, kind='Int8Tensor', turned=None, **more):
        """A file of one quantised layer, « a », and one plain, « b »; `more`: what is said of the first."""
        tensors = {'a._weight_qdata': stored, 'a._weight_scale': scale, 'b.weight': self.matrix.to(torch.bfloat16)}
        if kind == 'Int8Tensor':
            tensors['a._weight_zero_point'] = more.pop('zero', torch.zeros(ROWS, 1, dtype=torch.int8))
        tensors |= more.pop('beside', {})
        names = more.pop('names', [key.removeprefix('a._weight_') for key in tensors if key.startswith('a._weight_')])
        metadata = {'a.weight': said(kind, stored.shape, names, **more), 'b.weight': '{"_type": "Tensor"}'}
        if turned:
            metadata['unsloth_metadata'] = json.dumps(dict(family='x', activation_rotation_fqns=['a']) | turned)
        return self.written('torchao', tensors, metadata)

    def plain(self, path):
        with open_store(path, resident=False) as store:
            weights = sorted(name for name in store.keys() if not precision.beside(name))
            self.assertEqual(weights, ['a.weight', 'b.weight'])
            return precision.Notes(store).plain('a.weight', 'cpu', torch.float32)

    def test_a_layer_is_the_matrix_the_other_files_give(self):
        turned = quantise(rotate(self.matrix))
        note = dict(format='int8_tensorwise', convrot=True, convrot_groupsize=256)
        float8 = fp8(self.matrix)
        cases = {
            'integers': (quantise(self.matrix), 'Int8Tensor', None, {'format': 'int8_tensorwise'}),
            'integers, turned': (turned, 'Int8Tensor', TURNED, note),
            'floats': (float8, 'Float8Tensor', None, {'format': 'float8_e4m3fn'}),
        }
        for title, ((stored, scale), kind, rotation, note) in cases.items():
            with self.subTest(title):
                path = self.layer(stored, scale, kind, rotation)
                precision.check(path)
                found = self.plain(path)
                beside = torch.frombuffer(bytearray(json.dumps(note).encode()), dtype=torch.uint8)
                held = {'a.weight': stored, 'a.weight_scale': scale, 'a.comfy_quant': beside, 'b.weight': self.matrix}
                self.assertTrue(torch.equal(found, self.plain(self.written('ours', held))))
                self.assertLess(float((found - self.matrix).norm() / self.matrix.norm()), 0.04)
        # Read without its rotation, it would be another matrix altogether: what must never go unsaid.
        self.assertGreater(float((turned[0] * turned[1] - self.matrix).norm() / self.matrix.norm()), 1)

    def test_a_scale_for_the_whole_matrix_is_read(self):
        scale = self.matrix.abs().max().reshape(1, 1) / 127
        path = self.layer((self.matrix / scale).round().to(torch.int8), scale, block_size=[ROWS, COLUMNS])
        self.assertLess(float((self.plain(path) - self.matrix).norm() / self.matrix.norm()), 0.02)

    def test_what_is_not_known_is_refused_with_its_name(self):
        integers, scale = quantise(self.matrix)
        floats = fp8(self.matrix)
        wide = scale.repeat(1, 2)
        cases = {
            'torchao Int4Tensor,': dict(kind='Int4Tensor'),
            r'torchao Int8Tensor \(act_pre_scale\)': dict(act_pre_scale=2),
            r'torchao Int8Tensor \(act_scale\)': dict(beside={'a._weight_act_scale': scale}),
            r'torchao Int8Tensor par blocs de \[1, 256\]': dict(scale=wide, block_size=[1, 256]),
            'torchao Int8Tensor incomplet': dict(names=['qdata', 'scale']),
            'torchao Int8Tensor en F8_E4M3': dict(stored=floats[0]),
            r'rotation inconnue \(quarot, 256\)': dict(turned=TURNED | dict(activation_rotation='quarot')),
            r'rotation inconnue \(convrot_hadamard_v1, 128\)': dict(turned=TURNED | dict(activation_rotation_group=128)),
            r'rotation inconnue \(convrot_hadamard_v1, 1024\)': dict(
                turned=TURNED | dict(activation_rotation_group=1024)
            ),
            'rotation inconnue .*couche c': dict(turned=TURNED | dict(activation_rotation_fqns=['a', 'c'])),
            'rotation inconnue,': dict(turned=dict(weight_rotation='hadamard')),
        }
        for reason, more in cases.items():
            with self.subTest(reason):
                path = self.layer(more.pop('stored', integers), more.pop('scale', scale), **more)
                with self.assertRaisesRegex(ValueError, 'range ses poids en .*' + reason):
                    header(path)
        with self.assertRaisesRegex(ValueError, 'rotation inconnue'):
            header(self.layer(*floats, 'Float8Tensor', TURNED))
        with self.assertRaisesRegex(ValueError, 'sans description'):
            header(self.written('mute', {'a._weight_qdata': integers, 'a._weight_scale': scale}))
        # Integers counted from another zero: seen in the file itself, before a creation.
        path = self.layer(integers, scale, zero=torch.ones(ROWS, 1, dtype=torch.int8))
        with self.assertRaisesRegex(ValueError, 'INT8 décalés'):
            precision.check(path)

    def test_a_file_of_another_layout_is_given_back_as_it_is(self):
        held = {'a.weight': dict(dtype='F32', shape=[2, 2]), '__metadata__': {'a': '{}'}}
        self.assertIs(torchao.arranged(held), held)

    def test_a_public_file_says_its_rotation_for_each_of_its_layers(self):
        found = torchao.arranged(model_files.header('ltx25_unsloth_int8'))
        layers = json.loads(found['__metadata__']['_quantization_metadata'])['layers']
        self.assertEqual(len(layers), 480)
        self.assertEqual({json.dumps(note) for note in layers.values()}, {
            '{"format": "int8_tensorwise", "convrot": true, "convrot_groupsize": 256}'
        })
        self.assertNotIn('transformer_blocks.0.attn1.to_k.weight', found['__metadata__'])

    def test_such_a_file_in_8_bit_floats_is_converted_like_the_others(self):
        path = self.layer(*fp8(self.matrix), 'Float8Tensor')
        convert(path, str(self.folder / 'int8.safetensors'), device='cpu', report=lambda _: None)
        written = load_file(self.folder / 'int8.safetensors')
        self.assertEqual(
            sorted(written), ['a.comfy_quant', 'a.weight', 'a.weight_scale', 'b.weight'],
        )
        found = self.plain(str(self.folder / 'int8.safetensors'))
        self.assertLess(float((found - self.matrix).norm() / self.matrix.norm()), 0.05)


if __name__ == '__main__':
    unittest.main()
