"""What each type costs each tensor: how far what comes out of it is moved when its weights are rounded so.

For a row w rounded to ŵ, what comes out for the numbers x a token brings is moved by (ŵ − w)·x. Of x, the texts taught the
mean of each column and its spread: the mean square of what is moved is the sum of (ŵ − w)² times the spread of each
column, and the square of the sum of (ŵ − w) times its mean (as llama-quant.cpp, `compute_quant_error`, but neither brought
to each row nor trimmed). An expert counts as often as the texts called it. How much the answers mind a move that large is
measured apart (runner.factory.probing).
"""

import threading

from runner.factory.rounding.plain import round_rows
from runner.factory.rounding.types import BLOCKS, NARROW, Type


# The bars of a bell, and how far its sides go, in standard deviations (axolithe_models::lab::chat::notes::cloches).
BARS, WIDE_AS = 33, 3.6


def candidates(columns):
    """The types a row of this length can be rounded to by a card: those of big blocks and 8 bits, or those that stand for them."""
    return [Type(name) for name in ((*BLOCKS, 'q8_0') if columns % 256 == 0 else NARROW if columns % 32 == 0 else ())]


class Judge:
    """One tensor, judged piece by piece, on any card. `add` its rows, in any order; `errors` once it is whole, and `bell`: (the
    standard deviation of its weights, how many of them each bar holds). `notes`: the mean square of what each column hears,
    an expert a line; `means`: its mean; `calls`: the part of the tokens each expert hears."""

    def __init__(self, source, notes, means, calls):
        import torch

        self.source, self.kinds = source, candidates(source.columns)
        spread = None if notes is None else (notes - means * means).clamp_min(0)
        self.told = notes, spread, means
        # How often a token goes through each expert, and for how many rows those that are judged stand. (Of a table of words that
        # nothing goes through, a token reads one row.)
        self.calls = 1 / source.rows if calls is None else calls.double() / source.share
        self.sums, self._state = torch.zeros(len(self.kinds), dtype=torch.float64), threading.Lock()
        self.bell = 0.0, torch.zeros(BARS)

    def add(self, rows, first):
        import torch

        card = rows.device
        notes, spread, means = (None if one is None else one.to(card) for one in self.told)
        calls = self.calls
        if not isinstance(calls, float):
            calls = calls.to(card)[torch.arange(first, first + len(rows), device=card) // self.source.per_slice]
        found = []
        for kind in self.kinds:
            sums = round_rows(kind.name, rows, notes, self.source.per_slice, first, judged=(spread, means))
            error, drift = sums.view(len(rows), -1, 4)[..., :2].sum(1).unbind(1)
            found.append((calls * (error + drift * drift)).sum())
        found, numbers = torch.stack(found).cpu(), rows.float()
        with self._state:
            self.sums += found
            # (As wide as its first rows are.)
            wide, bars = self.bell
            wide = wide or float(numbers.square().mean().sqrt())
            if wide:
                side = WIDE_AS * wide * BARS / (BARS - 1)
                self.bell = wide, bars + torch.histc(numbers.clamp_(-WIDE_AS * wide, WIDE_AS * wide), BARS, -side, side).cpu()

    def errors(self):
        """{type: the energy a token's move takes, on average} for the types a tensor of this shape takes."""
        return {kind.name: float(error) for kind, error in zip(self.kinds, self.sums)}
