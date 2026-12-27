"""The headers of public model files, for the tests: what each names its weights, their type and their size.

`fixtures/modeles/*.json` holds them, read on 27/12/2026 from the files themselves (no weight is kept): a layer that
comes back is written once, « blocks.[0-27].attn.wq.weight ». The server reads the same files in its own tests
(rust/crates/axolithe-models/src/rangement/essais.rs), and `fixtures/modeles-verdicts.json` says what both must
answer: the components each file is taken as, no other.
"""

import json
from pathlib import Path
import re

from runner.models import naming, precision, residency
from runner.registry import family

FOLDER = Path(__file__).parent / 'fixtures' / 'modeles'
REPEATED = re.compile(r'\[(\d+)-(\d+)\]')


def spread(short):
    """{name: value} with each « [a-b] » written out."""
    found = {}
    for name, value in short.items():
        numbers = REPEATED.search(name)
        if numbers is None:
            found[name] = value
            continue
        for number in range(int(numbers[1]), int(numbers[2]) + 1):
            found.update(spread({name[: numbers.start()] + str(number) + name[numbers.end() :]: value}))
    return found


def verdicts():
    """{file: the components it is taken as}."""
    return json.loads((FOLDER.parent / 'modeles-verdicts.json').read_text(encoding='utf-8'))


def header(name):
    """The header of one of these files, as runner.models.headers reads it."""
    held = json.loads((FOLDER / (name + '.json')).read_text(encoding='utf-8'))
    metadata = dict(held.get('metadata', {}))
    if 'layers' in held:
        layers = {layer: {'format': kind} for layer, kind in spread(held['layers']).items()}
        metadata['_quantization_metadata'] = json.dumps({'layers': layers})
    # A file of torchao says what each of its layers is; one of Unsloth, which it has turned.
    metadata.update((layer, json.dumps(said)) for layer, said in spread(held.get('torchao', {})).items())
    if 'unsloth' in held:
        said = held['unsloth']
        turned = [list(spread({layer: None})) for layer in said.get('activation_rotation_fqns', ())]
        turned = dict(activation_rotation_fqns=sum(turned, [])) if turned else {}
        metadata['unsloth_metadata'] = json.dumps(said | turned)
    found = {'__metadata__': metadata} if metadata else {}
    for key, (dtype, shape) in spread(held['tensors']).items():
        found[key] = dict(dtype=dtype, shape=shape)
    return found


def note(name):
    """What such a file writes beside each of its layers (`.comfy_quant`), None without one."""
    return json.loads((FOLDER / (name + '.json')).read_text(encoding='utf-8')).get('note')


def as_read(pipeline, role, held):
    """A header, or weights by their name, under the names the engine reads: the rule of the family's manifest."""
    return naming.renamed(family(pipeline)['components'][role].get('naming'), held)


class Opened:
    """An open file as `Notes` asks for it, its weights empty."""

    def __init__(self, held, note):
        self.held, self.note = held, note

    def keys(self):
        return [key for key in self.held if key != '__metadata__']

    def metadata(self):
        return self.held.get('__metadata__')

    def get_tensor(self, key):
        import torch

        if key.endswith('.comfy_quant'):
            return torch.frombuffer(bytearray(json.dumps(self.note).encode()), dtype=torch.uint8)
        if key.endswith('.scale_input'):
            return torch.ones(1)
        if key.endswith('.weight_zero_point'):
            return torch.zeros(1)
        entry = self.held[key]
        return torch.empty(entry['shape'], dtype=getattr(torch, residency._DTYPES[entry['dtype']]), device='meta')


def _krea2(role):
    def check(held):
        from runner.models import krea2_headers, krea2_shapes

        krea2_headers.validate_signature(role, held)
        krea2_shapes.validate_shapes({role: held})

    return check


