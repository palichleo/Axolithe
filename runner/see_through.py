"""An image with a see-through part: how a model reads it, and how it is enlarged while it stays see-through."""


def opacity(image):
    """How opaque each pixel of an image is (a grey PIL image), or None when nothing of it is see-through."""
    if image.mode not in ('RGBA', 'LA', 'PA', 'RGBa', 'La') and 'transparency' not in image.info:
        return None
    alpha = image.convert('RGBA').getchannel('A')
    return None if alpha.getextrema()[0] == 255 else alpha


def shown(image):
    """An image as RGB, for a model to read. What is see-through is laid on white, as a page shows it: left out, the
    colour hidden under it came through, black for most logos."""
    from PIL import Image

    if opacity(image) is None:
        return image.convert('RGB')
    image = image.convert('RGBA')
    return Image.alpha_composite(Image.new('RGBA', image.size, 'white'), image).convert('RGB')


def apart(image):
    """(the colours, how opaque they are or None) of an image to enlarge: each is enlarged by itself, then
    `together` puts them back. The colour hidden under what is see-through is replaced by that of the nearest
    visible pixels: enlarged with its own, black most of the time, a logo came out with a dark edge."""
    from PIL import Image
    import numpy as np

    alpha = opacity(image)
    if alpha is None:
        return image.convert('RGB'), None
    colours = np.array(image.convert('RGBA').convert('RGB'), dtype=np.float32)
    weight = np.asarray(alpha, dtype=np.float32) / 255
    size, filled, missing = image.size, colours.copy(), weight == 0
    layers = [colours[..., channel] * weight for channel in range(3)] + [weight]
    layers = [Image.fromarray(layer) for layer in layers]
    side = 1
    # The mean colour of what is visible around, from close by to the whole image.
    while missing.any() and side < max(size):
        side *= 2
        small = tuple(max(1, -(-length // side)) for length in size)
        *red_green_blue, seen = (
            np.asarray(layer.resize(small, Image.Resampling.BOX).resize(size, Image.Resampling.NEAREST))
            for layer in layers
        )
        found = missing & (seen > 1e-6)
        for channel, layer in enumerate(red_green_blue):
            filled[..., channel][found] = layer[found] / seen[found]
        missing &= ~found
    return Image.fromarray(filled.clip(0, 255).round().astype(np.uint8)), alpha


def together(pixels, alpha):
    """The pixels of an image once enlarged (H, W, 3), with how opaque they are when it was given with that."""
    from PIL import Image
    import numpy as np

    if alpha is None:
        return pixels
    height, width = pixels.shape[:2]
    return np.dstack([pixels, np.asarray(alpha.resize((width, height), Image.Resampling.LANCZOS))])
