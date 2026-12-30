"""The attention of a fused block, through cuDNN's kernel where it is the faster, and a piece of its
queries at a time when the card has no room for the whole."""

import inspect

import torch
import torch.nn.functional as F
from torch.nn.attention import SDPBackend, sdpa_kernel

from runner.models.ladder import short

# cuDNN's attention first, then PyTorch's own choice: its default on Windows, where the flash
# kernel is not built, is the memory-efficient one.
KERNELS = [SDPBackend.CUDNN_ATTENTION, SDPBackend.FLASH_ATTENTION, SDPBackend.EFFICIENT_ATTENTION, SDPBackend.MATH]
PRIORITIES = 'set_priority' in inspect.signature(sdpa_kernel).parameters

# From this many tokens on one side, cuDNN's kernel is the faster; and from this many scores, it
# is faster again on tensors laid out head by head, their copy included.
LONG = 1024
HUGE = 2 * 10**8
# The smallest piece of the queries of an attention computed in pieces (_attention_in_pieces).
PIECE = 1024


def _attention(query, key, held, mask=None):
    """scaled_dot_product_attention of [B, T, heads, dim] tensors, [B, T, heads, dim] back.

    Measured on an RTX 4070 Super, 32 heads of 128, bfloat16, against PyTorch's default kernel:
    the video over itself 1.46 ms instead of 2.24 for 2 304 tokens, 8.3 instead of 11.8 for
    5 600, 120 instead of 179 for 22 400 (four fifths of a block at that size); over the text
    0.64 instead of 0.87 ms. The same scores to 0.1 % (bfloat16's rounding). The few tokens of
    the sound among themselves are faster with the default. A kernel that cannot take the call
    (a mask) leaves it to the next.

    When the video memory lacks for it (the refining pass of 10 s at 896 x 1600 on an 8 GiB
    card, 17/11), the same attention a piece of its queries at a time: see _attention_in_pieces."""
    try:
        return _whole_attention(query, key, held, mask)
    except RuntimeError as error:
        if not short(error, torch):
            raise
    return _attention_in_pieces(query, key, held, mask)


def _whole_attention(query, key, held, mask=None):
    query, key, held = query.transpose(1, 2), key.transpose(1, 2), held.transpose(1, 2)
    queries, keys = query.shape[2], key.shape[2]
    if not PRIORITIES or max(queries, keys) < LONG:
        return F.scaled_dot_product_attention(query, key, held, attn_mask=mask).transpose(1, 2)
    if queries * keys >= HUGE:
        query, key, held = query.contiguous(), key.contiguous(), held.contiguous()
    with sdpa_kernel(KERNELS, set_priority=True):
        return F.scaled_dot_product_attention(query, key, held, attn_mask=mask).transpose(1, 2)


def _attention_in_pieces(query, key, held, mask=None):
    """The attention of [B, T, heads, dim] tensors when the whole does not fit: the queries a
    piece at a time, leaving the queries intact for callers that reuse them. Each query
    reads every key on its own: the answer is the one of the whole call,
    to the rounding of the kernel. No copy of the keys and values laid out head by head
    (what makes the whole call faster costs their size again)."""
    from runner.models.ladder import in_pieces

    keys, values = key.transpose(1, 2), held.transpose(1, 2)
    result = query.new_empty((*query.shape[:-1], held.shape[-1]))

    def piece(start, stop):
        rows = query[:, start:stop].transpose(1, 2)
        allowed = mask
        if mask is not None and mask.ndim >= 2 and mask.shape[-2] != 1:
            allowed = mask[..., start:stop, :]
        if PRIORITIES and keys.shape[2] >= LONG:
            with sdpa_kernel(KERNELS, set_priority=True):
                answer = F.scaled_dot_product_attention(rows, keys, values, attn_mask=allowed)
        else:
            answer = F.scaled_dot_product_attention(rows, keys, values, attn_mask=allowed)
        result[:, start:stop] = answer.transpose(1, 2)

    rows = query.shape[1]
    in_pieces(piece, rows, torch, unit=min(PIECE, rows), first=max(PIECE, -(-rows // 2 // PIECE) * PIECE))
    return result
