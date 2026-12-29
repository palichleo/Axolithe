"""What the converter describes of each tensor without computing it, computed where we want, from bytes read our way.

The converter of llama.cpp holds each tensor as a graph of operations over the files, which it computes when it writes: on
the processor, in 32 bits, a tensor at a time. The same graph is computed here on a card. Two things are known of it:
what a leaf is (a tensor of a file: `disk.Leaf`), and that `numpy` then `quantize` come last (`Numbered`). Everything else
is whatever a model needs, run as it is. A graph this cannot follow is computed as the converter does.

Its first operation widens the weights to 32 bits, twice the memory for nothing when all it does next is move them: the
experts stacked, the heads put in another order. So 16-bit weights stay so as long as they are only moved, and are
widened for the first operation that computes (`Moved`): the values are the same, bit for bit. Run on tensors that hold
nothing (`meta`), the same graph says what it reads, and whether its rows lie in a file as they are (`in_file`).
"""

import contextlib
import functools
import itertools
import threading

from runner.factory.disk import Leaf

_here = threading.local()


def installed():
    """Makes the converter describe its tensors our way: before a model of it is made."""
    import gguf
    from conversion.base import LazyTorchTensor

    class Numbered(gguf.LazyNumpyTensor):
        """The numbers of a tensor of PyTorch (`described`), and the type of ggml they are to be written in (`wanted`). What
        an operation makes of them has neither."""

        _tensor_type = gguf.LazyNumpyTensor._tensor_type
        described = wanted = None

    whole = LazyTorchTensor.numpy
    write = gguf.quants.quantize

    def numpy(self):
        numbers = whole(self)
        made = Numbered(meta=numbers._meta, args=numbers._args, kwargs=numbers._kwargs, func=numbers._func)
        made.described = self
        return made

    def quantize(data, kind):
        written = write(data, kind)
        described = getattr(data, 'described', None)
        if described is not None and isinstance(written, gguf.LazyNumpyTensor):
            if written is data:
                written = Numbered(meta=data._meta, args=data._args, kwargs=data._kwargs, func=data._func)
            written.described, written.wanted = described, kind
        return written

    def from_local_tensor(cls, tensor):
        dtype = cls._dtype_str_map[tensor.dtype]
        where = tensor.data_range
        leaf = Leaf(str(where.filename), where.offset, where.size, tensor.dtype, tuple(tensor.shape))
        return cls(meta=cls.meta_with_dtype_and_shape(dtype, tensor.shape), args=(leaf,), func=load)

    LazyTorchTensor.numpy = numpy
    LazyTorchTensor.from_local_tensor = classmethod(from_local_tensor)
    gguf.quants.quantize = quantize


def torch_type(name):
    """The type of PyTorch a safetensors file means by this name."""
    return _names()[name]


def known():
    """Those names."""
    return _names().keys()


def name_of(kind):
    """What a safetensors file calls this type of PyTorch."""
    return next(name for name, one in _names().items() if one == kind)


@functools.cache
def _names():
    import torch

    names = {'BF16': 'bfloat16', 'BOOL': 'bool', 'F8_E4M3': 'float8_e4m3fn', 'F8_E5M2': 'float8_e5m2'}
    names |= {'F64': 'float64', 'F32': 'float32', 'F16': 'float16'}
    names |= {'I64': 'int64', 'I32': 'int32', 'I16': 'int16', 'I8': 'int8', 'U8': 'uint8'}
    return {name: getattr(torch, own) for name, own in names.items()}


@contextlib.contextmanager
def reading(give):
    """In this thread, the leaves come from `give(leaf)`: a tensor of their bytes, wherever they are to be."""
    before, _here.give = getattr(_here, 'give', None), give
    try:
        yield
    finally:
        _here.give = before


def load(leaf):
    """The tensor of a leaf. Asked for by the converter itself (a constant it reads on its way), its bytes are read at once."""
    import torch

    give = getattr(_here, 'give', None)
    if give is None:
        with open(leaf.path, 'rb') as handle:
            handle.seek(leaf.offset)
            raw = torch.frombuffer(bytearray(handle.read(leaf.size)), dtype=torch.uint8)
    else:
        raw = give(leaf)
    return raw.view(torch_type(leaf.dtype)).reshape(leaf.shape)


def _moves():
    """The operations of PyTorch that only move numbers, or ask how they lie."""
    import torch

    names = 'stack cat concat concatenate permute transpose swapaxes swapdims movedim moveaxis reshape flatten unflatten squeeze'
    names += ' unsqueeze chunk split tensor_split unbind narrow select index_select flip roll clone ravel hstack vstack row_stack t'
    methods = names + ' view view_as reshape_as contiguous expand expand_as __getitem__ T mT size dim ndimension numel nelement'
    methods += ' is_contiguous stride storage_offset __len__ tensor_split is_floating_point'
    found = {getattr(torch, name, None) for name in names.split()}
    for name in methods.split():
        method = getattr(torch.Tensor, name, None)
        found.add(getattr(method, '__get__', None) if isinstance(method, type(torch.Tensor.T)) else method)
    for name in ('shape', 'device', 'ndim', 'layout', 'is_cuda', 'requires_grad', 'is_sparse', 'names', 'grad', 'grad_fn'):
        found.add(getattr(getattr(torch.Tensor, name, None), '__get__', None))
    return found - {None}


