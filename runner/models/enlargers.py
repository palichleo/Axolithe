"""The upscalers that are not a Real-ESRGAN: DAT, HAT, SPAN, Compact (SRVGG), RealPLKSR, SwinIR and the others.

The networks are those of spandrel (MIT, the library ComfyUI and chaiNNer read their upscalers with): it knows a
network by the names of its weights, reads its sizes from the file and asks that every weight fits. Ours stays for
Real-ESRGAN (runner.models.rrdbnet), first asked; spandrel is opened for the others only.

- Only the networks made to enlarge (runner/networks.json, which the application reads as well:
  rust/crates/axolithe-models/src/reseaux.rs): one that repairs faces or lightens a picture is not an upscaler.
- Nothing of a file is executed: its weights are read by runner.models.rrdbnet, never by the loader of spandrel.
- What the sizes of a network do not say, spandrel supposes. So a model is tried once before it is used (`faithful`):
  brought back to its size, a picture enlarged is the picture. Computed the wrong way it is noise or a plain
  colour, and the file is refused instead of the user's picture being lost.
"""

import json
from pathlib import Path

import torch
from torch import nn
from torch.nn import functional as F

from runner.models import residency

NETWORKS = Path(__file__).parents[1] / 'networks.json'
# How far from the picture given the one enlarged may be, brought back to its size (the mean of what differs, of 1).
# For the picture of `_picture`, a plain colour is 0.16 away at the least, noise 0.30, and its red and blue exchanged
# 0.21. What the true models give is to be measured.
FAR = 0.08


def _spandrel():
    try:
        import spandrel
    except ImportError as error:
        raise RuntimeError(
            'La bibliothèque des agrandisseurs (spandrel) manque : relancez Axolithe pour finir sa préparation.'
        ) from error
    return spandrel


def _networks():
    return json.loads(NETWORKS.read_text(encoding='utf-8'))['upscalers']


# What a file may put before all its names (as spandrel takes it off).
PREFIXES = ('module.', 'netG.')


def known(weights):
    """Whether the weights, by their names in the file, are those of a network that enlarges."""

    def fits(condition):
        if isinstance(condition, str):
            return condition in weights
        return all(map(fits, condition['all'])) if 'all' in condition else any(map(fits, condition['any']))

    for prefix in PREFIXES:
        if weights and all(name.startswith(prefix) for name in weights):
            weights = {name.removeprefix(prefix): value for name, value in weights.items()}
    return any(map(fits, _networks().values()))


def conditions():
    """{network: the names it is known by} of spandrel's networks that enlarge, in the order it asks them, as
    runner/networks.json holds them: `{all: […]}` or `{any: […]}`, of names or of the same again."""
    import inspect

    def told(condition):
        if isinstance(condition, str):
            return condition
        return {condition._kind: [told(one) for one in condition._keys]}

    return {
        support.architecture.id: told(support.architecture._detect)
        for support in _spandrel().MAIN_REGISTRY.architectures('detection')
        if '"SR"' in inspect.getsource(type(support.architecture))
    }


class Enlarger(nn.Module):
    """A network of spandrel, called as our own is (runner.models.rrdbnet.upscale)."""

    unshuffle = 1
    # Around a tile: what these networks look at is wider than what Real-ESRGAN does.
    overlap = 32

    def __init__(self, found):
        super().__init__()
        from spandrel import ModelTiling

        self.network = found.model
        self.found = found
        self.scale = found.scale
        self.name = found.architecture.name
        self.half = found.supports_half
        self.whole = found.tiling is not ModelTiling.SUPPORTED
        # (spandrel bounds the picture: a value past what 16 bits hold became a plain white. Left as no number, it
        # is seen by runner.models.precision.in_half, which computes again in 32 bits.)
        lost = float('nan')
        self.network.register_forward_hook(lambda _module, _given, made: made.nan_to_num(lost, lost, lost))

    def forward(self, image):
        return self.found(image)


def load(weights):
    """The model of these weights, by their names in the file, or ValueError."""
    if not known(weights):
        raise ValueError('Ce fichier n’est ni un Real-ESRGAN, ni un autre agrandisseur qu’Axolithe sait lire.')
    spandrel = _spandrel()
    registry = spandrel.ArchRegistry()
    registry.add(*(spandrel.MAIN_REGISTRY[name] for name in _networks()))
    try:
        found = registry.load(weights)
    except Exception as error:
        # (Its network is known by its names, then a weight is missing, is one too many or has another size.)
        raise ValueError(
            'Ce fichier ressemble à un agrandisseur qu’Axolithe sait lire, mais ses poids ne vont pas tous avec : '
            'téléchargez-le à nouveau, ou choisissez-en un autre.'
        ) from error
    if (found.input_channels, found.output_channels) != (3, 3):
        raise ValueError('Cet agrandisseur ne lit pas une image en couleurs : choisissez-en un autre.')
    return Enlarger(found).eval()


def _picture(side=64):
    """A small picture of soft colours and one disc, always the same."""
    line = torch.linspace(0, 1, side)
    rows, columns = torch.meshgrid(line, line, indexing='ij')
    disc = ((rows - 0.5) ** 2 + (columns - 0.4) ** 2 < 0.06).float()
    return torch.stack([0.15 + 0.7 * columns, 0.8 - 0.6 * rows, 0.2 + 0.5 * disc])[None]


@torch.inference_mode()
def faithful(model):
    """Refuses a model that does not give back what it is given, only larger."""
    given = _picture()
    made = model(given.to(next(model.parameters()).dtype)).float()
    back = F.interpolate(made, size=given.shape[-2:], mode='area')
    # (« not under »: a picture of no numbers is refused as well.)
    if not float((back - given).abs().mean()) < FAR:
        raise ValueError(
            'Cet agrandisseur ne rend pas l’image qu’on lui donne : Axolithe ne sait pas le calculer correctement. '
            'Choisissez-en un autre.'
        )


_TRIED = set()


def tried(path, model):
    """`faithful`, once for each file as long as it does not change."""
    key = str(path), residency.RESIDENCY._stamp(path)[:2]
    if key not in _TRIED:
        faithful(model)
        _TRIED.add(key)
