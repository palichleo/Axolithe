"""An original that is already the engine's file, studied by the NVIDIA cards, or written by them in other types.

    python -s -m runner.factory ORIGINAL.gguf TARGET.gguf --plan PLAN.json
    python -s -m runner.factory ORIGINAL.gguf --study STUDY.json

(One published as a folder goes through llama.cpp's converter: runner.to_gguf, `--plan` and `--study`.) What goes on is told
on the output, a line of JSON at a time (runner.factory.saying).
"""

import json
import sys
from pathlib import Path

GGUF = Path(__file__).parents[1] / 'llama_cpp' / 'gguf-py'


def main(arguments):
    sys.path.insert(1, str(GGUF))
    import torch
    from runner.factory import assembly, container, room, saying
    from runner.factory import study as studying

    cards = [torch.device('cuda', index) for index in range(torch.cuda.device_count())]
    with saying.Saying() as say, room.telling(say):
        match arguments:
            case [original, target, '--plan', plan]:
                plan = assembly.Plan(plan)
                took = assembly.written(assembly.copied(container.Original(original), plan, say), target, plan, cards, say)
            case [original, '--study', study]:
                sources, asked = container.Original(original).sources, studying.Asked(study)
                took = room.again(lambda: studying.study(sources, asked, cards, say))
            case _:
                raise SystemExit(__doc__)
    print(json.dumps({'took': took}))


if __name__ == '__main__':
    main(sys.argv[1:])
