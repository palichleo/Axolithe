"""LoRA: ΔW = up @ down x scale (PEFT ffbece5, tuners/lora/layer.py; LyCORIS 1e08077, functional/locon.py).

`down` is [rank, inputs], `up` [outputs, rank]. For a convolution, a matrix in the middle may hold the kernel. PEFT may
give `up` a bias (`lora_bias`), added to the layer's at the same scale."""

import math

from runner.models.adapters.form import Change, Pair, flat

NAME = 'LoRA'
ROLES = {
    'lora_A.weight': 'down',
    'lora_down.weight': 'down',
    'lora.down.weight': 'down',
    'lora_B.weight': 'up',
    'lora_up.weight': 'up',
    'lora.up.weight': 'up',
    'lora_mid.weight': 'mid',
    'lora_B.bias': 'up_bias',
}


def missing(roles):
    return next((role for role in ('down', 'up') if role not in roles), None)


def with_kernel(mid, down):
    """[rank, inputs x kernel]: the inputs' matrix of a pair whose kernel is in a tensor apart, [rank, rank, *kernel]
    (« tucker »): one matrix does the work of the two."""
    import torch

    return torch.einsum('m n ..., n j -> m j ...', mid.float(), flat(down).float()).flatten(1)


def fits_pair(down, up, wanted, mid=None):
    """Whether these sizes make a matrix of the size `wanted`, whole or flattened (see form.flat)."""
    if len(down) < 2 or len(up) < 2 or down[0] < 1 or math.prod(up[1:]) != (mid[0] if mid else down[0]):
        return False
    if mid and (len(mid) < 3 or mid[1] != down[0]):
        return False
    inputs = math.prod(down[1:]) * (math.prod(mid[2:]) if mid else 1)
    # A vector of the model (a norm's scale), or a small table kept in rows, takes a product of its size.
    return [up[0], inputs] == [wanted[0], math.prod(wanted[1:])] or inputs == 1 and up[0] == math.prod(wanted)


def fits(shapes, wanted):
    held = 'up_bias' not in shapes or shapes['up_bias'] == wanted.get('bias')
    return held and fits_pair(shapes['down'], shapes['up'], wanted['weight'], shapes.get('mid'))


def change(parts):
    down, up = parts.take('down'), flat(parts.take('up'))
    rate = parts.strength * parts.scale(down.shape[0])
    down = with_kernel(parts.take('mid'), down) if parts.has('mid') else flat(down)
    bias = parts.take('up_bias').to(parts.dtype) * rate if parts.has('up_bias') else None
    return Change([Pair(down, up, rate)], bias=bias)
