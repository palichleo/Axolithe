"""Tuning a version once it is written: the scales of its blocks are learnt, on the card, from the answers of its original.

Rounding makes each matrix as close to its original as its bits allow, alone. What is left then adds up through the layers, and a very small
move of the scales, less than a hundredth, takes back a good part of it: each matrix makes up for what the others lost. Nothing else is
touched: not a weight's rank in its block, not a type, not a byte more.

The engine that reads the version says itself what it computes (`calculation`); the same operations are gone through backwards by
PyTorch (`operations`, `products`), piece by piece (`passing`), and each scale learns which way to go (`learning`).
"""
