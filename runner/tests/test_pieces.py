"""A model in several files is read as the same model in one (runner.models.pieces)."""

import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import torch
from safetensors.torch import save_file

from runner.models import conditioning, headers, pieces, precision, residency
from runner.registry import family, validate_job
from runner.tests import model_files


class PiecesTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)
        for name in ('_joined',):
            held = patch.object(pieces, name, {})
            held.start()
            self.addCleanup(held.stop)
        torch.manual_seed(2)
        # (An odd number of bytes in the first piece, an empty tensor, a layer whose scale is in the next piece.)
        self.weights = {
            'first.weight': torch.randn(5, 3),
            'mark': torch.arange(7, dtype=torch.uint8),
            'blocks.0.weight': torch.randint(-127, 127, (6, 256), dtype=torch.int8),
            'blocks.0.weight_scale': torch.rand(6, 1),
            'none': torch.empty(0, 4),
            'blocks.1.weight': torch.randn(6, 256, dtype=torch.bfloat16),
            'last.bias': torch.randn(300_000),
        }
        self.names = list(self.weights)
        note = json.dumps({'layers': {'blocks.0': {'format': 'int8_tensorwise'}}})
        self.whole = str(self.folder / 'whole.safetensors')
        save_file(self.weights, self.whole, metadata={'_quantization_metadata': note, 'by': 'x'})
        self.files = []
        for rank, (first, last) in enumerate(((0, 3), (3, 5), (5, 7))):
            path = str(self.folder / f'part-{rank + 1}-of-3.safetensors')
            said = {'_quantization_metadata': note, 'by': 'x'} if rank == 0 else {'format': 'pt'}
            save_file({name: self.weights[name] for name in self.names[first:last]}, path, metadata=said)
            self.files.append(path)
        self.first = self.files[0]
        pieces.declare({'model': self.first}, {'model': self.files})

    def same(self, get, names=None):
        for name in names or self.names:
            value = get(name)
            self.assertTrue(torch.equal(value, self.weights[name]) and value.dtype == self.weights[name].dtype, name)

    def test_the_header_is_that_of_one_file(self):
        found, one = headers.header(self.first), headers.header(self.whole)
        kept = lambda held: {name: (e['dtype'], e['shape']) for name, e in held.items() if name != '__metadata__'}  # noqa: E731
        self.assertEqual(kept(found), kept(one))
        self.assertEqual(found['__metadata__'], dict(one['__metadata__'], format='pt'))
        ends = sorted(entry['data_offsets'] for name, entry in found.items() if name != '__metadata__')
        self.assertTrue(all(before[1] == after[0] for before, after in zip(ends, ends[1:])))
        self.assertEqual(headers.parameters_of(self.first), headers.parameters_of(self.whole))
        self.assertEqual(residency._header(self.first), (found, 0))

    def test_every_way_of_reading_gives_the_same_tensors(self):
        mapped = residency.Mapped(self.first)
        self.assertEqual(sorted(mapped.keys()), sorted(self.names))
        self.same(mapped.get_tensor)
        self.assertTrue(torch.equal(mapped.get_slice('blocks.1.weight')[1:3], self.weights['blocks.1.weight'][1:3]))
        with residency.opened(self.first) as store:
            self.same(store.get_tensor)
        table = residency.Residency()
        with patch.object(residency, 'MIN_PART', 0):
            arenas = [table.arena(self.first, reserve=0, pin=False), table.partial(self.first, self.names, reserve=0)]
        header, base = residency._header(self.first)
        arenas.append(residency._gathered(self.first, header, base, self.names, reserve=0))
        for arena in arenas:
            self.assertIsNotNone(arena)
            for name in self.names:
                start, end = arena.header[name]['data_offsets']
                raw = self.weights[name].contiguous().view(-1).view(torch.uint8) if start < end else torch.empty(0)
                self.assertTrue(torch.equal(arena.data[start:end], raw.to(torch.uint8)), name)
        # In the order asked, ahead of its use, and out of turn.
        for order in (self.names, self.names[::-1]):
            reader = residency.Reader(self.first, self.names, ahead=1000)
            try:
                self.same(reader.take, order)
            finally:
                reader.close()
        with residency.open_store(self.first, resident=False) as store:
            self.same(store.get_tensor)

    def test_a_layer_whose_scale_is_in_another_file_is_read_as_in_one(self):
        self.assertIsNone(precision.check(self.first))
        found, one = precision.read_file(self.first), precision.read_file(self.whole)
        self.assertEqual(found.keys(), one.keys())
        for name, value in one.items():
            self.assertTrue(torch.equal(found[name], value), name)
        # (Weights of one's own: a view of the file, written in, would stop the engine.)
        found['first.weight'].add_(1)

    def test_what_is_read_ahead_is_in_the_files_it_is_in(self):
        plan = residency.weight_ranges(self.first, self.names)
        spread = pieces.spread(self.first, plan)
        self.assertEqual([path for path, _ranges in spread], self.files)
        read = sum(end - start for _path, ranges in spread for start, end in ranges)
        self.assertEqual(read, sum(value.nbytes for value in self.weights.values()))
        ahead = residency.Prefetch([(self.first, plan)])
        ahead._thread.join(10)
        self.assertEqual((ahead.bytes, ahead.error), (read, None))
        self.assertEqual(pieces.spread(self.whole, [(3, 9)]), [(self.whole, [(3, 9)])])

    def test_another_piece_is_another_model(self):
        before = conditioning.stamp(self.first), residency.Residency._stamp(self.first)
        self.assertEqual(before[0][1], sum(os.path.getsize(path) for path in self.files))
        os.utime(self.files[2], ns=(1, 2**62))
        self.assertNotEqual(conditioning.stamp(self.first), before[0])
        self.assertNotEqual(residency.Residency._stamp(self.first), before[1])

    def test_a_job_that_names_one_file_is_not_given_the_pieces_of_the_last(self):
        pieces.declare({'model': self.first}, None)
        self.assertEqual(pieces.of(self.first), (self.first,))
        self.assertEqual(len(headers.header(self.first)), 4)
        for wrong in ({'model': self.files[1:]}, {'vae': self.files}, {'model': [self.first, self.first]}):
            with self.assertRaises(ValueError):
                pieces.declare({'model': self.first}, wrong)

    def test_the_same_weight_in_two_files_is_refused(self):
        pieces.declare({'model': self.first}, {'model': [self.first, self.whole]})
        with self.assertRaisesRegex(ValueError, 'même poids'):
            headers.header(self.first)

    def test_a_job_says_the_files_of_a_component(self):
        folder = str(self.folder)
        job = dict(
            schemaVersion=1, id='a', pipeline='krea2', mediaType='image', workflowId='w', workflowDigest='a' * 64,
            parameters=dict(prompt='a', seed=1, width=64, height=64, steps=1),
            components={name: folder for name in family('krea2')['components']}, loras=[], references=[],
            pieces={'model': [folder, folder + '2']},
        )
        self.assertIs(validate_job(job), job)
        for wrong in ({'other': [folder, folder]}, {'model': [folder]}, {'model': 'x'}, {'model': [folder, 'here']}):
            with self.assertRaises(ValueError):
                validate_job(dict(job, pieces=wrong))


