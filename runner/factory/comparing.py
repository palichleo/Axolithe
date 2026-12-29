"""How a version answers beside its original, token by token, on texts the study never read: the loss that was foreseen, counted.

The answers of the original are noted once, while it is open for the study (`noted`); each version made of it is then read alone, as
soon as it is written (`beside`). Of the chances of all the words, the first ones are kept, and the others together, as one word more: a
twentieth of the divergence is lost (Qwen3.5-4B, 29 December 2026; a ninth with 64 words), and thousands of answers take some tens of
megabytes. The first half of a piece is read, not judged, as the judges do.
"""

import os

from runner.factory import room
from runner.factory.probing import Probing

# The likeliest words kept of an answer; the chance above which the original was sure of its word.
KEPT, SURE = 256, 0.9
SETTLED = 1 / 2
# The pieces read at a time, at the most, the part of a card's room their answers may take, and the tokens compared at a time.
AT_ONCE, ON_CARD, TOKENS = 4, 1 / 4, 64


def at_once(model, tokens, count, card):
    """How many of `count` pieces, each with so many tokens to answer, are read at a time."""
    return max(1, min(AT_ONCE, count, int(ON_CARD * room.hold(card)) // (4 * model.words * tokens)))


def kept(answers, card):
    """What is kept of answers, as the engine gives them: (the likeliest words, their chances in logarithms, that of all the others), a
    token a line."""
    import torch

    parts = []
    for some in answers.reshape(-1, answers.shape[-1]).split(TOKENS):
        chances, words = some.to(card).float().log_softmax(-1).topk(KEPT, -1)
        parts.append((words.int(), chances, (1 - chances.exp().sum(-1, dtype=torch.float64)).clamp_min(0).float()))
    return tuple(torch.cat(some) for some in zip(*parts))


def counted(answers, before, card):
    """For each token: how far these answers are from those that were kept (Kullback and Leibler's divergence), whether their likeliest
    word is the same, and whether the original was sure of its own."""
    import torch

    parts, known = [], zip(*(one.split(TOKENS) for one in before))
    for some, (words, chances, rest) in zip(answers.reshape(-1, answers.shape[-1]).split(TOKENS), known):
        some, words, chances, rest = some.to(card).float().log_softmax(-1), words.to(card), chances.to(card).float(), rest.to(card)
        after = some.gather(-1, words.long())
        left = (1 - after.exp().sum(-1, dtype=torch.float64)).clamp_min(1e-12).float()
        gap = (chances.exp() * (chances - after)).sum(-1) + torch.special.xlogy(rest, rest / left)
        parts.append((gap, some.argmax(-1) == words[:, 0], chances[:, 0].exp() > SURE))
    return tuple(torch.cat(some) for some in zip(*parts))


class Count:
    """What is made of answers (`counted`), added up; `told`: as it is said. `tokens`: those judged; `same`: those whose likeliest word
    is the same; `sure`: those the original was sure of, and `lost`: of these, those that got another word first; `gap`: how far the
    answers are, on average."""

    def __init__(self):
        self.tokens = self.same = self.sure = self.lost = 0
        self.gap = 0.0

    def add(self, gap, same, sure):
        self.tokens += same.numel()
        self.same += int(same.sum())
        self.sure += int(sure.sum())
        self.lost += int((sure & ~same).sum())
        self.gap += float(gap.double().sum())

    def told(self):
        return {'tokens': self.tokens, 'same': self.same, 'sure': self.sure, 'lost': self.lost, 'gap': self.gap / max(1, self.tokens)}


def _answers(model, pieces, card):
    """(The ranks of a few pieces, their answers), as they are read: those of the engine, in its own memory."""
    first = int(SETTLED * len(pieces[0]))
    some, probing, given = at_once(model, len(pieces[0]) - first, len(pieces), card), Probing(model, card), []
    model.open(len(pieces[0]), sequences=some)
    for at in range(0, len(pieces), some):
        ranks = list(range(at, min(at + some, len(pieces))))
        # (As many as the model was opened for: a few are read twice.)
        probing.read([*(pieces[rank] for rank in ranks), *pieces[: some - len(ranks)]], first, {}, given.append)
        answers = given.pop()
        yield ranks, answers.reshape(some, -1, answers.shape[-1])[: len(ranks)]


def noted(model, pieces, path, card):
    """Notes the answers of the original to these pieces, all as long, in this file."""
    import numpy as np
    import torch

    parts = [[one.cpu() for one in kept(answers, card)] for _, answers in _answers(model, pieces, card)]
    words, chances, rests = (torch.cat(some) for some in zip(*parts))
    # (Whole, or not there.)
    part = f'{path}.part'
    with open(part, 'wb') as out:
        np.savez(out, words=words.numpy(), chances=chances.half().numpy(), rests=rests.numpy())
    os.replace(part, path)


def compared(model, pieces, kinds, path, card, told):
    """{kind of text: what a version makes of the answers noted there (`Count`)}. `kinds`: that of each piece; `told(done, all)`: called as
    pieces are read."""
    import numpy as np
    import torch

    with np.load(path) as noted_:
        before = [torch.from_numpy(noted_[name]) for name in ('words', 'chances', 'rests')]
    found, tokens = {kind: Count() for kind in kinds}, len(pieces[0]) - int(SETTLED * len(pieces[0]))
    if len(before[0]) != len(pieces) * tokens:
        raise ValueError(f'{path} : {len(before[0])} réponses notées, {len(pieces) * tokens} à comparer')
    for ranks, answers in _answers(model, pieces, card):
        for rank, own in zip(ranks, answers):
            found[kinds[rank]].add(*counted(own, [one[rank * tokens : (rank + 1) * tokens] for one in before], card))
        told(ranks[-1] + 1, len(pieces))
    return {kind: one.told() for kind, one in found.items()}


def beside(path, judged, cards, say):
    """What the version written there makes of the answers of its original (`compared`). `judged`: `engine`, the folder of the engine;
    `texts`: [{`kind`, `path`}]; `length`: the tokens of a piece; `answers`: those of the original (`noted`)."""
    from runner.factory.engine import Engine, Model

    with Model(Engine(judged['engine']), path) as model:
        pieces, kinds = cut(model, judged['texts'], judged['length'])
        return compared(model, pieces, kinds, judged['answers'], max(cards, key=room.hold), lambda *read: say('compared', read))


def cut(model, texts, length):
    """The pieces of these texts, and the kind of each."""
    from pathlib import Path

    pieces = [(one['kind'], piece) for one in texts for piece in model.pieces(Path(one['path']).read_text(encoding='utf-8'), length)]
    return [piece for _, piece in pieces], [kind for kind, _ in pieces]
