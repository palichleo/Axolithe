"""The study of an original: what the texts teach of it, and what each type would cost its answers.

A version of it that the cards hold reads texts, and what its matrices hear goes to a file (runner.factory.hearing). The
original is judged on some of its rows: how far each type would move what comes out of each matrix
(runner.factory.judging). Then each is moved so while the version reads, to see how much the answers move
(runner.factory.probing). The application makes of the two what a type costs, and chooses.

Each thing found is noted at once, a line each: stopped, even by force, the same work begun again does only the rest.
"""

import functools
import hashlib
import json
import math
import os
import threading
from pathlib import Path

from runner.factory import comparing, gauging, heard, room, whole
from runner.factory.disk import Clock
from runner.factory.engine import Engine, Model, Unknown
from runner.factory.hearing import Hearing
from runner.factory.judging import Judge, candidates
from runner.factory.line import Line, Stopped
from runner.factory.original import sampled
from runner.factory.probing import Probing
from runner.factory.rounding.replay import Unfit
from runner.factory.rounding.types import BLOCKS
from runner.factory.shaping import Shapes
from runner.factory.tuning import lessons
from runner.factory.weighing import SETS, Weighing, heavy

# The pieces of each kind of text a whole version is read on, at the least.
WHOLE = 4
# How things are measured: a study begun otherwise is not gone on with.
LAW = 2
# The numbers of a tensor that are judged, at the least, each of its experts having its part: the ratios between types hold
# then to a hundredth.
JUDGED = 1 << 23


class Asked:
    """What is asked, a JSON file. `engine`: the folder of the engine; `model`: the version of the original that reads, and `card`, its
    own when it goes whole on one; `texts`: [{`kind`, `path`, `share`}], how much each kind counts in all; `length`: the tokens of a
    piece; `unsettled`: the first ones of each, that say nothing of the answers; `tensors`: those whose type can be chosen, any matrix
    when it does not say; `apart`: of these, the tables that stay on the disk, measured beside the others (runner.factory.weighing);
    `cleaned` and `spared`: those of the plans to come (runner.factory.assembly, `Plan`). The files to write: `heard`, what
    the matrices hear (runner.factory.heard); `notes`, the part of it that `llama-quantize` reads; `found`. And `judged`, when what
    reads is the original itself: {`texts`: [{`kind`, `path`}], that the study does not read, `answers`: where its answers to them
    go}, for its versions to come (runner.factory.comparing). And `versions`, once what each matrix costs is known: those to be read whole,
    {name: {matrix: [type, the part of its energy that is left]}} (runner.factory.whole). `only_heard`: nothing but `heard` is wanted, for
    one more version of an original that was studied. `lessons`: where what the original answered goes, for its versions to learn from
    (runner.factory.tuning.lessons)."""

    def __init__(self, path):
        said = json.loads(Path(path).read_text(encoding='utf-8'))
        self.engine, self.model, self.card, self.length = said['engine'], said['model'], said.get('card'), said['length']
        self.texts = [(one['kind'], Path(one['path']).read_text(encoding='utf-8')) for one in said['texts']]
        self.shares, self.unsettled = [one['share'] for one in said['texts']], said['unsettled']
        self.heard, self.notes, self.found = said['heard'], said['notes'], said['found']
        self.tensors, self.cleaned, self.judged = said.get('tensors'), said['cleaned'], said.get('judged')
        self.apart, self.versions, self.spared = said.get('apart', []), said.get('versions', {}), said.get('spared', 0)
        self.only_heard, self.lessons = said.get('only_heard', False), said.get('lessons')
        # What tells this work from another, wherever its files are.
        texts = [(kind, hashlib.sha256(text.encode()).hexdigest(), share) for (kind, text), share in zip(self.texts, self.shares)]
        work = Path(self.engine).name, os.path.getsize(self.model), texts, self.length, self.unsettled, self.tensors, self.cleaned, BLOCKS, LAW
        self.mark = hashlib.sha256(json.dumps(work).encode()).hexdigest()


class Found:
    """What is found so far, for this very work (`mark`): {tensor: what} for each sort of thing."""

    def __init__(self, path, mark):
        self.path, self._state, self.things = Path(path), threading.Lock(), {}
        try:
            lines = [json.loads(line) for line in self.path.read_text(encoding='utf-8').splitlines(keepends=True) if line.endswith('\n')]
            if lines and lines[0] == {'mark': mark}:
                for line in lines[1:]:
                    self._hold(**line)
                return
        except (OSError, ValueError, TypeError):
            pass
        self.things = {}
        self.path.write_text(json.dumps({'mark': mark}) + '\n', encoding='utf-8')

    def _hold(self, sort, tensor, found):
        self.things.setdefault(sort, {})[tensor] = found

    def of(self, sort):
        return self.things.get(sort, {})

    def note(self, sort, tensor, found):
        with self._state:
            self._hold(sort, tensor, found)
            with open(self.path, 'a', encoding='utf-8') as lines:
                lines.write(json.dumps({'sort': sort, 'tensor': tensor, 'found': found}) + '\n')


