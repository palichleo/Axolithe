# llama.cpp's converter, as it is

`conversion/` and `gguf-py/gguf/` are copied from [llama.cpp](https://github.com/ggml-org/llama.cpp) at the version said in `VERSION`,
not a line changed (MIT, the two `LICENSE` files). They write a GGUF from the folder a model is published in. Left out: `gguf-py/gguf/scripts`,
command-line tools nothing here calls.

Only `runner/to_gguf.py` calls them. Axolithe's own rules live there: no code of a model runs, nothing is downloaded, the pieces are those the application joined.

**With each version of Axolithe**, take them again from the llama.cpp it installs: replace the two folders and `VERSION`, then run
`python -s -m unittest runner.tests.test_to_gguf`.
