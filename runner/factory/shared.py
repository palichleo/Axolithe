"""The memory of the engine's calculation, seen as a tensor of PyTorch where it lies: nothing is copied.

The engine and PyTorch compute on the same card in the same process. A capsule of DLPack (the format libraries lend each
other their tensors in) says where the numbers are; they stay the engine's, and are only good until it goes on.
"""

import ctypes
from ctypes import CFUNCTYPE, POINTER, Structure, c_char_p, c_int32, c_int64, c_uint8, c_uint16, c_uint64, c_void_p


class _Tensor(Structure):
    _fields_ = [
        ('data', c_void_p),
        ('device_type', c_int32),
        ('device_id', c_int32),
        ('ndim', c_int32),
        ('code', c_uint8),
        ('bits', c_uint8),
        ('lanes', c_uint16),
        ('shape', POINTER(c_int64)),
        ('strides', POINTER(c_int64)),
        ('byte_offset', c_uint64),
    ]


class _Managed(Structure):
    pass


_Free = CFUNCTYPE(None, POINTER(_Managed))
_Managed._fields_ = [('tensor', _Tensor), ('context', c_void_p), ('free', _Free)]

_capsule = ctypes.pythonapi.PyCapsule_New
_capsule.restype, _capsule.argtypes = ctypes.py_object, [c_void_p, c_char_p, c_void_p]
# What describes each loan, until PyTorch says it is over: the last view of these numbers may outlive the tensor first given.
_loans = {}
_over = _Free(lambda loan: _loans.pop(ctypes.addressof(loan.contents), None) and None)
CPU, CUDA = 1, 2
# (Of DLPack: 0 whole, 1 whole and never less than nothing, 2 with a comma, 4 the 16 bits of brain floats.)
KINDS = {'f32': (2, 32), 'f16': (2, 16), 'bf16': (4, 16), 'i32': (0, 32), 'i64': (0, 64), 'u8': (1, 8)}


def lent(address, shape, strides, kind, card=None):
    """The numbers at this address of a card, or of the RAM, `shape` and `strides` in numbers."""
    import torch

    sides = (c_int64 * len(shape))(*shape)
    steps = (c_int64 * len(shape))(*strides)
    code, bits = KINDS[kind]
    device = (CPU, 0) if card is None else (CUDA, card)
    loan = _Managed(_Tensor(address, *device, len(shape), code, bits, 1, sides, steps, 0), None, _over)
    _loans[ctypes.addressof(loan)] = loan, sides, steps
    return torch.from_dlpack(_capsule(ctypes.addressof(loan), b'dltensor', None))
