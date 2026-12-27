"""SeedVR2 (one-step diffusion restoration), 7B and 3B, native port for still images.

Architecture after ByteDance-Seed/SeedVR and numz/ComfyUI-SeedVR2_VideoUpscaler (both
Apache-2.0): a native-resolution DiT whose blocks alternate shifted 3D windows; inside a
window the video tokens attend jointly with the (fixed) text embedding, whose per-window
outputs are averaged. The sizes of a model are read from its file (`layout`), and which of the two
published constructions it is from the weights it has:

- the 7B: weights of their own for the picture and for the text in every block, a GELU, positions
  turned for the picture alone;
- the 3B: one set of weights for both from a block on, a gated SiLU, the text turned too and the picture
  placed after it, a last norm moved by the time, and a last block that does nothing more to the text.

Weights are read as published by Comfy-Org (fp8 or int8 ConvRot), with
the positive text embedding stored in the checkpoint.
"""

import math
from pathlib import Path
import re

import torch
import torch.nn.functional as F
from torch import nn

from runner.models import naming
from runner.models.precision import beside

HEAD_DIM = 128
LATENT, CONDITION = 16, 17  # noise latent | (degraded latent, mask)
PATCH = 2
TEXT_DIM = 5120
WINDOWS = (4, 3, 3)
EPS = 1e-5


UNKNOWN = 'Ce fichier est une version de SeedVR2 qu’Axolithe ne sait pas calculer : choisissez la 7B ou la 3B.'


def layout(header):
    """What a file says of the model it holds, the arguments of `SeedVR2`: read from its header, every weight in its
    place at its size, or ValueError."""
    count = 1 + max((int(found[1]) for key in header if (found := re.match(r'blocks\.(\d+)\.', key))), default=-1)
    first = header.get('vid_in.proj.weight')
    if not count or first is None:
        raise ValueError('Ce fichier n’est pas un modèle SeedVR2.')
    shared = next((i for i in range(count) if f'blocks.{i}.attn.proj_qkv.all.weight' in header), None)
    gate = header.get('blocks.0.mlp.vid.proj_in_gate.weight')
    inner = gate or header.get('blocks.0.mlp.vid.proj_in.weight') or {'shape': [0]}
    found = dict(dim=first['shape'][0], layers=count, inner=inner['shape'][0], shared=shared)
    # What makes a 3B goes together: one sign without the others is a construction not known here.
    signs = {shared is not None, gate is not None, 'vid_out_norm.weight' in header}
    if found['dim'] % HEAD_DIM or len(signs) > 1:
        raise ValueError(UNKNOWN)
    with torch.device('meta'):
        model = SeedVR2(**found)
    # The turns of the positions are computed again: what a file keeps of them says how many there are.
    turns = {key: entry for key, entry in header.items() if key.endswith('.rope.freqs')}
    if any(entry['shape'] != [model.rope.freqs.numel()] for entry in turns.values()):
        raise ValueError(UNKNOWN)
    left = {'__metadata__', 'positive_conditioning', 'negative_conditioning', *turns}
    weights = {key: entry for key, entry in header.items() if key not in left and not beside(key)}
    naming.placed(model, weights, 'SeedVR2')
    return found


def rms(x, weight=None):
    x = x * torch.rsqrt(x.float().pow(2).mean(-1, keepdim=True) + EPS).to(x.dtype)
    return x if weight is None else x * weight


def timestep_embedding(t, dim=256):
    """Sinusoidal embedding as diffusers' get_timestep_embedding (sin first, no shift)."""
    half = dim // 2
    exponent = -math.log(10000) * torch.arange(half, dtype=torch.float32, device=t.device) / half
    angles = t.float()[:, None] * exponent.exp()[None]
    return torch.cat([angles.sin(), angles.cos()], dim=-1)


def window_slices(size, method):
    """SeedVR2's '720p' windows over a (t, h, w) token grid: a 4x3x3 grid of a 45x80 frame,
    scaled to the actual size; odd blocks use the same windows shifted by half a window."""
    t, h, w = size
    nt, nh, nw = WINDOWS
    scale = math.sqrt((45 * 80) / (h * w))
    wh, ww = math.ceil(round(h * scale) / nh), math.ceil(round(w * scale) / nw)
    wt = math.ceil(min(t, 30) / nt)
    if method == 'win':
        counts = math.ceil(t / wt), math.ceil(h / wh), math.ceil(w / ww)
        shifts = 0, 0, 0
    else:
        shifts = 0.5 if wt < t else 0, 0.5 if wh < h else 0, 0.5 if ww < w else 0
        counts = tuple(
            math.ceil((n - s) / k) + 1 if s else 1 for n, s, k in zip((t, h, w), shifts, (wt, wh, ww))
        )

    def span(i, shift, size_, total):
        return max(int((i - shift) * size_), 0), min(int((i - shift + 1) * size_), total)

    result = []
    for iw in range(counts[2]):
        sw = span(iw, shifts[2], ww, w)
        if sw[1] <= sw[0]:
            continue
        for ih in range(counts[1]):
            sh = span(ih, shifts[1], wh, h)
            if sh[1] <= sh[0]:
                continue
            for it in range(counts[0]):
                st = span(it, shifts[0], wt, t)
                if st[1] > st[0]:
                    result.append((st, sh, sw))
    return result


