"""What the texts taught of a model, on the disk: how the columns of what each matrix hears go together, what its experts heard.

Written once, while a model reads the texts (runner.factory.hearing), and read again for each size that is made of it. The
file is only numbers, each thing on sectors of its own; beside it (`.lines`), a line for each says what it is and where. One
that was not wholly written has no line: the same work begun again finds what is done.

- `together.GROUP`: how the columns go together (runner.factory.hearing, `Together`);
- `heard.GROUP`, `routes.GROUP`: what the experts of a layer read, a token a line, and the experts each token went to;
- `squares.GROUP`, `means.GROUP`, `calls.GROUP`: the notes of the columns, a line for each expert.
"""

import json
import os
import queue
import threading

from runner import direct
from runner.factory import container, lazy, room
from runner.factory.disk import Leaf, locked
from runner.factory.original import Stored, Tensor

LINES = '.lines'
# The buffers there are: one is filled while others are written.
BUFFERS = 4
BUFFER = 1 << 22


def forget(path):
    """This work is over, or given up."""
    for name in (str(path), str(path) + LINES):
        try:
            os.remove(name)
        except FileNotFoundError:
            pass


class Heard:
    """The file, as it is. `about`: what was said of the whole; `holds(name)`; `source(name)`: the rows of one of its things
    (runner.factory.original); `notes`."""

    def __init__(self, path):
        self.path, self.about, self._places, self.end = str(path), {}, {}, 0
        try:
            with open(self.path + LINES, encoding='utf-8') as lines:
                # (The last line may have been cut as it was written.)
                for line in [json.loads(line) for line in lines if line.endswith('\n')]:
                    self._hold(line)
            there = os.path.getsize(self.path) >= self.end
        except (OSError, ValueError):
            there = False
        if not there:
            # (Nothing of a file shorter than its lines say can be believed.)
            self.about, self._places, self.end = {}, {}, 0

    def _hold(self, line):
        if 'about' in line:
            self.about |= line['about']
            return
        self._places[line['name']] = line
        self.end = max(self.end, line['at'] + line['stride'] * line['parts'])

    def holds(self, name):
        return name in self._places

    def whole(self):
        """Whether every matrix was heard."""
        return bool(self.about.get('whole'))

    def source(self, name):
        """The rows of a thing, to be read with others: the parts it was written in, one after another."""
        one = self._places[name]
        rows, *sides = one['shape']
        size, units = one['size'] // one['parts'], []
        for part in range(one['parts']):
            leaf = Leaf(self.path, one['at'] + part * one['stride'], size, one['dtype'], (rows // one['parts'], *sides))
            units.append(Stored(leaf))
        return Tensor(name, one['shape'], one['dtype'], units)

    def small(self, name):
        """A small thing, whole, in RAM."""
        import torch

        one = self._places[name]
        if one['parts'] == 1:
            return self._read(one, one['at'], one['size'], one['shape'])
        # (Each part begins on a sector of the disk: what is between two is not hers.)
        return torch.cat([rows for _, rows in self.parts(name)])

    def parts(self, name, one_in=1):
        """The parts a thing was written in, one in so many, each in RAM: (its rank, its rows)."""
        one = self._places[name]
        rows, *sides = one['shape']
        for rank in range(0, one['parts'], one_in):
            yield rank, self._read(one, one['at'] + rank * one['stride'], one['size'] // one['parts'], (rows // one['parts'], *sides))

    def _read(self, one, at, size, shape):
        import numpy as np
        import torch

        raw = np.fromfile(self.path, dtype=np.uint8, count=size, offset=at)
        return torch.from_numpy(raw).view(lazy.torch_type(one['dtype'])).view(shape)


class Notes:
    """What `Heard` says of the columns, as runner.factory.notes says it of the file of `llama-imatrix`."""

    def __init__(self, heard):
        self.heard = heard

    def of(self, name, *_):
        return self._read('squares', name)

    def means(self, name, *_):
        return self._read('means', name)

    def calls(self, name, *_):
        found = self._read('calls', name)
        return None if found is None else found.view(-1)

    def _read(self, what, name):
        wanted = f'{what}.{self.heard.about.get("groups", {}).get(name, name)}'
        return self.heard.small(wanted) if self.heard.holds(wanted) else None

    def write(self, path, texts, length):
        """All of them in the file `llama-imatrix` writes, for `llama-quantize`, wherever the cards cannot round. `texts`: what was read;
        `length`: the tokens of a piece."""
        about, tensors = self.heard.about, []
        for name in [*about['groups'], *about['recipe']]:
            squares = self.of(name)
            if squares is None:
                continue
            calls = (self.calls(name) * about['tokens']).round()[:, None]
            tensors += [(f'{name}.in_sum2', squares * calls), (f'{name}.counts', calls)]
        marks = [('general.type', 'str', 'imatrix'), ('imatrix.datasets', 'str', list(texts))]
        marks += [('imatrix.chunk_count', 'int', about['tokens'] // length), ('imatrix.chunk_size', 'int', length)]
        container.written(path, marks, tensors)


class Writer:
    """Adds things to the file, past the system's cache. `say` what is true of the whole; `put` a thing that is there; `begin` one that
    comes part by part, `add` its parts in order, `end` it. `spared`: the bytes that stay free on its disk. A context manager: left on an
    error, what was not ended is forgotten."""

    def __init__(self, heard, spared=0):
        self.heard, self.spared = heard, spared

    def __enter__(self):
        path = self.heard.path
        if not os.path.exists(path):
            open(path, 'wb').close()
        self._file = direct.opened(path, write=True) or open(path, 'r+b', buffering=0)
        self._free, self._full, self._failed, self._open = queue.Queue(), queue.Queue(), None, {}
        for _ in range(BUFFERS):
            self._free.put(locked(BUFFER))
        self._thread = threading.Thread(target=self._run, name='heard', daemon=True)
        self._thread.start()
        return self

    def __exit__(self, kind, *_):
        self._full.put(None)
        self._thread.join()
        self._file.close()
        if kind is None and self._failed:
            raise self._failed

    def _run(self):
        while (asked := self._full.get()) is not None:
            try:
                if not self._failed:
                    self._write(asked)
            except BaseException as error:  # noqa: BLE001 - said to who adds the next thing, or ends
                self._failed = error
            if not isinstance(asked, dict):
                self._free.put(asked[0])

    def _write(self, asked):
        """A line for a thing, when what came before it is on the disk; or some bytes of one."""
        if isinstance(asked, dict):
            self._note(asked)
            return
        buffer, at, size = asked
        direct.write_whole(self._file, at, memoryview(buffer.numpy())[: direct.up(size)])

    def _note(self, line):
        os.fsync(self._file.fileno())
        with open(self.heard.path + LINES, 'a', encoding='utf-8') as lines:
            lines.write(json.dumps(line) + '\n')

    def say(self, about):
        self._full.put({'about': about})
        self.heard._hold({'about': about})

    def put(self, name, tensor):
        self.begin(name, tensor.dtype, tensor.shape)
        self.add(name, tensor)
        self.end(name)

    def begin(self, name, dtype, shape, parts=1):
        """`parts`: how many it comes in, all of as many rows."""
        size = dtype.itemsize
        for side in shape:
            size *= side
        stride = direct.up(size // parts)
        room.spare(self.heard.path, stride * parts, self.spared)
        line = {'name': name, 'dtype': lazy.name_of(dtype), 'shape': list(shape), 'size': size, 'parts': parts, 'stride': stride}
        self._open[name] = line | {'at': self.heard.end}, [0]
        self.heard.end += stride * parts

    def add(self, name, tensor):
        """The next part of a thing. The numbers may be written over once this returns."""
        import torch

        if self._failed:
            raise self._failed
        line, done = self._open[name]
        raw, at = tensor.contiguous().view(torch.uint8).view(-1), line['at'] + done[0] * line['stride']
        done[0] += 1
        for first in range(0, raw.numel(), BUFFER):
            buffer, taken = self._free.get(), raw[first : first + BUFFER]
            buffer[: taken.numel()].copy_(taken)
            self._full.put((buffer, at + first, taken.numel()))

    def end(self, name):
        line, (done,) = self._open.pop(name)
        if done != line['parts']:
            raise ValueError(f'{name} : {done} parts sur {line["parts"]}')
        self.heard._hold(line)
        self._full.put(line)
