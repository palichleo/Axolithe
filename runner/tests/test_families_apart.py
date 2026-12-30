"""No family of the engine leans on the code of another: any model can be taken out of it.

Read from the manifests (runner/families) and the imports, with no model named here. A family's group is its
pipeline (`module` of its manifest, else its own name). A module is a group's own when it is named after one of its
families or its pipeline (`<name>`, `<name>_…`), or when only modules of that group import it. A module of nobody
never imports one that is a group's own; a group imports another's only when a manifest of its says so (`codeFrom`).
"""

import ast
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

RUNNER = Path(__file__).parents[1]
# The tests go with what they try; llama.cpp's converter is a copy of its own.
LEFT_OUT = ('tests', 'llama_cpp', '__pycache__')

# Imports every module of each copy of the engine given, and reads its families.
ALONE = """
import importlib, pathlib, sys

for root in sys.argv[1:]:
    for name in [name for name in sys.modules if name.split('.')[0] == 'runner']:
        del sys.modules[name]
    sys.path.insert(0, root)
    importlib.invalidate_caches()
    for path in sorted(pathlib.Path(root, 'runner').rglob('*.py')):
        parts = path.relative_to(root).with_suffix('').parts
        if 'llama_cpp' not in parts and parts[-1] != '__main__':
            importlib.import_module('.'.join(parts).removesuffix('.__init__'))
    from runner import registry
    for name in registry.families():
        assert callable(registry.pipeline(name).generate), name
    assert pathlib.Path(registry.__file__).is_relative_to(root), registry.__file__
    sys.path.remove(root)
"""


def manifests():
    return {path.stem: json.loads(path.read_text(encoding='utf-8')) for path in sorted(RUNNER.glob('families/*.json'))}


def groups():
    """({name of a family or of a pipeline: its group}, {group: the groups whose code it may use, its own too})."""
    named, uses = {}, {}
    for family, manifest in manifests().items():
        group = named[family] = manifest.get('module', family)
        named[group] = group
    for family, manifest in manifests().items():
        uses.setdefault(named[family], {named[family]})
        if 'codeFrom' in manifest:
            uses[named[family]].add(named[manifest['codeFrom']])
    for _ in uses:
        for group, used in uses.items():
            uses[group] = used.union(*(uses[other] for other in used))
    return named, uses


def modules():
    """{dotted name: file} of the engine."""
    found = {}
    for path in sorted(RUNNER.rglob('*.py')):
        parts = path.relative_to(RUNNER.parent).with_suffix('').parts
        if not set(parts) & set(LEFT_OUT):
            found['.'.join(parts).removesuffix('.__init__')] = path
    return found


def imports(name, path, known):
    """The modules of the engine that this one imports, wherever in it."""
    package = name.split('.') if path.name == '__init__.py' else name.split('.')[:-1]
    found = set()
    for node in ast.walk(ast.parse(path.read_text(encoding='utf-8'))):
        if isinstance(node, ast.Import):
            found.update(alias.name for alias in node.names)
        elif isinstance(node, ast.ImportFrom):
            above = package[: len(package) - node.level + 1] if node.level else []
            base = '.'.join([*above, *([node.module] if node.module else [])])
            found.update(f'{base}.{alias.name}' if f'{base}.{alias.name}' in known else base for alias in node.names)
    return found & set(known) - {name}


def owners(graph, named):
    """{module: the group whose own it is}; a module of nobody is not in it."""
    owned = {}
    for module in graph:
        after = [n for n in named for part in module.split('.')[1:] if part == n or part.startswith(n + '_')]
        if after:
            owned[module] = named[max(after, key=len)]
    importers = {module: [other for other, found in graph.items() if module in found] for module in graph}
    grown = True
    while grown:
        grown = False
        for module, found in importers.items():
            of = {owned.get(other) for other in found}
            if module not in owned and len(of) == 1 and None not in of:
                owned[module] = of.pop()
                grown = True
    return owned


def engine_read():
    named, uses = groups()
    known = modules()
    graph = {name: imports(name, path, known) for name, path in known.items()}
    return uses, known, graph, owners(graph, named)


class FamiliesApartTests(unittest.TestCase):
    def test_no_module_of_nobody_and_no_other_family_imports_the_own_code_of_a_family(self):
        uses, _known, graph, owned = engine_read()
        leaning = [
            f'{module} imports {other}, the own code of {owned[other]}'
            for module, found in sorted(graph.items())
            for other in sorted(found)
            if other in owned and owned[other] not in uses.get(owned.get(module), ())
        ]
        self.assertEqual(leaning, [])
        # Every family was seen with its pipeline: an engine read wrong would have nothing to say.
        self.assertEqual({owned.get('runner.pipelines.' + group) for group in uses}, set(uses))

    def test_with_the_manifests_and_the_modules_of_any_family_gone_all_the_rest_imports_and_reads(self):
        uses, known, _graph, owned = engine_read()
        with tempfile.TemporaryDirectory() as folder:
            copies = []
            for group in uses:
                # With those that use its code.
                gone = {other for other, used in uses.items() if group in used}
                root = Path(folder, group)
                shutil.copytree(RUNNER, root / 'runner', ignore=shutil.ignore_patterns('tests', '__pycache__'))
                for family, manifest in manifests().items():
                    if manifest.get('module', family) in gone:
                        (root / 'runner' / 'families' / f'{family}.json').unlink()
                for module, path in known.items():
                    if owned.get(module) in gone:
                        (root / path.relative_to(RUNNER.parent)).unlink()
                copies.append(str(root))
            environment = dict(os.environ, CUDA_VISIBLE_DEVICES='-1', HF_HUB_OFFLINE='1', PYTHONDONTWRITEBYTECODE='1')
            run = subprocess.run(
                [sys.executable, '-s', '-c', ALONE, *copies],
                cwd=folder,
                env=environment,
                capture_output=True,
                text=True,
                timeout=600,
            )
        self.assertEqual(run.returncode, 0, run.stderr[-3000:])

    def test_without_the_scene_of_the_mock_up_it_is_said_as_impossible_here(self):
        from runner import engine
        from runner.said import said

        with patch.dict(sys.modules, {'runner.scene': None}):
            with self.assertRaises(ValueError) as refused:
                engine.make_scene({}, {})
        self.assertEqual(said(refused.exception, 'make_scene', {}), 'La maquette 3D n’est pas disponible ici.')


if __name__ == '__main__':
    unittest.main()
