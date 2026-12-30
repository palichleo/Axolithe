"""What goes through a matrix of the version, and back: what comes back tells the numbers that went in which way to go, and each scale of a
matrix every token goes through too, added up in `pull`, [blocks, scales of a block]. For a scale s of a block, y = s Σ w x: how the loss
follows the logarithm of s is the sum over the block of w times what the weights alone would be told, Σ g x."""

import torch

# The numbers held at a time to go through some experts: their weights, and what goes in and comes out of them.
NUMBERS = 1 << 27


class Through(torch.autograd.Function):
    """An ordinary matrix: what comes out, [..., tokens, rows], of what goes in, [..., tokens, columns]."""

    @staticmethod
    def forward(ctx, heard, matrix, pull):
        ctx.matrix, ctx.pull = matrix, pull
        ctx.save_for_backward(heard)
        return heard @ matrix.numbers()[0].T

    @staticmethod
    def backward(ctx, back):
        (heard,) = ctx.saved_tensors
        if ctx.pull is not None:
            told = back.reshape(-1, back.shape[-1]).T @ heard.reshape(-1, heard.shape[-1])
            ctx.matrix.pull(told, ctx.pull)
            del told
        # (Its numbers are read again rather than kept: they take ten times its bytes.)
        return back @ ctx.matrix.numbers()[0], None, None


class Routed(torch.autograd.Function):
    """The experts of a layer: what comes out, [1, tokens, calls, rows], of what goes in, [1, tokens, 1 or calls, columns], each through the
    expert `routes` says, [tokens, calls]."""

    @staticmethod
    def forward(ctx, heard, routes, matrix):
        heard = heard[0]
        ctx.once, ctx.matrix, ctx.calls = heard.shape[1] == 1, matrix, Calls(routes, matrix)
        out = heard.new_zeros(routes.numel(), matrix.rows)
        for experts, places, own in ctx.calls:
            said = torch.bmm(_at(heard, places, ctx.once, routes.shape[1]) * own, matrix.numbers(experts).transpose(1, 2))
            # (What is there only to fill a row is nothing, and adds nothing.)
            out.index_add_(0, places.view(-1), said.view(-1, matrix.rows))
        ctx.save_for_backward(heard)
        return out.view(1, *routes.shape, matrix.rows)

    @staticmethod
    def backward(ctx, back):
        (heard,), matrix = ctx.saved_tensors, ctx.matrix
        calls, back = back.shape[2], back.reshape(-1, back.shape[-1])
        into = torch.zeros_like(heard)
        flat = into.view(-1, into.shape[-1])
        for experts, places, own in ctx.calls:
            told = torch.bmm(back[places] * own, matrix.numbers(experts))
            flat.index_add_(0, (places // calls if ctx.once else places).view(-1), told.view(-1, matrix.columns))
        return into[None], None, None


def _at(heard, places, once, calls):
    """What the calls at these places read."""
    return heard.view(-1, heard.shape[-1])[places // calls if once else places]


class Calls:
    """The calls of each expert, a few experts at a time, those that are called about as often together: (these experts, the places of their
    calls, [experts, calls], which of these are theirs)."""

    def __init__(self, routes, matrix):
        flat = routes.reshape(-1).long()
        counts = flat.bincount(minlength=matrix.experts)
        self.order, self.starts = flat.argsort(stable=True), counts.cumsum(0) - counts
        self.counts, self.experts = counts.sort(descending=True)
        self.weighs, self.hears = matrix.rows * matrix.columns, matrix.rows + matrix.columns

    def __iter__(self):
        most = [count for count in self.counts.tolist() if count]
        first = 0
        while first < len(most):
            wide = most[first]
            some = max(1, NUMBERS // (self.weighs + wide * self.hears))
            experts, counts = (one[first : min(first + some, len(most))] for one in (self.experts, self.counts))
            steps = torch.arange(wide, device=self.order.device)
            places = self.order[(self.starts[experts][:, None] + steps).clamp_max(len(self.order) - 1)]
            yield experts, places, (steps < counts[:, None])[..., None]
            first += some
