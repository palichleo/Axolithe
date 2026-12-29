"""What the application is told while a work goes on: lines of JSON on the output, ten a second at most, each with all that
happened since the one before."""

import json
import threading
import time

EVERY = 0.1
# What does not wait: this program may fall just after.
AT_ONCE = ('made',)


class Saying:
    """`say(what, one)`: one more of these is done. A context manager: what was not told yet is, at the end."""

    def __init__(self, tell=print):
        self._tell, self._waiting, self._last, self._state = tell, {}, 0.0, threading.Lock()

    def __call__(self, what, one):
        with self._state:
            self._waiting.setdefault(what, []).append(one)
            if what in AT_ONCE or time.monotonic() - self._last >= EVERY:
                self._flush()

    def _flush(self):
        if self._waiting:
            self._tell(json.dumps(self._waiting), flush=True)
        self._waiting, self._last = {}, time.monotonic()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        with self._state:
            self._flush()
