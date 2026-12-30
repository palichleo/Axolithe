"""How many bits each layer of a model gets, for the room there is: the bytes go where they take away the most error.

It needs the probe of the model: a JSON file {layer: {"n": [rows, columns], "c4 rtn": ..., "c6 rtn": ..., "c8 rtn": ...}},
each cost the squared error that width puts on the answer of the model, the layer alone being rounded. Such a file is
measured, on the card, never guessed: the model is run on real inputs, and a backward pass says how much each weight of
a layer moves the answer. Without one, a model is converted to 8 bits, or with a split written by hand (--bits).

A layer is named as in the file of the model, or by the end of that name when only one layer ends so.
"""

from runner import widths


def named(names, layers):
    """{name: layer of `layers` it names}. A name no layer or two layers answer to is refused: the split is not
    this model's."""
    ends = {}
    for layer in layers:
        parts = layer.split('.')
        for at in range(len(parts)):
            ends.setdefault('.'.join(parts[at:]), []).append(layer)
    found = {}
    for name in names:
        fits = [name] if name in layers else ends.get(name, [])
        if len(fits) != 1:
            why = 'aucune couche de ce modèle' if not fits else 'plusieurs couches de ce modèle'
            raise ValueError(f'Ce partage des bits nomme « {name} », qui désigne {why} : il n’est pas fait pour lui.')
        found[name] = fits[0]
    return found


def _hull(choices):
    """Of [(bytes, loss, bits)], those worth taking: each byte more gains less than the one before."""
    kept = []
    for size, loss, bits in sorted(choices):
        if kept and loss >= kept[-1][1]:
            continue
        while len(kept) >= 2:
            (a, high, _), (b, low, _) = kept[-2], kept[-1]
            if (high - low) * (size - a) > (high - loss) * (b - a):
                break
            kept.pop()
        kept.append((size, loss, bits))
    return kept


def choose(probe, shapes, room, rounding):
    """{layer: bits} for the layers the probe measured, their bytes within `room`. `shapes`: {layer: (rows, columns)}
    of every layer that can be narrowed; `probe`: the file described above."""
    names = named(probe, shapes)
    hulls = {}
    for name, layer in names.items():
        entry = probe[name]
        if list(entry['n']) != list(shapes[layer]):
            raise ValueError(f'La sonde n’est pas celle de ce modèle : {name} n’a pas la même taille.')
        choices = [
            (widths.size(shapes[layer], bits), rounding.loss(entry, bits), bits)
            for bits in widths.WIDTHS
        ]
        hulls[layer] = _hull(choices)
    if not hulls:
        raise ValueError('Cette sonde ne mesure aucune couche.')
    taken = dict.fromkeys(hulls, 0)
    used = sum(hull[0][0] for hull in hulls.values())
    if used > room:
        raise ValueError(
            f'Même au plus petit, ces couches prennent {used / 1024**3:.2f} Gio, plus que la place donnée '
            f'({max(room, 0) / 1024**3:.2f} Gio).'
        )
    steps = (
        ((after - before) / (b - a), b - a, layer, at + 1)
        for layer, hull in hulls.items()
        for at, ((a, before, _), (b, after, _)) in enumerate(zip(hull, hull[1:]))
    )
    # By what each byte takes away. The hull being convex, the steps of one layer come in order.
    for _lost, more, layer, at in sorted(steps):
        if taken[layer] == at - 1 and used + more <= room:
            taken[layer], used = at, used + more
    return {layer: hulls[layer][at][2] for layer, at in taken.items()}
