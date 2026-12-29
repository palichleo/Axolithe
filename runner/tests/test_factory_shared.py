"""The numbers of another library, seen where they lie."""

import gc
import unittest

try:
    import torch
except ImportError:
    torch = None


@unittest.skipIf(torch is None, 'torch is required')
class FactorySharedTest(unittest.TestCase):
    def test_numbers_are_seen_and_written_where_they_lie(self):
        from runner.factory import shared

        own = torch.arange(24, dtype=torch.float32)
        # (Two lines of three rows of two numbers, each row four numbers after the other.)
        seen = shared.lent(own.data_ptr(), [2, 3, 2], [12, 4, 1], 'f32')
        self.assertEqual(seen.tolist(), own.view(2, 3, 4)[..., :2].tolist())
        seen[1, 2].add_(100)
        self.assertEqual(own[20:].tolist(), [120, 121, 22, 23])

    def test_a_view_outlives_the_tensor_it_comes_from(self):
        from runner.factory import shared

        own = torch.arange(64, dtype=torch.float32)
        views = [shared.lent(own.data_ptr(), [1, 8, 8], [64, 8, 1], 'f32').view(-1, 8)[rank % 8] for rank in range(200)]
        gc.collect()
        self.assertEqual(len(shared._loans), 200)
        self.assertTrue(all(view.tolist() == own.view(8, 8)[rank % 8].tolist() for rank, view in enumerate(views)))
        del views
        gc.collect()
        self.assertEqual(shared._loans, {})


if __name__ == '__main__':
    unittest.main()
