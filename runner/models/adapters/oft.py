"""OFT and BOFT: the outputs of a layer (LyCORIS), or its inputs (PEFT), turned by small blocks.

LyCORIS 1e08077, functional/diag_oft.py and boft.py: `oft_blocks`, [count, size, size] for one turn (OFT) or [stages,
count, size, size] for several, each mixing channels twice as far apart (BOFT); `rescale`, a factor for each output;
`alpha`, which bounds the turn and scales nothing. The rotation of a block X is (I + Q)(I - Q)^-1, with Q = X - Xᵀ.
PEFT ffbece5, tuners/oft/layer.py and boft/layer.py: `oft_R.weight`, the upper triangle of each Q, whose rotation is
computed as the configuration of the adapter says; `boft_R`, the X of each stage, with Q = (X - Xᵀ) / 2 and a rotation
the other way, and `boft_s`, a factor for each output.

A strength between 0 and 1 brings each turn, and each factor, nearer to none: LyCORIS does so for its turns alone, and
its factors would stay at a strength of 0."""

import math

from runner.models.adapters.form import Change, Scale, Turn

NAME = 'OFT'
# What multiplies a matrix has no length of its own to be given (see dora.py).
MULTIPLIES = True
ROLES = {
    'oft_blocks': 'oft',
    'rescale': 'oft_factor',
    'oft_R.weight': 'oft_peft',
    'boft_R': 'boft_peft',
    'boft_s': 'boft_factor',
}


def missing(roles):
    return None if roles & {'oft', 'oft_peft', 'boft_peft'} else 'oft'


def unread(roles, said):
    """Whether the file lacks what its rotations are computed by (`said`, its configuration): PEFT has two ways, which
    turn opposite ways, and a third that bounds them (« COFT »), not read here."""
    return 'oft_peft' in roles and (not said or bool(said.get('coft')))


def _triangle(count):
    """The size of a block whose upper triangle holds `count` values, 0 when none does."""
    size = (1 + math.isqrt(1 + 8 * count)) // 2
    return size if size * (size - 1) // 2 == count else 0


def fits(shapes, wanted):
    if len(wanted['weight']) != 2:
        return False
    outputs, inputs = wanted['weight']
    factors = all(math.prod(shapes[role]) == outputs for role in ('oft_factor', 'boft_factor') if role in shapes)
    if 'oft_peft' in shapes:
        rows, size = shapes['oft_peft'][0], _triangle(shapes['oft_peft'][1])
        return size > 0 and (rows * size == inputs or rows == 1 and inputs % size == 0)
    blocks, channels = (shapes['oft'], outputs) if 'oft' in shapes else (shapes['boft_peft'], inputs)
    whole = len(blocks) in (3, 4) and blocks[-1] == blocks[-2] and blocks[-3] * blocks[-1] == channels
    stages = blocks[0] if len(blocks) == 4 else 1
    # (The channels a stage mixes, 2^stage x half a block apart, must be there twice.)
    return factors and whole and (stages == 1 or channels % (2 ** (stages - 1) * blocks[-1]) == 0)


def _cayley(q):
    """(I + q)(I - q)^-1 less the identity, that is 2 q (I - q)^-1: for each block of `q`."""
    import torch

    return 2 * torch.linalg.solve(torch.eye(q.shape[-1], device=q.device) - q, q, left=False)


def _spread(channels, apart, together, like):
    """The order that puts side by side the channels a stage mixes, `apart` from each other, moved `together` at a
    time."""
    import torch

    order = torch.arange(channels, device=like.device)
    return order.view(-1, 2, apart // together, together).transpose(1, 2).flatten()


def _lycoris(parts):
    blocks = parts.take('oft').float()
    channels, size = blocks.shape[-3] * blocks.shape[-1], blocks.shape[-1]
    q = blocks - blocks.transpose(-1, -2)
    bound = parts.alpha() or 0
    if bound > 0:
        bound, norm = bound * channels, float(q.norm()) + 1e-8
        q = q * bound / norm if norm > bound else q
    turns = _cayley(q) * parts.strength
    if blocks.ndim == 3:
        stages = [(turns, None)]
    else:
        # A stage of BOFT multiplies the columns, where OFT multiplies the rows.
        stages = [
            (turns[index].transpose(-1, -2), _spread(channels, 2**index * (size // 2), 1, blocks))
            for index in range(len(blocks))
        ]
    factor = parts.take('oft_factor').float().flatten() - 1 if parts.has('oft_factor') else None
    return Change(after=[Turn(stages, None if factor is None else factor * parts.strength)])


def _peft(parts):
    import torch

    said = parts.config
    held = parts.take('oft_peft').float()
    size = _triangle(held.shape[1])
    q = held.new_zeros(len(held), size, size)
    rows, columns = torch.triu_indices(size, size, 1, device=held.device)
    q[:, rows, columns] = held
    q = q - q.transpose(-1, -2)
    if said.get('use_cayley_neumann', True):
        # The first terms of the series, 2q + 2q² + …, the last one once (PEFT's three terms are four).
        terms, power, turns = int(said.get('num_cayley_neumann_terms', 5)), q, torch.zeros_like(q)
        terms = terms if terms < 3 else max(terms, 4)
        for index in range(1, terms):
            turns = turns + power * (1 if index == terms - 1 and terms > 2 else 2)
            power = power @ q
    else:
        turns = _cayley(-q)
    if len(turns) == 1:
        # One block for them all.
        turns = turns.expand(parts.weight().shape[1] // size, -1, -1)
    return Change(before=[Turn([(turns * parts.strength, None)])])


def _butterfly(parts):
    blocks = parts.take('boft_peft').float()
    channels, size = blocks.shape[1] * blocks.shape[2], blocks.shape[2]
    turns = _cayley(-(blocks - blocks.transpose(-1, -2)) / 2) * parts.strength
    stages = []
    for index in reversed(range(len(blocks))):
        order = None if len(blocks) == 1 else _spread(channels, 2**index * (size // 2), size // 2, blocks)
        stages.append((turns[index], order))
    after = []
    if parts.has('boft_factor'):
        after = [Scale((parts.take('boft_factor').float().flatten() - 1) * parts.strength)]
    return Change(after=after, before=[Turn(stages)])


def change(parts):
    if parts.has('oft_peft'):
        return _peft(parts)
    return _lycoris(parts) if parts.has('oft') else _butterfly(parts)
