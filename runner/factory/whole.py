"""What whole versions lose, read at once: all their matrices moved together, each as its type would.

Added up, what each matrix loses alone (runner.factory.weighing) shares the bits well, and does not say what a version loses. A model
that chooses, among its experts or the blocks of its past, answers otherwise for the least thing: an original whose attention is only
computed another way is ten thousandths away from itself, and so is every version of it, at the least. And a share made from parts found
with an error is better in the sum than it is. (Qwen 4, 29 December 2026: the sum said 3 where 34 were measured; read at once, the
engine's own Q6_K was foreseen at 34, and measured at 33.) So what is told of a version comes from here: those of the engine's own
tool, a few of ours, and nothing but the floor are read on the same pieces, beside the model left alone, and told piece by piece: the
error of a comparison is known.
"""

import math

from runner.factory.answers import kept
from runner.factory.comparing import SETTLED, Count, at_once, counted
from runner.factory.probing import Probing

# The floor: what the answers move for next to nothing, added to one matrix.
FLOOR, NOTHING = '', 1e-6
# Of the tokens the model is sure of, a good version loses one in a thousand: it takes this many of them to say so.
ENOUGH = 2000


def floor(errors):
    """The version that is hardly one: next to nothing, added to what comes out of the first matrix. `errors`: {matrix: {type: the
    energy it adds}}, in the order they compute."""
    name = next(iter(errors))
    return {FLOOR: {name: (max(errors[name], key=errors[name].get), NOTHING)}}


def read(model, pieces, least, versions, large, card, told, shapes=None):
    """{version: {`gaps`: {kind of text: [how far its answers are, for each piece]}, and what `Count` adds up}}. `pieces`: [(kind,
    tokens)], all as long: `least` of them are read, and others as long as too few sure tokens were met; `versions`: {name: {matrix:
    (type, the part of its energy that is left)}}; `large(matrix, type)`: how large the errors of its weights are for that; `card`:
    where to compare; `told(done, all)`: called as pieces are read; `shapes`: see runner.factory.probing."""
    length = len(pieces[0][1])
    first = int(SETTLED * length)
    some, probing = at_once(model, length - first, len(pieces), card), Probing(model, card, shapes)
    model.open(length, sequences=some)
    sizes = {name: {one: large(one, kind) * left**0.5 for one, (kind, left) in types.items()} for name, types in versions.items()}
    counts, gaps, sure = {name: Count() for name in versions}, {name: {} for name in versions}, 0
    for at in range(0, len(pieces), some):
        those, before = pieces[at : at + some], []
        # (As many as the model was opened for: a few are read twice.)
        tokens = [tokens for _, tokens in (*those, *pieces[: some - len(those)])]
        probing.read(tokens, first, {}, lambda answers, into=before: into.extend(kept(answers, card)))
        for name in versions:
            after = []
            probing.read(tokens, first, sizes[name], lambda answers, into=after, of=before: into.extend(counted(answers, of, card)))
            for rank, (kind, _) in enumerate(those):
                own = [one[rank * (length - first) : (rank + 1) * (length - first)] for one in after]
                counts[name].add(*own)
                gaps[name].setdefault(kind, []).append(float(own[0].double().mean()))
        done, sure = at + len(those), next(iter(counts.values())).sure
        wanted = max(least, math.ceil(done * ENOUGH / max(1, sure)))
        told(done, max(done, min(wanted, len(pieces))))
        if done >= wanted:
            break
    return {name: {'gaps': gaps[name]} | counts[name].told() for name in versions}
