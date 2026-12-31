"""A LoRA of a language model written as a GGUF (runner.lora_to_gguf): what llama.cpp will add to each weight is what PEFT
adds, layer by layer, for models invented here; the part it cannot apply is said; and nothing is asked to the network."""

import json
import os
import socket
import subprocess
import sys
import tempfile
import threading
import unittest
from pathlib import Path

ROOT = Path(__file__).parents[2]

# Everything is done in one other process: it takes seconds to open, and shuts the network for good.
DRIVER = """
import contextlib, io, json, math, sys
from pathlib import Path
import torch
from safetensors.torch import save_file
from runner import lora_to_gguf as ours

root, seed = Path(sys.argv[1]), torch.Generator().manual_seed(403)
LLAMA = dict(architectures=['LlamaForCausalLM'], model_type='llama', hidden_size=16, intermediate_size=24,
    num_hidden_layers=2, num_attention_heads=4, num_key_value_heads=2, vocab_size=30, max_position_embeddings=64,
    rms_norm_eps=1e-5)
EXPERTS = dict(LLAMA, architectures=['Qwen3MoeForCausalLM'], model_type='qwen3_moe', num_experts=3, num_experts_per_tok=2,
    moe_intermediate_size=8, head_dim=4, decoder_sparse_step=1)
LYING = dict(architectures=['GPT2LMHeadModel'], model_type='gpt2', n_embd=16, n_head=4, n_layer=1, n_ctx=64,
    n_positions=64, vocab_size=30, layer_norm_epsilon=1e-5)
SEES = dict(architectures=['Gemma3ForConditionalGeneration'], model_type='gemma3', vision_config={}, text_config=dict(
    LLAMA, architectures=['Gemma3ForCausalLM'], model_type='gemma3_text', head_dim=4, query_pre_attn_scalar=4,
    sliding_window=16))
ATTENTION = {f'model.layers.{n}.self_attn.{part}': shape for n in range(2)
    for part, shape in dict(q_proj=(16, 16), k_proj=(8, 16), o_proj=(16, 16)).items()}
DENSE = {**ATTENTION, 'model.layers.1.mlp.down_proj': (16, 24), 'lm_head': (30, 16)}
MIXED = {'model.layers.0.self_attn.o_proj': (16, 16)} | {f'model.layers.1.mlp.experts.{n}.{part}': shape for n in range(3)
    for part, shape in dict(gate_proj=(8, 16), up_proj=(8, 16), down_proj=(16, 8)).items()}
# (out, in) of the correction; the weight itself lies the other way.
LAID = {f'transformer.h.0.{part}': shape for part, shape in
    {'attn.c_attn': (48, 16), 'attn.c_proj': (16, 16), 'mlp.c_fc': (64, 16)}.items()}
TABLE = {'model.embed_tokens': (30, 16)}


def folder(name, config):
    made = root / name
    made.mkdir()
    (made / 'config.json').write_text(json.dumps(config))
    return made


def header(config):
    # The header of the user's GGUF: what the converter makes of the same model, before any LoRA.
    base = folder(f'header-{len(list(root.iterdir()))}', config)
    _, _, said = ours._described(base, root / 'never.gguf')
    return {key: one for key, one in said.items() if isinstance(one, (int, str))}


def run(name, parts, header, ranks=2, end='.weight', own=(), base=(), dtype=torch.float32, **settings):
    # A published LoRA, prepared; and what PEFT adds to each weight.
    place, weights, wanted = root / f'{name} {{x}}', {}, {}
    place.mkdir()
    settings = dict(peft_type='LORA', lora_alpha=6, base_model_name_or_path='nobody/has-this-one', **settings)
    for part, (out, wide) in parts.items():
        rank = ranks(part) if callable(ranks) else ranks
        table = part.endswith('embed_tokens')
        a = torch.randn(rank, out if table else wide, generator=seed, dtype=dtype)
        b = torch.randn(wide if table else out, rank, generator=seed, dtype=dtype)
        words, tail = ('embedding_', '') if table else ('', end)
        weights[f'base_model.model.{part}.lora_{words}A{tail}'] = a
        weights[f'base_model.model.{part}.lora_{words}B{tail}'] = b
        alpha = next((said for key, said in settings.get('alpha_pattern', {}).items() if part.endswith(key)), 6)
        scale = alpha / (math.sqrt(rank) if settings.get('use_rslora') else rank)
        added = b.double() @ a.double() * scale
        wanted[part] = added.T if table or settings.get('fan_in_fan_out') else added
    (place / 'adapter_config.json').write_text(json.dumps(settings))
    save_file(weights, str(place / 'adapter_model.safetensors'))
    target = place / 'made {x}.gguf.conversion'
    out, said = io.StringIO(), ''
    folders = [f'--own={one}' for one in own] + [f'--base={one}' for one in base]
    with contextlib.redirect_stdout(out):
        try:
            ours.main([str(place / 'adapter_model.safetensors'), str(place / 'adapter_config.json'), str(target),
                '--model', json.dumps(header), '--print', 'print-of-' + name, '--source', 'adapter_model.safetensors',
                *folders])
        except SystemExit as stop:
            said = str(stop.code)
    made = dict(refused=said) if said else json.loads(out.getvalue().splitlines()[-1])
    made['there'] = target.exists()
    if made['there']:
        made |= compared(target, wanted, Path(made['base']))
    return made


def compared(target, wanted, base):
    # The same corrections, whole, through the converter as if they were the weights of a model: the reference.
    import gguf
    import numpy
    _, chosen, _ = ours._described(base, target)
    model = chosen(base, gguf.LlamaFileType.ALL_F32, target, hparams=ours_hparams(base))
    whole = {}
    for part, added in wanted.items():
        name, _ = chosen.filter_tensors((part + '.weight', None))
        number = next((int(word) for word in part.split('.') if word.isdigit()), None)
        whole |= dict(model.modify_tensors(added, name, number))
    read = gguf.GGUFReader(target)
    # llama.cpp: alpha / rank, then b times a (llama-adapter.h, build_lora_mm); the table of words is read by rows.
    alpha = float(read.fields['adapter.lora.alpha'].contents())
    pairs = {one.name: torch.from_numpy(numpy.array(one.data)).double() for one in read.tensors}
    far, names = 0.0, sorted({name.rsplit('.', 1)[0] for name in pairs})
    for name in names:
        a, b = pairs[name + '.lora_a'], pairs[name + '.lora_b']
        rank = b.shape[-1]
        made = alpha / rank * (a @ b.transpose(-1, -2) if name.startswith('token_embd') else b @ a)
        far = max(far, float((made - whole[name]).abs().max() / whole[name].abs().max()))
    fields = {key: read.fields[key].contents() for key in ('general.architecture', 'general.type', 'adapter.type',
        'axolithe.original', 'axolithe.poids')}
    return dict(far=far, names=names, wanted=sorted(whole), alpha=alpha, fields=fields)


def ours_hparams(base):
    from conversion.base import ModelBase
    return ModelBase.load_hparams(base, False)


ours._closed()
from conversion.base import ModelBase
ModelBase.index_tensors = lambda *_, **__: {}
squeezed = dict(LLAMA, quantization_config=dict(quant_method='bitsandbytes'))
llama, experts, lying, sees = (folder(name, config) for name, config in
    dict(llama=squeezed, experts=EXPERTS, lying=LYING, sees=SEES).items())
heads, wide = folder('heads', dict(LLAMA, num_attention_heads=2)), folder('wide', dict(LLAMA, hidden_size=32))
own = header(LLAMA)
done = dict(
    plain=run('plain', DENSE, own, base=[wide, heads, experts, llama]),
    stable=run('stable', DENSE, own, base=[llama], ranks=4, use_rslora=True),
    uneven=run('uneven', DENSE, own, base=[llama], ranks=lambda part: 4 if 'q_proj' in part else 2, use_rslora=True,
        rank_pattern={'q_proj': 4}, alpha_pattern={'o_proj': 5, 'layers.0.self_attn.q_proj': 0}, dtype=torch.bfloat16),
    named=run('named', ATTENTION, own, base=[llama], end='.default.weight'),
    table=run('table', TABLE | ATTENTION, own, base=[llama]),
    experts=run('experts', MIXED, header(EXPERTS), base=[llama, experts], use_rslora=True),
    lying=run('lying', LAID, header(LYING), base=[lying], fan_in_fan_out=True),
    sees=run('sees', {'model.vision_tower.layers.0.self_attn.q_proj': (16, 16)} | ATTENTION, header(SEES), base=[sees]),
    nobody=run('nobody', DENSE, own),
    nearly=run('nearly', DENSE, own, base=[wide, heads, experts, root / 'absent']),
    other=run('other', DENSE, own, own=[wide], base=[llama]),
    unknown=run('unknown', {'model.layers.0.self_attn.strange': (16, 16)}, own, base=[llama]),
)
print(json.dumps(done))
"""


