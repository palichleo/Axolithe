"""A language model published as a folder (its pieces, `config.json`, its tokenizer), written as a GGUF.

    python -s -m runner.to_gguf FOLDER TARGET.gguf VISION.gguf PIECE.safetensors [PIECE ...] [--outline]
                                [--print PRINT] [--plan PLAN.json | --study STUDY.json]

The work is llama.cpp's own converter (runner/llama_cpp, not a line changed): it knows each architecture, its
names and its tokenizer. TARGET keeps the weights in the 16 bits of the original; VISION is what lets the model
see or hear, written when it has it and the converter knows how. `-` in the place of either: it is not written. The PIECEs were joined by the application
(`axolithe_models::reunis`): no other file of the folder gives weights.

`--outline` writes everything but the weights: the header, whole, then a hole as long as they are. llama.cpp
reads there what it can round and what a context takes, exactly as in the whole file (checked on Qwen3.5-4B on
27/12), and the disk holds a few megabytes. What cannot be converted is refused there, before any real work.

`--print` is what the application knows the pieces by (`axolithe_models::origine`): written in both files.

`--plan`: TARGET is written at once in the types it says, its weights rounded by the NVIDIA cards (runner.factory), with
no file in 16 bits before. Stopped, the same command goes on from where it was.

`--study`: nothing is written at TARGET. The cards find what the types to choose from would cost (runner.factory.study).

Three rules of Axolithe, whatever the converter asks:
- **No code of a model runs.** The converter calls `trust_remote_code=True` in fourteen places. A folder that
  needs its own Python is refused; there is no setting for it.
- Nothing is downloaded.
- The card is left to whoever holds it, unless the application asks for it (`--plan`, `--study`).
"""

import contextlib
import inspect
import json
import os
import sys
import traceback
from pathlib import Path

HERE = Path(__file__).parent / 'llama_cpp'
# What the user can do about any refusal here.
ADVICE = 'Cherchez sa version .gguf en 16 bits.'
OWN_CODE = f'Ce modèle ne s’ouvre qu’en exécutant son propre code, ce qu’Axolithe ne fait jamais. {ADVICE}'

# Where some authors put, beside the weights, the vocabulary that opens without their code.
COMPATIBLE = 'tokenizer-compat'


class Refused(BaseException):
    """Not an Exception: the converter tries another tokenizer when one fails, and would go on past this."""


def _closed(cards=False):
    """Shuts what a model could run or fetch. Before anything of transformers or of the converter is imported."""
    os.environ.update(HF_HUB_OFFLINE='1', TRANSFORMERS_OFFLINE='1', HF_HUB_DISABLE_TELEMETRY='1')
    if not cards:
        os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    from transformers import dynamic_module_utils as dynamic

    judge = dynamic.resolve_trust_remote_code

    def resolved(trust_remote_code, model_name, has_local_code, has_remote_code, *rest, **more):
        if trust_remote_code and has_remote_code and not has_local_code:
            raise Refused(OWN_CODE)
        # (Asked without it, transformers refuses by itself, and the converter knows what to do then.)
        return judge(False, model_name, has_local_code, has_remote_code, *rest, **more)

    def never(*_, **__):
        raise Refused(OWN_CODE)

    shut = {'resolve_trust_remote_code': resolved, 'get_class_from_dynamic_module': never, 'get_class_in_module': never}
    # (Those who took them by name already hold the real ones.)
    for module in [module for name, module in list(sys.modules.items()) if name.startswith('transformers')]:
        for name in shut.keys() & vars(module).keys():
            setattr(module, name, shut[name])
    os.environ.pop('NO_LOCAL_GGUF', None)
    sys.path[1:1] = [str(HERE), str(HERE / 'gguf-py')]


def _hollow(out, size):
    """`out` ends `size` bytes further, without a byte written where the file system can leave a hole."""
    out.flush()
    if os.name == 'nt':
        import ctypes
        import msvcrt
        from ctypes import wintypes

        set_sparse, done = 0x900C4, wintypes.DWORD()
        handle = wintypes.HANDLE(msvcrt.get_osfhandle(out.fileno()))
        ctypes.windll.kernel32.DeviceIoControl(handle, set_sparse, None, 0, None, 0, ctypes.byref(done), None)
    # (Not `truncate`: on Windows it writes each of those zeros.)
    if size:
        out.seek(size - 1, os.SEEK_CUR)
        out.write(b'\0')


def _outlined(self, *, progress=False):
    """The converter's writer, its weights left out: their place alone (gguf.GGUFWriter.write_tensors_to_file)."""
    self.write_ti_data_to_file()
    for out, tensors in zip(self.fout, self.tensors):
        self.write_padding(out, out.tell())
        _hollow(out, sum(self.ggml_pad(info.nbytes, self.data_alignment) for info in tensors.values()))
        for info in tensors.values():
            info.tensor = None


def _vocabulary(folder, model):
    """Refuses a folder that came without the part of its vocabulary the converter reads for this model."""
    reads = [vars(one)['set_vocab'] for one in model.__mro__ if 'set_vocab' in vars(one)]
    wanted = any(COMPATIBLE in inspect.getsource(one) for one in reads)
    if wanted and not any((folder / place / 'tokenizer.json').is_file() for place in ('', COMPATIBLE)):
        raise Refused(f'Il manque à ce modèle son vocabulaire : le dossier {COMPATIBLE}, que ses auteurs livrent avec ses poids.')


