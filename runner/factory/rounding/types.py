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


# What a tensor is read in: how a kernel reads one weight (`SOURCE` in arithmetic.cu).
SOURCES = ('bf16', 'f16', 'f32')
# The types that big blocks of 256 weights make, and those of blocks of 32.
WIDE = ('q2_k', 'q3_k', 'q4_k', 'q5_k', 'q6_k', 'iq4_xs')
NARROW = ('q8_0', 'q4_0', 'q4_1', 'q5_0', 'q5_1', 'iq4_nl')
# Of these, the ones that weigh each row by its whole energy when its notes are known.
WEIGHED = ('q4_0', 'q4_1', 'q5_0', 'q5_1')


def rounds(name):
    """Does a card round to this type?"""
    return name.lower() in WIDE + NARROW
