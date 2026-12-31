"""Wan 2.2 text to video: the two models of Wan 2.2 that are given no image, and their trial on a known picture."""

import json
import tempfile
import unittest
from contextlib import ExitStack
from pathlib import Path
from unittest import mock

import torch

from runner.models import trial, wan22
from runner.pipelines import wan22 as pipeline
from runner.registry import families, pipeline as module_of, validate_job
from runner.tests.test_wan22 import TEXT, header
from runner.video import scail


def shipped():
    root = Path(__file__).resolve().parents[1]
    found = [json.loads(path.read_text(encoding='utf-8')) for path in sorted((root / 'workflows').glob('*.json'))]
    (workflow,) = [item for item in found if item['pipeline'] == 'wan22_text']
    return workflow


class ModelTests(unittest.TestCase):
    def test_a_file_is_taken_for_what_it_is_and_the_other_wan_models_are_named(self):
        text, image = header(channels=wan22.LATENT_CHANNELS), header()
        names = wan22.validate_layout(text, text=True)
        self.assertEqual(names, wan22.validate_layout(image))
        for held, asked, said in (
            (image, dict(text=True), r'texte vers vidéo \(T2V 14B\) : son entrée est celle de image vers vidéo'),
            (text, {}, r'image vers vidéo \(I2V 14B\) : son entrée est celle de texte vers vidéo'),
            (header(channels=48), dict(text=True), '5B'),
            (dict(text, **{'vace_patch_embedding.weight': dict(dtype='F16', shape=[1])}), dict(text=True), 'vace_patch'),
        ):
            with self.assertRaisesRegex(ValueError, said):
                wan22.validate_layout(held, **asked)

    def test_a_pass_is_diffusers_own_computation_on_the_latents_alone(self):
        from diffusers import WanTransformer3DModel

        torch.manual_seed(0)
        sizes = dict(num_attention_heads=2, attention_head_dim=12, text_dim=TEXT, freq_dim=16, ffn_dim=48)
        channels = dict(in_channels=wan22.LATENT_CHANNELS, out_channels=wan22.LATENT_CHANNELS)
        model = WanTransformer3DModel(**sizes, **channels, num_layers=2, rope_max_seq_len=256).eval()
        latents, text = torch.randn(1, 16, 3, 8, 8), torch.randn(1, wan22.TEXT_TOKENS, TEXT)
        timestep = torch.tensor([500])
        with torch.no_grad():
            ours = wan22.forward(model, latents, timestep, text, None)
            theirs = model(latents, timestep, text, return_dict=False)[0]
        self.assertEqual(ours.shape, latents.shape)
        self.assertLess((ours - theirs).abs().max().item(), 1e-5)


class RuleTests(unittest.TestCase):
    def test_the_family_is_wan_22_without_an_image(self):
        text, image, workflow = families()['wan22_text'], families()['wan22'], shipped()
        self.assertIs(module_of('wan22_text'), pipeline)
        self.assertEqual((text['family'], text['roles'], workflow['references']), (pipeline.TEXT_FAMILY, {}, []))
        self.assertEqual(list(text['components']), list(image['components']))
        limits = lambda specs: {  # noqa: E731
            name: {key: value for key, value in spec.items() if key != 'note'} for name, spec in specs.items()
        }
        self.assertEqual(limits(text['parameters']), limits(image['parameters']))
        # The recipe of its step LoRAs, the same as the other's: two steps for each model.
        for made in (workflow['parameters'], text['template']['parameters']):
            self.assertEqual(made['negative_prompt']['value'], pipeline.AVOIDED)
            self.assertEqual(
                [made[name]['value'] for name in ('steps', 'cfg', 'shift', 'fps', 'step_lora_strength')],
                [pipeline.STEPS, pipeline.GUIDANCE, pipeline.SHIFT, pipeline.FPS, pipeline.LORA_STRENGTH],
            )
        plan = pipeline.experts(scail.sigmas(pipeline.STEPS, pipeline.SHIFT), wan22.TEXT_BOUNDARY)
        self.assertEqual(plan, ['high', 'high', 'low', 'low'])
        for components in (pipeline.COMPONENTS, pipeline.LORAS):
            for kind, name in components.items():
                self.assertEqual(wan22.expert({}, workflow['components'][name]['file']), kind)

    def sent(self, **more):
        folder = Path.cwd()
        return dict(
            schemaVersion=1,
            id='job',
            pipeline='wan22_text',
            mediaType='video',
            workflowId='text',
            workflowDigest='f' * 64,
            parameters=dict(prompt='a fox', seed=1, width=768, height=448, steps=4, cfg=1, shift=5, frames=81, fps=16),
            components={name: str(folder / (name + '.safetensors')) for name in families()['wan22_text']['components']},
            loras=[],
            references=[],
            **more,
        )

    def test_a_job_has_no_image_and_none_is_asked_for(self):
        self.assertIs(pipeline.check(self.sent(), None), None)
        validate_job(self.sent())
        start = dict(input='start', role='start_image', path=str(Path.cwd() / 'start.png'))
        with self.assertRaisesRegex(ValueError, 'reference role'):
            validate_job(dict(self.sent(), references=[start]))
        # (Wan 2.2 image to video still asks for one.)
        with self.assertRaisesRegex(ValueError, 'start image'):
            pipeline.check(dict(self.sent(), pipeline='wan22'), None)

    def test_its_files_are_checked_before_anything_is_loaded(self):
        text = {kind: header(kind.upper(), wan22.LATENT_CHANNELS) for kind in ('high', 'low')}
        job = self.sent()
        job['components'] = dict(model='C:/high.safetensors', modelLow='C:/low.safetensors')
        held = {'C:/high.safetensors': text['high'], 'C:/low.safetensors': text['low']}
        with mock.patch('runner.models.headers.header', held.get):
            pipeline.preflight(job, {})
            held['C:/low.safetensors'] = header('LOW')
            with self.assertRaisesRegex(ValueError, 'celle de image vers vidéo'):
                pipeline.preflight(job, {})
            held['C:/low.safetensors'] = text['high']
            with self.assertRaisesRegex(ValueError, 'échangez les deux fichiers'):
                pipeline.preflight(job, {})


