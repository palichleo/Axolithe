"""The rounding of llama.cpp, on the card: the very bytes its library gives, with the notes of the columns or without."""

from runner.factory.rounding.kernels import kernel, run
from runner.factory.rounding.types import SOURCES, WEIGHED, WIDE, Type

# Threads of a group, for the kernels where each thread works alone.
GROUP = 256


def source_of(weights):
    """The number a kernel knows the type of these weights by."""
    import torch

    names = {torch.bfloat16: 'bf16', torch.float16: 'f16', torch.float32: 'f32'}
    return Type(names[weights.dtype]).number


def round_rows(name, rows, notes=None, per_slice=None, first=0, *, into=None, scales=False, judged=None):
    """`rows`: whole rows of a tensor, on a card, the first of them its row `first`; `notes`: a line of notes for each
    `per_slice` rows (an expert), or none. Gives the bytes, written in `into` when it is given; with `scales`, the scales
    alone (coarse, ranks); with `judged`, (heard, mean), what the rounding costs each block, on four numbers (judge.cu)."""
    import torch

    kind, card = Type(name), rows.device
    count, columns = rows.shape
    kind.row(columns)
    rows = rows.contiguous()
    blocks, per_row = count * columns // kind.block, columns // kind.block
    settings = {'TYPE': kind.number, 'NOTED': notes is not None, 'SOURCE': source_of(rows)}
    place = [blocks, per_row, per_slice or count, first if per_slice else 0]
    heard, mean = judged or (None, None)
    bytes_ = None
    if not (scales or judged):
        bytes_ = torch.empty(blocks * kind.bytes, dtype=torch.uint8, device=card) if into is None else into
    sums = torch.empty(blocks, 4, dtype=torch.float64, device=card) if judged else None
    if kind.name in WIDE:
        small = 16 if kind.name in ('q2_k', 'q3_k', 'q6_k') else 32
        each = 256 // small
        coarse = torch.empty(blocks, 2, device=card) if scales else None
        ranks = torch.empty(blocks, 2 * each, dtype=torch.int8, device=card) if scales else None
        files = ('arithmetic', 'searches', 'blocks', 'judge', 'wide')
        group = 8 * each
        run(kernel(card, 'round_rows', files, **settings), card, blocks * each, group, [rows, notes, bytes_, coarse, ranks, sums, heard, mean, *place])
        return (coarse, ranks) if scales else (bytes_ if judged is None else sums)
    files = ('arithmetic', 'searches', 'judge', 'narrow')
    energy = None
    if notes is not None and kind.name in WEIGHED:
        energy = torch.empty(count, device=card)
        run(kernel(card, 'row_energy', files, **settings), card, count, GROUP, [rows, energy, count, columns])
    run(kernel(card, 'round_rows', files, **settings), card, blocks, GROUP, [rows, notes, bytes_, sums, heard, mean, energy, *place])
    return bytes_ if judged is None else sums