class Judging:
    """The work of the line (runner.factory.line): the rows given to who judges their tensor."""

    # One piece is read while another is judged.
    at_once = 2
    # What is read, its numbers in 32 bits, and three times as much for the sums made of them.
    takes = 12

    def __init__(self, sources, notes, note):
        self.sources, self.notes, self.note = sources, notes, note
        self.judges, self.left = {}, {}
        self._state, self.stopped = threading.Lock(), False

    def aside(self, _):
        return 0

    def in_ram(self, _):
        return False

    def weighs(self, _):
        return 1

    def aids(self, *_):
        return ()

    def begin(self, part):
        pass

    def stop(self):
        self.stopped = True

    def _judge(self, index):
        with self._state:
            if index not in self.judges:
                source = self.sources[index]
                asked = source.name, source.rows // source.per_slice, source.columns
                self.judges[index] = Judge(source, self.notes.of(*asked), self.notes.means(*asked), self.notes.calls(*asked))
                self.left[index] = source.rows
            return self.judges[index]

    def make(self, pieces, rows, _aids, _card):
        for (index, first, _), given in zip(pieces, rows):
            self._judge(index).add(given, first)

    def keep(self, pieces, _):
        if self.stopped:
            raise Stopped
        for index, first, stop in pieces:
            with self._state:
                self.left[index] -= stop - first
                judge = None if self.left[index] else self.judges.pop(index)
            if judge:
                self.note(self.sources[index].name, judge.errors(), judge.bell)


def study(sources, asked, cards, say):
    """`sources`: the tensors of the original (runner.factory.original); `say(what, one)`: called as things are found, and to say that this
    engine is not one the cards can work with. What is found is in the two files; says what it took, in seconds."""
    try:
        return _study(sources, asked, cards, say)
    except Unknown as error:
        say('unknown', str(error))
        raise


