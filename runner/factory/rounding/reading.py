"""What the bytes of a type say, on the card: the numbers of its weights, and where each block keeps its scale."""

import functools

from runner.factory.rounding.kernels import kernel, run
from runner.factory.rounding.types import GRIDS, grid

# Where a block keeps its scale, 16 bits, and what it takes away from its weights, or adds to them, when it does (ggml-common.h).
SCALE = {'q8_0': 0, 'q4_0': 0, 'q4_1': 0, 'q5_0': 0, 'q5_1': 0, 'iq4_nl': 0, 'q2_k': 80, 'q3_k': 108, 'q4_k': 0, 'q5_k': 0, 'q6_k': 208}
SCALE |= {'iq4_xs': 0, 'iq3_xxs': 0, 'iq3_s': 0, 'iq2_s': 0}
LEAST = {'q4_1': 2, 'q5_1': 2, 'q2_k': 82, 'q4_k': 2, 'q5_k': 2}
FILES = ('arithmetic', 'reading')
# The threads of a group: each works alone.
GROUP = 256


def places(name):
    """Where a block of this type keeps its scales."""
    return [some[name] for some in (SCALE, LEAST) if name in some]


def _run(entry, kind, card, threads, *arguments):
    made = kernel(card, entry, FILES, exact=False, TYPE=kind.number, SOURCE=0, PARTS=len(places(kind.name)))
    run(made, card, threads, GROUP, arguments)


@functools.cache
def _table(name, card):
    """The points of the types that go by groups, as the kernels read them: the rank of the size of each weight, three bits each."""
    import torch

    if name not in GRIDS:
        return None
    sizes, ranks = grid(name, torch.device('cpu')).int().unique(return_inverse=True)
    return (ranks << (3 * torch.arange(ranks.shape[1]))).sum(1).int().to(card)


def numbers(kind, blocks):
    """The weights these bytes say, [blocks, bytes of a block]: [blocks, weights of a block]."""
    import torch

    out = torch.empty(len(blocks), kind.block, device=blocks.device)
    _run('numbers', kind, blocks.device, len(blocks) * kind.block // 8, blocks.contiguous(), _table(kind.name, blocks.device), out, len(blocks))
    return out


def pulls(kind, blocks, told, out):
    """Adds to `out`, [blocks, scales of a block], how a loss follows the logarithm of each scale, when `told` is how it follows each weight."""
    _run('pulls', kind, blocks.device, len(blocks), blocks, _table(kind.name, blocks.device), told.contiguous(), out, len(blocks))
