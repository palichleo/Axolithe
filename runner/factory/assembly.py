"""The file of a language model, its weights rounded by the cards, from what the converter of llama.cpp describes of it.

What to make is said by the application (`Plan`, a JSON file): the type of each tensor, the notes of the texts, the kind of
file it is called, and what it says of itself. The head of the file is the converter's, with these types.
"""

import dataclasses
import json
from pathlib import Path

from runner.factory import comparing, heard, room
from runner.factory.line import Line
from runner.factory.notes import Notes
from runner.factory.orders import Orders
from runner.factory.original import Stored, Tensor, part_of, units
from runner.factory.output import Output, forget
from runner.factory.rounders import Part, Plainly, Replayed
from runner.factory.rounding.types import Type, rounds
from runner.factory.tuning import tuner as tuning

# The types a tensor may be kept in: nothing to round, at most numbers of 32 bits written on 16.
HALVES = ('f16', 'bf16')
PLAIN = ('f32', *HALVES)
# What a matrix the plan forgot goes to: none stays in 16 bits unless it was meant to, and each is said.
FORGOTTEN = 'q8_0'


class Plan:
    """`types`: each tensor and its type (`kind`: that of one left out); `notes`: what the texts taught, or none; `marks`: (key,
    kind, value), what the file says of itself; `heard`: the file of a study (runner.factory.study), for the errors to be
    carried on, or none: it has its own notes; with it, `cleaned`: how much is added to the diagonal of what the texts say
    of how the columns of a matrix go together, [for every matrix, for the one that gives the words]; `judged`, when the original
    answered a few texts: what its answers are compared with once the file is whole (runner.factory.comparing, `beside`); `engine`: the
    folder of the engine the file learns with, from what the study kept of the answers, or none (runner.factory.tuning); `spared`: the
    bytes that stay free on its disk."""

    def __init__(self, path):
        said = json.loads(Path(path).read_text(encoding='utf-8'))
        # (The file is the same, compared or not, whatever room is left.)
        self.judged, self.spared = said.pop('judged', None), said.pop('spared', 0)
        self.types = {name: kind.lower() for name, kind in said['types'].items()}
        self.heard = heard.Heard(said['heard']) if said.get('heard') else None
        if self.heard and not self.heard.whole():
            # (Rounded without it, nothing would tell this file from one that was made with it.)
            raise ValueError(f'{said["heard"]} : ce qu’entendent les matrices de ce modèle n’y est pas, ou pas en entier')
        self.notes = Notes(said['notes']) if said.get('notes') else self.heard and heard.Notes(self.heard)
        self.marks, self.cleaned = said.get('marks', []), said['cleaned'] if self.heard else None
        self.engine = said.get('engine') if self.heard and self.heard.holds('answers.rests') else None
        self.rounded = {part_of(name) for name, kind in self.types.items() if kind.lower() not in PLAIN}
        self.said = json.dumps(said, sort_keys=True)

    def kind(self, source, say):
        """The type of this tensor. A matrix in 16 bits that the plan does not name goes to 8 when the plan rounds the same part of another
        layer: it was forgotten. Any other keeps its own: the engine may take it no other way. Both are said: `say('unnamed', (tensor,
        its type))`."""
        named, own = self.types.get(source.name), source.wanted.lower()
        if named and named not in (own, *PLAIN) and not rounds(named):
            raise ValueError(f'{source.name} : la carte n’arrondit pas à ce type, {named}')
        if named or source.rows < 2 or own not in HALVES:
            return named or own
        fits = source.columns % Type(FORGOTTEN).block == 0
        kind = FORGOTTEN if fits and part_of(source.name) in self.rounded else own
        say('unnamed', (source.name, kind))
        return kind

    def mark(self, writer):
        """Says in the head what this file is, before all the rest: it is found without reading a whole vocabulary."""
        add = {'str': writer.add_string, 'int': writer.add_uint32, 'bool': writer.add_bool}
        for key, kind, value in self.marks:
            add[kind](key, value)
        (pairs,) = writer.kv_data
        first = {key: pairs.pop(key) for key, *_ in self.marks}
        writer.kv_data = [first | pairs]


@dataclasses.dataclass
class Place:
    """Where a tensor goes in the file: what it is rounded to (`kind`; None: kept as it is), where it starts, the bytes of a
    row, and where the next one starts."""

    kind: object
    at: int
    row: int
    end: int


