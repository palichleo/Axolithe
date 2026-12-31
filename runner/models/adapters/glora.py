"""GLoRA: ΔW = (W @ a1 @ a2 + b1 @ b2) x scale (LyCORIS 1e08077, modules/glora.py): the second pair is a LoRA; the first
reads the model's own matrix, and W @ a1 @ a2 is a pair as well once W @ a1 is computed.

`a1` is [inputs, rank], `a2` [rank, inputs], `b1` [outputs, rank], `b2` [rank, inputs]."""

from runner.models.adapters.form import Change, Pair, flat
from runner.models.adapters.lora import fits_pair, with_kernel

NAME = 'GLoRA'
ROLES = {name + '.weight': 'glora_' + name for name in ('a1', 'a2', 'b1', 'b2', 'bm')}


def missing(roles):
    return next((role for role in ('glora_a1', 'glora_a2', 'glora_b1', 'glora_b2') if role not in roles), None)


def fits(shapes, wanted):
    if len(wanted['weight']) != 2:
        # (A convolution keeps its kernel beside W @ a1 @ a2: no layer of a model read here is one.)
        return False
    inputs = wanted['weight'][1]
    first = fits_pair(shapes['glora_a2'], shapes['glora_a1'], [inputs, inputs])
    return first and fits_pair(shapes['glora_b2'], shapes['glora_b1'], wanted['weight'], shapes.get('glora_bm'))


def change(parts):
    a1, a2, b1, b2 = (parts.take('glora_' + name) for name in ('a1', 'a2', 'b1', 'b2'))
    rate = parts.strength * parts.scale(a2.shape[0])
    b2 = with_kernel(parts.take('glora_bm'), b2) if parts.has('glora_bm') else flat(b2)
    return Change([Pair(flat(a2), parts.weight() @ flat(a1).float(), rate), Pair(b2, flat(b1), rate)])
