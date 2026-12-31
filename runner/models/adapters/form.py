"""What any adapter makes of a layer, in one form: neither the pool nor a model knows which kind it was.

A layer computes W x + b, W of [outputs, inputs]. Whatever its adapters are, it then computes

    out(W in(x)) + the sum of the terms of x + b + bias

- `terms`: what is added to W, kept in the small tensors it is made of and never written out: a product of two
  matrices (Pair), a Kronecker product (Kron), two pairs multiplied value by value (Hadamard), a whole matrix
  (Whole);
- `after`, `before`: what multiplies W, on its outputs and on its inputs, as what it adds to them: a factor for each
  (Scale), rotations of small blocks (Turn).

W itself is never changed: rounded again to 8 bits, it would lose most of what an adapter says (see
runner/tests/test_adapters.py, which measures it). Several adapters of a layer are each measured on the model's own
layer, and what they add is summed: their order says nothing, and a strength of 0 gives the model back.
"""

import math


def _linear(value, matrix):
    import torch.nn.functional as F

    return F.linear(value, matrix)


def _added(result, term, gate):
    """`result`, with `term` in it (scaled by the gate of a branch already summed), in place."""
    term = term.to(result.dtype)
    return result.add_(term) if gate is None else result.addcmul_(term, gate.to(result.dtype))


class Term:
    """What is added to the matrix of a layer. `apply(x)` is its product with the rows `x`, `dense()` the matrix."""

    def settled(self, dtype):
        """The same, its tensors in the precision the layer computes in."""
        return self

    def tensors(self):
        return []

    def onto(self, value):
        """A tensor of the model with it, whatever its shape."""
        return value.float() + self.dense().to(value.device).reshape(value.shape)

    def place(self, first, total):
        """The same as a part of a taller matrix of `total` rows, from row `first`."""
        return Part(self, into=(first, total))

    def rows(self, first, count):
        """Those rows of it alone."""
        return Part(self, taken=(first, count))


class Pair(Term):
    """up @ down x rate: a LoRA."""

    def __init__(self, down, up, rate=1.0):
        self.down, self.up, self.rate = down, up, rate

    def dense(self):
        return (self.up.float() @ self.down.float()) * self.rate

    def apply(self, value):
        return _linear(_linear(value, self.down), self.up) * self.rate

    def settled(self, dtype):
        return Pair(self.down.to(dtype), self.up.to(dtype) * self.rate)

    def tensors(self):
        return [self.down, self.up]

    def scaled(self, by_row=None, by_column=None):
        up = self.up if by_row is None else self.up.float() * by_row[:, None]
        down = self.down if by_column is None else self.down.float() * by_column
        return Pair(down, up, self.rate)

    def place(self, first, total):
        up = self.up.new_zeros(total, self.up.shape[1])
        up[first : first + len(self.up)] = self.up
        return Pair(self.down, up, self.rate)

    def rows(self, first, count):
        return Pair(self.down, self.up[first : first + count], self.rate)


class Kron(Term):
    """w1 ⊗ w2 x rate, w2 whole or the product of two: a LoKr. The rows are read as a table, [columns of w1, columns
    of w2], that each multiplies on its side."""

    def __init__(self, w1, w2, rate=1.0, by_row=None, by_column=None):
        # `w2`: its factors, from the last to the first, as they are read: (w2,) or (b, a) for a @ b.
        self.w1, self.w2, self.rate, self.by_row, self.by_column = w1, tuple(w2), rate, by_row, by_column

    def dense(self):
        import torch

        w2 = self.w2[0].float()
        for factor in self.w2[1:]:
            w2 = factor.float() @ w2
        found = torch.kron(self.w1.float(), w2.contiguous()) * self.rate
        found = found if self.by_row is None else found * self.by_row.float()[:, None]
        return found if self.by_column is None else found * self.by_column.float()

    def apply(self, value):
        value = value if self.by_column is None else value * self.by_column
        table = value.unflatten(-1, (self.w1.shape[1], -1))
        for factor in self.w2:
            table = _linear(table, factor)
        found = _linear(table.transpose(-1, -2), self.w1).transpose(-1, -2).flatten(-2) * self.rate
        return found if self.by_row is None else found * self.by_row

    def settled(self, dtype):
        said = [value if value is None else value.to(dtype) for value in (self.by_row, self.by_column)]
        return Kron(self.w1.to(dtype) * self.rate, [factor.to(dtype) for factor in self.w2], 1.0, *said)

    def tensors(self):
        return [value for value in (self.w1, *self.w2, self.by_row, self.by_column) if value is not None]

    def scaled(self, by_row=None, by_column=None):
        both = lambda held, more: more if held is None else held if more is None else held * more  # noqa: E731
        return Kron(self.w1, self.w2, self.rate, both(self.by_row, by_row), both(self.by_column, by_column))


