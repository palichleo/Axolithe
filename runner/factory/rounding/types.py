"""The types of ggml a card rounds to, and how their bytes are laid out (`gguf.constants`, taken from ggml.h)."""

import functools


@functools.cache
def _sizes():
    import gguf

    return {one.name.lower(): (int(one), *gguf.GGML_QUANT_SIZES[one]) for one in gguf.GGMLQuantizationType if one in gguf.GGML_QUANT_SIZES}


class Type:
    """`number` in ggml, `block` weights in `bytes`."""

    __slots__ = ('name', 'number', 'block', 'bytes')

    def __init__(self, name):
        # (The engine writes « q4_K », gguf « Q4_K ».)
        self.name = name.lower()
        self.number, self.block, self.bytes = _sizes()[self.name]

    def row(self, columns):
        """The bytes of a row."""
        if columns % self.block:
            raise ValueError(f'{columns} colonnes ne font pas des blocs de {self.block} ({self.name})')
        return columns // self.block * self.bytes

    def __repr__(self):
        return self.name


def name_of(number):
    """The type ggml knows by this number."""
    return Type(next(name for name, (one, *_) in _sizes().items() if one == number))


def small(name):
    """The weights of a small block, those that share a scale, for the types of big blocks of 256."""
    return 16 if name in ('q2_k', 'q3_k', 'q6_k', 'iq2_s') else 32


@functools.cache
def grid(name, card):
    """The table of points of one of `GRIDS`, on this card: as many sizes a line as a group has weights."""
    import torch
    from gguf import GGMLQuantizationType, quants

    kind = quants._type_traits[GGMLQuantizationType[name.upper()]]
    kind.init_grid()
    return torch.from_numpy(kind.grid.reshape(kind.grid_shape)).contiguous().to(card)


# What a tensor is read in: how a kernel reads one weight (`SOURCE` in arithmetic.cu).
SOURCES = ('bf16', 'f16', 'f32')
# What an original may already be rounded to, and still be rounded further: it is so close to the numbers it was made of that what is made
# of it loses next to nothing more (`unpacked`).
PACKED = ('q8_0',)
# The types that big blocks of 256 weights make, and those of blocks of 32.
WIDE = ('q2_k', 'q3_k', 'q4_k', 'q5_k', 'q6_k', 'iq4_xs')
NARROW = ('q8_0', 'q4_0', 'q4_1', 'q5_0', 'q5_1', 'iq4_nl')
# Those whose weights are written by groups, a point of a table each (kernels/lattice.cu), in big blocks of 256.
GRIDS = ('iq2_s', 'iq3_xxs', 'iq3_s')
# Every type of big blocks: what a study tries, what a version is made of, what its errors are carried on with. No one else lists them.
BLOCKS = WIDE + GRIDS
# Of the small ones, those that weigh each row by its whole energy when its notes are known.
WEIGHED = ('q4_0', 'q4_1', 'q5_0', 'q5_1')


def rounds(name):
    """Does a card round to this type?"""
    return name.lower() in BLOCKS + NARROW


def unpacked(raw, columns):
    """The numbers these bytes say, a row a line, of a type of `PACKED`: blocks of 32 whole numbers, each block behind its scale."""
    import torch

    blocks = raw.reshape(-1, Type('q8_0').bytes)
    scales = blocks[:, :2].contiguous().view(torch.float16).float()
    return (blocks[:, 2:].contiguous().view(torch.int8) * scales).view(-1, columns)