class TrialTests(unittest.TestCase):
    """What a model is asked before it serves (runner.models.trial)."""

    known = torch.nn.functional.interpolate(trial.picture(8).mean(1, keepdim=True), size=(32, 32))[:, :, None]
    known = (known * 4 - 2).repeat(1, 16, 2, 1, 1)

    def noise(self):
        return torch.randn(self.known.shape, generator=torch.Generator('cpu').manual_seed(trial.SEED))

    def test_a_model_that_knows_the_way_is_told_from_one_that_guesses(self):
        way = self.noise() - self.known
        for level in pipeline.TRIED.values():
            asked = lambda answer: trial.skill(lambda latents, _level: answer(latents), self.known, level)  # noqa: B023, E731
            self.assertAlmostEqual(asked(lambda _: way), 1, places=4)
            # Half of it right, and what it was given added to its answer: still the way.
            other = torch.randn(self.known.shape, generator=torch.Generator('cpu').manual_seed(1))
            self.assertGreater(asked(lambda latents: way + other + 3 * latents), 0.5)
            # At random, and the picture given handed back or turned over: nothing of its own.
            self.assertLess(abs(asked(lambda _: other)), 0.05)
            self.assertLess(abs(asked(lambda latents: latents + 0.1 * other)), 0.05)
            # The other way round, or the right values in other places.
            self.assertLess(asked(lambda _: -way), 0)
            self.assertLess(asked(lambda _: way.flip(-1)), trial.NEEDED)

    def test_a_file_is_tried_once_as_long_as_it_does_not_change(self):
        way = self.noise() - self.known
        with tempfile.TemporaryDirectory() as folder:
            config, file = dict(cacheRoot=folder), Path(folder) / 'model.safetensors'
            file.write_bytes(b'weights')
            name = trial.pending(config, file)
            for wrong in (lambda *_: self.noise().flip(0, -1), lambda *_: way * float('nan')):
                with self.assertRaisesRegex(ValueError, 'ne retrouve pas une image connue') as refused:
                    trial.tried(config, name, file, wrong, self.known, 0.5)
                self.assertEqual(refused.exception.about, str(file))
                self.assertEqual(trial.pending(config, file), name)
            self.assertAlmostEqual(trial.tried(config, name, file, lambda *_: way, self.known, 0.5), 1, places=4)
            self.assertIsNone(trial.pending(config, file))
            file.write_bytes(b'other weights')
            self.assertNotIn(trial.pending(config, file), (None, name))


