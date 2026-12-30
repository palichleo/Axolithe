"""What this computer has free at this moment, and what may be taken of it.

Nothing here is a size chosen by hand: a share of what is free, asked again before each piece of work, and of that share,
what this process does not hold yet: PyTorch and the converter take their part before any work is begun. The driver is
asked for the cards, every program counted: what PyTorch says on Windows is a budget of its own, too high when another
program holds the card, too low once it took some itself (runner.hardware, 17 November and 20 December 2026). And there a
card that is full refuses nothing: it spills into the RAM, and everything slows down. So the share is also set as
PyTorch's own limit (`hold`): past it, it raises an error, and the piece is cut in two.

On Windows again, each byte taken on a card is also promised in the RAM and the page file together (« commit »): when
nothing is left to promise, any program of the user may fall. A card is given no more than a share of that either.
"""

import contextlib
import ctypes
import errno
import gc
import os
import shutil
import sys
import time

# Of the RAM that is free, the user keeps the other half: he goes on working meanwhile. (The same share as the engine's own
# tools are given: `axolithe_models::lab::chat::moyens`.)
SHARE = 0.5
# A card is this work's alone, the application gave it: an eighth of what is free is left to the windows and the videos that
# open meanwhile.
CARD_SHARE = 7 / 8
# Another program can take, meanwhile, what was free when the work was cut out: how many times it is begun again, and the seconds left to
# that program before.
TRIES, WAIT = 3, 5
# Of all that Windows can promise to programs, what stays for the others when several cards work together: this part, and never less than so
# many bytes.
KEPT, AT_LEAST = 1 / 16, 2 << 30
# What PyTorch takes of a card for each thing it is asked, rounded up; and all at once, for the small ones.
BLOCK, SMALL = 1 << 21, 20 << 20

# How a system says that a disk is full, or an account at the end of its share of it; and that there is no more RAM, nor anything left to
# promise.
NO_ROOM = (errno.ENOSPC, errno.EDQUOT), (errno.ENOMEM,)
NO_ROOM_WINDOWS = (112, 1295), (8, 14, 1450, 1455)

_less = {'part': 0.0}


def cards():
    """The NVIDIA cards, ready to work."""
    import torch

    found = [torch.device('cuda', rank) for rank in range(torch.cuda.device_count())]
    if len(found) > 1:
        # (Memory segments that grow, as `runner` asks for, break when two cards work together on Windows: « handles_.at(i) INTERNAL ASSERT
        # FAILED », in the middle of a study of Qwen 4, twice out of twice. PyTorch 2.14, 30 December 2026.)
        torch._C._accelerator_setAllocatorSettings('expandable_segments:False')
    return found


def taken(size):
    """The bytes of a card a thing of this size takes."""
    return -(-size // BLOCK) * BLOCK


def lacked(error):
    """What ran out, when that is why a work stopped: 'disk', 'memory'; or None."""
    import torch

    if isinstance(error, (MemoryError, torch.OutOfMemoryError)):
        return 'memory'
    if isinstance(error, OSError):
        disk, memory = NO_ROOM_WINDOWS if getattr(error, 'winerror', None) else NO_ROOM
        code = getattr(error, 'winerror', None) or error.errno
        return 'disk' if code in disk else 'memory' if code in memory else None
    # (What PyTorch says when the system locks no more RAM, or has no more to give.)
    words = str(error).lower() if isinstance(error, RuntimeError) else ''
    return 'memory' if 'out of memory' in words or 'not enough memory' in words else None


@contextlib.contextmanager
def telling(say):
    """Tells what ran out when that is why the work inside stops: `say('short', 'disk' or 'memory')`."""
    try:
        yield
    except BaseException as error:
        if what := lacked(error):
            say('short', what)
        raise


def spare(path, size, kept):
    """Refuses to write so many bytes more on the disk of this file when less than `kept` would be left there: a full disk stops every
    program of the user."""
    free = shutil.disk_usage(os.path.dirname(os.path.abspath(path))).free
    if free < size + kept:
        raise OSError(errno.ENOSPC, f'il faut {size + kept} octets, il en reste {free}', str(path))


def again(work):
    """Does `work`, that goes on from where it was stopped; and again when the memory ran out: cut to what is free then, and to less of
    it each time, for what was not foreseen."""
    import torch

    for left in reversed(range(TRIES)):
        _less['part'] = 1 - (left + 1) / TRIES
        try:
            return work()
        except (RuntimeError, MemoryError, OSError) as error:
            if not left or lacked(error) != 'memory':
                raise
            print(f'la place a manqué, le travail reprend là où il en est : {" ".join(str(error).split())[:200]}', file=sys.stderr)
        gc.collect()
        torch.cuda.empty_cache()
        time.sleep(WAIT)


def ram():
    """What this process may still take of the RAM, in bytes: its share of what was free before it, less what it holds."""
    held = _held_ram()
    return max(0, int((_free_ram() + held) * SHARE) - held)


def hand_back():
    """To be called now and then while a table is read on the disk as it goes (runner.factory.engine). Windows leaves the pages a program
    read of a file in its hands, out of the reach of the others, until it lets go of them: past half of its share, this one does. They
    stay in the cache as long as no one needs the room. Elsewhere the system takes them back by itself."""
    if os.name == 'nt' and ram() < (_free_ram() + _held_ram()) * SHARE / 2:
        ctypes.windll.kernel32.K32EmptyWorkingSet(_this_process())


def _this_process():
    this = ctypes.windll.kernel32.GetCurrentProcess
    this.restype = ctypes.c_void_p
    return ctypes.c_void_p(this())


def _held_ram():
    """The RAM this process is in."""
    if os.name == 'nt':

        class Counters(ctypes.Structure):
            _fields_ = [('size', ctypes.c_ulong), ('faults', ctypes.c_ulong)]
            _fields_ += [(name, ctypes.c_size_t) for name in ('peak', 'held', 'a', 'b', 'c', 'd', 'e', 'f')]

        counters, asked = Counters(), ctypes.windll.kernel32.K32GetProcessMemoryInfo
        asked.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_ulong]
        if not asked(_this_process(), ctypes.byref(counters), ctypes.sizeof(counters)):
            raise ctypes.WinError()
        return counters.held
    with open('/proc/self/statm', encoding='ascii') as counts:
        return int(counts.read().split()[1]) * os.sysconf('SC_PAGE_SIZE')


