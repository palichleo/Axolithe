"""Qwen-Image-Edit on the bench (runner.bench).

    python -s -m runner.bench qwen_image_edit --model M.safetensors --text-encoder T.safetensors \\
        --vae V.safetensors --tokenizer TOKENIZER_FOLDER --step-lora LIGHTNING.safetensors \\
        --reference edit_image=FILE [--reference reference_image=FILE] --out FOLDER \\
        [--lora ANGLES.safetensors:1 --prompt "<sks> right side view eye-level shot medium shot"]
"""

import uuid

from runner.benches import _loras, _need, _prompt, _size


def qwen_image_edit_job(args, run):
    """Qwen-Image-Edit-2511 as the application ships it: its step LoRA (8 steps, no guidance), the
    image to modify, up to two others; a LoRA of the user's (the angles of fal) with --lora. Without
    --size the picture takes the ratio of the image to modify, at a megapixel."""
    _need(args, 'model', 'text_encoder', 'vae', 'tokenizer', 'step_lora')
    references = [
        dict(input=role, role=role, path=path) for role, _, path in (item.partition('=') for item in args.reference)
    ]
    if not any(ref['role'] == 'edit_image' for ref in references):
        raise SystemExit('missing: --reference edit_image=FILE')
    parameters = dict(prompt=_prompt(args, run), seed=args.seed + run - 1, steps=args.steps or 8, cfg=1)
    if args.size:
        parameters['width'], parameters['height'] = _size(args, args.size)
    return dict(
        id=str(uuid.uuid4()),
        pipeline='qwen_image_edit',
        mediaType='image',
        parameters=parameters,
        components=dict(
            model=args.model,
            textEncoder=args.text_encoder,
            vae=args.vae,
            tokenizer=args.tokenizer,
            stepLora=args.step_lora,
        ),
        loras=_loras(args),
        references=references,
    )


JOBS = {'qwen_image_edit': qwen_image_edit_job}
