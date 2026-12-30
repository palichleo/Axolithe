"""What each family says to the bench (runner.bench), a module by pipeline: its usage and its options
(`arguments(parser)`, when it has its own), and how a job of each of its families is written (`JOBS`).
Here, what they share."""

PROMPT = 'A red fox sitting on a mossy rock in a misty pine forest at dawn, soft light, shallow depth of field'


def _prompt(args, run):
    turn = min(run, args.new_prompts) if args.new_prompts else run
    return args.prompt if turn == 1 else f'{args.prompt}, variation {turn}'


def _size(args, default):
    return tuple(int(side) for side in (args.size or default).lower().split('x'))


def _need(args, *names):
    missing = [name for name in names if not getattr(args, name)]
    if missing:
        raise SystemExit('missing: ' + ', '.join('--' + name.replace('_', '-') for name in missing))


def _loras(args):
    """--lora FILE:STRENGTH, as many times as there are LoRAs."""
    return [
        dict(id=f'lora-{index}', path=path, strength=float(strength))
        for index, (path, _, strength) in enumerate(item.rpartition(':') for item in args.lora)
    ]
