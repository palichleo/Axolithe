"""The operations of the engine, as PyTorch does them, so that it can go through them backwards. What each means is what `ggml.h` says of it and
what its calculation on the processor does (llama.cpp, MIT); each is checked against what the engine found, on the model itself (`passing`).

A tensor has its sides the other way round here, as everywhere in PyTorch: [the third, the second, the rows, the numbers of a row].
"""

import math
import struct

# (`f(node, *sources)`: the numbers it gives, as wide as `node.shape`.)
OPERATIONS = {}


def operation(*names):
    def noted(function):
        for name in names:
            OPERATIONS[name] = function
        return function

    return noted


def real(node, rank):
    """One of its settings, written as a number with a comma."""
    return struct.unpack('f', struct.pack('i', node.settings[rank]))[0]


def spread(small, shape):
    """These numbers, repeated along each side to fill `shape` (ggml_repeat)."""
    times = [side // own for side, own in zip(shape, small.shape)]
    return small if all(one == 1 or own == 1 for one, own in zip(times, small.shape)) else small.repeat(*times)


@operation('ADD', 'SUB', 'MUL', 'DIV')
def _pair(node, one, other):
    other = spread(other, one.shape)
    return {'ADD': one.add, 'SUB': one.sub, 'MUL': one.mul, 'DIV': one.div}[node.what](other)


@operation('ADD1')
def _add_one(node, one, number):
    return one + number.reshape(-1)[0]


@operation('SCALE')
def _scale(node, one):
    return one * real(node, 0) + real(node, 1)


@operation('REPEAT')
def _repeat(node, one, *_):
    return spread(one, node.shape).expand(node.shape)


@operation('CONT', 'DUP', 'CPY')
def _same(node, one, *_):
    return one.reshape(node.shape)


@operation('FILL')
def _fill(node, one):
    import torch

    return torch.full(node.shape, real(node, 0), device=one.device)


@operation('CONCAT')
def _concat(node, one, other):
    import torch

    return torch.cat([one, other], 3 - node.settings[0])


@operation('PAD')
def _pad(node, one):
    import torch.nn.functional as F

    before, after = node.settings[0:8:2], node.settings[1:8:2]
    return F.pad(one, [side for pair in zip(before, after) for side in pair])


@operation('SQR')
def _square(node, one):
    return one.square()


@operation('SQRT')
def _root(node, one):
    return one.sqrt()


@operation('LOG')
def _log(node, one):
    return one.log()


@operation('SIN')
def _sin(node, one):
    return one.sin()


@operation('COS')
def _cos(node, one):
    return one.cos()


@operation('CLAMP')
def _clamp(node, one):
    return one.clamp(real(node, 0), real(node, 1))


@operation('SUM')
def _sum(node, one):
    return one.sum().reshape(node.shape)


@operation('SUM_ROWS')
def _sum_rows(node, one):
    return one.sum(-1, keepdim=True)


@operation('MEAN')
def _mean(node, one):
    return one.mean(-1, keepdim=True)


@operation('CUMSUM')
def _cumsum(node, one):
    return one.cumsum(-1)


@operation('SILU')
def _silu(node, one):
    import torch.nn.functional as F

    return F.silu(one)


@operation('GELU')
def _gelu(node, one):
    import torch.nn.functional as F

    return F.gelu(one, approximate='tanh')


@operation('GELU_ERF')
def _gelu_erf(node, one):
    import torch.nn.functional as F

    return F.gelu(one)


@operation('GELU_QUICK')
def _gelu_quick(node, one):
    return one * (1.702 * one).sigmoid()


@operation('RELU')
def _relu(node, one):
    return one.relu()


@operation('SIGMOID')
def _sigmoid(node, one):
    return one.sigmoid()


@operation('TANH')
def _tanh(node, one):
    return one.tanh()


@operation('SOFTPLUS')
def _softplus(node, one):
    import torch.nn.functional as F

    return F.softplus(one)


@operation('EXP')
def _exp(node, one):
    return one.exp()


@operation('NEG')
def _neg(node, one):
    return -one


@operation('ABS')
def _abs(node, one):
    return one.abs()


@operation('SGN')
def _sign(node, one):
    return one.sign()


# The curves that open a door to other numbers (ggml_glu): the half that opens, the half that goes through.
CURVES = {'SWIGLU': _silu, 'GEGLU': _gelu, 'GEGLU_ERF': _gelu_erf, 'GEGLU_QUICK': _gelu_quick, 'REGLU': _relu, 'GLU': _sigmoid}


@operation(*CURVES)
def _door(node, one, other=None):
    if other is None:
        one, other = one.chunk(2, -1)
        one, other = (other, one) if node.settings[1] else (one, other)
    return CURVES[node.what](node, one) * other


@operation('RMS_NORM')
def _rms_norm(node, one):
    return one * (one.square().mean(-1, keepdim=True) + real(node, 0)).rsqrt()


@operation('NORM')
def _norm(node, one):
    one = one - one.mean(-1, keepdim=True)
    return one * (one.square().mean(-1, keepdim=True) + real(node, 0)).rsqrt()


@operation('L2_NORM')
def _l2_norm(node, one):
    return one / one.square().sum(-1, keepdim=True).sqrt().clamp_min(real(node, 0))


@operation('SOFT_MAX')
def _soft_max(node, one, mask=None):
    one = one * real(node, 0)
    return (one if mask is None else one + spread(mask, one.shape)).softmax(-1)


@operation('GET_ROWS')
def _rows(node, one, which):
    # […, rows, numbers] taken at [the third of `one`, its second, rows wanted]
    import torch

    which = which.long()[0]
    ahead = [torch.arange(side, device=one.device).view(*shape) for side, shape in ((one.shape[0], (-1, 1, 1)), (one.shape[1], (1, -1, 1)))]
    return one[ahead[0], ahead[1], which.expand(one.shape[0], one.shape[1], -1)].reshape(node.shape)


@operation('SET_ROWS')
def _set_rows(node, rows, which, into):
    import torch

    which = which.long()[0].expand(into.shape[0], into.shape[1], -1)
    ahead = [torch.arange(side, device=rows.device).view(*shape) for side, shape in ((into.shape[0], (-1, 1, 1)), (into.shape[1], (1, -1, 1)))]
    return into.index_put((ahead[0], ahead[1], which), rows.to(into.dtype))


@operation('MUL_MAT')
def _product(node, one, other):
    # (Neither is a matrix of the model: that is `products`.)
    return other @ one.transpose(-1, -2).to(other.dtype)


def turns(node, places):
    """The cosine and the sine by which each pair of numbers turns, at each place: [places, pairs] (ops.cpp, ggml_rope_cache_init and
    ggml_mrope_cache_init). `places`: as the engine gives them."""
    import torch

    dims, mode, origin = node.settings[1], node.settings[2], node.settings[4]
    base, scale, beyond, size, fast, slow = (real(node, rank) for rank in range(5, 11))
    sections, count, pairs = node.settings[11:15], node.shape[1], torch.arange(dims // 2, device=places.device)
    places = places.reshape(-1).float()
    if mode & 8:
        # (Several places for each token: which of them turns this pair.)
        t, h, w, _ = sections
        pairs_ = pairs % sum(sections)
        if mode == 40:
            kind = torch.full_like(pairs, 3)
            for which, rank, side in ((0, 0, t), (1, 1, h), (2, 2, w)):
                kind = torch.where((pairs_ % 3 == rank) & (pairs_ < 3 * side), which, kind)
        else:
            kind = (pairs_ >= t).int() + (pairs_ >= t + h).int() + (pairs_ >= t + h + w).int()
        places = places.view(4, count)[kind.long()].T
    else:
        places = places.view(count, 1)
    return places, base ** (-2 * pairs / dims), (scale, beyond, size, fast, slow, origin, dims, base)


@operation('ROPE')
def _rope(node, one, places, factors=None):
    import torch

    places, speeds, (scale, beyond, size, fast, slow, origin, dims, base) = turns(node, places)
    if factors is not None:
        speeds = speeds / factors.reshape(-1)[: len(speeds)]
    far = places * speeds
    angles = far * scale
    if beyond:

        def at(beta):
            return dims * math.log(origin / (beta * 2 * math.pi)) / (2 * math.log(base))

        low, high = max(0, math.floor(at(fast))), min(dims - 1, math.ceil(at(slow)))
        ramp = 1 - ((torch.arange(dims // 2, device=one.device) - low) / max(0.001, high - low)).clamp(0, 1)
        angles, size = angles * (1 - ramp * beyond) + far * ramp * beyond, size * (1 + 0.1 * math.log(1 / scale))
    cos, sin = angles.cos()[:, None] * size, angles.sin()[:, None] * size
    first = node.settings[15]
    ahead, turned, behind = one[..., :first], one[..., first : first + dims], one[..., first + dims :]
    if node.settings[2] == 0:
        a, b = turned.unflatten(-1, (-1, 2)).unbind(-1)
        turned = torch.stack([a * cos - b * sin, a * sin + b * cos], -1).flatten(-2)
    else:
        a, b = turned.chunk(2, -1)
        turned = torch.cat([a * cos - b * sin, a * sin + b * cos], -1)
    return torch.cat([ahead, turned, behind], -1)


@operation('FLASH_ATTN_EXT')
def _attention(node, asks, keys, values, mask=None, sinks=None, rows=None, *more):
    # asks [slices, heads, asks, d], keys and values [slices or 1, heads of keys, places, d], mask [slices or 1, heads or 1, asks, places]
    import torch

    scale, bias, cap = (real(node, rank) for rank in range(3))
    if sinks is not None or bias or any(one is not None for one in more):
        raise NotImplementedError('FLASH_ATTN_EXT')
    keys, values = keys.to(asks.dtype), values.to(asks.dtype)
    if rows is not None:
        # (Each slice looks at its own list of places.)
        listed = rows.long().reshape(len(asks), -1)
        keys, values = (one[0][:, listed.clamp_min(0)].transpose(0, 1) for one in (keys, values))
        mask = mask.masked_fill((listed < 0)[:, None, None], -math.inf)
    times = asks.shape[1] // keys.shape[1]
    keys, values = (one.repeat_interleave(times, 1) if times > 1 else one for one in (keys, values))
    keys, values = (one.expand(len(asks), -1, -1, -1) for one in (keys, values))
    score = asks @ keys.transpose(-1, -2) * (scale / cap if cap else scale)
    score = cap * score.tanh() if cap else score
    if mask is not None:
        mask = mask[..., : score.shape[-2], :].to(score.dtype)
        score = score + spread(mask, (len(score), score.shape[1], *mask.shape[2:]))
    return (score.softmax(-1) @ values).transpose(1, 2)


@operation('SSM_CONV')
def _conv(node, heard, kernel):
    # heard [1, pieces, inside, places before and after], kernel [1, 1, inside, places] -> [1, pieces, places, inside]
    import torch.nn.functional as F

    kernel = kernel[0, 0]
    return F.conv1d(heard[0], kernel[:, None], groups=len(kernel)).transpose(-1, -2)[None]


@operation('CONV_2D_DW')
def _conv_apart(node, kernel, heard):
    import torch.nn.functional as F

    pairs = [tuple(reversed(node.settings[at : at + 2])) for at in (0, 2, 4)]
    return F.conv2d(heard, kernel, None, *pairs, groups=len(kernel))


@operation('GATED_DELTA_NET')
def _delta_net(node, asks, keys, values, gates, betas, state, *replayed):
    """asks and keys [pieces, tokens, heads, d], values [pieces, tokens, heads, e], gates and betas [pieces, tokens, heads, 1], and the state
    before [pieces, heads, e, d]. A token t writes u = β (v − what the state says of k) under its key, once the state has faded by eᵍ: what
    each has to write is found at once, from a triangle of equations (Yang et al., 2024, arXiv:2406.06484), not one after another."""
    import torch

    if replayed or gates.shape[-1] != 1:
        raise NotImplementedError('GATED_DELTA_NET')
    heads = values.shape[2]
    asks, keys = (spread(one, (*one.shape[:2], heads, one.shape[3])) for one in (asks, keys))
    asks, keys, values = (one.transpose(1, 2) for one in (asks, keys, values))
    fades, betas = gates[..., 0].transpose(1, 2).cumsum(-1), betas.transpose(1, 2)
    before = torch.ones(asks.shape[2], asks.shape[2], device=asks.device, dtype=torch.bool).tril()
    # How much of what the token s wrote is left at t (nothing yet when it comes after).
    left = (fades[..., :, None] - fades[..., None, :]).masked_fill(~before, -math.inf).exp()
    first = fades.exp()[..., None]
    known = betas * left * (keys @ keys.transpose(-1, -2)) * before.tril(-1)
    wanted = betas * (values - first * (keys @ state.transpose(-1, -2)))
    written = torch.linalg.solve_triangular(known + torch.eye(len(before), device=asks.device), wanted, upper=False, unitriangular=True)
    said = first * (asks @ state.transpose(-1, -2)) + (left * (asks @ keys.transpose(-1, -2))) @ written
    said = said.transpose(1, 2) / math.sqrt(values.shape[-1])
    # (Followed by the state it ends in, that only the next piece would read.)
    return torch.cat([said.reshape(-1), said.new_zeros(math.prod(node.shape) - said.numel())]).view(node.shape)


@operation('DSV4_HC_PRE')
def _streams_before(node, streams, weights):
    # streams [1, tokens, streams, d]; weights, a door for each number, or one for each stream
    if node.settings[1]:
        return real(node, 0) * (streams * weights.sigmoid()).sum(2)[:, None].reshape(node.shape)
    return real(node, 0) * (streams * weights.reshape(*streams.shape[:3], 1)).sum(2).reshape(node.shape)


@operation('DSV4_HC_POST')
def _streams_after(node, one, streams, doors, mixed=None):
    # one [1, 1, tokens, d]; streams [1, tokens, streams, d]; doors [1, 1, tokens, streams]; mixed [1, tokens, from, to]
    added = one[0, 0][:, None] * doors[0, 0][..., None]
    left = streams[0] if mixed is None else mixed[0].transpose(-1, -2) @ streams[0]
    return (added + left)[None]
