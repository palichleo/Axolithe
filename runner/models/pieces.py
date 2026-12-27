"""A model in several files, told to the engine as one.

The repository of a model keeps its weights in pieces (« 00001-of-00003 »), or a part of it in a file of its own (the
layers that link the text to the video of LTX 2.5). The application joins them (`axolithe_models::reunis`) and gives
them with the job, in order: `pieces`, {component: its files}, the first being the file the component names. From
there on, the first stands for them all: whoever reads a file of weights reads it here.

The positions of a joined model are those of its data put end to end, the headers left out: one tensor after another,
as in a single file whose data begins at 0. No byte is written or copied to make it so.
"""

import json
import os

# What the last jobs were made of: {the first file: all of them}. A file alone is not listed.
_joined = {}


def _key(path):
    return os.path.normcase(os.path.abspath(str(path)))


def declare(components, pieces):
    """The files of a job: `pieces` for its components in several, and what was joined before for the others is not."""
    for path in components.values():
        _joined.pop(_key(path), None)
    for role, paths in (pieces or {}).items():
        if role not in components or not paths or _key(paths[0]) != _key(components[role]):
            raise ValueError('The first piece of a component is the file it names: ' + role)
        if len({_key(path) for path in paths}) != len(paths):
            raise ValueError('The same piece twice: ' + role)
        if len(paths) > 1:
            _joined[_key(paths[0])] = tuple(str(path) for path in paths)


def of(path):
    """Every file of the model `path` stands for: itself, most often."""
    return _joined.get(_key(path)) or (path,)


def joined(path):
    return len(of(path)) > 1


def stamp(path):
    """(bytes, time of the last change) of the model: another one, once any of its files has changed."""
    stats = [os.stat(piece) for piece in of(path)]
    return sum(stat.st_size for stat in stats), max(stat.st_mtime_ns for stat in stats)


def size(path):
    """The bytes of all its files."""
    return stamp(path)[0]


def told(headers):
    """The header of the pieces as one file: each tensor where it is in the data put end to end. `headers`: that of
    each piece, in order."""
    result, before, metadata, layers = {}, 0, {}, {}
    for header in headers:
        said = dict(header.get('__metadata__') or {})
        try:
            layers.update(json.loads(said['_quantization_metadata'])['layers'])
        except (KeyError, TypeError, ValueError):
            pass
        metadata = said | metadata
        end = 0
        for name, entry in header.items():
            if name == '__metadata__':
                continue
            if name in result:
                raise ValueError(f'Deux morceaux de ce modèle tiennent le même poids ({name}).')
            begins, ends = entry['data_offsets']
            result[name] = dict(entry, data_offsets=[before + begins, before + ends])
            end = max(end, ends)
        before += end
    if layers:
        note = json.loads(metadata['_quantization_metadata'])
        metadata['_quantization_metadata'] = json.dumps(dict(note, layers=layers))
    return {'__metadata__': metadata, **result} if metadata else result


def places(path):
    """[(where its data begins in the model, where it ends, the file, where they begin in it)] of a joined model."""
    from runner.models.headers import header_size

    found, before = [], 0
    for piece in of(path):
        with open(piece, 'rb') as handle:
            start = 8 + header_size(handle.read(8))
        size = os.path.getsize(piece) - start
        found.append((before, before + size, piece, start))
        before += size
    return found


def spread(path, ranges):
    """[(file, [(start, end), ...])]: these ranges of the model, in the files they are in."""
    if not joined(path):
        return [(path, ranges)]
    held, found = places(path), []
    for start, end in ranges:
        for first, last, piece, base in held:
            begins, ends = max(start, first), min(end, last)
            if begins >= ends:
                continue
            place = base + begins - first, base + ends - first
            if found and found[-1][0] == piece:
                found[-1][1].append(place)
            else:
                found.append((piece, [place]))
    return found


class _Joined:
    """The data of a joined model, read as an open file without a buffer: a read stops where a piece does."""

    def __init__(self, path):
        self.places, self.at = places(path), 0
        self.handles = []
        try:
            for _first, _last, piece, _base in self.places:
                self.handles.append(open(piece, 'rb', buffering=0))
        except OSError:
            self.close()
            raise

    def seek(self, position):
        self.at = position
        return position

    def readinto(self, view):
        for (first, last, _piece, base), handle in zip(self.places, self.handles, strict=True):
            if first <= self.at < last:
                handle.seek(base + self.at - first)
                count = handle.readinto(memoryview(view)[: last - self.at])
                self.at += count
                return count
        return 0

    def read(self, size):
        data = bytearray(size)
        done = 0
        while done < size:
            count = self.readinto(memoryview(data)[done:])
            if not count:
                break
            done += count
        return bytes(data[:done])

    def close(self):
        for handle in self.handles:
            handle.close()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()


def opened(path):
    """The file open to be read without a buffer, or the data of the model it stands for."""
    return _Joined(path) if joined(path) else open(path, 'rb', buffering=0)
