"""Whose layer of the model a tensor of a LoRA file is for: the model's own names say it, never a list of LoRAs.

A tensor is named `<beginning><layer>.<what it is>`. What it is comes from the kinds of adapters (`ROLES`). The layer
is one of the model's, by the name its file gives it or by the one diffusers does (`called`,
runner.models.naming.through), its path written with dots, or with `_` for each (kohya, LyCORIS), or for some. The
beginning is the tool's (`diffusion_model.`, `base_model.model.`, `lora_unet_`…): it is the one that has the most
tensors of the file find their layer, the same for them all.

Three matrices kept as one in a file of the model (`qkv`) may be apart in the LoRA (`q`, `k`, `v`), or the other way
round: the letters say which part each is, and the sizes must agree.
"""

import re

# What the file of a model puts before the names of its layers.
OWN = 'model.diffusion_model.'
# With `_` for every dot, nothing tells a layer from the part of the model it is in: only a tool's own mark is taken
# off.
MARK = re.compile(r'(?:lora_[a-z0-9]+|lycoris)_')
# The last word of a name, which may be a letter for each of the matrices it holds.
WORD = re.compile(r'(.*[._])([a-z]{2,})')


class Place:
    """A layer of the model that a LoRA changes: `tensors` {'weight': its key, 'bias': its key, when it has one}. Of a
    part of its rows alone: `into` (the first of them, how many rows there are, how many parts). Some rows of the
    LoRA's alone: `taken` (the first, how many) of what it says for `beside`, the layers of the model that go
    together, in order."""

    def __init__(self, tensors, into=None, taken=None, beside=()):
        self.tensors, self.into, self.taken, self.beside = tensors, into, taken, beside


def cut(key, endings):
    """(the layer a tensor names, what it is for it, None when no kind has it). A name PEFT gives the adapter itself
    may be in the middle (`lora_A.default.weight`)."""
    words = key.split('.')
    for count in (3, 2, 1):
        if len(words) <= count:
            continue
        ending = words[-count:]
        known = '.'.join(ending)
        if known not in endings and count > 1:
            known = '.'.join(ending[:1] + ending[2:])
        if known in endings:
            return '.'.join(words[:-count]), known
    return key, None


def _flat(name):
    return name.replace('.', '_')


class Names:
    """The layers of a model, by every name they go under. `shape`: gives the size of a tensor of its file."""

    def __init__(self, keys, shape, called=None):
        self.keys = {key.removeprefix(OWN): key for key in keys if key != '__metadata__'}
        self._shape, self._parts, self.called = shape, None, called
        self.by_name = {}
        for name in self.keys:
            for known in {name, *([called(name)] if called else [])}:
                # (A layer is named without its `.weight`; any other tensor, such as a norm's scale, whole.)
                self.by_name.setdefault(known.removesuffix('.weight'), name)
        # What each part of the model keeps of its own beside its layers.
        self.inside = {}
        for name in self.keys:
            if not name.endswith(('.weight', '.bias')):
                self.inside.setdefault(name.rpartition('.')[0], []).append(name)
        self.by_flat = {}
        for known, name in self.by_name.items():
            self.by_flat.setdefault(_flat(known), name)

    def shape(self, name):
        return list(self._shape(self.keys[name]))

    def beginning(self, stems):
        """What the tool put before the names of the layers, in this file."""
        votes = {}
        for stem in stems:
            for start in self._starts(stem):
                if self.places(stem[len(start) :]):
                    votes[start] = votes.get(start, 0) + 1
        return max(votes, key=lambda start: (votes[start], -len(start)), default='')

    def _starts(self, stem):
        yield ''
        if '.' not in stem:
            mark = MARK.match(stem)
            if mark:
                yield mark[0]
            return
        for found in re.finditer(r'\.', stem):
            if stem[: found.start()].rpartition('.')[2].isdigit():
                # (Past a numbered block, it is no longer a tool's beginning but the model's own names.)
                return
            yield stem[: found.end()]

    def _named(self, stem):
        """The tensor of the model named so, None without one."""
        found = self.by_name.get(stem) or self.by_flat.get(_flat(stem))
        if found or not self.called:
            return found
        # By the other of its two names. (With `_` for every dot its words are lost, but the table reads its beginning
        # and its end the same.)
        whole = stem if '.' in stem else stem.replace('_', '.')
        others = (self.called(whole + '.weight'), self.called(whole))
        return next(filter(None, (self.by_flat.get(_flat(other.removesuffix('.weight'))) for other in others)), None)

    def places(self, stem):
        """The places a layer named so has in the model, [] without one."""
        name = self._named(stem)
        if name:
            return [Place(self._tensors(name))]
        within = self._within(stem)
        if within:
            return within
        # What a block keeps beside its layers, the only tensor of its own.
        inside = self.inside.get(stem, ())
        if len(inside) == 1:
            return [Place({'weight': self.keys[inside[0]]})]
        # A bias alone changed, of a layer without a weight here.
        bias = self.keys.get(stem + '.bias')
        return [Place({'bias': bias})] if bias else []

    def _tensors(self, name):
        found = {'weight': self.keys[name]}
        if name.endswith('.weight') and name.removesuffix('.weight') + '.bias' in self.keys:
            found['bias'] = self.keys[name.removesuffix('.weight') + '.bias']
        return found

    def _letters(self):
        """{the name one matrix of several kept as one would have: (the tensor, which one it is, of how many)}."""
        if self._parts is None:
            self._parts = {}
            for known, name in [*self.by_name.items(), *self.by_flat.items()]:
                word = WORD.fullmatch(known)
                if word and name.endswith('.weight') and len(set(word[2])) == len(word[2]):
                    for index, letter in enumerate(word[2]):
                        self._parts.setdefault(word[1] + letter, (name, index, len(word[2])))
        return self._parts

    def _within(self, stem):
        """The places of a layer that is one matrix of several here (`q` of `qkv`), or several (`qkv` for `q`, `k`,
        `v`)."""
        part = self._letters().get(stem)
        if part:
            name, index, count = part
            rows = self.shape(name)[0]
            return [] if rows % count else [Place(self._tensors(name), into=(rows // count * index, rows, count))]
        word = WORD.fullmatch(stem)
        names = [self._named(word[1] + letter) for letter in word[2]] if word else []
        if not names or not all(names) or len(set(names)) < len(names):
            return []
        beside, first, found = [self._tensors(name) for name in names], 0, []
        for name, tensors in zip(names, beside):
            rows = self.shape(name)[0]
            found.append(Place(tensors, taken=(first, rows), beside=beside))
            first += rows
        return found
