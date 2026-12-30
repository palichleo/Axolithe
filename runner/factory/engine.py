"""The llama.cpp the application installed, called from Python: it opens a model, reads texts, and shows what enters each
of its matrix products (`listen`).

Only what this needs of its C interface (`llama.h`, `ggml.h`, `ggml-backend.h`): of the engine's settings, the start of
each structure, up to the last one used here. The rest goes through as the engine gave it, whatever a version adds there
(b13759 has two fields more than b13712). A version that orders the start otherwise is seen before anything is opened:
the defaults it gives are then not where they should be, nor what it says of a tensor made to see (`_check_tensors`), and
`Unknown` is raised. Whoever calls falls back on what the engine's own tools give.
"""

import collections
import ctypes
import math
import os
import sys
from ctypes import (
    POINTER,
    Structure,
    c_bool,
    c_char,
    c_char_p,
    c_float,
    c_int32,
    c_int64,
    c_size_t,
    c_uint32,
    c_void_p,
)
from pathlib import Path

from runner.factory import room
from runner.factory.shared import KINDS, lent

F32 = 0
DECODE = 1
# How it opens a model (`llama_load_mode`): its weights read, or seen where the file holds them.
READ, MAPPED = 0, 1
# What the graphs of the engine call the answers.
ANSWERS = b'result_output'
# What the engine keeps after the settings described here, carried as it is. Longer than any of its versions.
REST = 1024


# What it says of an error (`GGML_LOG_LEVEL_ERROR`), and how it says that the memory ran out.
ERROR, NO_ROOM = 4, ('out of memory', 'alloc')


# Why, of an engine this module knows, that the cards cannot do with it (axolithe_engines::python::fabrique).
NO_CARD = 'sans CUDA'


class Unknown(Exception):
    """The cards cannot work with this engine: it is not the one this module knows, and nothing was opened; or it computes elsewhere
    (`NO_CARD`)."""


class ModelParams(Structure):
    _fields_ = [
        ('devices', c_void_p),
        ('tensor_buft_overrides', c_void_p),
        ('n_gpu_layers', c_int32),
        ('split_mode', c_int32),
        ('load_mode', c_int32),
        ('lazy_mode', c_int32),
        ('main_gpu', c_int32),
        ('tensor_split', c_void_p),
        ('progress_callback', c_void_p),
        ('progress_callback_user_data', c_void_p),
        ('kv_overrides', c_void_p),
        ('vocab_only', c_bool),
        ('check_tensors', c_bool),
        ('use_extra_bufts', c_bool),
        ('no_host', c_bool),
        ('no_alloc', c_bool),
        ('rest', c_char * REST),
    ]


class Override(Structure):
    """Where the weights whose name is like this go (`llama_model_tensor_buft_override`)."""

    _fields_ = [('pattern', c_char_p), ('where', c_void_p)]


class ContextParams(Structure):
    _fields_ = [
        ('n_ctx', c_uint32),
        ('n_batch', c_uint32),
        ('n_ubatch', c_uint32),
        ('n_seq_max', c_uint32),
        ('n_rs_seq', c_uint32),
        ('n_outputs_max', c_uint32),
        ('n_outputs_max_per_seq', c_uint32),
        ('n_threads', c_int32),
        ('n_threads_batch', c_int32),
        ('ctx_type', c_int32),
        ('rope_scaling_type', c_int32),
        ('pooling_type', c_int32),
        ('attention_type', c_int32),
        ('flash_attn_type', c_int32),
        ('rope_freq_base', c_float),
        ('rope_freq_scale', c_float),
        ('yarn_ext_factor', c_float),
        ('yarn_attn_factor', c_float),
        ('yarn_beta_fast', c_float),
        ('yarn_beta_slow', c_float),
        ('yarn_orig_ctx', c_uint32),
        ('cb_eval', c_void_p),
        ('cb_eval_user_data', c_void_p),
        ('type_k', c_int32),
        ('type_v', c_int32),
        ('rest', c_char * REST),
    ]


class Tensor(Structure):
    pass


Tensor._fields_ = [
    ('type', c_int32),
    ('buffer', c_void_p),
    ('ne', c_int64 * 4),
    ('nb', c_size_t * 4),
    ('op', c_int32),
    ('op_params', c_int32 * 16),
    ('flags', c_int32),
    ('src', POINTER(Tensor) * 10),
    ('view_src', POINTER(Tensor)),
    ('view_offs', c_size_t),
    ('data', c_void_p),
    ('name', c_char * 64),
    ('extra', c_void_p),
    ('padding', c_char * 8),
]


