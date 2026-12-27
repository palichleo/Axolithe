"""A creation made while a chat model stays open: whether it is the shortest way (`place`), and the room it then
keeps to (`room`). What it promises: never more of the card nor of the RAM than it said, never longer than the usual way
would have been, and an error of its own (`Short`) when that is not enough: the application then closes the chat model
and makes the same creation as it always did."""

from contextlib import contextmanager
import os
import sys
import time

from runner import hardware, placement, speeds
from runner.models import pieces
from runner.registry import fields, number, pipeline, text, validate_job

GiB = 1024**3


class Short(RuntimeError):
    """The room left beside the chat model was not enough, or not worth it."""


class Watch:
    """The choice made before a creation, made again while it is: it goes on beside the chat model for as long as what
    is left of it is shorter than the usual way (`away`, seconds), whatever it took so far. A card filled to the last
    megabyte, whose memory the system lends from the RAM, was seen to take minutes for a pass of one second (27/12).

    What is left: the passes to come, each as long as the last one or as the one that is not over yet; of a stage that
    does not count its passes, as long again as it has lasted. (27/12: judged by the time it took, a picture was thrown
    away one second before its end, because the chat model had answered meanwhile.)"""

    def __init__(self, away):
        self.away, self.since = away, time.perf_counter()
        self.stage, self.step, self.lasted, self.left = None, None, 0.0, 1

    def __call__(self):
        self._judge(self.left * max(self.lasted, time.perf_counter() - self.since))

    def _judge(self, seconds):
        if seconds > self.away:
            raise Short(f'{seconds:.0f} s left beside the chat model, {self.away:.0f} s in all without it')

    def told(self, data):
        """A stage begins, or one of its passes is over."""
        now, stage, step, total = time.perf_counter(), data.get('stage'), data.get('step'), data.get('total')
        counted = isinstance(step, int) and isinstance(total, int)
        if not counted and stage == self.stage:
            return
        # (The first pass of a stage lays its weights: it says nothing of the others. What comes after the last one is
        # a stage of its own.)
        follows, left = counted and stage == self.stage and self.step == step - 1, total - step if counted else 0
        self.lasted, self.left = (now - self.since if follows and left else 0.0), max(1, left)
        self.stage, self.step, self.since = stage, step if counted else None, now
        self._judge(left * self.lasted)


def _ram(module, chat_locked=0.0, chat_mapped=0.0):
    """The RAM a creation may use now (placement.Ram, without its disk): what is available, with what the engine holds
    itself between two creations, above what this family leaves to the others. What the chat model reads in its own file
    (`chat_mapped`) is said available by the system: taken, the model would read it from the disk again."""
    import psutil
    from runner.models import residency

    memory = psutil.virtual_memory()
    own = sum(arena.size for arena in residency.RESIDENCY.arenas.values())
    free = max(0.0, (memory.available + own) / GiB - module.RAM_RESERVE_GIB - chat_mapped)
    locked = min(free, max(0.0, memory.total * residency.PIN_SHARE / GiB - chat_locked))
    return placement.Ram(locked, free - locked, 0.0)


def _held():
    residency = sys.modules.get('runner.models.residency')
    return frozenset(residency.RESIDENCY.arenas) if residency is not None else frozenset()


def _pieces(module, job):
    """`module.pieces` for placement.choose: the files named as the RAM names them."""
    named = {role: os.path.abspath(path) for role, path in job['components'].items()}
    return lambda free: module.pieces(dict(job, components=named), free)


def place(params, config):
    """Where this creation is made while the chat model is open: beside it, on which card, within what; or `away`, the
    model closed first. `way` is None when it cannot be told: the family does not say what it asks, or was never seen
    on the usual card or on the one the engine is on. Nothing is taken on a card, nothing is read but headers."""
    fields(params, ('job', 'cards', 'chat'), label='place request')
    job, cards, chat = params['job'], params['cards'], params['chat']
    validate_job(job)
    pieces.declare(job['components'], job.get('pieces'))
    if not isinstance(cards, list) or not cards:
        raise ValueError('Invalid cards')
    for card in cards:
        fields(card, ('id', 'freeGiB', 'heldGiB'), label='card')
        text(card['id'], 'card')
        for name in ('freeGiB', 'heldGiB'):
            number(card[name], name, 0, 4096)
    names = ('lockedGiB', 'mappedGiB', 'leavesSeconds', 'returnsSeconds')
    fields(chat, (*names, 'answered'), label='chat model')
    if type(chat['answered']) is not bool:
        raise ValueError('Invalid answered')
    for name in names:
        number(chat[name], name, 0, 10**6)
    module, unknown = pipeline(job['pipeline']), dict(way=None)
    if not hasattr(module, 'pieces') or module.pieces(job, 0) is None:
        return unknown
    learnt = speeds.load(config)
    if chat['answered'] and speeds.unlearn(learnt):
        speeds.save(config, learnt)
    given, torch = hardware.given_card(), sys.modules.get('torch')
    running = torch is not None and hasattr(torch, 'cuda') and torch.cuda.is_initialized()
    here = next((card['id'] for card in cards if len(cards) == 1 or given == ('uuid', card['id'])), None)
    found, doubt = [], 0.0
    for card in cards:
        known = speeds.known(learnt, card['id'], job['pipeline'])
        if known is None:
            found.append(None)
            continue
        of_card, of_family = known
        # What the libraries take of a card once they are on it; there already, what the engine holds is its own.
        own = torch.cuda.memory_reserved() / GiB if running and card['id'] == here else -of_card.get('context', 0.0)
        doubt = max(doubt, of_family.get('doubt', 0.0))
        found.append(
            placement.Card(
                max(0.0, card['freeGiB'] + own), of_card['link'], of_card['plain'], of_family['speed'],
                of_family.get('ratio', 1.0), of_family.get('beside', 1.0),
            )
        )
    if found[0] is None or (here is not None and found[[card['id'] for card in cards].index(here)] is None):
        return unknown
    ram = _ram(module, chat['lockedGiB'], chat['mappedGiB'])
    ram = placement.Ram(ram.locked, ram.beside, learnt['disk'])
    tenant = placement.Chat(
        tuple(card['heldGiB'] for card in cards),
        chat['lockedGiB'],
        chat['mappedGiB'],
        chat['leavesSeconds'],
        chat['returnsSeconds'],
    )
    chosen = placement.choose(_pieces(module, job), found, ram, tenant, doubt, _held())
    if chosen is None:
        return unknown
    where, seconds, away = chosen
    told = dict(seconds=round(seconds, 1), awaySeconds=round(away, 1))
    if where is None:
        return dict(told, way='away')
    needs = dict(
        vramGiB=round(found[where].free, 3),
        lockedGiB=round(ram.locked, 3),
        ramGiB=round(ram.locked + ram.beside, 3),
        awaySeconds=round(away, 1),
    )
    return dict(told, way='beside', card=cards[where]['id'], needs=needs)


