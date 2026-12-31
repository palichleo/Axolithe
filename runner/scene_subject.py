"""What stands out in the relief of an image: its subject (a person, an animal, a thing), or nothing.

    subject(disparity) -> mask [H, W] of booleans, or None

Asked once, by runner/scene.py: the camera of the Studio (what the hand takes, the outline, the preview) and the guide of the
video all read that one answer. No model and no name of a thing: the relief alone, on a small grid.

1. The grounds are found: seen by a camera, a flat ground has a disparity that grows in a straight line towards the bottom of
   the image. What lies on it is no subject; what stands on it is.
2. At each depth, what is nearer than it falls into pieces, each in one part. The one piece kept is the one that scores best:
   its edges jump in depth, it holds no other jump inside, it is of a size that counts, nearer than the rest, towards the middle,
   and it neither runs along the sides of the image nor crosses it from one to the other, as a scenery does.
3. Under LEAST, nothing stands out (a landscape): no subject.
4. Its edge, blocky on the grid, is drawn again on the relief itself.
"""

# The long side of the grid the search works on.
GRID = 160
# The sky: a disparity under this part of the nearest.
SKY = 0.02
# The score a subject needs. On the images it was set on, scenery reached 0.26 and the least clear subject 0.28.
LEAST = 0.265
# A jump in depth (of the logarithm of the disparity): 0.25 is something a quarter nearer than what is behind it.
JUMP = 0.25
# How many cells on the outside of an edge is looked at: the depth model blurs its edges a little.
OUTSIDE = 3
# The part of the image a ground covers at least, and how many are looked for (a quay above the water).
GROUND = 0.06
GROUNDS = 3
# The part of the image a subject covers, at least and at most; under ENOUGH its size counts against it.
SMALLEST, LARGEST, ENOUGH = 0.015, 0.8, 0.1
# The cells taken off all around, in turn, to part two things that a thread joins.
THREADS = (0, 2, 5)
SIDES = ((0, 1), (0, -1), (1, 0), (-1, 0))


def _beside(a, down, right, beyond):
    """Each cell's neighbour that far down and right; `beyond` outside of the image."""
    import numpy as np

    height, width = a.shape
    out = np.full_like(a, beyond)
    out[max(0, -down) : height - max(0, down), max(0, -right) : width - max(0, right)] = a[
        max(0, down) : height - max(0, -down), max(0, right) : width - max(0, -right)
    ]
    return out


def _shrunk(mask):
    out = mask.copy()
    for side in SIDES:
        out &= _beside(mask, *side, True)
    return out


def _grown(mask):
    out = mask.copy()
    for side in SIDES:
        out |= _beside(mask, *side, False)
    return out


def _repeated(change, mask, times):
    for _ in range(times):
        mask = change(mask)
    return mask


def _pieces(mask):
    """A number for each piece in one part (0 outside)."""
    import numpy as np

    cells = np.where(mask, np.arange(mask.size).reshape(mask.shape) + 1, 0)
    first = list(range(mask.size + 1))

    def root(at):
        while first[at] != at:
            first[at] = first[first[at]]
            at = first[at]
        return at

    for a, b in ((cells[:, :-1], cells[:, 1:]), (cells[:-1], cells[1:])):
        both = (a > 0) & (b > 0)
        for one, other in zip(a[both].tolist(), b[both].tolist()):
            one, other = root(one), root(other)
            first[max(one, other)] = min(one, other)
    return np.array([root(at) for at in range(mask.size + 1)])[cells]


