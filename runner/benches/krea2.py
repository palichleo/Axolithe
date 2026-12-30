"""Krea 2 on the bench (runner.bench).

    python -s -m runner.bench krea2 --model M.safetensors --text-encoder T.safetensors \\
        --vae V.safetensors --tokenizer TOKENIZER_FOLDER --out FOLDER [--lora FILE:STRENGTH]
"""

import uuid

from runner.benches import _loras, _need, _prompt, _size


def krea2_job(args, run):
    _need(args, 'model', 'text_encoder', 'vae', 'tokenizer')
    width, height = _size(args, '1024x1024')
    return dict(
        id=str(uuid.uuid4()),
        pipeline='krea2',
        mediaType='image',
        parameters=dict(
            prompt=_prompt(args, run),
            seed=args.seed + run - 1,
            width=width,
            height=height,
            steps=args.steps or 8,
            cfg=1,
            denoise=1,
            expandPrompt=False,
        ),
        components=dict(model=args.model, textEncoder=args.text_encoder, vae=args.vae, tokenizer=args.tokenizer),
        loras=_loras(args),
        references=[],
    )


JOBS = {'krea2': krea2_job}
