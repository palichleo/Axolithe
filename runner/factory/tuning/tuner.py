"""A version, whole on the disk, learns from the answers that were kept while its original was studied (runner.factory.hearing), once over them,
or until it is told to stop. Its file is only touched then, and only if it gained by it: on texts that no one learnt from, beside answers that
were noted apart (runner.factory.comparing)."""

import gc
import itertools
import math
import time

import torch

from runner.factory import comparing, container, room
from runner.factory.engine import Engine, Model
from runner.factory.hearing import quick
from runner.factory.tuning.gains import Gains
from runner.factory.tuning.learning import Answers, Learner
from runner.factory.tuning.passing import Passing

# The pieces read at a time; and, out of so many, the one that is not learnt from: what the version gains is seen on those.
AT_ONCE, ONE_IN = 2, 12
# The steps it takes to go as far as it may in one (runner.factory.tuning.learning, `REACH`). Then it goes slower and slower, as one over the
# square root of the steps: half as far after three times so many of these.
WARM, SLOWER = 5, 30
# The first tokens of a piece say nothing of the answers: too little was read before them.
UNSETTLED = 16
# It learns for so many times as long as it takes to see what it gained.
LOOKS = 4
# Once over the pieces does most of it; it can be asked for up to so many times. (Qwen3.5-4B, 30 December 2026, on texts it never saw: 7.0 %
# closer to its original after one, 8.2 % after four; the fourth brought nothing.)
TIMES = 3
# The matrix that gives the words, the table that reads them, and gives them too when it is alone; the one that is read on the disk as it goes.
WORDS, TABLE, ASIDE = 'output.weight', 'token_embd.weight', 'per_layer_token_embd.weight'


class Lessons:
    """The pieces the original answered to (`Heard`, `answers.*`), a few at a time, in an order that mixes the kinds of text."""

    def __init__(self, heard):
        self.heard = heard
        self.tokens, self.counts = heard.small('answers.tokens'), heard.small('answers.counts')
        self.length = self.tokens.shape[1]
        self._mixing = torch.Generator().manual_seed(0)
        order = self._mixed(range(len(self.tokens)))
        apart = max(1, round(len(order) / ONE_IN / AT_ONCE)) * AT_ONCE
        self.apart, self.learnt = order[:apart], order[apart:]
        self.words, self.chances, self.rests = (heard.small(f'answers.{name}') for name in ('words', 'chances', 'rests'))

    def _mixed(self, ranks):
        return [ranks[place] for place in torch.randperm(len(ranks), generator=self._mixing).tolist()]

    @property
    def once(self):
        """The steps it takes to go over the pieces to learn from."""
        return len(self.learnt) // AT_ONCE

    def __iter__(self):
        """The pieces to learn from, a step after another, in another order each time."""
        for _ in range(TIMES):
            yield from itertools.batched(self.learnt[: self.once * AT_ONCE], AT_ONCE)
            self.learnt = self._mixed(self.learnt)

    def gains(self, before):
        """What is to be gained of them, by a version that was so far from its original."""
        return Gains(before, self.once, TIMES * self.once)

    def of(self, ranks, card):
        """These pieces: (their tokens, what was answered, how much each token counts)."""
        ranks = list(ranks)
        lines = torch.cat([torch.arange(rank * self.length, (rank + 1) * self.length) for rank in ranks])
        known = self.words[lines].to(card), self.chances[lines].to(card).float(), self.rests[lines].to(card)
        counts = self.counts[ranks].repeat_interleave(self.length).to(card).clone()
        counts.view(len(ranks), -1)[:, :UNSETTLED] = 0
        return [self.tokens[rank].tolist() for rank in ranks], known, counts


