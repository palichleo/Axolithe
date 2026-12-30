"""A version, whole on the disk, learns from the answers that were kept while its original was studied (runner.factory.tuning.lessons), once over
them, or until it is told to stop; as soon as it is written, or whenever it is asked. Its file is only touched at the end, and only if it gained by
it: on texts that no one learnt from, beside answers that were noted apart (runner.factory.comparing)."""

import gc
import itertools
import json
import math
import time
from pathlib import Path

import torch

from runner.factory import comparing, container, room
from runner.factory.engine import Engine, Model, Unknown
from runner.factory.hearing import quick
from runner.factory.orders import Orders
from runner.factory.tuning.learning import Answers, Learner
from runner.factory.tuning.lessons import AT_ONCE, Lessons
from runner.factory.tuning.passing import Passing
from runner.factory.tuning.placing import Version

# The steps it takes to go as far as it may in one (runner.factory.tuning.learning, `REACH`). Then it goes slower and slower, as one over the
# square root of the steps: half as far after three times so many of these.
WARM, SLOWER = 5, 30
# It learns for so many times as long as it takes to see what it gained.
LOOKS = 4


class Tuner:
    """`model`: the version, open; `aside`: its matrices that stay in its file (`Passing`). `until()`: the step it is asked to stop at, now that it
    learns; None: where it stops by itself (`Gains.ends`)."""

    def __init__(self, model, lessons, until, aside=None):
        self.lessons, self.passing, self.until = lessons, Passing(model, lessons.length, AT_ONCE, aside), until
        self.answers = Answers(self.passing)
        self.learner = Learner({name: self.passing.matrices[name] for name in self.passing.tuned})

    def _read(self, ranks):
        """Gives how far the answers to these pieces are from those of the original, how that follows what the last cut gives, and how much
        each token counts."""
        pieces, known, counts = self.lessons.of(ranks, self.answers.card)
        self.passing.read(pieces)
        heard = self.passing.kept(self.passing.last)
        far, told = self.answers.pull(heard.view(-1, heard.shape[-1]).to(self.answers.card), known, counts)
        return far, told.view_as(heard).to(heard.device), counts

    def loss(self):
        """How far the version is from its original on the pieces it does not learn from."""
        lost = counted = 0
        for ranks in itertools.batched(self.lessons.apart, AT_ONCE):
            far, _, counts = self._read(ranks)
            lost, counted = lost + float((far * counts).sum()), counted + float(counts.sum())
        return lost / counted

    def _step(self, step, ranks):
        _, told, counts = self._read(ranks)
        tokens, part = float(counts.sum()), min(1, step / WARM) / math.sqrt(1 + step / SLOWER)
        self.passing.back(told, lambda name, pull: self.learner.step(name, pull / tokens, part))

    def learn(self, say):
        """Learns, and keeps the best it was. `say('learnt', where it is)`: after each step (`Gains.told`). Gives what it gained."""
        clock = time.monotonic
        before = clock()
        gains = self.lessons.gains(self.loss())
        begun = seen = clock()
        look = begun - before

        def over():
            asked = self.until()
            return step >= min(gains.ends if asked is None else asked, gains.most)

        for step, ranks in enumerate(self.lessons, 1):
            self._step(step, ranks)
            if over() or clock() - seen >= LOOKS * look:
                before = clock()
                self.learner.on_average()
                if gains.add(step, self.loss()):
                    self.learner.hold()
                self.learner.on_their_way()
                seen = clock()
                look = seen - before
            say('learnt', gains.told(step, (clock() - begun) / step))
            if over():
                break
        self.learner.settle()
        return gains.best


class Asked:
    """What is asked, a JSON file. `engine`: the folder of the engine the version learns with; `lessons`: what its original answered
    (runner.factory.tuning.lessons), or none: it is only judged; `judged`, when the original could answer a few texts itself: what the answers of
    the version are compared with (runner.factory.comparing, `beside`)."""

    def __init__(self, path):
        said = json.loads(Path(path).read_text(encoding='utf-8'))
        self.engine, self.lessons, self.judged = said['engine'], said.get('lessons'), said.get('judged')


def learnt(path, asked, cards, say):
    """Has the version written there learn, and compares its answers with those of its original, when they are known. Gives what it gained and what
    it makes of them; `say('unlearnt', (why, what))` when it could not learn: 'memory', or 'engine', that does what this does not know, or 'else'.
    The version is as good as it was, whatever happens."""
    took = {}
    if asked.lessons:
        orders = Orders()
        try:
            took = tuned(path, asked, cards, say, lambda: orders('learn_until'))
        except Exception as error:  # noqa: BLE001 - said, and the version stays as it was
            why = 'engine' if isinstance(error, Unknown) else 'memory' if room.lacked(error) == 'memory' else 'else'
            say('unlearnt', (why, str(error)))
    if asked.judged and 'compared' not in took:
        try:
            took['compared'] = room.again(lambda: comparing.beside(path, asked.judged, cards, say))
        except Exception as error:  # noqa: BLE001 - the same
            say('uncounted', str(error))
    return took


# (PyTorch keeps nothing of the ways back when it is told so, as the converter does: learning needs them.)
@torch.inference_mode(False)
def tuned(path, asked, cards, say, until):
    """Tunes the version written there. `until`: as in `Tuner`. Gives the part of the way to its original that it made (`learnt`), and what it
    makes now of its answers, when they are known (`compared`). When the cards have no room for all of it, a part stays in its file; more of
    it each time the room runs out all the same."""
    lessons = Lessons(asked.lessons)
    version = Version(path, AT_ONCE * lessons.length)
    work = version.work
    while True:
        free = room.together(cards, version.in_ram)
        place = version.place(free, work)
        if place is None:
            raise MemoryError(f'il faut {version.on_cards + work} octets sur les cartes pour apprendre, il y en a {sum(free.values())}')
        try:
            return _tuned(path, asked, lessons, (version, place, free), cards, say, until)
        except (MemoryError, RuntimeError) as error:
            if room.lacked(error) != 'memory':
                raise
            work = version.more(work, error)
        gc.collect()
        torch.cuda.empty_cache()


def _tuned(path, asked, lessons, how, cards, say, until):
    """`how`: what it takes, where it lies, and what the cards had before."""
    version, place, free = how
    with quick(), Model(Engine.of(asked.engine), path, card=place.card and place.card.index, aside=place.like) as model:
        # (Looked at before anything long: what PyTorch will take of the cards beside the engine.)
        needs = Passing(model, lessons.length, AT_ONCE, place.aside).takes()
        version.fits(needs, place, free, room.together(cards, version.in_ram))
        card = place.card or max(cards, key=lambda one: room.card(one)[0])
        before = after = asked.judged and comparing.answering(model, asked.judged, card, say)
        say('learnt', lessons.gains(1.0).told(0, 0.0))
        tuner = Tuner(model, lessons, until, place.aside)
        # (What is left is ours: past it, PyTorch refuses.)
        room.together(cards)
        gained, matrices = tuner.learn(say), tuner.learner.tuned
        # (What it took to learn is given back.)
        del tuner
        gc.collect()
        if gained and asked.judged:
            after = comparing.answering(model, asked.judged, card, say)
            gained = max(0.0, 1 - comparing.far(after) / (comparing.far(before) or 1))
        if gained:
            container.rewritten(path, {name: one.written for name, one in matrices.items()})
        else:
            after = before
        # (Its matrices lie in the memory of the engine: nothing of them is held once it is gone.)
        del matrices
        gc.collect()
    return {'learnt': gained} | ({'compared': after} if asked.judged else {})