class Hadamard(Term):
    """(a1 @ b1) * (a2 @ b2) x rate, value by value: a LoHa.

    It is a pair of rank r1 x r2 as well: 256 for two of 16, but 4 096 for two of 64, more than the matrix is wide. So
    only its four small matrices are kept, and the shorter of the two forms is made on the card each time the layer
    runs: beside its product with thousands of rows, making it is nothing."""

    def __init__(self, first, second, rate=1.0):
        self.first, self.second, self.rate = first, second, rate

    def dense(self):
        (a1, b1), (a2, b2) = self.first, self.second
        return (a1.float() @ b1.float()).mul_(a2.float() @ b2.float()).mul_(self.rate)

    def pair(self):
        """The same as one pair, of rank r1 x r2."""
        (a1, b1), (a2, b2) = self.first, self.second
        down = (b1.float()[:, None] * b2.float()[None]).flatten(0, 1)
        up = (a1.float()[:, :, None] * a2.float()[:, None]).flatten(1)
        return Pair(down, up, self.rate)

    def apply(self, value):
        (a1, b1), (a2, _) = self.first, self.second
        outputs, inputs, rank = a1.shape[0], b1.shape[1], a1.shape[1] * a2.shape[1]
        if rank * (outputs + inputs) < outputs * inputs:
            return self.pair().settled(value.dtype).apply(value)
        return _linear(value, self.dense().to(value.dtype))

    def settled(self, dtype):
        return Hadamard(*([part.to(dtype) for part in half] for half in (self.first, self.second)), self.rate)

    def tensors(self):
        return [*self.first, *self.second]

    def scaled(self, by_row=None, by_column=None):
        a, b = self.first
        a = a if by_row is None else a.float() * by_row[:, None]
        b = b if by_column is None else b.float() * by_column
        return Hadamard((a, b), self.second, self.rate)

    def rows(self, first, count):
        kept = slice(first, first + count)
        return Hadamard(*((a[kept], b) for a, b in (self.first, self.second)), self.rate)


class Whole(Term):
    """A whole matrix x rate: as large as the layer itself. It stays where it is given, in RAM when the card has no
    room for it, and is then copied each time the layer runs, as the weights that do not stay are."""

    def __init__(self, matrix, rate=1.0, laid=False):
        self.matrix, self.rate, self.laid = matrix, rate, laid

    def dense(self):
        return self.matrix.float() * self.rate

    def apply(self, value):
        return _linear(value, self.matrix.to(device=value.device, dtype=value.dtype, non_blocking=True)) * self.rate

    def settled(self, dtype):
        # (One made on the card, not read from a file, goes back to RAM like the others.)
        return self if self.laid or self.matrix.device.type == 'cpu' else Whole(self.matrix.to('cpu', dtype), self.rate)

    def lay(self, device, dtype):
        self.matrix, self.laid = self.matrix.to(device=device, dtype=dtype), True

    def tensors(self):
        return [self.matrix] if self.laid else []

    def onto(self, value):
        """(In the precision of the tensor it goes to: what is added is rounded as the tensor is.)"""
        return value + (self.matrix.to(value.device, value.dtype) * self.rate).reshape(value.shape)

    def scaled(self, by_row=None, by_column=None):
        found = self.dense()
        found = found if by_row is None else found * by_row.to(found.device)[:, None]
        return Whole(found if by_column is None else found * by_column.to(found.device))


class Part(Term):
    """A term that is a part of the layer's rows (`into`: from this row, of so many), or some of the rows of one made
    for a taller layer (`taken`: from this row, so many): three matrices one file keeps as one, and another apart."""

    def __init__(self, term, into=None, taken=None):
        self.term, self.into, self.taken = term, into, taken

    def _fit(self, value, axis):
        if self.taken:
            return value.narrow(axis, *self.taken)
        first, total = self.into
        shape = list(value.shape)
        size, shape[axis] = shape[axis], total
        found = value.new_zeros(shape)
        found.narrow(axis, first, size).copy_(value)
        return found

    def dense(self):
        return self._fit(self.term.dense(), 0)

    def apply(self, value):
        return self._fit(self.term.apply(value), -1)

    def settled(self, dtype):
        return Part(self.term.settled(dtype), self.into, self.taken)

    def tensors(self):
        return self.term.tensors()


class Scale:
    """A factor for each output (or input): `more` is what is added to 1, kept apart since 16-bit floats would lose
    most of a factor so near 1."""

    def __init__(self, more):
        self.more = more

    def added(self, value):
        """What it adds to the rows `value`."""
        return value * self.more

    def settled(self, dtype):
        return Scale(self.more.to(dtype))

    def tensors(self):
        return [self.more]


