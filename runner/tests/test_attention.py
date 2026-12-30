import unittest

import torch

from runner.models import attention

CUDA = torch.cuda.is_available()


def relative(got, expected):
    return ((got.float() - expected.float()).norm() / expected.float().norm()).item()


@unittest.skipUnless(CUDA, 'the faster kernels run on the GPU')
class LongAttentionTests(unittest.TestCase):
    def test_a_long_attention_runs_through_the_faster_kernel_with_the_same_scores(self):
        torch.manual_seed(0)
        value = lambda tokens: torch.randn(1, tokens, 4, 64, device='cuda', dtype=torch.bfloat16)  # noqa: E731
        plain = lambda q, k, v, mask=None: torch.nn.functional.scaled_dot_product_attention(  # noqa: E731
            q.transpose(1, 2), k.transpose(1, 2), v.transpose(1, 2), attn_mask=mask
        ).transpose(1, 2)
        for queries, keys in ((1200, 1200), (1200, 40), (40, 1200), (40, 40)):
            with self.subTest(queries=queries, keys=keys), torch.no_grad():
                q, k, v = value(queries), value(keys), value(keys)
                got = attention._attention(q, k, v)
                self.assertEqual(got.shape, q.shape)
                self.assertLess(relative(got, plain(q, k, v)), 5e-3)
        # A mask the faster kernel does not take: the call goes to one that does.
        with torch.no_grad():
            q, k, v = value(1200), value(40), value(40)
            mask = torch.zeros(1, 1, 1, 40, device='cuda', dtype=torch.bfloat16)
            mask[..., 30:] = -10000.0
            self.assertLess(relative(attention._attention(q, k, v, mask), plain(q, k, v, mask)), 5e-3)
            original, attention.HUGE = attention.HUGE, 1000
            try:
                self.assertLess(relative(attention._attention(q, k, v), plain(q, k, v)), 5e-3)
            finally:
                attention.HUGE = original

    def test_an_attention_that_lacks_memory_is_computed_a_piece_of_its_queries_at_a_time(self):
        torch.manual_seed(0)
        value = lambda tokens: torch.randn(1, tokens, 4, 64, device='cuda', dtype=torch.bfloat16)  # noqa: E731
        original = attention.PIECE, attention._whole_attention
        try:
            attention.PIECE = 256
            for queries, keys in ((2000, 2000), (2000, 300), (700, 2000)):
                with self.subTest(queries=queries, keys=keys), torch.no_grad():
                    q, k, v = value(queries), value(keys), value(keys)
                    expected = original[1](q, k, v)
                    got = attention._attention_in_pieces(q.clone(), k, v)
                    self.assertEqual(got.shape, expected.shape)
                    self.assertLess(relative(got, expected), 5e-3)
            # The whole call lacks memory: the pieces answer, and a call with a mask is the caller's error.
            calls = []

            def lacking(q, k, v, mask=None):
                calls.append(q.shape[1])
                raise torch.OutOfMemoryError('too large')

            attention._whole_attention = lacking
            with torch.no_grad():
                q, k, v = value(2000), value(2000), value(2000)
                expected = original[1](q, k, v)
                self.assertLess(relative(attention._attention(q.clone(), k, v), expected), 5e-3)
                mask = torch.zeros(1, 1, 1, 2000, device='cuda', dtype=torch.bfloat16)
                self.assertLess(relative(attention._attention(q, k, v, mask), expected), 5e-3)
            self.assertEqual(calls, [2000, 2000])
        finally:
            attention.PIECE, attention._whole_attention = original


class AttentionFallbackTests(unittest.TestCase):
    def test_masked_pieces_use_their_own_rows_of_the_mask(self):
        from unittest.mock import patch

        query = torch.randn(1, 6, 2, 4)
        key = torch.randn(1, 4, 2, 4)
        mask = torch.arange(4)[None, :] <= torch.arange(6)[:, None]
        expected = attention._whole_attention(query, key, key, mask)
        with (
            patch.object(attention, 'PIECE', 2),
            patch.object(attention, '_whole_attention', side_effect=torch.OutOfMemoryError()),
        ):
            torch.testing.assert_close(attention._attention(query, key, key, mask), expected)

    def test_a_driver_shortage_retries_without_changing_shared_queries(self):
        from unittest.mock import patch

        rng = torch.Generator().manual_seed(7)
        query = torch.randn(1, 8, 2, 4, generator=rng)
        key = torch.randn(1, 3, 2, 4, generator=rng)
        image = torch.randn(1, 5, 2, 4, generator=rng)
        original = query.clone()
        expected = attention._whole_attention(query, key, key)
        expected_image = attention._whole_attention(query, image, image)
        shortage = RuntimeError('Failed to create GPU mapping')
        with patch.object(attention, 'PIECE', 2):
            with patch.object(attention, '_whole_attention', side_effect=shortage):
                torch.testing.assert_close(attention._attention(query, key, key), expected)
                torch.testing.assert_close(query, original)
            torch.testing.assert_close(attention._attention(query, image, image), expected_image)
        with patch.object(attention, '_whole_attention', side_effect=RuntimeError('unexpected kernel failure')):
            with self.assertRaisesRegex(RuntimeError, 'unexpected kernel failure'):
                attention._attention(query, key, key)


if __name__ == '__main__':
    unittest.main()