class Tuner:
    """`model`: the version, open, whole on the cards. `until()`: the step it is asked to stop at, now that it learns; None: where it stops by
    itself (`Gains.ends`)."""

    def __init__(self, model, lessons, until):
        self.lessons, self.passing, self.until = lessons, Passing(model, lessons.length, AT_ONCE), until
        self.answers = Answers(self.passing)
        self.learner = Learner({name: self.passing.matrices[name] for name in self.passing.tuned})

    def _read(self, ranks):
        """Gives how far the answers to these pieces are from those of the original, how that follows what the last cut gives, and how much
        each token counts."""
        pieces, known, counts = self.lessons.of(ranks, self.answers.card)
        self.passing.read(pieces)
        heard = self.passing.kept(self.passing.last)
        far, told = self.answers.pull(heard.view(-1, heard.shape[-1]).to(self.answers.card), known, counts)
        return far, told.view_as(heard).to(heard.device), counts

    def loss(self):
        """How far the version is from its original on the pieces it does not learn from."""
        lost = counted = 0
        for ranks in itertools.batched(self.lessons.apart, AT_ONCE):
            far, _, counts = self._read(ranks)
            lost, counted = lost + float((far * counts).sum()), counted + float(counts.sum())
        return lost / counted

    def _step(self, step, ranks):
        _, told, counts = self._read(ranks)
        tokens, part = float(counts.sum()), min(1, step / WARM) / math.sqrt(1 + step / SLOWER)
        self.passing.back(told, lambda name, pull: self.learner.step(name, pull / tokens, part))

    def learn(self, say):
        """Learns, and keeps the best it was. `say('learnt', where it is)`: after each step (`Gains.told`). Gives what it gained."""
        clock = time.monotonic
        before = clock()
        gains = self.lessons.gains(self.loss())
        begun = seen = clock()
        look = begun - before

        def over():
            asked = self.until()
            return step >= min(gains.ends if asked is None else asked, gains.most)

        for step, ranks in enumerate(self.lessons, 1):
            self._step(step, ranks)
            if over() or clock() - seen >= LOOKS * look:
                before = clock()
                self.learner.on_average()
                if gains.add(step, self.loss()):
                    self.learner.hold()
                self.learner.on_their_way()
                seen = clock()
                look = seen - before
            say('learnt', gains.told(step, (clock() - begun) / step))
            if over():
                break
        self.learner.settle()
        return gains.best


def _takes(path, tokens):
    """What the engine takes of the cards, at the least, to read so many tokens with this version: its matrices, and an answer for each token.
    (Asked for more than there is, a card on Windows spills into the RAM, and says nothing.)"""
    held = container.tensors(path)
    words = held.get(WORDS) or held[TABLE]
    # (The tables whose rows are read wait in the RAM, unless one gives the words too.)
    aside = {ASIDE, *([TABLE] if WORDS in held else [])}
    return sum(size for name, (_, size) in held.items() if name not in aside) + 4 * words[0][0] * tokens


# (The converter, for a model that comes in a folder, has PyTorch keep nothing of the ways back: learning needs them.)
@torch.inference_mode(False)
def tuned(path, plan, cards, say, until):
    """Tunes the version written there, as its plan says (runner.factory.assembly, `Plan`: `engine`, `heard`, `judged`). `until`: as in `Tuner`.
    Gives the part of the way to its original that it made (`learnt`), and what it makes now of its answers, when they are known
    (`compared`)."""
    lessons, free = Lessons(plan.heard), {card: room.hold(card) for card in cards}
    takes, card = _takes(path, AT_ONCE * lessons.length), max(cards, key=free.get)
    # On one card when it holds it: from one to the other, each reading loses time. Else on all of them.
    places = [one for one, fits in ((card, takes <= free[card]), (None, len(cards) > 1 and takes <= sum(free.values()))) if fits]
    for place in places:
        try:
            return _tuned(path, plan, lessons, place, cards, say, until)
        except (MemoryError, RuntimeError) as error:
            # (A card may hold the version, and not what it takes to learn besides.)
            if place is places[-1] or room.lacked(error) != 'memory':
                raise
        gc.collect()
    raise MemoryError(f'il faut {takes} octets sur les cartes pour apprendre, il y en a {sum(free.values())}')


def _tuned(path, plan, lessons, alone, cards, say, until):
    """`alone`: the card that has it whole; None: all of them share it."""
    card = alone or max(cards, key=room.hold)
    with quick(), Model(Engine.of(plan.engine), path, card=alone and alone.index) as model:
        before = after = plan.judged and comparing.answering(model, plan.judged, card, say)
        # (Looked at before it learns: a big one takes a minute.)
        say('learnt', lessons.gains(1.0).told(0, 0.0))
        tuner = Tuner(model, lessons, until)
        # (What is left is ours: past it, PyTorch refuses.)
        for one in cards:
            room.hold(one)
        gained, matrices = tuner.learn(say), tuner.learner.tuned
        # (What it took to learn is given back.)
        del tuner
        gc.collect()
        if gained and plan.judged:
            after = comparing.answering(model, plan.judged, card, say)
            gained = max(0.0, 1 - comparing.far(after) / (comparing.far(before) or 1))
        if gained:
            container.rewritten(path, {name: one.bytes for name, one in matrices.items()})
        else:
            after = before
        # (Its matrices lie in the memory of the engine: nothing of them is held once it is gone.)
        del matrices
        gc.collect()
    return {'learnt': gained} | ({'compared': after} if plan.judged else {})
