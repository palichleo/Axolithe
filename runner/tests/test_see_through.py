"""A see-through image: enlarged, it stays see-through; read by a model, it lies on white, as a page shows it. An
opaque one is read bit for bit as before."""

import tempfile
import unittest
from pathlib import Path

import numpy as np
from PIL import Image

from runner import media, see_through


def logo(side=32):
    """A red disc on nothing: the colour hidden under what is see-through is black, as in most logos."""
    rows, columns = np.mgrid[:side, :side]
    disc = (rows - side / 2) ** 2 + (columns - side / 2) ** 2 < (side / 3) ** 2
    pixels = np.zeros((side, side, 4), dtype=np.uint8)
    pixels[disc] = (220, 30, 30, 255)
    return Image.fromarray(pixels), disc


class SeeThroughTests(unittest.TestCase):
    def test_a_model_reads_it_on_white(self):
        image, disc = logo()
        read = np.asarray(see_through.shown(image))
        self.assertTrue((read[~disc] == 255).all())
        self.assertTrue((read[disc] == (220, 30, 30)).all())

    def test_an_opaque_image_is_read_as_before(self):
        pixels = np.random.default_rng(3).integers(0, 256, (20, 30, 4), dtype=np.uint8)
        pixels[..., 3] = 255
        for image in (Image.fromarray(pixels), Image.fromarray(pixels[..., :3]), Image.fromarray(pixels[..., 0])):
            expected = np.asarray(image.convert('RGB'))
            self.assertTrue((np.asarray(see_through.shown(image)) == expected).all())
            colours, alpha = see_through.apart(image)
            self.assertIsNone(alpha)
            self.assertTrue((np.asarray(colours) == expected).all())

    def test_what_is_hidden_takes_the_colour_beside_it(self):
        image, _disc = logo()
        colours, alpha = see_through.apart(image)
        self.assertTrue((np.abs(np.asarray(colours).astype(int) - (220, 30, 30)) <= 1).all())
        self.assertEqual(alpha.getextrema(), (0, 255))
        # Nothing visible at all: it stays what it is.
        nothing = Image.new('RGBA', (4, 4), (0, 0, 0, 0))
        self.assertEqual(see_through.apart(nothing)[1].getextrema(), (0, 0))

    def test_what_was_kept_of_it_before_is_not_taken_again(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'one.png'
            logo()[0].save(path)
            self.assertEqual(media.turned(path), ['on white'])
            Image.new('RGB', (4, 4)).save(path)
            self.assertEqual(media.turned(path), [])


if __name__ == '__main__':
    unittest.main()
