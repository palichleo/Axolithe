"""Wan 2.2 and Wan 2.2 Caméra on the bench (runner.bench).

    python -s -m runner.bench wan22 --model HIGH.safetensors --model-low LOW.safetensors \\
        --text-encoder T.safetensors --vae V.safetensors --reference start_image=FILE --out FOLDER \\
        [--step-lora HIGH_LORA --step-lora-low LOW_LORA: four steps] [--frames 81] [--size 768x448] \\
        [--lora FILE:STRENGTH: to the model its name says, high or low, else to both]
    python -s -m runner.bench wan22_camera (the two files of Fun Camera, the rest as wan22) \\
        [--camera orbit_left: a movement of runner.video.camera, each run its own when several
         are given, « none » for no camera read] [--camera-speed 1] [--same-seed]
"""

import uuid

from runner.benches import _loras, _need, _prompt, _size


def arguments(parser):
    # Its second model (« low noise ») and that one's step LoRA.
    parser.add_argument('--model-low')
    parser.add_argument('--step-lora-low')
    parser.add_argument('--camera', action='append', default=[], help='Wan 2.2 Fun Camera: a movement, one a run')
    parser.add_argument('--camera-speed', type=float, default=1.0, help='Wan 2.2 Fun Camera: 1 is the usual speed')
    parser.add_argument('--same-seed', action='store_true', help='every run draws from the noise of --seed')
    parser.add_argument('--guidance', type=float, help='Wan 2.2 without its step LoRAs: guidance (3.5 unless given)')


def wan22_job(args, run):
    _need(args, 'model', 'model_low', 'text_encoder', 'vae')
    references = [
        dict(input=role, role=role, path=path) for role, _, path in (item.partition('=') for item in args.reference)
    ]
    if not any(ref['role'] == 'start_image' for ref in references):
        raise SystemExit('missing: --reference start_image=FILE')
    width, height = _size(args, '768x448')
    components = dict(model=args.model, modelLow=args.model_low, textEncoder=args.text_encoder, vae=args.vae)
    # With its two step LoRAs, as the application ships the model: 4 steps and no guidance.
    lightning = bool(args.step_lora and args.step_lora_low)
    if lightning:
        components.update(stepLora=args.step_lora, stepLoraLow=args.step_lora_low)
    return dict(
        id=str(uuid.uuid4()),
        pipeline='wan22',
        mediaType='video',
        parameters=dict(
            prompt=_prompt(args, run),
            seed=args.seed + run - 1,
            width=width,
            height=height,
            steps=args.steps or (4 if lightning else 20),
            # (--guidance: another one than the official 3.5, for the recipe without the step LoRAs.)
            cfg=1 if lightning else (args.guidance or 3.5),
            shift=5,
            # (4n + 1 frames: 81, five seconds, unless such a length is asked.)
            frames=args.frames if args.frames % 4 == 1 else 81,
            fps=16,
        ),
        components=components,
        loras=_loras(args),
        references=references,
    )


def wan22_camera_job(args, run):
    """Wan 2.2 Fun Camera: the job of Wan 2.2 with a movement, one a run when several are named
    (the last one again beyond them). With --same-seed every run draws from the same noise: the
    videos then differ by the camera alone."""
    job = wan22_job(args, run)
    moves = args.camera or ['none']
    job['pipeline'] = 'wan22_camera'
    job['parameters'].update(camera=moves[min(run, len(moves)) - 1], camera_speed=args.camera_speed)
    # With its step LoRAs, the steps the family ships (8: at Wan 2.2's 4 a subject is drawn twice).
    if not args.steps and 'stepLora' in job['components']:
        from runner.pipelines import wan22

        job['parameters']['steps'] = wan22.CAMERA_STEPS
    if args.same_seed:
        job['parameters']['seed'] = args.seed
    return job


JOBS = {'wan22': wan22_job, 'wan22_camera': wan22_camera_job}
