"""MiniMax-H3 and pi H3 on the bench (runner.bench).

    python -s -m runner.bench minimax_h3 --model M.safetensors --text-encoder T.safetensors \\
        --vae V.safetensors --audio-vae A.safetensors --tokenizer TOKENIZER_FOLDER --out FOLDER \\
        [--steps 20: MiniMax's own checkpoints] [--reference-model REF2VA --reference reference_image=FILE]
    python -s -m runner.bench pi_h3 (MiniMax's FL2VA and the rest as minimax_h3) --step-adapter PI_H3.safetensors \
        [--reference start_image=FILE] [--reference end_image=FILE]
"""

import uuid

from runner.benches import _need, _prompt, _size


def arguments(parser):
    parser.add_argument('--reference-model')
    # pi H3: the step adapter MiniMax's FL2VA is computed with.
    parser.add_argument('--step-adapter')
    parser.add_argument('--sparse-keep', type=float, help='MiniMax-H3: video sparse attention, percent of cubes kept')
    parser.add_argument('--sparse-start', type=float, default=0.2, help='MiniMax-H3: share of the steps kept dense')


def minimax_h3_job(args, run):
    _need(args, 'model', 'text_encoder', 'vae', 'audio_vae', 'tokenizer')
    width, height = _size(args, '768x448')
    return dict(
        id=str(uuid.uuid4()),
        pipeline='minimax_h3',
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
            audio=True,
            overlap_frames=22,
            attention='comfy_kitchen',
            sparse_attention='vsa' if args.sparse_keep else 'off',
            sparse_keep=args.sparse_keep or 10,
            sparse_start=args.sparse_start,
        ),
        components=dict(
            model=args.model,
            textEncoder=args.text_encoder,
            tokenizer=args.tokenizer,
            vae=args.vae,
            audioVae=args.audio_vae,
            # MiniMax's own checkpoints: the file that reads reference images (Ref2VA).
            **({'referenceModel': args.reference_model} if args.reference_model else {}),
        ),
        loras=[],
        references=[
            dict(input=role, role=role, path=path) for role, _, path in (item.partition('=') for item in args.reference)
        ],
    )


def pi_h3_job(args, run):
    """pi H3: the job of MiniMax H3 with its step adapter. Its steps are the adapter's, and it is computed
    dense: neither is asked."""
    _need(args, 'step_adapter')
    job = minimax_h3_job(args, run)
    job['pipeline'] = 'pi_h3'
    for name in ('steps', 'sparse_attention', 'sparse_keep', 'sparse_start', 'overlap_frames'):
        del job['parameters'][name]
    job['components']['stepAdapter'] = args.step_adapter
    return job


JOBS = {'minimax_h3': minimax_h3_job, 'pi_h3': pi_h3_job}
