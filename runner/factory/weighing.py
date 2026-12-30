"""What the answers lose when each matrix is rounded: what is read, what is moved, and what is made of it.

Each matrix is moved while a few hundred tokens are read, of every kind of text (runner.factory.probing). For small errors, what the
answers lose grows as their square: known for one type, it is for all, once told for a unit of the energy it brings out
(runner.factory.judging). So few tokens would tell little:

- One piece of a text moves the answers two or three times more than another, whatever is moved. So what a matrix does is told as a
  part of what all of them do together on the same pieces, and the pieces change from a matrix to the next, in its layer as from a
  layer to another: neighbours, that hardly differ, correct each other (the application does it, where it chooses).
- How much all of them do together is measured on longer pieces, the first half of which is only read (`levels`).
- A matrix that makes a tenth of what a whole version loses would carry its own error into every forecast, and the lightest types can
  be beyond the law: it is moved as each of its types would (`curves`). A type whose errors do no more than the floor (below) says
  nothing: the law does, from the type just coarser.
- A matrix of experts moves the answers ten times less than the floor (below), alone: they are told by bands of a few layers, moved
  together (`_bands`), and in a band each loses as much as another at the same type. Its energy would tell more of some: a layer where rare
  tokens bring ten times that of its neighbours costs no more than they do. (Qwen 4, 29 December 2026, its own weights put back layer by
  layer. Told one by one, the first layers seemed to cost four times the last ones, that cost five times more: at 13 GB, the versions
  shared so were a fifth further from the original.)
- A table that stays on the disk, where the engine reads a few rows for each token, takes nothing of a card: its type is not chosen
  with the others, and it can lose more than all of them together. It is measured the same way, but is no part of `all of them`.

A light version adds something of its own. The engine rounds to 8 bits what enters a matrix that is itself rounded, and the least change
rounds it otherwise: the answers move by as much whatever was added. That floor is measured, with next to nothing added at a few
places, and taken away. (All of it chosen on SmolLM3, 29 December 2026, against eight versions measured apart: each is foreseen
within 10 %, but the finest, that the measure itself hardly sees.)
"""

import re

from runner.factory import room
from runner.factory.probing import Probing
from runner.factory.rounding.types import GRIDS

# The sets of pieces the matrices share; those the heaviest matrices are tried on; the longer ones.
SETS, TRIED, LONG = 8, 4, 4
# What a matrix has to make of a loss for each of its types to be tried.
HEAVY = 1 / 10
# With what part of the errors the floor is measured; and of the floor, what a measure cannot tell from nothing.
NOTHING, UNSEEN = 1e-3, 0.1
# The part of a longer piece that is read before any answer is judged.
SETTLED = 1 / 2
# The layers of experts that are moved together.
BAND = 4


def heavy(errors, moves, curves):
    """The matrices that make a tenth or more of what any kind of text would lose, were all of them rounded to the same type, whichever it
    is; without those whose types were tried (`curves`). `errors`: {matrix: {type: the energy it adds}}; `moves`: {matrix: {kind of text:
    what is lost for a unit of it}}; `curves`: {matrix: {type: {kind: the same}}}."""
    found = set()
    for type_ in {name for some in errors.values() for name in some}:
        those = [name for name in moves if type_ in errors.get(name, {})]
        for kind in {kind for name in those for kind in moves[name]}:
            lost = {name: errors[name][type_] * curves.get(name, {}).get(type_, moves[name])[kind] for name in those}
            whole = sum(lost.values())
            found |= {name for name, one in lost.items() if one > 0 and one >= HEAVY * whole}
    return [name for name in moves if name in found and name not in curves]


