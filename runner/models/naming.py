"""The names a file gives its weights, turned into those the engine reads.

The same weights go under several names: a prefix before each, an older way of numbering the layers. What a
family takes is data of its manifest (`naming` of a component, runner/families/*.json), read the same way here
and by the application (rust/crates/axolithe-models/src/rangement.rs), so that neither takes a file the other
refuses. No rule is written for one file:

- `inside`: the tables a pickled file may keep its weights in, opened in this order;
- `prefixes`: the first of them that begins a name of the file is taken off every name it begins;
- `renames`: pairs, how a name begins and how it begins for the engine; the first that fits a name is used.
  `{}` is a number, put back in the same order.

A name no rule fits stays as it is, and the checks of the family then ask that every weight finds its place at
its size: nothing is taken for nearly right. The files of a job are declared as it begins (`declare`): whoever
reads their header (runner.models.headers, runner.models.residency, runner.models.precision) then reads the
names of the engine.
"""

import functools
import json
import os
import re

from runner.models import torchao

# What the files of the last jobs are named by: {path: its rule}.
_rules = {}


def _key(path):
    return os.path.normcase(os.path.abspath(str(path)))


def declare(manifest, components):
    """The files of a job, each named as its component of the family says."""
    for role, path in components.items():
        rule = manifest['components'].get(role, {}).get('naming')
        if rule:
            _rules[_key(path)] = rule
        else:
            _rules.pop(_key(path), None)


def rule_of(path):
    """The rule a file was declared with, None without one."""
    return _rules.get(_key(path)) if _rules else None


def through(convert):
    """The name diffusers has for a weight, from its own table of a model (`convert`, of
    diffusers.loaders.single_file_utils), whichever of the two names it is given: the table leaves the names of
    diffusers as they are. So a model known by both is never told by a list of ours."""
    import torch

    @functools.cache
    def called(name):
        # (Six values: a table may cut one in six.)
        # (One it has no place for, in a file that holds other models too, stays as it is.)
        return next(iter(convert({name: torch.empty(6, device='meta')})), name)

    return called


def opened(rule, table):
    """The weights of a pickled file: those of the tables it keeps them in, or the file itself."""
    for name in (rule or {}).get('inside', ()):
        if isinstance(table.get(name), dict):
            table = table[name]
    return table


def table(rule, names):
    """{name in the file: name for the engine}, for these names in their order."""
    names = [name for name in names if name != '__metadata__']
    prefix = next((p for p in rule.get('prefixes', ()) if any(name.startswith(p) for name in names)), '')
    renames = [
        (re.compile(re.escape(theirs).replace(r'\{\}', '([0-9]+)')), ours) for theirs, ours in rule.get('renames', ())
    ]
    found, taken = {}, {}
    for name in names:
        ours = name.removeprefix(prefix)
        for pattern, replaced in renames:
            fits = pattern.match(ours)
            if fits:
                numbers = iter(fits.groups())
                ours = re.sub(r'\{\}', lambda _: next(numbers), replaced) + ours[fits.end() :]
                break
        if ours in taken:
            raise ValueError(f'Incompatible model checkpoint: {taken[ours]} and {name} are the same weight')
        found[name], taken[ours] = ours, name
    return found


def renamed(rule, held):
    """`held` (the header of a file, or its weights by their name) under the names of the engine, in the same
    order. What a header says of its layers (`_quantization_metadata`) follows them. A file of torchao is first told
    as the others are (runner.models.torchao): it needs no rule."""
    held = torchao.arranged(held)
    if not rule:
        return held
    names = table(rule, held)
    if all(name == ours for name, ours in names.items()):
        return held
    result = {names.get(name, name): value for name, value in held.items()}
    metadata = held.get('__metadata__')
    if isinstance(metadata, dict) and '_quantization_metadata' in metadata:
        result['__metadata__'] = dict(metadata, _quantization_metadata=_layers(metadata, names))
    return result


def placed(model, held, called):
    """Refuses weights (`held`, or their entries in a header, by the names of the engine) that are not those of
    `model`, an empty one: each has its place, at its size, and none is missing."""
    wanted = {name: tuple(value.shape) for name, value in model.state_dict().items()}
    for name, shape in wanted.items():
        if name not in held:
            raise ValueError(f'Not a {called} model: {name} is missing')
        found = held[name]
        if tuple(found['shape'] if isinstance(found, dict) else found.shape) != shape:
            raise ValueError(f'Unexpected {called} tensor size: {name}')
    extra = next((name for name in held if name not in wanted), None)
    if extra is not None:
        raise ValueError(f'Unsupported {called} tensor: {extra}')


def _layers(metadata, names):
    """The note of a header on its layers, each under the name its weight has for the engine."""
    note = metadata['_quantization_metadata']
    try:
        said = json.loads(note)
        layers = said['layers'].items()
    except (ValueError, TypeError, KeyError, AttributeError):
        return note
    stems = {layer: names.get(layer + '.weight', layer + '.weight').removesuffix('.weight') for layer, _ in layers}
    return json.dumps(dict(said, layers={stems[layer]: held for layer, held in layers}))
