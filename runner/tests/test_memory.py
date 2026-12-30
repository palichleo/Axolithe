import unittest

from runner.memory import smaller


class ShareTests(unittest.TestCase):
    def test_the_share_of_the_model_shrinks_to_none(self):
        found, share = [], 3.5
        while share > 0:
            share = smaller(share)
            found.append(share)
        self.assertEqual(found, [1.75, 0.875, 0.0])


if __name__ == '__main__':
    unittest.main()