@contextmanager
def room(limits):
    """The creation inside keeps to `limits` (the `needs` of `place`); gives the Watch its passes are told to. Without
    limits, nothing changes."""
    if limits is None:
        yield None
        return
    from runner.models import pool
    from runner.models.residency import RESIDENCY

    pool.watch = Watch(limits['awaySeconds'])
    hardware.limit = int(limits['vramGiB'] * GiB)
    RESIDENCY.limits = int(limits['lockedGiB'] * GiB), int(limits['ramGiB'] * GiB)
    try:
        yield pool.watch
    finally:
        hardware.limit = RESIDENCY.limits = pool.watch = None


class Lesson:
    """What a creation teaches, for the next ones to be calculated (runner.speeds). `limits`: the room of one made
    beside a chat model, None for one that has its card to itself."""

    def __init__(self, module, job, config, limits=None):
        self.module, self.job, self.config, self.limits, self.marks = module, job, config, limits, []
        self.ready = hasattr(module, 'pieces')
        torch = sys.modules.get('torch')
        self.before = None
        if self.ready and torch is not None and not torch.cuda.is_initialized():
            self.before = hardware.device_memory()

    def begin(self, torch):
        if not self.ready or torch is None or not torch.cuda.is_available():
            self.ready = False
            return
        from runner.models import residency

        self.free = (hardware.free_bytes(torch) + torch.cuda.memory_reserved()) / GiB
        after = hardware.device_memory() if self.before else None
        self.context = max(0.0, self.before[0] - after[0]) / GiB if after else None
        self.ram, self.held = _ram(self.module), _held()
        self.read = tuple(residency.READ)
        self.began = time.perf_counter()

    def told(self, data):
        if self.ready and isinstance(data.get('step'), int):
            self.marks.append((data.get('stage'), data['step'], time.perf_counter()))

    def end(self, torch, given_up=False):
        """Never worth the creation: what goes wrong here teaches nothing, and says nothing. `given_up`: begun beside
        the chat model for nothing, it costs the time it took and the usual way after it."""
        if not self.ready:
            return
        try:
            from runner.models import residency

            seconds = time.perf_counter() - self.began
            if self.limits is not None:
                self._beside(torch, seconds + (self.limits['awaySeconds'] if given_up else 0.0))
                return
            pieces = _pieces(self.module, self.job)(self.free)
            if not pieces:
                return
            read, reading = (now - before for now, before in zip(residency.READ, self.read))
            disk = read / GiB / reading if read > GiB and reading > 0 else None
            found, card = speeds.load(self.config), 'GPU-' + str(torch.cuda.get_device_properties(0).uuid)
            seen = self.marks, seconds, self.free, self.ram, speeds.link(torch), disk, self.held
            speeds.learn(found, card, self.job['pipeline'], pieces, *seen)
            if self.context is not None:
                found['cards'][card]['context'] = round(self.context, 3)
            speeds.save(self.config, found)
        except Exception as error:  # noqa: BLE001 - see above
            print(f'Speeds not learnt: {type(error).__name__}: {error}', file=sys.stderr)

    def _beside(self, torch, seconds):
        free, locked, ram = (self.limits[name] for name in ('vramGiB', 'lockedGiB', 'ramGiB'))
        found, card = speeds.load(self.config), 'GPU-' + str(torch.cuda.get_device_properties(0).uuid)
        pieces = _pieces(self.module, self.job)(free)
        if pieces:
            room_left = placement.Ram(locked, ram - locked, 0.0)
            speeds.learn_beside(found, card, self.job['pipeline'], pieces, seconds, free, room_left)
            speeds.save(self.config, found)
