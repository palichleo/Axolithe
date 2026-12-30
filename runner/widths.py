"""How one matrix of a model is stored at each width, and the way it is rounded to it.

At 8 bits it is the INT8 ConvRot of the published files (runner.convert). At 4 and 6 bits it is ComfyUI's W4A8 and
W6A8 as comfy-kitchen reads them (runner.models.precision): the same rotation, codes packed in bytes, a step for each
16 of a row, a scale for each row and, at 4 bits, the 16 levels the codes stand for. What a layer reads stays in
8 bits at every width.

A rounding is anything with these two methods; `Nearest` is the one there is:
  encode(stem, weight, bits) -> {suffix: tensor}   the tensors of `layout`, from the plain matrix
  loss(entry, bits) -> float                       the squared error `bits` puts on the answer of the model, from the
                                                   probe's entry for that layer (runner.split)
"""

import json

from runner.models.precision import GRAIN, LEVELS, PACKED, ROWS, STEPS

WIDTHS = (4, 6, 8)
GROUP = 256
SCALE = '.weight_scale'
NOTES = {
    8: {'format': 'int8_tensorwise', 'convrot': True, 'convrot_groupsize': GROUP},
    4: {'format': PACKED, 'group_size': GRAIN, 'convrot_groupsize': GROUP},
}
NOTES[6] = NOTES[4]


def note(bits):
    """What is written beside a layer of `bits` bits (`.comfy_quant`)."""
    return json.dumps(NOTES[bits]).encode()


def layout(shape, bits):
    """(suffix, type, shape, bytes) of each tensor that holds a matrix of `shape` in `bits` bits, its note apart."""
    rows, columns = shape
    if bits == 8:
        return [('.weight', 'I8', [rows, columns], rows * columns), (SCALE, 'F32', [rows, 1], rows * 4)]
    packed = columns * bits // 8
    held = [
        ('.weight', 'I8', [rows, packed], rows * packed),
        (STEPS, 'F8_E4M3', [rows, columns // GRAIN], rows * (columns // GRAIN)),
        (ROWS, 'F32', [rows], rows * 4),
    ]
    return held + ([(LEVELS, 'F32', [16], 64)] if bits == 4 else [])


def size(shape, bits):
    """The bytes a matrix of `shape` takes in `bits` bits."""
    return sum(held[3] for held in layout(shape, bits)) + len(note(bits))


class Nearest:
    """Each weight to the value nearest to it that its width has. At 4 and 6 bits, comfy-kitchen's own quantiser: the
    levels fitted to the matrix at 4 bits, the step of each group searched at 6."""

    def encode(self, stem, weight, bits):
        from runner import convert

        if bits == 8:
            integers, scale = convert.quantise(convert.rotate(weight))
            return {'.weight': integers, SCALE: scale}
        from comfy_kitchen.tensor.w4a8_int8 import quantize_w4a8_int8_weight

        codes, steps, rows, _none, levels = quantize_w4a8_int8_weight(
            weight, group_size=GRAIN, convrot_groupsize=GROUP, bits=bits
        )
        held = {'.weight': codes, STEPS: steps, ROWS: rows}
        return held if levels is None else held | {LEVELS: levels}

    def loss(self, entry, bits):
        return float(entry[f'c{bits} rtn'])


def decode(held, bits):
    """The plain matrix, in 32-bit floats, that the tensors of `encode` stand for."""
    import torch

    from runner import convert

    if bits == 8:
        return convert.rotate(held['.weight'].to(torch.float32) * held[SCALE])
    from comfy_kitchen.tensor.w4a8_int8 import dequantize_w4a8_int8_weight

    return dequantize_w4a8_int8_weight(
        held['.weight'],
        held[STEPS],
        held[ROWS],
        codebook=held.get(LEVELS),
        group_size=GRAIN,
        convrot_groupsize=GROUP,
        output_dtype=torch.float32,
    )
