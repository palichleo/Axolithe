"""LoKr: ΔW = w1 ⊗ w2 x scale, each whole or the product of two matrices (LyCORIS 1e08077, functional/lokr.py; PEFT
ffbece5, tuners/lokr/layer.py).

The scale is the alpha over the rank of what is a product; with both whole there is no rank, and no scale: such files
keep an alpha that says nothing. For a convolution the kernel is with the inputs of w2, or in `t2`, and `w2_a` is then
stored turned, [rank, outputs]."""

import math

from runner.models.adapters.form import Change, Kron, flat
from runner.models.adapters.lora import with_kernel

NAME = 'LoKr'
ROLES = {'lokr_' + role: 'lokr_' + role for role in ('w1', 'w1_a', 'w1_b', 'w2', 'w2_a', 'w2_b', 't2')}


def missing(roles):
    for half in ('lokr_w1', 'lokr_w2'):
        if half not in roles:
            lacking = [role for role in (half + '_a', half + '_b') if role not in roles]
            if lacking:
                return half if len(lacking) == 2 else lacking[0]
    return None


def _size(shapes, half, mid=None):
    """[outputs, inputs] of a half of the product, None when its two matrices do not go together."""
    if half in shapes:
        whole = shapes[half]
        return [whole[0], math.prod(whole[1:])] if len(whole) > 1 else None
    a, b = shapes[half + '_a'], shapes[half + '_b']
    a = a[::-1] if mid else a
    if len(a) != 2 or len(b) < 2 or a[1] != b[0] or mid and mid[:2] != [b[0], b[0]]:
        return None
    return [a[0], math.prod(b[1:]) * (math.prod(mid[2:]) if mid else 1)]


def fits(shapes, wanted):
    first, second = _size(shapes, 'lokr_w1'), _size(shapes, 'lokr_w2', shapes.get('lokr_t2'))
    if not first or not second:
        return False
    rows, *others = wanted['weight']
    return [first[0] * second[0], first[1] * second[1]] == [rows, math.prod(others)]


def change(parts):
    rank = None
    if parts.has('lokr_w1'):
        w1 = flat(parts.take('lokr_w1'))
    else:
        b = parts.take('lokr_w1_b')
        rank, w1 = b.shape[0], parts.take('lokr_w1_a').float() @ b.float()
    if parts.has('lokr_w2'):
        w2 = [flat(parts.take('lokr_w2'))]
    else:
        a, b = parts.take('lokr_w2_a'), parts.take('lokr_w2_b')
        rank = b.shape[0]
        w2 = [with_kernel(parts.take('lokr_t2'), b), a.t()] if parts.has('lokr_t2') else [flat(b), a]
    return Change([Kron(w1, w2, parts.strength * (parts.scale(rank) if rank else 1))])
