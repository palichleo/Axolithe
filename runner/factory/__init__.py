"""A language model rewritten by the graphics cards, from its original to the file the engine opens, with nothing in between.

Its original is read past the system's cache, straight to a card; what the converter of llama.cpp would make of each
tensor is computed there, rounded there, and written in the order of the file. How much is done at once is never written
here: it comes from the model and from what the machine has free at that moment (`room`).

- `room`: what this computer has free, and what may be taken of it;
- `disk`: the bytes of an original, read by several threads;
- `lazy`: what the converter describes without computing it, computed on a card;
- `engine`: the llama.cpp of the application, called to read texts;
- `rounding`: the roundings.
"""
