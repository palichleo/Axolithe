"""The LoRAs of a model, whatever their kind and the tool that wrote them.

A kind is a module of this package (KINDS): the endings of its tensors (`ROLES`), what a whole one needs (`missing`),
whether its sizes are those of a layer (`fits`), and the change it makes to one (`change`), always in the same form
(runner.models.adapters.form). Adding one touches nothing else. A layer may have several, and DoRA goes over the others.

- `check(entries, model)`: refuses a LoRA from the headers alone, before anything is loaded;
- `find(entries, model)`: what it has for each tensor of the model;
- `changed(found, …)`: the change of one of them, once its tensors are open.

The formulas are those of LyCORIS (1e08077, 15 December 2026) and of PEFT (ffbece5, 23 December 2026), both Apache-2.0.
"""

import json
import math
import re

from runner.models.adapters import difference, dora, glora, ia3, loha, lokr, lora, names, oft
from runner.models.adapters.form import flat, joined

KINDS = (lora, lokr, loha, glora, oft, ia3, difference)
ALPHA = 'alpha'
ENDINGS = {ending: (kind, role) for kind in (*KINDS, dora) for ending, role in kind.ROLES.items()}
ENDINGS[ALPHA] = (None, ALPHA)
# What a file of diffusers says of its adapter, as PEFT's configuration does.
CONFIG = 'lora_adapter_metadata'


class Refused(ValueError):
    """A LoRA that a model does not take. `reason`: 'other' (made for another model), 'cut', 'kind', 'part' or 'file'
    (no LoRA at all); `about`: the kind, or the part, it is about."""

    def __init__(self, reason, text, about=''):
        super().__init__(text)
        self.reason, self.about = reason, about


class Found:
    """What a LoRA file has for a layer: `keys` {role: its tensor}, `kinds` those it is made of, `place` which layer."""

    def __init__(self, stem, keys, kinds, place):
        self.stem, self.keys, self.kinds, self.place = stem, keys, kinds, place


def _roles(kind):
    more = getattr(kind, 'WITH', {}).values()
    return {*kind.ROLES.values(), *(role for meant in more for role in meant.values())}


def _grouped(entries):
    """({layer as the file names it: {role: its tensor}}, the tensors no kind has)."""
    stems, others, beside = {}, [], {}
    for key in entries:
        if key == '__metadata__':
            continue
        stem, ending = names.cut(key, ENDINGS)
        if ending is None:
            others.append(key)
            continue
        kind, role = ENDINGS[ending]
        stems.setdefault(stem, {})[role] = key
        for more, meant in getattr(kind, 'WITH', {}).get(ending, {}).items():
            beside[stem + '.' + more] = stem, meant
    for key in others:
        if key in beside:
            stem, role = beside[key]
            stems[stem][role] = key
    return stems, [key for key in others if key not in beside]


_last = []


def _names(model, called):
    """The names of a model's layers, kept for the next LoRA asked of the same header: a folder holds fifty."""
    if not _last or _last[0] is not model or _last[1] is not called:
        _last[:] = model, called, names.Names(model, lambda key: model[key]['shape'], called)
    return _last[2]


def find(entries, model, called=None):
    """({tensor of the model: [what the file has for it]}, {layer: what it lacks}, the tensors that find no place).

    `entries`, `model`: the headers of the two files. What a layer has is listed for each tensor of the model it
    changes; `called`, for a model whose layers go under two names, lets the LoRA have either."""
    stems, left = _grouped(entries)
    known = _names(model, called)
    start = known.beginning(stem for stem, keys in stems.items() if set(keys) != {ALPHA})
    found, lacking = {}, {}
    for stem, keys in stems.items():
        if set(keys) == {ALPHA}:
            # (It changes nothing: some tools leave one for each layer they could have changed.)
            continue
        kinds = [kind for kind in KINDS if _roles(kind) & set(keys)]
        places = known.places(stem.removeprefix(start)) if stem.startswith(start) else []
        if not places or not kinds:
            left += keys.values()
            continue
        missing = [role for role in (kind.missing(set(keys)) for kind in kinds) if role]
        if missing:
            lacking[stem] = missing[0]
            continue
        for place in places:
            one = Found(stem, keys, kinds, place)
            for tensor in place.tensors.values():
                found.setdefault(tensor.removeprefix(names.OWN), []).append(one)
    return found, lacking, sorted(left)