class Witness:
    """A network that answers nothing, and sees who asks."""

    def __enter__(self):
        self.asked = 0
        self.door = socket.create_server(('127.0.0.1', 0))
        threading.Thread(target=self._watch, daemon=True).start()
        return self

    def _watch(self):
        while True:
            try:
                caller, _ = self.door.accept()
            except OSError:
                return
            self.asked += 1
            caller.close()

    def __exit__(self, *_):
        self.door.close()

    def environment(self):
        way = 'http://127.0.0.1:%d' % self.door.getsockname()[1]
        said = {**os.environ, 'HF_ENDPOINT': way, 'CUDA_VISIBLE_DEVICES': '-1', 'PYTHONIOENCODING': 'utf-8'}
        for name in ('HF_HUB_OFFLINE', 'TRANSFORMERS_OFFLINE', 'NO_PROXY', 'no_proxy'):
            said.pop(name, None)
        proxies = [f'{kind}_PROXY' for kind in ('HTTP', 'HTTPS', 'ALL')]
        return said | dict.fromkeys([*proxies, *map(str.lower, proxies)], way)


def _python(witness, place, *arguments):
    environment = witness.environment() | {'HF_HOME': str(place / 'cache'), 'PYTHONPATH': str(ROOT)}
    return subprocess.run(
        [sys.executable, '-s', *map(str, arguments)], cwd=ROOT, env=environment, capture_output=True, encoding='utf-8'
    )


