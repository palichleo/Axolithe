"""Time a family of the built-in engine, phase by phase, outside the application.

A change to the engine is kept only once it is measured at least as fast, on the same files and
the same request. This runs the pipeline several times in one process (the worker of
the application outlives its jobs the same way: the first run is the cold one) and prints what
each phase cost, what stayed on the GPU and what was kept in RAM.

    python -s -m runner.bench <family> --model M.safetensors ... --out FOLDER

The families that can be timed, each with its own options: runner/benches/<its pipeline>.py.

    Common: [--runs 3] [--seed 1] [--size WxH] [--steps 8] [--frames 124] [--prompt "..."]
            [--new-prompts N] [--gpu-gib N] [--ram-reserve-gib N]

Each run has another prompt (the text encoder is part of what is timed) up to --new-prompts,
then the last one again. Nothing is written to the application's data: results go to --out.
"""

import argparse
import importlib
import importlib.util
import json
import sys
import time

from runner.benches import PROMPT
from runner.registry import families, family


def _benches():
    """(the bench modules of the families that are there, {family: (its pipeline, how its job is written)})."""
    parts, found = {}, {}
    for name, manifest in families().items():
        module = manifest.get('module', name)
        if importlib.util.find_spec('runner.benches.' + module):
            parts[module] = part = importlib.import_module('runner.benches.' + module)
            if name in part.JOBS:
                found[name] = ('runner.pipelines.' + module, part.JOBS[name])
    return list(parts.values()), found


PARTS, FAMILIES = _benches()


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('family', choices=sorted(FAMILIES))
    for name in ('model', 'text-encoder', 'vae', 'audio-vae', 'tokenizer', 'step-lora'):
        parser.add_argument('--' + name)
    parser.add_argument('--out', required=True)
    parser.add_argument('--runs', type=int, default=3)
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--size')
    parser.add_argument('--steps', type=int, help='8 unless the family has its own')
    parser.add_argument('--frames', type=int, default=124)
    parser.add_argument('--prompt', default=PROMPT)
    parser.add_argument('--new-prompts', type=int, default=0, help='prompts that differ; later runs repeat the last')
    parser.add_argument('--same-prompt', action='store_true', help='one prompt for every run')
    parser.add_argument('--lora', action='append', default=[], metavar='FILE:STRENGTH')
    parser.add_argument('--reference', action='append', default=[], metavar='ROLE=FILE')
    parser.add_argument('--keep', action='store_true', help='leave the model on the GPU between runs, as the Studio')
    parser.add_argument('--gpu-gib', type=float, help='ceiling on the weights kept on the GPU')
    parser.add_argument('--ram-reserve-gib', type=float, help='RAM the resident files must leave free')
    for part in PARTS:
        if hasattr(part, 'arguments'):
            part.arguments(parser)
    args = parser.parse_args(argv)
    if args.same_prompt:
        args.new_prompts = 1

    import torch

    from runner import engine as worker
    from runner.models import naming, residency

    if args.ram_reserve_gib is not None:
        residency.RESERVE = int(args.ram_reserve_gib * 1024**3)
    module_name, build = FAMILIES[args.family]
    module = importlib.import_module(module_name)
    # A family that sets its own reserve is given the one asked for here.
    if args.ram_reserve_gib is not None and hasattr(module, 'RAM_RESERVE_GIB'):
        module.RAM_RESERVE_GIB = args.ram_reserve_gib
    config = dict(cacheRoot=args.out, outputRoot=args.out)
    if args.gpu_gib is not None:
        config['cacheGiB'] = args.gpu_gib
    free, total = torch.cuda.mem_get_info()
    card = torch.cuda.get_device_name(0)
    print(f'{card} · torch {torch.__version__} · {free / 1024**3:.2f} GiB free of {total / 1024**3:.2f}', flush=True)

    for run in range(1, args.runs + 1):
        job = build(args, run)
        naming.declare(family(job['pipeline']), job['components'])
        marks = []
        started = time.perf_counter()

        def progress(**data):
            # A picture of the step (the preview the application shows) is not a phase.
            if not data.get('stage') and not data.get('step'):
                return
            memory = torch.cuda.memory_allocated() / 1024**3, torch.cuda.memory_reserved() / 1024**3
            marks.append((time.perf_counter() - started, data.get('stage'), data.get('step'), memory))

        def timeline():
            previous = 0.0
            for at, stage, step, (allocated, reserved) in marks:
                label = f'{stage} {step}' if step else stage
                print(f'  {at:7.2f} s  +{at - previous:6.2f}  {label:<34} {allocated:5.2f} / {reserved:5.2f} GiB')
                previous = at

        # As the worker does: PyTorch kept inside the video memory that is free now.
        ceiling = worker._vram_ceiling(torch)
        try:
            result = module.generate(job, config, progress)
        except BaseException:
            # What the run held, allocated / reserved, up to the failure.
            print(f'\nrun {run} failed after {time.perf_counter() - started:.1f} s', flush=True)
            timeline()
            raise
        finally:
            if ceiling:
                torch.cuda.set_per_process_memory_fraction(1.0)
        seconds = time.perf_counter() - started
        # As the Studio does between two creations, or as the chat does after one.
        worker.release(between=args.keep)
        print(f'\nrun {run}: {seconds:.1f} s  (seed {job["parameters"]["seed"]})', flush=True)
        timeline()
        metadata = result.get('metadata', {})
        timeline = metadata.get('timeline', [])
        steps = [mark for mark in timeline if mark.get('step')]
        kept = metadata.get('weights') or metadata.get('weight_cache')
        print('  weights:', json.dumps(kept, ensure_ascii=False)[:600])
        print('  peak video memory:', metadata.get('peak_vram_gib'), 'GiB')
        if steps:
            last = steps[-1].get('weights')
            if last:
                print('  copied to the GPU:', json.dumps(last))
            measures = [
                (key, [mark[key] for mark in steps if key in mark]) for key in ('allocated_gib', 'reserved_gib')
            ]
            print(
                '  during the steps:',
                ', '.join(f'{key} {max(values)}' for key, values in measures if values),
                '· lowest free',
                min(mark['free_gib'] for mark in steps if 'free_gib' in mark),
                'GiB',
            )
        print('  RAM:', json.dumps(residency.RESIDENCY.summary(), ensure_ascii=False))
        print('  file:', result['outputs'][0]['filename'], flush=True)
    return 0


if __name__ == '__main__':
    sys.exit(main())