def _ltx25(role):
    def check(held):
        from runner.models import ltx25

        if role == 'upscaler':
            return ltx25.latent_upscaler(held)
        if role == 'model' and not any('.audio_attn1.' in key for key in held):
            # (Told without building the model: a third of a second a file.)
            raise ValueError('Unsupported LTX2.5 model')
        beside = dict(textEncoder='ltx25_te_bf16', vae='ltx25_vae', audioVae='ltx25_audio')
        headers = {name: header(file) for name, file in beside.items()} | {'model': {}, role: held}
        ltx25.validate_layout(headers, ['model', 'connectors'] if role == 'model' else [role])

    return check


def _qwen(held):
    from runner.models import qwen_image

    qwen_image.validate_layout(held, '2509')


def _wan22(**which):
    def check(held):
        from runner.models import wan22

        wan22.validate_layout(held, **which)

    return check


def _scail2(held):
    from runner.models import wan_scail2

    wan_scail2.validate_layout(held)


def _moss(held):
    import torch

    from runner.models import moss_image

    with torch.device('meta'):
        model = moss_image.MossImage(**moss_image.config(held))
    moss_image.names(model, held)


def _seedvr2(held):
    from runner.models import seedvr2

    seedvr2.layout(held)


def _network(module):
    def check(held):
        import torch

        held = {key: entry for key, entry in held.items() if key != '__metadata__'}
        module().layout({key: torch.empty(entry['shape'], device='meta') for key, entry in held.items()})

    return check


def _upscaler(held):
    """Ours, or a network of spandrel: known by its names, then built and given weights of zero."""
    import torch

    from runner.models import enlargers, rrdbnet

    held = {key: entry for key, entry in held.items() if key != '__metadata__'}
    empty = {key: torch.empty(entry['shape'], device='meta') for key, entry in held.items()}
    if rrdbnet.ours(empty):
        return rrdbnet.layout(empty)
    if not enlargers.known(empty):
        return enlargers.load(empty)
    weights = {}
    for key, entry in held.items():
        weights[key] = torch.zeros(entry['shape'], dtype=getattr(torch, residency._DTYPES[entry['dtype']]))
        if key.endswith('.rpe_biases'):
            # (DAT says the sides of its windows in the last row of this table, not by a size.)
            area = held[key.replace('rpe_biases', 'relative_position_index')]['shape'][0]
            sides = [(a, area // a) for a in range(2, area) if area % a == 0]
            sides = [pair for pair in sides if (2 * pair[0] - 1) * (2 * pair[1] - 1) == entry['shape'][0]]
            weights[key][-1] = torch.tensor(sides[0 if key.split('.')[-2] == '0' else -1]) - 1
    return enlargers.load(weights)


def _rife():
    from runner.models import rife

    return rife


# The checks a file passes before a creation, for each component whose layout the engine reads whole from a header.
CHECKS = {
    'krea2.model': _krea2('model'),
    'krea2.textEncoder': _krea2('textEncoder'),
    'krea2.vae': _krea2('vae'),
    'ltx25.model': _ltx25('model'),
    'ltx25.textEncoder': _ltx25('textEncoder'),
    'ltx25.vae': _ltx25('vae'),
    'ltx25.audioVae': _ltx25('audioVae'),
    'ltx25.upscaler': _ltx25('upscaler'),
    'moss.model': _moss,
    'qwen_image_edit.model': _qwen,
    'realesrgan_image.upscaler': _upscaler,
    'realesrgan_video.upscaler': _upscaler,
    'rife.interpolator': _network(_rife),
    'seedvr2.model': _seedvr2,
    'wan22.model': _wan22(),
    'wan22.modelLow': _wan22(),
    'wan22_camera.model': _wan22(camera=True),
    'wan22_text.model': _wan22(text=True),
    'wan22_text.modelLow': _wan22(text=True),
    'wan_scail2.model': _scail2,
}


def refusal(where, name):
    """Why the engine refuses the file `name` as the component `where` (« krea2.model »), None when it takes it."""
    pipeline, role = where.split('.')
    try:
        held = as_read(pipeline, role, header(name))
        CHECKS[where](held)
        if family(pipeline)['components'][role].get('reads'):
            notes = precision.Notes(Opened(held, note(name)))
            for key in held:
                if key.endswith('.weight'):
                    notes.rotation(key, notes.store.get_tensor(key))
    except ValueError as error:
        return str(error)
    return None