class Object(Structure):
    """What the engine puts before each tensor (`ggml_object`)."""

    _fields_ = [('at', c_size_t), ('size', c_size_t), ('next', c_void_p), ('type', c_int32), ('padding', c_char * 4)]


class Room(Structure):
    """Where it makes its tensors (`ggml_init_params`)."""

    _fields_ = [('size', c_size_t), ('buffer', c_void_p), ('nothing_kept', c_bool)]


Eval = ctypes.CFUNCTYPE(c_bool, POINTER(Tensor), c_bool, c_void_p)
Log = ctypes.CFUNCTYPE(None, c_int32, c_char_p, c_void_p)

# What each field holds in the structures the engine gives by default: the last ones of each say that nothing came
# before them. The number of threads is left out: it is the engine's to choose.
MODEL_DEFAULTS = {'n_gpu_layers': -1, 'split_mode': 1, 'load_mode': -1, 'lazy_mode': 1, 'main_gpu': 0, 'tensor_split': None}
# Those that are only looked at when a part of a model stays on the disk (`Model`, `aside`): an engine that orders them otherwise does all the rest.
ASIDE_DEFAULTS = {'progress_callback': None, 'progress_callback_user_data': None, 'kv_overrides': None, 'vocab_only': False}
ASIDE_DEFAULTS |= {'check_tensors': False, 'use_extra_bufts': True, 'no_host': False, 'no_alloc': False}
CONTEXT_DEFAULTS = {'n_ctx': 512, 'n_batch': 2048, 'n_ubatch': 512, 'n_seq_max': 1, 'n_outputs_max_per_seq': 1}
CONTEXT_DEFAULTS |= {'ctx_type': 0, 'rope_scaling_type': -1, 'pooling_type': -1, 'attention_type': -1}
CONTEXT_DEFAULTS |= {'flash_attn_type': -1, 'rope_freq_scale': 0.0, 'yarn_ext_factor': -1.0, 'yarn_beta_slow': -1.0}
CONTEXT_DEFAULTS |= {'yarn_orig_ctx': 0, 'cb_eval': None, 'cb_eval_user_data': None, 'type_k': 1, 'type_v': 1}


