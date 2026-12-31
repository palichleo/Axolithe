"""Whole differences: what is added, as it is, to a weight, a bias, a norm or any other tensor of the model.

`diff` and `diff_b` (LyCORIS 1e08077, modules/full.py, and what extracts a LoRA from two models), `w_norm` and `b_norm`
(LyCORIS, modules/norms.py), `diff_m`, a difference for the modulation a block keeps beside its layers (the step
LoRAs of Wan)."""

from runner.models.adapters.form import Change, Whole, flat

NAME = 'diff'
ROLES = {'diff': 'diff', 'w_norm': 'diff', 'diff_m': 'diff', 'diff_b': 'diff_b', 'b_norm': 'diff_b'}


def missing(_roles):
    return None


def fits(shapes, wanted):
    return all(shape == wanted.get('bias' if role == 'diff_b' else 'weight') for role, shape in shapes.items())


def change(parts):
    made = Change([Whole(flat(parts.mapped('diff')), parts.strength)] if parts.has('diff') else [])
    if parts.has('diff_b'):
        # (In the precision of the bias it goes to: what is added is rounded as the bias is.)
        made.bias = parts.take('diff_b').to(parts.dtype) * parts.strength
    return made