class LoraToGGUF(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.folder = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.folder.cleanup)
        place = Path(cls.folder.name)
        driver = place / 'driver.py'
        driver.write_text(DRIVER, encoding='utf-8')
        models = place / 'models'
        models.mkdir()
        with Witness() as network:
            result = _python(network, place, driver, models)
            cls.asked = network.asked
        if result.returncode:
            raise AssertionError(result.stderr[-3000:] + result.stdout[-1000:])
        cls.done = json.loads(result.stdout.splitlines()[-1])

    def test_what_is_added_to_each_weight_is_what_peft_adds(self):
        for name in ('plain', 'stable', 'uneven', 'named', 'table', 'experts', 'lying'):
            with self.subTest(name):
                made = self.done[name]
                self.assertTrue(made['there'], made)
                self.assertEqual(made['names'], made['wanted'])
                # (Weights in 32 bits, and in 16 for one of them.)
                self.assertLess(made['far'], 1e-5)

    def test_a_rank_stabilised_strength_is_alpha_over_the_root_of_the_rank(self):
        # 6 / √4 is what llama.cpp makes of 12 / 4.
        self.assertAlmostEqual(self.done['stable']['alpha'], 12, places=5)
        self.assertAlmostEqual(self.done['plain']['alpha'], 6, places=5)

    def test_its_header_says_what_it_is_and_what_it_was_made_from(self):
        said = {'general.architecture': 'llama', 'general.type': 'adapter', 'adapter.type': 'lora'}
        made_from = {'axolithe.original': 'print-of-plain', 'axolithe.poids': 'adapter_model.safetensors'}
        self.assertEqual(self.done['plain']['fields'], said | made_from)
        self.assertEqual(self.done['experts']['fields']['general.architecture'], 'qwen3moe')

    def test_the_description_taken_is_that_of_the_model(self):
        # One twice as wide, one with other heads, one of another kind, then the right one.
        self.assertEqual(Path(self.done['plain']['base']).name, 'llama')
        for name in ('nobody', 'nearly'):
            self.assertEqual(self.done[name], {'base': None, 'there': False})
        self.assertEqual(self.done['other'], {'other': 'LlamaForCausalLM', 'there': False})

    def test_what_would_be_left_out_or_is_not_known_is_said_and_nothing_is_written(self):
        self.assertEqual(self.done['sees'], {'left': 'model.vision_tower.layers.0.self_attn.q_proj', 'there': False})
        self.assertIn('strange', self.done['unknown']['refused'])
        self.assertFalse(self.done['unknown']['there'])

    def test_nothing_is_asked_to_the_network_and_it_would_be_seen(self):
        self.assertEqual(self.asked, 0)
        place = Path(self.folder.name)
        lora = place / 'alone'
        lora.mkdir()
        (lora / 'adapter_config.json').write_text('{"lora_alpha": 6, "base_model_name_or_path": "nobody/has-this-one"}')
        source = next((place / 'models').glob('plain*')) / 'adapter_model.safetensors'
        (lora / 'adapter_model.safetensors').write_bytes(source.read_bytes())
        with Witness() as network:
            # The converter alone, as it is published.
            _python(network, place, ROOT / 'runner' / 'llama_cpp' / 'convert_lora_to_gguf.py', lora)
            self.assertGreater(network.asked, 0)


if __name__ == '__main__':
    unittest.main()
