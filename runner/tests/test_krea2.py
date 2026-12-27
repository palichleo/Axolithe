"""Krea 2's own rules and what its built-in engine keeps between two pictures."""

import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
from types import SimpleNamespace
from unittest.mock import patch

from runner.models.krea2_headers import validate_krea2_components, validate_lora
from runner.pipelines import krea2


def job():
    return dict(
        schemaVersion=1,
        id='job-one',
        pipeline='krea2',
        mediaType='image',
        workflowId='preset',
        workflowDigest='a' * 64,
        parameters=dict(prompt='a tree', seed=7, width=64, height=64, steps=1, cfg=1, denoise=1),
        components={k: str(Path.cwd() / f'{k}.safetensors') for k in ('model', 'textEncoder', 'vae')}
        | {'tokenizer': str(Path.cwd() / 'tokenizer')},
        loras=[],
        references=[],
    )


class Krea2Tests(unittest.TestCase):
    def test_expansion_requires_concrete_config_and_rejects_unknown_options(self):
        candidate = job()
        candidate['parameters']['expandPrompt'] = True
        with self.assertRaises(ValueError):
            krea2.check(candidate, None)
        candidate['promptExpansion'] = dict(
            template='Describe {{prompt}}',
            maxTokens=128,
            temperature=0.7,
            topK=50,
            topP=0.95,
            minP=0,
            repetitionPenalty=1.05,
            seed=7,
            suffix=' visual details',
        )
        krea2.check(candidate, None)
        candidate['promptExpansion']['template'] = 'no prompt placeholder'
        with self.assertRaises(ValueError):
            krea2.check(candidate, None)

    def test_layout_inspection_rejects_wrong_family(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'fake.safetensors'
            raw = json.dumps({'x': {'dtype': 'F32', 'shape': [1], 'data_offsets': [0, 4]}}).encode()
            path.write_bytes(struct.pack('<Q', len(raw)) + raw + b'1234')
            candidate = job()
            candidate['components'] = {k: str(path) for k in candidate['components']}
            with self.assertRaisesRegex(ValueError, '[Ii]ncompatible'):
                validate_krea2_components(candidate)

    def test_lora_rejects_orphan_and_unsupported_tensors(self):
        base = {'layer.weight': {'shape': [4, 8]}}
        entries = {'layer.lora_A.weight': {'shape': [2, 8]}, 'layer.lora_B.weight': {'shape': [4, 2]}}
        validate_lora(entries, base)
        with self.assertRaises(ValueError):
            validate_lora(entries | {'other.lora_B.weight': {'shape': [4, 2]}}, base)
        with self.assertRaises(ValueError):
            validate_lora(entries | {'layer.dora_scale': {'shape': [4]}}, base)

    def test_lora_of_every_common_naming_is_read_and_others_are_named(self):
        from runner.models.lora_keys import lora_pairs

        base = {'blocks.0.attn.wq.weight': {'shape': [4, 8]}, 'txt_fusion.proj.weight': {'shape': [4, 8]}}
        down, up, alpha = {'shape': [2, 8]}, {'shape': [4, 2]}, {'shape': []}
        # PEFT with a prefix and an alpha; kohya with dots; kohya with underscores, even for a
        # layer whose own name has one.
        for entries in (
            {
                'diffusion_model.blocks.0.attn.wq.lora_A.weight': down,
                'diffusion_model.blocks.0.attn.wq.lora_B.weight': up,
                'diffusion_model.blocks.0.attn.wq.alpha': alpha,
            },
            {'blocks.0.attn.wq.lora_down.weight': down, 'blocks.0.attn.wq.lora_up.weight': up},
            {
                'lora_unet_blocks_0_attn_wq.lora_down.weight': down,
                'lora_unet_blocks_0_attn_wq.lora_up.weight': up,
                'lora_unet_blocks_0_attn_wq.alpha': alpha,
                'lora_unet_txt_fusion_proj.lora_down.weight': down,
                'lora_unet_txt_fusion_proj.lora_up.weight': up,
            },
        ):
            validate_lora(entries, base)
            pairs, left = lora_pairs(entries, {key for key in base})
            self.assertFalse(left)
            self.assertIn('blocks.0.attn.wq.weight', pairs)
        # A pair that moves a norm's scale (a vector), beside a layer's: read and checked by size.
        norm = {'txtfusion.blocks.0.prenorm.scale': {'shape': [4]}}
        moved = {
            'diffusion_model.blocks.0.attn.wq.lora_A.weight': down,
            'diffusion_model.blocks.0.attn.wq.lora_B.weight': up,
            'diffusion_model.txtfusion.blocks.0.prenorm.scale.lora_down.weight': {'shape': [1, 1]},
            'diffusion_model.txtfusion.blocks.0.prenorm.scale.lora_up.weight': {'shape': [4, 1]},
            'diffusion_model.txtfusion.blocks.0.prenorm.scale.alpha': alpha,
        }
        validate_lora(moved, base | norm)
        pairs, left = lora_pairs(moved, set(base | norm))
        self.assertFalse(left)
        self.assertEqual(
            pairs['txtfusion.blocks.0.prenorm.scale'][0],
            'diffusion_model.txtfusion.blocks.0.prenorm.scale.lora_down.weight',
        )
        with self.assertRaisesRegex(ValueError, 'target/pair'):
            validate_lora(moved, base | {'txtfusion.blocks.0.prenorm.scale': {'shape': [5]}})
        # Another kind of adapter, or a LoRA of another model: said as such.
        with self.assertRaisesRegex(ValueError, 'LoKr'):
            validate_lora({'blocks.0.attn.wq.lokr_w1': down, 'blocks.0.attn.wq.lokr_w2': up}, base)
        with self.assertRaisesRegex(ValueError, 'another one'):
            validate_lora(
                {
                    'transformer_blocks.0.attn1.to_k.lora_A.weight': down,
                    'transformer_blocks.0.attn1.to_k.lora_B.weight': up,
                },
                base,
            )

    def test_a_lora_and_a_model_may_each_have_the_names_of_krea_or_those_of_diffusers(self):
        from runner.models.krea2_headers import called
        from runner.models.lora_keys import lora_pairs

        # Each weight by its two names, with its size in each.
        weights = (
            ('blocks.0.attn.wq.weight', [4, 8], 'transformer_blocks.0.attn.to_q.weight', [4, 8]),
            ('txtfusion.refiner_blocks.1.mlp.up.weight', [4, 8], 'text_fusion.refiner_blocks.1.ff.up.weight', [4, 8]),
            ('last.linear.weight', [4, 8], 'final_layer.linear.weight', [4, 8]),
            ('blocks.0.prenorm.scale', [6], 'transformer_blocks.0.norm1.weight', [6]),
            ('blocks.0.mod.lin', [36], 'transformer_blocks.0.scale_shift_table', [6, 6]),
        )
        for krea, _size, diffusers, _other in weights:
            self.assertEqual((called()(krea), called()(diffusers)), (diffusers, diffusers))

        def lora(place, prefix, ends, kept, flat=False):
            """The pairs of a LoRA that names these weights as Krea (place 0) or as diffusers (place 2) does."""
            held, stems = {}, []
            for weight in kept:
                stem = weight[place].removesuffix('.weight')
                stem = prefix + (stem.replace('.', '_') if flat else stem)
                rows, columns = weight[1] if len(weight[1]) == 2 else (weight[1][0], 1)
                held[stem + ends[0]], held[stem + ends[1]] = {'shape': [1, columns]}, {'shape': [rows, 1]}
                stems.append(stem + ends[0])
            return held, stems

        peft, kohya = ('.lora_A.weight', '.lora_B.weight'), ('.lora_down.weight', '.lora_up.weight')
        for model in (0, 2):
            header = {weight[model]: {'shape': weight[model + 1]} for weight in weights}
            for names in (0, 2):
                for prefix, ends, kept, flat in (
                    ('diffusion_model.', peft, weights, False),
                    ('transformer.', kohya, weights, False),
                    ('', peft, weights, False),
                    # (Written with '_', a LoRA names layers only.)
                    ('lora_unet_', kohya, weights[:3], True),
                ):
                    with self.subTest(model=model, names=names, prefix=prefix):
                        entries, stems = lora(names, prefix, ends, kept, flat)
                        validate_lora(entries, header, called())
                        pairs, left = lora_pairs(entries, header, called())
                        self.assertFalse(left)
                        # Each pair goes to the weight it names, by the name the file of the model has for it.
                        expected = {weight[model]: stem for weight, stem in zip(kept, stems, strict=True)}
                        self.assertEqual({target: down for target, (down, *_) in pairs.items()}, expected)
            # Of another size, or of another model: refused as before.
            for layer, columns, reason in (('blocks.0.attn.wq', 9, 'target/pair'), ('blocks.0.attn1.k', 8, 'another')):
                entries = {layer + peft[0]: {'shape': [2, columns]}, layer + peft[1]: {'shape': [4, 2]}}
                with self.assertRaisesRegex(ValueError, reason):
                    validate_lora(entries, header, called())

    def test_a_file_with_one_weight_under_its_two_names_is_refused(self):
        from runner.models.krea2_headers import validate_signature

        held = {'first.weight': {'shape': [6144, 64]}, 'img_in.weight': {'shape': [6144, 64]}}
        with self.assertRaisesRegex(ValueError, 'two names'):
            validate_signature('model', held)

    def test_architecture_preflight_imports_never_initialize_cuda(self):
        code = '''import sys
sys.path.insert(0,sys.argv[1])
import torch
def forbid(*args,**kwargs):
    raise AssertionError('Preflight attempted CUDA initialization')
torch.cuda._lazy_init=forbid
from runner.models.krea2_shapes import validate_shapes
try:validate_shapes(dict(model={},textEncoder={},vae={}))
except ValueError:pass
assert not torch.cuda.is_initialized()
assert 'sageattention' not in sys.modules
'''
        result = subprocess.run(
            [sys.executable, '-s', '-c', code, str(Path.cwd())], text=True, capture_output=True, timeout=60
        )
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_the_engine_reads_the_model_as_its_file_stores_it(self):
        source = Path(krea2.__file__).read_text(encoding='utf-8')
        # No second copy of the model on disk.
        for gone in ('PreparedWeights', 'cache_root', 'save_file'):
            self.assertNotIn(gone, source)
        self.assertIn('open_store(str(files[\'transformer\']), reserve=ram_reserve)', source)
        # What the card has free decides the share of the model that stays on it, less what is
        # copied in advance of the layers that do not stay.
        self.assertIn('budget = room(reserve + AHEAD_GIB)', source)
        self.assertIn('ahead_gib=AHEAD_GIB', source)
        # The blocks that stay on it are spread through the model before any is laid.
        self.assertLess(source.index('pool.spread()'), source.index('pool.lay('))
        self.assertGreaterEqual(krea2.RESERVE_GIB, 2)


class HeldTests(unittest.TestCase):
    """(27/12) A card of 8 GiB copied the whole encoder, 4.9 GiB, at every token of the prompt it wrote."""

    def store(self, room):
        from runner.models.krea2_text import Held

        self.read = []
        sizes = {'a.weight': 40, 'b.weight': 30, 'c.weight': 50, 'a.weight_scale': 1, 'a.comfy_quant': 9}

        class Tensor(SimpleNamespace):
            def to(self, device):
                return Tensor(key=self.key, device=device, numel=self.numel, element_size=self.element_size)

        def get_tensor(key):
            self.read.append(key)
            return Tensor(key=key, device='cpu', numel=lambda: sizes[key], element_size=lambda: 1)

        return Held(SimpleNamespace(get_tensor=get_tensor, keys=lambda: list(sizes), metadata=lambda: {}), room, 'cuda')

    def test_what_fits_of_the_file_is_read_once_and_the_rest_at_every_pass(self):
        held = self.store(100)
        for _token in range(3):
            given = {key: held.get_tensor(key).device for key in held.keys()}
        cards = {'a.weight': 'cuda', 'b.weight': 'cuda', 'c.weight': 'cpu', 'a.weight_scale': 'cuda'}
        # (What a layer says of itself is read by the processor: it stays there.)
        self.assertEqual(given, {**cards, 'a.comfy_quant': 'cpu'})
        self.assertEqual([self.read.count(key) for key in given], [1, 1, 3, 1, 1])
        # No room at all: as before.
        self.assertEqual(self.store(-5).get_tensor('a.weight').device, 'cpu')

    def test_the_card_has_nothing_of_it_once_the_prompt_is_read(self):
        import inspect

        from runner.models import krea2_text

        source = inspect.getsource(krea2_text.encode_prompt)
        self.assertLess(source.index('store.kept.clear()'), source.index('torch.cuda.empty_cache()'))


class KeptPromptTests(unittest.TestCase):
    def setUp(self):
        from runner.models import krea2_text

        self.text = krea2_text
        self.text.KEPT.clear()
        self.folder = tempfile.TemporaryDirectory()
        self.encoder = Path(self.folder.name) / 'encoder.safetensors'
        self.encoder.write_bytes(b'weights')
        self.files = dict(encoder=self.encoder)

    def tearDown(self):
        self.text.KEPT.clear()
        self.folder.cleanup()

    def encode(self, prompt, refine=False, dtype='bf16', expansion=None):
        stages = []
        plan = self.plan = dict(prompt=prompt, refine_enabled=refine, promptExpansion=expansion)
        with patch.dict(sys.modules, torch=SimpleNamespace()):
            result = self.text.encode_prompt(
                plan, self.files, self.folder.name, None, 'cuda', dtype, lambda stage, **_: stages.append(stage)
            )
        return result, stages

    def kept(self, prompt, expansion=None):
        from runner.models.conditioning import stamp

        rewriting = repr(expansion) if expansion else None
        return (self.text._identity(self.encoder), repr(stamp(self.folder.name)), prompt, 'bf16', rewriting)

    def test_the_same_prompt_does_not_bring_the_encoder_back(self):
        moved = SimpleNamespace(to=lambda **where: ('on', where['device'], where['dtype']))
        self.text.KEPT[self.kept('a fox')] = moved, 'a fox'
        result, stages = self.encode('a fox')
        self.assertEqual(result, ('on', 'cuda', 'bf16'))
        self.assertEqual(stages, ['prompt already encoded'])

    def test_a_rewritten_prompt_is_written_once_for_every_version_of_an_image(self):
        asked = dict(template='Rewrite {{prompt}}', seed=0)
        self.text.KEPT[self.kept('a fox', asked)] = SimpleNamespace(to=lambda **_: 'kept'), 'A red fox at dawn'
        self.assertEqual(self.encode('a fox', True, expansion=asked), ('kept', ['prompt already encoded']))
        # The words really drawn are those of the image, the second time as the first.
        self.assertEqual(self.plan['prompt'], 'A red fox at dawn')
        # Another instruction writes other words.
        with self.assertRaises(Exception):
            self.encode('a fox', True, expansion=dict(asked, template='Shorten {{prompt}}'))

    def test_another_prompt_another_encoder_or_a_rewritten_prompt_is_encoded_again(self):
        self.text.KEPT[self.kept('a fox')] = SimpleNamespace(to=lambda **_: 'kept'), 'a fox'
        # Anything else goes on to load the encoder (which this fake environment does not have).
        for prompt, refine in (('a wolf', False), ('a fox', True)):
            with self.assertRaises(Exception):
                self.encode(prompt, refine)
        with self.assertRaises(Exception):
            self.encode('a fox', dtype='float32')
        self.encoder.write_bytes(b'other weights, another size')
        with self.assertRaises(Exception):
            self.encode('a fox')


class StreamedEncoderTests(unittest.TestCase):
    """The text encoder on a card it does not fit on: one module's weights there at a time."""

    def test_each_module_receives_its_weights_for_its_forward_and_gives_them_back(self):
        try:
            import torch
            from accelerate import init_empty_weights
        except ImportError:
            self.skipTest('torch and accelerate are required')
        from runner.models.krea2_text import stream_weights

        def build():
            return torch.nn.Sequential(torch.nn.Embedding(10, 4), torch.nn.Linear(4, 4), torch.nn.Linear(4, 2))

        torch.manual_seed(0)
        reference = build().double()
        weights = dict(reference.named_parameters())
        with init_empty_weights():
            model = build()
        held, loaded = [], []

        def load(name):
            # How many weights are out of the file while this one is asked for.
            held.append(sum(not parameter.is_meta for parameter in model.parameters()))
            loaded.append(name)
            return weights[name].detach().clone()

        stream_weights(model, load, 'cpu')
        tokens = torch.tensor([[1, 2, 3]])
        with torch.inference_mode():
            first, second = model(tokens), model(tokens)
            expected = reference(tokens)
        # The same numbers, in the precision of the weights given (not that of the empty model).
        self.assertEqual(first.dtype, torch.float64)
        self.assertTrue(torch.equal(first, expected) and torch.equal(second, expected))
        # Read again at every forward, one module at a time, and nothing is left behind.
        self.assertEqual(loaded, ['0.weight', '1.weight', '1.bias', '2.weight', '2.bias'] * 2)
        self.assertLessEqual(max(held), 1)
        self.assertTrue(all(parameter.is_meta for parameter in model.parameters()))
        with self.assertRaises(IndexError), torch.inference_mode():
            model(torch.tensor([[99]]))
        self.assertTrue(all(parameter.is_meta for parameter in model.parameters()))


class DenoiseTests(unittest.TestCase):
    """What the first step reads (runner.pipelines.sampling), on small tensors: no model here."""

    def start(self, denoise, source, steps=8):
        import torch

        from runner.pipelines.sampling import applied_denoise, simple_sigmas, start_latents

        noise = torch.randn((1, 16, 4, 4), generator=torch.Generator('cpu').manual_seed(3))
        used = applied_denoise(denoise, source is not None)
        sigmas = torch.tensor(simple_sigmas(steps, used, torch))
        return used, sigmas, noise, start_latents(noise, source, sigmas[0])

    def test_an_image_to_modify_is_kept_in_part_below_a_denoise_of_one(self):
        import torch

        source = torch.full((1, 16, 4, 4), 2.0)
        used, sigmas, noise, latents = self.start(0.75, source)
        self.assertEqual((used, len(sigmas)), (0.75, 9))
        # The shipped workflow (8 steps, 0.75): the first sigma leaves a share of the image.
        self.assertTrue(0.9 < float(sigmas[0]) < 0.95, float(sigmas[0]))
        self.assertTrue(torch.allclose(latents, noise * sigmas[0] + source * (1 - sigmas[0])))
        kept = (latents - noise * sigmas[0]) / source
        self.assertTrue(torch.allclose(kept, torch.full_like(kept, 1 - float(sigmas[0])), atol=1e-6))
        self.assertGreater(float(kept.mean()), 0.05)
        # The lower the denoise, the more of the image is left.
        self.assertLess(float(self.start(0.5, source)[1][0]), float(sigmas[0]))
        # At 1, their own choice in a workflow, the image is entirely replaced.
        used, sigmas, noise, latents = self.start(1, source)
        self.assertEqual((used, float(sigmas[0])), (1, 1.0))
        self.assertTrue(torch.equal(latents, noise))

    def test_without_an_image_the_picture_starts_from_pure_noise_whatever_the_denoise(self):
        import torch

        for denoise in (1, 0.75, 0.3):
            used, sigmas, noise, latents = self.start(denoise, None)
            self.assertEqual((used, float(sigmas[0]), float(sigmas[-1])), (1, 1.0, 0.0), denoise)
            self.assertTrue(torch.equal(latents, noise), denoise)
        with self.assertRaisesRegex(ValueError, 'Denoise'):
            self.start(0, None)
        with self.assertRaisesRegex(ValueError, 'Denoise'):
            self.start(1.5, torch.zeros((1, 16, 4, 4)))

    def test_the_engine_of_krea_2_starts_from_these_functions(self):
        import inspect

        code = inspect.getsource(krea2._generate)
        for call in ("applied_denoise(plan['denoise'], source is not None)", 'start_latents(noise, source, sigmas[0])'):
            self.assertTrue(call in code, 'krea2._generate no longer calls ' + call)
        # No image to modify is no image at all, not one of zeros to mix with the noise.
        self.assertFalse('zeros_like(noise)' in code)


class CompiledOnceTests(unittest.TestCase):
    """(27/12) The fused kernels were compiled for one number of rows: again for every prompt of another length."""

    def constants(self, kernel, call):
        """What `call` gives `kernel` as constants of its code: other ones, another compilation."""
        import inspect

        from runner.models import krea2_kernels

        asked = []

        class Launched:
            def __getitem__(self, _grid):
                return lambda *values, **options: asked.append((values, options))

        real = getattr(krea2_kernels, kernel)
        with patch.object(krea2_kernels, kernel, Launched()):
            call(krea2_kernels)
        ((values, options),) = asked
        names = list(inspect.signature(real.fn).parameters)
        fixed = {parameter.name for parameter in real.params if parameter.is_constexpr}
        self.assertTrue(fixed)
        return {name: value for name, value in zip(names, values, strict=True) if name in fixed} | options

    def test_the_kernels_are_the_same_whatever_the_length_of_the_prompt(self):
        import torch

        def norm(rows, pictures):
            table = torch.zeros(pictures, 6144)
            return lambda kernels: kernels.norm(torch.zeros(pictures, rows, 6144), torch.ones(6144), 1e-6, table, table)

        def heads(rows):
            return lambda kernels: kernels.norm(torch.zeros(1, rows, 48, 128), torch.ones(128), 1e-6)

        def residual(rows, pictures):
            values = torch.zeros(pictures, rows, 6144)
            return lambda kernels: kernels.residual(values, values, torch.zeros(pictures, 6144))

        for kernel, call in (('_norm', norm), ('_residual', residual)):
            first = self.constants(kernel, call(40, 1))
            for rows, pictures in ((41, 1), (77, 1), (40, 2)):
                self.assertEqual(self.constants(kernel, call(rows, pictures)), first, (kernel, rows, pictures))
        self.assertEqual(self.constants('_norm', heads(40)), self.constants('_norm', heads(53)))


if __name__ == '__main__':
    unittest.main()
