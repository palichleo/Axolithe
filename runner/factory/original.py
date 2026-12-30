"""The tensors of an original, row by row: what to read of its files, and what to compute of what was read.

Nearly every matrix lies in the files as the model uses it, whole or by parts (an expert each): its rows are read where
they are wanted, any of them (`Stored`). The others are what the converter computes of the files, a part at a time
(`Computed`). `wanted` is the type the converter would write it in: what the engine's own tool would round from.
"""

import re
import types

from runner.factory import lazy
from runner.factory.disk import Leaf
from runner.factory.rounding.types import PACKED, SOURCES, unpacked

# The bytes a disk gives almost as fast as one: the length of a run of rows.
RUN = 1 << 16
# The experts that stay together when there is room for them. A card factors them at once, and the last digit of each depends on those
# it is with: always the same, whatever the work was cut in, or gone on with from.
LOT = 32
# Its multiples fall evenly between 0 and 1.
GOLDEN = 0.6180339887498949
# What the numbers of a matrix that is already packed are read as: finer than what it was rounded to.
READ = 'BF16'


class Stored:
    """Rows that lie in a file as they are."""

    def __init__(self, leaf):
        self.leaf, self.rows = leaf, leaf.shape[0]


class Computed:
    """Rows a calculation gives, all together, from what it reads (`leaves`). `alone`: it reads by itself, and its numbers are
    in RAM: the converter's own way, for a graph that is not known."""

    def __init__(self, make, leaves, rows, alone=False):
        self.make, self.leaves, self.rows, self.alone = make, leaves, rows, alone


def _seen(raw, dtype, rows):
    """These bytes as numbers of this type (runner.factory.disk, `Leaf`), a row a line. Those of a type PyTorch does not have stay bytes."""
    kind = lazy.torch_type(dtype) if dtype in lazy.known() else None
    return (raw if kind is None else raw.view(kind)).reshape(rows, -1)


def _numbers(shape):
    count = 1
    for side in shape:
        count *= side
    return count


def part_of(name):
    """What the tensors of the same part have in common, from a layer to another: their name but for its numbers."""
    return re.sub(r'\d+', '#', name)