def _by_cards(path, plan, study):
    """The converter's writer, its weights made by the cards on their way to `path`, or studied by them: its own file only gets
    the head."""
    import gguf
    import torch
    from runner.factory import assembly, lazy, room, saying
    from runner.factory import study as studying

    lazy.installed()
    said, begin = assembly.Plan(plan) if plan else None, gguf.GGUFWriter.write_header_to_file
    cards = [torch.device('cuda', index) for index in range(torch.cuda.device_count())]

    def headed(self, *arguments, **named):
        if said:
            said.mark(self)
        begin(self, *arguments, **named)

    def made(self, *, progress=False):
        with saying.Saying() as say, room.telling(say):
            if said:
                took = assembly.written(assembly.converted(self, said, say), path, said, cards, say)
            else:
                sources, asked = [source for source, _ in assembly.described(self)], studying.Asked(study)
                took = room.again(lambda: studying.study(sources, asked, cards, say))
        print(json.dumps({'took': took}))

    gguf.GGUFWriter.write_header_to_file = headed
    gguf.GGUFWriter.write_tensors_to_file = made


def _write(folder, target, known, hparams, vision, origin, plan=None, study=None):
    from conversion import ModelType, get_model_architecture, get_model_class
    import gguf
    import torch

    kind = ModelType.MMPROJ if vision else ModelType.TEXT
    name = get_model_architecture(hparams, kind)
    if name not in known:
        if vision:
            return False
        raise Refused(f'llama.cpp ne sait pas encore convertir l’architecture {name}. {ADVICE}')
    chosen = get_model_class(name, mmproj=vision)
    if not vision:
        _vocabulary(folder, chosen)
    head = None
    if plan or study:
        _by_cards(target, plan, study)
        target = head = target.with_name(target.name + '.head')
    with torch.inference_mode():
        model = chosen(folder, gguf.LlamaFileType.GUESSED, target)
        if origin:
            model.gguf_writer.add_string('axolithe.original', origin)
        model.write()
        written = model.fname_out
    if head:
        os.remove(written)
        return True
    # (The converter reads marks between braces in a name.)
    if Path(written) != target:
        os.replace(written, target)
    return True


def write(folder, target, vision, pieces, outline=False, origin=None, plan=None, study=None):
    """Writes the model and what it sees with; returns whether it has the latter."""
    _closed(cards=bool(plan or study))
    import conversion
    import gguf
    from conversion.base import ModelBase

    folder = Path(folder)
    ModelBase.get_model_part_names = staticmethod(
        lambda _folder, _prefix, suffix: [piece for piece in pieces if piece.endswith(suffix)]
    )
    if outline:
        gguf.GGUFWriter.write_tensors_to_file = _outlined
    # (The description is read again for each: the converter changes it.)
    if target != '-':
        _write(folder, Path(target), conversion.TEXT_MODEL_MAP, ModelBase.load_hparams(folder, False), False, origin, plan, study)
    if vision == '-':
        return False
    try:
        return _write(folder, Path(vision), conversion.MMPROJ_MODEL_MAP, ModelBase.load_hparams(folder, False), True, origin)
    except (Exception, Refused) as error:
        if not outline:
            raise
        # The model still talks: it will not see. The application says so (`false`), the journal why.
        print(f'Sa vision ne se convertit pas : {_told(error)}')
        return False


# The libraries a tokenizer may ask for and that Axolithe does not have.
ABSENT = ('tiktoken', 'mistral_common', 'mistral-common')


def _told(error):
    """The refusal in the user's words; the converter's own when nobody foresaw it."""
    if isinstance(error, Refused):
        return str(error)
    said = ' '.join(str(error).split())
    asked = next((name for name in ABSENT if name in said or getattr(error, 'name', None) == name), None)
    if isinstance(error, ImportError) and not asked:
        asked = error.name
    if asked:
        return f'Ce modèle demande une bibliothèque qu’Axolithe n’a pas, {asked.replace("_", "-")}. {ADVICE}'
    if 'trust_remote_code' in said:
        return OWN_CODE
    return f'llama.cpp n’a pas pu convertir ce modèle : « {said[:300] or type(error).__name__} ». {ADVICE}'


def main(arguments=None):
    arguments = list(sys.argv[1:] if arguments is None else arguments)
    outline = '--outline' in arguments
    arguments = [argument for argument in arguments if argument != '--outline']
    given = dict.fromkeys(('--print', '--plan', '--study'))
    for name in given:
        if name in arguments[:-1]:
            at = arguments.index(name)
            given[name] = arguments[at + 1]
            del arguments[at : at + 2]
    if len(arguments) < 4:
        raise SystemExit('usage: python -s -m runner.to_gguf FOLDER TARGET.gguf VISION.gguf PIECE [PIECE ...] [--outline]')
    folder, target, vision, *pieces = arguments
    try:
        # The error output is for the user's words alone: what the converter and transformers say there, in English, goes
        # with the rest, which the application keeps in its journal.
        with contextlib.redirect_stderr(sys.stdout):
            sees = write(folder, target, vision, pieces, outline, given['--print'], given['--plan'], given['--study'])
    except (Exception, Refused) as error:
        # What it began is removed by the application, which knows these two names: Windows refuses it while they are open.
        traceback.print_exc(file=sys.stdout)
        raise SystemExit(_told(error)) from None
    print(json.dumps({'vision': sees}))


if __name__ == '__main__':
    main()
