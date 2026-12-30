"""Every name a module of the runner uses exists: one that was never imported is only seen when its line runs, sometimes minutes after a creation
began. (LTX 2.5, 30 December 2026: `precision`, in the reading of its text; no video could be made.)"""

import builtins
import dis
import types
import unittest
from pathlib import Path

RUNNER = Path(__file__).parents[1]
# What every module has without saying so.
GIVEN = {*dir(builtins), '__file__', '__name__', '__doc__', '__package__', '__spec__', '__path__', '__module__', '__qualname__', '__annotations__'}


def unknown(path):
    """{name: the first line that uses it}: those a module takes for its own, and that it never makes."""
    made, used = set(GIVEN), {}

    def walk(code):
        for one in dis.get_instructions(code):
            if one.opname in ('STORE_NAME', 'STORE_GLOBAL'):
                made.add(one.argval)
            elif one.opname in ('LOAD_NAME', 'LOAD_GLOBAL', 'LOAD_FROM_DICT_OR_GLOBALS'):
                used.setdefault(one.argval, one.positions.lineno)
            elif one.opname == 'CALL_INTRINSIC_1' and one.argrepr == 'INTRINSIC_IMPORT_STAR':
                raise ImportError(f'{path} : import *')
        for inner in code.co_consts:
            if isinstance(inner, types.CodeType):
                walk(inner)

    walk(compile(path.read_text(encoding='utf-8'), str(path), 'exec'))
    return {name: line for name, line in used.items() if name not in made}


class NamesTest(unittest.TestCase):
    def test_every_name_exists(self):
        # (llama.cpp's converter is kept as its authors write it.)
        own = [path for path in RUNNER.rglob('*.py') if 'llama_cpp' not in path.parts]
        self.assertGreater(len(own), 100)
        found = {str(path.relative_to(RUNNER)): names for path in own if (names := unknown(path))}
        self.assertEqual(found, {})


if __name__ == '__main__':
    unittest.main()