class GenerationTests(unittest.TestCase):
    """The whole of a video but its card: what is loaded, in what order, and what is asked of the models."""

    def draw(self, folder, answer):
        from runner.models import wan_vae

        events = []
        known = TrialTests.known
        way = torch.randn(known.shape, generator=torch.Generator('cpu').manual_seed(trial.SEED)) - known

        class VAE:
            def to(self, _device):
                return self

        class Expert:
            model = seen = None
            pool = mock.Mock(**{'summary.return_value': {}})

            def __init__(self, kind, path, _names, _lora, _camera, channels):
                self.kind, self.path, self.facts = kind, path, dict(expert=kind)
                events.append(f'{kind} of {channels} channels')

            def open(self, _budget):
                self.model = object()
                return self

            def close(self):
                self.model = None
                events.append('close ' + self.kind)

        def forward(_model, latents, timestep, text, condition, *_):
            self.assertIsNone(condition)
            tried = latents.shape == known.shape
            events.append(('trial at ' if tried else 'step at ') + str(int(timestep[0])))
            self.assertEqual(bool(text.any()), not tried)
            return answer(way) if tried else torch.zeros_like(latents)

        to, tensor, zeros = torch.Tensor.to, torch.tensor, torch.zeros
        here = lambda kwargs: {name: 'cpu' if value == 'cuda' else value for name, value in kwargs.items()}  # noqa: E731
        paths = {name: str(Path(folder) / name) for name in ('model', 'modelLow', 'textEncoder', 'vae')}
        for path in paths.values():
            Path(path).write_bytes(b'weights')
        # (A file keeps its date: the second video finds what was kept of the first.)
        import os

        for path in paths.values():
            os.utime(path, (1, 1))
        job = dict(
            pipeline='wan22_text',
            parameters=dict(width=64, height=32, frames=5, steps=2, seed=6, cfg=1, prompt='sky', fps=16),
            components=paths,
            loras=[],
            references=[],
        )
        mocks = {
            'torch.cuda.is_available': lambda: True,
            'torch.cuda.reset_peak_memory_stats': lambda: None,
            'torch.cuda.empty_cache': lambda: None,
            'torch.cuda.memory_allocated': lambda: 0,
            'torch.cuda.max_memory_allocated': lambda: 0,
            'torch.Tensor.to': lambda value, *args, **kwargs: to(value, *args, **here(kwargs)),
            'torch.Tensor.cuda': lambda value: value,
            'torch.tensor': lambda *args, **kwargs: tensor(*args, **here(kwargs)),
            'torch.zeros': lambda *args, **kwargs: zeros(*args, **here(kwargs)),
            'runner.models.headers.header': lambda path: path,
            'runner.models.pool.require': lambda *_: None,
            'runner.hardware.free_bytes': lambda _: 64 * 1024**3,
            'runner.memory.memory': lambda: {},
            'runner.video.export.save_video': lambda pixels, _config, _job, metadata: metadata,
            'runner.preview.send': lambda *_: None,
        }
        with ExitStack() as stack:
            for target, replacement in mocks.items():
                stack.enter_context(mock.patch(target, replacement))
            texts = lambda *_: ([torch.ones(1, wan22.TEXT_TOKENS, TEXT)], 0)  # noqa: E731
            stack.enter_context(mock.patch.multiple(pipeline, texts=texts, _Expert=Expert))
            stack.enter_context(
                mock.patch.multiple(
                    wan22, validate_layout=lambda *_, **which: which, positions=lambda *_: None, forward=forward
                )
            )
            stack.enter_context(
                mock.patch.multiple(
                    wan_vae,
                    load=lambda _path: events.append('load the VAE') or VAE(),
                    encode=lambda _vae, clip: events.append(f'encode {tuple(clip.shape)}') or known,
                    decode16=lambda *_: torch.zeros(1, 3, 5, 32, 64),
                )
            )
            try:
                made = pipeline.generate(job, dict(cacheRoot=folder), lambda **_: None)
            except ValueError as error:
                made = error
        return made, events

    def test_each_model_is_tried_before_its_first_video_and_not_before_the_next(self):
        steps = ['high of 16 channels', 'step at 1000', 'close high', 'low of 16 channels', 'step at 833', 'close low']
        with tempfile.TemporaryDirectory() as folder:
            made, events = self.draw(folder, lambda way: way)
            self.assertEqual(events[:2], ['load the VAE', 'encode (1, 3, 5, 256, 256)'])
            tried = [*steps[:1], 'trial at 900', *steps[1:4], 'trial at 500', *steps[4:]]
            self.assertEqual(events[2:], tried)
            self.assertEqual([round(open['trial'], 3) for open in made['weight_cache']['experts']], [1.0, 1.0])
            _made, events = self.draw(folder, lambda _way: self.fail('tried again'))
            self.assertEqual(events, [*steps, 'load the VAE'])

    def test_a_model_that_answers_at_random_makes_no_video(self):
        with tempfile.TemporaryDirectory() as folder:
            refused, events = self.draw(folder, lambda way: way.flip(-1, -2))
            self.assertIn('ne retrouve pas une image connue', str(refused))
            self.assertEqual(refused.about, str(Path(folder) / 'model'))
            # The card is given back, and nothing was drawn.
            self.assertEqual(events[-1], 'close high')
            self.assertFalse([event for event in events if event.startswith('step')])


if __name__ == '__main__':
    unittest.main()
