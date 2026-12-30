"""SCAIL-2 on the bench (runner.bench).

    python -s -m runner.bench wan_scail2 --model M.safetensors --text-encoder T.safetensors \\
        --clip-vision C.safetensors --vae V.safetensors --lora STEP_LORA:0.8 --lora DPO_LORA:1 \\
        --segmenter SAM.safetensors --segmenter-tokenizer TOKENIZER_FOLDER \\
        --reference driving_video=VIDEO --reference reference_image=IMAGE --out FOLDER \\
        [--mode animate: the character of the image moves as the video does, in its own scene] \\
        [--subject girl] [--reference-subject robot] [--frames 81]
"""

import uuid

from runner.benches import _loras, _need, _prompt, _size


def arguments(parser):
    parser.add_argument('--clip-vision')
    parser.add_argument('--segmenter')
    parser.add_argument('--segmenter-tokenizer', help='SCAIL-2: folder of the CLIP tokenizer SAM 3.1 reads')
    parser.add_argument('--subject', help='SCAIL-2: who to follow in the video ("girl, handkerchief")')
    parser.add_argument('--reference-subject', help='SCAIL-2: who to draw from the reference image')
    parser.add_argument('--segment-frames', type=int, help='SCAIL-2: frames of a segment, 81 unless the card is small')
    parser.add_argument(
        '--mode',
        choices=('replace', 'animate'),
        default='replace',
        help='SCAIL-2: replace the person of the video, or animate the character of the image',
    )


def wan_scail2_job(args, run):
    _need(args, 'model', 'text_encoder', 'vae', 'clip_vision')
    from runner.video.stream import probe

    references = [
        dict(input=role, role=role, path=path) for role, _, path in (item.partition('=') for item in args.reference)
    ]
    driving = next((ref['path'] for ref in references if ref['role'] == 'driving_video'), None)
    if not driving:
        raise SystemExit('missing: --reference driving_video=FILE')
    width, height = _size(args, '896x512')
    parameters = dict(
        prompt=_prompt(args, run),
        seed=args.seed + run - 1,
        width=width,
        height=height,
        steps=args.steps or 6,
        shift=5,
        frames=args.frames,
        fps=float(probe(driving)['fps']),
        audio=True,
        mode=args.mode,
    )
    if args.segment_frames:
        parameters['segment_frames'] = args.segment_frames
    components = dict(model=args.model, textEncoder=args.text_encoder, clipVision=args.clip_vision, vae=args.vae)
    # Without masks among the references, SAM 3.1 finds the subjects from these words.
    for name in ('subject', 'reference_subject'):
        if getattr(args, name):
            parameters[name] = getattr(args, name)
    if args.segmenter:
        components.update(segmenter=args.segmenter, segmenterTokenizer=args.segmenter_tokenizer)
    return dict(
        id=str(uuid.uuid4()),
        pipeline='wan_scail2',
        mediaType='video',
        parameters=parameters,
        components=components,
        loras=_loras(args),
        references=references,
    )


JOBS = {'wan_scail2': wan_scail2_job}
