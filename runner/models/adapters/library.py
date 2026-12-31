"""What a family takes of the LoRAs of a folder, told from their headers before one is chosen."""

import re

from runner.models import naming, pieces
from runner.models.adapters import Refused
from runner.models.adapters.shared import part_of
from runner.models.headers import header

# Where the tools that write a LoRA say what model it was made for, the surest first.
SAYS = ('ss_base_model_version', 'modelspec.architecture', 'base_model')


def made_for(entries, loras):
    """The model a file says it was made for, when it is not one of this family (`says` of its `loras`, patterns);
    None when it is, or when the file says nothing: a model close to another has its layers, at their sizes."""
    metadata = entries.get('__metadata__') or {}
    told = [str(metadata[key]).removesuffix('/lora').strip() for key in SAYS if metadata.get(key)]
    known = [re.compile(pattern, re.IGNORECASE) for pattern in loras.get('says', ())]
    if not told or not known or any(pattern.search(name) for pattern in known for name in told):
        return None
    return told[0][:80]


def told(params):
    """{path of a LoRA: {reason, about} when this model does not take it, {madeFor} when it says another one}, for the
    files `components` of the family `pipeline`."""
    from runner.registry import family, pipeline

    manifest = family(params['pipeline'])
    loras, components = manifest['loras'], params['components']
    naming.declare(manifest, components)
    pieces.declare(components, params.get('pieces'))
    module = pipeline(params['pipeline'])
    guides = getattr(module, 'guides', lambda _entries: False)
    parts = {part: said['component'] for part, said in loras.get('parts', {'': dict(component='model')}).items()}
    models = {part: header(components[role]) for part, role in parts.items()}
    result = {}
    for path in params['loras']:
        own = part_of(path, loras)
        try:
            entries = header(path)
            for part, model in models.items():
                if own in (None, part):
                    module.check_lora(entries, model)
        except Refused as refusal:
            result[path] = dict(reason=refusal.reason, about=refusal.about)
        except (ValueError, OSError):
            # (A file that does not open, cut short, or of no kind the engine reads.)
            result[path] = dict(reason='cut', about='')
        else:
            other = made_for(entries, loras)
            if guides(entries):
                # (It reads another video beside the one it makes: taken with it alone, never as a style.)
                result[path] = dict(reason='guide', about='')
            else:
                result[path] = dict(madeFor=other) if other else {}
    return result