class Rope:
    """The 7B's axial 3D rotary embedding ('pixel' frequencies) on the first 60 of 128 head channels,
    positions spanning [-1, 1] over each window axis. The text is not turned."""

    def __init__(self):
        per_axis = HEAD_DIM // 2 // 3  # 21 -> 10 frequencies, 20 channels per axis
        # Explicit CPU: the model is built under torch.device('meta'), which would leave this empty.
        self.freqs = torch.linspace(1.0, 256 / 2, per_axis // 2, device='cpu') * math.pi
        self.cache = {}

    def __call__(self, size, device):
        key = size, str(device)
        if key not in self.cache:
            axes = []
            for index, n in enumerate(size):
                pos = torch.linspace(-1, 1, steps=n, device='cpu')
                f = (pos[:, None] * self.freqs[None]).repeat_interleave(2, dim=-1)  # n, 20
                shape = [1, 1, 1, f.shape[-1]]
                shape[index] = n
                axes.append(f.view(shape).expand(*size, f.shape[-1]))
            freqs = torch.cat(axes, dim=-1).reshape(-1, 3 * self.freqs.numel() * 2)
            self.cache[key] = (freqs.cos().to(device), freqs.sin().to(device))
        return self.cache[key]

    def text(self, count, device):
        return None


class SharedRope:
    """The 3B's: the frequencies of a language model on 126 of 128 head channels, a third for each axis, positions
    counted from 0. The text is turned as well, the same on the three axes, and the picture begins on the first
    axis where the text ends (`after`, its length)."""

    def __init__(self):
        per_axis = HEAD_DIM // 3  # 42 -> 21 frequencies
        self.freqs = 1.0 / 10000 ** (torch.arange(0, per_axis, 2, device='cpu').float() / per_axis)
        self.cache = {}
        self.after = 0

    def _turned(self, key, positions, device):
        """(cos, sin) of these positions, one tensor an axis, all of one shape."""
        if key not in self.cache:
            angles = [(place.float()[..., None] * self.freqs).repeat_interleave(2, dim=-1) for place in positions]
            angles = torch.cat(angles, dim=-1).flatten(0, -2)
            self.cache[key] = (angles.cos().to(device), angles.sin().to(device))
        return self.cache[key]

    def __call__(self, size, device):
        places = [torch.arange(n, device='cpu') for n in size]
        places[0] = places[0] + self.after
        return self._turned((size, self.after, str(device)), torch.meshgrid(*places, indexing='ij'), device)

    def text(self, count, device):
        self.after = count
        return self._turned((count, str(device)), [torch.arange(count, device='cpu')] * 3, device)


def rotate(x, cos, sin):
    """x: (n, heads, 128); interleaved-pair rotation of its first cos.shape[-1] channels."""
    width = cos.shape[-1]
    head, tail = x[..., :width].float(), x[..., width:]
    pairs = head.unflatten(-1, (-1, 2))
    rotated = torch.stack((-pairs[..., 1], pairs[..., 0]), dim=-1).flatten(-2)
    head = head * cos[:, None] + rotated * sin[:, None]
    return torch.cat([head.to(x.dtype), tail], dim=-1)


class Pair(nn.Module):
    """One module per stream (video, text), as stored: `<name>.vid` and `<name>.txt`, or one for both,
    `<name>.all`."""

    def __init__(self, make, shared):
        super().__init__()
        self.shared = shared
        for name in ('all',) if shared else ('vid', 'txt'):
            self.add_module(name, make())

    def of(self, stream):
        return self.all if self.shared else getattr(self, stream)


class Mlp(nn.Module):
    def __init__(self, dim, inner, gated):
        super().__init__()
        self.gated = gated
        if gated:
            self.proj_in_gate = nn.Linear(dim, inner, bias=False)
        self.proj_in = nn.Linear(dim, inner, bias=not gated)
        self.proj_out = nn.Linear(inner, dim, bias=not gated)

    def forward(self, x):
        if self.gated:
            return self.proj_out(F.silu(self.proj_in_gate(x)) * self.proj_in(x))
        return self.proj_out(F.gelu(self.proj_in(x), approximate='tanh'))


class Ada(nn.Module):
    def __init__(self, dim, names=tuple(f'{a}_{b}' for a in ('attn', 'mlp') for b in ('shift', 'scale', 'gate'))):
        super().__init__()
        for name in names:
            self.register_parameter(name, nn.Parameter(torch.empty(dim)))

    @staticmethod
    def times(emb, layer):
        # emb: (dim * 2 layers * 3) laid out as (dim, layer, shift/scale/gate).
        return emb.view(-1, 2, 3)[:, ('attn', 'mlp').index(layer)].unbind(-1)

    def terms(self, emb, layer):
        shift, scale, gate = self.times(emb, layer)
        return (
            shift + getattr(self, f'{layer}_shift'),
            scale + getattr(self, f'{layer}_scale'),
            gate + getattr(self, f'{layer}_gate'),
        )


class Norms(nn.Module):
    def __init__(self, dim=HEAD_DIM):
        super().__init__()
        self.weight = nn.Parameter(torch.empty(dim))


class Attention(nn.Module):
    def __init__(self, dim, method, shared):
        super().__init__()
        self.method = method
        self.heads = dim // HEAD_DIM
        self.proj_qkv = Pair(lambda: nn.Linear(dim, 3 * dim, bias=False), shared)
        self.proj_out = Pair(lambda: nn.Linear(dim, dim), shared)
        self.norm_q = Pair(Norms, shared)
        self.norm_k = Pair(Norms, shared)

    def forward(self, vid, txt, size, rope):
        q_v, k_v, v_v = self.proj_qkv.of('vid')(vid).view(-1, 3, self.heads, HEAD_DIM).unbind(1)
        q_t, k_t, v_t = self.proj_qkv.of('txt')(txt).view(-1, 3, self.heads, HEAD_DIM).unbind(1)
        q_v, k_v = rms(q_v, self.norm_q.of('vid').weight), rms(k_v, self.norm_k.of('vid').weight)
        q_t, k_t = rms(q_t, self.norm_q.of('txt').weight), rms(k_t, self.norm_k.of('txt').weight)
        turned = rope.text(txt.shape[0], vid.device)
        if turned:
            q_t, k_t = rotate(q_t, *turned), rotate(k_t, *turned)
        grid = torch.arange(vid.shape[0], device=vid.device).view(size)
        out_v = torch.empty_like(v_v)
        out_t = torch.zeros_like(v_t, dtype=torch.float32)
        windows = window_slices(size, self.method)
        texts = txt.shape[0]
        for st, sh, sw in windows:
            index = grid[slice(*st), slice(*sh), slice(*sw)].reshape(-1)
            cos, sin = rope((st[1] - st[0], sh[1] - sh[0], sw[1] - sw[0]), vid.device)
            q = torch.cat([rotate(q_v[index], cos, sin), q_t]).transpose(0, 1)
            k = torch.cat([rotate(k_v[index], cos, sin), k_t]).transpose(0, 1)
            v = torch.cat([v_v[index], v_t]).transpose(0, 1)
            out = F.scaled_dot_product_attention(q[None], k[None], v[None])[0].transpose(0, 1)
            out_v[index] = out[:-texts]
            out_t += out[-texts:].float()
        out_t = (out_t / len(windows)).to(v_t.dtype)
        return self.proj_out.of('vid')(out_v.flatten(1)), self.proj_out.of('txt')(out_t.flatten(1))


class Block(nn.Module):
    """`last`: the block after which the text is not read again. The 3B was trained with that one leaving the text
    as it is, but for its norm: neither moved by the time, nor given to the MLP."""

    def __init__(self, dim, inner, index, gated, shared, last):
        super().__init__()
        self.last = last
        self.attn = Attention(dim, 'win' if index % 2 == 0 else 'swin', shared)
        self.mlp = Pair(lambda: Mlp(dim, inner, gated), shared)
        self.ada = Pair(lambda: Ada(dim), shared)

    def forward(self, vid, txt, size, emb, rope):
        terms = {
            (stream, layer): self.ada.of(stream).terms(emb, layer)
            for stream in ('vid', 'txt')
            for layer in ('attn', 'mlp')
        }

        def modulate(x, stream, layer):
            shift, scale, _ = terms[stream, layer]
            return rms(x) * scale + shift

        read = rms(txt) if self.last else modulate(txt, 'txt', 'attn')
        a_v, a_t = self.attn(modulate(vid, 'vid', 'attn'), read, size, rope)
        vid = vid + a_v * terms['vid', 'attn'][2]
        m_v = self.mlp.of('vid')(modulate(vid, 'vid', 'mlp'))
        if self.last:
            return vid + m_v * terms['vid', 'mlp'][2], txt
        txt = txt + a_t * terms['txt', 'attn'][2]
        m_t = self.mlp.of('txt')(modulate(txt, 'txt', 'mlp'))
        return vid + m_v * terms['vid', 'mlp'][2], txt + m_t * terms['txt', 'mlp'][2]


class TimeEmbedding(nn.Module):
    def __init__(self, dim):
        super().__init__()
        self.proj_in = nn.Linear(256, dim)
        self.proj_hid = nn.Linear(dim, dim)
        self.proj_out = nn.Linear(dim, 6 * dim)

    def forward(self, t, dtype):
        x = F.silu(self.proj_in(timestep_embedding(t).to(dtype)))
        return self.proj_out(F.silu(self.proj_hid(x)))


class Linear1(nn.Module):
    def __init__(self, n_in, n_out):
        super().__init__()
        self.proj = nn.Linear(n_in, n_out)


class SeedVR2(nn.Module):
    def __init__(self, dim, layers, inner, shared=None):
        """`inner`: the width inside an MLP; `shared`: the first block with one set of weights for the picture and the
        text, which makes the model a 3B, None for a 7B."""
        super().__init__()
        self.dim = dim
        small = shared is not None
        self.vid_in = Linear1((LATENT + CONDITION) * PATCH * PATCH, dim)
        self.txt_in = nn.Linear(TEXT_DIM, dim)
        self.emb_in = TimeEmbedding(dim)
        self.blocks = nn.ModuleList(
            Block(dim, inner, i, gated=small, shared=small and i >= shared, last=small and i == layers - 1)
            for i in range(layers)
        )
        self.vid_out = Linear1(dim, LATENT * PATCH * PATCH)
        self.vid_out_norm = Norms(dim) if small else None
        if small:
            self.vid_out_ada = Ada(dim, ('out_shift', 'out_scale'))
        self.rope = SharedRope() if small else Rope()

    def forward(self, latent, txt, timestep, progress=None):
        """latent: (t, h, w, 33) noise latent and condition, h and w even; txt: (L, 5120)."""
        t, h, w, c = latent.shape
        tokens = (h // PATCH, w // PATCH)
        # (T t)(H h)(W w) c -> T H W (t h w c), with t = 1.
        x = latent.view(t, tokens[0], PATCH, tokens[1], PATCH, c).permute(0, 1, 3, 2, 4, 5).reshape(-1, PATCH * PATCH * c)
        vid = self.vid_in.proj(x)
        txt = self.txt_in(txt)
        emb = self.emb_in(timestep.reshape(1), vid.dtype)[0]
        size = (t, *tokens)
        for index, block in enumerate(self.blocks):
            vid, txt = block(vid, txt, size, emb, self.rope)
            if progress:
                progress(index + 1, len(self.blocks))
        if self.vid_out_norm is not None:
            # (Moved by what the time gives the attention of the blocks: the code it was trained with reads it there.)
            shift, scale, _ = Ada.times(emb, 'attn')
            vid = rms(vid, self.vid_out_norm.weight)
            vid = vid * (scale + self.vid_out_ada.out_scale) + (shift + self.vid_out_ada.out_shift)
        out = self.vid_out.proj(vid).view(t, *tokens, PATCH, PATCH, LATENT)
        return out.permute(0, 1, 3, 2, 4, 5).reshape(t, h, w, LATENT)


def load(store, pool, found):
    """The DiT on CUDA (`found`: its `layout`): linears streamed by `pool` (fp8 or int8 ConvRot), the rest resident."""
    from runner.models.pool import load_streamed

    with torch.device('meta'):
        model = SeedVR2(**found)
    names = {key: ('model', key, None) for key in store.keys() if not key.endswith('rope.rope.freqs')}
    # Norm and modulation tensors are tiny: load_streamed casts them to bfloat16 on CUDA.
    return load_streamed(model, names, pool)


# The fixed text embedding SeedVR2 restores with (58 x 5120 bfloat16), as published in
# ByteDance-Seed/SeedVR (pos_emb.pt, Apache-2.0); Comfy-Org checkpoints carry the same bytes.
POSITIVE = Path(__file__).with_name('seedvr2_positive.bf16')


def positive_text(store):
    if 'positive_conditioning' in store.keys():
        return store.get_tensor('positive_conditioning').to('cuda', torch.bfloat16)
    data = bytearray(POSITIVE.read_bytes())
    return torch.frombuffer(data, dtype=torch.bfloat16).view(58, TEXT_DIM).to('cuda')
