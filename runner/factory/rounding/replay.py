"""Rounding with the error carried on to the next weights, for the types of ggml: the same types, the same number of bytes.

Known methods, set together. The error of a weight is made up for by those that follow (GPTQ, Frantar and others, 2022). What the
texts say of how the columns go together is cleaned of what they are too few to say (`cleaned`), for the texts that were not shown.
The scale of each small block is chosen by playing its rounding to the end (Schur Replay, arXiv 2609.36654, 2026): it adds little.
"""

from runner.factory.rounding.kernels import kernel, run
from runner.factory.rounding.plain import round_rows
from runner.factory.rounding.types import WIDE, Type

FILES = ('arithmetic', 'searches', 'blocks', 'replay')
# The columns of a block of that calculation.
BLOCK = 256
# Threads that share a row: one for each try when there are rows enough to fill the card, fewer when they are few.
TEAMS = (5, 16)
# The rows of a matrix that go through a product together. The last digit of a card's product depends on how many there are: a row is always
# with the same ones, whatever the work was cut in, or gone on with from.
TOGETHER = 256
# How many times what is added to a diagonal is multiplied by four, when that was too little.
MORE = 6


class Unfit(ValueError):
    """How these columns go together does not factor: what is noted of it is lost in its own noise."""


def surely(make, share):
    """`cleaned` of what `make` gives, with more added to the diagonal as long as it does not factor: when a few rare tokens carry nearly
    all of what a matrix hears, the rest of it is only known to the noise of numbers of 16 bits."""
    for more in range(MORE):
        try:
            return cleaned(make(), share * 4**more)
        except Unfit:
            if more == MORE - 1:
                raise


def cleaned(together, share):
    """What replay needs of how the columns go together (`together`: [experts, columns, columns], made into it): (follow, left),
    where H + share · mean of its diagonal = follow · diag(left) · followᵀ, `follow` upper triangular with ones on its diagonal.

    Block by block from the last columns to the first: nearly all of it is products of matrices, for all the experts at once."""
    import torch

    columns, diagonal = together.shape[-1], together.diagonal(dim1=-2, dim2=-1)
    diagonal += diagonal.mean(-1, keepdim=True).clamp_min(1e-30) * share
    for stop in range(columns, 0, -BLOCK):
        first = max(0, stop - BLOCK)
        # (The factor that starts from the end is the usual one, of the same numbers the other way round.)
        lower, failed = torch.linalg.cholesky_ex(together[:, first:stop, first:stop].flip(-1, -2))
        if int(failed.abs().max()):
            raise Unfit('ce qu’entend cette matrice ne se factorise pas')
        own = lower.flip(-1, -2)
        together[:, first:stop, first:stop] = own
        together[:, first:stop, :first] = 0
        if first:
            identity = torch.eye(stop - first, device=own.device).expand_as(own)
            inverse = torch.linalg.solve_triangular(own, identity, upper=True)
            above = together[:, :first, first:stop] @ inverse.mT
            together[:, :first, first:stop] = above
            together[:, :first, :first].baddbmm_(above, above.mT, alpha=-1)
    scale = together.diagonal(dim1=-2, dim2=-1).clone()
    return together.div_(scale[:, None]), scale * scale


def replays(name):
    """Is this type rounded so? (8 bits lose nothing to speak of.)"""
    return name in WIDE


def fits(columns):
    """Can a row of this length be rounded so? Its types are made of big blocks, and nothing else."""
    return columns % BLOCK == 0


def lots(first, count, rows):
    """How `count` rows of a matrix of `rows`, from this one, are lined up to go through products with the same ones as ever: (the empty rows
    to put before them, those after, how many go together, one lot after another)."""
    start, stop = first // TOGETHER * TOGETHER, min(rows, -(-(first + count) // TOGETHER) * TOGETHER)
    return first - start, stop - first - count, [min(TOGETHER, stop - at) for at in range(start, stop, TOGETHER)]


def round_replayed(name, rows, follow, left, into=None, team=TEAMS[-1], together=None):
    """`rows`: numbers of 32 bits, shared out equally among the experts of `follow` and `left`, in their order; `together`: of those of each
    expert, how many go through a product at a time, one lot after another (all of them when it does not say). Gives the bytes,
    written in `into` when it is given, and what is written less what was there."""
    import torch

    kind, card, (count, columns), experts = Type(name), rows.device, rows.shape, len(follow)
    each, slices, small = count // experts, columns // 256, 16 if name in ('q2_k', 'q3_k', 'q6_k') else 32
    left = (left / left.mean(-1, keepdim=True)).contiguous()
    rows, follow, settings = rows.contiguous(), follow.contiguous(), {'TYPE': kind.number, 'NOTED': 1, 'SOURCE': 0}
    error, codes = torch.zeros_like(rows), torch.empty(count, columns, dtype=torch.uint8, device=card)
    coarse = torch.empty(slices, count, 2, device=card)
    ranks = torch.empty(slices, count, 2 * 256 // small, dtype=torch.int8, device=card)
    play = kernel(card, 'replay', FILES, exact=False, TEAM=team, **settings)
    for slice_ in range(slices):
        at = 256 * slice_
        aim = rows[:, at : at + 256].contiguous()
        if slice_:
            passed, aim = error.view(experts, each, columns)[:, :, :at], aim.view(experts, each, 256)
            parts = zip(aim.split(together or each, 1), passed.split(together or each, 1))
            aim = torch.cat([torch.baddbmm(*part, follow[:, :at, at : at + 256], alpha=-1) for part in parts], 1).view(count, 256)
        coarse[slice_], ranks[slice_] = round_rows(name, aim, left[:, at : at + 256].contiguous(), each, scales=True)
        run(play, card, count * team, 8 * team, [aim, rows, follow, left, coarse[slice_], ranks[slice_], error, codes, count, columns, at, each])
    into = torch.empty(count * kind.row(columns), dtype=torch.uint8, device=card) if into is None else into
    pack = kernel(card, 'packed', FILES, exact=False, TEAM=team, **settings)
    run(pack, card, count * slices * (256 // small), 256 // small, [codes, coarse, ranks, into, count, columns])
    return into, error
