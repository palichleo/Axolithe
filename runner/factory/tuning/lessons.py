"""What the original answered to the texts of its study, in a file of its own beside the notes of it: any of its versions learns from it, as soon
as it is written or long after, as often as it is asked. (Some hundreds of megabytes: what the matrices heard takes a hundred times as much,
and goes.)"""

import itertools
import os

import torch

from runner.factory.tuning.gains import Gains

# The pieces read at a time; and, out of so many, the one that is not learnt from: what the version gains is seen on those.
AT_ONCE, ONE_IN = 2, 12
# The first tokens of a piece say nothing of the answers: too little was read before them.
UNSETTLED = 16
# Once over the pieces does most of it; it can be asked for up to so many times. (Qwen3.5-4B, 30 December 2026, on texts it never saw: 7.0 %
# closer to its original after one, 8.2 % after four; the fourth brought nothing.)
TIMES = 3
# What is kept of the answers (runner.factory.answers), as the study notes it (runner.factory.hearing).
THINGS = ('tokens', 'counts', 'words', 'chances', 'rests')


def noted(heard, path):
    """Puts what the original answered, from what its matrices heard (runner.factory.heard, `answers.*`), in this file."""
    import numpy as np

    # (Whole, or not there.)
    part = f'{path}.part'
    with open(part, 'wb') as out:
        np.savez(out, **{name: heard.small(f'answers.{name}').numpy() for name in THINGS})
    os.replace(part, path)


class Lessons:
    """The pieces the original answered to (`noted`), a few at a time, in an order that mixes the kinds of text."""

    def __init__(self, path):
        import numpy as np

        with np.load(path) as kept:
            self.tokens, self.counts, self.words, self.chances, self.rests = (torch.from_numpy(kept[name]) for name in THINGS)
        self.length = self.tokens.shape[1]
        self._mixing = torch.Generator().manual_seed(0)
        order = self._mixed(range(len(self.tokens)))
        apart = max(1, round(len(order) / ONE_IN / AT_ONCE)) * AT_ONCE
        self.apart, self.learnt = order[:apart], order[apart:]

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