def _fits(one, entries, model):
    """Whether what a LoRA has for a layer is of its size."""
    place = one.place
    wanted = {name: list(model[key]['shape']) for name, key in place.tensors.items()}
    for shape in wanted.values():
        if place.into:
            shape[0] //= place.into[2]
        if place.taken:
            shape[0] = sum(model[tensors['weight']]['shape'][0] for tensors in place.beside)
    shapes = {role: list(entries[key]['shape']) for role, key in one.keys.items()}
    if math.prod(shapes.pop(ALPHA, [])) != 1:
        raise Refused('other', 'Invalid LoRA alpha')
    length = shapes.pop('length', None)
    if 'weight' not in wanted:
        return set(shapes) == {'diff_b'} and length is None and difference.fits(shapes, wanted)
    if length is not None:
        if any(getattr(kind, 'MULTIPLIES', False) for kind in one.kinds) or not dora.fits(length, wanted['weight']):
            return False
    return all(
        kind.fits({role: shape for role, shape in shapes.items() if role in _roles(kind)}, wanted) for kind in one.kinds
    )


def misfit(found, entries, model):
    """The first tensor of a LoRA that is not of the size of its layer, None when all are."""
    for one in {id(one): one for held in found.values() for one in held}.values():
        if not _fits(one, entries, model):
            return next(iter(one.keys.values()))
    return None


def configuration(metadata):
    """What PEFT's configuration says of an adapter, {} when its file does not have it. (diffusers puts the part of
    the model before each name.)"""
    try:
        said = json.loads((metadata or {}).get(CONFIG) or '{}')
        return {key.rpartition('.')[2]: value for key, value in said.items()}
    except (ValueError, AttributeError):
        return {}


def _unknown(entries, left):
    """The kind of the tensors no kind here has, as the file names it (the algorithm of its training), else as they
    end."""
    said = entries.get('__metadata__') or {}
    try:
        algorithm = json.loads(said.get('ss_network_args') or '{}').get('algo')
    except (ValueError, AttributeError):
        algorithm = None
    if algorithm and str(algorithm).lower() not in ('lora', 'locon', *(kind.NAME.lower() for kind in KINDS)):
        return str(algorithm)
    return max((key.rpartition('.')[2] for key in left), key=len)


def check(entries, model, called=None):
    """Refuses a LoRA that is not for this model, that is cut, or of a kind that is not read: every tensor of it must be
    for a layer of the model, at its size. `entries` and `model` are the headers of the two files."""
    found, lacking, left = find(entries, model, called)
    strange = [key for key in left if names.cut(key, ENDINGS)[1] is None]
    plain = [key for key in strange if key.endswith(('.weight', '.bias'))]
    if (
        plain
        and not found
        and not lacking
        and len(plain) == len([key for key in entries if key.endswith(('.weight', '.bias'))])
    ):
        # (A whole model, or a part of one, taken for a LoRA.)
        raise Refused('file', 'Not a LoRA: none of its tensors is one of an adapter')
    if not found and not lacking and (len(left) > len(strange) or len(strange) == len(plain)):
        # (Before what else it holds: of another model, a part of it says nothing.)
        raise Refused('other', 'Incompatible LoRA: none of its layers belongs to this model (made for another one?)')
    if len(strange) > len(plain):
        kind = _unknown(entries, [key for key in strange if key not in plain])
        raise Refused('kind', f'Unsupported LoRA kind ({kind})', kind)
    said = configuration(entries.get('__metadata__'))
    for one in (one for held in found.values() for one in held):
        for kind in one.kinds:
            if getattr(kind, 'unread', lambda *_: False)(set(one.keys), said):
                raise Refused('kind', f'Unsupported LoRA kind ({kind.NAME})', kind.NAME)
    wrong = misfit(found, entries, model)
    if wrong:
        raise Refused('other', 'Incompatible LoRA target/pair: ' + wrong)
    if len(left) > len(strange):
        foreign = min({*left} - {*strange})
        raise Refused('other', f'Incompatible LoRA: its layers are not all of this model ({foreign})')
    if lacking:
        stem, role = next(iter(lacking.items()))
        raise Refused('cut', f'Incomplete LoRA: {stem} has no « {role} »')
    if plain:
        # (What a control or a projector of the training adds beside the layers: this model has no such part.)
        part = plain[0].rpartition('.')[0]
        raise Refused('part', f'Unsupported LoRA part ({part})', part)


