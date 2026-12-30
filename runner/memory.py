"""What the memory of the computer and of the card holds during a creation, and how much of a model
is left on the card after a step that ran out of it."""

import sys


def memory():
    """Free RAM, this process's own share, what the disks have read since the system started
    and the VRAM PyTorch holds (in use or cached): tells a slow disk from a full memory, and
    a full GPU from a slow model."""
    result = {}
    torch = sys.modules.get('torch')
    if torch is not None and torch.cuda.is_initialized():
        result['reserved_gib'] = round(torch.cuda.memory_reserved() / 1024**3, 2)
    try:
        import psutil

        result.update(
            disk_read_gib=round(psutil.disk_io_counters().read_bytes / 1024**3, 2),
            ram_available_gib=round(psutil.virtual_memory().available / 1024**3, 1),
            ram_process_gib=round(psutil.Process().memory_info().rss / 1024**3, 1),
        )
    except Exception:
        pass
    return result


def smaller(share_gib):
    """The share of the model tried after one that left a step out of video memory: half of it,
    then none (every weight passes through from RAM: slower, and all the card computes)."""
    return share_gib / 2 if share_gib > 1 else 0.0
