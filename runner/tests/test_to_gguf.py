"""The folder of a language model written as a GGUF (runner.to_gguf): the converter of llama.cpp as it is, its
weights where they belong, and no code of a model run, wherever the converter asks for it."""

import ast
import json
import os
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).parents[2]
CONVERSION = ROOT / 'runner' / 'llama_cpp' / 'conversion'

# Calls each function of the converter that lets the code of a model run, on a folder that holds a trap. Said for
# each: refused, or what else happened. `open`: without our rules, to know that the trap does work.
TRAP = """
import json, sys
from unittest.mock import MagicMock
folder, sites, guarded = sys.argv[1], json.loads(sys.argv[2]), sys.argv[3] == 'guarded'
from runner import to_gguf
if guarded:
    to_gguf._closed()
else:
    sys.path[1:1] = [str(to_gguf.HERE), str(to_gguf.HERE / 'gguf-py')]
import importlib
from pathlib import Path
marker = Path(folder) / 'RAN'
config = json.loads((Path(folder) / 'config.json').read_text())
for module, owner, name in sites:
    holder = getattr(importlib.import_module('conversion.' + module), owner)
    model = MagicMock()
    # What the function reads of the model it belongs to; the rest answers anything.
    model.dir_model, model.hparams, model.is_mistral_format = Path(folder), config, False
    # The ways it tries first do not fit this folder.
    for other in dir(holder):
        if other.startswith(('_set_vocab', 'get_vocab')):
            getattr(model, other).side_effect = ValueError(other)
    # Python runs a module once: the trap is new each time.
    for loaded in [loaded for loaded in sys.modules if loaded.startswith('transformers_modules')]:
        del sys.modules[loaded]
    said = 'nothing'
    try:
        getattr(holder, name)(model)
    except to_gguf.Refused:
        said = 'refused'
    except BaseException as error:
        said = type(error).__name__
    print(json.dumps([module, owner, name, said, marker.exists()]))
    marker.unlink(missing_ok=True)
"""


def _sites():
    """Every function of the converter that passes `trust_remote_code=True`, and how many calls they hold."""
    sites, calls = [], 0
    for path in sorted(CONVERSION.glob('*.py')):
        for owner in [node for node in ast.parse(path.read_text(encoding='utf-8')).body if isinstance(node, ast.ClassDef)]:
            for function in [node for node in owner.body if isinstance(node, ast.FunctionDef)]:
                asked = [
                    node
                    for node in ast.walk(function)
                    if isinstance(node, ast.keyword)
                    and node.arg == 'trust_remote_code'
                    and getattr(node.value, 'value', None) is True
                ]
                calls += len(asked)
                if asked:
                    sites.append((path.stem, owner.name, function.name))
    return sites, calls


def _safetensors(path, tensors):
    header, data = {}, b''
    for name, (shape, raw) in tensors.items():
        header[name] = dict(dtype='BF16', shape=shape, data_offsets=[len(data), len(data) + len(raw)])
        data += raw
    encoded = json.dumps(header).encode()
    path.write_bytes(struct.pack('<Q', len(encoded)) + encoded + data)


class ToGgufTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def run_python(self, *arguments):
        environment = dict(os.environ, HF_HOME=str(self.folder / 'hf'), PYTHONIOENCODING='utf-8')
        command = [sys.executable, '-s', '-B', *map(str, arguments)]
        return subprocess.run(command, cwd=ROOT, env=environment, capture_output=True, encoding='utf-8', timeout=600)

    def convert(self, folder, *pieces, outline=False, name='out'):
        target, vision = self.folder / f'{name}.gguf', self.folder / f'{name}-vision.gguf'
        flags = ['--outline'] if outline else []
        return self.run_python('-m', 'runner.to_gguf', folder, target, vision, *pieces, *flags), target

    def model(self, **config):
        """A Llama of two layers, in two pieces, with a tokenizer learnt from this very file."""
        import sentencepiece

        folder = self.folder / 'model'
        folder.mkdir()
        sentencepiece.SentencePieceTrainer.train(
            input=__file__, model_prefix=str(folder / 'tokenizer'), vocab_size=300, minloglevel=2
        )
        said = dict(
            architectures=['LlamaForCausalLM'], model_type='llama', hidden_size=64, intermediate_size=128,
            num_hidden_layers=2, num_attention_heads=4, num_key_value_heads=4, max_position_embeddings=512,
            rms_norm_eps=1e-5, vocab_size=300, torch_dtype='bfloat16', bos_token_id=1, eos_token_id=2,
        )
        (folder / 'config.json').write_text(json.dumps(said | config), encoding='utf-8')
        shapes = {'model.embed_tokens.weight': [300, 64], 'lm_head.weight': [300, 64], 'model.norm.weight': [64]}
        for layer in range(2):
            for part in ('q_proj', 'k_proj', 'v_proj', 'o_proj'):
                shapes[f'model.layers.{layer}.self_attn.{part}.weight'] = [64, 64]
            shapes[f'model.layers.{layer}.mlp.gate_proj.weight'] = [128, 64]
            shapes[f'model.layers.{layer}.mlp.up_proj.weight'] = [128, 64]
            shapes[f'model.layers.{layer}.mlp.down_proj.weight'] = [64, 128]
            shapes[f'model.layers.{layer}.input_layernorm.weight'] = [64]
            shapes[f'model.layers.{layer}.post_attention_layernorm.weight'] = [64]
        tensors = {}
        for at, (name, shape) in enumerate(shapes.items()):
            count = shape[0] * (shape[1] if len(shape) > 1 else 1)
            tensors[name] = (shape, b''.join(struct.pack('<H', 0x3C00 + (at * 7 + n) % 120) for n in range(count)))
        # Names of nobody: the converter alone would look for « model*.safetensors ».
        half = len(tensors) // 2
        _safetensors(folder / 'first.safetensors', dict(list(tensors.items())[:half]))
        _safetensors(folder / 'second.safetensors', dict(list(tensors.items())[half:]))
        return folder, tensors

    def test_no_function_of_the_converter_runs_the_code_of_a_model(self):
        sites, calls = _sites()
        # Another version of the converter may ask in more places: they are found by themselves. Fewer than one is a test
        # that sees nothing.
        self.assertGreater(calls, 0)
        folder = self.folder / 'trap'
        folder.mkdir()
        mapped = {'auto_map': {'AutoConfig': 'trap.C', 'AutoTokenizer': ['trap.T', None], 'AutoProcessor': 'trap.T'}}
        config = dict(mapped, model_type='trap_unknown', architectures=['Trap'], vocab_size=8, hidden_size=8)
        (folder / 'config.json').write_text(json.dumps(config))
        (folder / 'tokenizer_config.json').write_text(json.dumps(dict(mapped, tokenizer_class='T')))
        (folder / 'processor_config.json').write_text(json.dumps(dict(mapped, processor_class='T')))
        (folder / 'trap.py').write_text(
            f'open({str(folder / "RAN")!r}, "w").close()\n'
            'from transformers import PretrainedConfig, PreTrainedTokenizerFast\n'
            'class C(PretrainedConfig): model_type = "trap_unknown"\n'
            'class T(PreTrainedTokenizerFast): pass\n'
        )
        script = self.folder / 'trap_run.py'
        script.write_text(f'import sys\nsys.path.insert(0, {str(ROOT)!r})\n' + TRAP, encoding='utf-8')
        said = {}
        for how in ('open', 'guarded'):
            result = self.run_python(script, folder, json.dumps(sites), how)
            self.assertEqual(result.returncode, 0, result.stderr[-2000:])
            said[how] = [json.loads(line) for line in result.stdout.splitlines() if line.startswith('[')]
            self.assertEqual(len(said[how]), len(sites))
        ran = [line for line in said['guarded'] if line[4]]
        self.assertEqual(ran, [], 'the code of a model ran')
        for free, guarded in zip(said['open'], said['guarded']):
            with self.subTest('.'.join(free[:3])):
                self.assertTrue(free[4], f'the trap does not work here: {free}')
                self.assertEqual(guarded[3], 'refused')

    def test_the_outline_has_the_header_and_the_length_of_the_whole_file(self):
        folder, tensors = self.model()
        whole, target = self.convert(folder, 'first.safetensors', 'second.safetensors')
        self.assertEqual(whole.returncode, 0, whole.stderr[-2000:])
        self.assertEqual(json.loads(whole.stdout.splitlines()[-1]), {'vision': False})
        hollow, outline = self.convert(folder, 'first.safetensors', 'second.safetensors', outline=True, name='outline')
        self.assertEqual(hollow.returncode, 0, hollow.stderr[-2000:])
        self.assertEqual(whole.stderr, '')
        full, empty = target.read_bytes(), outline.read_bytes()
        self.assertEqual(len(full), len(empty))
        weights = len(empty.rstrip(b'\0'))
        self.assertEqual(full[:weights], empty[:weights])
        self.assertGreater(len(full) - weights, sum(len(raw) for _, raw in tensors.values()) * 0.9)
        # Every weight of both pieces is there: those the converter keeps as they are, byte for byte.
        for name in ('model.embed_tokens.weight', 'lm_head.weight', 'model.layers.1.mlp.down_proj.weight'):
            self.assertIn(tensors[name][1], full, name)

    def test_a_vision_that_does_not_convert_leaves_a_model_that_talks(self):
        # The converter knows this vision, and this folder has none of its weights.
        folder, _ = self.model(architectures=['LlavaForConditionalGeneration'], vision_config={}, text_config={
            'architectures': ['LlamaForCausalLM']})
        pieces = 'first.safetensors', 'second.safetensors'
        result, target = self.convert(folder, *pieces, outline=True)
        self.assertEqual(result.returncode, 0, result.stderr[-2000:])
        self.assertEqual(json.loads(result.stdout.splitlines()[-1]), {'vision': False})
        self.assertIn('Sa vision ne se convertit pas', result.stdout)
        self.assertTrue(target.exists())

    def test_what_cannot_be_converted_is_said_before_any_work(self):
        folder, _ = self.model(architectures=['NobodyKnowsThisOne'], model_type='nobody_knows')
        result, target = self.convert(folder, 'first.safetensors', 'second.safetensors', outline=True)
        self.assertNotEqual(result.returncode, 0)
        # That sentence and nothing else: what the converter says around it, in English, goes to the journal.
        said = 'llama.cpp ne sait pas encore convertir l’architecture NobodyKnowsThisOne. '
        self.assertEqual(result.stderr.strip(), said + 'Cherchez sa version .gguf en 16 bits.')
        self.assertFalse(target.exists())

    def test_a_folder_without_its_compatible_vocabulary_says_which_part_is_missing(self):
        sys.path.insert(0, str(ROOT))
        from runner import to_gguf

        class Plain:
            def set_vocab(self):
                """Reads tokenizer.json."""

        class Apart(Plain):
            def set_vocab(self):
                """Reads tokenizer-compat/tokenizer.json too."""

        class Heir(Apart):
            pass

        with tempfile.TemporaryDirectory() as place:
            folder = Path(place)
            to_gguf._vocabulary(folder, Plain)
            for model in (Apart, Heir):
                with self.assertRaises(to_gguf.Refused) as refusal:
                    to_gguf._vocabulary(folder, model)
                self.assertIn('le dossier tokenizer-compat', str(refusal.exception))
            (folder / 'tokenizer-compat').mkdir()
            (folder / 'tokenizer-compat' / 'tokenizer.json').write_text('{}')
            to_gguf._vocabulary(folder, Heir)

    def test_a_library_we_do_not_have_is_named(self):
        sys.path.insert(0, str(ROOT))
        from runner import to_gguf

        for error, name in (
            (ImportError('No module named tiktoken', name='tiktoken'), 'tiktoken'),
            (ValueError('Converting from tiktoken failed'), 'tiktoken'),
            (ImportError('mistral_common is not installed'), 'mistral-common'),
            (ModuleNotFoundError("No module named 'misaki'", name='misaki'), 'misaki'),
        ):
            said = to_gguf._told(error)
            self.assertIn(f'une bibliothèque qu’Axolithe n’a pas, {name}. Cherchez', said)
        self.assertIn('« bad shape »', to_gguf._told(ValueError('bad\n shape')))
        self.assertEqual(to_gguf._told(ValueError('pass `trust_remote_code=True`')), to_gguf.OWN_CODE)


if __name__ == '__main__':
    unittest.main()
