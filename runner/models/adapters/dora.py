"""DoRA: what another adapter makes of a matrix, each of its rows (or of its columns) then brought to a length of its
own.

W' = (W + ΔW) x m / |W + ΔW| (PEFT ffbece5, tuners/lora/dora.py; LyCORIS 1e08077, functional/general.py,
weight_decompose): it goes with a LoRA, a LoHa or a LoKr. The lengths `m` are [outputs, 1], or [1, inputs] in older
files; a plain list is of outputs. |W + ΔW| is computed once, from the model's own matrix at the full strength of the
adapter.

A strength goes from W (0) to W' (1) in a straight line. (LyCORIS keeps ΔW whole at any strength: 0 would not give
the model back.)"""

from runner.models.adapters.form import Change, Scale

NAME = 'DoRA'
ROLES = {
    'dora_scale': 'length',
    'lora_magnitude_vector': 'length',
    'lora_magnitude_vector.weight': 'length',
    'magnitude': 'length',
}


def fits(shape, wanted):
    """Whether these lengths are those of the rows, or of the columns, of the matrix."""
    return len(wanted) == 2 and shape in ([wanted[0]], [wanted[0], 1], [1, wanted[1]])


def lengthened(change, length, weight, strength):
    """The change of an adapter at its full strength (`change`), its rows or columns brought to `length`."""
    import torch

    columns = length.ndim == 2 and length.shape[0] == 1 and weight.shape[0] != 1
    moved = weight + change.dense(weight)
    norm = moved.norm(dim=0 if columns else 1) + torch.finfo(moved.dtype).eps
    factor = length.float().flatten() / norm
    side = dict(by_column=factor * strength) if columns else dict(by_row=factor * strength)
    made = Change([term.scaled(**side) for term in change.terms])
    made.bias = None if change.bias is None else change.bias * strength
    (made.before if columns else made.after).append(Scale((factor - 1) * strength))
    return made
