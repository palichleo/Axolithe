"""What each matrix of a model hears while it reads texts, and how its columns go together (XᵀX): what rounding with the error
carried on asks for (runner.factory.rounding.replay). All of it goes to a file (runner.factory.heard).

Matrices that read the same numbers are heard once, as a group. An ordinary one adds up how its columns go together, on a
card (`Together`); one of too few rows to be worth it, only the notes of its columns (`Noted`). The experts are too many for
that, and each hears too few tokens: what their layer reads is written as it is, and which experts each token went to; how the
columns of one go together is computed when it is rounded. What comes out of the first matrices of an expert into its last is not
kept either: the engine's own graph says how it is made of them (`recipe`).

When the cards cannot hold all that is added up, the texts are read again for the rest.
"""

import contextlib
import ctypes

from runner.factory import answers as keeping, room
from runner.factory.engine import ANSWERS, F32, weight_name
from runner.factory.original import part_of
from runner.factory.rounding import replay

# What a graph may do to the numbers between two matrices of an expert, by the engine's names: a curve, a curve that opens a door
# to other numbers, or nothing.
CURVES = ('SILU', 'GELU', 'GELU_QUICK', 'RELU')
DOORS = {'SWIGLU': 'SILU', 'GEGLU': 'GELU', 'GEGLU_QUICK': 'GELU_QUICK', 'REGLU': 'RELU'}
PASSED = ('RESHAPE', 'CONT')
# How the columns go together is its own mirror: its half above the diagonal is held, by so many bands.
BANDS = 8
# How its columns go together takes far more room than a matrix that has fewer rows than this part of them: a few more bits do better.
WORTH = 1 / 8
# What carrying the errors on gains is measured on this model (runner.factory.gauging): of each part, in so many layers, one piece in so
# many is added up a second time, apart, under the name of the group and this.
GAUGED, ONE_IN, BESIDE = 2, 5, '@beside'
# The pieces read at a time, at the most: together, they fill a card better. Fewer when the answers of so many tokens, that the engine makes
# whatever is asked of it, would take more than these parts of what is left to use: on the card, where the rest is added up, and in RAM.
AT_ONCE, ON_CARD, IN_RAM = 4, 1 / 8, 1 / 3
# While they are added up, a card holds so many copies of what a matrix hears of them, in numbers of 32 bits: what it hears, and as much as
# it counts.
COPIES = 2


def matrices(made):
    """The matrices the numbers of a recipe come from."""
    if made[0] == 'MATRIX':
        return [made[1]]
    inside = [name for part in made[1:] if isinstance(part, (list, tuple)) for name in matrices(part)]
    return list(dict.fromkeys(inside))


