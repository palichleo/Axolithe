"""An original that is already the engine's file, and the head of what is made of it."""

import json
import os
import struct
import sys
import tempfile
import unittest
from pathlib import Path

from runner.to_gguf import HERE

try:
    import torch
except ImportError:
    torch = None


@unittest.skipIf(torch is None, 'torch is required')
class FactoryContainerTest(unittest.TestCase):
    def setUp(self):
        sys.path.insert(1, str(HERE / 'gguf-py'))
        self.addCleanup(sys.path.remove, str(HERE / 'gguf-py'))
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def _original(self, name='original.gguf', **split):
        import gguf
        import numpy as np

        writer = gguf.GGUFWriter(os.path.join(self.folder, name), 'essai')
        writer.add_file_type(32)
        writer.add_array('tokenizer.ggml.tokens', ['a', 'é', ''])
        writer.add_array('des.nombres', [1, 2, 3])
        writer.add_bool('un.oui', True)
        writer.add_float64('une.part', 0.5)
        for key, value in split.items():
            writer.add_uint16(f'split.{key}', value)
        rank = split.get('no', 0)
        rows = np.arange(4 * 512 * 2, dtype=np.uint8).reshape(4, 1024)
        writer.add_tensor(f'blk.{rank}.poids.weight', rows, raw_dtype=gguf.GGMLQuantizationType.BF16)
        writer.add_tensor(f'blk.{rank}.norme.weight', np.arange(5, dtype=np.float32))
        writer.write_header_to_file()
        writer.write_kv_data_to_file()
        writer.write_tensors_to_file()
        writer.close()
        return writer.path or os.path.join(self.folder, name)

    def test_an_original_already_in_eight_bits_is_unpacked_to_be_rounded_further(self):
        import gguf
        import numpy as np
        from gguf import quants
        from runner.factory import assembly, container

        torch.manual_seed(0)
        numbers, eight = (torch.randn(8, 512) * 0.02).numpy(), gguf.GGMLQuantizationType.Q8_0
        numbers[2, 32:64] = 0
        writer = gguf.GGUFWriter(os.path.join(self.folder, 'huit.gguf'), 'essai')
        for name in ('blk.0.poids.weight', 'blk.1.poids.weight'):
            writer.add_tensor(name, quants.quantize(numbers, eight), raw_dtype=eight)
        writer.write_header_to_file()
        writer.write_kv_data_to_file()
        writer.write_tensors_to_file()
        writer.close()

        def rows(source, first, stop):
            wishes, make = source.gather(first, stop, torch.device('cpu'))
            for leaf, place in wishes:
                place.copy_(torch.from_numpy(np.fromfile(leaf.path, dtype=np.uint8, count=leaf.size, offset=leaf.offset)))
            return make()

        original = container.Original(os.path.join(self.folder, 'huit.gguf'))
        one, two = original.sources
        # What is read of it counts as many bytes as its numbers take: a piece of work fits as that of an original in 16 bits does.
        self.assertTrue(one.weights and one.packed)
        self.assertEqual((one.size(0, 8), one.reads(one.units[0])), (2 * 8 * 512, 2 * 8 * 512))
        said = torch.from_numpy(quants.dequantize(quants.quantize(numbers, eight), eight).copy()).bfloat16()
        self.assertTrue(torch.equal(rows(one, 0, 8), said))
        self.assertTrue(torch.equal(rows(one, 3, 5), said[3:5]))
        _, places, _ = assembly.copied(original, self._plan({'blk.0.poids.weight': 'q4_K', 'blk.1.poids.weight': 'q8_0'}, []), lambda *_: None)
        self.assertEqual([place.kind and place.kind.name for place in places], ['q4_k', None])
        # The one that stays in 8 bits is copied byte for byte.
        self.assertTrue(torch.equal(rows(one, 0, 8), said))
        self.assertTrue(np.array_equal(rows(two, 0, 8).numpy(), quants.quantize(numbers, eight)))
        self.assertEqual(two.size(0, 8), 8 * 512 // 32 * 34)

    def test_a_version_says_what_its_original_says_but_for_what_changes(self):
        import gguf
        from runner.factory import assembly, container

        path = os.path.join(self.folder, 'original.gguf')
        self._original()
        original = container.Original(path)
        self.assertEqual([(one.name, one.shape, one.wanted) for one in original.sources], [('blk.0.poids.weight', (4, 512), 'BF16'), ('blk.0.norme.weight', (5,), 'F32')])
        marks = [('general.file_type', 'int', 15), ('axolithe.original', 'str', 'é'), ('axolithe.etudiee', 'bool', True)]
        said, plan = [], self._plan({'blk.0.poids.weight': 'q4_K'}, marks)
        sources, places, head = assembly.copied(original, plan, lambda *one: said.append(one))
        self.assertEqual(said, [])
        self.assertEqual((places[0].kind.name, places[0].at, places[0].row, places[0].end), ('q4_k', len(head), 288, len(head) + 4 * 288))
        # (What is not rounded is kept as it is.)
        self.assertEqual((places[1].kind, places[1].at, places[1].end), (None, places[0].end, places[0].end + 32))
        made = os.path.join(self.folder, 'made.gguf')
        with open(made, 'wb') as out:
            out.write(head + bytes(places[-1].end - len(head)))
        reader, before = gguf.GGUFReader(made), gguf.GGUFReader(path)
        said = {key: field.contents() for key, field in reader.fields.items() if not key.startswith('GGUF')}
        self.assertEqual(said, {
            **{key: field.contents() for key, field in before.fields.items() if not key.startswith('GGUF')},
            'general.file_type': 15,
            'axolithe.original': 'é',
            'axolithe.etudiee': True,
        })
        self.assertEqual([(one.name, one.tensor_type.name, one.data_offset) for one in reader.tensors], [('blk.0.poids.weight', 'Q4_K', places[0].at), ('blk.0.norme.weight', 'F32', places[1].at)])
        del reader, before

    def _plan(self, types, marks=()):
        from runner.factory import assembly

        path = os.path.join(self.folder, 'plan.json')
        with open(path, 'w', encoding='utf-8') as out:
            json.dump({'types': types, 'marks': list(marks)}, out)
        return assembly.Plan(path)

    def test_a_matrix_the_plan_forgot_is_rounded_and_said(self):
        from runner.factory import assembly, container

        self._original()
        original, forgotten = container.Original(os.path.join(self.folder, 'original.gguf')), 'blk.0.poids.weight'

        def told(types):
            said = []
            _, places, _ = assembly.copied(original, self._plan(types), lambda *one: said.append(one))
            # (The vector is none of this: the engine reads it as it is.)
            self.assertIsNone(places[1].kind)
            return said, places[0].kind and places[0].kind.name

        # The plan rounds the same part of another layer; or it says nothing of that part, which the engine may only take in 16 bits.
        self.assertEqual(told({'blk.7.poids.weight': 'q4_K'}), ([('unnamed', (forgotten, 'q8_0'))], 'q8_0'))
        self.assertEqual(told({'blk.7.autre.weight': 'q4_K'}), ([('unnamed', (forgotten, 'bf16'))], None))
        # (Meant to be kept, it is, and there is nothing to say.)
        self.assertEqual(told({forgotten: 'bf16', 'blk.7.poids.weight': 'q4_K'}), ([], None))

    def test_a_tensor_that_is_rounded_already_is_kept_as_it_is(self):
        import gguf
        import numpy as np
        from runner.factory import assembly, container
        from runner.factory.disk import Reader

        path, eight = os.path.join(self.folder, 'original.gguf'), gguf.GGMLQuantizationType.Q8_0
        writer = gguf.GGUFWriter(path, 'essai')
        writer.add_tensor('a.weight', np.zeros((4, 1024), dtype=np.uint8), raw_dtype=gguf.GGMLQuantizationType.BF16)
        kept = gguf.quants.quantize(np.linspace(-1, 1, 6 * 512, dtype=np.float32).reshape(6, 512), eight)
        writer.add_tensor('b.weight', kept, raw_dtype=eight)
        writer.add_tensor('c.weight', np.zeros((2, 220), dtype=np.uint8), raw_dtype=gguf.GGMLQuantizationType.IQ3_S)
        writer.write_header_to_file()
        writer.write_kv_data_to_file()
        writer.write_tensors_to_file()
        writer.close()
        original = container.Original(path)
        kinds = {'a.weight': 'q4_K', 'b.weight': 'q8_0', 'c.weight': 'iq3_s'}
        (_, source, _), places, _ = assembly.copied(original, self._plan(kinds), print)
        self.assertEqual((places[0].kind.name, places[1].kind, places[1].row), ('q4_k', None, 544))
        # Any type can be kept; not any can be rounded to.
        self.assertEqual((places[2].kind, places[2].row), (None, 220))
        self.assertRaises(ValueError, assembly.copied, container.Original(path), self._plan(kinds | {'a.weight': 'iq2_xs'}), print)
        with Reader(1, 4096) as reader:
            wishes, made = source.gather(1, 5, 'cpu')
            reader.order(wishes).wait()
        # Its bytes, a row a line.
        self.assertEqual(made().tolist(), kept[1:5].tolist())
        # Nothing is judged of it: rounded once more, it would lose for nothing.
        self.assertEqual([one.name for one in original.sources if one.weights], ['a.weight'])

    def test_a_vector_written_with_four_sides_is_no_matrix(self):
        from types import SimpleNamespace

        said, plan = [], self._plan({'blk.7.norme.weight': 'q4_K', 'blk.7.porte.weight': 'q4_K'})
        for name, shape, wanted in (('blk.0.norme.weight', (1, 1, 1, 256), 'BF16'), ('blk.0.porte.weight', (256, 2048), 'F32')):
            source = SimpleNamespace(name=name, shape=shape, rows=shape[-2], columns=shape[-1], wanted=wanted)
            self.assertEqual(plan.kind(source, lambda *one: said.append(one)), wanted.lower())
        self.assertEqual(said, [])

    def test_the_notes_are_written_as_the_engine_reads_them(self):
        import gguf
        from runner.factory import heard, notes

        file, path = heard.Heard(os.path.join(self.folder, 'heard')), os.path.join(self.folder, 'notes.gguf')
        squares, calls = torch.rand(4, 6), torch.tensor([0.5, 0.0, 1.0, 0.25])
        with heard.Writer(file) as writer:
            writer.say({'groups': {'gate': 'gate', 'up': 'gate'}, 'recipe': {'down': []}, 'tokens': 1000})
            writer.put('squares.gate', squares)
            writer.put('calls.gate', calls)
            writer.put('squares.down', torch.ones(1, 3))
            writer.put('calls.down', torch.ones(1))
        heard.Notes(file).write(path, ['fr', 'code'], 100)
        read = notes.Notes(path)
        # (An expert the texts never called: every column counts alike.)
        squares[1] = 1
        for name in ('gate', 'up'):
            self.assertTrue(torch.allclose(read.of(name, 4, 6), squares))
            self.assertTrue(torch.allclose(read.calls(name, 4), calls))
        self.assertEqual(read.of('down', 1, 3).tolist(), [[1, 1, 1]])
        self.assertIsNone(read.of('other', 1, 3))
        fields = gguf.GGUFReader(path).fields
        self.assertEqual((fields['general.type'].contents(), fields['imatrix.datasets'].contents()), ('imatrix', ['fr', 'code']))
        del fields

    def test_an_original_in_pieces_is_one(self):
        from runner.factory import container

        for rank in range(2):
            self._original(f'un-{rank + 1:05d}-of-00002.gguf', no=rank, count=2)
        original = container.Original(os.path.join(self.folder, 'un-00001-of-00002.gguf'))
        names = [f'blk.{rank}.{name}.weight' for rank in range(2) for name in ('poids', 'norme')]
        self.assertEqual([one.name for one in original.sources], names)
        self.assertEqual({os.path.basename(one.units[0].leaf.path)[:8] for one in original.sources}, {'un-00001', 'un-00002'})
        self.assertFalse([key for key, _ in original.pairs if key.startswith('split.')])

    def test_a_file_that_is_cut_or_is_something_else_is_refused(self):
        from runner.factory import container

        path = os.path.join(self.folder, 'original.gguf')
        self._original()
        with open(path, 'rb') as whole:
            raw = whole.read()
        for cut in (raw[:3], raw[:60], b'PK' + raw[2:], struct.pack('<4sIQQ', b'GGUF', 3, 5, 0)):
            with open(path, 'wb') as out:
                out.write(cut)
            with self.assertRaises(ValueError):
                container.Original(path)


@unittest.skipIf(torch is None, 'torch is required')
class RewrittenTest(unittest.TestCase):
    def test_some_tensors_are_written_over(self):
        from runner.factory import container

        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'one.gguf'
            numbers = {name: torch.randn(3, 5) for name in ('a', 'b', 'c')}
            container.written(path, [('general.type', 'str', 'model')], list(numbers.items()))
            before = path.read_bytes()
            made = torch.arange(15, dtype=torch.float32).view(3, 5)
            container.rewritten(path, {'b': lambda: made.view(torch.uint8)})
            after = path.read_bytes()
            self.assertEqual(len(after), len(before))
            at = before.index(numbers['b'].numpy().tobytes())
            self.assertEqual(after, before[:at] + made.numpy().tobytes() + before[at + 60 :])


if __name__ == '__main__':
    unittest.main()
