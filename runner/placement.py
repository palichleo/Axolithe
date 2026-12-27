"""How long a creation takes in the place it is given, calculated before it: no card touched, no file read but headers.

Asked when a chat model is open: the creation may be made on the card the model is on, in the place it leaves there,
or on another card, or once the model is closed (it then comes back). Nothing here knows a card or a model by its
name, nor a size from which one way is the good one: each has its time, and the shortest is taken.

The time of a piece. Its weights reach the card over its link, from the RAM, from the disk for what the RAM does not
hold. The copies run ahead of the layers (runner.models.pool), so a pass lasts as long as the longer of two: the
computing, or the copies, those from the disk after the others. (On 27/12, LTX 2.5 in 8 GiB with 6.8 of the 15.9 it
copies locked in RAM: 2.15 s calculated for a pass, 2.2 measured.) Sizes in GiB, times in seconds, speeds in GiB a
second.
"""

from dataclasses import dataclass, replace

# What the products of an attention weigh beside those of a layer: they run that much slower (measured on 27/12 on two
# generations of cards, 4.4 on both).
ATTENTION = 4.4


@dataclass(frozen=True)
class Card:
    """`free`: what the creation may take of it; `link`: to it from page-locked RAM; `plain`: from other RAM; `speed`:
    the work it does in a second for this family; `ratio`: how much longer than calculated its creations last, and
    `beside` how much longer still when they are made beside a chat model."""

    free: float
    link: float
    plain: float
    speed: float
    ratio: float = 1.0
    beside: float = 1.0


@dataclass(frozen=True)
class Ram:
    """What a creation may lock of it, what it may use beside, and the disk behind."""

    locked: float
    beside: float
    disk: float


@dataclass(frozen=True)
class Piece:
    """`passes` over the `weights` of a `file`, each of so much `work`, with `working` GiB beside them; `stays`: whether
    what fits of them stays on the card from one pass to the next. `stage` and `after`: how its passes are told (their
    steps, from the one after `after`), for their speed to be learnt."""

    file: str
    weights: float
    working: float
    work: float = 0.0
    passes: int = 1
    stage: str = ''
    after: int = 0
    stays: bool = True


@dataclass(frozen=True)
class Chat:
    """The chat model as it is open: what it holds of each card (`held`) and of the RAM; the seconds to close it and to
    have it back with what it had read."""

    held: tuple
    locked: float
    beside: float
    leaves: float
    returns: float


def work(tokens, parameters, blocks, width):
    """The work of a pass over a sequence: its layers, and its attention, that grows with the square of its length."""
    return (tokens * parameters + ATTENTION * blocks * tokens**2 * width) / 1e12


def again(piece, card, ram):
    """Seconds of a pass once the weights are where they stay; those of its copies."""
    kept = min(piece.weights, card.free - piece.working) if piece.stays else 0.0
    streamed = piece.weights - kept if piece.passes > 1 else 0.0
    locked = min(streamed, ram.locked)
    late = max(0.0, streamed - locked - ram.beside)
    copies = locked / card.link + (streamed - locked - late) / card.plain + late / min(card.plain, ram.disk)
    return max(piece.work / card.speed, copies), copies


def lasts(pieces, card, ram, held=()):
    """Seconds of a creation made there; None when a piece does not fit. `held`: the files the RAM has already."""
    total, before = 0.0, None
    for piece in pieces:
        if piece.working > card.free:
            return None
        # A model that runs twice is on the card from its first time.
        if piece.file != before:
            source = card.link if piece.file in held else min(card.link, ram.disk)
            total += piece.weights / source
        total += piece.passes * again(piece, card, ram)[0]
        before = piece.file
    return total * card.ratio


def choose(pieces_for, cards, ram, chat, doubt=0.0, held=()):
    """(the card the creation is made on beside the chat model, or None when the model is to leave; its seconds, those
    of the usual way), or None when nothing is possible or known. `cards`: None for one whose speeds are not known, the
    first one the usual one; `pieces_for(GiB)`: the pieces of the creation where so much is free."""
    if not cards or cards[0] is None:
        return None
    alone = replace(cards[0], free=cards[0].free + chat.held[0])
    away = lasts(
        pieces_for(alone.free), alone, Ram(ram.locked + chat.locked, ram.beside + chat.beside, ram.disk), held
    )
    if away is None:
        return None
    away += chat.leaves + chat.returns
    here = lambda card: replace(card, ratio=card.ratio * card.beside)  # noqa: E731
    found = [(lasts(pieces_for(card.free), here(card), ram, held), place) for place, card in enumerate(cards) if card]
    seconds, place = min(((time, place) for time, place in found if time is not None), default=(None, None))
    # (Shorter by less than these calculations are usually wrong by: the way it always was.)
    if seconds is None or seconds >= away * (1 - doubt):
        return None, away, away
    return place, seconds, away
