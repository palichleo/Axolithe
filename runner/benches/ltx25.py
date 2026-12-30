"""LTX 2.5 on the bench (runner.bench).

    python -s -m runner.bench ltx25 --model M.safetensors --text-encoder T.safetensors \\
        --vae V.safetensors --audio-vae A.safetensors [--upscaler U.safetensors] --out FOLDER \\
        [--reference start_image=FILE] [--silent] \\
        [--lora IC_LORA:1 --reference reference_video=GUIDE --reference reference_video=VIDEO]
"""

import uuid

from runner.benches import _loras, _need, _prompt, _size


def arguments(parser):
    parser.add_argument('--upscaler')
    parser.add_argument('--silent', action='store_true', help='LTX 2.5: a video without sound')


def ltx25_job(args, run):
    _need(args, 'model', 'text_encoder', 'vae', 'audio_vae')
    width, height = _size(args, '288x512')
    components = dict(model=args.model, textEncoder=args.text_encoder, vae=args.vae, audioVae=args.audio_vae)
    # With the latent upscaler, a large video is sampled in two passes, as the workflow does.
    if args.upscaler:
        components['upscaler'] = args.upscaler
    return dict(
        id=str(uuid.uuid4()),
        pipeline='ltx25',
        mediaType='video',
        parameters=dict(
            prompt=_prompt(args, run),
            seed=args.seed + run - 1,
            width=width,
            height=height,
            steps=args.steps or 8,
            stage='draft',
            frames=args.frames,
            fps=24,
            audio=not args.silent,
            start_strength=0.7,
            end_strength=0.7,
            image_compression=18,
            msr_strength=1,
            msr_frames=33,
            overlap_frames=9,
        ),
        components=components,
        loras=_loras(args),
        # An image to start or end on, or the reference videos of an IC-LoRA, in its order.
        references=[
            dict(input=f'{role}-{index}', role=role, path=path)
            for index, (role, _, path) in enumerate(item.partition('=') for item in args.reference)
        ],
    )


JOBS = {'ltx25': ltx25_job}
