"""Krea 2 checkpoint checks: tensor signatures, INT8 scales and LoRA targets (was part of headers.py)."""

import functools

from runner.models import adapters, naming
from runner.models.headers import header
from runner.models.precision import scale_fits
from runner.said import about

SIGNATURES = {
    'model': {
        'img_in.weight': [6144, 64],
        'final_layer.linear.weight': [64, 6144],
        'transformer_blocks.0.attn.to_q.weight': [6144, 6144],
        'text_fusion.projector.weight': [1, 12],
    },
    'textEncoder': {'model.embed_tokens.weight': [151936, 2560], 'model.layers.35.self_attn.q_norm.weight': [128]},
    'vae': {
        'encoder.conv1.weight': [96, 3, 3, 3, 3],
        'decoder.conv1.weight': [384, 16, 3, 3, 3],
        'conv2.weight': [16, 16, 1, 1, 1],
    },
}


@functools.cache
def called():
    """What diffusers calls a weight of the model: a file has the names of Krea or those of diffusers."""
    from diffusers.utils import import_utils

    # Native SDPA/cuDNN is used; SageAttention's optional import initializes CUDA during preflight.
    import_utils._sageattention_available = False
    from diffusers.loaders.single_file_utils import convert_krea2_transformer_checkpoint_to_diffusers

    return naming.through(convert_krea2_transformer_checkpoint_to_diffusers)


def validate_signature(role, header):
    if role == 'model':
        told = {}
        for key, entry in header.items():
            if told.setdefault(called()(key), entry) is not entry:
                raise ValueError('Incompatible model checkpoint: the same weight under two names, ' + key)
        header = told
    for key, shape in SIGNATURES[role].items():
        if header.get(key, {}).get('shape') != shape:
            raise ValueError('Incompatible ' + role + ' checkpoint: ' + key)


def check_lora(entries, model):
    """Refuses a LoRA that is not for this model, from the headers of the two files."""
    adapters.check(entries, model, called())


def validate_krea2_components(job):
    """Checks Krea2 tensor signatures, INT8 scales and LoRA targets before any GPU work."""
    # The tokenizer is a folder, not a checkpoint: it is checked by preflight and the pipeline.
    headers = {role: header(path) for role, path in job['components'].items() if role != 'tokenizer'}
    for role in SIGNATURES:
        validate_signature(role, headers[role])
    for role in ('model', 'textEncoder'):
        entries = headers[role]
        for key, entry in entries.items():
            if key == '__metadata__':
                continue
            if entry['dtype'] == 'I8' and key.endswith('.weight'):
                scale = entries.get(key[:-7] + '.weight_scale', {})
                if not scale_fits(scale.get('shape', [None]), entry['shape'][0]):
                    with about(job['components'][role]):
                        raise ValueError('Missing/incompatible INT8 scale: ' + key)
    for item in job['loras']:
        with about(item['path']):
            check_lora(header(item['path']), headers['model'])
    return headers
