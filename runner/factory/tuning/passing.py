"""A version read by the engine, and gone through backwards: what the engine finds at each cut of its calculation is kept as it reads; from the
last cut to the first, PyTorch does the few operations between two again, checked against what was kept, and goes back through them."""

import math

import torch

from runner.factory.engine import ANSWERS, Unknown, weight_name
from runner.factory.tuning.calculation import PRODUCT, ROUTED, VIEWS, Calculation, cuts
from runner.factory.tuning.matrix import Matrix, readable, tunable
from runner.factory.tuning.operations import OPERATIONS
from runner.factory.tuning.learning import TOKENS, WORDS
from runner.factory.tuning.products import NUMBERS, Routed, Through

# The types of ggml whose numbers can be read as they are.
KINDS = {0: 'f32', 1: 'f16', 26: 'i32', 27: 'i64', 30: 'bf16'}


class Memory:
    """The numbers of the calculation, as PyTorch has them: {what they lie in: all its numbers, one after another}."""

    def __init__(self):
        self.held = {}

    def read(self, seen):
        flat = self.held[seen.root]
        return flat.view(seen.shape) if seen.whole else flat.as_strided(seen.shape, seen.steps, flat.storage_offset() + seen.offset)

    def write(self, node, value):
        if node.whole:
            self.held[node.root] = value.reshape(-1)
        else:
            flat = self.held[node.root]
            self.held[node.root] = flat.as_strided_scatter(value, node.shape, node.steps, flat.storage_offset() + node.offset)


class Part:
    """The operations between two cuts. `entry`: the tensor that comes in; `out`: the one that goes out; `tuned`: the matrices, of those whose
    scales may move, that it goes through, and that no part before it does."""

    def __init__(self, nodes, entry, out, tuned):
        self.nodes, self.entry, self.out, self.tuned = nodes, entry, out, tuned