def _threads():
    """A quarter of the processor, unless told otherwise the way every OpenMP is."""
    told = os.environ.get('OMP_NUM_THREADS', '')
    return int(told) if told.isdigit() and int(told) else max(1, (os.cpu_count() or 1) // 4)


def weight_name(name):
    """The name of a weight, as its file says it: the scheduler renames the copy it makes on another card
    (« CUDA1#blk.3.ffn_up.weight#0 »)."""
    parts = name.decode('utf-8', 'replace').split('#')
    return parts[1] if len(parts) > 1 else parts[0]


class Engine:
    """The libraries beside `llama-server`, loaded once for the life of this process (`of`)."""

    _loaded = {}

    @classmethod
    def of(cls, folder):
        """That of this folder. (Loaded twice, it would count each card twice.)"""
        return cls._loaded.get(str(folder)) or cls._loaded.setdefault(str(folder), cls(folder))

    def __init__(self, folder, log=None):
        self.folder = Path(folder)
        # PyTorch and the engine each come with their OpenMP, and on Windows the second to start ends the program (« OMP: Error
        # #15 ») unless told this. They never compute together: the one of the engine only looks words up, while Python waits for it.
        os.environ.setdefault('KMP_DUPLICATE_LIB_OK', 'TRUE')
        if os.name == 'nt':
            os.add_dll_directory(str(self.folder))
        self.base, self.ggml, self.llama = (self._library(name) for name in ('ggml-base', 'ggml', 'llama'))
        self._declare()
        # Its last words when something went wrong.
        self.words = collections.deque(maxlen=8)

        def said(level, text, _):
            text = text.decode('utf-8', 'replace')
            if level == ERROR:
                self.words.append(' '.join(text.split()))
            if log:
                log(text)

        # (Held for as long as the library may call it.)
        self._log = Log(said)
        self.llama.llama_log_set(self._log, None)
        self.ggml.ggml_backend_load_all_from_path(str(self.folder).encode())
        self.llama.llama_backend_init()
        self._check()
        names = {self.base.ggml_op_name(op): op for op in range(64)}
        if not {b'MUL_MAT', b'MUL_MAT_ID', b'GET_ROWS'} <= names.keys():
            raise Unknown('ggml_op_name')
        self.product, self.routed, self.lookup = names[b'MUL_MAT'], names[b'MUL_MAT_ID'], names[b'GET_ROWS']
        self._check_tensors()
        self._check_cards()

    def refused(self, what):
        """The error that says it could not do this: the memory ran out, or anything else, with its last words."""
        words = ' ; '.join(self.words)
        kind = MemoryError if any(one in words.lower() for one in NO_ROOM) else ValueError
        return kind(f'{what} : {words}' if words else what)

    def what(self, tensor):
        """What the calculation does to give this tensor, by the engine's name for it."""
        return self.base.ggml_op_desc(ctypes.byref(tensor)).decode()

    def numbers(self, tensor, kind='f32', shape=None):
        """The numbers of a tensor of the calculation, as a tensor of PyTorch with its sides the other way round, where they lie, on a
        card or in RAM: good until the calculation goes on, which reads what is written there. `shape`: other sides for the same memory,
        in one piece."""
        card = self.card(tensor)
        strides = [step * 8 // KINDS[kind][1] for step in reversed(tensor.nb)]
        if shape:
            strides = [math.prod(shape[side + 1 :]) for side in range(len(shape))]
        return lent(tensor.data, list(shape or reversed(tensor.ne)), strides, kind, card)

    def card(self, tensor):
        """The card a tensor lies on, by its number; None: in the RAM."""
        # (A view lies in the memory of what it is a view of.)
        buffer = tensor.view_src.contents.buffer if tensor.view_src else tensor.buffer
        if not buffer:
            raise Unknown(f'{tensor.name} : sans mémoire')
        where = self.base.ggml_backend_buffer_name(buffer).decode()
        if where.startswith('CUDA') and where[4:].isdigit():
            return int(where[4:])
        if self.base.ggml_backend_buffer_is_host(buffer):
            return None
        raise Unknown(f'{where} : une mémoire qui ne se lit pas d’ici')

    def _library(self, name):
        endings = {'nt': '{}.dll'}.get(os.name, 'lib{}.dylib' if sys.platform == 'darwin' else 'lib{}.so')
        try:
            return ctypes.CDLL(str(self.folder / endings.format(name)))
        except OSError as error:
            raise Unknown(str(error)) from None

    def _declare(self):
        text, handle = c_char_p, c_void_p
        signatures = {
            self.base: {
                'ggml_op_name': (c_char_p, [c_int32]),
                'ggml_op_desc': (c_char_p, [POINTER(Tensor)]),
                'ggml_backend_dev_name': (c_char_p, [handle]),
                'ggml_tensor_overhead': (c_size_t, []),
                'ggml_init': (handle, [Room]),
                'ggml_free': (None, [handle]),
                'ggml_new_tensor_2d': (POINTER(Tensor), [handle, c_int32, c_int64, c_int64]),
                'ggml_set_name': (c_void_p, [POINTER(Tensor), text]),
                'ggml_view_1d': (POINTER(Tensor), [handle, POINTER(Tensor), c_int64, c_size_t]),
                'ggml_mul_mat': (POINTER(Tensor), [handle, POINTER(Tensor), POINTER(Tensor)]),
                'ggml_backend_buffer_name': (c_char_p, [handle]),
                'ggml_backend_buffer_is_host': (c_bool, [handle]),
                'ggml_backend_cpu_buffer_type': (handle, []),
            },
            self.ggml: {
                'ggml_backend_load_all_from_path': (None, [text]),
                'ggml_backend_dev_count': (c_size_t, []),
                'ggml_backend_dev_get': (handle, [c_size_t]),
            },
            self.llama: {
                'llama_log_set': (None, [Log, handle]),
                'llama_backend_init': (None, []),
                'llama_model_default_params': (ModelParams, []),
                'llama_context_default_params': (ContextParams, []),
                'llama_model_load_from_file': (handle, [text, ModelParams]),
                'llama_init_from_model': (handle, [handle, ContextParams]),
                'llama_model_free': (None, [handle]),
                'llama_free': (None, [handle]),
                'llama_model_get_vocab': (handle, [handle]),
                'llama_vocab_get_add_bos': (c_bool, [handle]),
                'llama_vocab_bos': (c_int32, [handle]),
                'llama_vocab_n_tokens': (c_int32, [handle]),
                'llama_tokenize': (c_int32, [handle, text, c_int32, POINTER(c_int32), c_int32, c_bool, c_bool]),
                'llama_get_memory': (handle, [handle]),
                'llama_memory_clear': (None, [handle, c_bool]),
                'llama_batch_ext_init': (handle, [handle]),
                'llama_batch_ext_free': (None, [handle]),
                'llama_batch_ext_clear': (None, [handle]),
                'llama_batch_ext_add_token': (c_int32, [handle, c_int32, c_int32]),
                'llama_batch_ext_set_pos': (c_bool, [handle, c_int32, POINTER(c_int32)]),
                'llama_batch_ext_set_output_logits': (c_bool, [handle, c_int32, c_bool]),
                'llama_process': (c_int32, [handle, c_int32, handle]),
                'llama_synchronize': (None, [handle]),
            },
        }
        for library, functions in signatures.items():
            for name, (result, arguments) in functions.items():
                try:
                    function = getattr(library, name)
                except AttributeError:
                    raise Unknown(name) from None
                function.restype, function.argtypes = result, arguments

    def _check(self):
        known = ((self.llama.llama_model_default_params(), MODEL_DEFAULTS), (self.llama.llama_context_default_params(), CONTEXT_DEFAULTS))
        for given, wanted in known:
            self._same(given, wanted)

    @staticmethod
    def _same(given, wanted):
        wrong = {name: getattr(given, name) for name, value in wanted.items() if getattr(given, name) != value}
        if wrong:
            raise Unknown(f'{type(given).__name__} {wrong}')

    def aside(self, wanted, pattern):
        """Has the weights whose name is like this stay on the disk: the cards read them there, each time they go through them. Gives what has to
        be held as long as the model is opened."""
        self._same(wanted, ASIDE_DEFAULTS)
        told = (Override * 2)(Override(pattern.encode(), self.base.ggml_backend_cpu_buffer_type()), Override(None, None))
        wanted.tensor_buft_overrides = ctypes.cast(told, c_void_p).value
        # (Kept as the file has them, not in an order of the processor's own.)
        wanted.load_mode, wanted.use_extra_bufts = MAPPED, False
        return told

    def _check_cards(self):
        """Whether it computes on NVIDIA cards. An engine that was made without that part never will; one that has it, and finds no card
        now, may at another time."""
        places = (self.ggml.ggml_backend_dev_get(rank) for rank in range(self.ggml.ggml_backend_dev_count()))
        if any(self.base.ggml_backend_dev_name(place).startswith(b'CUDA') for place in places):
            return
        if any(self.folder.glob('*ggml-cuda*')):
            raise self.refused('llama.cpp n’a trouvé aucune carte')
        raise Unknown(NO_CARD)

    def _check_tensors(self):
        """Whether a tensor is what this module thinks: as large, and everything that is read of it where it should be, on three that are
        made to see. (Read elsewhere, in the middle of a calculation, this process would fall.)"""
        library, size = self.base, self.base.ggml_tensor_overhead() - ctypes.sizeof(Object)
        if size != ctypes.sizeof(Tensor):
            raise Unknown(f'ggml_tensor : {size} octets, {ctypes.sizeof(Tensor)} attendus')
        context = library.ggml_init(Room(16 * library.ggml_tensor_overhead(), None, True))
        try:
            one = library.ggml_new_tensor_2d(context, F32, 3, 5)
            library.ggml_set_name(one, b'seen')
            part, made = library.ggml_view_1d(context, one, 3, 12), library.ggml_mul_mat(context, one, one)

            def at(pointer):
                return ctypes.cast(pointer, c_void_p).value

            one_, part_, made_ = one.contents, part.contents, made.contents
            found = [one_.type, list(one_.ne), one_.name, one_.buffer, one_.data, at(one_.view_src), at(one_.src[0])]
            found += [at(part_.view_src), part_.view_offs, part_.ne[0], made_.op, [at(source) for source in made_.src[:3]]]
            wanted = [F32, [3, 5, 1, 1], b'seen', None, None, None, None]
            wanted += [at(one), 12, 3, self.product, [at(one), at(one), None]]
        finally:
            library.ggml_free(context)
        if found != wanted:
            raise Unknown(f'ggml_tensor : {found}, {wanted} attendus')


class Model:
    """An open model, and the context its texts go through. A context manager."""

    def __init__(self, engine, path, *, gpu_layers=-1, card=None, aside=''):
        """`card`: the one it goes to, whole; none: all of them, by layers. `aside`: what the names of the weights left on the disk are like
        (`Engine.aside`)."""
        self.engine, self.context, self._batch, self.listener = engine, None, None, None
        # Of the weights left on the disk, those that are not what the file says any more: {name: a matrix (runner.factory.tuning.matrix)}.
        self.moved, self._broken = {}, None
        # (What went wrong before says nothing of this one.)
        engine.words.clear()
        wanted = engine.llama.llama_model_default_params()
        wanted.n_gpu_layers = gpu_layers
        # (Its weights are read, not mapped: mapped, their pages stay in the RAM of this process. Only a table the engine can read
        # on the disk as it goes is mapped, and left there: LLAMA_LOAD_MODE_NONE, LLAMA_LAZY_MODE_ON.)
        wanted.load_mode, wanted.lazy_mode = READ, 2
        told = engine.aside(wanted, aside) if aside else None
        if card is not None:
            wanted.split_mode, wanted.main_gpu = 0, card
        self.handle = engine.llama.llama_model_load_from_file(str(path).encode(), wanted)
        del told
        if not self.handle:
            raise engine.refused(f'llama.cpp n’a pas pu ouvrir {path}')
        self.vocabulary = engine.llama.llama_model_get_vocab(self.handle)
        self.words = engine.llama.llama_vocab_n_tokens(self.vocabulary)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        """Gives back what it takes on the cards."""
        self.close()
        self.engine.llama.llama_model_free(self.handle)
        self.handle = None

    def close(self):
        """Gives back what its context takes."""
        library = self.engine.llama
        if self._batch:
            library.llama_batch_ext_free(self._batch)
        if self.context:
            library.llama_free(self.context)
        self._batch = self.context = None

    def tokens(self, text):
        """The tokens of a text, as `llama-imatrix` cuts it."""
        raw = text.encode()
        room = len(raw) + 2
        into = (c_int32 * room)()
        written = self.engine.llama.llama_tokenize(self.vocabulary, raw, len(raw), into, room, True, False)
        if written < 0:
            raise ValueError('llama_tokenize')
        return list(into[:written])

    def pieces(self, text, length):
        """The text cut in pieces of `length` tokens, each begun as the model expects (the last, shorter, is left out)."""
        tokens = self.tokens(text)
        cut = [tokens[at : at + length] for at in range(0, len(tokens) - length + 1, length)]
        if self.engine.llama.llama_vocab_get_add_bos(self.vocabulary):
            first = self.engine.llama.llama_vocab_bos(self.vocabulary)
            for piece in cut:
                piece[0] = first
        return cut

    def open(self, length, sequences=1):
        """A context that reads `sequences` pieces of `length` tokens at a time, each alone. From then on, `listener(node, ask)`
        is called for each node of the calculation: asked first whether it wants it, then, when it said yes, once its result
        is there."""
        library = self.engine.llama
        self.close()
        wanted = library.llama_context_default_params()
        wanted.n_ctx = wanted.n_batch = wanted.n_ubatch = length * sequences
        wanted.n_seq_max = sequences
        # (The cards compute; the processor looks the words up, some of them in a table left on the disk: several at a time.)
        wanted.n_threads = wanted.n_threads_batch = _threads()
        self._called = Eval(lambda node, ask, _: self._shown(node.contents, ask))
        wanted.cb_eval = ctypes.cast(self._called, c_void_p).value
        self.context = library.llama_init_from_model(self.handle, wanted)
        if not self.context:
            raise self.engine.refused('llama.cpp n’a pas pu ouvrir de contexte')
        self._batch = library.llama_batch_ext_init(self.context)

    def _shown(self, node, ask):
        if ask and self.moved and node.op == self.engine.product:
            try:
                self._refresh(node.src[0].contents)
            except BaseException as error:  # noqa: BLE001 - raised once the engine is back: nothing crosses it
                self._broken = self._broken or error
        return self.listener(node, ask) if self.listener else False

    def _refresh(self, tensor):
        """The copy a card just made of a matrix that stays in its file goes by what this matrix is now."""
        matrix = self.moved.get(weight_name(tensor.name))
        if matrix is None or matrix.scales is None:
            return
        import torch

        copy = self.engine.numbers(tensor, *matrix.how)
        torch.cuda.synchronize(copy.device)
        matrix.patch(copy)
        torch.cuda.synchronize(copy.device)

    def read(self, *pieces, answers=0):
        """Reads these pieces, each alone, from the start. `answers`: the first token of each whose answer is asked for."""
        library = self.engine.llama
        library.llama_memory_clear(library.llama_get_memory(self.context), True)
        library.llama_batch_ext_clear(self._batch)
        for sequence, piece in enumerate(pieces):
            for position, token in enumerate(piece):
                at = library.llama_batch_ext_add_token(self._batch, sequence, token)
                if at < 0:
                    raise ValueError(f'llama_batch_ext_add_token {at}')
                library.llama_batch_ext_set_pos(self._batch, at, ctypes.byref(c_int32(position)))
                # (Its last layer reads those tokens alone.)
                library.llama_batch_ext_set_output_logits(self._batch, at, position >= answers)
        code = library.llama_process(self.context, DECODE, self._batch)
        library.llama_synchronize(self.context)
        room.hand_back()
        if self._broken:
            raise self._broken
        if code:
            raise self.engine.refused(f'llama_process {code}')
