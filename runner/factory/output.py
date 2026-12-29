"""The file being written: in its own order, past the system's cache, and noted as it goes.

Whoever made a piece of it waits for its turn, then writes it straight from the card, through two small buffers: while the
disk takes one, the card fills the other. Each piece is noted beside the file once it is on the disk (`.journal`). Stopped,
even by force, the same work begun again finds what is done and goes on from there; another work (another original, other
types, other notes) begins the file again. The notes stay when the file is whole, until whoever writes it is done with it (`forget`).
"""

import hashlib
import json
import os
import threading

from runner import direct
from runner.factory import room
from runner.factory.disk import Clock, locked
from runner.factory.line import Stopped

JOURNAL = '.journal'


def forget(path):
    """The work on this file is over, or given up: its notes go."""
    try:
        os.remove(str(path) + JOURNAL)
    except FileNotFoundError:
        pass


class Output:
    """`head`: the start of the file, up to its first tensor; `size`: that of the whole file; `work`: what tells this work
    from another; `spared`: the bytes that stay free on its disk. `noted`: up to where this very work was already written, 0 when it is
    new. Then `begin`, `put`, `close`."""

    def __init__(self, path, head, size, work, spared=0):
        self.path, self.head, self.size, self.spared = str(path), head, size, spared
        self.mark = hashlib.sha256(head + b'\0' + work.encode()).hexdigest()
        self.noted = self._noted()
        self.at, self.stopped, self.handle = 0, False, None
        self.writing, self._state = Clock(), threading.Condition()
        # The bytes of the last sector when what is written does not end with it: they are written again with what follows.
        self._tail = b''

    def _noted(self):
        try:
            with open(self.path + JOURNAL, encoding='utf-8') as lines:
                # (A line may have been cut as it was written.)
                notes = [json.loads(line) for line in lines if line.endswith('}\n')]
            at = max(note.get('at', 0) for note in notes)
            whole = notes[0]['mark'] == self.mark and os.path.getsize(self.path) >= at >= len(self.head)
            return at if whole else 0
        except (OSError, ValueError, KeyError, IndexError):
            return 0

    def _note(self, what):
        with open(self.path + JOURNAL, 'a', encoding='utf-8') as notes:
            # (On a line of its own, even after one that was cut.)
            notes.write(f'\n{json.dumps(what)}\n')
            notes.flush()
            os.fsync(notes.fileno())

    def begin(self, at, buffer):
        """Opens the file, to write from this place on: the end of its head when it is new. `buffer`: the bytes of each of
        the two buffers."""
        import torch

        if not self.noted:
            forget(self.path)
            open(self.path, 'wb').close()
            self._note({'mark': self.mark})
        self.handle = direct.opened(self.path, write=True) or open(self.path, 'r+b', buffering=0)
        self.buffers = [locked(direct.up(buffer) + direct.SECTOR) for _ in range(2)]
        if self.noted:
            self.at, start = at, direct.down(at)
            view = memoryview(self.buffers[0].numpy())[: direct.SECTOR]
            if at > start and direct.read_whole(self.handle, start, view) < at - start:
                raise OSError(f'{self.path} est plus court que ce qui en est noté')
            self._tail = bytes(view[: at - start])
        else:
            self.put(0, torch.frombuffer(bytearray(self.head), dtype=torch.uint8))

    def put(self, at, made):
        """Writes these bytes, a tensor wherever it is, at this place of the file: when everything before it is written."""
        with self._state:
            self._state.wait_for(lambda: self.stopped or self.at == at)
            if self.stopped:
                raise Stopped
        try:
            room.spare(self.path, made.numel(), self.spared)
            with self.writing:
                self._write(at, made)
        except BaseException:
            self.stop()
            raise
        with self._state:
            self.at = at + made.numel()
            self._state.notify_all()

    def _write(self, at, made):
        import torch

        room, done, end = self.buffers[0].numel() - direct.SECTOR, 0, at + made.numel() == self.size
        waiting, turn = None, 0
        while True:
            # Fill one buffer while the other is written.
            filled = None
            if done < made.numel():
                buffer, shift = self.buffers[turn], len(self._tail) if not done else 0
                taken = min(made.numel() - done, room - shift)
                buffer[shift : shift + taken].copy_(made[done : done + taken], non_blocking=True)
                filled = buffer, shift, taken
            if waiting:
                self._to_disk(*waiting)
            if not filled:
                break
            if made.is_cuda:
                torch.cuda.current_stream(made.device).synchronize()
            if not done:
                memoryview(buffer.numpy())[:shift] = self._tail
            last = done + taken == made.numel()
            waiting, done, turn = (at + done - shift, buffer, shift + taken, last, end), done + taken, 1 - turn
        os.fsync(self.handle.fileno())
        # (The last sector is not whole yet: it is written, and noted, with what follows.)
        self._note({'at': at + made.numel() - len(self._tail)})

    def _to_disk(self, at, buffer, size, last, end):
        view = memoryview(buffer.numpy())
        whole = direct.up(size) if last and end else direct.down(size)
        if whole:
            direct.write_whole(self.handle, at, view[:whole])
        if last:
            self._tail = b'' if end else bytes(view[whole:size])

    def stop(self):
        """No one waits for his turn any more: something failed."""
        with self._state:
            self.stopped = True
            self._state.notify_all()

    def close(self):
        """The file as it is: whole, or to be gone on with."""
        if self.handle:
            self.handle.close()
        if self.at == self.size and not self.stopped:
            with open(self.path, 'r+b') as handle:
                handle.truncate(self.size)
                os.fsync(handle.fileno())
