"""Rounding with the error carried on to the next weights, for the types of ggml: the same types, the same number of bytes.

Known methods, set together. The error of a weight is made up for by those that follow (GPTQ, Frantar and others, 2022). What the
texts say of how the columns go together is cleaned of what they are too few to say (`cleaned`), for the texts that were not shown.
The scale of each small block is chosen by playing its rounding to the end (Schur Replay, arXiv 2609.36654, 2026): it adds little.
Each slice of a row was rounded before those that follow, as if they could make up for all of it: once they are rounded too, it is
gone over again, for what they really leave (coordinate descent: QuantEase, arXiv 2309.01885, 2023; `_Again`).
"""

import math

from runner.factory.rounding.kernels import kernel, run
from runner.factory.rounding.plain import round_rows
from runner.factory.rounding.types import BLOCKS, GRIDS, Type, grid, small

FILES = ('arithmetic', 'searches', 'blocks', 'replay')
# The same for the types whose weights are written by groups; and the scales tried for each of their small blocks, a thread each (with 7, the errors are
# smaller by 0.3 %; with 1, larger by 0.7 %).
GRID_FILES, TRIES = ('arithmetic', 'lattice', 'carry'), 3
# The columns of a block of that calculation.
BLOCK = 256
# Threads that share a row: one for each try when there are rows enough to fill the card, fewer when they are few.
TEAMS = (5, 16)
# The rows of a matrix that go through a product together. The last digit of a card's product depends on how many there are: a row is always
# with the same ones, whatever the work was cut in, or gone on with from.
TOGETHER = 256
# How many times what is added to a diagonal is multiplied by four, when that was too little.
MORE = 6
# How many times every slice is gone over again: once takes a tenth of the errors away, for as long again; twice, two hundredths more.
TURNS = 1


class Unfit(ValueError):
    """How these columns go together does not factor: what is noted of it is lost in its own noise."""


def share(much, columns, tokens):
    """What to add to the diagonal of how so many columns go together, in means of it (`cleaned`), when so many tokens told it. What few tokens say
    of many columns is off by about √(columns / tokens): `much` of that. (Qwen 3.5 4B, 98 tokens a column: 0.1 to 0.3 lose the least; the experts
    of Qwen 4, 3 tokens a column: 0.6 to 1. 30 December 2026.)"""
    return much * math.sqrt(columns / max(1, tokens))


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
    return name in BLOCKS


def fits(columns):
    """Can a row of this length be rounded so? Its types are made of big blocks, and nothing else."""
    return columns % BLOCK == 0


def lots(first, count, rows):
    """How `count` rows of a matrix of `rows`, from this one, are lined up to go through products with the same ones as ever: (the empty rows
    to put before them, those after, how many go together, one lot after another)."""
    start, stop = first // TOGETHER * TOGETHER, min(rows, -(-(first + count) // TOGETHER) * TOGETHER)
    return first - start, stop - first - count, [min(TOGETHER, stop - at) for at in range(start, stop, TOGETHER)]