class Moved:
    """The mode the graphs are computed in: 16-bit weights stay so while they are only moved, and nothing is copied to be
    laid out again (`contiguous`): what needs it asks for it."""

    def __new__(cls):
        import torch
        from torch.overrides import TorchFunctionMode
        from torch.utils._pytree import tree_leaves, tree_map

        moves, narrow = _moves(), (torch.bfloat16, torch.float16)
        widening = {torch.Tensor.to, torch.Tensor.type, torch.Tensor.float}

        class Mode(TorchFunctionMode):
            def __init__(self):
                super().__init__()
                # (Held, not only their numbers: a number is given again once its tensor is gone.)
                self.widened = {}

            def _is(self, one):
                return isinstance(one, torch.Tensor) and id(one) in self.widened

            def _as_wide(self, tensor):
                alias = tensor.view(tensor.shape)
                self.widened[id(alias)] = alias
                return alias

            def __torch_function__(self, function, types, args=(), kwargs=None):
                kwargs = kwargs or {}
                first = args[0] if args else None
                if isinstance(first, torch.Tensor):
                    if function in widening and (first.dtype in narrow):
                        if function is torch.Tensor.float or torch.float32 in (*args[1:], *kwargs.values()):
                            if len(args) + len(kwargs) <= 2:
                                return self._as_wide(first)
                    if function is torch.Tensor.numpy and (first.device.type != 'cpu' or self._is(first)):
                        # (What the converter then hands to numpy is ours: it stays where it is.)
                        return first
                    if function is torch.Tensor.dtype.__get__ and self._is(first):
                        return torch.float32
                    if function is torch.Tensor.contiguous:
                        return first
                    if function is torch.Tensor.view and not isinstance(args[1], torch.dtype):
                        function = torch.Tensor.reshape
                held = [one for one in tree_leaves((args, kwargs)) if self._is(one)]
                if not held:
                    return function(*args, **kwargs)
                if function in moves:
                    result = function(*args, **kwargs)
                    for one in tree_leaves(result):
                        if isinstance(one, torch.Tensor) and one.dtype in narrow:
                            self.widened[id(one)] = one
                    return result
                wide = tree_map(lambda one: one.float() if self._is(one) else one, (args, kwargs))
                return function(*wide[0], **wide[1])

        return Mode()


def compute(described):
    """The tensor a graph gives, its leaves from who reads (`reading`). In 16 bits when its values fit there."""
    import gguf

    asked = {}

    def count(one):
        if isinstance(one, gguf.LazyBase):
            asked[id(one)] = asked.get(id(one), 0) + 1
            if asked[id(one)] == 1:
                count((one._args, tuple(one._kwargs.values())))
        elif isinstance(one, (list, tuple)):
            for part in one:
                count(part)

    count(described)
    kept = {}

    def value(one):
        if isinstance(one, gguf.LazyBase):
            if one._data is not None:
                return one._data
            if id(one) in kept:
                return kept[id(one)]
            made = one._func(*value(one._args), **{name: value(part) for name, part in one._kwargs.items()})
            # (Only what is asked twice is held: the rest goes as soon as it has served.)
            if asked[id(one)] > 1:
                kept[id(one)] = made
            return made
        if isinstance(one, (list, tuple)):
            return type(one)(value(part) for part in one)
        return one

    with Moved():
        return value(described)


def leaves(described):
    """The tensors of the files a graph reads."""
    import gguf

    found, seen = {}, set()

    def walk(one):
        if isinstance(one, Leaf):
            found[one] = None
        elif isinstance(one, gguf.LazyBase):
            if id(one) not in seen:
                seen.add(id(one))
                walk((one._args, tuple(one._kwargs.values())))
        elif isinstance(one, (list, tuple)):
            for part in one:
                walk(part)

    walk(described)
    return list(found)


def hollow(make):
    """What `make()` gives, computed on nothing: (the tensor, without its numbers; each leaf it reads, and the tensor that
    stood for it)."""
    import torch

    read = {}

    def give(leaf):
        read[leaf] = torch.empty(leaf.size, dtype=torch.uint8, device='meta')
        return read[leaf]

    with reading(give), Moved():
        return make(), read


def in_file(made, read, columns):
    """Where the rows of what a graph gives lie in a file, when it is made of whole rows of one tensor of it: that tensor
    itself, or some of it (the gates of the experts, of a tensor that holds their gates and their ups). [Leaf], in the order
    of the rows, or None."""
    if len(read) != 1:
        return None
    ((leaf, raw),) = read.items()
    dtype = next((name for name, one in _names().items() if one == made.dtype), None)
    if dtype is None or made.untyped_storage()._cdata != raw.untyped_storage()._cdata:
        return None
    # The last sides, as long as their numbers follow each other: a block of the file.
    block, side = 1, made.dim()
    while side and made.stride(side - 1) == block:
        side -= 1
        block *= made.shape[side]
    if block % columns:
        return None
    each, found = made.element_size(), []
    for place in itertools.product(*(range(count) for count in made.shape[:side])):
        at = made.storage_offset() + sum(step * made.stride(one) for one, step in enumerate(place))
        found.append(Leaf(leaf.path, leaf.offset + at * each, block * each, dtype, (block // columns, columns)))
    return found
