"""The rows of an original, and what a rounder wants to see with them, without a card."""

import sys
import unittest
from types import SimpleNamespace

from runner.to_gguf import HERE

try:
    import torch
except ImportError:
    torch = None


def tensor(name, shape, units=1, share=1.0):
    """A tensor of 16-bit numbers that lies in a file by so many parts."""
    from runner.factory.disk import Leaf
    from runner.factory.original import Stored, Tensor

    rows, columns = 1, shape[-1]
    for side in shape[:-1]:
        rows *= side
    each = rows // units
    leaves = [Leaf('file', 1000 + part * each * columns * 2, each * columns * 2, 'BF16', (each, columns)) for part in range(units)]
    return Tensor(name, shape, 'BF16', [Stored(leaf) for leaf in leaves], share)


@unittest.skipIf(torch is None, 'torch is required')
class FactoryOriginalTest(unittest.TestCase):
    def setUp(self):
        # (The types are named and measured by llama.cpp's own library, which is only on the path of the converter.)
        sys.path.insert(1, str(HERE / 'gguf-py'))
        self.addCleanup(sys.path.remove, str(HERE / 'gguf-py'))

    def test_a_piece_takes_what_fits_and_does_not_cut_an_expert_it_can_hold(self):
        experts = tensor('experts', (8, 16, 32), units=8)
        row, expert = 64, 1024
        self.assertEqual(experts.next(0, 3 * expert + 5 * row), 48)
        self.assertEqual(experts.next(0, 5 * row), 5)
        # (Begun in the middle of one, it stops at its end.)
        self.assertEqual(experts.next(5, 11 * row + expert + 3 * row), 32)
        self.assertEqual(experts.next(0, 1), 1)
        self.assertEqual(experts.next(0, 10**9), 128)
        self.assertEqual(experts.size(5, 48), 43 * row)

    def test_the_same_rows_are_computed_together_whatever_the_work_was_cut_in(self):
        from runner.factory.original import LOT
        from runner.factory.rounding import replay

        many = tensor('experts', (3 * LOT, 16, 32), units=3 * LOT)
        lot, row = 16 * LOT, 64
        # A piece holds whole lots of experts when it can, and what was cut is gone on with from the start of one.
        self.assertEqual([many.next(0, (lot + 40) * row), many.next(lot, 5 * lot * row), many.next(0, 40 * row)], [lot, 3 * lot, 32])
        self.assertEqual([many.again(at) for at in (0, lot - 1, lot + 20, 3 * lot - 1)], [0, 0, lot, 2 * lot])
        self.assertEqual(tensor('one', (40, 32)).again(33), 33)
        # The rows of a matrix go by lots counted from its first one; a cut one is filled with nothing.
        whole = replay.TOGETHER
        self.assertEqual(replay.lots(0, 2 * whole + 7, 2 * whole + 7), (0, 0, [whole, whole, 7]))
        self.assertEqual(replay.lots(whole + 3, 10, 4 * whole), (3, whole - 13, [whole]))
        self.assertEqual(replay.lots(whole - 1, whole + 3, 2 * whole + 7), (whole - 1, 5, [whole, whole, 7]))

    def test_the_rows_judged_stand_for_all_of_them_and_for_every_expert(self):
        from runner.factory.original import sampled

        experts = tensor('experts', (8, 512, 2048), units=8)
        few = sampled(experts, 8 * 16 * 2048)
        self.assertEqual((few.shape, few.per_slice), ((8, 16, 2048), 16))
        self.assertAlmostEqual(few.share, 16 / 512)
        for expert in range(8):
            leaves = [unit.leaf for unit in few.units if 0 <= unit.leaf.offset - experts.units[expert].leaf.offset < 512 * 4096]
            self.assertEqual(sum(leaf.size for leaf in leaves), 16 * 4096)
        # One that is small enough is judged whole.
        self.assertIs(sampled(experts, 1 << 30), experts)
        plain = sampled(tensor('plain', (100_000, 256)), 256 * 1000)
        ranks = [(unit.leaf.offset - 1000) // 512 for unit in plain.units]
        self.assertGreaterEqual(plain.rows, 1000)
        # (Eight runs, one in each eighth of the rows.)
        self.assertEqual(sorted({rank * 8 // 100_000 for rank in ranks}), list(range(8)))

    def test_a_rounder_asks_for_what_each_matrix_hears(self):
        from runner.factory.rounders import Part, Replayed
        from runner.factory.rounding.types import Type

        named = {
            'gate': tensor('gate', (4, 8, 256)),
            'up': tensor('up', (4, 8, 256)),
            'down': tensor('down', (4, 256, 8 * 32)),
            'q': tensor('q', (64, 256)),
            'k': tensor('k', (32, 256)),
        }
        groups = {'gate': 'gate', 'up': 'gate', 'q': 'q', 'k': 'q'}
        recipe = {'down': ['MUL', ['SILU', ['MATRIX', 'gate']], ['MATRIX', 'up']]}
        held = {'heard.gate', 'routes.gate', 'together.q'}
        about = {'groups': groups, 'recipe': recipe, 'words': 'k'}
        heard = SimpleNamespace(about=about, holds=held.__contains__, source=lambda name: tensor(name, (10, 4)))
        rounder, four, eight = Replayed(heard, None, named, (1.0, 0.3)), Type('q4_K'), Type('q8_0')

        def asked(name, kind, first, stop):
            return [(one.name, *rows) for one, *rows in rounder.aids(named[name], kind, first, stop)]

        self.assertEqual(asked('q', four, 0, 10), [('together.q', 0, 10)])
        # (Eight bits lose nothing to speak of: they are rounded without what it hears.)
        self.assertEqual(asked('q', eight, 0, 10), [])
        self.assertEqual(asked('gate', four, 8, 16), [('heard.gate', 0, 10), ('routes.gate', 0, 10)])
        # What the last matrix of the experts 1 and 2 hears comes from the first ones of the same experts.
        self.assertEqual(asked('down', four, 300, 700)[2:], [('gate', 8, 24), ('up', 8, 24)])
        self.assertEqual(rounder.weighs(named['down'], four), 1 + 2 * 8 / 256)
        self.assertEqual(rounder.weighs(named['q'], four), 1)
        # What is added to the diagonal: the fewer tokens told of its columns, the more; and otherwise for the matrix that gives the words.
        shares = [rounder._share(named[name], tokens) for name, tokens in (('q', 256), ('q', 4 * 256), ('k', 4 * 256))]
        self.assertEqual(shares, [1.0, 0.5, 0.15])
        # Those that hear the same and go to the same type are rounded together.
        parts = [Part(named[name], kind, torch.empty(rows, 256), 0, None) for name, kind, rows in (('q', four, 64), ('k', four, 32), ('q', eight, 64), ('gate', four, 16), ('up', four, 16))]
        together = [[part.source.name for part in alike] for alike in rounder._alike(parts)]
        self.assertEqual(together, [['q', 'k'], ['q'], ['gate', 'up']])

    def test_what_an_expert_hears_is_made_as_the_engine_makes_it(self):
        from runner.factory.rounders import Replayed, _called

        torch.manual_seed(0)
        heard, routes = torch.randn(20, 6), torch.randint(0, 4, (20, 2), dtype=torch.int16)
        routes[:, 1] = (routes[:, 0] + 1) % 4
        called = _called(routes, 5, 6)
        for expert in range(4):
            self.assertEqual(called(expert).tolist(), (routes == expert).any(1).nonzero().view(-1).tolist())
        # (The last one was never called: it is given what the whole layer read.)
        self.assertEqual(called(4).tolist(), list(range(20)))

        def of(expert):
            return heard[called(expert)]

        gate, up = torch.randn(5, 3, 6), torch.randn(5, 3, 6)
        named = {'gate': tensor('gate', (5, 3, 6)), 'up': tensor('up', (5, 3, 6))}
        rounder = Replayed(SimpleNamespace(about={}, holds=lambda _: False), None, named, (1.0, 1.0))
        # (The rows seen are those of the experts from 1 on.)
        seen = {'gate': gate[1:].reshape(-1, 6), 'up': up[1:].reshape(-1, 6)}
        made = rounder._through(['MUL', ['SILU', ['MATRIX', 'gate']], ['MATRIX', 'up']], of, seen, 1)
        wanted = torch.nn.functional.silu(of(2) @ gate[2].T) * (of(2) @ up[2].T)
        self.assertTrue(torch.allclose(made(2), wanted))

    def test_a_kind_of_text_counts_as_much_as_it_is_said_to(self):
        from runner.factory.hearing import Called, Noted, Together, whole

        class Writer(dict):
            put = dict.__setitem__

        torch.manual_seed(0)
        heard, counts, wanted = torch.randn(3, 40, 64), (0.5, 0.5, 2.0), Writer()
        together, called, noted = Together(64, torch.device('cpu')), Called(64, 3, torch.device('cpu')), Noted(64, torch.device('cpu'))
        routes = torch.zeros(40, 1, dtype=torch.long)
        for piece, count in zip(heard, counts):
            each = torch.full((40,), count)
            together.add(piece, each)
            noted.add(piece, each)
            # (Every token goes to the first expert, and to the second those of the last piece.)
            called.add(piece[:, None], torch.cat([routes, routes + 1], 1) if count == 2 else routes, each)
        together.write('all', wanted)
        called.write('experts', wanted)
        noted.write('few', wanted)
        weighted = sum(count * piece.T @ piece for piece, count in zip(heard, counts)) / (3 * 40)
        self.assertTrue(torch.allclose(whole(wanted['together.all'].view(-1), wanted['squares.all'].view(-1)), weighted, atol=1e-3))
        for name in ('all', 'few', 'experts'):
            self.assertTrue(torch.allclose(wanted[f'squares.{name}'][0], weighted.diagonal(), rtol=1e-5))
            self.assertTrue(torch.allclose(wanted[f'means.{name}'][0], wanted['means.all'][0], atol=1e-6))
        self.assertTrue(torch.allclose(wanted['squares.experts'][1], heard[2].square().mean(0), rtol=1e-5))
        # Of the tokens, two thirds of what counts called the second expert; none called the last one.
        self.assertTrue(torch.allclose(wanted['calls.experts'], torch.tensor([1.0, 2 / 3, 0.0])))
        self.assertEqual((called.seen.tolist(), wanted['squares.experts'][2].tolist()), ([120, 40, 0], [1.0] * 64))

    def test_what_does_not_fit_is_heard_at_another_reading(self):
        from unittest import mock

        from runner.factory import room
        from runner.factory.hearing import Called, Hearing, Noted, size_of

        wanted = {'a': (256, 1, 256), 'b': (256, 1, 256), 'c': (128, 1, 256), 'experts': (64, 16, 256), 'huge': (4096, 1, 4096)}
        # (A card gives by blocks: those little sums take one each.)
        wanted, alone = wanted | {'flat': (2048, 1, 200), 'beside': (2048, 1, 20)}, room.BLOCK + 8 * 256
        hearing = Hearing(SimpleNamespace(engine=None), wanted, ['card'])
        hearing.calls['experts'], hearing.group = 2, {name: name for name in wanted} | {'beside': 'flat'}
        hearing._per_token['experts'] = 2
        # (Two matrices that hear the same and have few rows, even together: only their notes are taken.)
        sizes = [hearing._size(name) for name in ('a', 'experts', 'flat')]
        self.assertEqual((sizes, hearing._sort('flat')), ([alone, Called.size(64, 16), 16 * 2048], Noted))
        # Two blocks of a card have room, beside what the work takes of a piece of 512 tokens: those of the experts, of two matrices, or of one;
        # the one that no card holds is left out.
        with mock.patch('runner.factory.room.hold', lambda _: room.SMALL + hearing._aside('huge', 512) + 2 * alone + 10):
            parts = hearing._parts([name for name in wanted if name not in ('flat', 'beside')], 512)
        self.assertEqual([sorted(part) for part in parts], [['experts'], ['a', 'b'], ['c']])
        # Beside the sums: what a matrix reads and as much as it counts, once for each expert of a token; or its half to be written.
        self.assertEqual([hearing._aside(name, 1 << 13) for name in ('a', 'experts')], [2 * 4 * 256 << 13, 2 * 4 * 64 * 2 << 13])
        self.assertEqual(hearing._aside('huge', 512), room.taken(2 * size_of(4096)))

    def test_every_part_is_gauged_and_first_tokens_count_for_nothing(self):
        from runner.factory.hearing import Hearing

        names = [f'blk.{layer}.{part}.weight' for layer in range(6) for part in ('q', 'up')] + ['words.weight', 'blk.0.few.weight']
        wanted = {name: (256, 1, 8 if 'few' in name else 256) for name in names}
        hearing = Hearing(SimpleNamespace(engine=None, words=1000), wanted, [], unsettled=2)
        hearing.group = {name: name for name in names}
        self.assertEqual(hearing._to_gauge(), ['blk.1.q.weight', 'blk.4.q.weight', 'blk.1.up.weight', 'blk.4.up.weight', 'words.weight'])
        hearing._length, hearing._counts = 4, [0.5, 2.0]
        self.assertEqual(hearing._each(None, 0).tolist(), [[0.5] * 4, [2.0] * 4])
        self.assertEqual(hearing._each(None, 2).tolist(), [[0, 0, 0.5, 0.5], [0, 0, 2.0, 2.0]])

    def test_what_carrying_the_errors_on_gains_is_only_asked_of_what_it_can_round(self):
        from runner.factory import gauging
        from runner.factory.hearing import BESIDE, Hearing, Together

        # (Qwen2.5-0.5B hears 896 numbers in its attention, Gemma 3 1B 1152, GLM-4-9B 13 696 in the second half of its layers.)
        wanted = {f'blk.{layer}.{part}.weight': (columns, 1, columns) for layer in range(4) for part, columns in (('q', 896), ('up', 1152), ('down', 1024))}
        hearing = Hearing(SimpleNamespace(engine=None, words=1000), wanted, [])
        hearing.group = {name: name for name in wanted}
        self.assertEqual(hearing._to_gauge(), ['blk.1.down.weight', 'blk.3.down.weight'])
        hearing.group = {name: name for name in wanted if 'down' not in name}
        self.assertEqual(hearing._to_gauge(), [])

        class Writer(dict):
            put = dict.__setitem__

        # What is asked of the others can be answered.
        torch.manual_seed(0)
        kept, texts = Writer(), torch.randn(400, 1024)
        for name, some in (('down', texts), ('down' + BESIDE, texts[:80])):
            added = Together(1024, torch.device('cpu'))
            added.add(some, torch.ones(len(some)))
            added.write(name, kept)
        heard = SimpleNamespace(small=kept.get, about={'groups': {'down': 'down'}, 'beside': {'down': 0.2}})
        self.assertEqual((gauging.gauged(heard), gauging._together(heard, 'down', 'cpu').shape), (['down'], (1024, 1024)))

    def test_the_graph_says_which_matrix_gives_the_words(self):
        from runner.factory.hearing import Hearing

        def node(op, name=b'', weight=None):
            source = SimpleNamespace(contents=SimpleNamespace(name=weight, type=1, ne=(8, 2, 5, 1))) if weight else None
            return SimpleNamespace(op=op, name=name, src=[source, source])

        engine = SimpleNamespace(routed='routed', product='product', lookup='lookup')
        for last in ([node('product', b'result_output', b'table')], [node('product', weight=b'table'), node('scale', b'result_output')]):
            hearing = Hearing(SimpleNamespace(engine=engine), {'table': (8, 1, 8), 'q': (8, 1, 8)}, [])
            for one in [node('lookup', weight=b'table'), node('product', weight=b'q'), *last]:
                self.assertFalse(hearing._asked(one))
            self.assertEqual((hearing.words, hearing.tables), ('table', ['table']))

    def test_the_graph_says_how_the_last_matrix_of_an_expert_hears(self):
        from runner.factory.hearing import Hearing, matrices

        def node(what, *sources, name=b'', ne=(8, 2, 5, 1), offset=0):
            sources = [SimpleNamespace(contents=one) for one in sources] + [None] * (10 - len(sources))
            nb = [4, 4 * 16, 4 * 16 * 2, 4 * 16 * 10]
            return SimpleNamespace(what=what, src=sources, name=name, ne=ne, nb=nb, view_offs=offset, op='routed' if what == 'MUL_MAT_ID' else what)

        engine = SimpleNamespace(what=lambda one: one.what, routed='routed', product='product')
        hearing = Hearing(SimpleNamespace(engine=engine), {}, [])
        hearing.group = dict.fromkeys(('gate', 'up', 'both'), 'gate')
        gate, up = (node('MUL_MAT_ID', node('NONE', name=name)) for name in (b'gate', b'CUDA0#up#0'))
        made = hearing._made(node('RESHAPE', node('SWIGLU', gate, up)))
        self.assertEqual(made, ('MUL', ('SILU', ('MATRIX', 'gate')), ('MATRIX', 'up')))
        self.assertEqual(matrices(made), ['gate', 'up'])
        self.assertEqual(hearing._made(node('MUL', node('GELU', gate), up)), ('MUL', ('GELU', ('MATRIX', 'gate')), ('MATRIX', 'up')))
        # One matrix for the two: each half of what comes out of it.
        both = node('MUL_MAT_ID', node('NONE', name=b'both'), ne=(16, 2, 5, 1))
        halves = node('VIEW', both), node('VIEW', both, offset=32)
        made = hearing._made(node('SWIGLU', *halves))
        self.assertEqual(made, ('MUL', ('SILU', ('PART', ('MATRIX', 'both'), 0, 8)), ('PART', ('MATRIX', 'both'), 8, 16)))
        self.assertEqual(matrices(made), ['both'])
        # Anything else, or a matrix that is not of the experts: nothing is said.
        self.assertIsNone(hearing._made(node('SCALE', gate)))
        self.assertIsNone(hearing._made(node('MUL', gate, node('MUL_MAT_ID', node('NONE', name=b'other')))))

    def test_how_errors_are_carried_on_makes_the_numbers_again(self):
        from runner.factory.hearing import size_of, spans, whole, written
        from runner.factory.rounding import replay

        torch.manual_seed(0)
        heard = torch.randn(3, 400, 600) * torch.logspace(0, -1.5, 600)
        # (The last expert was never called.)
        heard[2] = 0
        numbers = heard.mT @ heard / 400
        follow, left = replay.cleaned(numbers.clone(), 1.0)
        self.assertTrue(bool((follow.tril(-1) == 0).all()) and bool((follow.diagonal(dim1=-2, dim2=-1) == 1).all()))
        wanted = numbers + torch.eye(600) * numbers.diagonal(dim1=-2, dim2=-1).mean(-1).clamp_min(1e-30)[:, None, None]
        self.assertTrue(torch.allclose((follow * left[:, None]) @ follow.mT, wanted, atol=1e-6))
        # Numbers lost in their own noise do not factor as they are: more is added to the diagonal until they do. Nothing helps those that
        # are none.
        lost = torch.full((1, 4, 4), 3.0) - 2 * torch.eye(4)
        self.assertRaises(replay.Unfit, replay.cleaned, lost.clone(), 0.1)
        follow, left = replay.surely(lost.clone, 0.1)
        self.assertTrue(torch.allclose((follow * left[:, None]) @ follow.mT, lost + 6.4 * torch.eye(4), atol=1e-5))
        self.assertRaises(replay.Unfit, replay.surely, lambda: lost * float('nan'), 0.1)
        # The half that is kept, in 16 bits, gives both: to two ten-thousandths of the size of its two columns.
        numbers[0][:, 7] = numbers[0][7] = 0
        bands = torch.cat([numbers[0][:stop, first:stop].reshape(-1) for first, stop in spans(600)])
        self.assertEqual(len(bands), size_of(600))
        kept, squares = written(bands, 600)
        self.assertEqual((kept.dtype, squares.tolist()), (torch.float16, numbers[0].diagonal().tolist()))
        found, sizes = whole(kept, squares), squares.sqrt()[:, None] * squares.sqrt()
        self.assertTrue(bool(((found - numbers[0]).abs() <= 2.6e-4 * sizes + 1e-12).all()))


if __name__ == '__main__':
    unittest.main()
