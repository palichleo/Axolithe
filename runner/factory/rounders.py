"""Who rounds the tensors of a file: as `llama-quantize` does, or with the errors carried on where the texts were heard.

A rounder is given all the tensors of a piece at once, on their card ([`Part`]), and what it wished to see with them
(`aids`: some rows of other tensors, [(source, first, last)]). `takes`: the bytes it takes there for each byte read, those
included; `weighs`: the bytes read for each byte of a tensor, those of the other weights it wishes to see included;
`aside(allowed)`: what it holds there besides, of what is allowed there.
"""

import dataclasses
import threading

from runner.factory import room
from runner.factory.hearing import matrices, quick, whole
from runner.factory.original import LOT
from runner.factory.rounding import replay
from runner.factory.rounding.plain import round_rows

# The engine's quick form of a curve (ggml, vec.h, `GELU_QUICK_COEF`).
QUICK = 1.702


@dataclasses.dataclass
class Part:
    """Some rows of a tensor: `source` (runner.factory.original), the type they go to, the rows, the first of them, and where to write
    their bytes."""

    source: object
    kind: object
    rows: object
    first: int
    into: object

    @property
    def stop(self):
        return self.first + len(self.rows)


class Plainly:
    """Each tensor rounded as `llama-quantize` rounds it: what is read, what a calculation makes of it, the bytes that come
    out."""

    takes = 3

    def __init__(self, notes):
        self.notes = notes

    def aside(self, _):
        return 0

    def weighs(self, *_):
        return 1

    def aids(self, *_):
        return ()

    def __call__(self, parts, _):
        for part in parts:
            source = part.source
            heard = self.notes and self.notes.of(source.name, source.rows // source.per_slice, source.columns)
            heard = None if heard is None else heard.to(part.rows.device)
            round_rows(part.kind.name, part.rows, heard, source.per_slice, part.first, into=part.into)


class Replayed:
    """Each matrix that was heard (runner.factory.heard) rounded with its errors carried on (runner.factory.rounding.replay);
    `others` rounds the rest. `named`: the tensors of the original; `cleaned`: see runner.factory.assembly, `Plan`. One
    calculation at a time on a card: it makes ten bytes of each byte read (the numbers in 32 bits, what they become, the levels, the
    bytes that come out, and a slice of all that when it is gone over again), while two other pieces hold what they read or what they
    write."""

    takes = 5
    # The squares there are at a time, of as many columns as a matrix has: three while its slices are gone over again, and what three
    # pieces have read of it (each less than a third of one).
    SQUARES = 4
    # Experts are computed as many at a time as this part of a card holds: the rest is for the pieces, and two matrices that hear the same
    # share all of it when they are in the same one.
    EXPERTS = 1 / 4

    def __init__(self, heard, others, named, cleaned):
        self.heard, self.others, self.named, self.cleaned = heard, others, named, cleaned
        self.group, self.recipe = heard.about.get('groups', {}), heard.about.get('recipe', {})
        self._carried, self._state = {}, {}

    def _squares(self, columns):
        return self.SQUARES * 4 * columns**2

    def aside(self, allowed):
        alone = [self.named[name].columns for name in self.group if name in self.named and self.heard.holds(f'together.{self.group[name]}')]
        return max(self._squares(max(alone, default=0)), int(self.EXPERTS * allowed) if self.recipe else 0)

    def _share(self, source, tokens):
        """How much of the mean of its diagonal is added for this matrix, of which so many tokens told."""
        every, words = self.cleaned
        return replay.share(words if source.name == self.heard.about.get('words') else every, source.columns, tokens)

    def _way(self, source, kind):
        """What this matrix is rounded with: (what the file holds of it, by name; the matrices whose experts make what it hears)."""
        if not replay.replays(kind.name):
            return (), ()
        made = matrices(self.recipe[source.name]) if self.recipe.get(source.name) else ()
        group = self.group.get(made[0] if made else source.name)
        for names in ((f'together.{group}',), (f'heard.{group}', f'routes.{group}')):
            if all(self.heard.holds(name) for name in names):
                return names, made
        return (), ()

    def weighs(self, source, kind):
        _, made = self._way(source, kind)
        own = source.per_slice * source.columns
        return 1 + sum(self.named[name].per_slice * self.named[name].columns for name in made) / own

    def aids(self, source, kind, first, stop):
        names, made = self._way(source, kind)
        found = [(one, 0, one.rows) for one in map(self.heard.source, names)]
        begin, end = first // source.per_slice, -(-stop // source.per_slice)
        return found + [(one, begin * one.per_slice, end * one.per_slice) for one in (self.named[name] for name in made)]

    def __call__(self, parts, aids):
        """`aids`: {(name, first, last): rows}."""
        if not parts:
            return
        with self._state.setdefault(parts[0].rows.device, threading.Lock()):
            for alike in self._alike(parts):
                self._round(alike, aids)

    def _alike(self, parts):
        """The parts, those that are rounded together put together: they hear the same, go to the same type, and hold the same
        experts. The more rows, the better a card is filled."""
        found = {}
        for at, part in enumerate(parts):
            source, (names, made) = part.source, self._way(part.source, part.kind)
            experts = (source.per_slice, part.first, part.stop) if source.per_slice < source.rows else ()
            found.setdefault((names, part.kind.name, experts) if names and not made else at, []).append(part)
        return found.values()

    def _round(self, parts, aids):
        import torch

        source, kind, card = parts[0].source, parts[0].kind, parts[0].rows.device
        names, made = self._way(source, kind)
        seen = {one.name: aids[one.name, first, stop] for one, first, stop in self.aids(source, kind, parts[0].first, parts[0].stop)}
        if not names:
            self.others(parts, aids)
        elif len(names) == 1:
            together, share = seen[names[0]].view(-1), self._share(source, self.heard.about['tokens'])
            squares = self.heard.small(names[0].replace('together.', 'squares.', 1)).view(-1).to(card)
            carried = lambda: replay.surely(lambda: whole(together, squares)[None], share)  # noqa: E731
            self._replay(parts, slice(None), *self._carried_on(card, (names[0], share), carried))
        else:
            read, routes = (seen[name] for name in names)
            called = _called(routes, source.rows // source.per_slice, read.shape[1])
            heard = lambda expert: read[called(expert)].float()  # noqa: E731
            if made:
                heard = self._through(self.recipe[source.name], heard, seen, parts[0].first // source.per_slice)
            counts = torch.tensor(self.heard.about['counts'], device=card).repeat_interleave(self.heard.about['length'])
            self._experts(parts, heard, lambda expert: counts[called(expert)])

    def _carried_on(self, card, name, make):
        """What a card keeps of the last group it computed, for the next piece of it."""
        kept, found = self._carried.pop(card, (None, None))
        if kept != name:
            found = None
            found = make()
        self._carried[card] = name, found
        return found

    def _replay(self, parts, rows, follow, left):
        """The same rows of each part, `follow` and `left` for each expert they hold. (Whatever the piece holds of a matrix, each row goes
        through the same products with the same others.)"""
        import torch
        from torch.nn import functional

        experts, columns, given, places, together, at = len(follow), parts[0].source.columns, [], [], [], 0
        for part in parts:
            own, source = part.rows[rows].float(), part.source
            before, after, some = 0, 0, [len(own) // experts]
            if source.per_slice == source.rows:
                before, after, some = replay.lots(part.first, len(own), source.rows)
            own = functional.pad(own, (0, 0, before, after)).view(experts, -1, columns)
            places.append(slice(at + before, at + own.shape[1] - after))
            at += own.shape[1]
            given.append(own)
            together += some
        made, _ = replay.round_replayed(parts[0].kind.name, torch.cat(given, 1).view(-1, columns), follow, left, together=together)
        size = parts[0].kind.row(columns)
        made = made.view(experts, -1, size)
        for part, place in zip(parts, places):
            part.into.view(-1, size)[rows] = made[:, place].reshape(-1, size)

    def _experts(self, parts, heard, counts):
        """The rows of some experts, by lots (runner.factory.original, `LOT`): by half as many as long as their squares have no room; one that
        the piece cuts, alone. `heard`: what gives what an expert heard, a token a line; `counts`: how much each of these tokens counts."""
        import torch

        source, card, first, last = parts[0].source, parts[0].rows.device, parts[0].first, parts[0].stop
        each, columns, lot, at = source.per_slice, source.columns, LOT, first
        while lot > 1 and lot * self._squares(columns) > self.EXPERTS * room.allowed(card):
            lot //= 2
        while at < last:
            stop = min(last, (at // each + 1) * each)
            if at % each == 0 and stop % each == 0:
                stop = min(last // each, (at // each // lot + 1) * lot) * each
            experts = range(at // each, -(-stop // each))

            def together(those=experts):
                made = torch.zeros(len(those), columns, columns, device=card)
                with quick():
                    for place, expert in enumerate(those):
                        each_counts = counts(expert)
                        numbers = heard(expert) * each_counts.sqrt()[:, None]
                        torch.mm(numbers.T, numbers, out=made[place]).div_(each_counts.sum())
                return made

            shares = [[self._share(source, len(counts(expert)))] for expert in experts]
            self._replay(parts, slice(at - first, stop - first), *replay.surely(together, torch.tensor(shares, device=card)))
            at = stop

    def _through(self, recipe, heard, seen, begin):
        """What gives, for an expert, what its last matrix hears: made of what its first ones hear (`heard`) as the engine makes it.
        `seen`: the rows of these, from the expert `begin` on."""
        import torch
        from torch.nn import functional

        what, *inside = recipe
        if what == 'MATRIX':
            each = self.named[inside[0]].per_slice
            rows = seen[inside[0]].view(-1, each, seen[inside[0]].shape[-1])
            return lambda expert: heard(expert) @ rows[expert - begin].float().T
        if what == 'PART':
            one, first, last = inside
            one = self._through(one, heard, seen, begin)
            return lambda expert: one(expert)[:, first:last]
        inside = [self._through(one, heard, seen, begin) for one in inside]
        if what == 'MUL':
            return lambda expert: inside[0](expert) * inside[1](expert)
        curve = {
            'SILU': functional.silu,
            'GELU': lambda x: functional.gelu(x, approximate='tanh'),
            'GELU_QUICK': lambda x: x * torch.sigmoid(QUICK * x),
            'RELU': torch.relu,
        }[what]
        return lambda expert: curve(inside[0](expert))


def _called(routes, experts, columns):
    """What gives the tokens an expert was called for. `routes`: the experts each token went to. For one that no text ever called, those
    of the whole layer, as many as say all there is to say of so many columns: what it would hear."""
    import torch

    order = routes.reshape(-1).int()
    # The tokens of each expert, one expert after another, and where those of each begin.
    tokens = order.argsort(stable=True) // routes.shape[1]
    starts = [0, *order.bincount(minlength=experts).cumsum(0).tolist()]
    some = torch.arange(0, len(routes), max(1, len(routes) // (2 * columns)), device=routes.device)

    def called(expert):
        own = tokens[starts[expert] : starts[expert + 1]]
        return own if len(own) else some

    return called
