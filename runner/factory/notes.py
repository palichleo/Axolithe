"""What the texts taught of each column of the weights: the file `llama-imatrix` writes, read as `llama-quantize` reads it."""


class Notes:
    """`of(name)`: for each expert of a tensor (one line when it has none), the mean square of what each column hears; `means`,
    the mean; `calls`, the part of the tokens it hears. None: the texts never went through it."""

    def __init__(self, path):
        import gguf

        # (Only its head is read here: mapped, all that is ever read of it would stay in RAM.)
        self.path = str(path)
        reader = gguf.GGUFReader(self.path)
        self._places = {one.name: (int(one.data_offset), int(one.n_elements)) for one in reader.tensors}
        read = [reader.fields.get(f'imatrix.chunk_{what}') for what in ('count', 'size')]
        self.tokens = int(read[0].contents()) * int(read[1].contents()) if all(read) else 0

    def of(self, name, slices, columns):
        return self._per_call(name, 'in_sum2', slices, columns, 1.0)

    def means(self, name, slices, columns):
        return self._per_call(name, 'in_sum', slices, columns, 0.0)

    def calls(self, name, slices, _=None):
        counts = self._read(f'{name}.counts')
        return None if counts is None or not self.tokens else counts.expand(slices) / self.tokens

    def _read(self, name):
        import numpy as np
        import torch

        if name not in self._places:
            return None
        at, count = self._places[name]
        return torch.from_numpy(np.fromfile(self.path, dtype=np.float32, count=count, offset=at))

    def _per_call(self, name, what, slices, columns, unheard):
        import torch

        sums, counts = self._read(f'{name}.{what}'), self._read(f'{name}.counts')
        if sums is None or counts is None or not len(counts):
            return None
        if len(sums) != slices * columns:
            # (The engine takes a table of words written for another model for no notes at all; any other tensor is a mistake.)
            if name.startswith('token_embd.'):
                return None
            raise ValueError(f'{name} : {len(sums)} notes pour {slices} × {columns}')
        heard, calls = sums.view(slices, columns), counts.view(-1, 1).expand(slices, 1)
        # (An expert no text ever called: every column counts alike.)
        return torch.where(calls > 0, heard / calls, torch.full_like(heard, unheard))