def _ground(d, top, seen):
    """The flat ground most of the cells `seen` lie on: (its disparity everywhere, the part of the image it covers), or None."""
    import numpy as np

    height, width = d.shape
    soft = d
    for _ in range(2):
        p = np.pad(soft, 1, 'edge')
        soft = (p[:-2, 1:-1] + p[2:, 1:-1] + p[1:-1, :-2] + p[1:-1, 2:] + p[1:-1, 1:-1]) / 5
    n = 3
    p = np.pad(soft, n, 'edge')
    down = (p[2 * n :, n:-n] - p[: -2 * n, n:-n]) / (2 * n) * height
    right = (p[n:-n, 2 * n :] - p[n:-n, : -2 * n]) / (2 * n) * width
    seen = seen.copy()
    seen[:n] = seen[-n:] = False
    y, x = np.nonzero(seen)
    at = np.stack([x / width, y / height, np.ones(len(x))], 1)
    d, down, right = soft[seen], down[seen], right[seen]
    room = 0.05 * np.maximum(d, 0.1 * top)
    # Each cell that slopes as a ground does proposes the plane it lies on; the one most cells agree with is kept. Nothing passes
    # under a ground: what would counts against it.
    slopes = np.flatnonzero((at[:, 1] > 0.4) & (down >= 0.25 * top) & (np.abs(right) <= down))
    best, on = GROUND * height * width, None
    for i in slopes[:: max(1, len(slopes) // 400)]:
        plane = d[i] + right[i] * (at[:, 0] - at[i, 0]) + down[i] * (at[:, 1] - at[i, 1])
        agree = (np.abs(d - plane) < room) & (np.hypot(down - down[i], right - right[i]) < 0.5 * down[i])
        votes = agree.sum() - ((d < plane - 2 * room) & (plane > 0)).sum()
        if votes > best:
            best, on = votes, agree
    if on is None:
        return None
    for _ in range(3):
        fit = np.linalg.lstsq(at[on], d[on], rcond=None)[0]
        on = (np.abs(d - at @ fit) < room) & (np.abs(down - fit[1]) < 0.5 * abs(fit[1]))
        if on.sum() < 3:
            return None
    y, x = np.mgrid[:height, :width]
    return fit[0] * x / width + fit[1] * y / height + fit[2]


def _grounds(d, top, sky):
    import numpy as np

    found = np.zeros_like(sky)
    for turn in range(GROUNDS):
        plane = _ground(d, top, ~sky & ~found)
        if plane is None:
            break
        # (Nothing is under the first ground but the noise of the relief; the others are only where they lie.)
        found |= d < 1.12 * plane if not turn else np.abs(d - plane) < 0.08 * np.maximum(plane, 0.1 * top)
    return found


def _score(mask, depth, ground):
    """How much this piece is a subject, from 0 to 1."""
    import numpy as np

    height, width = mask.shape
    jumps = edge = 0.0
    for down, right in SIDES:
        inner = np.fmax(_beside(depth, -down, -right, np.nan), depth)
        outer = _beside(depth, down * OUTSIDE, right * OUTSIDE, np.nan)
        here = mask & ~_beside(mask, down, right, True) & np.isfinite(outer)
        if down == 1:
            here &= ~_beside(ground, 1, 0, False)  # its feet: it touches the ground, nothing jumps
        edge += here.sum()
        jumps += np.clip((inner - outer)[here] / JUMP, 0, 1).sum()
    if edge < 8:
        return 0.0
    inside = _shrunk(mask)
    cuts = sum(
        ((np.abs(np.diff(depth, axis=axis)) > JUMP / 2) & np.delete(inside, 0, axis) & np.delete(inside, -1, axis)).sum()
        for axis in (0, 1)
    )
    frame = mask[:, 0].sum() + mask[:, -1].sum() + mask[0].sum()
    y, x = np.nonzero(mask)
    rows = mask.mean(1)
    across = (rows > 0.95).sum() / (rows > 0).sum()
    nearer = np.median(depth[mask]) - np.median(depth[~mask])
    return float(
        (jumps / edge) ** 1.5
        * (1 / (1 + cuts / edge))
        * min(1, mask.mean() / ENOUGH) ** 0.5
        * (0.6 + 0.4 * np.clip(nearer / (2 * JUMP), 0, 1))
        * (1 - np.hypot(x.mean() / width - 0.5, y.mean() / height - 0.5))
        * (edge / (edge + frame / 2))
        * (1 - max(0.0, across - 0.4) / 0.6)
    )


def _sum(a, r):
    """The sum over a square of side 2r + 1 around each pixel."""
    import numpy as np

    for axis in (0, 1):
        pad = [(0, 0), (0, 0)]
        pad[axis] = (r + 1, r)
        c = np.cumsum(np.pad(a, pad), axis=axis)
        n = c.shape[axis]
        a = np.take(c, range(2 * r + 1, n), axis) - np.take(c, range(0, n - 2 * r - 1), axis)
    return a


def _redrawn(mask, step, depth):
    """The mask of the grid on the relief itself: near its edge, a pixel goes with the side whose depth it has."""
    import numpy as np

    height, width = depth.shape
    big = np.repeat(np.repeat(mask, step, 0), step, 1)
    big = np.pad(big, ((0, height - big.shape[0]), (0, width - big.shape[1])), 'edge')
    r = step + 1
    inside = _sum(big.astype(float), r)
    all_ = _sum(np.ones(depth.shape), r)
    sure = _sum(big.astype(float), 2 * r)
    near = (inside > 0) & (inside < all_)
    within = _sum(depth * big, 2 * r) / np.maximum(sure, 1e-9)
    without = _sum(depth * ~big, 2 * r) / np.maximum(_sum((~big).astype(float), 2 * r), 1e-9)
    # (Where both sides are at the same depth, its feet, the grid decides.)
    apart = within - without > JUMP / 2
    drawn = np.where(near & apart, depth > (within + without) / 2, big)
    # (Each pixel as most of its neighbours are: no stairs.)
    r = max(1, step // 2)
    return _sum(drawn.astype(float), r) > _sum(np.ones(depth.shape), r) / 2


def subject(d):
    """Where the subject of an image is in its disparity [H, W] (large = near, 0 = nothing there): a mask, or None."""
    import numpy as np

    height, width = d.shape
    step = max(1, round(max(height, width) / GRID))
    rows, columns = height // step, width // step
    small = d[: rows * step, : columns * step].reshape(rows, step, columns, step).transpose(0, 2, 1, 3)
    small = np.median(small.reshape(rows, columns, -1), axis=2)
    top = np.percentile(small, 99)
    if not top > 0 or min(rows, columns) < 4 * OUTSIDE:
        return None
    sky = small < SKY * top
    ground = _grounds(small, top, sky)
    depth = np.log(np.maximum(small, SKY * top))
    best, found = LEAST, None
    for level in np.linspace(depth.min() + 0.05, np.percentile(depth, 97), 30):
        nearer = (depth > level) & ~ground & ~sky
        # (First as it is: a bicycle is all threads.)
        for cut in THREADS:
            pieces = _pieces(_repeated(_shrunk, nearer, cut))
            for piece in np.unique(pieces[pieces > 0]):
                mask = _repeated(_grown, pieces == piece, cut and cut + 1) & nearer
                if not SMALLEST < mask.mean() < LARGEST:
                    continue
                score = _score(mask, depth, ground)
                if score > best:
                    best, found = score, mask
    return None if found is None else _redrawn(found, step, np.log(np.maximum(d, SKY * top)))
