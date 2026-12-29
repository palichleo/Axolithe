"""A file read or written past the system's cache.

Read through it, a large file fills the RAM with pages nobody asks for again, and pushes out what the other programs
had there; written through it, it leaves gigabytes to write once the work is done. Past it, the disk works at its own
pace from several threads (6.2 GB/s for four readers of an NVMe disk, measured on 28 December 2026), and the RAM holds
only what is being read or written.

Such a handle reads and writes whole sectors, from a sector of the file, from or into memory that starts on one.
"""

import os

# What such a read or write is aligned on, in the file and in memory: a multiple of the sector of every disk in use
# (512 or 4096 bytes).
SECTOR = 4096
# The C library of Windows reads and writes less than 2 GiB at a time.
AT_ONCE = 1024**3


def down(position):
    """The start of the sector this position is in."""
    return position // SECTOR * SECTOR


def up(position):
    """The start of the next sector, or the position itself when it starts one."""
    return -(-position // SECTOR) * SECTOR


def opened(path, write=False, probe=True):
    """The file, opened so, or None where that is not to be had: another system, a volume that refuses it, a sector
    larger than SECTOR (`probe`: one sector is read to know). `write`: made if it is not there, read and written; its
    size is set by `os.ftruncate`, or by what is written past its end."""
    try:
        handle = _windows(path, write) if os.name == 'nt' else _posix(path, write)
    except Exception:  # noqa: BLE001 - a faster way only: the file is read through the cache without it
        return None
    if handle is None or not probe or write:
        return handle
    import mmap

    try:
        # (An anonymous mapping starts on a page.)
        with mmap.mmap(-1, SECTOR) as sector:
            handle.readinto(sector)
        handle.seek(0)
    except (OSError, ValueError):
        handle.close()
        return None
    return handle


def _windows(path, write):
    import ctypes
    import msvcrt
    from ctypes import wintypes

    # (A library of its own: the types set here are not those of who else calls CreateFileW.)
    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    kernel.CreateFileW.restype = wintypes.HANDLE
    kernel.CreateFileW.argtypes = [
        wintypes.LPCWSTR,
        wintypes.DWORD,
        wintypes.DWORD,
        wintypes.LPVOID,
        wintypes.DWORD,
        wintypes.DWORD,
        wintypes.HANDLE,
    ]
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    # GENERIC_READ, and GENERIC_WRITE; shared with who reads and writes (as `open` does); OPEN_EXISTING, or OPEN_ALWAYS;
    # FILE_FLAG_NO_BUFFERING.
    access, how = (0x80000000 | 0x40000000, 4) if write else (0x80000000, 3)
    found = kernel.CreateFileW(os.fspath(path), access, 0x1 | 0x2, None, how, 0x20000000, None)
    if found is None or found == wintypes.HANDLE(-1).value:
        return None
    try:
        descriptor = msvcrt.open_osfhandle(found, (os.O_RDWR if write else os.O_RDONLY) | os.O_BINARY)
    except OSError:
        kernel.CloseHandle(found)
        return None
    return os.fdopen(descriptor, 'r+b' if write else 'rb', buffering=0)


def _posix(path, write):
    if not hasattr(os, 'O_DIRECT'):
        return None
    descriptor = os.open(path, os.O_DIRECT | (os.O_RDWR | os.O_CREAT if write else os.O_RDONLY), 0o644)
    return os.fdopen(descriptor, 'r+b' if write else 'rb', buffering=0)


def read_whole(handle, start, view):
    """Fills this view from this position, however many reads it takes; less only at the end of the file. Returns the
    bytes read."""
    handle.seek(start)
    done = 0
    while done < len(view):
        count = handle.readinto(view[done : done + AT_ONCE])
        if not count:
            break
        done += count
        # (A read cut short off a sector is the end of the file: past the cache, the next one would be refused.)
        if count % SECTOR:
            break
    return done


def write_whole(handle, start, view):
    """Writes this view at this position, however many writes it takes."""
    handle.seek(start)
    done = 0
    while done < len(view):
        done += handle.write(view[done : done + AT_ONCE])