def spans(columns):
    """The columns of each band."""
    width = -(-columns // BANDS)
    return [(first, min(first + width, columns)) for first in range(0, columns, width)]


def size_of(columns):
    """The numbers of all the bands."""
    return sum(stop * (stop - first) for first, stop in spans(columns))


def _bands(numbers, columns):
    """Each band of these, put end to end: (its first column, the one after its last, its numbers)."""
    at = 0
    for first, stop in spans(columns):
        yield first, stop, numbers[at : at + stop * (stop - first)].view(stop, stop - first)
        at += stop * (stop - first)


def written(bands, columns):
    """The bands as the file holds them, in 16 bits, and the mean square of each column, in 32. What says how two columns go together
    is brought between −1 and 1, each to its own size, where these 16 bits are at their finest. (In the bands themselves, that are
    not to be used after: a card may have no room for another.)"""
    import torch

    squares = torch.cat([band[first:].diagonal() for first, _, band in _bands(bands, columns)])
    roots, found = squares.sqrt().clamp_min(1e-30), torch.empty(bands.shape, dtype=torch.float16, device=bands.device)
    for (first, stop, band), (*_, into) in zip(_bands(bands, columns), _bands(found, columns)):
        into.copy_(band.div_(roots[:stop, None]).div_(roots[first:stop]))
    return found, squares


def whole(found, squares):
    """Both halves of XᵀX, from what `written` gives."""
    import torch

    columns, roots = len(squares), squares.sqrt()
    made = torch.empty(columns, columns, device=found.device)
    for first, stop, band in _bands(found, columns):
        made[:stop, first:stop] = band
        made[first:stop, :first] = band[:first].T
    return made.mul_(roots[:, None]).mul_(roots)


@contextlib.contextmanager
def quick():
    """Products of numbers of 32 bits on the quick circuits of a card, which read them to a thousandth: enough for what thousands of tokens
    are averaged with, that comes in 16 bits or is kept so."""
    import torch

    before, torch.backends.cuda.matmul.allow_tf32 = torch.backends.cuda.matmul.allow_tf32, True
    try:
        yield
    finally:
        torch.backends.cuda.matmul.allow_tf32 = before


class Together:
    """How the columns of what a group hears go together: XᵀX, added up on `card`, and their sum."""

    def __init__(self, columns, card):
        import torch

        self.columns, self.card, self.count = columns, card, 0
        self.bands = torch.zeros(size_of(columns), device=card)
        self.sum = torch.zeros(columns, dtype=torch.float64, device=card)

    def add(self, heard, counts):
        """`heard`: a token a line, on this card; `counts`: how much each of them counts."""
        # (Added up in 32 bits, then in 64: asked for 64 at once, PyTorch would make a copy of all of it twice as large.)
        self.sum += (heard * counts[:, None]).sum(0)
        self.count += counts.sum(dtype=self.sum.dtype)
        heard = heard * counts.sqrt()[:, None]
        for first, stop, band in _bands(self.bands, self.columns):
            band.addmm_(heard[:, :stop].T, heard[:, first:stop])

    def write(self, group, writer):
        """Everything for a token on average."""
        import torch

        count = float(self.count) or 1.0
        bands, squares = written(self.bands.div_(count), self.columns)
        writer.put(f'squares.{group}', squares[None])
        writer.put(f'means.{group}', (self.sum / count).float()[None])
        writer.put(f'calls.{group}', torch.ones(1))
        # (Last: with it, the group is whole.)
        writer.put(f'together.{group}', bands[None])


class Noted:
    """The notes of the columns of what a group hears, added up on `card`."""

    def __init__(self, columns, card):
        import torch

        self.squares, self.sum = (torch.zeros(columns, dtype=torch.float64, device=card) for _ in range(2))
        self.card, self.count = card, 0

    def add(self, heard, counts):
        """`heard`: a token a line, on this card; `counts`: how much each of them counts."""
        self.sum += (heard * counts[:, None]).sum(0)
        self.squares += heard.square().mul_(counts[:, None]).sum(0)
        self.count += counts.sum(dtype=self.sum.dtype)

    def write(self, group, writer):
        import torch

        count = float(self.count) or 1.0
        writer.put(f'means.{group}', (self.sum / count).float()[None])
        writer.put(f'calls.{group}', torch.ones(1))
        writer.put(f'squares.{group}', (self.squares / count).float()[None])


class Called:
    """The notes of the columns of what each expert of a group hears, added up on `card`."""

    def __init__(self, columns, experts, card):
        import torch

        # (In 32 bits: for all the layers of a model of many experts, 64 would take the room of what is added up besides.)
        self.squares, self.sums = (torch.zeros(experts, columns, device=card) for _ in range(2))
        # (`calls`: how much the tokens that called each expert count, together; `seen`: how many they are.)
        self.calls, self.seen = (torch.zeros(experts, dtype=torch.float64, device=card) for _ in range(2))
        self.card, self.count = card, 0

    @staticmethod
    def size(columns, experts):
        return 2 * room.taken(4 * columns * experts) + 16 * experts

    def add(self, heard, routes, counts):
        """`heard`: [tokens, calls or 1, columns]; `routes`: the experts of each token; `counts`: how much each token counts."""
        import torch

        experts, rows = routes.reshape(-1).long(), heard.expand(*routes.shape, -1).reshape(-1, heard.shape[-1])
        each = counts.double().repeat_interleave(routes.shape[1])
        weighted = rows * each.float()[:, None]
        self.sums.index_add_(0, experts, weighted)
        self.squares.index_add_(0, experts, weighted.mul_(rows))
        self.calls.index_add_(0, experts, each)
        self.seen.index_add_(0, experts, torch.ones_like(each))
        self.count += counts.sum(dtype=self.calls.dtype)

    def write(self, group, writer):
        never = self.seen[:, None] == 0
        calls = self.calls[:, None].float().masked_fill(never, 1.0)
        # (An expert no text ever called: every column counts alike.)
        squares = (self.squares / calls).masked_fill_(never, 1.0)
        writer.put(f'means.{group}', (self.sums / calls).float())
        writer.put(f'calls.{group}', (self.calls / (float(self.count) or 1.0)).float())
        writer.put(f'squares.{group}', squares.float())


class Hearing:
    """Has a model read texts (`hear`), and writes what its matrices hear. `model`: open (runner.factory.engine); `wanted`: {matrix:
    (its columns, its experts, the rows of all of them)}; `cards`: where to add up; `unsettled`: the first tokens of each piece, that
    are no example for the matrix that gives the words: too little was read before them."""

    def __init__(self, model, wanted, cards, unsettled=0):
        self.model, self.engine, self.wanted, self.cards = model, model.engine, wanted, cards
        self.unsettled = unsettled
        # The group of each matrix, by the first one of it; what the last matrix of an expert hears, said of the others (nothing
        # when the graph does something else to it: it has its notes); and the experts a token goes to, for the groups that
        # are experts.
        self.group, self.recipe, self.calls = {}, {}, {}
        # The tables whose rows are read, a word each: nothing goes through them, unless they give the words too. The matrix that gives
        # them: the last product before the answers.
        self.tables, self.words, self._last = [], None, None
        self._held, self._routes, self._now, self._writer, self._failed = {}, {}, {}, None, None
        self._beside, self._gauged, self._apart, self._counts = {}, [], [], []
        # The experts each token goes to, for every matrix of them.
        self._per_token = {}
        # Are the answers to what is read kept, for the versions to come to learn from (runner.factory.tuning)?
        self._answers = False

    def hear(self, pieces, writer, say):
        """`pieces`: [(its tokens, how much each counts, 1 on average)], all as long. What the file already holds is not heard again.
        `say('read', (done, all))`: called as they are read; `say('experts', (matrix, never called, least, middle, most))`: the tokens
        the experts of a layer heard."""
        length = len(pieces[0][0])
        self._length = length
        self.model.open(length)
        self._writer, self.model.listener = None, self._listen
        # Once without adding anything: which matrices hear the same.
        self._read([pieces[0]], [False])
        noted = {name for name in dict.fromkeys([*self.group.values(), *self.recipe]) if self._sort(name) is not Together}
        about = {'groups': self.group, 'recipe': self.recipe, 'tables': self.tables, 'words': self.words}
        writer.say(about | {'tokens': len(pieces) * length, 'length': length, 'counts': [counts for _, counts in pieces]})
        self._gauged = self._to_gauge()
        left = [name for name in dict.fromkeys([*self.group.values(), *self.recipe])]
        left = [name for name in left if not writer.heard.holds(f'squares.{name}' if name in noted else f'together.{name}')]
        some = self._at_once(length)
        if some > 1:
            self.model.open(length, sequences=some)
        parts = self._parts(left, some * length)
        self._writer = writer
        self._answers = not writer.heard.holds('answers.rests')
        if self._answers:
            self._to_learn(pieces)
        for at, part in enumerate(parts):
            self._begin(part, pieces)
            for first in range(0, len(pieces), some):
                ranks = range(first, min(first + some, len(pieces)))
                self._read([pieces[rank] for rank in ranks], [rank % ONE_IN == ONE_IN - 1 for rank in ranks])
                say('read', (at * len(pieces) + ranks[-1] + 1, len(parts) * len(pieces)))
            self._end(writer, say)
            # (Once, whatever is read again.)
            self._answers = False
        self.model.listener = None

    def _to_learn(self, pieces):
        """What the answers are to: these pieces, and how much each counts. And the place of the answers in the file, a part for each piece."""
        import torch

        writer, tokens = self._writer, len(pieces) * self._length
        writer.put('answers.tokens', torch.tensor([piece for piece, _ in pieces], dtype=torch.int32))
        writer.put('answers.counts', torch.tensor([count for _, count in pieces], dtype=torch.float32))
        for name, kind, side in (('words', torch.int32, (keeping.KEPT,)), ('chances', torch.float16, (keeping.KEPT,)), ('rests', torch.float32, ())):
            writer.begin(f'answers.{name}', kind, (tokens, *side), len(pieces))

    def _at_once(self, length):
        """The pieces to read at a time."""
        answers = 4 * self.model.words * length
        rooms = ON_CARD * min(room.hold(card) for card in self.cards), IN_RAM * room.ram()
        return max(1, min(AT_ONCE, *(int(one) // answers for one in rooms)))

    def _to_gauge(self):
        """The groups heard a second time apart: every part has its own, in layers as far apart as can be; of those whose errors can be
        carried on."""
        parts = {}
        for name in dict.fromkeys(self.group.values()):
            if self._sort(name) is Together and replay.fits(self.wanted[name][0]):
                parts.setdefault(part_of(name), []).append(name)
        return [names[len(names) * (2 * rank + 1) // (2 * GAUGED)] for names in parts.values() for rank in range(min(GAUGED, len(names)))]

    def _read(self, pieces, apart):
        """`pieces`: as in `hear`; `apart`: for each, whether it is one of those added up a second time."""
        self._now.clear()
        self._counts, self._apart = [counts for _, counts in pieces], apart
        self.model.read(*(piece for piece, _ in pieces))
        if self._failed:
            raise self._failed

    def _each(self, card, unsettled):
        """How much each token of these pieces counts, one piece after another: nothing for the first ones, where they say nothing."""
        import torch

        each = torch.tensor(self._counts, device=card).repeat_interleave(self._length).view(len(self._counts), -1)
        each[:, :unsettled] = 0
        return each

    def _sort(self, name):
        """What is added up of what this group hears."""
        if name in self.calls or name in self.recipe:
            return Called
        columns, rows = self.wanted[name][0], sum(self.wanted[one][2] for one, group in self.group.items() if group == name)
        return Together if rows >= WORTH * columns else Noted

    def _size(self, name):
        """What is added up of what this group hears, in bytes of a card."""
        (columns, experts, _), sort = self.wanted[name], self._sort(name)
        if sort is Together:
            return (room.taken(4 * size_of(columns)) + 8 * columns) * (2 if name in self._gauged else 1)
        return Called.size(columns, experts) if sort is Called else 16 * columns

    def _aside(self, name, length):
        """The bytes it takes besides, while what this group hears of so many tokens is added up, and when it is written."""
        columns, sort = self.wanted[name][0], self._sort(name)
        # (Each expert a token goes to reads its own.)
        reading = COPIES * room.taken(4 * length * columns * (self._per_token[name] if sort is Called else 1))
        return max(reading, room.taken(2 * size_of(columns))) if sort is Together else reading

    def _parts(self, left, length):
        """What is left to hear, as much at a time as the cards hold: [{group: card}], the largest first, each where there is most
        room."""
        aside = room.SMALL + max((self._aside(name, length) for name in left), default=0)
        rooms = {card: room.hold(card) - aside for card in self.cards}
        parts, free = [{}], dict(rooms)
        for name in sorted(left, key=self._size, reverse=True):
            card = max(free, key=free.get)
            if free[card] < self._size(name):
                if self._size(name) > max(rooms.values()):
                    # (No card holds it alone: it is rounded without what it hears.)
                    continue
                parts.append({})
                free = dict(rooms)
                card = max(free, key=free.get)
            free[card] -= self._size(name)
            parts[-1][name] = card
        return [part for part in parts if part]

    def _begin(self, part, pieces):
        import torch

        for name, card in part.items():
            (columns, experts, _), sort = self.wanted[name], self._sort(name)
            self._held[name] = sort(columns, experts, card) if sort is Called else sort(columns, card)
            if name in self._gauged:
                self._beside[name] = Together(columns, card)
            if name in self.calls:
                self._writer.begin(f'heard.{name}', torch.bfloat16, (len(pieces) * len(pieces[0][0]), columns), len(pieces))
                self._routes[name] = []

    def _end(self, writer, say):
        import torch

        for name, routes in self._routes.items():
            writer.end(f'heard.{name}')
            writer.put(f'routes.{name}', torch.cat(routes))
        if self._answers:
            for name in ('words', 'chances', 'rests'):
                writer.end(f'answers.{name}')
        for name, held in self._beside.items():
            held.write(name + BESIDE, writer)
            part = float(held.count) / (float(self._held[name].count) or 1.0)
            writer.say({'beside': writer.heard.about.get('beside', {}) | {name: part}})
        for name, held in self._held.items():
            if name in self.calls:
                seen = held.seen.long().sort().values.tolist()
                say('experts', (name, seen.count(0), seen[0], seen[len(seen) // 2], seen[-1]))
            held.write(name, writer)
        self._held.clear()
        self._beside.clear()
        self._routes.clear()

    def _listen(self, node, ask):
        """Called by the engine for each node it computes: any error waits for the reading to end."""
        try:
            return self._asked(node) if ask else self._heard(node)
        except BaseException as error:  # noqa: BLE001 - raised by `_read`: nothing crosses the engine
            self._failed = self._failed or error
            return False

    def _asked(self, node):
        through = node.op in (self.engine.product, self.engine.routed, self.engine.lookup) and bool(node.src[0])
        name = weight_name(node.src[0].contents.name) if through else None
        if not self._writer:
            self._last = name if node.op == self.engine.product and name in self.wanted else self._last
            self.words = self._last if node.name == ANSWERS else self.words
        if self._answers and node.name == ANSWERS:
            return True
        if not through:
            return False
        if node.op == self.engine.lookup:
            if not self._writer and name in self.wanted and name not in self.tables:
                self.tables.append(name)
            return False
        if self._writer:
            return name in self._held
        heard = node.src[1].contents
        if name in self.wanted and heard.type == F32:
            self._learn(name, node, heard)
        return False

    def _learn(self, name, node, heard):
        if node.op == self.engine.product:
            self.group[name] = self._now.setdefault(ctypes.addressof(heard), name)
            return
        self._per_token[name] = node.src[2].contents.ne[0]
        if heard.ne[1] == 1:
            # The first matrices of the experts: all those of a token read the same.
            self.group[name] = self._now.setdefault(ctypes.addressof(heard), name)
            self.calls[self.group[name]] = self._per_token[name]
        else:
            self.recipe[name] = self._made(heard) or ()

    def _made(self, tensor):
        """How these numbers come from the matrices of the same experts: a product, a curve, some of the columns, or one of those
        matrices; None when anything else is done to them."""
        what, sources = self.engine.what(tensor), [one.contents for one in tensor.src[:2] if one]
        if what in PASSED:
            return self._made(sources[0])
        if what in CURVES:
            made = self._made(sources[0])
            return made and (what, made)
        if what in DOORS and len(sources) == 2:
            made = self._made(sources[0]), self._made(sources[1])
            return ('MUL', (DOORS[what], made[0]), made[1]) if all(made) else None
        if what == 'MUL':
            made = self._made(sources[0]), self._made(sources[1])
            return ('MUL', *made) if all(made) else None
        if what == 'VIEW':
            made, first = self._made(sources[0]), tensor.view_offs // tensor.nb[0]
            alike = list(tensor.ne)[1:] == list(sources[0].ne)[1:] and list(tensor.nb) == list(sources[0].nb)
            return ('PART', made, first, first + tensor.ne[0]) if made and alike and first < sources[0].ne[0] else None
        name = weight_name(sources[0].name) if tensor.op == self.engine.routed else None
        return ('MATRIX', name) if name in self.group else None

    def _answered(self, node):
        """Keeps what is answered to each piece."""
        for answers in self.engine.numbers(node).view(len(self._counts), self._length, -1):
            words, chances, rests = keeping.kept(answers, self.cards[0])
            for name, one in (('words', words), ('chances', chances.half()), ('rests', rests)):
                self._writer.add(f'answers.{name}', one)

    def _heard(self, node):
        import torch

        name = weight_name(node.src[0].contents.name)
        if self._answers and node.name == ANSWERS:
            self._answered(node)
            if name not in self._held:
                return True
        held, heard = self._held[name], self.engine.numbers(node.src[1].contents)
        each = self._each(held.card, self.unsettled if name == self.words else 0)
        with torch.inference_mode(), quick():
            if isinstance(held, Called):
                routes = self.engine.numbers(node.src[2].contents, 'i32')
                routes = routes.reshape(-1, routes.shape[-1])
                heard = heard.reshape(len(routes), -1, heard.shape[-1])
                held.add(heard.to(held.card), routes.to(held.card), each.view(-1))
                if name in self._routes:
                    # (The file holds them piece by piece.)
                    for piece in heard[:, 0].to(torch.bfloat16).split(self._length):
                        self._writer.add(f'heard.{name}', piece)
                    self._routes[name].append(routes.to('cpu', torch.int16))
            else:
                heard = heard.reshape(-1, heard.shape[-1]).to(held.card)
                held.add(heard, each.view(-1))
                if name in self._beside and any(self._apart):
                    apart = torch.tensor(self._apart, device=held.card)
                    heard = heard.view(len(each), -1, heard.shape[-1])[apart]
                    self._beside[name].add(heard.reshape(-1, heard.shape[-1]), each[apart].view(-1))
            # (The engine writes over these numbers as soon as it goes on.)
            for card in self.cards:
                torch.cuda.synchronize(card)
        return True
