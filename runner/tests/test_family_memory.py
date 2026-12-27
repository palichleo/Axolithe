"""What a manifest says a creation takes beside its model (`memory`, in GiB) is what its pipeline counts: `works` for
the largest thing the shipped workflows make, `least` for the smallest, below which the engine refuses."""

import json
import math
from pathlib import Path
import unittest

from runner.pipelines import krea2, ltx25, minimax_h3, qwen_image_edit, seedvr2, wan22, wan_scail2
from runner.registry import families
from runner.video import scail

MEGAPIXEL = (1024, 1024)


def shipped(family):
    """The sizes the workflows shipped for a family make: (width, height, frames), smallest video first."""
    sizes = []
    for path in Path(__file__).resolve().parents[1].joinpath('workflows').glob('*.json'):
        workflow = json.loads(path.read_text(encoding='utf-8'))
        if workflow.get('pipeline') != family:
            continue
        asked = {name: spec.get('value', spec.get('default')) for name, spec in workflow['parameters'].items()}
        choices = workflow['parameters'].get('frames', {}).get('choices') or [asked.get('frames')]
        profiles = [profile['parameters'] for profile in (workflow.get('profiles') or {}).values()] or [{}]
        for profile in profiles:
            for frames in choices:
                made = {**asked, 'frames': frames, **profile}
                sizes.append((made.get('width'), made.get('height'), made['frames']))
    return sorted(sizes, key=lambda size: math.prod(side or 1 for side in size))


def picture(module):
    size = shipped(module.__name__.rsplit('.', 1)[-1])[-1]
    width, height = size[:2] if size[0] else MEGAPIXEL
    working = module.RESERVE_GIB + module.RESERVE_PER_MEGAPIXEL_GIB * width * height / 1024**2 + module.AHEAD_GIB
    return working, working


def ltx():
    working = lambda size: ltx25.working_gib({'frames': size[2]}, *size[:2], 0)  # noqa: E731
    small, *_, large = shipped('ltx25')
    return working(large) + ltx25.AHEAD_GIB, working(small)


def h3():
    tokens = lambda size: math.prod(minimax_h3.grid_of(dict(zip(('width', 'height', 'frames'), size)))) + 512  # noqa: E731
    small, *_, large = shipped('minimax_h3')
    return (
        minimax_h3.working_gib(tokens(large)) + minimax_h3.AHEAD_GIB,
        minimax_h3.least_gib(tokens(small)) + minimax_h3.EDGE_GIB,
    )


def wan(family):
    tokens = lambda size: wan22.tokens(size[2], size[1], size[0])  # noqa: E731
    small, *_, large = shipped(family)
    return wan22.working_gib(tokens(large)) + wan22.AHEAD_GIB, wan22.working_gib(tokens(small))


def segments():
    # A long video is made by segments as long as the card allows: 81 frames at the most (scail.plan).
    width, height, _frames = shipped('wan_scail2')[-1]
    working = lambda frames: wan_scail2.working_gib(scail.tokens(frames, height, width))  # noqa: E731
    return working(81) + wan_scail2.AHEAD_GIB, working(wan_scail2.SHORTEST)


def enlarged():
    working = seedvr2.working_gib(*(2 * side for side in MEGAPIXEL))
    return working, working - seedvr2.SURE_GIB


COUNTED = {
    'krea2': lambda: picture(krea2),
    'qwen_image_edit': lambda: picture(qwen_image_edit),
    'ltx25': ltx,
    'minimax_h3': h3,
    'wan22': lambda: wan('wan22'),
    'wan22_camera': lambda: wan('wan22_camera'),
    'wan22_text': lambda: wan('wan22_text'),
    'wan_scail2': segments,
    'seedvr2': enlarged,
}


class FamilyMemoryTests(unittest.TestCase):
    def test_a_manifest_says_the_memory_its_pipeline_counts(self):
        for name, count in COUNTED.items():
            with self.subTest(family=name):
                said = families()[name]['memory']
                works, least = count()
                self.assertAlmostEqual(said['works'], works, delta=0.051, msg=f'works: {works:.2f}')
                self.assertAlmostEqual(said['least'], least, delta=0.051, msg=f'least: {least:.2f}')

    def test_every_family_whose_model_converts_says_it(self):
        converts = {
            name
            for name, manifest in families().items()
            if any('INT8' in (part.get('reads') or ()) for part in manifest['components'].values())
        }
        self.assertEqual(converts, set(COUNTED))
        self.assertEqual({name for name, manifest in families().items() if 'memory' in manifest}, converts)


if __name__ == '__main__':
    unittest.main()
