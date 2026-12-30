"""Where a version lies while it learns: whole on the card that has most room, or on all of them, or on them but for a part of its matrices, that
stay in its file and are read there each time something goes through them. It learns the same, only slower: a version always has a place, however
little the cards have left."""

import dataclasses
import re

from runner.factory import container
from runner.factory.rounding import reading
from runner.factory.rounding.types import Type

# The matrix that gives the words, the table that reads them, and gives them too when it is alone; the one that is read on the disk as it goes.
WORDS, TABLE, ASIDE = 'output.weight', 'token_embd.weight', 'per_layer_token_embd.weight'
LAYERED = re.compile(r'blk\.(\d+)\.(.+)\.weight')
# The bytes in RAM of each scale that learns: where it was written, where it is, on average and at its best, and what it was told
# (runner.factory.tuning.learning).
A_SCALE = 22
# The numbers of 32 bits that PyTorch keeps for each one that goes from a layer to the next, before it is known better.
KEPT = 4
# When the room runs out all the same: how much more is left aside each time, of what the version takes; and at the least, when what it lacks is
# known.
MORE, LEAST = 1 / 8, 1 / 64


class Short(MemoryError):
    """The cards have not what PyTorch will take beside the engine. `work`: what is to be left there beside the version, what the engine itself
    takes besides counted."""

    def __init__(self, needs, left, engine):
        super().__init__(f'il faut {needs} octets à côté du modèle, il y en a {left}')
        self.work = needs + engine


@dataclasses.dataclass
class Place:
    """`card`: the one it is on, alone; None: all of them. `aside`: the matrices that stay in its file, {name: where}."""

    card: object
    aside: dict

    def of(self, rooms):
        """What the cards it is on have, of these."""
        return rooms[self.card] if self.card else sum(rooms.values())

    @property
    def like(self):
        """What their names are like, for the engine."""
        layers = {}
        for name in self.aside:
            layer, part = LAYERED.fullmatch(name).groups()
            layers.setdefault(part, []).append(layer)
        some = '|'.join(f'(?:{"|".join(own)})\\.{re.escape(part)}' for part, own in layers.items())
        return some and f'^blk\\.(?:{some})\\.weight$'


def spread(count, among):
    """So many of these, as far apart as can be: the cards have the layers in order, and each is spared as much."""
    return [among[(2 * rank + 1) * len(among) // (2 * count)] for rank in range(count)]


class Version:
    """What the version written there takes, to read so many tokens at a time."""

    def __init__(self, path, tokens):
        self.leaves, tied = container.leaves(path), False
        words = self.leaves.get(WORDS)
        if words is None:
            words, tied = self.leaves[TABLE], True
        # (The tables whose rows are read wait in the RAM, unless one gives the words too.)
        read = {ASIDE, *([] if tied else [TABLE])}
        self.on_cards = sum(leaf.size for name, (_, leaf) in self.leaves.items() if name not in read) + 4 * words[0][0] * tokens
        # Its layers' matrices, part by part, those that weigh most first: what can stay in its file.
        parts = {}
        for name, (shape, _) in self.leaves.items():
            found = LAYERED.fullmatch(name)
            if found and len(shape) > 1 and shape[-2] > 1:
                parts.setdefault(found[2], []).append(name)
        self.parts = sorted(parts.values(), key=lambda names: -sum(map(self._size, names)))
        layers = max((int(LAYERED.fullmatch(name)[1]) + 1 for names in parts.values() for name in names), default=1)
        # What PyTorch will hold beside, by guess; and in the RAM.
        self.work = 4 * KEPT * layers * tokens * words[0][1]
        self.in_ram = A_SCALE * sum(self._scales(name) for names in parts.values() for name in names)

    def _size(self, name):
        return self.leaves[name][1].size

    def _scales(self, name):
        """How many scales of this matrix may move: none of the experts of a layer."""
        shape, leaf = self.leaves[name]
        if len(shape) > 2 or leaf.dtype not in reading.SCALE:
            return 0
        return leaf.size // Type(leaf.dtype).bytes * len(reading.places(leaf.dtype))

    def place(self, free, work):
        """Where it lies when the cards have that much (`runner.factory.room.together`), and PyTorch takes so much beside it; None: nowhere."""
        most, takes = max(free, key=free.get), self.on_cards + work
        # (From one card to another, each reading loses time.)
        if takes <= free[most]:
            return Place(most, {})
        card, left = (None, sum(free.values())) if len(free) > 1 else (most, free[most])
        over, aside = takes - left, []
        for names in self.parts:
            if over <= 0:
                break
            counts = range(1, len(names) + 1)
            some = next((one for one in (spread(count, names) for count in counts) if sum(map(self._size, one)) >= over), names)
            over -= sum(map(self._size, some))
            aside += some
        return Place(card, {name: self.leaves[name][1] for name in aside}) if over <= 0 else None

    def more(self, work, error):
        """What is to be left beside it, now that so much was not enough."""
        if isinstance(error, Short):
            return max(error.work, work + int(LEAST * self.on_cards))
        return work + int(MORE * self.on_cards)

    def fits(self, needs, place, before, left):
        """Refuses what the cards have no room for: PyTorch needs so much of each ({its number: bytes}), and that is left there, of what there was
        before the engine opened the version."""
        there, before = place.of(left), place.of(before)
        lacks = {card: needs.get(card.index, 0) - room for card, room in left.items()}
        if max(lacks.values()) <= 0:
            return
        weighs, all_of_it = self.on_cards - sum(leaf.size for leaf in place.aside.values()), sum(needs.values())
        # (What is put aside is spread over all the cards it is on: the one that lacks most only gets its part of it.)
        short = max(lacks.values()) * (1 if place.card else len(left))
        raise Short(max(all_of_it, there + short), there, max(0, before - there - weighs))

