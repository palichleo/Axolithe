"""What the engine computes to read a piece, as it says it itself, operation by operation; which of them the scales of the matrices have a
hand in; and where that can be cut in pieces that go one after the other."""

from runner.factory.engine import weight_name

# Those that compute nothing: another way to look at the same numbers.
VIEWS = ('VIEW', 'RESHAPE', 'PERMUTE', 'TRANSPOSE', 'NONE')
# Those that go through a matrix.
PRODUCT, ROUTED = 'MUL_MAT', 'MUL_MAT_ID'
# The bytes of a number, for the types of ggml that are plain numbers: F32, F16, I8, I16, I32, I64, F64, BF16.
BYTES = {0: 4, 1: 2, 24: 1, 25: 2, 26: 4, 27: 8, 28: 8, 30: 2}
# What the engine puts in the name of a copy it makes on another card (`weight_name`).
COPIED = b'#'


class Seen:
    """A tensor of the calculation. `key`: which one; `root`: the one whose memory it lies in, itself or another it is a view of, `offset`
    numbers after its start; `shape` and `steps`: its sides, the other way round, and how far apart its numbers are along each; `copied`: of
    what a layer reads from another card, the name of what the engine copied from there."""

    __slots__ = ('key', 'name', 'what', 'settings', 'shape', 'steps', 'size', 'type', 'root', 'offset', 'here', 'copied')

    def __init__(self, engine, tensor, key):
        self.key, self.name, self.type = key, weight_name(tensor.name), tensor.type
        self.what = engine.what(tensor) if tensor.op else 'NONE'
        self.settings = tuple(tensor.op_params)
        self.shape, self.size = tuple(reversed(tensor.ne)), BYTES.get(tensor.type, tensor.nb[0])
        self.steps = tuple(step // self.size for step in reversed(tensor.nb))
        self.root = address(tensor.view_src) or key
        self.offset = tensor.view_offs // self.size
        own = tensor.view_src.contents if tensor.view_src else tensor
        self.copied = weight_name(own.name) if COPIED in own.name and not own.op else None
        # (Where it lies, for what stays there: the weights.)
        self.here = tensor

    @property
    def whole(self):
        """Is it all of its memory, in order?"""
        return self.root == self.key

    def back_to(self, first):
        """Read where it was found, not where it was copied."""
        self.root, self.offset, self.copied = first.root, first.offset + self.offset, None


class Node(Seen):
    """One operation, and the tensor it gives, on this `card` (None: in the RAM). `sources`: what it reads; `live`: those of them the scales
    have a hand in; `kept`: is it on the way from the scales to the answers?"""

    __slots__ = ('rank', 'sources', 'live', 'kept', 'card')

    def __init__(self, engine, tensor, key, rank, sources):
        super().__init__(engine, tensor, key)
        self.rank, self.sources, self.live, self.kept, self.card = rank, sources, (), False, engine.card(tensor)


def address(pointer):
    import ctypes

    return ctypes.cast(pointer, ctypes.c_void_p).value if pointer else None


class Calculation:
    """All the operations of a reading, in order. `tuned(name)`: may the scales of this matrix move?"""

    def __init__(self, engine):
        self.engine, self.nodes, self._seen = engine, [], {}

    def add(self, tensor):
        """`tensor`: as the engine shows it, before it is computed."""
        import ctypes

        sources = [self._of(one.contents) if one else None for one in tensor.src]
        while sources and sources[-1] is None:
            sources.pop()
        key = ctypes.addressof(tensor)
        node = Node(self.engine, tensor, key, len(self.nodes), sources)
        self.nodes.append(node)
        self._seen[key] = node

    def _of(self, tensor):
        import ctypes

        key = ctypes.addressof(tensor)
        if key not in self._seen:
            self._seen[key] = Seen(self.engine, tensor, key)
        return self._seen[key]

    def seen(self, key):
        return self._seen[key]

    def follow(self, matrices, known):
        """Marks what goes from these matrices to the last operation (`kept`), and gives, in order, those that compute. `known(what)`: can this
        operation be gone through backwards? What it gives is taken as the engine finds it when it cannot: a choice (the experts of a token, the
        places it looks at), or something new."""
        live, named = set(), {}
        computing = [node for node in self.nodes if node.what not in VIEWS]
        for node in self.nodes:
            for source in node.sources:
                if source is not None and source.copied in named and named[source.copied].root in live:
                    source.back_to(named[source.copied])
            named[node.name] = node
            if node.what in VIEWS:
                continue
            node.live = tuple(source is not None and source.root in live for source in node.sources)
            through = node.what in (PRODUCT, ROUTED) and node.sources[0].name in matrices
            if (through or any(node.live) or (not node.whole and node.root in live)) and known(node.what):
                live.add(node.root)
                node.kept = True
            elif node.whole:
                live.discard(node.root)
        needed = {computing[-1].root}
        for node in reversed(computing):
            if node.kept and node.root in needed:
                if node.whole:
                    needed.discard(node.root)
                needed |= {source.root for source, live_ in zip(node.sources, node.live) if live_}
            else:
                node.kept = False
        return [node for node in computing if node.kept]


def cuts(nodes):
    """Where these can be cut in two that only one tensor goes between: [(the rank, among them, of the first operation after, that tensor)]."""
    last = {}
    for place, node in enumerate(nodes):
        for source, live in zip(node.sources, node.live):
            if live:
                last[source.root] = place
        if not node.whole:
            last[node.root] = max(last.get(node.root, 0), place)
    found, open_ = [], {}
    for place, node in enumerate(nodes[:-1]):
        if node.whole:
            open_[node.root] = node
        else:
            open_.setdefault(node.root, None)
        for root in [root for root in open_ if last.get(root, -1) <= place]:
            del open_[root]
        if len(open_) == 1 and (one := next(iter(open_.values()))) is not None:
            found.append((place + 1, one))
    return found
