"""How much the answers move when what comes out of a matrix is moved: what says which matrices deserve their bits.

To what comes out of a matrix is added what a rounding would add: the same small errors of its weights for all the tokens, drawn at
random, and for the experts laid where a rounding leaves them (runner.factory.shaping). The answers are then compared with those of the model left alone, token by token (Kullback and Leibler's divergence: what a
loss is told in everywhere here). Nothing is written in the model: a light version, that a card holds, is probed as well as an original.
What to read, what to move and what to make of it: runner.factory.weighing.
"""

import zlib

from runner.factory.engine import ANSWERS, weight_name
from runner.factory.hearing import quick

# Rows whose errors are drawn: a matrix that has more takes them again, their signs changed. The tokens whose answers are
# compared at a time.
ROWS, TOKENS = 1 << 14, 64


class Probing:
    """`against` reads pieces with the model left alone, and `moved` reads them again with some matrices moved. `card`: where the answers
    are compared, and what is not on a card is computed (`needs`); `shapes`: where the errors of a rounding go, of the matrices it knows."""

    def __init__(self, model, card, shapes=None):
        self.model, self.engine, self.card, self.shapes = model, model.engine, card, shapes
        self._pieces, self._first, self._sizes, self._base, self._found, self._failed = (), 0, {}, None, None, None
        self._errors, self._moved, self._told = (None, None), set(), None

    @staticmethod
    def needs(tokens, words):
        """The bytes it takes on that card to compare the answers to so many tokens, among so many words: those of the model left alone,
        and a few at a time of the others."""
        return 4 * words * (tokens + 4 * TOKENS)

    def against(self, pieces, first):
        """What the next readings are compared with. `pieces`: as many as the model was opened for, all as long; `first`: the first token of
        each whose answer is judged: too little was read before."""
        self._pieces, self._first, self._base = pieces, first, None
        self.read(pieces, first, {}, self._compare)

    def moved(self, sizes):
        """The divergence of the answers to each piece when these matrices are moved: {matrix: how large the errors of its weights are}. And
        those that were: this graph may not go through all of them."""
        self._found = None
        self.read(self._pieces, self._first, sizes, self._compare)
        return self._found, self._moved

    def read(self, pieces, first, sizes, told):
        """Reads these pieces with these matrices moved, as `moved` does. `told`: called with the answers, as the engine gives them, in its
        own memory."""
        import torch

        self._sizes, self._moved, self._told, self.model.listener = sizes, set(), told, self._listen
        try:
            with torch.inference_mode(), quick():
                self.model.read(*pieces, answers=first)
        finally:
            self.model.listener = None
        if self._failed:
            raise self._failed

    def _listen(self, node, ask):
        try:
            name = self._target(node)
            if ask:
                return bool(name) or node.name == ANSWERS
            # (The matrix that gives the words gives the answers.)
            if name:
                self._look(node, name) if node.op == self.engine.lookup else self._move(node, name)
                self._moved.add(name)
            if node.name == ANSWERS:
                self._told(self.engine.numbers(node))
        except BaseException as error:  # noqa: BLE001 - raised by `_read`: nothing crosses the engine
            self._failed = self._failed or error
            return False
        return True

    def _target(self, node):
        """The matrix to move this comes out of, or nothing."""
        if node.op not in (self.engine.product, self.engine.routed, self.engine.lookup) or not node.src[0]:
            return None
        name = weight_name(node.src[0].contents.name)
        return name if name in self._sizes else None

    def _drawn(self, rows, columns, card):
        """The errors of so many rows, `ROWS` at most, for a unit: always the same."""
        import torch

        asked = min(rows, ROWS), columns, card
        if self._errors[0] != asked:
            self._errors = None, None
            random = torch.Generator(card).manual_seed(columns)
            self._errors = asked, torch.randn(*asked[:2], device=card, generator=random)
        return self._errors[1]

    def _look(self, node, name):
        """Adds to the words that are read what errors of their table would: the same as when it gives the answers."""
        given, words = self.engine.numbers(node), self.engine.numbers(node.src[1].contents, 'i32')
        rows, columns = node.src[0].contents.ne[1], given.shape[-1]
        given, words = given.view(-1, columns), words.reshape(-1).long().to(self.card)
        moved = self._drawn(rows, columns, self.card)[words % ROWS] * _signs(words, name)[:, None] * self._sizes[name]
        given.add_(moved.to(given.device))
        self._settle()

    def _move(self, node, name):
        """Adds to what comes out of a matrix what errors of its weights would: the same for all tokens."""
        import torch

        given, heard = self.engine.numbers(node), self.engine.numbers(node.src[1].contents)
        rows, columns, card = given.shape[-1], heard.shape[-1], given.device
        places, base = torch.arange(rows, device=card), 0
        if node.op == self.engine.routed:
            # Each expert has its own errors: those of one, their signs changed, are nothing alike.
            tokens, calls = given.shape[-3:-1]
            given, heard = given.view(tokens, calls, rows), heard.reshape(tokens, -1, columns)
            routes = self.engine.numbers(node.src[2].contents, 'i32').reshape(tokens, calls).long()
            if self.shapes and self.shapes.knows(name):
                heard = self.shapes.hears(name, heard, routes)
            base = routes[..., None] * rows
        else:
            given, heard = given.view(-1, rows), heard.reshape(-1, columns)
        drawn = (heard @ self._drawn(rows, columns, card).T).mul_(self._sizes[name])
        for some in places.split(ROWS):
            given[..., some[0] : some[-1] + 1].add_(drawn[..., some % ROWS] * _signs(base + some, name))
        self._settle()

    def _settle(self):
        """The engine goes on from these numbers."""
        import torch

        if self.card.type == 'cuda':
            for card in range(torch.cuda.device_count()):
                torch.cuda.synchronize(card)

    def _compare(self, answers):
        """The divergence of these answers from those of the model left alone, the mean of each piece."""
        import torch

        answers = answers.reshape(-1, answers.shape[-1])
        if self._base is None:
            self._base = torch.empty(answers.shape, device=self.card)
            for into, part in zip(self._base.split(TOKENS), answers.split(TOKENS)):
                into.copy_(part.to(self.card).float().log_softmax(-1))
            return
        parts = zip(self._base.split(TOKENS), answers.split(TOKENS))
        found = [(base.exp() * (base - part.to(self.card).float().log_softmax(-1))).sum(-1) for base, part in parts]
        found = torch.cat(found).view(len(self._pieces), -1).mean(1, dtype=torch.float64)
        self._found = found.clamp_min(0).tolist()


def _signs(places, name):
    """One more or one less for each of these places, as if at random, always the same for this matrix (Knuth's multiplicative hashing)."""
    own = zlib.crc32(name.encode())
    return ((((places + own) * 2654435761) & 0xFFFFFFFF) >> 16 & 1).float().mul_(2).sub_(1)
