"""The scales that learn from the answers of the original (runner.factory.tuning): what the bytes say, what goes through a matrix and back,
where a calculation is cut, what is gained, and when it stops."""

import gc
import itertools
import math
import os
import re
import sys
import tempfile
import time
import types
import unittest
from pathlib import Path
from unittest import mock

from runner.to_gguf import HERE

try:
    import torch
except ImportError:
    torch = None

ON_CARD = torch is not None and torch.cuda.is_available()


def packed(name, count, seed=0):
    """Blocks of this type, any bytes but for their scales, that are what scales are."""
    from runner.factory.rounding import reading
    from runner.factory.rounding.types import Type

    made = torch.Generator().manual_seed(seed)
    blocks = torch.randint(0, 256, (count, Type(name).bytes), dtype=torch.uint8, generator=made)
    for at in reading.places(name):
        blocks[:, at : at + 2] = (torch.rand(count, 1, generator=made) * 0.1 + 0.001).half().view(torch.uint8)
    return blocks


def seen(shape, kind):
    """A matrix as the calculation shows it."""
    from runner.factory.rounding.types import Type

    return types.SimpleNamespace(type=Type(kind).number, shape=shape, here=None)


@unittest.skipUnless(ON_CARD, 'an NVIDIA card is required')
class TuningOnCardTest(unittest.TestCase):
    def setUp(self):
        sys.path.insert(0, str(HERE / 'gguf-py'))
        self.addCleanup(sys.path.remove, str(HERE / 'gguf-py'))
        self.card = torch.device('cuda', 0)

    def matrix(self, kind, experts, rows, columns):
        from runner.factory.rounding.types import Type
        from runner.factory.tuning.matrix import Matrix

        blocks = packed(kind, experts * rows * columns // Type(kind).block).to(self.card)
        return Matrix('one', seen((1, experts, rows, columns), kind), types.SimpleNamespace(numbers=lambda *_: blocks))

    def test_bytes_say_what_gguf_reads(self):
        from gguf import GGMLQuantizationType, quants
        from runner.factory.rounding import reading
        from runner.factory.rounding.types import Type

        for name in reading.SCALE:
            blocks, own = packed(name, 300), GGMLQuantizationType[name.upper()]
            read = lambda some: torch.from_numpy(quants.dequantize(some.numpy(), own).copy()).view(len(some), -1)  # noqa: B023, E731
            found = reading.numbers(Type(name), blocks.to(self.card)).cpu()
            self.assertTrue(torch.equal(found, read(blocks)), name)
            # Each scale is told how the loss follows it: what is told to the weights, on what they owe to it.
            told, out = torch.randn_like(found), torch.zeros(len(blocks), len(reading.places(name)), device=self.card)
            reading.pulls(Type(name), blocks.to(self.card), told.to(self.card), out)
            parts = [found]
            if name in reading.LEAST:
                most = blocks.clone()
                most[:, reading.LEAST[name] : reading.LEAST[name] + 2] = 0
                parts = [read(most), found - read(most)]
            wanted = torch.stack([(told * part).sum(1) for part in parts], 1)
            self.assertTrue(torch.allclose(out.cpu(), wanted, rtol=1e-3, atol=float(wanted.abs().max()) * 1e-5), name)

    def test_what_goes_through_a_matrix_comes_back(self):
        from runner.factory.tuning.products import Through

        for kind in ('q4_k', 'iq2_s', 'q8_0'):
            matrix, heard = self.matrix(kind, 1, 24, 512), torch.randn(1, 1, 40, 512, device=self.card, requires_grad=True)
            pull, back = torch.zeros(matrix.first.shape, device=self.card), torch.randn(1, 1, 40, 24, device=self.card)
            Through.apply(heard, matrix, pull).backward(back)
            weights = self.same(matrix, heard, lambda weights, one: one @ weights[0].T, back)
            whole = (weights.grad * weights.detach()).reshape(-1, matrix.kind.block).sum(1)
            self.assertTrue(torch.allclose(pull.sum(1), whole, rtol=1e-2, atol=1e-3 * float(whole.abs().max())), kind)

    def test_each_token_goes_through_its_experts(self):
        from runner.factory.tuning import products

        # (Some that no token calls; all at once, or a few at a time; what they read, once for all or each its own.)
        routes = torch.randint(0, 30, (50, 3), device=self.card) + (torch.arange(50, device=self.card)[:, None] % 2)
        for calls, held in ((1, products.NUMBERS), (3, products.NUMBERS), (3, 1 << 14)):
            matrix, heard = self.matrix('iq3_s', 35, 16, 256), torch.randn(1, 50, calls, 256, device=self.card, requires_grad=True)
            back = torch.randn(1, 50, 3, 16, device=self.card)
            with mock.patch.object(products, 'NUMBERS', held):
                products.Routed.apply(heard, routes, matrix).backward(back)
            each = lambda weights, one: torch.einsum('tcij,tcj->tci', weights[routes], one[0].expand(50, 3, 256))[None]  # noqa: E731
            self.same(matrix, heard, each, back)

    def same(self, matrix, heard, through, back):
        """What comes back is what PyTorch alone gives, on the weights as numbers. Gives these, with what they were told."""
        weights, one = matrix.numbers(slice(None)).requires_grad_(), heard.detach().clone().requires_grad_()
        through(weights, one).backward(back)
        self.assertTrue(torch.allclose(heard.grad, one.grad, rtol=1e-3, atol=1e-3 * float(one.grad.abs().max())), matrix.kind)
        return weights

    def test_a_matrix_that_stays_in_its_file_is_the_same(self):
        from runner.factory.disk import Leaf
        from runner.factory.rounding.types import Type
        from runner.factory.tuning.matrix import Matrix
        from runner.factory.tuning.products import Through

        blocks = packed('q4_k', 24 * 512 // 256)
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'version'
            path.write_bytes(b'the head' + blocks.numpy().tobytes())
            engine = types.SimpleNamespace(numbers=lambda *_: blocks.to(self.card))
            leaf = Leaf(str(path), 8, blocks.numel(), 'q4_k', (24, 512))
            near, far = (Matrix('one', seen((1, 1, 24, 512), 'q4_k'), engine, where) for where in (None, leaf))
            moves = 0.1 * torch.randn_like(near.first)
            told, back = torch.randn(1, 1, 40, 512, device=self.card), torch.randn(1, 1, 40, 24, device=self.card)
            for moved in (False, True):
                if moved:
                    near.move(moves.to(self.card))
                    far.move(moves.to(self.card))
                given = []
                for one in (near, far):
                    one.bring(self.card)
                    heard, pull = told.clone().requires_grad_(), torch.zeros(one.first.shape, device=self.card)
                    out = Through.apply(heard, one, pull)
                    out.backward(back)
                    given.append((out.detach(), heard.grad, pull, one.written().cpu()))
                    one.leave()
                self.assertTrue(all(torch.equal(a, b) for a, b in zip(*given)), moved)
                # (Its file is only read, and the copy a card made of it goes by its scales of now.)
                copy = blocks.to(self.card)
                far.patch(copy)
                self.assertTrue(torch.equal(copy.cpu(), given[1][3]))
                self.assertEqual(path.read_bytes()[8:], blocks.numpy().tobytes())
            # (What the file holds cannot go on Windows while something looks at it: the way back does too.)
            del near, far, one, out
            gc.collect()

    def test_a_matrix_moves_where_the_engine_reads_it(self):
        matrix = self.matrix('q5_k', 1, 8, 256)
        before = matrix.numbers()
        matrix.move(torch.full_like(matrix.first, math.log(1.25)))
        self.assertTrue(torch.allclose(matrix.numbers(), 1.25 * before, atol=1e-3 * float(before.abs().max())))
        matrix.move(torch.zeros_like(matrix.first))
        self.assertTrue(torch.equal(matrix.numbers(), before))


@unittest.skipIf(torch is None, 'torch is required')
class TuningTest(unittest.TestCase):
    def setUp(self):
        sys.path.insert(0, str(HERE / 'gguf-py'))
        self.addCleanup(sys.path.remove, str(HERE / 'gguf-py'))

    def test_what_is_kept_of_answers_says_how_far_others_are(self):
        from runner.factory import answers

        torch.manual_seed(0)
        said, other = torch.randn(70, 1000) * 3, torch.randn(70, 1000) * 3
        before = answers.kept(said, torch.device('cpu'))
        self.assertEqual([one.shape for one in before], [(70, answers.KEPT), (70, answers.KEPT), (70,)])
        self.assertLess(float(answers.gap(said.log_softmax(-1), *before).abs().max()), 1e-5)
        # The words left out, taken as one, hide a little of it: never the other way round.
        whole = torch.nn.functional.kl_div(other.log_softmax(-1), said.log_softmax(-1), log_target=True, reduction='none').sum(-1)
        found = answers.gap(other.log_softmax(-1), *before)
        self.assertTrue(bool((found <= whole + 1e-4).all()) and float(found.sum()) > 0.9 * float(whole.sum()))
        # A word that takes all the chances leaves nothing to the others, and nothing that is not a number.
        sure = torch.full((1, 1000), -1e4)
        sure[0, 7] = 0
        self.assertTrue(bool(answers.gap(other[:1].log_softmax(-1), *answers.kept(sure, torch.device('cpu'))).isfinite().all()))

    def test_a_state_that_fades_is_found_at_once(self):
        from runner.factory.tuning.operations import OPERATIONS

        torch.manual_seed(0)
        pieces, tokens, heads, d = 2, 12, 4, 6
        asks, keys = torch.randn(pieces, tokens, 2, d), torch.randn(pieces, tokens, 2, d)
        values, gates = torch.randn(pieces, tokens, heads, d), -torch.rand(pieces, tokens, heads, 1)
        betas, state = torch.rand(pieces, tokens, heads, 1), torch.randn(pieces, heads, d, d)
        node = types.SimpleNamespace(what='GATED_DELTA_NET', settings=(1,), shape=(1, 1, pieces * (tokens + d), heads * d))
        said = OPERATIONS['GATED_DELTA_NET'](node, asks, keys, values, gates, betas, state).reshape(-1)[: pieces * tokens * heads * d]
        # One token after another, as the engine's own calculation goes.
        wanted, held = [], state.clone()
        for t in range(tokens):
            k, q = (one[:, t].repeat(1, heads // 2, 1) for one in (keys, asks))
            held = held * gates[:, t, :, :, None].exp()
            left = (values[:, t] - (held @ k[..., None])[..., 0]) * betas[:, t]
            held = held + left[..., None] * k[..., None, :]
            wanted.append((held @ q[..., None])[..., 0] / math.sqrt(d))
        self.assertTrue(torch.allclose(said.view(pieces, tokens, heads, d), torch.stack(wanted, 1), atol=1e-4))

    def test_it_is_cut_where_one_tensor_goes_through(self):
        from runner.factory.tuning.calculation import Calculation, cuts

        def tensor(key, what='NONE', sources=(), name='', root=None):
            about = {'key': key, 'what': what, 'sources': list(sources), 'name': name, 'root': root or key, 'whole': root is None}
            return types.SimpleNamespace(**about, live=(), kept=False, copied=None)

        # Two layers: a norm, a matrix, added to what came in; between them, something no matrix has a hand in.
        enters, mask = tensor(1), tensor(2)
        first, second = tensor(10, name='blk.0.weight'), tensor(11, name='blk.1.weight')
        a = tensor(20, 'MUL_MAT', [first, enters])
        b = tensor(21, 'ADD', [a, enters])
        aside = tensor(22, 'SCALE', [mask])
        seen_ = tensor(23, 'VIEW', [b], root=21)
        c = tensor(24, 'RMS_NORM', [seen_])
        d = tensor(25, 'MUL_MAT', [second, c])
        e = tensor(26, 'ADD', [d, b])
        out = tensor(27, 'ADD', [e, aside])
        calculation = Calculation(None)
        calculation.nodes = [a, b, aside, seen_, c, d, e, out]
        nodes = calculation.follow({'blk.0.weight', 'blk.1.weight'}, bool)
        self.assertEqual([node.key for node in nodes], [20, 21, 24, 25, 26, 27])
        self.assertEqual([(place, one.key) for place, one in cuts(nodes)], [(1, 20), (2, 21), (5, 26)])
        self.assertEqual(calculation.follow({'blk.1.weight'}, bool), [d, e, out])
        # What cannot be gone through backwards is taken as it is found.
        self.assertEqual(calculation.follow({'blk.0.weight', 'blk.1.weight'}, lambda what: what != 'RMS_NORM'), [a, b, d, e, out])

    def test_what_another_card_reads_is_what_the_first_one_found(self):
        from runner.factory.tuning.calculation import Calculation, Seen

        def tensor(key, sources=(), name='', copied=None, shift=0, what='MUL_MAT'):
            one = Seen.__new__(Seen)
            one.key, one.name, one.what, one.root, one.offset, one.copied = key, name, what, key, shift, copied
            return one

        def node(key, name, *sources):
            from runner.factory.tuning.calculation import Node

            one = Node.__new__(Node)
            one.key, one.name, one.what, one.root, one.offset, one.copied = key, name, 'MUL_MAT', key, 0, None
            one.sources, one.live, one.kept = list(sources), (), False
            return one

        weights = [tensor(rank, name=f'blk.{rank}.weight', what='NONE') for rank in range(2)]
        # The second layer is on another card: it reads the copies the engine made there, of what the first gave, and of a mask.
        first = node(10, 'out-0', weights[0], tensor(2, name='in', what='NONE'))
        given, mask = tensor(11, name='out-0', copied='out-0', shift=3, what='NONE'), tensor(12, name='mask', copied='mask', what='NONE')
        last = node(13, 'out-1', weights[1], given, mask)
        calculation = Calculation(None)
        calculation.nodes = [first, last]
        self.assertEqual(calculation.follow({'blk.0.weight', 'blk.1.weight'}, bool), [first, last])
        self.assertEqual((last.live, given.root, given.offset, mask.root), ((False, True, False), 10, 3, 12))

    def test_the_average_of_the_places_is_as_good_whenever_it_stops(self):
        from runner.factory.tuning.learning import Learner

        # (Scales that would go down to a place, and are told of it with a lot of noise.)
        torch.manual_seed(0)
        put = {}
        about = {'first': torch.zeros(500, 1), 'bytes': torch.zeros(1), 'bits': 2.0}
        one = types.SimpleNamespace(**about, move=lambda moves: put.update(at=moves.clone()))
        learner, there = Learner({'one': one}), 0.01 * torch.randn(500, 1)
        far = lambda: float((put['at'] - there).square().mean())  # noqa: E731
        for step in range(1, 201):
            learner.step('one', put.get('at', one.first) - there + 0.02 * torch.randn(500, 1), 1.0)
            if step == 100:
                learner.on_average()
                learner.hold()
                half = far()
                learner.on_their_way()
        on_their_way = far()
        learner.on_average()
        self.assertLess(far(), on_their_way / 2)
        learner.settle()
        self.assertAlmostEqual(far(), half, places=7)
        # Two bits more: the same thing told, it goes four times less far.
        moves = []
        for bits in (2.0, 4.0):
            one.bits = bits
            Learner({'one': one}).step('one', torch.ones(500, 1), 1.0)
            moves.append(float(put['at'][0]))
        self.assertAlmostEqual(moves[0], 4 * moves[1], places=7)

    def test_it_says_what_it_gained_and_what_is_to_come(self):
        from runner.factory.tuning.gains import SURE, Gains

        after = lambda step: 1.5 * (1 - 0.02 * math.log1p(step / 2))  # noqa: E731
        gains = Gains(1.5, 100, 400)
        for step in range(10, 10 * SURE, 10):
            self.assertTrue(gains.add(step, after(step)))
        self.assertEqual(gains.told(35, 1.5)['coming'], [])
        gains.add(10 * SURE, after(10 * SURE))
        told = gains.told(10 * SURE + 2, 1.5)
        self.assertEqual((told['step'], told['most'], told['ends'], told['pace']), (10 * SURE + 2, 400, 100, 1.5))
        self.assertAlmostEqual(told['gains'][-1][1], 0.02 * math.log1p(5 * SURE), places=3)
        self.assertEqual(told['coming'][-1][0], 400)
        self.assertAlmostEqual(told['coming'][-1][1], 0.02 * math.log1p(200), places=2)
        # Worse than it was: what is kept is the best.
        self.assertFalse(gains.add(60, 1.6))
        self.assertEqual((gains.told(60, 1.5)['gains'][-1][1], gains.ends), (told['gains'][-1][1], 100))
        # Nothing at all, time after time: it does not go on.
        none = Gains(1.5, 100, 400)
        self.assertFalse(any(none.add(10 * rank, 1.6) for rank in range(1, SURE + 1)))
        self.assertEqual((none.ends, none.best, {gained for _, gained in none.coming()}), (10 * SURE, 0, {0}))

    def test_it_stops_when_it_is_told_to_and_keeps_the_best(self):
        from runner.factory.tuning import lessons, tuner

        class Lessons(lessons.Lessons):
            def __init__(self):
                self.learnt, self._mixing = list(range(21)), None

            def _mixed(self, ranks):
                return ranks[::-1]

        class Tuner(tuner.Tuner):
            """One whose loss goes down with its steps, but for the last ones."""

            def __init__(self, worse, until):
                self.steps, self.worse, self.until, self.kept, self.read = 0, worse, until, [], []
                self.lessons = Lessons()
                self.learner = types.SimpleNamespace(on_average=int, on_their_way=int, settle=int, hold=lambda: self.kept.append(self.steps))

            def _step(self, step, ranks):
                self.steps = step
                self.read.append(ranks)

            def loss(self):
                return 1.0 + 0.1 * (self.steps - self.worse) if self.steps > self.worse else 1 / (1 + self.steps)

        def learnt(worse=99, until=lambda: None):
            one, told = Tuner(worse, until), []
            # (It looks at each step: learning takes no time here.)
            with mock.patch.object(tuner, 'LOOKS', 0):
                gained = one.learn(lambda what, where: told.append(where['step']))
            return one, told[-1], gained

        # Told nothing, it goes once over the pieces, two at a time.
        one, last, gained = learnt()
        self.assertEqual((last, one.kept[-1], one.read[0], one.read[-1]), (10, 10, (0, 1), (18, 19)))
        self.assertAlmostEqual(gained, 1 - 1 / 11)
        # Told to stop now, or later, it does; never past a few times. It keeps what it was at its best.
        self.assertEqual(learnt(until=lambda: 0)[1], 1)
        one, last, _ = learnt(worse=7, until=lambda: 12)
        self.assertEqual((last, one.kept[-1], one.read[10]), (12, 7, (20, 19)))
        self.assertEqual(learnt(until=lambda: 1000)[1], 10 * lessons.TIMES)

    def version(self, folder, layers=8, experts=0):
        """A small version of a model: its words, and layers of three matrices, one of which is read by its rows."""
        from runner.factory import container

        path, matrix = Path(folder) / 'version.gguf', torch.zeros(64, 32)
        tensors = [('token_embd.weight', torch.zeros(100, 32)), ('output.weight', torch.zeros(100, 32))]
        for layer in range(layers):
            wide = torch.zeros(experts, 128, 32) if experts else torch.zeros(128, 32)
            tensors += [(f'blk.{layer}.{name}.weight', one) for name, one in (('ffn_up', wide), ('attn_q', matrix), ('attn_norm', matrix[0]))]
        container.written(path, [('general.architecture', 'str', 'small')], tensors)
        return path

    def test_a_version_always_finds_a_place(self):
        from runner.factory.tuning.placing import Short, Version, spread

        self.assertEqual([spread(count, list(range(8))) for count in (1, 2, 4, 8)], [[4], [2, 6], [1, 3, 5, 7], list(range(8))])
        cards = [torch.device('cuda', rank) for rank in range(2)]
        with tempfile.TemporaryDirectory() as folder:
            version = Version(self.version(folder), 10)
        wide, narrow, norm, words = 4 * 128 * 32, 4 * 64 * 32, 4 * 32, 4 * 100 * 32
        self.assertEqual(version.on_cards, 8 * (wide + narrow + norm) + words + 4 * 100 * 10)
        all_of_it, work = version.on_cards, 1000
        # Whole on the one that has most room; on both when it takes both.
        self.assertEqual(version.place({cards[0]: 10, cards[1]: all_of_it + work}, work), type(version.place({cards[0]: 1 << 30}, 0))(cards[1], {}))
        both = version.place({cards[0]: all_of_it, cards[1]: work}, work)
        self.assertEqual((both.card, both.aside, both.like), (None, {}, ''))
        # What they have no room for stays in its file: the widest first, no more than it takes, as far apart as can be.
        half = version.place({cards[0]: all_of_it - 2 * wide, cards[1]: 0}, 0)
        self.assertEqual((half.card, list(half.aside)), (None, ['blk.2.ffn_up.weight', 'blk.6.ffn_up.weight']))
        alone = version.place({cards[0]: all_of_it - 8 * wide - 1}, 0)
        self.assertEqual((alone.card, len(alone.aside)), (cards[0], 9))
        # The engine finds these by their names, and no other.
        found = {name for name in version.leaves if re.search(alone.like, name)}
        self.assertEqual(found, {*alone.aside})
        # (Nothing is left to put aside.)
        self.assertIsNone(version.place({cards[0]: words}, 0))
        # The room ran out all the same: more is left to PyTorch, exactly what it lacked when that is known.
        with self.assertRaises(Short) as short:
            # (The engine took 90 more than the version weighs.)
            version.fits({0: 700_000}, half, {cards[0]: all_of_it, cards[1]: 0}, {cards[0]: 2 * wide - 90, cards[1]: 0})
        self.assertEqual(version.more(work, short.exception), 2 * (700_000 - 2 * wide + 90) + 2 * wide)
        alone_too, rooms = version.place({cards[0]: 1 << 30}, 0), {cards[0]: 5000, cards[1]: 9000}
        with self.assertRaises(Short) as short_too:
            version.fits({0: 7000}, alone_too, {cards[0]: all_of_it + 5000, cards[1]: 9000}, rooms)
        self.assertEqual(short_too.exception.work, 7000)
        version.fits({0: 2 * wide}, half, {cards[0]: all_of_it, cards[1]: 0}, {cards[0]: 2 * wide, cards[1]: 0})
        # (All of them have enough, but one does not.)
        with self.assertRaises(Short):
            version.fits({0: 10, 1: 500}, half, {cards[0]: all_of_it, cards[1]: 0}, {cards[0]: 9000, cards[1]: 400})
        # (Always more than the time before.)
        self.assertGreater(version.more(800_000, short.exception), 800_000)
        self.assertGreater(version.more(work, MemoryError()), work)

    def test_a_version_learns_with_less_and_less_until_it_does(self):
        from runner.factory import room
        from runner.factory.tuning import tuner
        from runner.factory.tuning.placing import Short

        cards, tried = [torch.device('cuda', rank) for rank in range(2)], []
        with tempfile.TemporaryDirectory() as folder:
            path = self.version(folder)
            version = tuner.Version(path, 10)
            takes, beside = version.on_cards, version.work

            def learnt(room_, failures):
                tried.clear()
                failures = iter(failures)

                def once(path, asked, lessons, how, *_):
                    tried.append((how[1].card, len(how[1].aside)))
                    if (error := next(failures, None)) is not None:
                        raise error
                    return 'learnt'

                free = mock.Mock(together=lambda some, _: {one: room_[one.index] for one in some}, lacked=room.lacked)
                lessons = mock.Mock(return_value=types.SimpleNamespace(length=10 / tuner.AT_ONCE))
                with mock.patch.multiple(tuner, _tuned=once, room=free, Lessons=lessons), mock.patch.object(tuner.torch.cuda, 'empty_cache'):
                    with mock.patch.object(tuner.Version, 'place', autospec=True, side_effect=tuner.Version.place) as places:
                        said = tuner.tuned(path, mock.Mock(), cards, print, None)
                        self.assertTrue(places.called)
                        return said

            full = torch.OutOfMemoryError('CUDA out of memory')
            self.assertEqual((learnt((1 << 30, 1), []), tried), ('learnt', [(cards[0], 0)]))
            # One card has no room for what PyTorch takes beside: both do. Then a part of it stays in its file, then more.
            self.assertEqual(learnt((takes + beside, 20_000), [Short(beside + 10_000, 0, 5_000), full, full]), 'learnt')
            self.assertEqual([one for one, _ in tried], [cards[0], None, None, None])
            asides = [count for _, count in tried]
            self.assertEqual(asides[0], 0)
            self.assertTrue(asides[1] <= asides[2] < asides[3], asides)
            # Whatever happens, it ends; and anything else is not a matter of room.
            with self.assertRaises(MemoryError):
                learnt((takes + beside, 0), itertools.repeat(full))
            with self.assertRaises(ValueError):
                learnt((1 << 30, 1), [ValueError('else')])

    def test_it_says_why_it_did_not_learn(self):
        from runner.factory.engine import Unknown
        from runner.factory.tuning import tuner

        def said(error, judged=None, beside=lambda *_: 'counted'):
            say, asked = mock.Mock(), types.SimpleNamespace(lessons='lessons', judged=judged, engine='engine')
            with mock.patch.multiple(tuner, tuned=mock.Mock(side_effect=error), Orders=mock.Mock()):
                with mock.patch.object(tuner.comparing, 'beside', beside):
                    took = tuner.learnt('one', asked, [], say)
            return took, say.call_args.args

        self.assertEqual(said(MemoryError('no room')), ({}, ('unlearnt', ('memory', 'no room'))))
        self.assertEqual(said(Unknown('ROPE'), {'length': 4}), ({'compared': 'counted'}, ('unlearnt', ('engine', 'ROPE'))))
        self.assertEqual(said(OSError('gone'))[1], ('unlearnt', ('else', 'gone')))
        # (The version is whole, whatever became of the rest.)
        self.assertEqual(said(OSError('gone'), {'length': 4}, mock.Mock(side_effect=ValueError('no answer'))), ({}, ('uncounted', 'no answer')))

    def test_what_all_the_cards_hold_can_be_promised(self):
        from runner.factory import room

        cards, giga = [torch.device('cuda', rank) for rank in range(2)], 1 << 30
        free = {cards[0]: (24 * giga, 24 * giga), cards[1]: (8 * giga, 12 * giga)}
        about = {'card': free.get, '_Status': mock.Mock(now=lambda: types.SimpleNamespace(promised=promised * giga, pages=64 * giga))}
        with mock.patch.multiple(room, **about), mock.patch.multiple(torch.cuda, memory_reserved=lambda _: 0, set_per_process_memory_fraction=mock.Mock()):
            with mock.patch.object(room.os, 'name', 'nt'):
                promised = 60
                self.assertEqual(room.together(cards), {cards[0]: 21 * giga, cards[1]: 7 * giga})
                # Little is left to promise: all of them together keep to it, and what the work takes of the RAM counts too.
                promised = 20
                self.assertAlmostEqual(sum(room.together(cards).values()) / giga, 16, places=3)
                self.assertAlmostEqual(sum(room.together(cards, 4 * giga).values()) / giga, 12, places=3)
                promised = 3
                self.assertEqual(sum(room.together(cards).values()), 0)
            with mock.patch.object(room.os, 'name', 'posix'):
                self.assertEqual(room.together(cards)[cards[1]], 7 * giga)

    def test_what_was_answered_is_kept_for_good(self):
        from runner.factory.tuning import lessons

        torch.manual_seed(0)
        given = {'tokens': torch.randint(0, 99, (24, 40), dtype=torch.int32), 'counts': torch.rand(24), 'rests': torch.rand(960)}
        given |= {'words': torch.randint(0, 99, (960, 8), dtype=torch.int32), 'chances': -torch.rand(960, 8).half()}
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'lessons.npz'
            lessons.noted(types.SimpleNamespace(small=lambda name: given[name.removeprefix('answers.')]), path)
            self.assertEqual(os.listdir(folder), ['lessons.npz'])
            kept = lessons.Lessons(path)
        self.assertEqual((len(kept.apart), kept.once, kept.length), (2, 11, 40))
        pieces, (words, chances, rests), counts = kept.of([5, 3], torch.device('cpu'))
        self.assertEqual(pieces, [given['tokens'][5].tolist(), given['tokens'][3].tolist()])
        self.assertTrue(torch.equal(words, torch.cat([given['words'][200:240], given['words'][120:160]])))
        self.assertTrue(torch.equal(chances[:40], given['chances'][200:240].float()) and torch.equal(rests[40:], given['rests'][120:160]))
        self.assertEqual((float(counts[:lessons.UNSETTLED].sum()), float(counts[20])), (0, float(given['counts'][5])))

    def test_a_copy_goes_by_the_scales_of_now(self):
        from runner.factory.engine import Model

        model, shown = Model.__new__(Model), []
        matrix = types.SimpleNamespace(scales=None, how=('u8', (1, 1)), patch=shown.append)
        model.engine = types.SimpleNamespace(product=7, numbers=lambda tensor, *how: types.SimpleNamespace(device='card', of=tensor.name))
        model.listener, model.moved, model._broken = (lambda node, ask: ask), {'blk.1.ffn_up.weight': matrix}, None
        copy = lambda name: types.SimpleNamespace(contents=types.SimpleNamespace(name=name))  # noqa: E731
        node = lambda op, name: types.SimpleNamespace(op=op, src=[copy(name)])  # noqa: E731
        nodes = [node(7, b'CUDA0#blk.1.ffn_up.weight#0'), node(7, b'CUDA0#blk.2.ffn_up.weight#0'), node(8, b'CUDA0#blk.1.ffn_up.weight#0')]
        with mock.patch.object(torch.cuda, 'synchronize'):
            self.assertEqual([model._shown(one, True) for one in nodes], [True] * 3)
            self.assertEqual(shown, [])
            matrix.scales = 'moved'
            self.assertEqual([model._shown(one, ask) for one in nodes for ask in (True, False)], [True, False] * 3)
            self.assertEqual([one.of for one in shown], [b'CUDA0#blk.1.ffn_up.weight#0'])
            matrix.patch = mock.Mock(side_effect=ValueError('no'))
            model._shown(nodes[0], True)
            self.assertIsInstance(model._broken, ValueError)

    def tuned(self, gaps, judged=True):
        """A version that gained a tenth on the pieces of its study; `gaps`: how far it is from its original on those that judge it, before and
        after. Gives what is said of it, and what was written of it."""
        from runner.factory.tuning import tuner

        model, gaps, written = mock.MagicMock(), iter(gaps), []

        class Tuner:
            learner = types.SimpleNamespace(tuned={'a': types.SimpleNamespace(written=lambda: 7)})

            def __init__(self, *_):
                pass

            def learn(self, _):
                # (The converter, for a model that comes in a folder, has PyTorch keep nothing of the ways back.)
                assert not torch.is_inference_mode_enabled()
                return 0.1

        free = mock.Mock(together=lambda cards, *_: dict.fromkeys(cards, 1), card=lambda _: (1, 1))
        place = types.SimpleNamespace(card=None, aside={}, like='')
        version = mock.Mock(return_value=types.SimpleNamespace(work=0, in_ram=0, place=lambda *_: place, fits=lambda *_: None))
        about = {'Lessons': model, 'Engine': model, 'Model': model, 'Tuner': Tuner, 'Version': version, 'room': free}
        about['Passing'] = mock.Mock(return_value=types.SimpleNamespace(takes=lambda: {0: 1}))
        answering = lambda *_: {kind: {'gap': gap, 'tokens': tokens} for kind, tokens, gap in zip('ab', (100, 300), next(gaps))}  # noqa: E731
        asked = types.SimpleNamespace(engine='engine', lessons=None, judged={'length': 4} if judged else None)
        with mock.patch.multiple(tuner, **about), mock.patch.object(tuner.comparing, 'answering', answering), torch.inference_mode():
            with mock.patch.object(tuner.container, 'rewritten', lambda path, made: written.append({name: one() for name, one in made.items()})):
                return tuner.tuned('one', asked, [torch.device('cpu')], mock.Mock(), lambda: None), written

    def test_it_is_only_kept_if_it_is_closer_on_texts_no_one_learnt_from(self):
        said, written = self.tuned([(0.4, 0.2), (0.2, 0.2)])
        self.assertAlmostEqual(said['learnt'], 1 - 0.2 / 0.25)
        self.assertEqual((said['compared']['a']['gap'], written), (0.2, [{'a': 7}]))
        # Farther, whatever it gained on its own pieces: it stays as it was written.
        said, written = self.tuned([(0.4, 0.2), (0.3, 0.3)])
        self.assertEqual((said['learnt'], said['compared']['a']['gap'], written), (0, 0.4, []))
        # Its original could not answer: what its own pieces say is all there is.
        self.assertEqual(self.tuned([], judged=False), ({'learnt': 0.1}, [{'a': 7}]))

    def test_the_last_word_counts(self):
        from runner.factory.orders import Orders

        read, write = os.pipe()
        orders = Orders(read)
        self.assertIsNone(orders('learn_until'))
        for some in (b'{"learn_until": 12}\nnot a word\n{"learn_', b'until": 0}\n[1]\n'):
            os.write(write, some)
        os.close(write)
        begun = time.monotonic()
        while orders('learn_until') != 0 and time.monotonic() - begun < 5:
            time.sleep(0.01)
        self.assertEqual(orders('learn_until'), 0)


if __name__ == '__main__':
    unittest.main()
