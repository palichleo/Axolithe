"""An original that is already the engine's file (GGUF), whole or in pieces: its tensors, and the head of the versions made of it.

What it says of itself is kept as it is, byte for byte, but for what a version changes: hundreds of thousands of words are
not read one by one to be written again. (The format: ggml/docs/gguf.md of llama.cpp.)
"""

import math
import os
import re
import struct
from pathlib import Path

from runner.factory.disk import Leaf
from runner.factory.original import Stored, Tensor
from runner.factory.rounding.types import name_of

MAGIC = b'GGUF'
# The kinds of values, by their number: how each is packed; then a text, and a list.
NUMBERS = {0: 'B', 1: 'b', 2: 'H', 3: 'h', 4: 'I', 5: 'i', 6: 'f', 7: '?', 10: 'Q', 11: 'q', 12: 'd'}
TEXT, LIST = 8, 9
KINDS = {'int': 4, 'bool': 7, 'str': TEXT}
# The boundary the weights start on when nothing is said of it.
ALIGNED = 32
# What is read of a file at a time, until its head is whole.
STEP = 1 << 24
PIECE = re.compile(r'-(\d{5})-of-(\d{5})\.gguf$')


class _Reader:
    """The start of a file, read as it is needed."""

    def __init__(self, path):
        self.file, self.raw, self.at = open(path, 'rb'), bytearray(), 0

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.file.close()

    def take(self, size):
        while len(self.raw) < self.at + size:
            more = self.file.read(max(STEP, self.at + size - len(self.raw)))
            if not more:
                raise ValueError(f'{self.file.name} est plus court que ce qu’il annonce')
            self.raw += more
        self.at += size
        return self.at - size

    def number(self, kind):
        size = struct.calcsize('<' + kind)
        return struct.unpack_from('<' + kind, self.raw, self.take(size))[0]

    def text(self):
        size = self.number('Q')
        at = self.take(size)
        return bytes(self.raw[at : at + size])

    def value(self, kind):
        """Goes past a value; gives it when it is a number."""
        if kind in NUMBERS:
            return self.number(NUMBERS[kind])
        if kind == TEXT:
            return self.take(self.number('Q')) and None
        if kind != LIST:
            raise ValueError(f'{self.file.name} : une sorte de valeur inconnue, {kind}')
        inside, count = self.number('I'), self.number('Q')
        if inside in NUMBERS:
            self.take(struct.calcsize('<' + NUMBERS[inside]) * count)
            return None
        for _ in range(count):
            self.value(inside)
        return None