def round_replayed(name, rows, follow, left, into=None, team=TEAMS[-1], together=None, turns=TURNS):
    """`rows`: numbers of 32 bits, shared out equally among the experts of `follow` and `left`, in their order; `together`: of those of each
    expert, how many go through a product at a time, one lot after another (all of them when it does not say). Gives the bytes,
    written in `into` when it is given, and what is written less what was there."""
    import torch

    kind, card, (count, columns), experts = Type(name), rows.device, rows.shape, len(follow)
    each, slices, scales = count // experts, columns // 256, 256 // small(name)
    files, table, threads = FILES, (), scales
    if name in GRIDS:
        files, table, team = GRID_FILES, (grid(name, card),), TRIES
        threads = 256 // table[0].shape[1]
    left = (left / left.mean(-1, keepdim=True)).contiguous()
    rows, follow, settings = rows.contiguous(), follow.contiguous(), {'TYPE': kind.number, 'NOTED': 1, 'SOURCE': 0}
    error, codes = torch.zeros_like(rows), torch.empty(count, columns, dtype=torch.uint8, device=card)
    coarse = torch.empty(slices, count, 2, device=card)
    ranks = torch.empty(slices, count, 2 * scales, dtype=torch.int8, device=card)
    play = kernel(card, 'replay', files, exact=False, TEAM=team, **settings)
    for slice_ in range(slices):
        at = 256 * slice_
        aim = rows[:, at : at + 256].contiguous()
        if slice_:
            passed = _by_lots(error.view(experts, each, columns)[:, :, :at], together, lambda some: some @ follow[:, :at, at : at + 256])  # noqa: B023
            aim = aim - passed.view(count, 256)
        coarse[slice_], ranks[slice_] = round_rows(name, aim, left[:, at : at + 256].contiguous(), each, scales=True)
        run(play, card, count * team, 8 * team, [aim, rows, follow, left, coarse[slice_], ranks[slice_], error, codes, count, columns, at, each, *table])
    if turns and slices > 1:
        weighed = follow * left[:, None]
        again = [_Again(weighed, follow, 256 * slice_) for slice_ in range(slices)]
        del weighed
        for one in again * turns:
            one(play, team, rows, error, codes, coarse, ranks, each, together, table)
    into = torch.empty(count * kind.row(columns), dtype=torch.uint8, device=card) if into is None else into
    pack = kernel(card, 'packed', files, exact=False, TEAM=team, **settings)
    run(pack, card, count * slices * threads, threads, [codes, coarse, ranks, into, count, columns])
    return into, error


def _by_lots(rows, together, make):
    """What `make` gives of the rows of each expert, as many at a time as `together` says (`round_replayed`)."""
    import torch

    return torch.cat([make(part) for part in rows.split(together or rows.shape[1], 1)], 1)


class _Again:
    """A slice gone over again, from its column `at` on, all the others being what they are: what would best make up for their errors is
    rounded as a slice alone, and kept, row by row, where it costs less."""

    def __init__(self, weighed, follow, at):
        """`weighed` · `follow`ᵀ: how the columns go together."""
        import torch

        self.at, heard = at, weighed @ follow[:, at : at + 256].mT
        self.heard = heard[:, at : at + 256].contiguous()
        carried, last = cleaned(self.heard.clone(), 0)
        self.follow, self.left = carried.contiguous(), (last / last.mean(-1, keepdim=True)).contiguous()
        self.asked = heard @ torch.linalg.inv(self.heard)
        self.asked[:, at : at + 256] = 0

    def __call__(self, play, team, rows, error, codes, coarse, ranks, each, together, table):
        import torch

        (count, columns), card, slice_, here = rows.shape, rows.device, self.at // 256, slice(self.at, self.at + 256)
        whole = error.view(-1, each, columns)
        shift = _by_lots(whole, together, lambda some: some @ self.asked).neg_()
        aim = (rows[:, here] + shift.view(count, 256)).contiguous()
        found, levels, chosen = torch.empty(count, 256, device=card), torch.empty(count, 256, dtype=torch.uint8, device=card), ranks[slice_].clone()
        run(play, card, count * team, 8 * team, [aim, aim, self.follow, self.left, coarse[slice_], chosen, found, levels, count, 256, 0, each, *table])
        found = found.view_as(shift)
        less = (self._cost(found, together) < self._cost(whole[:, :, here] - shift, together)).view(count, 1)
        error[:, here] = torch.where(less, (found + shift).view(count, 256), error[:, here])
        codes[:, here] = torch.where(less, levels, codes[:, here])
        ranks[slice_] = torch.where(less, chosen, ranks[slice_])

    def _cost(self, rows, together):
        return _by_lots(rows, together, lambda some: ((some @ self.heard) * some).sum(-1))
