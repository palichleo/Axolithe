"""A model's file written again as INT8 ConvRot, the format this engine computes fastest with.

    python -s -m runner.convert SOURCE [SOURCE ...] TARGET.safetensors [--device cpu]

On an RTX 4070 SUPER a linear layer of LTX 2.5 computes three times faster from INT8 weights
(comfy-kitchen's kernel: a product of 8-bit integers) than from weights that are turned back
into 16-bit floats first, whatever they were stored as: 0.8 ms against 2.5 ms for a 4096 x 4096
layer, and a whole step of LTX 2.5 in 1.25 s from the official INT8 file against 2.74 s from an
« fp8 scaled » one (measured on 19 November 2026). The conversion itself costs
nothing at each step: it is the product that differs.

Some layers, or all, can be given 4 or 6 bits a weight instead of 8 (runner.widths, what each layer reads staying in
8 bits): by a split written beforehand (`--bits FILE.json`, {layer: 4, 6 or 8}), or chosen here from the probe of the
model for the weights to take `--octets N` at most (`--sonde FILE.json --octets N`, runner.split). A layer the split
does not name stays in 8 bits.

Several SOURCEs are the pieces of one safetensors model, given in order by the application, which joined them
(`axolithe_models::reunis`): they are read as one file. SOURCE is a safetensors file (an original in 16 or 32-bit floats; 8-bit floats, « fp8 scaled » or not) or a
GGUF file (Q8_0, Q4_K... or plain floats: see runner.models.gguf). What is rewritten is what the source itself
stores quantised, its matrices whose rows are a multiple of 256 wide; of an original, those of its blocks (see
`_original`: no name is listed). Each is turned back into plain weights, rotated
(ConvRot: each group of 256 columns through a Hadamard rotation, which spreads the large weights
of a row before they are rounded; the kernel rotates what the layer reads the same way), rounded
to 8-bit integers with one scale a row, and written with the note the engine reads beside an
INT8 layer (`.comfy_quant`). Everything else is copied as it is; a quantised tensor of a GGUF
file that is not such a matrix is written as 16-bit floats. What an « fp8 scaled » file of
ComfyUI stores beside such a matrix for what it reads (`.scale_input`, when it is 1) and the
mark that says the file is one (`scaled_fp8`) are left out: the result is neither.

The result has the layout of the INT8 files published for these models, and is read by the same
code (ComfyUI's as well). From an original it is their equal: rounded once, with the same scales and the same
rotation (eight published files were read on 27/12). From a quantised source it is rounded twice, once by its
source and once here.

One tensor is held at a time: a file of 40 GiB takes no more memory than its largest matrix. The target
appears under its name once it is whole and on the disk; stopped before, it is a `.part`, begun again.
"""

import json
import math
import os
import re
import struct
import sys
import time
import traceback

from runner import split, widths
from runner.models import torchao
from runner.models.headers import header_size
from runner.said import said

GROUP = widths.GROUP
NOTE = widths.note(8)
# 8-bit floats of a safetensors file, and the scale some files store beside them under two names.
FLOAT8 = ('F8_E4M3', 'F8_E5M2')
SCALES = ('.weight_scale', '.scale_weight')
# What the « fp8 scaled » files of ComfyUI store besides: a scale for what each layer reads (1 in
# every file seen: Wan 2.2 Fun Camera's, 406 layers each) and an empty tensor that says the file is
# such a one. Neither belongs in an INT8 file, and the engine has no layer that would read them.
INPUT_SCALE = '.scale_input'
MARK = 'scaled_fp8'
# The note a file may hold beside a matrix, in 8-bit floats as in integers: what the files of ComfyUI
# published since the summer of 2025 say of each of their layers.
BESIDE_NOTE = '.comfy_quant'
PLAIN = ('F32', 'F16', 'BF16')
# Of an original, a matrix is rewritten when its like comes back in this many blocks at least, and when it is no
# smaller than this either way. What is alone of its kind (what reads the picture, the text or the time, what
# gives the answer) touches the whole model and weighs little: it stays in 16 bits. These two numbers give the
# very layers left out of seven published INT8 files (Krea 2, LTX 2.5, Qwen-Image-Edit, MOSS Image, SeedVR2,
# FLUX.3 Klein, SCAIL-2), read on 27/12.
BLOCKS = 3
SMALLEST = 256