def _read(path):
    """([(key, its bytes, its value when it is a number)], [(tensor, sides, type, offset)], where the weights start)."""
    with _Reader(path) as reader:
        at = reader.take(4)
        if reader.raw[at : at + 4] != MAGIC or reader.number('I') not in (2, 3):
            raise ValueError(f'{path} n’est pas un GGUF que cette version sait lire')
        count, pairs = reader.number('Q'), []
        for _ in range(reader.number('Q')):
            start = reader.at
            key = reader.text().decode()
            value = reader.value(reader.number('I'))
            pairs.append((key, bytes(reader.raw[start : reader.at]), value))
        tensors = []
        for _ in range(count):
            name = reader.text().decode()
            sides = [reader.number('Q') for _ in range(reader.number('I'))]
            tensors.append((name, sides, reader.number('I'), reader.number('Q')))
        return pairs, tensors, -(-reader.at // _alignment(pairs)) * _alignment(pairs)


def _alignment(pairs):
    return next((value for key, _, value in pairs if key == 'general.alignment'), ALIGNED)


def pieces(path):
    """The files of an original, from the first."""
    path = Path(path)
    found = PIECE.search(path.name)
    if not found:
        return [path]
    name, count = path.name[: found.start()], int(found[2])
    return [path.with_name(f'{name}-{rank:05d}-of-{count:05d}.gguf') for rank in range(1, count + 1)]


class Original:
    """The original of this path. `sources`: its tensors (runner.factory.original), in its order; `head(...)`: that of a version."""

    def __init__(self, path):
        self.sources, self.pairs = [], []
        for rank, one in enumerate(pieces(path)):
            pairs, tensors, start = _read(one)
            if not rank:
                self.pairs = [(key, raw) for key, raw, _ in pairs if not key.startswith('split.')]
                self.alignment = _alignment(pairs)
            for name, sides, number, offset in tensors:
                kind, shape = name_of(number), tuple(reversed(sides))
                rows = 1
                for side in shape[:-1]:
                    rows *= side
                size = rows * kind.row(shape[-1])
                leaf = Leaf(str(one), start + offset, size, kind.name.upper(), (rows, shape[-1]))
                self.sources.append(Tensor(name, shape, kind.name.upper(), [Stored(leaf)]))

    def head(self, tensors, marks):
        """The start of a version, up to its first tensor. `tensors`: [(source, its type, where it starts after the head)]; `marks`:
        [(key, kind, value)], what it says otherwise than the original, or besides."""
        said = {key: _pair(key, KINDS[kind], value) for key, kind, value in marks}
        kept = [said.pop(key, raw) for key, raw in self.pairs]
        # (What it adds comes first: it is found without reading a whole vocabulary.)
        pairs = [*said.values(), *kept]
        return _head(pairs, [(source.name, source.shape, kind.number, at) for source, kind, at in tensors], self.alignment)


def written(path, marks, tensors):
    """A small file of the engine: what it says, [(key, kind, value)], and its tensors of numbers in 32 bits, [(name, numbers)]."""
    pairs = [_pair(key, KINDS[kind], value) for key, kind, value in marks]
    places, at = [], 0
    for name, numbers in tensors:
        places.append((name, tuple(numbers.shape), 0, at))
        at += -(-4 * numbers.numel() // ALIGNED) * ALIGNED
    with open(path, 'wb') as out:
        out.write(_head(pairs, places, ALIGNED))
        for _, numbers in tensors:
            raw = numbers.contiguous().numpy().tobytes()
            out.write(raw + bytes(-len(raw) % ALIGNED))


def leaves(path):
    """The tensors of a file of the engine: {name: (its shape, where its bytes are)}, in their order."""
    _, tensors, start = _read(path)
    found = {}
    for name, sides, number, offset in tensors:
        kind, rows = name_of(number), math.prod(sides[1:])
        found[name] = tuple(reversed(sides)), Leaf(str(path), start + offset, rows * kind.row(sides[0]), kind.name, (rows, sides[0]))
    return found


def rewritten(path, made):
    """Writes over some tensors of a file of the engine, each as long as it was: {name: what gives its bytes, a tensor of whole numbers,
    wherever it is}. (One at a time: together, they may not hold in the RAM.)"""
    _, tensors, start = _read(path)
    with open(path, 'r+b') as out:
        for name, _, _, offset in tensors:
            if name in made:
                out.seek(start + offset)
                out.write(memoryview(made[name]().reshape(-1).cpu().numpy()))
        out.flush()
        os.fsync(out.fileno())


def _head(pairs, tensors, alignment):
    """`tensors`: [(name, shape, type, where it starts after the head)]."""
    head = [MAGIC, struct.pack('<IQQ', 3, len(tensors), len(pairs)), *pairs]
    for name, shape, number, at in tensors:
        sides = tuple(reversed(shape))
        head += [_text(name), struct.pack(f'<I{len(sides)}QIQ', len(sides), *sides, number, at)]
    head = b''.join(head)
    return head + bytes(-len(head) % alignment)


def _text(text):
    raw = text.encode()
    return struct.pack('<Q', len(raw)) + raw


def _pair(key, kind, value):
    """(A list, here, is one of texts.)"""
    if isinstance(value, list):
        packed = struct.pack('<IQ', TEXT, len(value)) + b''.join(map(_text, value))
        return _text(key) + struct.pack('<I', LIST) + packed
    packed = _text(value) if kind == TEXT else struct.pack('<' + NUMBERS[kind], value)
    return _text(key) + struct.pack('<I', kind) + packed
