"""The bytes of an original, read by several threads past the system's cache, straight to where they are computed.

A piece of work wishes for tensors of the files, each at its place in a tensor of its own, on a card or in RAM. Those that
touch each other in a file are read together, by parts. Each thread owns one page-locked buffer: it fills it from the
disk, sends what it holds to its places, and takes the next part.
"""

import dataclasses
import queue
import threading
import time

from runner import direct


@dataclasses.dataclass(frozen=True)
class Leaf:
    """A tensor of a file: where its bytes are, and what they are (`dtype`, as a safetensors file says it)."""

    path: str
    offset: int
    size: int
    dtype: str
    shape: tuple

    def rows(self, first, stop):
        """Some of its rows: a tensor of the same file."""
        row = self.size // self.shape[0]
        return Leaf(self.path, self.offset + first * row, (stop - first) * row, self.dtype, (stop - first, *self.shape[1:]))


def locked(size):
    """RAM a card copies from and into by itself, that starts on a sector; ordinary RAM without a card, or when the system locks no more."""
    import torch

    if not size:
        return torch.empty(0, dtype=torch.uint8)
    try:
        room = torch.empty(size + direct.SECTOR, dtype=torch.uint8, pin_memory=torch.cuda.is_available())
    except RuntimeError:
        # (The copies go through it all the same, slower.)
        room = torch.empty(size + direct.SECTOR, dtype=torch.uint8)
    shift = -room.data_ptr() % direct.SECTOR
    return room[shift : shift + size]


class Order:
    """What a piece of work asked to read: `wait` until it is all there."""

    def __init__(self):
        self.left, self.failed, self.done = 0, None, threading.Event()

    def wait(self):
        self.done.wait()
        if self.failed:
            raise self.failed


def parts(wishes, size):
    """The reads that fill these wishes ((leaf, its place), ...), each in a buffer of `size` bytes: (path, start, stop,
    [(place, where in it, from, bytes)]). Less than a sector apart, two tensors are read together; one asked for twice, or two
    that overlap, are read twice."""
    found, open_ = [], None
    for leaf, place in sorted(wishes, key=lambda wish: (wish[0].path, wish[0].offset)):
        at, end = leaf.offset, leaf.offset + leaf.size
        while at < end:
            near = open_ and open_[0] == leaf.path and open_[1] <= at < open_[2] + direct.SECTOR
            if near and at < direct.down(open_[1]) + size:
                stop = min(end, direct.down(open_[1]) + size)
                open_[2] = max(open_[2], stop)
            else:
                # (A part that follows another starts on a sector: nothing is read twice.)
                stop = min(end, direct.down(at) + size)
                open_ = [leaf.path, at, stop, []]
                found.append(open_)
            open_[3].append((place, at - leaf.offset, at, stop - at))
            at = stop
    return found


class Reader:
    """`threads` threads, each with a buffer of `size` bytes."""

    def __init__(self, threads, size):
        self.size = direct.up(max(size, direct.SECTOR)) + direct.SECTOR
        self.asked, self.closed = queue.Queue(), False
        # The bytes read; the seconds at least one thread was at it, and at least one was sending to a card.
        self.read, self.reading, self.sending = 0, Clock(), Clock()
        # (Made here: a thread that could not have its own would leave whoever waits for it waiting for ever.)
        buffers = [locked(self.size) for _ in range(threads)]
        self.threads = [threading.Thread(target=self._run, args=(buffer,), name='reader', daemon=True) for buffer in buffers]
        for thread in self.threads:
            thread.start()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.closed = True
        for _ in self.threads:
            self.asked.put(None)
        for thread in self.threads:
            thread.join()

    def order(self, wishes):
        """Starts filling these places: (leaf, a tensor of its bytes)."""
        order = Order()
        cut = parts([wish for wish in wishes if wish[0].size], self.size - direct.SECTOR)
        order.left = len(cut)
        if not cut:
            order.done.set()
        for part in cut:
            self.asked.put((order, part))
        return order

    def _run(self, buffer):
        import torch

        with torch.inference_mode():
            self._read(buffer, torch)

    def _read(self, buffer, torch):
        streams, files, view = {}, {}, memoryview(buffer.numpy())
        while (asked := self.asked.get()) is not None:
            order, (path, start, stop, places) = asked
            try:
                if order.failed is None and not self.closed:
                    if path not in files:
                        files[path] = direct.opened(path) or open(path, 'rb', buffering=0)
                    first = direct.down(start)
                    with self.reading:
                        got = direct.read_whole(files[path], first, view[: direct.up(stop) - first])
                    if got < stop - first:
                        raise OSError(f'{path} est plus court que ce qu’il annonce')
                    self._send(buffer, first, places, streams, torch)
                    self.read += stop - start
            except BaseException as error:  # noqa: BLE001 - said to who waits for these bytes
                order.failed = order.failed or error
            finally:
                with self.reading.lock:
                    order.left -= 1
                    over = not order.left
                if over:
                    order.done.set()
        for handle in files.values():
            handle.close()

    def _send(self, buffer, first, places, streams, torch):
        used = set()
        with self.sending:
            for place, where, at, size in places:
                into, taken = place[where : where + size], buffer[at - first : at - first + size]
                if not into.is_cuda:
                    into.copy_(taken)
                    continue
                if into.device not in streams:
                    streams[into.device] = torch.cuda.Stream(into.device)
                used.add(streams[into.device])
                with torch.cuda.stream(streams[into.device]):
                    into.copy_(taken, non_blocking=True)
            # (The buffer is filled again next.)
            for stream in used:
                stream.synchronize()


class Clock:
    """The seconds at least one thread spent inside."""

    def __init__(self):
        self.lock, self.seconds, self._inside, self._since = threading.Lock(), 0.0, 0, 0.0

    def _tick(self, more):
        with self.lock:
            now = time.perf_counter()
            if self._inside:
                self.seconds += now - self._since
            self._since = now
            self._inside += more

    def __enter__(self):
        self._tick(1)
        return self

    def __exit__(self, *_):
        self._tick(-1)
