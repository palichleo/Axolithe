"""A model tried on a picture that is known, the first time a file of it serves.

Every weight of a file may have its place at its size and the file still not be computed as it was trained: two
layers of one size exchanged, an input in another order, a rotation taken for another. Such a model draws noise,
or a picture that is wrong without a word. So the picture is drawn over with a noise that is known too, as in the
middle of a creation, and the model is asked what it is asked at every step: the way from the picture to the
noise. A model computed as it should be finds it. One that is not answers at random.

What the noisy picture says by itself is taken out of both answers: a model that only gave back what it was given
would else have been half right. What remains is what the model knows of pictures, from 0 (nothing) to 1.

It costs one pass on a small picture, once for each file as long as it does not change (`tried`). It does not see
a model taken for its twin (« high noise » and « low noise », Turbo and Raw): both find the way.
"""

# Under this, a model answers at random: two answers with nothing in common are 0.01 apart from 0 on a small clip
# (one over the root of its 32 768 values).
NEEDED = 0.2
SEED = 7


def picture(side=64):
    """A small picture of soft colours and one disc, always the same: [1, 3, side, side] from 0 to 1."""
    import torch

    line = torch.linspace(0, 1, side)
    rows, columns = torch.meshgrid(line, line, indexing='ij')
    disc = ((rows - 0.5) ** 2 + (columns - 0.4) ** 2 < 0.06).float()
    return torch.stack([0.15 + 0.7 * columns, 0.8 - 0.6 * rows, 0.2 + 0.5 * disc])[None]


def skill(predict, known, level):
    """How much of the way from `known` (the latents of a picture) to a noise the model finds: `predict(latents,
    level)` is what it draws at this noise level, from 0 (the picture) to 1 (the noise)."""
    import torch

    noise = torch.randn(known.shape, generator=torch.Generator('cpu').manual_seed(SEED)).to(known.device)
    known = known.float()
    given = (1 - level) * known + level * noise
    seen = given.flatten() / given.norm()

    def own(way):
        way = way.float().flatten()
        return way - (way @ seen) * seen

    found, wanted = own(predict(given, level)), own(noise - known)
    return float(torch.dot(found, wanted) / (found.norm() * wanted.norm()))


def pending(config, path):
    """The name under which the trial of this file is kept, None once it has passed."""
    from runner.models import conditioning

    name = conditioning.key('trial', conditioning.stamp(path))
    return None if conditioning.load(config, name) else name


def tried(config, name, path, predict, known, level):
    """`skill`, kept under `name` (`pending`); refuses the file when the model does not find its way."""
    import torch

    from runner.models import conditioning
    from runner.said import about

    found = skill(predict, known, level)
    # (« not above »: an answer that is not a number is refused as well.)
    if not found > NEEDED:
        with about(path):
            raise ValueError(
                'Ce modèle ne retrouve pas une image connue : Axolithe ne sait pas le calculer correctement. '
                'Choisissez-en un autre.'
            )
    conditioning.save(config, name, {'skill': torch.tensor([found])})
    return found
