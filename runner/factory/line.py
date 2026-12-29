"""The assembly line: the rows of an original, brought to the cards piece by piece for whatever is made of them.

On each card several pieces go forward together: one is read while another is computed. A card that is done takes the
next rows: the faster one takes more of them, whatever its name. How many rows is asked at that moment: what the card has
free, shared among its pieces (`_room`), and no more than the largest matrix the files hold in one part, past which
nothing is gained. A piece the memory refuses all the same is cut in two and done again.
"""

import os
import threading
import time

from runner.factory import room
from runner.factory.disk import Clock, Reader


class Stopped(Exception):
    """Another piece failed: this one is given up."""


class Line:
    """`sources`: the tensors (runner.factory.original), in the order they are wanted. `work` says what is made of them:

    - `at_once`: the pieces that go forward together on a card;
    - `takes`: the bytes a piece takes on its card for each byte read; `aside(allowed)`: those the work holds there besides,
      of what is allowed there;
    - `in_ram(index)`: this tensor is computed by the processor;
    - `aids(index, first, stop)`: the rows of other tensors it wants to see to compute these, [(source, first, stop)];
      `weighs(index)`: the bytes read for each byte of this tensor, those of other weights included;
    - `begin(part)`: the work starts; `part`, the bytes a reader reads at a time;
    - `make(pieces, rows, aids, card)`: what a piece gives: [(index, first row, last)], their rows, and those of its aids,
      {(name, first, last): rows};
    - `keep(pieces, made)`: puts it where it goes, or raises Stopped;
    - `stop()`: another piece failed.
    """

    def __init__(self, sources, work, cards, first=(0, 0)):
        self.sources, self.work, self.cards = sources, work, cards
        self.largest = max((source.reads(unit) for source in sources for unit in source.units), default=1)
        # Where the next piece starts: a tensor, a row of it.
        self.next, self.failed, self.stopped = first, None, False
        self.computing, self._state, self.seconds = Clock(), threading.Lock(), 0.0
        # The bytes each card computed on, of the original.
        self.done = dict.fromkeys(cards, 0)

    def _room(self, card):
        """The bytes the next piece may read: into the card, and into the RAM."""
        allowed, together = room.hold(card), self.work.at_once * self.work.takes
        on_card = max(0, allowed - self.work.aside(allowed)) // together
        return min(on_card, self.largest), min(room.ram() // (together * len(self.cards)), self.largest)

    def take(self, card):
        """The next rows, as many as there is room for."""
        on_card, in_ram = self._room(card)
        with self._state:
            pieces, (index, row) = [], self.next
            while index < len(self.sources):
                source, by_processor = self.sources[index], self.work.in_ram(index)
                left = in_ram if by_processor else on_card
                stop, size = self._reach(index, row, left)
                if pieces and size > left:
                    break
                pieces.append((index, row, stop))
                if by_processor:
                    in_ram -= size
                else:
                    on_card -= size
                index, row = (index + 1, 0) if stop == source.rows else (index, stop)
                if row or min(on_card, in_ram) <= 0:
                    break
            self.next = index, row
        return pieces

    def _reach(self, index, row, left):
        """Where a piece begun at this row stops, and the bytes read for it, those of the other weights it is seen with counted."""
        source, weighs = self.sources[index], self.work.weighs(index)
        stop = source.next(row, int(left / weighs))
        return stop, int(source.size(row, stop) * weighs)

    def run(self):
        """Does it all, or raises what stopped it."""
        started = time.perf_counter()
        readers = max(1, (os.cpu_count() or 1) // 2)
        # (Each reader cuts its share of a piece in as many parts as there are readers: they end together. Their buffers, and
        # the two of who writes, take half of the RAM this process may still take, at most.)
        part = min(self.largest // readers**2, room.ram() // (2 * (readers + 2)))
        if not part:
            raise MemoryError('il ne reste pas assez de mémoire vive libre pour faire ce modèle')
        self.work.begin(part)
        with Reader(readers, part) as self.reader:
            workers = [threading.Thread(target=self._work, args=(card,)) for card in self.cards for _ in range(self.work.at_once)]
            for worker in workers:
                worker.start()
            for worker in workers:
                worker.join()
        self.seconds = time.perf_counter() - started
        if self.failed:
            raise self.failed

    def said(self):
        """What it took, in seconds (what goes on together is counted in each), and what went through, in bytes."""
        clocks = {'reading': self.reader.reading, 'sending': self.reader.sending, 'computing': self.computing}
        found = {name: round(clock.seconds, 2) for name, clock in clocks.items()}
        done = {f'card {card.index}': size for card, size in self.done.items()}
        return found | {'all': round(self.seconds, 2), 'read': self.reader.read} | done

    def _work(self, card):
        import torch

        try:
            with torch.cuda.device(card), torch.cuda.stream(torch.cuda.Stream(card)), torch.inference_mode():
                while not self.stopped and (pieces := self.take(card)):
                    self._try(pieces, card)
        except Stopped:
            pass
        except BaseException as error:  # noqa: BLE001 - said by `run`
            with self._state:
                self.failed = self.failed or error
            self.stopped = True
            self.work.stop()

    def _try(self, pieces, card):
        import torch

        try:
            made, halves = self._make(pieces, card), None
        except (torch.OutOfMemoryError, MemoryError):
            halves = self._halves(pieces)
            if not halves:
                raise
        if halves is None:
            self.work.keep(pieces, made)
            return
        torch.cuda.empty_cache()
        for half in halves:
            self._try(half, card)

    def _make(self, pieces, card):
        import torch

        wishes, finish = [], []
        for index, first, stop in pieces:
            asked, rows = self.sources[index].gather(first, stop, 'cpu' if self.work.in_ram(index) else card)
            wishes += asked
            finish.append(rows)
        aids = {(one.name, *rows): one.gather(*rows, card) for piece in pieces for one, *rows in self.work.aids(*piece)}
        self.reader.order([*wishes, *(wish for asked, _ in aids.values() for wish in asked)]).wait()
        with self.computing:
            seen = {which: rows() for which, (_, rows) in aids.items()}
            made = self.work.make(pieces, [rows() for rows in finish], seen, card)
            torch.cuda.current_stream().synchronize()
        self.done[card] += sum(self.sources[index].size(first, stop) for index, first, stop in pieces)
        return made

    def _halves(self, pieces):
        """The same piece in two parts, or nothing when it cannot be cut."""
        if len(pieces) > 1:
            middle = len(pieces) // 2
            return pieces[:middle], pieces[middle:]
        index, first, stop = pieces[0]
        source = self.sources[index]
        middle = source.next(first, source.size(first, stop) // 2)
        return ([(index, first, middle)], [(index, middle, stop)]) if first < middle < stop else ()
