"""What a version gains as it learns: what was measured each time it was looked at, and what is still to come."""

import math

# The times it is looked at before anything is said of what is to come.
SURE = 4
# The curves that are tried, from one that bends at once to one that hardly does.
CURVES = 60
# The points of what is to come that are told.
POINTS = 16


class Gains:
    """`before`: how far it was from its original, on pieces it does not learn from, before anything was learnt; `once`: the step at which it went
    over all that it learns from, where it stops by itself: past it, there is little left to gain; `most`: the last step it can be asked for.
    What is gained is a part of the way to the original: 0, nothing; 1, it answers as it does."""

    def __init__(self, before, once, most):
        self.before, self.ends, self.most = before, once, most
        # (At each step it was looked at, what it had gained at the best: that is what is kept.)
        self.seen = [(0, 0.0)]

    @property
    def best(self):
        return self.seen[-1][1]

    def add(self, step, now):
        """Looked at after so many steps: it was so far then. Is it the best it was?"""
        gained = 1 - now / self.before
        better = gained > self.best
        self.seen.append((step, max(gained, self.best)))
        if len(self.seen) > SURE and not self.best:
            # (Nothing at all: it will not come later.)
            self.ends = min(self.ends, step)
        return better

    def told(self, step, pace):
        """Where it is, for the application (axolithe_models::conversion::Apprentissage): the step it is at, how long one lasts, what was gained
        at each look, and what is to come."""
        gains, coming = ([(at, round(gained, 4)) for at, gained in some] for some in (self.seen, self.coming()))
        return {'step': step, 'most': self.most, 'pace': round(pace, 3), 'gains': gains, 'coming': coming, 'ends': self.ends}

    def coming(self):
        """What it would gain by going on: [(step, gained)]; nothing while too little was seen. It gains as a logarithm, much at first, then less
        and less (Qwen3.5-4B, 30 December 2026): `top` × log(1 + step / `bend`), as close as can be to what was seen."""
        if len(self.seen) <= SURE:
            return []
        found = None
        for rank in range(CURVES):
            bend = self.most * 10 ** (4 * rank / (CURVES - 1) - 3)
            shape = [math.log1p(at / bend) for at, _ in self.seen]
            top = sum(one * gained for one, (_, gained) in zip(shape, self.seen)) / sum(one * one for one in shape)
            far = sum((top * one - gained) ** 2 for one, (_, gained) in zip(shape, self.seen))
            if found is None or far < found[0]:
                found = far, top, bend
        _, top, bend = found
        last = self.seen[-1][0]
        steps = sorted({round(last + (self.most - last) * rank / POINTS) for rank in range(1, POINTS + 1)} - {last})
        # (It goes on from what it has.)
        return [(at, self.best + top * (math.log1p(at / bend) - math.log1p(last / bend))) for at in steps]