def described(store):
    """The header of an open file, as `find` reads it: {name: {'shape'}}. A size is asked for only when it is used."""

    class Shape:
        def __init__(self, key):
            self.key = key

        def __getitem__(self, _name):
            return list(store.get_slice(self.key).get_shape())

    held = {key: Shape(key) for key in store.keys()}
    metadata = getattr(store, 'metadata', lambda: None)()
    return dict(held, __metadata__=metadata) if metadata else held


def opened(stack, stores, loras):
    """Opens the LoRAs of a creation beside its model: their files in `stores`, closed with `stack`. Returns what the
    pool takes, [(store, strength)]."""
    from runner.models.residency import open_store

    held = []
    for index, item in enumerate(loras):
        stores[f'lora-{index}'] = stack.enter_context(open_store(item['path']))
        held.append((f'lora-{index}', item['strength']))
    return held


class Parts:
    """The tensors of a LoRA for one layer, as its kind asks for them. `plain`: gives a tensor of the model as plain
    32-bit floats."""

    def __init__(self, one, store, plain, strength, device, dtype):
        self.one, self.store, self.plain = one, store, plain
        self.strength, self.device, self.dtype = strength, device, dtype
        self.config = configuration(getattr(store, 'metadata', lambda: None)())

    def has(self, role):
        return role in self.one.keys

    def mapped(self, role):
        """A tensor where its file is read, nothing copied."""
        return self.store.get_tensor(self.one.keys[role])

    def take(self, role):
        return self.mapped(role).to(self.device)

    def alpha(self):
        return self.mapped(ALPHA).item() if self.has(ALPHA) else None

    def scale(self, rank):
        """What a product of this rank is multiplied by: alpha / rank, or alpha / √rank for an « rsLoRA »; 1 when the
        file gives no alpha. (LyCORIS writes the alpha of an rsLoRA so that alpha / rank is right: nothing to know
        there.)"""
        alpha = self.alpha()
        if alpha is not None:
            return alpha / rank
        said = self.config
        alpha = said.get('lora_alpha', said.get('alpha'))
        alpha = _pattern(said.get('alpha_pattern'), self.one.stem, alpha)
        if alpha is None:
            return 1
        return alpha / (math.sqrt(rank) if said.get('use_rslora') else rank)

    def _of_model(self, name):
        place = self.one.place
        if place.taken:
            import torch

            held = [self.plain(tensors[name]) for tensors in place.beside if name in tensors]
            return flat(torch.cat(held))
        if name not in place.tensors:
            return None
        whole = flat(self.plain(place.tensors[name]))
        if place.into:
            first, rows, count = place.into
            whole = whole[first : first + rows // count]
        return whole

    def weight(self):
        """The model's own matrix, [outputs, inputs]."""
        return self._of_model('weight')

    def bias(self):
        held = self._of_model('bias')
        return None if held is None else held.flatten()


def _pattern(patterns, stem, default):
    """What PEFT sets for some layers apart: the first name, or pattern, the layer ends with."""
    for pattern, value in (patterns or {}).items():
        if re.match(rf'(.*\.)?({pattern})$', stem):
            return value
    return default


def changed(one, store, plain, strength, device, dtype):
    """The change a LoRA makes to a layer at this strength (runner.models.adapters.form.Change)."""
    lengths = 'length' in one.keys
    parts = Parts(one, store, plain, 1.0 if lengths else strength, device, dtype)
    made = joined(kind.change(parts) for kind in one.kinds)
    if lengths:
        made = dora.lengthened(made, parts.take('length'), parts.weight(), strength)
    place = one.place
    if place.into:
        return made.part(parts.weight, into=place.into[:2])
    return made.part(parts.weight, taken=place.taken) if place.taken else made


def moved(value, key, changes):
    """A tensor of the model that is no layer of the pool (a norm, a table, a convolution), `value`, with what each
    LoRA adds to it, one after the other. `changes`: [(what it has for it, its change)]."""
    for one, change in changes:
        if one.place.tensors.get('bias') == key:
            if change.bias is not None:
                value = value.to(change.bias.dtype) + change.bias.to(value.device)
            continue
        if change.after or change.before:
            value = value.float() + change.dense(flat(value.float())).reshape(value.shape)
            continue
        for term in change.terms:
            value = term.onto(value)
    return value
