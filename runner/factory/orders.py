"""What the application asks of a work while it goes on: lines of JSON on its input, as those it is told on the output
(runner.factory.saying). Of each thing, the last word counts."""

import json
import os
import threading


class Orders:
    """`orders(what)`: what was last asked of it; None: nothing was."""

    def __init__(self, source=0):
        self._asked = {}
        # (Read by its number: Python cannot end while a thread waits on `sys.stdin`.)
        threading.Thread(target=self._listen, args=(source,), daemon=True).start()

    def _listen(self, source):
        waiting = b''
        try:
            while some := os.read(source, 4096):
                *lines, waiting = (waiting + some).split(b'\n')
                for line in lines:
                    self._heard(line)
        except OSError:
            # (No one is there to ask anything.)
            return

    def _heard(self, line):
        try:
            said = json.loads(line)
        except ValueError:
            return
        if isinstance(said, dict):
            self._asked |= said

    def __call__(self, what):
        return self._asked.get(what)
