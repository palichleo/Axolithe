"""How the scales learn: what the version answers is brought closer to what its original answered to the same words (Hinton et al., 2015,
arXiv:1503.02531), the steps of the blocks alone being moved (as the second time of EfficientQAT, arXiv:2407.11062)."""

import torch

from runner.factory.answers import gap
from runner.factory.tuning.operations import OPERATIONS

# The tokens compared at a time, and the words whose numbers are held at a time.
TOKENS, WORDS = 256, 1 << 14
# How fast what the scales were told before fades: which way to go, and how much it varies.
FADES = (0.9, 0.99)
# How far a scale goes in a step, at the most, is a part of what its matrix loses in its type: each bit of a weight halves what is lost, and so the
# step. (Qwen3.5-4B, 30 December 2026: the same step for all of them, right for those in 2 bits, undid what those in 4 and 5 bits had.)
REACH = 4e-3
# How much the late steps count for the more in the average of all: the last quarter of them weighs two thirds of it.
LATE = 3


class Answers:
    """What a version answers, from what goes into the matrix that gives the words."""

    def __init__(self, passing):
        self.tail, self.words, self.card = passing.tail, passing.words, passing.words.bytes.device

    def pull(self, heard, known, counts):
        """`heard`: [tokens, columns]; `known`: the answers of the original (`answers.kept`); `counts`: how much each token counts. Gives how far
        the answers are, for each token, and how that follows what goes in."""
        gaps, told = [], []
        for some, counted, *before in zip(heard.split(TOKENS), counts.split(TOKENS), *(one.split(TOKENS) for one in known)):
            with torch.no_grad():
                said = torch.cat([some @ words.T for words in self.words.by_rows(WORDS)], -1)
            said.requires_grad_()
            with torch.enable_grad():
                far = gap(self._after(said).log_softmax(-1), *before)
                (back,) = torch.autograd.grad((far * counted).sum(), [said])
            gaps.append(far.detach())
            told.append(sum(part @ words for part, words in zip(back.split(WORDS, -1), self.words.by_rows(WORDS))))
        return torch.cat(gaps), torch.cat(told)

    def _after(self, said):
        """What a model does to its answers once they are given, when it does."""
        for node in self.tail:
            said = OPERATIONS[node.what](node, said)
        return said


class Going:
    """The scales of a matrix on their way, in logarithms from where they were written: where they are (`at`), and the average of the places
    they went by (`calm`), that is as good whenever it stops (Shamir and Zhang, 2012, arXiv:1212.1824). All of it waits in the RAM: a card
    only holds that of the matrix that is moving."""

    def __init__(self, like):
        self.steps = 0
        self.at, self.calm, self.mean, self.square = (torch.zeros(like.shape) for _ in range(4))

    def step(self, told, rate):
        """Goes down the slope by a step, each scale as fast as the others (Adam: Kingma and Ba, 2014, arXiv:1412.6980). Gives where they are."""
        self.steps += 1
        kept = self.at, self.calm, self.mean, self.square
        at, calm, mean, square = (one.to(told.device) for one in kept)
        one, two = FADES
        mean.lerp_(told, 1 - one)
        square.lerp_(told * told, 1 - two)
        size = (square / (1 - two**self.steps)).sqrt_().add_(1e-12)
        at.sub_(rate * (mean / (1 - one**self.steps)) / size)
        calm.lerp_(at, (LATE + 1) / (LATE + self.steps))
        for before, now in zip(kept, (at, calm, mean, square)):
            before.copy_(now)
        return at


class Learner:
    """Moves the scales of these matrices (`matrix`), a step at a time."""

    def __init__(self, tuned):
        self.tuned, self.going = tuned, {name: Going(one.first) for name, one in tuned.items()}
        self.best = {name: torch.zeros(one.first.shape, dtype=torch.float16) for name, one in tuned.items()}

    def step(self, name, told, part):
        """`told`: how the loss of a token follows each scale of this matrix; `part`: of the way it may go in a step."""
        one = self.tuned[name]
        one.move(self.going[name].step(told, part * REACH * 2**-one.bits))

    def on_their_way(self):
        """Brings the scales back to where they are going by."""
        self._put({name: one.at for name, one in self.going.items()})

    def on_average(self):
        """Brings them to the average of the places they went by."""
        self._put({name: one.calm for name, one in self.going.items()})

    def hold(self):
        """What they are on average is the best that was found."""
        for name, one in self.going.items():
            self.best[name].copy_(one.calm)

    def settle(self):
        """Brings them to the best that was found: at first, where they were written."""
        self._put(self.best)

    def _put(self, places):
        for name, one in self.tuned.items():
            one.move(places[name].to(one.bytes.device).float())
