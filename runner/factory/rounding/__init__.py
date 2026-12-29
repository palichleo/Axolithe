"""Rounding the weights of a language model to the types of llama.cpp, on an NVIDIA card.

- `types`: those a card knows, and how their bytes are laid out;
- `plain`: the rounding of llama.cpp, byte for byte;
- `kernels`: the calculations, and how they are compiled.
"""