def hadamard(size, device=None):
    """The rotation of a group: ConvRot's regular Hadamard matrix (the Kronecker powers of the
    4 x 4 one whose rows each hold a single -1), scaled to keep lengths. It is symmetric and its
    own inverse. The kernel rotates what a layer reads with the same matrix (checked against
    comfy-kitchen's own rotation in the tests): another Hadamard matrix gives noise."""
    import torch

    block = torch.tensor(
        [[1, 1, 1, -1], [1, 1, -1, 1], [1, -1, 1, 1], [-1, 1, 1, 1]], dtype=torch.float32, device=device
    )
    matrix = block
    while matrix.shape[0] < size:
        matrix = torch.kron(matrix, block)
    if matrix.shape[0] != size:
        raise ValueError('A ConvRot group is a power of four wide')
    return matrix / math.sqrt(size)


def rotate(weight, group=GROUP):
    """A matrix with each group of `group` columns rotated. Applied twice, it gives the matrix back."""
    rows, columns = weight.shape
    if columns % group:
        raise ValueError('The rows of a ConvRot matrix are a multiple of its group wide')
    return (weight.reshape(rows, columns // group, group) @ hadamard(group, weight.device)).reshape(rows, columns)


def quantise(weight):
    """A matrix as 8-bit integers and one scale a row: the largest weight of a row is 127."""
    import torch

    scale = (weight.abs().amax(dim=1, keepdim=True) / 127).clamp_min(1e-12)
    return (weight / scale).round().clamp(-127, 127).to(torch.int8), scale.to(torch.float32)


def _original(source):
    """The matrices to rewrite of a file that stores nothing quantised, chosen by what they are, never by their
    name. None when the file has a quantised tensor: its author chose what stays in 16 bits."""
    if any(source.quantised(key) for key in source.tensors):
        return set()
    kinds = {}
    for key, entry in source.tensors.items():
        shape = entry['shape']
        if key.endswith('.weight') and entry['dtype'] in PLAIN and len(shape) == 2:
            if shape[1] % GROUP == 0 and min(shape) >= SMALLEST:
                kinds.setdefault((re.sub(r'\d+', '#', key), tuple(shape)), []).append(key)
    return {key for keys in kinds.values() if len(keys) >= BLOCKS for key in keys}


def _safetensors_header(path):
    with open(path, 'rb') as handle:
        length = header_size(handle.read(8))
        header = json.loads(handle.read(length))
    metadata = header.pop('__metadata__', None) or {}
    return header, {key: value for key, value in metadata.items() if isinstance(value, str)}


class _Safetensors:
    """A safetensors source: its 8-bit float matrices are what is quantised.

    Read a tensor at a time, not through `safe_open`: it maps the file for itself alone, and Windows then
    sets aside as much memory as the file is long. The original of LTX 2.5 (39 GiB) could be opened once
    on a computer of 32 GiB, not twice (27/12)."""

    def __init__(self, paths):
        # The pieces of a model as one file: each tensor where it is once they are put end to end.
        self.tensors, self.metadata, self.pieces, before = {}, {}, [], 0
        for path in paths:
            header, metadata = _safetensors_header(path)
            for key, entry in header.items():
                if key in self.tensors:
                    raise ValueError(f'Deux morceaux de ce modèle tiennent le même poids ({key}).')
                self.tensors[key] = entry | {'data_offsets': [before + at for at in entry['data_offsets']]}
            self.metadata = metadata | self.metadata
            handle = open(path, 'rb')
            start = 8 + header_size(handle.read(8))
            self.pieces.append((before, start, handle))
            before += os.path.getsize(path) - start
        # (A file of torchao is read as the others are: runner.models.torchao.)
        self.tensors = torchao.arranged(self.tensors | {'__metadata__': self.metadata})
        self.metadata = self.tensors.pop('__metadata__')
        # Each scale stored beside a matrix, by the matrix: it is not written again as it is.
        self.scales = {}
        for key in self.tensors:
            for suffix in SCALES:
                weight = key.removesuffix(suffix) + '.weight'
                if key.endswith(suffix) and self.tensors.get(weight, {}).get('dtype') in FLOAT8:
                    self.scales[weight] = key
        # The scale of what a matrix reads, by the matrix, and the marks of an « fp8 scaled » file.
        self.inputs = {}
        for key in self.tensors:
            weight = key.removesuffix(INPUT_SCALE) + '.weight'
            if key.endswith(INPUT_SCALE) and self.tensors.get(weight, {}).get('dtype') in FLOAT8:
                self.inputs[weight] = key
        self.marks = {
            key
            for key, entry in self.tensors.items()
            if key.rpartition('.')[2] == MARK and not math.prod(entry['shape'])
        }
        # What the header says of the layers (runner.models.precision): kept for those that are not
        # rewritten. The note beside a matrix that is goes with the integers it said nothing of.
        try:
            self.declared = dict(json.loads(self.metadata.pop('_quantization_metadata', '{}')).get('layers') or {})
        except (ValueError, TypeError, AttributeError):
            self.declared = {}
        self.notes = {
            key.removesuffix(BESIDE_NOTE) + '.weight': key for key in self.tensors if key.endswith(BESIDE_NOTE)
        }

    def names(self):
        return sorted(self.tensors, key=lambda key: self.tensors[key]['data_offsets'][0])

    def quantised(self, key):
        return self.tensors[key]['dtype'] in FLOAT8

    def raw(self, key):
        begin, end = self.tensors[key]['data_offsets']
        data = bytearray(end - begin)
        before, start, handle = next(piece for piece in reversed(self.pieces) if piece[0] <= begin)
        handle.seek(start + begin - before)
        if handle.readinto(data) != len(data):
            raise ValueError('Ce fichier est incomplet : téléchargez-le à nouveau.')
        return data

    def tensor(self, key):
        import torch

        kinds = (torch.float32, torch.float16, torch.bfloat16, torch.float8_e4m3fn, torch.float8_e5m2)
        entry = self.tensors[key]
        kind = dict(zip(PLAIN + FLOAT8, kinds))[entry['dtype']]
        return torch.frombuffer(self.raw(key), dtype=kind).reshape(entry['shape'])

    def number(self, key):
        """The one value of a tensor that holds one."""
        return float(self.tensor(key).float().reshape(-1)[0])

    def plain(self, key, device):
        import torch

        weight = self.tensor(key).to(device).to(torch.float32)
        scale = self.scales.get(key)
        if not scale:
            return weight
        factor = self.tensor(scale).to(device, torch.float32)
        if weight.ndim == 2 and factor.ndim == 1 and factor.numel() == weight.shape[0]:
            factor = factor[:, None]
        return weight * factor

    def copied(self, key):
        """A tensor that is not rewritten: its type, and its bytes as the file stores them."""
        return self.tensors[key]['dtype'], self.raw(key)

    def close(self):
        for _, _, handle in self.pieces:
            handle.close()


class _Gguf:
    """A GGUF source: its tensors stored in blocks are what is quantised."""

    scales = {}
    inputs = {}
    notes = {}
    declared = {}
    marks = frozenset()

    def __init__(self, path):
        from runner.models import gguf

        self.reader = gguf.Reader(path)
        self.tensors = self.reader.tensors
        kinds = gguf.unread(self.tensors)
        if kinds:
            self.reader.close()
            raise ValueError(gguf.refusal(kinds))
        self.metadata = {
            key: str(value) for key, value in self.reader.metadata.items() if isinstance(value, (str, int, float))
        }

    def names(self):
        return sorted(self.tensors, key=lambda key: self.tensors[key]['data_offsets'][0])

    def quantised(self, key):
        return self.tensors[key]['dtype'] not in PLAIN

    def plain(self, key, device):
        return self.reader.get_tensor(key, device)

    def copied(self, key):
        return self.tensors[key]['dtype'], self.reader.raw(key).numpy().tobytes()

    def close(self):
        self.reader.close()


def _bytes(tensor):
    """The bytes of a tensor as a safetensors file stores them (8-bit floats included, which numpy has not)."""
    import torch

    return tensor.cpu().contiguous().reshape(-1).view(torch.uint8).numpy().tobytes()


def _widths(shapes, bits, probe, octets, other, rounding):
    """{layer: its bits} of the matrices to rewrite (`shapes`, by layer). `other`: the bytes of what is not one."""
    found = dict.fromkeys(shapes, 8)
    if bits is not None:
        for name, layer in split.named(bits, shapes).items():
            if bits[name] not in widths.WIDTHS:
                raise ValueError(f'Une couche se range en 4, 6 ou 8 bits, pas en {bits[name]} ({name}).')
            found[layer] = bits[name]
    elif probe is not None:
        measured = set(split.named(probe, shapes).values())
        rest = other + sum(widths.size(shape, 8) for layer, shape in shapes.items() if layer not in measured)
        found |= split.choose(probe, shapes, octets - rest, rounding)
    return found


def convert(
    source_path, target_path, device=None, report=print, origin=None, bits=None, probe=None, octets=None, rounding=None
):
    """Writes `target_path` from `source_path`, a file or the list of its pieces; returns what was done, in numbers.
    `origin` is the print the application took of the source: the result keeps it, and the application erases a source
    only when a result says it was made from that very one (`axolithe_models::origine`).

    `bits` ({layer: bits}) or `probe` with `octets` (the most the weights may take) give some layers fewer than 8 bits;
    `rounding` says how (runner.widths, `Nearest` unless given)."""
    import torch

    from runner.models import gguf

    if bits is not None and probe is not None or (probe is None) != (octets is None):
        raise ValueError('Donnez un partage des bits, ou une sonde et une taille.')
    rounding = rounding or widths.Nearest()
    if os.path.exists(target_path):
        raise ValueError('Le fichier de destination existe déjà : ' + target_path)
    device = device or ('cuda' if torch.cuda.is_available() else 'cpu')
    pieces = [source_path] if isinstance(source_path, (str, os.PathLike)) else list(source_path)
    source = _Gguf(pieces[0]) if gguf.is_gguf(pieces[0]) else _Safetensors(pieces)
    try:
        # What each tensor becomes: a layer of 8 bits or fewer (the tensors of runner.widths.layout and its
        # note), 16-bit floats (a quantised tensor that is no such matrix), or itself.
        plan, offset, layers = [], 0, 0
        original = _original(source)

        def matrix(key):
            shape = source.tensors[key]['shape']
            stored = source.quantised(key) and key.endswith('.weight') and len(shape) == 2 and shape[1] % GROUP == 0
            return stored or key in original

        # The scale a source stores beside a matrix that is rewritten goes into the new integers:
        # it is not written again. Beside a matrix left as it is, it stays.
        folded = {source.scales[key] for key in source.names() if matrix(key) and key in source.scales}
        # Nor is the scale of what a rewritten matrix reads, which is 1 (any other value is refused:
        # left out, the layer would compute something else), nor the mark of an « fp8 scaled » file,
        # which the result is not.
        for key in source.names():
            scale = source.inputs.get(key) if matrix(key) else None
            if scale is None:
                continue
            if source.number(scale) != 1:
                raise ValueError(
                    f'Ce fichier met à l’échelle ce que lisent ses couches ({scale}) : il ne peut pas être converti.'
                )
            folded.add(scale)
        folded |= set(source.marks)
        folded |= {source.notes[key] for key in source.names() if matrix(key) and key in source.notes}
        def kept(key):
            """(how, type, shape, bytes) of a tensor that is not a layer."""
            entry = source.tensors[key]
            shape = entry['shape']
            if source.quantised(key) and isinstance(source, _Gguf):
                # Blocks have no place in a safetensors file: plain 16-bit floats.
                return 'plain', 'BF16', shape, math.prod(shape) * 2
            return 'copy', entry['dtype'], shape, entry['data_offsets'][1] - entry['data_offsets'][0]

        names = [key for key in source.names() if key not in folded]
        shapes = {key.removesuffix('.weight'): source.tensors[key]['shape'] for key in names if matrix(key)}
        other = sum(kept(key)[3] for key in names if not matrix(key))
        chosen = _widths(shapes, bits, probe, octets, other, rounding)
        for key in names:
            if matrix(key):
                stem = key.removesuffix('.weight')
                width, how = chosen[stem], 'layer'
                note = widths.note(width)
                parts = [(stem + suffix, *held) for suffix, *held in widths.layout(shapes[stem], width)]
                parts.append((stem + '.comfy_quant', 'U8', [len(note)], len(note)))
                layers += 1
            else:
                how, *held = kept(key)
                parts = [(key, *held)]
            for name, dtype, part_shape, size in parts:
                plan.append((name, dtype, part_shape, offset, size, key, how))
                offset += size
        # (A GGUF of plain floats has none either: written again as it is, the engine reads it.)
        if not layers and not isinstance(source, _Gguf):
            raise ValueError('Ce fichier ne contient aucune couche à convertir.')
        narrow = sorted({width for width in chosen.values() if width < 8})
        made = ''.join(f'w{width}a8 ' for width in narrow) + ('int8 ' if 8 in chosen.values() else '')
        metadata = dict(source.metadata, converted_from=os.path.basename(pieces[0]), converted_to=made + 'convrot 256')
        metadata.pop('converted_print', None)
        # (Not after 4 or 6 bits: the application erases a source for a file with its print, and another size is
        # made from the source alone.)
        if origin and not narrow:
            metadata['converted_print'] = origin
        left = {stem: said for stem, said in source.declared.items() if not (
            stem + '.weight' in source.tensors and matrix(stem + '.weight')
        )}
        if left:
            metadata['_quantization_metadata'] = json.dumps({'format_version': '1.0', 'layers': left})
        header = {'__metadata__': metadata}
        for name, dtype, shape, start, size, _, _ in plan:
            if name in header:
                raise ValueError('Tensor written twice: ' + name)
            header[name] = dict(dtype=dtype, shape=list(shape), data_offsets=[start, start + size])
        encoded = json.dumps(header, separators=(',', ':')).encode('utf-8')
        encoded += b' ' * (-len(encoded) % 8)
        report(f'{layers} couches à convertir, {len(plan)} tenseurs, {offset / 1024**3:.2f} Gio à écrire')
        if narrow:
            counted = {width: sum(taken == width for taken in chosen.values()) for width in widths.WIDTHS}
            report(', '.join(f'{count} couches en {width} bits' for width, count in counted.items() if count))
        began, done, costs = time.perf_counter(), 0, {}
        partial = target_path + '.part'
        try:
            with open(partial, 'wb', buffering=64 * 1024**2) as out:
                out.write(struct.pack('<Q', len(encoded)))
                out.write(encoded)
                index = 0
                while index < len(plan):
                    name, _, _, _, size, key, how = plan[index]
                    if how == 'layer':
                        weight = source.plain(key, device)
                        stem = key.removesuffix('.weight')
                        width = chosen[stem]
                        held = rounding.encode(stem, weight, width)
                        # What the rounding cost this layer, the rotation undone: said at the end.
                        back = widths.decode(held, width)
                        costs[key] = float((back - weight).norm() / weight.norm().clamp_min(1e-12))
                        for suffix, _dtype, _shape, expected in widths.layout(shapes[stem], width):
                            data = _bytes(held[suffix])
                            if len(data) != expected:
                                raise ValueError('Unexpected size of ' + stem + suffix)
                            out.write(data)
                            index += 1
                        out.write(widths.note(width))
                        index += 1
                        done += 1
                        if done % 200 == 0:
                            report(f'{done}/{layers} couches, {time.perf_counter() - began:.0f} s')
                        continue
                    if how == 'plain':
                        data = source.plain(key, device).to(torch.bfloat16).cpu().contiguous()
                        data = data.reshape(-1).view(torch.uint8).numpy().tobytes()
                    else:
                        _, data = source.copied(key)
                    if len(data) != size:
                        raise ValueError('Unexpected size of ' + name)
                    out.write(data)
                    index += 1
                # (On the disk before it takes its name: after a power cut, a name must not stand for half a file.)
                out.flush()
                os.fsync(out.fileno())
            os.replace(partial, target_path)
        finally:
            if os.path.exists(partial):
                os.remove(partial)
    finally:
        source.close()
    worst = max(costs.values(), default=0.0)
    result = dict(layers=layers, tensors=len(plan), gib=round(offset / 1024**3, 2), worst_error=round(worst, 4))
    result['seconds'] = round(time.perf_counter() - began, 1)
    report(
        f'{layers} couches converties en {result["seconds"]:.0f} s ; '
        f'écart le plus grand entre une couche et sa source : {worst * 100:.1f} %'
    )
    if costs:
        report(f'écart moyen : {sum(costs.values()) / len(costs) * 100:.2f} % ; les couches qui perdent le plus :')
        for key in sorted(costs, key=costs.get, reverse=True)[:5]:
            report(f'  {costs[key] * 100:.2f} %  {key.removesuffix(".weight")}')
    return result


def _taken(arguments, name):
    """The value of the option `name`, taken out of `arguments`; None without one."""
    if name not in arguments:
        return None
    at = arguments.index(name)
    if at + 1 >= len(arguments):
        raise SystemExit(USAGE)
    value = arguments[at + 1]
    del arguments[at : at + 2]
    return value


def _read(path):
    if path is None:
        return None
    with open(path, encoding='utf-8') as handle:
        return json.load(handle)


USAGE = (
    'usage: python -s -m runner.convert SOURCE [SOURCE ...] TARGET.safetensors [--device cpu] '
    '[--bits PARTAGE.json | --sonde SONDE.json --octets N]'
)


def main(arguments=None):
    arguments = list(sys.argv[1:] if arguments is None else arguments)
    # --device cpu: on the processor, for the application to convert a file it downloaded without
    # asking the card of whatever holds it (86 s for 14 GiB of Wan 2.2 Fun Camera where the card takes
    # 30, 22/11). The integers are not the card's to the last one: the two round a few sums apart.
    device = _taken(arguments, '--device')
    origin = _taken(arguments, '--print')
    bits, probe, octets = (_taken(arguments, name) for name in ('--bits', '--sonde', '--octets'))
    if len(arguments) < 2 or device not in (None, 'cpu', 'cuda'):
        raise SystemExit(USAGE)
    # (A piece beside the first is given by its name alone: a hundred whole paths are too long for a command.)
    beside = os.path.dirname(arguments[0])
    sources = arguments[:1] + [os.path.join(beside, name) for name in arguments[1:-1]]
    try:
        chosen = {'bits': _read(bits), 'probe': _read(probe), 'octets': None if octets is None else int(octets)}
        chosen = {name: value for name, value in chosen.items() if value is not None}
        convert(sources, arguments[-1], device=device, origin=origin, **chosen)
    except Exception as error:
        # The application shows what goes to the error output: the user's words there, what failed beside.
        traceback.print_exc(file=sys.stdout)
        error.about = getattr(error, 'about', None) or arguments[0]
        raise SystemExit(said(error, 'convert')) from None


if __name__ == '__main__':
    main()
