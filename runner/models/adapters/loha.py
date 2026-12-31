"""LoHa: ΔW = (w1_a @ w1_b) * (w2_a @ w2_b) x scale, multiplied value by value (LyCORIS 1e08077, functional/loha.py;
PEFT ffbece5, tuners/loha/layer.py).

`w1_a` is [outputs, rank], `w1_b` [rank, inputs]. For a convolution the kernel may be in `t1` and `t2`, and the first
matrices are then stored turned, [rank, outputs]."""

from runner.models.adapters.form import Change, Hadamard, flat
from runner.models.adapters.lora import fits_pair, with_kernel

NAME = 'LoHa'
HALVES = (('w1_a', 'w1_b', 't1'), ('w2_a', 'w2_b', 't2'))
ROLES = {'hada_' + role: 'hada_' + role for half in HALVES for role in half}


def missing(roles):
    return next((role for a, b, _ in HALVES for role in ('hada_' + a, 'hada_' + b) if role not in roles), None)


def fits(shapes, wanted):
    held = []
    for a, b, t in HALVES:
        up, down, mid = shapes['hada_' + a], shapes['hada_' + b], shapes.get('hada_' + t)
        held.append(fits_pair(down, up[::-1] if mid else up, wanted['weight'], mid))
    return all(held)


def change(parts):
    halves = []
    for a, b, t in HALVES:
        up, down = parts.take('hada_' + a), parts.take('hada_' + b)
        rank = down.shape[0]
        if parts.has('hada_' + t):
            up, down = up.t(), with_kernel(parts.take('hada_' + t), down)
        halves.append((flat(up), flat(down)))
    return Change([Hadamard(*halves, parts.strength * parts.scale(rank))])
