"""A LoRA published for a language model (`adapter_config.json` and its weights), written as the GGUF llama.cpp applies.

    python -s -m runner.lora_to_gguf WEIGHTS CONFIG TARGET.gguf --model MODEL.json --print PRINT --source WHERE
                                     [--own FOLDER ...] [--base FOLDER ...]

The work is llama.cpp's own converter (runner/llama_cpp/convert_lora_to_gguf.py, not a line changed): it knows the
names and the order of the weights of each architecture. It needs the `config.json` of the model the LoRA was made
for, and would fetch it: here it is one of these folders, and the network is shut (runner.to_gguf).

- `--model`: what the header of the user's model says of itself, as JSON. The converter says what each `config.json` would
  give; the one that gives the same architecture and the same sizes is taken.
- `--print`, `--source`: what the application knows the original by, and where it is; written in the header.
- `--own`: folders that speak for the LoRA itself. One that describes another model: so does the LoRA.
- `--base`: folders where the user has models.

The last line of the output says what came of it: `{"base": FOLDER}`, written; `{"base": null}`, no folder describes this
model; `{"other": NAME}`, the LoRA is for that model; `{"left": NAME}`, it corrects a part llama.cpp would leave as it is.

Two things the converter does not do, done on the pairs before it reads them:
- **The strength.** llama.cpp multiplies a pair by alpha / rank, one alpha for the file. A rank-stabilised LoRA is made
  for alpha / √rank, and an alpha can be given to some layers only: alpha is then the one of the first pair, and what is
  left for another pair is in its own weights.
- **The direction.** Made on layers that keep their weights lying (`fan_in_fan_out`), a pair is turned as they are.
"""

import argparse
import contextlib
import json
import logging
import math
import re
import runpy
import sys
import tempfile
import traceback
from pathlib import Path

from runner.to_gguf import HERE, Refused, _closed

# `X.lora_A.weight`, and what some programs leave there: the name of the adapter.
PAIR = re.compile(r'(?P<part>.+)\.lora_(?P<words>embedding_)?(?P<side>[AB])(?:\.(?!weight$)[^.]+)?(?:\.weight)?')
WRAPPED = 'base_model.model.'
# What decides the order and the place of the weights of a model, as a GGUF names it. (The context, the vocabulary change
# from one version of a model to the next, and no weight of a layer moves.)
SIZES = ('embedding_length', 'attention.head_count', 'attention.head_count_kv', 'expert_count')
# How a checkpoint was compressed says nothing of the LoRA, and the converter stops on those it does not know.
COMPRESSED = ('quantization_config', 'compression_config')


def _setting(patterns, part, usual):
    """This setting for this part: the first pattern its name ends with (peft.utils.get_pattern_key), or the usual one."""
    return next((said for name, said in (patterns or {}).items() if re.match(rf'(.*\.)?({name})$', part)), usual)


def strength(config, part, rank):
    """What a pair of this rank is multiplied by, as PEFT does it."""
    alpha = _setting(config.get('alpha_pattern'), part, config.get('lora_alpha', 8))
    return alpha / (math.sqrt(rank) if config.get('use_rslora') else rank)


def ready(weights, config):
    """The pairs as the converter and llama.cpp take them, and the alpha that goes with them all."""
    pairs, others = {}, {}
    for name, tensor in weights.items():
        read = PAIR.fullmatch(name)
        if read:
            pairs.setdefault((read['part'], read['words'] or ''), {})[read['side']] = tensor
        else:
            others[name] = tensor
    wanted = {}
    for (part, words), pair in pairs.items():
        if len(pair) < 2:
            raise Refused(f'il lui manque la moitié de {part.removeprefix(WRAPPED)}')
        rank = pair['A'].shape[0]
        wanted[part, words] = strength(config, part.removeprefix(WRAPPED), rank) * rank
    alpha = next((one for one in wanted.values() if one), 1.0)
    for (part, words), pair in pairs.items():
        a, b = pair['A'], pair['B']
        left = wanted[part, words] / alpha
        if not math.isclose(left, 1.0, rel_tol=1e-6):
            b = b.float() * left
        if config.get('fan_in_fan_out') and not words:
            a, b = b.T.contiguous(), a.T.contiguous()
        end = '' if words else '.weight'
        others[f'{part}.lora_{words}A{end}'], others[f'{part}.lora_{words}B{end}'] = a, b
    return others, alpha


def _described(folder, target):
    """What the converter makes of the `config.json` of this folder: its class, and the header it would write."""
    import conversion
    import gguf
    from conversion import ModelType, get_model_architecture, get_model_class
    from conversion.base import ModelBase

    hparams = ModelBase.load_hparams(folder, False)
    name = get_model_architecture(hparams, ModelType.TEXT)
    if name not in conversion.TEXT_MODEL_MAP:
        return name, None, {}
    chosen = get_model_class(name)
    model = chosen(folder, gguf.LlamaFileType.ALL_F32, target, hparams=hparams)
    try:
        model.set_gguf_parameters()
    except Exception:
        # (It reads more than the sizes, and what is missing may be none of ours: what it wrote before is enough.)
        traceback.print_exc(file=sys.stdout)
    said = {key: one.value for part in model.gguf_writer.kv_data for key, one in part.items()}
    said['general.architecture'] = gguf.MODEL_ARCH_NAMES[chosen.model_arch]
    return name, chosen, said


