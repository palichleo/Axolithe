"""The calculations of this folder, compiled for a card the first time it needs them.

They are what ggml-quants.c and llama-quant.cpp compute (llama.cpp, MIT licence, (c) the ggml authors), written for a card.
`exact`: no fused multiply-add, so that each operation gives what the processor gives.
"""

import functools
import threading
from pathlib import Path

HERE = Path(__file__).parent
EXACT = ('--fmad=false',)

_compiled, _locks, _guard, _here = {}, {}, threading.Lock(), threading.local()


@functools.cache
def _source(files):
    return '\n'.join((HERE / f'{name}.cu').read_text(encoding='utf-8') for name in files)


def _known(card):
    """Has the card know this thread. One whose memory came from what PyTorch kept has not asked it for anything yet, and its kernels
    would be refused (« invalid device context »)."""
    import torch

    if card.index not in vars(_here):
        with torch.cuda.device(card):
            torch.cuda.mem_get_info(card)
        vars(_here)[card.index] = True


def kernel(card, entry, files, exact=True, **settings):
    """The kernel `entry` of these files put end to end, with `settings` as its macros. Two threads may ask for the same
    one: it is compiled once."""
    import torch

    _known(card)
    key = (card.index, entry, files, tuple(sorted(settings.items())))
    with _guard:
        lock = _locks.setdefault(key, threading.Lock())
    with lock:
        if key not in _compiled:
            options = [*(EXACT if exact else ()), *(f'-D{name}={int(value)}' for name, value in settings.items())]
            with torch.cuda.device(card):
                _compiled[key] = torch.cuda._compile_kernel(_source(files), entry, nvcc_options=options)
    return _compiled[key]


def run(compiled, card, threads, block, arguments):
    """Runs a kernel over `threads` threads at least, by groups of `block`; None is a null pointer."""
    import torch

    with torch.cuda.device(card):
        groups = (threads + block - 1) // block
        compiled(grid=(groups, 1, 1), block=(block, 1, 1), args=[0 if one is None else one for one in arguments])