def middle(errors):
    """The type in the middle of those a matrix can take: together, they lose about what a version does. (Not one of `GRIDS`: they are all
    light, and with them the middle would lose more than a version does.)"""
    those = [name for name in errors if name not in GRIDS]
    return sorted(those, key=errors.get)[len(those) // 2]


def turns(names):
    """{matrix: the set of pieces it is read on}: another for each matrix of a layer, and for the same one of the next layer."""
    seen, found = {}, {}
    for name in names:
        layer = layer_of(name)
        found[name] = (layer + seen.get(layer, 0)) % SETS
        seen[layer] = seen.get(layer, 0) + 1
    return found


def layer_of(name):
    return int((re.search(r'\.(\d+)\.', name) or (0, 0))[1])


def bands(names, shapes):
    """The matrices of experts that hear alike, those of `BAND` layers together: [[matrix]]. `shapes`: runner.factory.shaping, or none."""
    found = {}
    for name in names:
        if shapes and shapes.knows(name):
            found.setdefault((shapes.inner(name), layer_of(name) // BAND), []).append(name)
    return list(found.values())


class Weighing:
    """`model`: open (runner.factory.engine); `pieces`: those of each kind of text, {kind: [tokens]}, all as long; `errors`: {matrix:
    {type: the energy it adds}}, in the order they compute; `large(matrix, type)`: how large the errors of its weights are for that;
    `card`: where to compare; `asked`: `unsettled`, the first tokens of a piece, whose answers say nothing, and `apart`, the tables that
    stay on the disk. `found`: what is known already (`of`), and where to note what is found; `told(matrix, type, loss)`: called as each is
    known, what the answers would lose if it alone went to it; `shapes`: see runner.factory.probing."""

    def __init__(self, model, pieces, errors, large, card, asked, found, told, shapes=None):
        self.probing, self.model, self.card, self.asked = Probing(model, card, shapes), model, card, asked
        self.bands = bands(errors, shapes)
        self.kinds, self.texts, self.length = list(pieces), list(pieces.values()), len(next(iter(pieces.values()))[0])
        self.errors, self.large, self.found, self.told = errors, large, found, told
        self.all = {name: large(name, middle(errors[name])) for name in errors if name not in asked.apart}
        self.floor, self._open = [], None

    def run(self):
        for name in self.errors:
            if name not in self.all and name not in self.found.of('apart'):
                self.found.note('apart', name, True)
        apart = {name for band in self.bands for name in band}
        of = turns([name for name in self.errors if name not in apart])
        for turn in range(SETS):
            left = [name for name in of if of[name] == turn and name not in self.found.of('moves')]
            if left:
                self._each(left, self._begin(turn))
        if left := [band for band in self.bands if any(name not in self.found.of('moves') for name in band)]:
            self._bands(left)
        while left := heavy(self.errors, self.found.of('moves'), self.found.of('curves')):
            self._try(left)
        if self.found.of('moves') and not self.found.of('levels'):
            self._level()

    def _opened(self, length, sequences):
        if self._open != (length, sequences):
            self.model.open(length, sequences=sequences)
            self._open = length, sequences

    def _begin(self, turn):
        """Reads a set of pieces; gives what all the matrices move together there, for each kind."""
        length = self.length // len(self.texts)
        self._opened(length, len(self.texts))
        self.probing.against([kind[turn % len(kind)][:length] for kind in self.texts], self.asked.unsettled)
        return self.probing.moved(self.all)[0]

    def _each(self, names, whole):
        """Moves each of these matrices as its lightest type would."""
        lightest = {name: max(self.errors[name], key=self.errors[name].get) for name in names}
        places = sorted({0, (len(names) - 1) // 2, len(names) - 1})
        low = {at: self.probing.moved({names[at]: self.large(names[at], lightest[names[at]]) * NOTHING})[0] for at in places}
        self.floor += [sum(one) / len(one) for one in low.values()]
        for at, name in enumerate(names):
            parts, _ = self._part(name, lightest[name], whole, low[min(places, key=lambda place: abs(place - at))])
            if parts:
                self.found.note('moves', name, dict(zip(self.kinds, parts)))
                lost = self.errors[name][lightest[name]] * sum(part * one for part, one in zip(parts, whole)) / len(parts)
                self.told(name, lightest[name], lost)

    def _part(self, name, type_, whole, low):
        """Of what all the matrices move, what this one does for a unit of the energy this type was found to give; and whether that is
        more than the floor. (Whatever these pieces made of it: rare tokens can carry nearly all of an energy. Told for that of the
        others, then given all of it, two matrices of a model of forty layers made half of its loss, twenty times what their real errors
        do.)"""
        lost, seen = self.probing.moved({name: self.large(name, type_)})
        if name not in seen:
            return None, False
        energy = self.errors[name][type_]
        parts = [max(one - under, UNSEEN * under) / energy / max(every, 1e-30) for one, under, every in zip(lost, low, whole)]
        return parts, sum(lost) > 2 * sum(low)

    def _try(self, names):
        """Moves each of these matrices as each of its types would, on several sets of pieces."""
        tried = {(name, type_): [0.0] * len(self.kinds) for name in names for type_ in self.errors[name]}
        clear = dict.fromkeys(tried, 0)
        for turn in range(TRIED):
            whole, low = self._begin(turn), None
            for (name, type_), sums in tried.items():
                low = low or self.probing.moved({name: self.large(name, type_) * NOTHING})[0]
                parts, told = self._part(name, type_, whole, low)
                sums[:] = [one + part / TRIED for one, part in zip(sums, parts)]
                clear[name, type_] += told
        for name in names:
            curve, price = {}, None
            for type_ in sorted(self.errors[name], key=self.errors[name].get, reverse=True):
                if price is None or clear[name, type_] > TRIED / 2:
                    price = dict(zip(self.kinds, tried[name, type_]))
                curve[type_] = price
            self.found.note('curves', name, curve)

    def _bands(self, left):
        """Moves the matrices of each of these bands together, as their lightest types would, on longer pieces."""
        lightest = {name: max(self.errors[name], key=self.errors[name].get) for band in left for name in band}
        sizes = [{name: self.large(name, lightest[name]) for name in band} for band in left]
        nothing = {name: size * NOTHING for name, size in sizes[len(left) // 2].items()}
        lost, every = [dict.fromkeys(self.kinds, 0.0) for _ in left], dict.fromkeys(self.kinds, 0.0)
        for kinds in self._longer():
            low = self.probing.moved(nothing)[0]
            self.floor += [sum(low) / len(low)]
            for kind, one in zip(kinds, self.probing.moved(self.all)[0]):
                every[kind] += one
            for sums, one in zip(lost, sizes):
                for kind, moved, under in zip(kinds, self.probing.moved(one)[0], low):
                    sums[kind] += max(moved - under, UNSEEN * under)
        for band, sums in zip(left, lost):
            parts = {kind: sums[kind] / max(every[kind], 1e-30) / len(band) for kind in self.kinds}
            for name in band:
                energy = self.errors[name][lightest[name]]
                self.found.note('moves', name, {kind: part / energy for kind, part in parts.items()})
                self.told(name, lightest[name], sum(parts[kind] * every[kind] for kind in self.kinds) / LONG / len(self.kinds))

    def _longer(self):
        """Reads longer pieces of every kind, the first half of which is only read: gives the kinds of those that were read at once."""
        # (What is compared is half of a piece; what the engine gives of it takes the other.)
        some = max(1, min(len(self.kinds), int(room.hold(self.card)) // Probing.needs(self.length, self.model.words)))
        self._opened(self.length, some)
        for turn in range(LONG):
            for at in range(0, len(self.kinds), some):
                kinds = self.kinds[at : at + some]
                # (As many as the model was opened for: a few are read twice.)
                kinds += self.kinds[: some - len(kinds)]
                texts = [self.texts[self.kinds.index(kind)] for kind in kinds]
                self.probing.against([kind[(SETS + turn) % len(kind)] for kind in texts], int(SETTLED * self.length))
                yield kinds

    def _level(self):
        """What all the matrices move together on longer pieces, and what the parts found for them should be multiplied by to say as
        much."""
        sums = {kind: [] for kind in self.kinds}
        for kinds in self._longer():
            for kind, one in zip(kinds, self.probing.moved(self.all)[0]):
                sums[kind].append(one)
        curves, levels = self.found.of('curves'), {}
        for kind in self.kinds:
            every = 0.0
            for name, parts in self.found.of('moves').items():
                if name not in self.all:
                    continue
                type_ = middle(self.errors[name])
                every += self.errors[name][type_] * curves.get(name, {}).get(type_, parts)[kind]
            levels[kind] = sum(sums[kind]) / len(sums[kind]) / max(every, 1e-30)
        self.found.note('levels', '', levels)
