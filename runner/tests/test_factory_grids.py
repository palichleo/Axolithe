"""The types whose weights are written by groups (runner.factory.rounding, `GRIDS`): their bytes read again by gguf-py, on a card."""

import sys
import unittest

from runner.to_gguf import HERE

try:
    import torch
except ImportError:
    torch = None

COLUMNS = 512


def weights():
    """Rows as a model has them, and what no model should have: a row of zeros, a block of zeros, a weight far larger than the others."""
    torch.manual_seed(0)
    rows = torch.randn(24, COLUMNS) * torch.logspace(0, -1, COLUMNS) * 0.02
    rows[3] = 0
    rows[5, 256:] = 0
    rows[7, 8:16] = 0
    rows[9, 40] = 1.5
    return rows


def scales(name, made):
    """That of each small block, as its bytes say it."""
    at, bytes_, step = {'iq2_s': (74, 82, 1 / 8), 'iq3_xxs': (66, 98, 1 / 4), 'iq3_s': (106, 110, 1)}[name]
    made = made.cpu().view(-1, bytes_)
    ranks = made[:, at:]
    ranks = ranks[:, 3::4] >> 4 if name == 'iq3_xxs' else torch.stack([ranks & 15, ranks >> 4], -1).flatten(1)
    return (made[:, :2].contiguous().view(torch.float16).float() * step * (2 * ranks.float() + 1)).view(-1)


@unittest.skipUnless(torch is not None and torch.cuda.is_available(), 'an NVIDIA card is required')
class FactoryGridsTest(unittest.TestCase):
    def setUp(self):
        sys.path.insert(0, str(HERE / 'gguf-py'))
        self.addCleanup(sys.path.remove, str(HERE / 'gguf-py'))
        self.card, self.rows = torch.device('cuda', 0), weights()
        # (Two columns the texts never heard.)
        self.notes = torch.rand(1, COLUMNS) * torch.logspace(0, -2, COLUMNS)
        self.notes[0, 100:102] = 0

    def read(self, name, made):
        from gguf import GGMLQuantizationType, quants

        return torch.from_numpy(quants.dequantize(made.cpu().numpy().reshape(len(self.rows), -1), GGMLQuantizationType[name.upper()]).copy())

    def test_no_other_point_is_closer(self):
        from runner.factory.rounding.plain import round_rows
        from runner.factory.rounding.types import GRIDS, grid, small

        rows = self.rows.to(self.card)
        for name in GRIDS:
            for notes in (None, self.notes):
                there = None if notes is None else notes.to(self.card)
                made, table = round_rows(name, rows, there), grid(name, torch.device('cpu'))
                read = self.read(name, made)
                self.assertTrue(bool(read.isfinite().all()) and not read[3].any() and not read[5, 256:].any())
                heard = torch.ones(1, COLUMNS) if notes is None else notes
                costs = heard * (read - self.rows) ** 2
                # What it says it costs is what the bytes cost.
                told = round_rows(name, rows, there, judged=(there, None))[:, 0].view(len(rows), -1).sum(1).cpu()
                self.assertTrue(torch.allclose(told, costs.double().sum(1), rtol=1e-4, atol=1e-12))
                size, sizes = table.shape[1], self.rows.abs()
                scale = scales(name, made).repeat_interleave(small(name) // size)
                best = torch.stack([(heard.expand_as(sizes).reshape(-1, size) * (sizes.view(-1, size) - scale[:, None] * point) ** 2).sum(1) for point in table])
                own = costs.view(-1, size).sum(1)
                even = name == 'iq3_xxs'
                kept = ~((read < 0) != (self.rows < 0)).view(-1, size).any(1) if even else torch.ones_like(own, dtype=torch.bool)
                self.assertTrue(bool((own <= best.amin(0) * (1 + 1e-3) + 1e-9)[kept].all()), name)
                if even:
                    self.assertFalse(bool(((read < 0).view(-1, 8).sum(1) % 2).any()))

    def test_errors_carried_on(self):
        from runner.factory.rounding import replay
        from runner.factory.rounding.plain import round_rows
        from runner.factory.rounding.types import GRIDS

        # Columns that go together: what one leaves, the next ones can make up for.
        heard = torch.randn(4000, COLUMNS) @ (torch.eye(COLUMNS) + 0.1 * torch.randn(COLUMNS, 64) @ torch.randn(64, COLUMNS))
        together = (heard.T @ heard / 4000).to(self.card)
        follow, left = replay.cleaned(together.clone()[None], 0.1)
        rows, notes = self.rows.to(self.card), together.diagonal()[None].contiguous()
        energy = lambda errors: float(((errors @ together) * errors).sum())  # noqa: E731
        lots = [8] * (len(rows) // 8)
        for name in (*GRIDS, 'q3_k', 'q4_k'):
            made, error = replay.round_replayed(name, rows, follow, left, together=lots)
            read = self.read(name, made).to(self.card)
            self.assertTrue(torch.allclose(read - rows, error, atol=1e-6), name)
            plain = self.read(name, round_rows(name, rows, notes)).to(self.card)
            self.assertLess(energy(error), 0.8 * energy(plain - rows), name)
            # Gone over again, once what follows is rounded too, each slice costs less.
            self.assertLess(energy(error), energy(replay.round_replayed(name, rows, follow, left, together=lots, turns=0)[1]), name)
            # Rows do not depend on one another, but for those that go through products together.
            self.assertTrue(torch.equal(replay.round_replayed(name, rows[8:16], follow, left, together=[8])[1], error[8:16]), name)


if __name__ == '__main__':
    unittest.main()
