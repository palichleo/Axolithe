"""The scales that learn from the answers of the original (runner.factory.tuning): what the bytes say, what goes through a matrix and back,
where a calculation is cut, what is gained, and when it stops."""

import math
import os
import sys
import time
import types
import unittest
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

    def test_a_matrix_moves_where_the_engine_reads_it(self):
        matrix = self.matrix('q5_k', 1, 8, 256)
        before = matrix.numbers()
        matrix.move(torch.full_like(matrix.first, math.log(1.25)))
        self.assertTrue(torch.allclose(matrix.numbers(), 1.25 * before, atol=1e-3 * float(before.abs().max())))
        matrix.move(torch.zeros_like(matrix.first))
        self.assertTrue(torch.equal(matrix.numbers(), before))


@unittest.skipIf(torch is None, 'torch is required')
class TuningTest(unittest.TestCase):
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
        from runner.factory.tuning import tuner

        class Lessons(tuner.Lessons):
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
        self.assertEqual(learnt(until=lambda: 1000)[1], 10 * tuner.TIMES)

    def test_two_cards_do_what_one_has_no_room_for(self):
        from runner.factory import room
        from runner.factory.tuning import tuner

        cards, free, tried = [torch.device('cuda', rank) for rank in range(2)], {0: 20, 1: 10}, []

        def once(path, plan, lessons, alone, *_):
            tried.append(alone)
            if alone:
                raise torch.OutOfMemoryError('out of memory')
            return 'learnt'

        about = {'Lessons': mock.MagicMock(), '_tuned': once, 'room': mock.Mock(hold=lambda card: free[card.index], lacked=room.lacked)}
        for takes, places in ((15, [cards[0], None]), (25, [None]), (35, [])):
            tried.clear()
            with mock.patch.multiple(tuner, **about, _takes=lambda *_, takes=takes: takes):
                tune = lambda some: tuner.tuned('one', mock.Mock(), some, print, None)  # noqa: E731
                if places:
                    self.assertEqual(tune(cards), 'learnt')
                    self.assertEqual(tried, places)
                # (Alone, it can do no more.)
                with self.assertRaises((MemoryError, torch.OutOfMemoryError)):
                    tune(cards[:1])

    def tuned(self, gaps, judged=True):
        """A version that gained a tenth on the pieces of its study; `gaps`: how far it is from its original on those that judge it, before and
        after. Gives what is said of it, and what was written of it."""
        from runner.factory.tuning import tuner

        model, gaps, written = mock.MagicMock(), iter(gaps), []

        class Tuner:
            learner = types.SimpleNamespace(tuned={'a': types.SimpleNamespace(bytes=7)})

            def __init__(self, *_):
                pass

            def learn(self, _):
                # (The converter, for a model that comes in a folder, has PyTorch keep nothing of the ways back.)
                assert not torch.is_inference_mode_enabled()
                return 0.1

        about = {'Lessons': model, 'Engine': model, 'Model': model, 'Tuner': Tuner, '_takes': lambda *_: 0, 'room': mock.Mock(hold=lambda _: 1)}
        answering = lambda *_: {kind: {'gap': gap, 'tokens': tokens} for kind, tokens, gap in zip('ab', (100, 300), next(gaps))}  # noqa: E731
        plan = types.SimpleNamespace(engine='engine', heard=None, judged={'length': 4} if judged else None)
        with mock.patch.multiple(tuner, **about), mock.patch.object(tuner.comparing, 'answering', answering), torch.inference_mode():
            with mock.patch.object(tuner.container, 'rewritten', lambda path, made: written.append(made)):
                return tuner.tuned('one', plan, [torch.device('cpu')], mock.Mock(), lambda: None), written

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
