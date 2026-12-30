"""Where the errors of a rounding go, among what a matrix of experts hears: what a noise has to look like to be minded as they are.

A card protects the columns that carry most, and makes the next ones pay for what it cannot write (runner.factory.rounding.replay): what is
left moves what comes out of a matrix by the part of what it hears that the rest does not foretell. A noise drawn alike for every column is
carried by a few huge ones, that hardly change from a token to the next: the answers do not mind it, and the last layers seem to cost
nothing. (Qwen 4, 29 December 2026, a version of 13 GB, its own weights put back a few layers at a time: the last matrix of the experts of
the layers 32 to 39 cost 15.9 thousandths. Such a noise said −0.4; this one says 16.7. The versions shared by it lose a third less.)

- What enters an expert is what its whole layer hears: its columns go together, and this is whitened (`heard.GROUP`).
- What enters its last matrix is its own, a number for each of its inner columns: each is brought to its own size (`squares.GROUP`).
"""

import functools

from runner.factory.rounding import replay

# Of the pieces of text a layer heard, one in so many tells how its columns go together.
ONE_IN = 4


class Shapes:
    """`heard`: the file of a study (runner.factory.heard); `much`: what is added to a diagonal, as when the matrices are rounded
    (runner.factory.assembly, `Plan`). A matrix it says nothing of keeps a noise that is the same for all columns."""

    def __init__(self, heard, much):
        self.heard, self.much, self._kept = heard, much, {}

    def _group(self, name):
        return self.heard.about.get('groups', {}).get(name)

    def _share(self, group, columns):
        """What is added for an expert of this group, that hears as many tokens as the others on average."""
        return replay.share(self.much, columns, self.heard.about['tokens'] * float(self.heard.small(f'calls.{group}').mean()))

    def inner(self, name):
        """Does it hear what the first matrices of its expert made?"""
        return name in self.heard.about.get('recipe', {})

    def knows(self, name):
        """Is this a matrix of experts, of which enough was heard?"""
        if self.inner(name):
            return self.heard.holds(f'squares.{name}')
        return self.heard.holds(f'heard.{self._group(name)}')

    @functools.cache
    def _whitened(self, group):
        """What makes of what a layer hears numbers that go no more together, all of one size; and how much of each is left on average."""
        import torch

        card, counts = 'cuda' if torch.cuda.is_available() else 'cpu', self.heard.about['counts']
        together, all_ = 0, 0.0
        for rank, heard in self.heard.parts(f'heard.{group}', ONE_IN):
            heard = heard.to(card).float()
            together, all_ = together + counts[rank] * (heard.T @ heard), all_ + counts[rank] * len(heard)
        together /= all_
        follow, left = replay.surely(lambda: together.clone()[None], self._share(group, len(together)))
        # (H + λ = follow · diag(left) · followᵀ.)
        identity = torch.eye(len(together), device=card)
        made = torch.linalg.solve_triangular(follow[0].T, identity, upper=False) * (left[0] / left[0].mean()).rsqrt()
        return made.half().cpu(), float(((together @ made) * made).sum())

    @functools.cache
    def _sized(self, name):
        """What brings each column of each expert to its own size, and its mean square."""
        squares = self.heard.small(f'squares.{name}')
        return (squares + self._share(name, squares.shape[1]) * squares.mean(1, keepdim=True)).clamp_min(1e-30).rsqrt(), squares

    def brings(self, name):
        """The mean square of what `heard` gives, all its columns together, for a token: an expert counts as often as the texts called it."""
        calls = self.heard.small(f'calls.{name if self.inner(name) else self._group(name)}').view(-1)
        if self.inner(name):
            sizes, squares = self._sized(name)
            return float(((squares * sizes.square()).sum(1) * calls).sum())
        return self._whitened(self._group(name))[1] * float(calls.sum())

    def hears(self, name, heard, routes):
        """What the errors of this matrix meet: `heard` [tokens, calls or 1, columns], `routes` the expert of each call [tokens, calls]."""
        inner = self.inner(name)
        key = name if inner else self._group(name), heard.device
        if key not in self._kept:
            self._kept[key] = (self._sized(name) if inner else self._whitened(key[0]))[0].to(heard.device)
        return heard * self._kept[key][routes] if inner else heard @ self._kept[key].float()