class Turn:
    """Rotations of small blocks of the outputs (or inputs), one stage after the other.

    A stage is (blocks, order): the channels, taken in this order (None: as they are), cut in blocks, each row of a
    block multiplied by [count, size, size] `blocks`, which hold a rotation less the identity. `factor`, less 1,
    then multiplies each channel."""

    def __init__(self, stages, factor=None):
        # (With each order, the one that puts the channels back.)
        self.stages = [(blocks, order, None if order is None else order.argsort()) for blocks, order in stages]
        self.factor = factor

    def added(self, value):
        import torch

        total, now = None, value
        for blocks, order, back in self.stages:
            read = now if order is None else now[..., order]
            moved = torch.einsum('...kn,knm->...km', read.unflatten(-1, blocks.shape[:2]), blocks).flatten(-2)
            moved = moved if order is None else moved[..., back]
            total = moved if total is None else total + moved
            now = now + moved
        return total if self.factor is None else total + now * self.factor

    def settled(self, dtype):
        factor = None if self.factor is None else self.factor.to(dtype)
        return Turn([(blocks.to(dtype), order) for blocks, order, _back in self.stages], factor)

    def tensors(self):
        held = [value for stage in self.stages for value in stage if value is not None]
        return held if self.factor is None else [*held, self.factor]


class Change:
    """What the adapters of a layer make of it (see the module's note)."""

    def __init__(self, terms=(), after=(), before=(), bias=None):
        self.terms, self.after, self.before, self.bias = list(terms), list(after), list(before), bias
        # The pairs as one, once settled.
        self.pair = None

    def dense(self, weight):
        """What it adds to `weight`, a matrix of 32-bit floats: the whole form written out."""
        read = weight
        for one in self.before:
            read = read + one.added(weight)
        found = read
        for one in self.after:
            found = found + one.added(read.t()).t()
        found = found - weight
        for term in self.terms:
            found = found + term.dense().to(found.device)
        return found

    def part(self, weight, into=None, taken=None):
        """The same for a part of the rows (see Part). What multiplies a matrix cannot always be said of a part of
        its rows: it is then written out, as what it adds to `weight()`, the matrix this change was made for."""
        if self.before or any(not isinstance(one, Scale) for one in self.after):
            terms, after = [Whole(self.dense(weight()))], []
        else:
            terms, after = self.terms, self.after

        def fit(value):
            if taken:
                return value.narrow(0, *taken)
            found = value.new_zeros(into[1])
            found[into[0] : into[0] + len(value)] = value
            return found

        terms = [term.rows(*taken) if taken else term.place(*into) for term in terms]
        bias = None if self.bias is None else fit(self.bias)
        return Change(terms, [Scale(fit(one.more)) for one in after], bias=bias)

    def settled(self, dtype):
        """The same as the layer computes it, in `dtype`: every pair side by side in one (the layer then pays two
        small products whatever their number), every factor in one."""
        import torch

        made = Change([term.settled(dtype) for term in self.terms if not isinstance(term, Pair)])
        pairs = [term.settled(dtype) for term in self.terms if isinstance(term, Pair)]
        if pairs:
            made.pair = torch.cat([one.down for one in pairs], dim=0), torch.cat([one.up for one in pairs], dim=1)
        for name in ('after', 'before'):
            held = getattr(self, name)
            scales = [one.more for one in held if isinstance(one, Scale)]
            others = [one.settled(dtype) for one in held if not isinstance(one, Scale)]
            setattr(made, name, ([Scale(sum(scales)).settled(dtype)] if scales else []) + others)
        made.bias = self.bias
        return made

    def wholes(self):
        """Its matrices as large as the layer, not laid on the card yet."""
        found = [term.term if isinstance(term, Part) else term for term in self.terms]
        return [term for term in found if isinstance(term, Whole) and not term.laid]

    def bytes(self):
        """What it holds on the card."""
        held = [*(self.pair or ()), *([] if self.bias is None else [self.bias])]
        for one in (*self.terms, *self.after, *self.before):
            held += one.tensors()
        return sum(value.numel() * value.element_size() for value in held)

    def read(self, rows):
        """The rows the matrix of the layer reads."""
        found = rows
        for one in self.before:
            found = found + one.added(rows)
        return found

    def turned(self, result):
        """What the matrix of the layer gave (without its bias), multiplied."""
        found = result
        for one in self.after:
            found = found + one.added(result)
        return found

    def add(self, rows, result, gate=None):
        """The terms, added in place to `result`; `gate`, of a branch already summed in it, scales them.

        The pairs are added in the product itself (addmm_): written out and added afterwards, they were a pass over
        the layer's whole output (LTX 2.5 with its subject LoRA, ten layers a block: 1.2 s a step, 0.7 so)."""
        if self.pair is not None:
            down, up = self.pair
            if gate is not None:
                up = up * gate.to(up.dtype)[:, None]
            low = _linear(rows, down)
            result.reshape(-1, result.shape[-1]).addmm_(low.reshape(-1, low.shape[-1]), up.t())
        for term in self.terms:
            _added(result, term.apply(rows), gate)
        return result


def joined(changes):
    """Several changes of one layer as one (a bias is summed in the precision it is given)."""
    made = Change()
    for one in changes:
        made.terms += one.terms
        made.after += one.after
        made.before += one.before
        if one.bias is not None:
            made.bias = one.bias if made.bias is None else made.bias + one.bias
    return made


def flat(value):
    """A tensor as the matrix of a layer, [outputs, all the rest]: a convolution's kernel goes with its inputs."""
    return value.reshape(value.shape[0], math.prod(value.shape[1:]))
