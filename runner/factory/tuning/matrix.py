"""A matrix of the version, in the bytes the engine reads it by: read and written there. One that stays in its file (runner.factory.tuning.placing)
is only read there: its scales of now wait in the RAM, and are put in each copy that a card makes of it."""

import functools

import torch

from runner.factory.rounding import reading
from runner.factory.rounding.types import SOURCES, name_of
from runner.factory.shared import lent


class Matrix:
    """One matrix, or all the experts of a layer. `leaf`: where its file holds it, when it stays there."""

    def __init__(self, name, seen, engine, leaf=None):
        self.name, self.kind, self.aside = name, name_of(seen.type), leaf is not None
        # (Of a weight, its part of the scales counted.)
        self.bits = 8 * self.kind.bytes / self.kind.block
        _, self.experts, self.rows, self.columns = seen.shape
        self.per_row = self.columns // self.kind.block
        count = self.experts * self.rows * self.per_row
        self.plain = self.kind.name in SOURCES
        self.how = (self.kind.name, (count,)) if self.plain else ('u8', (count, self.kind.bytes))
        self.bytes = self._mapped(leaf) if leaf else engine.numbers(seen.here, *self.how)
        self.places = [] if self.plain else reading.places(self.kind.name)
        # Of one that stays in its file: its scales of now, once they moved; and its copy on a card, while something goes through it.
        self.scales = self._near = None

    def _mapped(self, leaf):
        """Its bytes where the file holds them: read as they are looked at."""
        import numpy as np

        kind, shape = self.how
        self._file = np.memmap(leaf.path, dtype=np.uint8, mode='r', offset=leaf.offset, shape=(leaf.size,))
        return lent(self._file.ctypes.data, shape, [*shape[1:], 1], kind)

    @functools.cached_property
    def first(self):
        """Its scales as they were written, [blocks, scales of a block], in the RAM."""
        parts = [self.bytes[:, at : at + 2].clone(memory_format=torch.contiguous_format).view(torch.float16).float() for at in self.places]
        return torch.cat(parts, 1).cpu()

    def bring(self, card):
        """One that stays in its file is on this card from now on, as it is now, until it goes (`leave`)."""
        if self.aside and self._near is None:
            self._near = self.bytes.to(card)
            self.patch(self._near)

    def leave(self):
        self._near = None

    def patch(self, copy):
        """Puts its scales of now in a copy of it. (Those of its file, as long as they did not move.)"""
        if self.scales is not None:
            self._put(copy, self.scales.to(copy.device))

    def _put(self, into, scales):
        for rank, at in enumerate(self.places):
            into[:, at : at + 2] = scales[:, rank : rank + 1].clone(memory_format=torch.contiguous_format).view(torch.uint8)

    def written(self):
        """Its bytes as they are now, for its file."""
        if not self.aside:
            return self.bytes
        whole = self.bytes.clone()
        self.patch(whole)
        return whole

    @property
    def _here(self):
        return self.bytes if self._near is None else self._near

    def numbers(self, experts=slice(0, 1)):
        """The weights of these experts, the first one's alone in an ordinary matrix: [experts, rows, columns]."""
        own = self._here.view(self.experts, self.rows * self.per_row, *self.bytes.shape[1:])[experts]
        return self._read(own.flatten(0, 1)).view(len(own), self.rows, self.columns)

    def by_rows(self, some):
        """The weights of an ordinary matrix, so many rows at a time: [rows, columns]."""
        for blocks in self._here.split(some * self.per_row):
            yield self._read(blocks).view(-1, self.columns)

    def _read(self, blocks):
        return blocks.float() if self.plain else reading.numbers(self.kind, blocks)

    def pull(self, told, into):
        """Adds to `into`, as wide as `first`, how the loss follows the logarithm of each scale, when `told` is how it follows the weights."""
        reading.pulls(self.kind, self._here, told, into)

    def move(self, moves):
        """Each scale is brought to its first size times e to the power of its move."""
        there = (self.first.to(moves.device) * moves.exp()).half()
        if self.aside:
            self.scales = there.cpu()
        else:
            self._put(self.bytes, there)


def tunable(number):
    """Is it known where a matrix of this type of ggml keeps its scales?"""
    return name_of(number).name in reading.SCALE


def readable(number):
    """Is it known what numbers the bytes of this type say?"""
    return tunable(number) or name_of(number).name in SOURCES