class LinksTests(unittest.TestCase):
    """The layers that link the text to the video of LTX 2.5, in the files of their own diffusers keeps them in."""

    def test_the_file_of_unsloth_is_whole_with_them(self):
        links = model_files.header('ltx25_liaisons')
        for name in ('ltx25_unsloth_fp8', 'ltx25_unsloth_int8'):
            with self.subTest(name):
                alone = model_files.as_read('ltx25', 'model', model_files.header(name))
                with self.assertRaisesRegex(ValueError, 'connectors'):
                    model_files.CHECKS['ltx25.model'](alone)
                model_files.CHECKS['ltx25.model'](alone | links)

    def test_the_text_is_read_by_the_layers_that_came_with_the_links(self):
        from runner.models import ltx25

        beside = dict(textEncoder='ltx25_te_bf16', vae='ltx25_vae', audioVae='ltx25_audio')
        held = {name: model_files.header(file) for name, file in beside.items()}
        unsloth = model_files.as_read('ltx25', 'model', model_files.header('ltx25_unsloth_fp8'))
        found = ltx25.mappings(held | {'model': unsloth | model_files.header('ltx25_liaisons')})
        self.assertEqual(found['connectors']['video_text_proj_in.weight'], ('model', 'video_text_proj_in.weight', None))
        self.assertFalse([name for name in found['model'] if ltx25.linked(name)])
        # The official file has the text encoder read them, as before.
        official = model_files.as_read('ltx25', 'model', model_files.header('ltx25_distille_bf16'))
        whole = ltx25.mappings(held | {'model': official})
        name = 'text_embedding_projection.video_aggregate_embed.weight'
        self.assertEqual(whole['connectors']['video_text_proj_in.weight'], ('textEncoder', name, None))
        self.assertEqual(whole['connectors'].keys(), found['connectors'].keys())


if __name__ == '__main__':
    unittest.main()
