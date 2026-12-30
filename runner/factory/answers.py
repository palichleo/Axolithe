"""What is kept of the answers of a model, and how far others are from them.

Of the chances of all the words, the first ones are kept, and the others together, as one word more: a twentieth of the divergence is lost
(Qwen3.5-4B, 29 December 2026; a ninth with 64 words), and thousands of answers take some tens of megabytes.
"""

# The likeliest words kept of an answer, and the answers looked at at a time.
KEPT, AT_ONCE = 256, 64


def kept(answers, card):
    """What is kept of answers, as the engine gives them: (the likeliest words, their chances in logarithms, that of all the others), a
    token a line."""
    import torch

    parts = []
    for some in answers.reshape(-1, answers.shape[-1]).split(AT_ONCE):
        chances, words = some.to(card).float().log_softmax(-1).topk(KEPT, -1)
        parts.append((words.int(), chances, (1 - chances.exp().sum(-1, dtype=torch.float64)).clamp_min(0).float()))
    return tuple(torch.cat(some) for some in zip(*parts))


def gap(said, words, chances, rests):
    """How far each answer is from the one that was kept (Kullback and Leibler's divergence). `said`: the chances of all the words, in
    logarithms."""
    import torch

    after = said.gather(-1, words.long())
    left = (1 - after.exp().sum(-1, dtype=torch.float64)).clamp_min(1e-12).float()
    # (When the likeliest words took all the chances, the others weigh nothing.)
    return (chances.exp() * (chances - after)).sum(-1) + rests * (rests.clamp_min(1e-30).log() - left.log())