class _Status(ctypes.Structure):
    """What Windows says of its memory; `promised`: what programs can still ask for."""

    _fields_ = [('length', ctypes.c_ulong), ('load', ctypes.c_ulong)]
    _fields_ += [(name, ctypes.c_ulonglong) for name in ('total', 'free', 'pages', 'promised', 'space', 'free_space', 'extended')]

    @classmethod
    def now(cls):
        status = cls()
        status.length = ctypes.sizeof(status)
        if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
            raise ctypes.WinError()
        return status


def _promised():
    """What can still be promised to programs, a card's memory included; no limit where nothing is promised for it."""
    return _Status.now().promised if os.name == 'nt' else float('inf')


def _free_ram():
    """What programs can still take without pushing out another."""
    if os.name == 'nt':
        return _Status.now().free
    with open('/proc/meminfo', encoding='ascii') as lines:
        for line in lines:
            if line.startswith('MemAvailable:'):
                return int(line.split()[1]) * 1024
    raise OSError('MemAvailable')


class _Memory(ctypes.Structure):
    _fields_ = [('total', ctypes.c_ulonglong), ('free', ctypes.c_ulonglong), ('used', ctypes.c_ulonglong)]


_driver = {}


def _nvml():
    if 'library' not in _driver:
        library = ctypes.CDLL('nvml.dll' if sys.platform == 'win32' else 'libnvidia-ml.so.1')
        if library.nvmlInit_v2():
            raise OSError('nvmlInit')
        _driver['library'] = library
    return _driver['library']


def card(device):
    """(free, total) of a card, in bytes, as its driver counts them; as PyTorch does where the driver cannot be asked."""
    import torch

    try:
        library, handle, memory = _nvml(), ctypes.c_void_p(), _Memory()
        uuid = 'GPU-' + str(torch.cuda.get_device_properties(device).uuid)
        if library.nvmlDeviceGetHandleByUUID(uuid.encode(), ctypes.byref(handle)) == 0:
            if library.nvmlDeviceGetMemoryInfo(handle, ctypes.byref(memory)) == 0:
                return memory.free, memory.total
    except OSError:
        pass
    return torch.cuda.mem_get_info(device)


_allowed = {}


def together(devices, besides=0):
    """{card: what this process may hold of it from now on}, for a work that goes on all of these at once: a share of what is free on each, less
    when all of it together could not be promised, with what the work takes of the RAM (`besides`). What it already holds counts as free. Set
    as PyTorch's limits."""
    import torch

    held = {one: torch.cuda.memory_reserved(one) for one in devices}
    states = {one: card(one) for one in devices}
    may = {one: (free + held[one]) * CARD_SHARE for one, (free, _) in states.items()}
    if os.name == 'nt':
        now = _Status.now()
        promised = now.promised + sum(held.values()) - max(KEPT * now.pages, AT_LEAST) - besides
        part = min(1.0, max(0.0, promised) / max(1.0, sum(may.values())))
        may = {one: part * size for one, size in may.items()}
    for one, (_, total) in states.items():
        _allowed[one] = int(may[one])
        torch.cuda.set_per_process_memory_fraction(min(1.0, may[one] / total), one)
    return {one: int(size) for one, size in may.items()}


def allowed(device):
    """What `hold` last let this process hold of a card."""
    return _allowed[device]


def hold(device):
    """What this process may hold of a card from now on, in bytes: a share of what is free there, and of what can still be promised, what
    it already holds counted as free in both. It is set as PyTorch's limit, whatever `again` leaves of it to the work."""
    import torch

    held = torch.cuda.memory_reserved(device)
    free, total = card(device)
    _allowed[device] = int(min((free + held) * CARD_SHARE, (_promised() + held) * SHARE))
    torch.cuda.set_per_process_memory_fraction(min(1.0, _allowed[device] / total), device)
    _allowed[device] = int(_allowed[device] * (1 - _less['part']))
    return _allowed[device]