class Tensor:
    """`name` and `shape` as in the file to write, numpy's order; `wanted`: the name of its type there, before any rounding."""

    def __init__(self, name, shape, wanted, units, share=1.0):
        # (`share`: the part of its rows that is here, when only some were taken.)
        self.name, self.shape, self.wanted, self.units, self.share = name, tuple(shape), wanted, units, share
        self.columns = self.shape[-1] if self.shape else 1
        self.rows = _numbers(self.shape[:-1])
        # An expert's rows, when the tensor holds several.
        self.per_slice = self.shape[-2] if len(self.shape) > 2 else self.rows
        # (Its bytes are copied as they are: `runner.factory.assembly`, `copied`.)
        self.kept = False
        found = sum(unit.rows for unit in units)
        if found != self.rows:
            raise ValueError(f'{name} : {found} lignes décrites sur {self.rows}')

    @property
    def weights(self):
        """Whether they are numbers to round; what the original already holds rounded is kept as it is, but for `PACKED`."""
        return self.wanted.lower() in SOURCES or self.packed

    @property
    def packed(self):
        """Whether its bytes are to be unpacked into numbers."""
        return self.wanted.lower() in PACKED and not self.kept

    def whole(self, row):
        """The first row of the unit this one is in: where a calculation begins again."""
        at = 0
        for unit in self.units:
            if row < at + unit.rows:
                return row if isinstance(unit, Stored) else at
            at += unit.rows
        return row

    def again(self, row):
        """The row to go on from, for the numbers to be the same, when only those before this one are done."""
        row = self.whole(row)
        return self.whole(row // (LOT * self.per_slice) * LOT * self.per_slice) if self.per_slice < self.rows else row

    def next(self, row, room):
        """The row where a piece begun here stops, so that what it reads fits in `room` bytes: one row or one calculation at least. The
        rows of an expert stay together, when there is room for one, and the experts by lots."""
        at, stop = 0, row
        for unit in self.units:
            if at + unit.rows > stop:
                size = self.reads(unit)
                if isinstance(unit, Stored):
                    each = size // unit.rows
                    rows = min(at + unit.rows - stop, room // each)
                    rows = max(rows, 1 if stop == row else 0)
                    stop, room = stop + rows, room - rows * each
                    if stop < at + unit.rows:
                        break
                elif size <= room or stop == row:
                    stop, room = at + unit.rows, room - size
                else:
                    break
            at += unit.rows
        if stop < self.rows:
            for rows in (LOT * self.per_slice, self.per_slice):
                last = stop // rows * rows
                if last > row and self.whole(last) == last:
                    return last
        return stop

    def reads(self, unit):
        """The bytes read for a unit; for a calculation that reads by itself, or a matrix that is packed, as many numbers as it gives."""
        if isinstance(unit, Stored) and not self.packed:
            return unit.leaf.size
        if isinstance(unit, Stored):
            return 2 * unit.rows * self.columns
        return sum(leaf.size for leaf in unit.leaves) or 2 * unit.rows * self.columns

    def size(self, first, stop):
        """The bytes read for these rows."""
        total, at = 0, 0
        for unit in self.units:
            low, high = max(first, at), min(stop, at + unit.rows)
            if low < high:
                total += self.reads(unit) // unit.rows * (high - low) if isinstance(unit, Stored) else self.reads(unit)
            at += unit.rows
        return total

    def gather(self, first, stop, device):
        """What to read for these rows, each at its place, and what gives them once it is there: numbers of the type
        wanted, a row a line."""
        import torch

        wishes, made, inside, at = [], [], [], 0
        for unit in self.units:
            low, high = max(first, at), min(stop, at + unit.rows)
            if low < high:
                inside.append((unit, low - at, high - at))
            at += unit.rows
        kinds = {unit.leaf.dtype if isinstance(unit, Stored) else None for unit, _, _ in inside}
        if len(kinds) == 1 and None not in kinds:
            leaves = [unit.leaf.rows(low, high) for unit, low, high in inside]
            places = torch.empty(sum(leaf.size for leaf in leaves), dtype=torch.uint8, device=device)
            filled = 0
            for leaf in leaves:
                wishes.append((leaf, places[filled : filled + leaf.size]))
                filled += leaf.size
            (kind,) = kinds
            return wishes, lambda: self.settled(_seen(places, kind, stop - first))
        for unit, low, high in inside:
            if isinstance(unit, Stored):
                leaf = unit.leaf.rows(low, high)
                place = torch.empty(leaf.size, dtype=torch.uint8, device=device)
                wishes.append((leaf, place))
                made.append(lambda leaf=leaf, place=place: _seen(place, leaf.dtype, leaf.shape[0]))
                continue
            held = {leaf: torch.empty(leaf.size, dtype=torch.uint8, device=device) for leaf in unit.leaves}
            wishes.extend(held.items())
            made.append(lambda unit=unit, held=held: self._computed(unit, held, device))
        return wishes, lambda: torch.cat([self.settled(make()) for make in made])

    def _computed(self, unit, held, device):
        with lazy.reading(None if unit.alone else held.pop):
            rows = unit.make()
        return rows.reshape(unit.rows, -1).to(device)

    def settled(self, rows):
        """These rows in the type wanted, as the converter would have rounded them (16-bit weights only moved stand for the
        numbers of 32 bits they are equal to). The bytes of a type PyTorch does not have stay bytes, unless they are to be unpacked."""
        import torch

        if rows.dtype == torch.uint8 and not self.packed:
            return rows
        if self.packed:
            return unpacked(rows, self.columns).to(lazy.torch_type(READ))
        kind = lazy.torch_type(self.wanted)
        return rows if rows.dtype == kind else rows.float().to(kind)


def sampled(tensor, count):
    """Some of the rows of a tensor, `count` numbers at least, as many of each of its experts: runs of neighbours, spread over it. The
    tensor itself when it is not larger, or when its rows are computed together."""
    slices = tensor.rows // tensor.per_slice
    wanted = -(-count // (tensor.columns * slices))
    if wanted >= tensor.per_slice or not all(isinstance(unit, Stored) for unit in tensor.units):
        return tensor
    # (Neighbours are read together: a run costs the disk as little as a row.)
    run = min(wanted, max(1, RUN // (2 * tensor.columns)))
    runs = -(-wanted // run)
    units, starts, at = [], [], 0
    for unit in tensor.units:
        starts.append((at, unit))
        at += unit.rows
    for slice_ in range(slices):
        for rank in range(runs):
            # (From the middle of each stretch for the first expert, elsewhere for each of the others.)
            place = (rank + (0.5 + slice_ * GOLDEN) % 1) / runs * (tensor.per_slice - run)
            first = slice_ * tensor.per_slice + int(place)
            for start, unit in starts:
                low, high = max(first, start), min(first + run, start + unit.rows)
                if low < high:
                    units.append(Stored(unit.leaf.rows(low - start, high - start)))
    shape = (*tensor.shape[:-2], runs * run, tensor.columns)
    return Tensor(tensor.name, shape, tensor.wanted, units, runs * run / tensor.per_slice)


def _signature(one):
    """What a graph does, whatever file it reads; two graphs that do the same are looked at once."""
    import gguf
    import torch

    if isinstance(one, Leaf):
        return ('leaf', one.dtype, one.shape)
    if isinstance(one, gguf.LazyBase):
        function = one._func
        if isinstance(function, types.FunctionType):
            inside = tuple(_signature(cell.cell_contents) for cell in function.__closure__ or ())
            function = (function.__code__, inside)
        return (function, _signature(one._args), _signature(tuple(one._kwargs.items())))
    if isinstance(one, (list, tuple)):
        return tuple(_signature(part) for part in one)
    if one is None or isinstance(one, (str, int, float, bool, torch.dtype)):
        return one
    if isinstance(one, types.FunctionType) or callable(one):
        return ('call', id(one))
    return ('other', id(one))


def _along_rows(described):
    """The graphs whose rows, put end to end, make this one; itself when it is not so made."""
    import torch

    if getattr(described, '_func', None) in (torch.stack, torch.cat, torch.concat, torch.concatenate):
        along = described._kwargs.get('dim', described._args[1] if len(described._args) > 1 else 0)
        if along == 0 and described._data is None:
            return [part for child in described._args[0] for part in _along_rows(child)]
    return [described]


def units(tensor, wanted, rows, columns, seen):
    """The rows of what the converter holds for a tensor. `seen`: what was learned of the graphs of this model."""
    import gguf

    if isinstance(tensor, gguf.LazyChunkedTensor):
        return [unit for chunk in tensor._chunks for unit in _units(chunk, list, columns, None, seen)]
    described = getattr(tensor, 'described', None)
    if described is None:
        return [Computed(lambda: _as_converted(tensor, wanted), [], rows, alone=True)]
    found = []
    for part in _along_rows(described):
        found += _units(lambda part=part: lazy.compute(part), lambda _, part=part: lazy.leaves(part), columns, part, seen)
    return found


def _units(make, leaves, columns, part, seen):
    """The units of a graph: what `make` gives, from the `leaves` it reads. `part`: that graph, when it can be looked into."""
    key = None if part is None else _signature(part)
    if key is None or key not in seen:
        made, read = lazy.hollow(make)
        found = lazy.in_file(made, read, columns)
        if key is None:
            return [Stored(leaf) for leaf in found] if found else [Computed(make, leaves(read), made.numel() // columns)]
        # (Of another graph that does the same, the same rows of the tensor it reads.)
        first = next(iter(read), None)
        seen[key] = made.numel() // columns, [(one.offset - first.offset, one) for one in found or ()]
    (rows, found), read = seen[key], leaves(None)
    if not found:
        return [Computed(make, read, rows)]
    path, start = read[0].path, read[0].offset
    return [Stored(Leaf(path, start + at, one.size, one.dtype, one.shape)) for at, one in found]


def _as_converted(tensor, wanted):
    """Numbers only the converter knows how to make: made as it makes them, in RAM, in the type it writes."""
    import gguf
    import numpy as np
    import torch

    whole = torch.from_numpy(np.array(gguf.LazyNumpyTensor.to_eager(tensor)))
    return whole.view(torch.bfloat16) if whole.dtype == torch.uint8 and wanted == 'BF16' else whole
