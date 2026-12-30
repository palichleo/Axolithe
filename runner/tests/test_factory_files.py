"""The files of the factory, without a card: what is read, written, cut in the middle and gone on with."""

import json
import os
import sys
import tempfile
import unittest

from runner.to_gguf import HERE

try:
    import torch
except ImportError:
    torch = None


@unittest.skipIf(torch is None, 'torch is required')
class FactoryFilesTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = os.path.join(folder.name, 'file')

    def test_work_goes_on_when_the_room_ran_out_and_gives_up_after_a_few_times(self):
        from unittest import mock

        from runner.factory import room

        done, times = [], []

        def work(enough):
            times.append(room._less['part'])
            done.append('a piece')
            if len(times) < enough:
                raise torch.OutOfMemoryError('taken by another')
            return list(done)

        with mock.patch.object(room, 'WAIT', 0), mock.patch.object(torch.cuda, 'empty_cache'), mock.patch('sys.stderr'):
            self.assertEqual(room.again(lambda: work(room.TRIES)), ['a piece'] * room.TRIES)
            # Each time with less of what is free.
            self.assertEqual((times[0], sorted(set(times))), (0, times))
            times.clear()
            with self.assertRaises(torch.OutOfMemoryError):
                room.again(lambda: work(room.TRIES + 1))
        # Any other error is told at once.
        with self.assertRaises(ValueError):
            room.again(lambda: int('no'))

    def test_a_piece_is_read_from_any_place_of_a_file_whatever_the_sectors(self):
        from runner.factory.disk import Leaf, Reader

        whole = torch.randint(0, 256, (50_000,), dtype=torch.uint8)
        with open(self.path, 'wb') as out:
            out.write(whole.numpy().tobytes())
        # Neighbours, one that overlaps, one far away, one asked for twice, an empty one.
        spans = [(3, 5000), (5003, 4096), (100, 200), (40_000, 9_999), (100, 200), (7, 0)]
        places = [torch.zeros(size, dtype=torch.uint8) for _, size in spans]
        with Reader(3, 4096) as reader:
            wishes = [(Leaf(self.path, at, size, 'U8', (size,)), place) for (at, size), place in zip(spans, places)]
            reader.order(wishes).wait()
            for (at, size), place in zip(spans, places):
                self.assertTrue(torch.equal(place, whole[at : at + size]), (at, size))
            with self.assertRaises(OSError):
                reader.order([(Leaf(self.path, 49_000, 5000, 'U8', (5000,)), torch.zeros(5000, dtype=torch.uint8))]).wait()

    def test_a_file_stopped_in_the_middle_is_gone_on_with(self):
        from runner.factory.output import Output, forget

        head, pieces = b'head' * 700, [torch.randint(0, 256, (size,), dtype=torch.uint8) for size in (9000, 1, 5000, 4096, 12_345)]
        size = len(head) + sum(len(piece) for piece in pieces)

        def output(work='work'):
            return Output(self.path, head, size, work)

        first = output()
        first.begin(len(head), 5000)
        at = len(head)
        for piece in pieces[:3]:
            first.put(at, piece)
            at += len(piece)
        first.stop()
        first.close()
        # Another work does not go on with it, even when the last line of its notes was cut.
        with open(self.path + '.journal', 'a', encoding='utf-8') as notes:
            notes.write('{"at": 99')
        self.assertEqual(output('other').noted, 0)
        again = output()
        self.assertGreater(again.noted, len(head))
        self.assertLessEqual(again.noted, at)
        starts = [len(head) + sum(len(piece) for piece in pieces[:rank]) for rank in range(len(pieces))]
        rank = max(rank for rank, start in enumerate(starts) if start <= again.noted)
        again.begin(starts[rank], 5000)
        for start, piece in list(zip(starts, pieces))[rank:]:
            again.put(start, piece)
        again.close()
        # Whole, its notes stay as long as something is still to be done with it: stopped there, nothing is written again.
        whole = output()
        self.assertEqual(whole.noted, size)
        whole.begin(size, 5000)
        whole.close()
        forget(self.path)
        with open(self.path, 'rb') as written:
            self.assertEqual(written.read(), head + b''.join(piece.numpy().tobytes() for piece in pieces))
        self.assertFalse(os.path.exists(self.path + '.journal'))

    def test_what_was_heard_is_found_again_and_what_was_cut_is_not(self):
        from runner.factory import heard

        bands, rows = torch.randn(1, 3000), torch.randn(6, 5).to(torch.bfloat16)
        file = heard.Heard(self.path)
        with heard.Writer(file) as writer:
            writer.say({'groups': {'a': 'a', 'b': 'a'}})
            writer.put('together.a', bands)
            writer.put('squares.a', bands[:, :7])
            writer.begin('heard.e', torch.bfloat16, (6, 5), 3)
            for at in range(0, 6, 2):
                writer.add('heard.e', rows[at : at + 2])
            writer.end('heard.e')
            # (Of answers, each piece ends in the middle of a sector: the next one begins on another.)
            writer.begin('answers.rests', torch.float32, (3000,), 3)
            for at in range(3):
                writer.add('answers.rests', bands[0, 1000 * at : 1000 * (at + 1)])
            writer.end('answers.rests')
            writer.begin('heard.cut', torch.bfloat16, (6, 5), 3)
            writer.add('heard.cut', rows[:2])
        again = heard.Heard(self.path)
        self.assertTrue(torch.equal(again.small('together.a'), bands))
        self.assertTrue(torch.equal(again.small('answers.rests'), bands[0]))
        self.assertTrue(torch.equal(heard.Notes(again).of('b'), bands[:, :7]))
        self.assertIsNone(heard.Notes(again).of('c'))
        self.assertFalse(again.holds('heard.cut'))
        source = again.source('heard.e')
        self.assertEqual((source.rows, source.columns, len(source.units)), (6, 5, 3))
        found = []
        for unit in source.units:
            with open(self.path, 'rb') as whole:
                whole.seek(unit.leaf.offset)
                found.append(torch.frombuffer(bytearray(whole.read(unit.leaf.size)), dtype=torch.bfloat16).view(2, 5))
        self.assertTrue(torch.equal(torch.cat(found), rows))

    def test_what_is_told_comes_together_and_nothing_is_lost(self):
        from runner.factory.saying import Saying

        lines = []
        with Saying(lambda line, flush: lines.append(json.loads(line))) as say:
            for rank in range(500):
                say('written', rank)
        self.assertLess(len(lines), 50)
        self.assertEqual([rank for line in lines for rank in line['written']], list(range(500)))

    def test_a_matrix_that_weighs_a_tenth_of_a_loss_is_tried_at_each_of_its_types(self):
        from runner.factory.weighing import heavy

        errors = {f'layer {rank}': {'q2': 40.0, 'q4': 2.0} for rank in range(20)} | {'words': {'q2': 400.0, 'q4': 2.0}, 'apart': {'q8': 1.0}}
        moves = {name: {'fr': 0.001, 'code': 0.001} for name in errors}
        # The table makes a third of what everything would lose in 2 bits; the last one is alone to have its type.
        self.assertEqual(heavy(errors, moves, {}), ['words', 'apart'])
        tried = {name: {kind: moves[name] for kind in errors[name]} for name in ('words', 'apart')}
        self.assertEqual(heavy(errors, moves, tried), [])
        # Of one kind of text alone, a tenth is enough; and what was tried is counted for what it is.
        moves['layer 3'] = {'fr': 0.001, 'code': 0.0025}
        self.assertEqual(heavy(errors, moves, tried), ['layer 3'])
        tried['words']['q4'] = {'fr': 0.001, 'code': 0.02}
        self.assertEqual(heavy(errors, moves, tried), [])

    def test_every_type_of_big_blocks_is_studied_and_none_moves_the_middle(self):
        from unittest import mock

        from runner.factory import judging, study, weighing
        from runner.factory.rounding import replay, types

        sys.path.insert(0, str(HERE / 'gguf-py'))
        self.addCleanup(sys.path.remove, str(HERE / 'gguf-py'))

        # What is rounded is what is tried, and what the errors are carried on with: one left out would never be chosen.
        self.assertEqual([one.name for one in judging.candidates(512)], [*types.BLOCKS, 'q8_0'])
        self.assertEqual([one.name for one in judging.candidates(480)], [*types.NARROW])
        self.assertTrue(all(types.rounds(name) and replay.replays(name) for name in types.BLOCKS))
        # All the matrices are moved together as a version moves them: three light types more, and they would be moved much further.
        errors = {'q2_k': 40.0, 'q3_k': 11.0, 'iq4_xs': 3.0, 'q4_k': 2.0, 'q5_k': 0.5, 'q6_k': 0.1, 'q8_0': 0.01}
        self.assertEqual(weighing.middle(errors), 'q4_k')
        self.assertEqual(weighing.middle(errors | {'iq2_s': 38.0, 'iq3_xxs': 20.0, 'iq3_s': 10.0}), 'q4_k')
        # A study begun with other types is another work: gone on with, it would lack those of the matrices already judged.
        with open(self.path, 'w', encoding='utf-8') as asked:
            said = {'engine': 'e', 'model': __file__, 'length': 512, 'texts': [], 'unsettled': 16, 'cleaned': [1, 1]}
            json.dump(said | {'heard': '', 'notes': '', 'found': ''}, asked)
        before = study.Asked(self.path).mark
        self.assertEqual(study.Asked(self.path).mark, before)
        with mock.patch.object(study, 'BLOCKS', types.WIDE):
            self.assertNotEqual(study.Asked(self.path).mark, before)

    def test_what_a_matrix_loses_is_found_whatever_the_pieces_it_was_read_on(self):
        from types import SimpleNamespace
        from unittest import mock

        from runner.factory import weighing

        errors = {f'blk.{at}.up.weight': {'q2': 40.0, 'q4': 2.0, 'q8': 0.1} for at in range(16)}
        errors |= {'words.weight': {'q2': 4000.0, 'q4': 50.0, 'q8': 1.0}, 'rows.weight': {'n4': 9e4, 'n5': 3e4, 'n8': 1e-5}}
        # What each loses for a unit; the table of the words, twice as much for errors as large as those of 2 bits. The one that stays on
        # the disk, more than all the others together; its finest errors are lost under the floor.
        true = {name: 1e-3 + 1e-4 * at for at, name in enumerate(errors)}

        class Model:
            """Answers move as the matrices say; a piece, of its first token times as much; and by a floor, for the least thing."""

            words, opened = 1000, []

            def open(self, length, sequences):
                self.opened.append((length, sequences))

        class Probing:
            needs = staticmethod(weighing.Probing.needs)

            def __init__(self, *_):
                pass

            def against(self, pieces, first):
                self.pieces = pieces

            def moved(self, sizes):
                energies = {name: size * size for name, size in sizes.items()}
                twice = {name for name, one in energies.items() if name == 'words.weight' and one > 1000}
                lost = sum(one * true[name] * (1 + (name in twice)) for name, one in energies.items())
                return [piece[0] * (3 if len(piece) == 8 else 1) * lost + 1e-7 for piece in self.pieces], {*sizes}

        class Found:
            def __init__(self):
                self.things = {}

            def of(self, sort):
                return self.things.get(sort, {})

            def note(self, sort, name, found):
                self.things.setdefault(sort, {})[name] = found

        pieces = {'fr': [[1 + at] * 8 for at in range(13)], 'code': [[5 * (1 + at % 3)] * 8 for at in range(9)]}
        found, told = Found(), []
        with mock.patch.object(weighing, 'Probing', Probing), mock.patch.object(weighing.room, 'hold', lambda _: 1 << 30):
            model = Model()
            large = lambda name, kind: errors[name][kind] ** 0.5  # noqa: E731
            asked = SimpleNamespace(unsettled=1, apart=['rows.weight'])
            weighing.Weighing(model, pieces, errors, large, 'card', asked, found, lambda *one: told.append(one)).run()
        apart = {'words.weight', 'rows.weight'}
        self.assertEqual((len(told), {*found.of('moves')}), (18, {*errors}))
        self.assertEqual(({*found.of('curves')}, {*found.of('apart')}), (apart, {'rows.weight'}))
        # Two matrices of a layer read other pieces, and the same matrix of the next layer too.
        of = weighing.turns([f'blk.{at}.{part}.weight' for at in range(3) for part in ('q', 'up')])
        self.assertEqual(list(of.values()), [0, 1, 1, 2, 2, 3])
        self.assertEqual(model.opened, [(4, 2), (8, 2)])
        parts, levels = found.of('moves'), found.of('levels')['']
        # Whatever the pieces of its layer, each has its place, and all of them together what longer pieces say.
        for kind in pieces:
            for name in errors:
                part = found.of('curves')[name][weighing.middle(errors[name])][kind] if name in apart else parts[name][kind]
                self.assertAlmostEqual(part / parts['blk.0.up.weight'][kind], true[name] / true['blk.0.up.weight'], 3)
            longer = [pieces[kind][(weighing.SETS + at) % len(pieces[kind])][0] for at in range(weighing.LONG)]
            self.assertAlmostEqual(parts['blk.5.up.weight'][kind] * levels[kind] / true['blk.5.up.weight'], 3 * sum(longer) / len(longer), 2)
        curve = found.of('curves')['words.weight']
        self.assertAlmostEqual(curve['q2']['fr'] / curve['q4']['fr'], 2, 3)
        self.assertEqual(found.of('curves')['rows.weight']['n8'], found.of('curves')['rows.weight']['n5'])

    def test_the_experts_of_a_few_layers_are_moved_together_and_lose_alike(self):
        from types import SimpleNamespace
        from unittest import mock

        from runner.factory import weighing

        # A layer where rare tokens bring ten times the energy of its neighbours: its answers lose no more than theirs.
        errors = {f'blk.{at}.{part}.weight': {'q2': 4.0 * (10 if at == 2 else 1), 'q4': 0.5} for at in range(8) for part in ('in', 'out')}
        errors |= {'words.weight': {'q2': 4.0, 'q4': 0.5}}
        shapes = SimpleNamespace(knows=lambda name: name.startswith('blk.'), inner=lambda name: '.out.' in name)
        floor, asked_for = 0.5, []

        class Probing:
            needs = staticmethod(lambda *_: 1)

            def __init__(self, _model, _card, given):
                assert given is shapes

            def against(self, pieces, first):
                self.pieces = pieces

            def moved(self, sizes):
                asked_for.append({*sizes})
                # The last layers lose three times what the first do, whatever the energy; and next to nothing moves as much as the floor.
                some = [name for name, size in sizes.items() if size * size > 0.01 and name != 'words.weight']
                lost = sum(3 if weighing.layer_of(name) >= 4 else 1 for name in some) + ('words.weight' in sizes)
                return [floor + lost] * len(self.pieces), {*sizes}

        things = {}
        found = SimpleNamespace(of=lambda sort: things.get(sort, {}), note=lambda sort, name, one: things.setdefault(sort, {}).update({name: one}))
        pieces = {'fr': [[1] * 8 for _ in range(13)], 'code': [[1] * 8 for _ in range(13)]}
        with mock.patch.object(weighing, 'Probing', Probing), mock.patch.object(weighing.room, 'hold', lambda _: 1 << 30):
            asked = SimpleNamespace(unsettled=1, apart=[])
            model = SimpleNamespace(words=1000, open=lambda *_, **__: None)
            large = lambda name, kind: errors[name][kind] ** 0.5  # noqa: E731
            weighing.Weighing(model, pieces, errors, large, 'card', asked, found, lambda *_: None, shapes).run()
        self.assertEqual([len(band) for band in weighing.bands(errors, shapes)], [4, 4, 4, 4])
        self.assertEqual(weighing.bands(errors, None), [])
        self.assertEqual({*things['moves']}, {*errors})
        # No matrix of experts is moved alone.
        self.assertFalse([names for names in asked_for if len(names) == 1 and not names & {'words.weight'}])
        lost = {name: errors[name]['q2'] * things['moves'][name]['fr'] for name in errors if name != 'words.weight'}
        self.assertAlmostEqual(lost['blk.2.in.weight'], lost['blk.1.in.weight'])
        self.assertAlmostEqual(lost['blk.5.out.weight'] / lost['blk.1.out.weight'], 3)

    def test_a_noise_goes_where_a_rounding_leaves_its_errors(self):
        from runner.factory import heard, shaping

        # What a layer hears: one huge column that never changes, and others that go together.
        torch.manual_seed(3)
        tokens = torch.randn(8000, 256) @ (torch.eye(256) + 0.3 * torch.randn(256, 256) / 16)
        tokens[:, 7] = 40 + 0.1 * tokens[:, 7]
        file = heard.Heard(self.path)
        with heard.Writer(file) as writer:
            writer.say({'groups': {'blk.0.in': 'blk.0.in'}, 'recipe': {'blk.0.out': ('MATRIX', 'blk.0.in')}, 'counts': [1.0, 1.0], 'tokens': 8000})
            writer.begin('heard.blk.0.in', torch.float32, tokens.shape, 2)
            for part in tokens.split(4000):
                writer.add('heard.blk.0.in', part)
            writer.end('heard.blk.0.in')
            writer.put('calls.blk.0.in', torch.tensor([0.25, 0.75]))
            writer.put('squares.blk.0.out', torch.tensor([[1.0, 100.0], [4.0, 4.0]]))
            writer.put('calls.blk.0.out', torch.tensor([0.25, 0.75]))
        shapes = shaping.Shapes(heard.Heard(self.path), 0.01)
        self.assertEqual([shapes.knows(name) for name in ('blk.0.in', 'blk.0.out', 'blk.0.attn')], [True, True, False])
        self.assertEqual([shapes.inner(name) for name in ('blk.0.in', 'blk.0.out')], [False, True])
        met = shapes.hears('blk.0.in', tokens[:, None], torch.zeros(len(tokens), 2, dtype=torch.long))[:, 0]
        # The huge column carried nearly all: it is one among the others, and what is told of the whole is what is met.
        self.assertGreater(float(tokens[:, 7].square().mean() / tokens.square().sum(1).mean()), 0.8)
        self.assertLess(float(met.square().mean(0).max() / met.square().sum(1).mean()), 0.02)
        self.assertAlmostEqual(float(met.square().sum(1).mean()) / shapes.brings('blk.0.in'), 1, 1)
        ones = shapes.hears('blk.0.out', torch.tensor([[[1.0, 10.0], [2.0, 2.0]]]), torch.tensor([[0, 1]]))[0]
        self.assertAlmostEqual(float(ones[1, 0]), float(ones[1, 1]))
        self.assertLess(float(ones[0, 1] / ones[0, 0]), 2)

    def test_an_engine_that_is_not_known_is_told_before_anything_is_done(self):
        from types import SimpleNamespace
        from unittest import mock

        from runner.factory import study

        asked = SimpleNamespace(tensors=None, heard=self.path, found=self.path + '.found', mark='m', judged=None, versions={}, engine='', model='', card=None, only_heard=False, lessons=None)
        said, unknown = [], study.Unknown('ModelParams')
        with mock.patch.object(study.Engine, 'of', side_effect=unknown), self.assertRaises(study.Unknown):
            study.study([], asked, [], lambda *told: said.append(told))
        self.assertEqual(said, [('unknown', 'ModelParams')])

    def test_only_what_the_matrices_hear_is_asked_again_for_one_more_version(self):
        from types import SimpleNamespace
        from unittest import mock

        from runner.factory import heard, study

        asked = SimpleNamespace(tensors=None, heard=self.path, found=self.path + '.found', mark='m', judged=None, versions={}, engine='', model='')
        asked.card, asked.only_heard, asked.spared, asked.texts, asked.length = None, True, 0, [], 512
        asked.lessons = None
        heards = []

        def hears(model, shapes, pieces, cards, writer, asked, say):
            heards.append(1)
            writer.say({'mark': asked.mark})
            writer.say({'whole': True})

        # (Nothing else is looked at: neither what was found, nor any other of its works.)
        others = [mock.patch.object(study, name, side_effect=AssertionError(name)) for name in ('Found', '_judge', '_gauge', '_probe', '_read_whole')]
        with mock.patch.object(study, 'Engine'), mock.patch.object(study, 'Model'), mock.patch.object(study, '_hear', hears):
            for other in others:
                other.start()
                self.addCleanup(other.stop)
            study.study([], asked, [], print)
            study.study([], asked, [], print)
        self.assertTrue(heard.Heard(self.path).whole())
        self.assertEqual((heards, os.path.exists(asked.found)), ([1], False))

    def test_a_version_is_counted_beside_the_answers_its_original_gave(self):
        from types import SimpleNamespace
        from unittest import mock

        from runner.factory import comparing
        from runner.factory.engine import ANSWERS

        words, length = 500, 8

        class Model:
            """Answers a word after each token, more or less surely; `other`: it gives another to every tenth of them."""

            def __init__(self, other):
                self.words, self.other, self.listener = words, other, None
                self.engine = SimpleNamespace(numbers=lambda node: node.numbers, product=1, routed=2, lookup=3)

            def open(self, length, sequences):
                self.sequences = sequences

            def read(self, *pieces, answers):
                assert len(pieces) == self.sequences
                tokens = torch.tensor([piece[answers:] for piece in pieces]).view(-1)
                given = torch.randn(len(tokens), words, generator=torch.Generator().manual_seed(3))[0].repeat(len(tokens), 1)
                # (Sure of one token in two.)
                given[torch.arange(len(tokens)), tokens] = torch.where(tokens % 2 == 0, 14.0, 8.0)
                if self.other:
                    given += 0.2 * torch.sin(torch.arange(words) * 1.7)
                    given[torch.arange(len(tokens)), (tokens + 1) % words] += torch.where(tokens % 10 == 0, 20.0, 0.0)
                node = SimpleNamespace(name=ANSWERS, numbers=given, op=0, src=[None])
                assert self.listener(node, True) and self.listener(node, False)
                self.last = given

        pieces = [[(5 * rank + place) % words for place in range(length)] for rank in range(7)]
        kinds = ['fr', 'fr', 'fr', 'code', 'code', 'code', 'code']
        before, after, told = Model(False), Model(True), []
        with mock.patch.object(comparing.room, 'hold', lambda _: 1 << 20):
            comparing.noted(before, pieces, self.path, 'cpu')
            found = comparing.compared(after, pieces, kinds, self.path, 'cpu', lambda *read: told.append(read))
            same = comparing.compared(before, pieces, kinds, self.path, 'cpu', print)
            with self.assertRaises(ValueError):
                comparing.compared(after, pieces[:5], kinds, self.path, 'cpu', print)
        self.assertEqual(told[-1], (7, 7))
        self.assertEqual([found[kind]['tokens'] for kind in ('fr', 'code')], [3 * 4, 4 * 4])
        for kind in found:
            judged = [token for piece, one in zip(pieces, kinds) if one == kind for token in piece[4:]]
            lost = sum(token % 10 == 0 for token in judged)
            self.assertEqual((found[kind]['sure'], found[kind]['lost']), (sum(token % 2 == 0 for token in judged), lost))
            self.assertEqual(found[kind]['same'], len(judged) - lost)
            self.assertEqual((same[kind]['same'], same[kind]['lost']), (len(judged), 0))
            self.assertLess(abs(same[kind]['gap']), 1e-4)
        # The words that are not kept count together: that takes little from the divergence.
        both = []
        for model in (before, after):
            model.sequences = 1
            model.listener = lambda node, ask: True
            model.read(pieces[0], answers=4)
            both.append(model.last.double().log_softmax(-1))
        whole = (both[0].exp() * (both[0] - both[1])).sum(-1).mean()
        with mock.patch.object(comparing.room, 'hold', lambda _: 1):
            comparing.noted(before, pieces[:1], self.path, 'cpu')
            one = comparing.compared(after, pieces[:1], kinds[:1], self.path, 'cpu', print)['fr']['gap']
        self.assertTrue(0.7 * float(whole) < one < 1.01 * float(whole), (one, float(whole)))

    def test_whole_versions_are_read_at_once_piece_by_piece(self):
        from types import SimpleNamespace
        from unittest import mock

        from runner.factory import whole

        words, length, opened, told = 500, 8, [], []

        class Probing:
            """The answers move with what all the matrices add, and a little for the least thing."""

            def __init__(self, *_):
                pass

            def read(self, pieces, first, sizes, given):
                assert len(pieces) == opened[-1]
                tokens = torch.tensor([piece[first:] for piece in pieces]).view(-1)
                own = torch.stack([torch.randn(words, generator=torch.Generator().manual_seed(int(token))) for token in tokens])
                added = sum(size * size for size in sizes.values()) + (0.01 if sizes else 0)
                given(8 * own + added**0.5 * torch.sin(torch.arange(words) * 1.7))

        errors = {'blk.0.q.weight': {'q2': 4.0, 'q8': 0.01}, 'blk.1.q.weight': {'q2': 8.0, 'q8': 0.02}}
        versions = {'Q8': ('q8', 1), 'Q2': ('q2', 1), 'ours': ('q2', 0.5)}
        versions = {name: dict.fromkeys(errors, how) for name, how in versions.items()}
        pieces = [(kind, [7 * rank + place for place in range(length)]) for rank, kind in enumerate(['fr', 'code'] * 3 + ['fr'])]
        model = SimpleNamespace(words=words, open=lambda length, sequences: opened.append(sequences))
        with mock.patch.object(whole, 'Probing', Probing), mock.patch.object(whole, 'at_once', lambda *_: 3):
            large = lambda name, kind: errors[name][kind] ** 0.5  # noqa: E731
            found = whole.read(model, pieces, 7, whole.floor(errors) | versions, large, 'cpu', lambda *read: told.append(read))
            # Three pieces would do; they are not enough to meet as many sure tokens as it takes, then they are.
            sure = found['Q8']['sure']
            for enough, read in ((sure, 7), (1, 3)):
                with mock.patch.object(whole, 'ENOUGH', enough):
                    whole.read(model, pieces, 3, versions, large, 'cpu', lambda *read: told.append(read))
                self.assertEqual(told[-1][0], read)
        self.assertEqual((opened, told[:3]), ([3] * 3, [(3, 7), (6, 7), (7, 7)]))
        self.assertGreater(sure, 0)
        # (The pieces read twice to fill the last reading are counted once.)
        self.assertEqual({(len(one['gaps']['fr']), len(one['gaps']['code']), one['tokens']) for one in found.values()}, {(4, 3, 7 * 4)})
        gaps = [found[name]['gap'] for name in ('', 'Q8', 'ours', 'Q2')]
        self.assertEqual(gaps, sorted(gaps))
        self.assertGreater(gaps[0], 0)
        self.assertGreaterEqual(found['']['same'], found['Q2']['same'])


if __name__ == '__main__':
    unittest.main()