def _study(sources, asked, cards, say):
    chosen = [one for one in sources if one.weights and (asked.tensors is None or one.name in asked.tensors)]
    rounded = [one for one in chosen if one.rows > 1 and candidates(one.columns)]
    shapes = {one.name: (one.columns, one.rows // one.per_slice, one.rows) for one in rounded}
    file, clocks = heard.Heard(asked.heard), {name: Clock() for name in ('hearing', 'judging', 'gauging', 'answering', 'probing', 'reading')}
    if file.about.get('mark') != asked.mark:
        heard.forget(asked.heard)
        file = heard.Heard(asked.heard)

    def hear(model, pieces):
        if not file.whole():
            with clocks['hearing'], heard.Writer(file, asked.spared) as writer:
                _hear(model, shapes, pieces, cards, writer, asked, say)
        if asked.lessons and not os.path.exists(asked.lessons) and file.holds('answers.rests'):
            lessons.noted(file, asked.lessons)

    if asked.only_heard:
        if not file.whole() or _unlearnt(asked):
            with Model(Engine.of(asked.engine), asked.model, card=asked.card) as model:
                hear(model, [model.pieces(text, asked.length) for _, text in asked.texts])
        return {name: round(clock.seconds, 2) for name, clock in clocks.items()}
    found = Found(asked.found, asked.mark)
    answered = not asked.judged or os.path.exists(asked.judged['answers'])
    versions = {name: types for name, types in asked.versions.items() if name not in found.of('whole')}
    if not file.whole() or _unlearnt(asked) or _left(file, found) or not answered or versions:
        with Model(Engine.of(asked.engine), asked.model, card=asked.card) as model:
            pieces = [model.pieces(text, asked.length) for _, text in asked.texts]
            hear(model, pieces)
            with clocks['judging']:
                _judge(rounded, file, found, cards, say)
            with clocks['gauging']:
                _gauge(rounded, file, found, cards, asked, say)
            if not answered:
                with clocks['answering']:
                    judged, _ = comparing.cut(model, asked.judged['texts'], asked.length)
                    comparing.noted(model, judged, asked.judged['answers'], cards[asked.card or 0])
            with clocks['probing']:
                _probe(model, pieces, rounded, file, found, cards, asked, say)
            if versions:
                with clocks['reading']:
                    _read_whole(model, pieces, versions, rounded, file, found, cards, asked, say)
    heard.Notes(file).write(asked.notes, [kind for kind, _ in asked.texts], asked.length)
    return {name: round(clock.seconds, 2) for name, clock in clocks.items()}


def _hear(model, wanted, pieces, cards, writer, asked, say):
    writer.say({'mark': asked.mark})
    # As much for each kind as its share says, however long its texts are: 1 for a token, on average.
    shares, count = sum(share for share, kind in zip(asked.shares, pieces) if kind), sum(map(len, pieces))
    counted = [(piece, share / shares * count / len(kind)) for share, kind in zip(asked.shares, pieces) for piece in kind]
    Hearing(model, wanted, cards, asked.unsettled).hear(counted, writer, say)
    writer.say({'whole': True})


def _judge(sources, file, found, cards, say):
    left = [sampled(one, JUDGED) for one in sources if one.name not in found.of('errors')]

    def note(name, errors, bell):
        found.note('errors', name, errors)
        say('judged', (name, bell[0], bell[1].tolist()))

    if left:
        Line(left, Judging(left, heard.Notes(file), note), cards).run()


def _gauge(sources, file, found, cards, asked, say):
    """What carrying the errors on gains, on a few matrices."""
    card, groups, words = max(cards, key=room.hold), gauging.gauged(file), file.about['words']
    for one in sources:
        if file.about['groups'].get(one.name) in groups and one.name not in found.of('gains'):
            try:
                gains = gauging.gains(one, file, asked.cleaned[one.name == words], card)
            except Unfit:
                # (Rare tokens carry nearly all it hears, and they are in the texts kept apart: the others say nothing of it.)
                gains = {}
            found.note('gains', one.name, gains)
            say('gains', (one.name, gains))


def _unlearnt(asked):
    """Is what the original answered still to be put apart?"""
    return bool(asked.lessons) and not os.path.exists(asked.lessons)


def _left(file, found):
    """Whether what the answers lose is still to be found, of a matrix the texts went through or of all of them
    (runner.factory.weighing)."""
    through, errors, moves = _through(file), found.of('errors'), found.of('moves')
    return any(name in through - {*moves} for name in errors) or heavy(errors, moves, found.of('curves')) or not found.of('levels')


def _through(file):
    """The matrices the texts went through."""
    return {*file.about['groups'], *file.about['recipe'], *file.about['tables']}


def _moving(sources, file, found, cards, asked, needs):
    """What it takes to move matrices: {matrix: {type: the energy it adds}} for those the texts went through; how large the errors of the
    weights of one are for that; the card where to compare: the one the answers are given on when it has that room, else the one that
    has most; and where the errors of a rounding go (runner.factory.shaping)."""
    through, notes, those = _through(file), heard.Notes(file), {one.name: one for one in sources}
    errors = {name: some for name, some in found.of('errors').items() if name in through}
    shapes = Shapes(file, asked.cleaned[0])

    @functools.cache
    def brought(name):
        """What comes out of this matrix for a token, were the errors of its weights all of one."""
        one, squares, calls = those[name], notes.of(name), notes.calls(name)
        if shapes.knows(name):
            return one.per_slice * shapes.brings(name)
        return one.columns if squares is None else one.per_slice * float((squares.sum(1) * calls).sum())

    first = cards[asked.card or 0]
    card = first if room.hold(first) >= needs else max(cards, key=room.hold)
    return errors, lambda name, kind: math.sqrt(errors[name][kind] / max(brought(name), 1e-30)), card, shapes


def _probe(model, pieces, sources, file, found, cards, asked, say):
    """What the answers lose for each matrix, then for all of them."""
    if not _left(file, found):
        return
    errors, large, card, shapes = _moving(sources, file, found, cards, asked, Probing.needs(asked.length, model.words))
    texts = dict(zip([kind for kind, _ in asked.texts], pieces))
    weighing = Weighing(model, texts, errors, large, card, asked, found, lambda *told: say('probed', told), shapes)
    weighing.run()
    say('floor', weighing.floor)


def _read_whole(model, pieces, versions, sources, file, found, cards, asked, say):
    """What these versions lose, and next to nothing, each read at once, on pieces the matrices were not probed on."""
    errors, large, card, shapes = _moving(sources, file, found, cards, asked, 0)
    # (One of each kind, then another, past those the matrices were probed on; as many as the shortest kind has.)
    turns = range(SETS, max(SETS + 1, min(map(len, pieces))))
    texts = [(kind, some[turn % len(some)]) for turn in turns for (kind, _), some in zip(asked.texts, pieces)]
    known = {name: {one: how for one, how in types.items() if how[0] in errors.get(one, {})} for name, types in versions.items()}
    known |= whole.floor(errors)
    read = whole.read(model, texts, WHOLE * len(pieces), known, large, card, lambda *told: say('whole', told), shapes)
    for name, one in read.items():
        found.note('whole', name, one)