class Writing:
    """The work of the line (runner.factory.line): the rows rounded, and written in the order of the file. One piece is read,
    one rounded, one waits for its turn or is written."""

    at_once = 3

    def __init__(self, sources, places, output, rounder, say):
        self.sources, self.places, self.output, self.rounder, self.say = sources, places, output, rounder, say
        self.takes, self.aside, self.stop = rounder.takes, rounder.aside, output.stop
        self.first = self._after(output.noted) if output.noted else (0, 0)

    def _after(self, at):
        """The first row that is not wholly written when the file is up to this place; that of its calculation, when it is made
        with others. (What fills the end of a tensor goes with its last row.)"""
        for index, (source, place) in enumerate(zip(self.sources, self.places)):
            if at < place.end:
                return index, source.again(min((max(at, place.at) - place.at) // place.row, source.rows - 1))
        return len(self.places), 0

    def in_ram(self, index):
        """Kept as the converter computes it: by the processor, as it does."""
        return self.places[index].kind is None and not all(isinstance(unit, Stored) for unit in self.sources[index].units)

    def weighs(self, index):
        kind = self.places[index].kind
        return self.rounder.weighs(self.sources[index], kind) if kind else 1

    def aids(self, index, first, stop):
        kind = self.places[index].kind
        return self.rounder.aids(self.sources[index], kind, first, stop) if kind else ()

    def begin(self, part):
        index, row = self.first
        self.output.begin(self.places[index].at + row * self.places[index].row if index < len(self.places) else self.output.size, part)
        # (Gone on with: those of the time before are said too, whoever follows it sees all of them.)
        for done in range(index):
            self._is_written(done)

    def _span(self, pieces):
        """The bytes of the file these rows fill, up to the next ones."""
        (index, first, _), (last, _, stop) = pieces[0], pieces[-1]
        place = self.places[last]
        end = place.end if stop == self.sources[last].rows else place.at + stop * place.row
        return self.places[index].at + first * self.places[index].row, end

    def make(self, pieces, rows, aids, card):
        import torch

        start, end = self._span(pieces)
        made, parts = torch.zeros(end - start, dtype=torch.uint8, device=card), []
        for (index, first, stop), given in zip(pieces, rows):
            place = self.places[index]
            at = place.at + first * place.row - start
            into = made[at : at + (stop - first) * place.row]
            if place.kind:
                parts.append(Part(self.sources[index], place.kind, given, first, into))
            else:
                into.copy_(given.contiguous().view(torch.uint8).reshape(-1))
        self.rounder(parts, aids)
        return made

    def keep(self, pieces, made):
        self.output.put(self._span(pieces)[0], made)
        for index, _, stop in pieces:
            if stop == self.sources[index].rows:
                self._is_written(index)

    def _is_written(self, index):
        source, kind = self.sources[index], self.places[index].kind
        self.say('written', (source.name, kind.name if kind else source.wanted.lower()))


def described(writer):
    """The tensors of the converter's writer, as rows to read (runner.factory.original): (source, what the writer knows of it)."""
    (tensors,), seen = writer.tensors, {}
    for name, info in tensors.items():
        shape, columns, rows = tuple(info.shape), info.shape[-1], 1
        for side in shape[:-1]:
            rows *= side
        yield Tensor(name, shape, info.dtype.name, units(info.tensor, info.dtype.name, rows, columns, seen)), info
        info.tensor = None


def converted(writer, plan, say):
    """The tensors of the converter's writer, their places in the file, and its head: the writer's, with the types of the plan."""
    import gguf

    sources, kinds, sizes, (head,) = [], [], [], writer.fout
    for source, info in described(writer):
        kind = plan.kind(source, say)
        if kind != info.dtype.name.lower():
            info.dtype = next(one for one in gguf.GGMLQuantizationType if one.name.lower() == kind)
            info.nbytes = source.rows * Type(kind).row(source.columns)
        if kind in PLAIN:
            source.wanted, kind = info.dtype.name, None
        sources.append(source)
        kinds.append(kind and Type(kind))
        sizes.append(info.nbytes)
    writer.write_ti_data_to_file()
    writer.write_padding(head, head.tell())
    head.flush()
    at, places = head.tell(), []
    for source, kind, size in zip(sources, kinds, sizes):
        end = at + writer.ggml_pad(size, writer.data_alignment)
        places.append(Place(kind, at, size // source.rows, end))
        at = end
    return sources, places, Path(head.name).read_bytes()


def copied(original, plan, say):
    """The same, of an original that is already the engine's file (runner.factory.container)."""
    kinds = [Type(plan.kind(source, say)) for source in original.sources]
    sizes, starts, at = [source.rows * kind.row(source.columns) for source, kind in zip(original.sources, kinds)], [], 0
    for size in sizes:
        starts.append(at)
        at += -(-size // original.alignment) * original.alignment
    head, places = original.head(list(zip(original.sources, kinds, starts)), plan.marks), []
    for source, kind, size, start, end in zip(original.sources, kinds, sizes, starts, [*starts[1:], at]):
        kept = source.kept = kind.name in PLAIN or kind.name == source.wanted.lower()
        source.wanted = kind.name.upper() if kept else source.wanted
        places.append(Place(None if kept else kind, len(head) + start, size // source.rows, len(head) + end))
    return original.sources, places, head


def written(made, path, plan, cards, say):
    """Writes the file (`made`: what `converted` or `copied` gives of it), has it learn from the answers of its original, and compares its own
    with them, when they are known. Stopped, even then, the same work goes on from there. Gives what it took."""
    took = room.again(lambda: _assembled(*made, path, plan, cards, say))
    # (Whatever happens to this program while the engine answers in it, the file is whole.)
    say('made', str(path))
    if plan.judged:
        say('compared', (0, 0))
    if plan.engine:
        asked = Orders()
        try:
            took |= tuning.tuned(path, plan, cards, say, lambda: asked('learn_until'))
        except Exception as error:  # noqa: BLE001 - the file is whole: that it could not learn takes nothing from it
            say('unlearnt', str(error))
    if plan.judged and 'compared' not in took:
        try:
            took['compared'] = room.again(lambda: comparing.beside(path, plan.judged, cards, say))
        except Exception as error:  # noqa: BLE001 - the file is whole: that it could not answer takes nothing from it
            say('uncounted', str(error))
    forget(path)
    return took


def _assembled(sources, places, head, path, plan, cards, say):
    """`say('written', (tensor, type))`: called as each is on the disk."""
    output, rounder = Output(path, head, places[-1].end, plan.said, plan.spared), Plainly(plan.notes)
    if plan.heard:
        rounder = Replayed(plan.heard, rounder, {source.name: source for source in sources}, plan.cleaned)
    work = Writing(sources, places, output, rounder, say)
    line = Line(sources, work, cards, work.first)
    try:
        line.run()
    finally:
        output.close()
    return line.said() | {'writing': round(output.writing.seconds, 2), 'written': output.size}
