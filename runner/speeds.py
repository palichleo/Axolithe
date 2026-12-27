"""What this computer was seen to do, for the times runner.placement calculates: learnt from the creations themselves.

`engine-speeds.json`, beside the journal: for each card, its link and what the libraries take of it, and for each family
the work it does in a second and how far the calculated time was from the real one. Nothing is known at first: the
first creation of a family on a card is made as it always was, and teaches; so is the second, that checks what the
first one taught.
"""

import functools
import json
import os
import statistics
import time

GiB = 1024**3
NAME = 'engine-speeds.json'
# A copy long enough to be timed, short enough not to be felt.
SAMPLE = 128 * 1024**2


def path(config):
    return os.path.join(os.path.dirname(os.path.abspath(config['cacheRoot'])), NAME)


def load(config):
    try:
        with open(path(config), encoding='utf8') as handle:
            found = json.load(handle)
        return found if isinstance(found, dict) and isinstance(found.get('cards'), dict) else {'cards': {}}
    except (OSError, ValueError):
        return {'cards': {}}


def save(config, found):
    target = path(config)
    try:
        with open(target + '.tmp', 'w', encoding='utf8') as handle:
            json.dump(found, handle, indent=1)
        os.replace(target + '.tmp', target)
    except OSError:
        pass


def known(found, card, family):
    """(what is known of the card, what is known of the family on it), or None when either is not whole."""
    here = found['cards'].get(card)
    seen = here and here.get('families', {}).get(family)
    whole = seen and all(here.get(name) for name in ('link', 'plain')) and found.get('disk') and seen.get('speed')
    # (Calculated never once and seen: nobody can say how wrong it is.)
    whole = whole and 'doubt' in seen
    return (here, seen) if whole else None


def passes(piece, marks):
    """Seconds of a pass of this piece as it was told (`marks`: stage, step, time), None when it was not."""
    times = {
        step: moment
        for stage, step, moment in marks
        if stage == piece.stage and piece.after < step <= piece.after + piece.passes
    }
    # The first one lays the weights: the ones after it only.
    lengths = [times[step] - times[step - 1] for step in sorted(times) if step - 1 in times]
    return statistics.median(lengths) if lengths else None


@functools.cache
def link(torch):
    """(from page-locked RAM, from other RAM) to the card, in GiB a second. Timed once by each engine: a creation is not
    to wait for it."""
    target = torch.empty(SAMPLE, dtype=torch.uint8, device='cuda')
    found = []
    for pinned in (True, False):
        source = torch.ones(SAMPLE, dtype=torch.uint8, pin_memory=pinned)
        best = 0.0
        for _ in range(3):
            torch.cuda.synchronize()
            began = time.perf_counter()
            target.copy_(source, non_blocking=True)
            torch.cuda.synchronize()
            best = max(best, SAMPLE / GiB / (time.perf_counter() - began))
        found.append(round(best, 2))
    del target, source
    torch.cuda.empty_cache()
    return found


# What was seen to go wrong is forgotten by this much at each creation: a chat model that was answering, a disk that was
# busy, do not rule the way beside a chat model out for ever.
FORGOTTEN = 0.25


def _doubt(seen, late):
    """How much longer than told the creations of this family last (`late`, a share): the last time, or an older one not
    forgotten yet. Shorter than told is no reason to doubt: the way beside the chat model, the longer of the two to
    make, was held for worse than it is. (The first creation of a session, that reads its files, does that.)"""
    seen['doubt'] = round(max(late, seen.get('doubt', 0.0) * (1 - FORGOTTEN)), 3)


def learn_beside(found, card, family, pieces, seconds, free, ram):
    """Takes from a creation made beside a chat model how much longer than calculated it lasted: the next ones are
    calculated with it, and doubted by as much."""
    from runner import placement

    known_there = known(found, card, family)
    if known_there is None:
        return
    here, seen = known_there
    ram = placement.Ram(ram.locked, ram.beside, found['disk'])
    there = placement.Card(free, here['link'], here['plain'], seen['speed'], seen.get('ratio', 1.0))
    told = placement.lasts(pieces, there, ram)
    if told:
        found['last'] = dict(card=card, family=family, beside=seen.get('beside', 1.0), doubt=seen['doubt'])
        _doubt(seen, seconds / (told * seen.get('beside', 1.0)) - 1)
        seen['beside'] = round(seconds / told, 3)


def unlearn(found):
    """The chat model answered during the last creation made beside it: what that one lasted is not what the next will.
    Whether there was one to forget."""
    last = found.pop('last', None)
    seen = last and found['cards'].get(last['card'], {}).get('families', {}).get(last['family'])
    if seen:
        seen.update(beside=last['beside'], doubt=last['doubt'])
    return last is not None


def learn(found, card, family, pieces, marks, seconds, free, ram, links, disk=None, held=()):
    """Takes from a creation that had its card to itself what the next ones will be calculated with."""
    from runner import placement

    here = found['cards'].setdefault(card, {'families': {}})
    # The best ever seen: a computer busy with something else only slows it (6 GiB/s once for a link that gives 22).
    links = [max(speed, here.get(name, 0.0)) for name, speed in zip(('link', 'plain'), links)]
    here['link'], here['plain'] = links
    if disk:
        found['disk'] = round(disk, 2)
    if not found.get('disk'):
        return
    ram = placement.Ram(ram.locked, ram.beside, found['disk'])
    done = spent = 0.0
    for piece in pieces:
        length = passes(piece, marks) if piece.work else None
        if length is None:
            continue
        # A pass that waited for its copies says nothing of the computing.
        if placement.again(piece, placement.Card(free, *links, float('inf')), ram)[1] > 0.9 * length:
            continue
        done, spent = done + piece.passes * piece.work, spent + piece.passes * length
    if not spent:
        return
    family = here['families'].setdefault(family, {})
    before = family.get('ratio')
    family['beside'] = round(1 + (family.get('beside', 1.0) - 1) * (1 - FORGOTTEN), 3)
    family['speed'] = round(done / spent, 2)
    told = placement.lasts(pieces, placement.Card(free, *links, family['speed']), ram, held)
    if told:
        family['ratio'] = round(seconds / told, 3)
        if before:
            _doubt(family, family['ratio'] / before - 1)
