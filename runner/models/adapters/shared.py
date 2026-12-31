"""The LoRAs of a family whose steps are drawn by several models: which goes to which.

The manifest of the family says it (`parts` of its `loras`): each model by the component that holds it, and how a file
made for it says so in its name (`match`), once what only looks like it (`ignore`: « low_vram ») is taken out. The
application reads the same rule, to show the two halves of a LoRA as one
(rust/crates/axolithe-models/src/loras.rs)."""

import re
from pathlib import PurePath


def part_of(path, loras):
    """The model a LoRA says it is for by the name of its file, among the `parts` of a family; None when it says
    nothing, or names several."""
    name = PurePath(str(path).replace('\\', '/')).stem.lower()
    if loras.get('ignore'):
        name = re.sub(loras['ignore'], ' ', name)
    found = [part for part, said in loras.get('parts', {}).items() if re.search(said['match'], name)]
    return found[0] if len(found) == 1 else None


def shared(items, loras):
    """{part: its LoRAs, in their order}: a file that names a model goes to that one, one that says nothing to them
    all."""
    told = [(item, part_of(item['path'], loras)) for item in items]
    return {part: [item for item, own in told if own in (None, part)] for part in loras['parts']}