class Passing:
    """`model`: a version, open; `length`, `sequences`: the pieces it reads at a time; `aside`: its matrices that stay in its file, {name:
    where} (runner.factory.tuning.placing). `tuned`: the matrices whose scales may move, those every token goes through. (An expert hears too
    few to learn anything: on Qwen 4, 30 December 2026, the answers were no closer, for twice the time.)"""

    def __init__(self, model, length, sequences, aside=None):
        self.model, self.engine, self.length, self.sequences, self.aside = model, model.engine, length, sequences, aside or {}
        self._failed, self._rank, self._kept = None, 0, {}
        self._learn()

    def _learn(self):
        """Reads once to see what is computed, and sees what has to be kept of the readings to come."""
        model, calculation = self.model, Calculation(self.engine)
        model.open(self.length, sequences=self.sequences)

        def listen(node, ask):
            if ask:
                calculation.add(node)
            return False

        self._listening(listen)
        model.read(*([[1] * self.length] * self.sequences))
        if self._failed:
            raise self._failed
        found, self.tuned = {}, set()
        for node in calculation.nodes:
            if node.what in (PRODUCT, ROUTED) and node.sources[0].what == 'NONE' and readable(node.sources[0].type):
                name, seen = node.sources[0].name, node.sources[0]
                found[name] = seen
                if name in self.aside and node.card is None:
                    # (Of one that stays in its file, a card makes a copy each time: where the processor computes, there is none.)
                    raise Unknown(f'{name} : calculé par le processeur')
                if node.what == PRODUCT and tunable(seen.type):
                    self.tuned.add(name)
        last = calculation.nodes[-1]
        if last.name.encode() != ANSWERS:
            raise Unknown(f'réponses : {last.name}')
        nodes = calculation.follow(self.tuned, lambda what: what in OPERATIONS or what == ROUTED)
        self.matrices = {name: Matrix(name, seen, self.engine, self.aside.get(name)) for name, seen in found.items()}
        # The matrix that gives the words comes last, after a cut of its own: it goes apart (`learning.Answers`).
        words = max((rank for rank, node in enumerate(nodes) if node.what == PRODUCT and node.sources[0].name in self.matrices), default=0)
        places, begun = [], 0
        for at, one in cuts(nodes):
            # (A part has a matrix of its own, or it is the end of the one before.)
            if at == words or (at < words and any(node.what in (PRODUCT, ROUTED) for node in nodes[begun:at])):
                places.append((at, one))
                begun = at
        if not places or places[-1][0] != words:
            raise Unknown('la matrice des mots ne se détache pas du reste')
        self.words, self.tail = self.matrices[nodes[words].sources[0].name], nodes[words + 1 :]
        # (The matrix that gives the words stays as it is.)
        self.tuned.discard(self.words.name)
        self.last = places[-1][1]
        # (Before the first cut, nothing says yet what goes in: it begins at the numbers of the words, that no scale moves.)
        starts, before = [(0, None), *places], set()
        self.parts = []
        for (at, entry), (to, out) in zip(starts, starts[1:]):
            own = {node.sources[0].name for node in nodes[at:to] if node.what == PRODUCT} & self.tuned - before
            before |= own
            self.parts.append(Part(nodes[at:to], entry, out, own))
        # (The engine makes its copies from the file, that does not move.)
        model.moved = {name: self.matrices[name] for name in self.tuned if name in self.aside}
        self._plan(calculation)

    def _plan(self, calculation):
        """What to keep: after which operation, or before which when nothing computes it."""
        self.after, self.before, writers = {}, {}, {}
        computing = [node for node in calculation.nodes if node.what not in VIEWS]
        wanted = {node.rank: node for part in self.parts for node in part.nodes}
        cut = {part.out.rank for part in self.parts}
        for node in computing:
            if node.rank in wanted:
                own = [source for source, live in zip(node.sources, node.live) if source is not None and not live]
                own = [source for source in own if source.name not in self.matrices]
                if not node.whole and not any(live and source.root == node.root for source, live in zip(node.sources, node.live)):
                    # (What is written over in part: all of it.)
                    own.append(calculation.seen(node.root))
                for source in own:
                    writer = writers.get(source.root)
                    (self.after if writer is not None else self.before).setdefault(node.rank if writer is None else writer, []).append((node.rank, source))
            if node.rank in cut:
                self.after.setdefault(node.rank, []).append((None, node))
            writers[node.root] = node.rank

    def takes(self):
        """The bytes PyTorch takes of each card at the most, {its number: bytes}: what is kept of a reading there, and what the widest of the parts
        that go on there asks for."""
        kept, seen_ = {}, set()
        for at in (self.after, self.before):
            for rank, some in at.items():
                for _, seen in some:
                    # (Kept where the engine found it.)
                    card = self.engine.card(seen.here)
                    if card is not None and (rank, seen.key) not in seen_:
                        seen_.add((rank, seen.key))
                        kept[card] = kept.get(card, 0) + math.prod(seen.shape) * seen.size
        words = self.words.bytes.device.index
        widest = {words: 8 * self.words.columns * min(WORDS, self.words.rows) + 16 * TOKENS * self.words.rows}
        for part in self.parts:
            for card, asks in self._asks(part).items():
                widest[card] = max(widest.get(card, 0), asks)
        return {card: kept.get(card, 0) + widest.get(card, 0) for card in {*kept, *widest}}

    def _asks(self, part):
        """What going through a part takes of each card."""
        asks, held = {}, {}
        for node in part.nodes:
            if node.card is None:
                continue
            asks[node.card] = asks.get(node.card, 0) + 8 * math.prod(node.shape)
            if node.what in (PRODUCT, ROUTED) and node.sources[0].name in self.matrices:
                held.setdefault(node.card, {})[node.sources[0].name] = self.matrices[node.sources[0].name]
        for card, matrices in held.items():
            # (Of an ordinary matrix: its weights, how the loss follows them, and what one is made of the other by. Of experts, a few at a time.)
            sizes = [12 * one.rows * one.columns if one.experts == 1 else 6 * (NUMBERS + 2 * one.rows * one.columns) for one in matrices.values()]
            asks[card] += max(sizes) + sum(one.bytes.numel() * one.bytes.element_size() for one in matrices.values() if one.aside)
        return asks

    def _listening(self, function):
        def guarded(node, ask):
            try:
                return function(node, ask)
            except BaseException as error:  # noqa: BLE001 - raised once the engine is back: nothing crosses it
                self._failed = self._failed or error
                return False

        self.model.listener = guarded

    def read(self, pieces):
        """Has the engine read these pieces; what it finds at each cut is kept until the next reading."""
        self._rank, self._kept, self._failed, held = -1, {}, None, {}
        end = self.last.rank

        def keep(rank, sources):
            for wanted, seen in sources:
                place = rank, seen.key
                if place not in held:
                    if weight_name(seen.here.name) != seen.name:
                        raise Unknown(f'{seen.name} : un autre calcul')
                    held[place] = self.engine.numbers(seen.here, KINDS[seen.type]).clone()
                self._kept[wanted, seen.key] = held[place]

        def listen(node, ask):
            if ask:
                self._rank += 1
                if self._rank in self.before:
                    torch.cuda.synchronize()
                    keep(self._rank, self.before[self._rank])
                return self._rank in self.after
            keep(self._rank, self.after[self._rank])
            # (What follows the last cut is found here, not by the engine.)
            return self._rank < end

        self._listening(listen)
        # (What was written in the matrices is there before the engine reads them.)
        for card in range(torch.cuda.device_count()):
            torch.cuda.synchronize(card)
        self.model.read(*pieces)
        if self._failed:
            raise self._failed

    def _run(self, part, entry, pulls):
        """Does the operations of a part, each on the card where the engine did; gives the tensor that goes out. `pulls`: what each scale of
        the matrices that may move is told, added up there."""
        memory = Memory()
        if part.entry is not None:
            memory.held[part.entry.root] = entry.reshape(-1)
        for node in part.nodes:
            card = 'cpu' if node.card is None else torch.device('cuda', node.card)
            if node.what in (PRODUCT, ROUTED) and node.sources[0].name in self.matrices:
                name, source = node.sources[0].name, node.sources[1]
                matrix = self.matrices[name]
                matrix.bring(card)
                # (What no scale moves is followed too: the matrix it goes through has some.)
                heard = memory.read(source).to(card) if node.live[1] else self._kept[node.rank, source.key].float().requires_grad_()
                if node.what == ROUTED:
                    routes = self._kept[node.rank, node.sources[2].key]
                    value = Routed.apply(heard, routes.reshape(-1, routes.shape[-1]), matrix)
                else:
                    if name in self.tuned and name not in pulls:
                        pulls[name] = torch.zeros(matrix.first.shape, device=card)
                    value = Through.apply(heard, matrix, pulls.get(name))
            else:
                if not node.whole and node.root not in memory.held:
                    memory.held[node.root] = self._kept[node.rank, node.root].float().reshape(-1)
                values = []
                for source, live in zip(node.sources, node.live):
                    values.append(None if source is None else memory.read(source).to(card) if live else self._constant(node, source))
                value = OPERATIONS[node.what](node, *values)
            memory.write(node, value)
        return memory.read(part.out)

    def _constant(self, node, source):
        kept = self._kept[node.rank, source.key]
        return kept.float() if kept.is_floating_point() else kept

    def kept(self, seen):
        """What the engine found there."""
        return self._kept[None, seen.key]

    def back(self, told, learn):
        """Goes back from the last cut, where the loss follows each number so (`told`), to the first operation. `learn(name, pull)`: given how it
        follows each scale of a matrix, as soon as nothing before reads it."""
        pulls = {}
        for part in reversed(self.parts):
            entry = None if part.entry is None else self.kept(part.entry).detach().requires_grad_()
            with torch.enable_grad():
                self._run(part, entry, pulls).backward(told)
            told = None if entry is None else entry.grad
            for node in part.nodes:
                if node.sources and node.sources[0] is not None and node.sources[0].name in self.matrices:
                    self.matrices[node.sources[0].name].leave()
            for name in part.tuned:
                learn(name, pulls.pop(name))
