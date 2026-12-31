"""MOSS Image on the bench (runner.bench).

    python -s -m runner.bench moss --model M.safetensors --text-encoder T.safetensors \\
        --vae V.safetensors --tokenizer TOKENIZER_FOLDER --out FOLDER [--cfg 3] [--negative "..."] \\
        [--lora FILE:STRENGTH]
"""

import uuid

from runner.benches import _loras, _need, _prompt, _size


def arguments(parser):
    parser.add_argument('--cfg', type=float, default=3.0, help='MOSS Image: guidance (1 follows the prompt alone)')
    parser.add_argument('--negative', default='', help='MOSS Image: negative prompt')


def moss_job(args, run):
    _need(args, 'model', 'text_encoder', 'vae', 'tokenizer')
    width, height = _size(args, '1024x1024')
    return dict(
        id=str(uuid.uuid4()),
        pipeline='moss',
        mediaType='image',
        parameters=dict(
            prompt=_prompt(args, run),
            negative_prompt=args.negative,
            seed=args.seed + run - 1,
            width=width,
            height=height,
            steps=args.steps or 50,
            cfg=args.cfg,
        ),
        components=dict(model=args.model, textEncoder=args.text_encoder, vae=args.vae, tokenizer=args.tokenizer),
        loras=_loras(args),
        references=[],
    )


JOBS = {'moss': moss_job}
