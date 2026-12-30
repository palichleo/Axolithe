"""A matrix of the version, in the bytes the engine reads it by: read and written there."""

from runner.factory.rounding import reading
from runner.factory.rounding.types import SOURCES, name_of


class Matrix:
    """One matrix, or all the experts of a layer. `first`: its scales as they were written, [blocks, scales of a block], in the RAM, or none when
    it is made of plain numbers: it is only gone through."""

    def __init__(self, name, seen, engine):
        import torch

        self.name, self.kind = name, name_of(seen.type)
        # (Of a weight, its part of the scales counted.)
        self.bits = 8 * self.kind.bytes / self.kind.block
        _, self.experts, self.rows, self.columns = seen.shape
        self.per_row = self.columns // self.kind.block
        count = self.experts * self.rows * self.per_row
        self.plain = self.kind.name in SOURCES
        self.bytes = engine.numbers(seen.here, *((self.kind.name, (count,)) if self.plain else ('u8', (count, self.kind.bytes))))
        self.places = [] if self.plain else reading.places(self.kind.name)
        parts = [self.bytes[:, at : at + 2].clone(memory_format=torch.contiguous_format).view(torch.float16).float() for at in self.places]
        self.first = torch.cat(parts, 1).cpu() if parts else None

    def numbers(self, experts=slice(0, 1)):
        """The weights of these experts, the first one's alone in an ordinary matrix: [experts, rows, columns]."""
        own = self.bytes.view(self.experts, self.rows * self.per_row, *self.bytes.shape[1:])[experts]
        return self._read(own.flatten(0, 1)).view(len(own), self.rows, self.columns)

    def by_rows(self, some):
        """The weights of an ordinary matrix, so many rows at a time: [rows, columns]."""
        for blocks in self.bytes.split(some * self.per_row):
            yield self._read(blocks).view(-1, self.columns)

    def _read(self, blocks):
        return blocks.float() if self.plain else reading.numbers(self.kind, blocks)

    def pull(self, told, into):
        """Adds to `into`, as wide as `first`, how the loss follows the logarithm of each scale, when `told` is how it follows the weights."""
        reading.pulls(self.kind, self.bytes, told, into)

    def move(self, moves):
        """Each scale is brought to its first size times e to the power of its move."""
        import torch

        there = (self.first.to(moves.device) * moves.exp()).half()
        for rank, at in enumerate(self.places):
            self.bytes[:, at : at + 2] = there[:, rank : rank + 1].clone(memory_format=torch.contiguous_format).view(torch.uint8)


def tunable(number):
    """Is it known where a matrix of this type of ggml keeps its scales?"""
    return name_of(number).name in reading.SCALE


def readable(number):
    """Is it known what numbers the bytes of this type say?"""
    return tunable(number) or name_of(number).name in SOURCES
