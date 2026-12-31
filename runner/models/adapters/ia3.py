"""IA3: a factor for each output of a layer, or for each of its inputs.

PEFT ffbece5, tuners/ia3/layer.py: `ia3_l`, the factor itself, [outputs, 1], which multiplies the bias too, or [1,
inputs]. LyCORIS 1e08077, modules/ia3.py: `weight`, what is added to 1, and `on_input`, which side it is for; the bias
stays."""

from runner.models.adapters.form import Change, Scale

NAME = 'IA3'
MULTIPLIES = True
ROLES = {'ia3_l': 'ia3', 'on_input': 'ia3_side'}
# `weight`, which any layer has, is read as one only beside the tensor that says what it is (see names.py).
WITH = {'on_input': {'weight': 'ia3_more'}}


def missing(roles):
    return None if 'ia3' in roles or 'ia3_more' in roles else 'ia3_more'


def fits(shapes, wanted):
    if len(wanted['weight']) != 2:
        return False
    outputs, inputs = wanted['weight']
    if 'ia3' in shapes:
        return shapes['ia3'] in ([outputs, 1], [1, inputs])
    return shapes['ia3_more'] in ([outputs], [inputs])


def change(parts):
    if parts.has('ia3'):
        factor = parts.take('ia3').float()
        more, inputs = factor.flatten() - 1, factor.shape[0] == 1
    else:
        more, inputs = parts.take('ia3_more').float(), bool(parts.take('ia3_side').item())
    more = more * parts.strength
    if inputs:
        return Change(before=[Scale(more)])
    bias = parts.bias() if parts.has('ia3') else None
    return Change(after=[Scale(more)], bias=None if bias is None else (bias.float() * more).to(parts.dtype))
