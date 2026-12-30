"""The factory when something fails: a disk that fills, RAM that is refused, an engine that changed, a thing that is missing."""

import errno
import json
import os
import queue
import tempfile
import threading
import unittest
from types import SimpleNamespace
from unittest import mock

try:
    import torch
except ImportError:
    torch = None

FULL = OSError(errno.ENOSPC, 'No space left on device')


def within(work, seconds=10):
    """What this gives, or what it raises; a failure when it never ends."""
    found = queue.Queue()

    def run():
        try:
            found.put((work(), None))
        except BaseException as error:  # noqa: BLE001 - raised again below
            found.put((None, error))

    with mock.patch.object(threading, 'excepthook'):
        threading.Thread(target=run, daemon=True).start()
        try:
            made, error = found.get(timeout=seconds)
        except queue.Empty:
            raise AssertionError('it waits for ever') from None
    if error:
        raise error
    return made


@unittest.skipIf(torch is None, 'torch is required')
class FactoryFailuresTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = os.path.join(folder.name, 'file')

    def test_no_one_waits_for_threads_that_could_not_begin(self):
        from runner.factory import disk

        with open(self.path, 'wb') as out:
            out.write(bytes(range(16)))
        place, empty = torch.zeros(16, dtype=torch.uint8), torch.empty

        def read():
            with disk.Reader(2, 4096) as reader:
                reader.order([(disk.Leaf(self.path, 0, 16, 'U8', (16,)), place)]).wait()

        def refused(*sizes, pin_memory=False, **named):
            if pin_memory:
                raise RuntimeError('CUDA error: out of memory')
            return empty(*sizes, **named)

        # The system locks no more RAM: the bytes go through ordinary RAM.
        with mock.patch.object(torch.cuda, 'is_available', return_value=True), mock.patch.object(torch, 'empty', refused):
            within(read)
        self.assertEqual(place.tolist(), list(range(16)))
        # There is none at all: it is said.
        with mock.patch.object(disk, 'locked', side_effect=MemoryError('none')):
            self.assertRaises(MemoryError, within, read)

    def test_what_could_not_be_noted_is_not_taken_for_heard(self):
        from runner.factory import heard

        def hear(things):
            with heard.Writer(heard.Heard(self.path)) as writer:
                for rank in range(things):
                    writer.put(f'squares.{rank}', torch.zeros(1, 8))
                writer.say({'whole': True})

        with mock.patch.object(heard.Writer, '_note', side_effect=FULL):
            for things in (0, 8):
                self.assertRaises(OSError, within, lambda things=things: hear(things))
        self.assertFalse(heard.Heard(self.path).whole())

    def test_a_version_is_not_made_without_what_its_matrices_heard(self):
        from runner.factory import assembly, heard

        plan = self.path + '.json'
        with open(plan, 'w', encoding='utf-8') as out:
            json.dump({'types': {'a.weight': 'q4_K'}, 'heard': self.path, 'cleaned': [1.0, 0.3]}, out)
        # It is not there; it was begun, and is not whole; it was whole, and was cut since.
        self.assertRaises(ValueError, assembly.Plan, plan)
        file = heard.Heard(self.path)
        with heard.Writer(file) as writer:
            writer.put('squares.a', torch.ones(1, 3000))
        self.assertRaises(ValueError, assembly.Plan, plan)
        with heard.Writer(file) as writer:
            writer.say({'whole': True})
        self.assertTrue(assembly.Plan(plan).heard.whole())
        os.truncate(self.path, 100)
        self.assertRaises(ValueError, assembly.Plan, plan)

    def test_a_disk_keeps_the_room_that_is_spared(self):
        from runner.factory import heard, room
        from runner.factory.output import Output

        head, piece = b'head' * 700, torch.randint(0, 256, (9000,), dtype=torch.uint8)
        left = lambda free: mock.patch.object(room.shutil, 'disk_usage', return_value=SimpleNamespace(free=free))  # noqa: E731
        output = Output(self.path, head, len(head) + 2 * len(piece), 'work', spared=1000)
        with left(1 << 30):
            output.begin(len(head), 5000)
            output.put(len(head), piece)
        # Another program took the rest: it stops there, and says why; what is written is gone on with.
        with left(len(piece) + 999), self.assertRaises(OSError) as raised:
            output.put(len(head) + len(piece), piece)
        output.close()
        self.assertEqual(room.lacked(raised.exception), 'disk')
        self.assertGreater(Output(self.path, head, output.size, 'work', spared=0).noted, len(head))
        file = heard.Heard(self.path + '.heard')
        with left(5000), self.assertRaises(OSError), heard.Writer(file, spared=1000) as writer:
            writer.put('squares.a', torch.zeros(1, 3000))

    def test_what_ran_out_is_told(self):
        from runner.factory import room

        out_of_disk = [FULL, OSError(None, 'full', None, 112)] if os.name == 'nt' else [FULL]
        locked = RuntimeError('CUDA error: out of memory')
        ran_out = [(one, 'disk') for one in out_of_disk]
        ran_out += [(one, 'memory') for one in (MemoryError(), torch.OutOfMemoryError('taken'), OSError(errno.ENOMEM, 'none'), locked)]
        for error, what in [*ran_out, (ValueError('no'), None), (FileNotFoundError(), None)]:
            said = []
            with self.assertRaises(type(error)), room.telling(lambda *told, said=said: said.append(told)):
                raise error
            self.assertEqual(said, [('short', what)] if what else [])

    def test_two_cards_do_without_segments_that_grow(self):
        from runner.factory import room

        for count, wanted in ((0, []), (1, []), (2, [mock.call('expandable_segments:False')])):
            with mock.patch.object(torch.cuda, 'device_count', lambda count=count: count):
                with mock.patch.object(torch._C, '_accelerator_setAllocatorSettings') as asked:
                    self.assertEqual(room.cards(), [torch.device('cuda', rank) for rank in range(count)])
            self.assertEqual(asked.mock_calls, wanted)

    def test_a_whole_file_is_said_before_it_answers(self):
        from runner.factory import assembly

        def fails(what):
            def asked(*_):
                said.append(what)
                raise ValueError('no answer')

            return asked

        for judged, engine, wanted in (
            ({}, None, ['made']),
            ({'texts': []}, None, ['made', 'compared', 'asked', 'uncounted']),
            # (That it cannot learn takes nothing from it: it still answers beside its original.)
            ({'texts': []}, 'here', ['made', 'compared', 'taught', 'unlearnt', 'asked', 'uncounted']),
        ):
            said, plan = [], SimpleNamespace(judged=judged, engine=engine, heard=None)
            taught = mock.patch.object(assembly.tuning, 'tuned', fails('taught'))
            with mock.patch.object(assembly, '_assembled', return_value={}), mock.patch.object(assembly.comparing, 'beside', fails('asked')), taught:
                assembly.written(((), (), b''), self.path, plan, [], lambda what, _: said.append(what))
            self.assertEqual(said, wanted)

    def test_an_engine_whose_tensors_changed_is_refused_before_anything_is_opened(self):
        import ctypes

        from runner.factory import engine

        made = []

        def tensor(**given):
            one = engine.Tensor(**given)
            made.append(one)
            return ctypes.pointer(one)

        def sides(*numbers):
            return (ctypes.c_int64 * 4)(*numbers)

        def named(one, name):
            one.contents.name = name

        def base(**changed):
            library = {
                'ggml_tensor_overhead': lambda: ctypes.sizeof(engine.Tensor) + ctypes.sizeof(engine.Object),
                'ggml_init': lambda _: 1,
                'ggml_free': lambda _: None,
                'ggml_new_tensor_2d': lambda _, kind, columns, rows: tensor(type=kind, ne=sides(columns, rows, 1, 1)),
                'ggml_set_name': named,
                'ggml_view_1d': lambda _, one, columns, at: tensor(ne=sides(columns, 1, 1, 1), view_src=one, view_offs=at),
                'ggml_mul_mat': lambda _, one, other: tensor(op=29, src=(ctypes.POINTER(engine.Tensor) * 10)(one, other)),
            }
            known = engine.Engine.__new__(engine.Engine)
            known.base, known.product = SimpleNamespace(**(library | changed)), 29
            return known

        base()._check_tensors()
        larger = ctypes.sizeof(engine.Tensor) + ctypes.sizeof(engine.Object) + 8
        # Larger; as large, but its sides are elsewhere; what it is made of is.
        for changed in (
            {'ggml_tensor_overhead': lambda: larger},
            {'ggml_new_tensor_2d': lambda _, kind, columns, rows: tensor(type=kind, ne=sides(1, 1, columns, rows))},
            {'ggml_mul_mat': lambda _, one, other: tensor(op=29, src=(ctypes.POINTER(engine.Tensor) * 10)(None, one, other))},
        ):
            self.assertRaises(engine.Unknown, base(**changed)._check_tensors)


    def test_only_an_engine_made_without_the_cards_is_refused_for_good(self):
        from pathlib import Path

        from runner.factory import engine

        def found(*names, folder):
            known = engine.Engine.__new__(engine.Engine)
            known.folder, known.words = Path(folder), []
            known.ggml = SimpleNamespace(ggml_backend_dev_count=lambda: len(names), ggml_backend_dev_get=lambda rank: names[rank])
            known.base = SimpleNamespace(ggml_backend_dev_name=lambda name: name)
            return known._check_cards

        folder = os.path.dirname(self.path)
        found(b'CPU', b'CUDA0', folder=folder)()
        with self.assertRaises(engine.Unknown) as raised:
            found(b'CPU', b'Vulkan0', folder=folder)()
        self.assertEqual(str(raised.exception), engine.NO_CARD)
        # It has that part, and it could not be opened this time: that is an error like another.
        Path(folder, 'ggml-cuda.dll').touch()
        self.assertRaises(ValueError, found(b'CPU', folder=folder))


if __name__ == '__main__':
    unittest.main()
