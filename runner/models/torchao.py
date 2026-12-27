"""The layout torchao gives a quantised file (those of Unsloth, and of whoever saves a diffusers model quantised by
torchao), told as the one this engine reads. Known once, for every family.

Such a file has no `<layer>.weight` where it is quantised, but `<layer>._weight_qdata` (what is stored) and
`<layer>._weight_scale`, with what they are in its header: `{'_type': 'Int8Tensor', '_data': {...}}` under the name
of the weight. The numbers are those of the other files: a row of the weight is what is stored times the scale of
that row. Only the names and the note differ, so only they are changed, in the header: nothing is written again, and
the layers are computed by the same kernels.

What the numbers mean is read, never supposed: another type of tensor, another block, a tensor more beside the
weight, a setting not known here or a rotation of another kind is refused with its name. Taken for what we know, it
would have given noise without a word. The application reads the same headers the same way
(rust/crates/axolithe-models/src/torchao.rs), and refuses the same ones.
"""

import json

STORED = '._weight_qdata'
# What a layer keeps beside what is stored, and the name of it for this engine.
BESIDE = {'qdata': '.weight', 'scale': '.weight_scale', 'zero_point': '.weight_zero_point'}
# The types read, and what the engine calls them (runner.models.precision).
KINDS = {'Int8Tensor': 'int8_tensorwise', 'Float8Tensor': 'float8_e4m3fn'}
# What a type says of itself that does not change the weight: how torchao would round what the layer reads (this
# engine does it its own way), the kernel it would call, the precision the weight stands for.
UNTOLD = {'act_quant_kwargs', 'reduce_range', 'mm_config', 'kernel_preference', 'dtype'}
# The rotation of the one tool that turns such a file (Unsloth, « INT8-ConvRot »): the regular Hadamard matrix of
# runner.convert, applied to groups of columns. Its files say it for the whole file, and name its layers.
ROTATION = 'convrot_hadamard_v1'
ROTATED = ('activation_rotation', 'activation_rotation_group', 'activation_rotation_fqns')
TURNED = ('rotat', 'convrot', 'hadamard')
# What the same tool puts before the name of a weight that is in no layer (LTX 2.5: `unsloth_root::scale_shift_table`).
ROOT = 'unsloth_root::'


def refused(kind, layer):
    from runner.models.precision import refused

    return refused('torchao ' + kind, layer)


def _said(text):
    try:
        found = json.loads(text)
    except (TypeError, ValueError):
        return {}
    return found if isinstance(found, dict) else {}


def _kind(said, held, layer):
    """What the engine calls the format of a layer, from what the header says of it (`said`) and the tensors the
    file has for it (`held`, by their part)."""
    kind = said.get('_type')
    if kind not in KINDS:
        raise refused(str(kind or 'sans description'), layer)
    data, parts = said.get('_data'), said.get('_tensor_data_names')
    if not isinstance(data, dict) or not isinstance(parts, list) or not {'qdata', 'scale'} <= set(parts):
        raise refused(kind + ' incomplet', layer)
    known = UNTOLD | {'block_size'}
    other = sorted({name for name, value in data.items() if value is not None} - known | set(parts) - set(BESIDE))
    if other:
        raise refused(f'{kind} ({", ".join(other)})', layer)
    if set(parts) != set(held):
        raise refused(kind + ' incomplet', layer)
    shape = list(held['qdata']['shape'])
    # One scale a row, or one for the whole matrix: a scale for each group of a row is not read.
    if len(shape) != 2 or data.get('block_size') not in ([1, shape[1]], shape):
        raise refused(f'{kind} par blocs de {data.get("block_size")}', layer)
    if list(held['scale']['shape']) != [shape[0] // data['block_size'][0], 1]:
        raise refused(kind + ' incomplet', layer)
    if held['qdata']['dtype'] != ('I8' if kind == 'Int8Tensor' else 'F8_E4M3'):
        raise refused(f'{kind} en {held["qdata"]["dtype"]}', layer)
    return KINDS[kind]


def _rotated(metadata, layers):
    """{layer: the width of the groups its columns are turned by}, of what the file says of itself."""
    found = {}
    for name, text in metadata.items():
        said = _said(text)
        turn = {key: said.pop(key, None) for key in ROTATED}
        if any(word in (name + ' ' + (json.dumps(said) if said else text)).lower() for word in TURNED):
            raise refused('avec une rotation inconnue', name)
        if not any(turn.values()):
            continue
        kind, group, names = (turn[key] for key in ROTATED)
        # A power of four: what the matrix is made of.
        known = type(group) is int and group > 1 and group.bit_count() == 1 and group.bit_length() % 2 == 1
        if kind != ROTATION or not known or not isinstance(names, list) or not names:
            raise refused(f'avec une rotation inconnue ({kind}, {group})', name)
        for layer in names:
            held = layers.get(layer)
            if held is None or held[0] != 'int8_tensorwise' or held[1][1] % group:
                raise refused(f'avec une rotation inconnue ({kind}, {group})', str(layer))
            found[layer] = group
    return found


def arranged(held):
    """The header of a file (`held`, as runner.models.headers reads it) in the layout this engine reads; itself
    when it is not one of torchao."""
    stored = [name.removesuffix(STORED) for name in held if name.endswith(STORED)]
    if not stored:
        return held
    metadata = dict(held.get('__metadata__') or {})
    names, layers = {}, {}
    for layer in stored:
        start = layer + '._weight_'
        parts = {part: held[start + part] for part in BESIDE if start + part in held}
        kind = _kind(_said(metadata.pop(layer + '.weight', None)), parts, layer)
        layers[layer] = kind, parts['qdata']['shape']
        names.update({start + part: layer + BESIDE[part] for part in parts})
    # What the file says of its other tensors: that they are plain ones.
    for name in held:
        said = _said(metadata.pop(name, None)) if name != '__metadata__' else {}
        if said.get('_type') not in (None, 'Tensor') or '._weight_' in name and name not in names:
            raise refused(str(said.get('_type') or name.rpartition('._weight_')[2]), name)
    turned = _rotated(metadata, layers)
    notes = {
        layer: dict(format=kind, **(dict(convrot=True, convrot_groupsize=turned[layer]) if layer in turned else {}))
        for layer, (kind, _shape) in layers.items()
    }
    metadata['_quantization_metadata'] = json.dumps({'format_version': '1.0', 'layers': notes})
    result = {}
    for name, value in held.items():
        ours = names.get(name, name).removeprefix(ROOT)
        if ours in result or ours != name and ours in held:
            raise refused('en double', ours)
        result[ours] = value
    result['__metadata__'] = metadata
    return result
