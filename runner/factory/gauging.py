"""What carrying the errors on gains on this very model: a few matrices rounded both ways, judged on texts kept apart.

Of what a few groups of matrices hear, one piece of text in five is added up a second time, apart (runner.factory.hearing,
`BESIDE`). Some of their rows are rounded as `llama-quantize` does, and with the errors carried on, both by what the other
pieces say; the energy they bring out of the fifth says what is left of it. On the texts it is set on, carrying the errors on
would flatter itself.
"""

from runner.factory import disk
from runner.factory.hearing import BESIDE, whole
from runner.factory.original import sampled
from runner.factory.rounding import replay
from runner.factory.rounding.plain import round_rows
from runner.factory.rounding.types import BLOCKS

# The rows that are rounded, of each matrix.
ROWS = 256


def gauged(heard):
    """The groups that can be: those a part of the texts was kept apart for."""
    return list(heard.about.get('beside', {}))


def _together(heard, group, card):
    return whole(heard.small(f'together.{group}').view(-1).to(card), heard.small(f'squares.{group}').view(-1).to(card))


def _energy(errors, together):
    """What these errors of its weights bring out of a matrix, for a token."""
    return float(((errors @ together) * errors).sum(dtype=errors.double().dtype))


def gains(source, heard, much, card):
    """{type: the part of the energy that is left when the errors are carried on} for this matrix (runner.factory.original), of a gauged
    group. `much`: what is added to how its columns go together (runner.factory.assembly, `Plan`)."""
    import numpy as np
    import torch
    from gguf import GGMLQuantizationType, quants

    group = heard.about['groups'][source.name]
    apart, part = _together(heard, group + BESIDE, card), heard.about['beside'][group]
    others = (_together(heard, group, card) - part * apart) / (1 - part)
    few = sampled(source, ROWS * source.columns)
    with disk.Reader(1, 1 << 23) as reader:
        wishes, made = few.gather(0, few.rows, card)
        reader.order(wishes).wait()
        rows = made().float()
    notes = others.diagonal().clamp_min(0)[None].contiguous()
    follow, left = replay.cleaned(others[None], replay.share(much, source.columns, (1 - part) * heard.about['tokens']))
    found = {}
    for kind in BLOCKS:
        plain = round_rows(kind, rows, notes).cpu().numpy().reshape(len(rows), -1)
        plain = quants.dequantize(plain, GGMLQuantizationType[kind.upper()]).astype(np.float32)
        _, carried = replay.round_replayed(kind, rows, follow, left)
        found[kind] = _energy(carried, apart) / max(_energy(torch.from_numpy(plain).to(card) - rows, apart), 1e-30)
    return found