def _same(said, model):
    """Whether these two headers are those of one model."""
    name = model.get('general.architecture')
    if said.get('general.architecture') != name:
        return False
    # (The layers that guess the next words are kept or left out from one file to the next.)
    layers = [
        one.get(f'{name}.block_count', 0) - (one.get(f'{name}.nextn_predict_layers') or 0) for one in (said, model)
    ]
    both = [[one.get(f'{name}.{size}') for one in (said, model)] for size in SIZES]
    return layers[0] == layers[1] and all(None in pair or pair[0] == pair[1] for pair in both)


def chosen_base(own, others, model, target):
    """The first of these folders whose `config.json` is that of the user's model, and its class."""
    for folder in [*own, *others]:
        try:
            name, chosen, said = _described(Path(folder), target)
        except (Exception, Refused) as error:
            print(f'{folder} : {type(error).__name__}, {error}')
            continue
        if _same(said, model):
            return folder, chosen, None
        if folder in own:
            return None, None, name
    return None, None, None


def _left(weights, chosen):
    """A pair the converter would pass over without a word: what sees or hears, in a model that does more than talk."""
    parts = [read['part'].removeprefix(WRAPPED) for name in weights if (read := PAIR.fullmatch(name))]
    return next((part for part in parts if chosen.filter_tensors((f'{part}.weight', lambda: None)) is None), None)


class _Heard(logging.Handler):
    """The last error the converter logged before it stopped."""

    last = ''

    def emit(self, record):
        if record.levelno >= logging.ERROR:
            self.last = self.last or record.getMessage()


def _run(folder, base, target, marks):
    import gguf

    begin = gguf.GGUFWriter.write_header_to_file

    def headed(self, *arguments, **named):
        for name, said in marks.items():
            self.add_string(name, said)
        begin(self, *arguments, **named)

    gguf.GGUFWriter.write_header_to_file = headed
    heard = _Heard()
    logging.getLogger().addHandler(heard)
    # (The converter reads marks between braces in a name.)
    named = target.with_name(target.name.replace('{', '{{').replace('}', '}}'))
    before = sys.argv
    sys.argv = ['convert_lora_to_gguf.py', '--outfile', str(named), '--base', str(base), str(folder)]
    try:
        runpy.run_path(str(HERE / 'convert_lora_to_gguf.py'), run_name='__main__')
    except SystemExit as stop:
        if stop.code:
            raise Refused(heard.last or f'arrêt {stop.code}') from None
    finally:
        sys.argv = before
        gguf.GGUFWriter.write_header_to_file = begin


def write(weights, config, target, model, marks, own=(), others=()):
    _closed()
    from conversion.base import ModelBase
    from safetensors import torch as files

    # Only what `config.json` says is read of a base: its weights, when they are there, are no business of a LoRA.
    ModelBase.index_tensors = lambda *_, **__: {}
    read = ModelBase.load_hparams

    def plain(*arguments, **named):
        return {key: said for key, said in read(*arguments, **named).items() if key not in COMPRESSED}

    ModelBase.load_hparams = staticmethod(plain)
    base, chosen, other = chosen_base(list(own), list(others), model, target)
    if other:
        return {'other': other}
    if not base:
        return {'base': None}
    settings = json.loads(Path(config).read_text(encoding='utf-8'))
    pairs, alpha = ready(files.load_file(weights, device='cpu'), settings)
    left = _left(pairs, chosen)
    if left:
        return {'left': left}
    # The converter reads two files in a folder: the settings as they now are, and the weights, which are in memory.
    load, files.load_file = files.load_file, lambda *_, **__: pairs
    with tempfile.TemporaryDirectory(prefix='axolithe-lora-') as place:
        folder = Path(place) / (Path(weights).parent.name or 'lora')
        folder.mkdir()
        (folder / 'adapter_config.json').write_text(json.dumps({'lora_alpha': alpha}))
        (folder / 'adapter_model.safetensors').touch()
        try:
            _run(folder, base, target, marks)
        finally:
            files.load_file = load
    return {'base': str(base)}


def _told(error):
    if isinstance(error, Refused):
        return str(error)
    said = ' '.join(str(error).split())
    return said[:300] or type(error).__name__


def main(arguments=None):
    parser = argparse.ArgumentParser(prog='runner.lora_to_gguf')
    for name in ('weights', 'config', 'target'):
        parser.add_argument(name, type=Path)
    parser.add_argument('--model', type=json.loads, required=True)
    parser.add_argument('--print', required=True)
    parser.add_argument('--source', required=True)
    parser.add_argument('--own', action='append', default=[])
    parser.add_argument('--base', action='append', default=[])
    asked = parser.parse_args(arguments)
    marks = {'axolithe.original': vars(asked)['print'], 'axolithe.poids': asked.source}
    try:
        # The error output is for the reason alone (runner.to_gguf).
        with contextlib.redirect_stderr(sys.stdout):
            done = write(asked.weights, asked.config, asked.target, asked.model, marks, asked.own, asked.base)
    except (Exception, Refused) as error:
        traceback.print_exc(file=sys.stdout)
        raise SystemExit(_told(error)) from None
    print(json.dumps(done))


if __name__ == '__main__':
    main()
