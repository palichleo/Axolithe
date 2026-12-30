"""Qwen3 text encoding and optional local prompt expansion for Krea2."""

import gc
from collections import OrderedDict
from pathlib import Path

from runner import hardware
from runner.models import pieces
from runner.models import forgotten
from runner.models.precision import SCALES

# What is left in the file on purpose (runner.models.forgotten).
forgotten.leaves('krea2 text encoder', (r'^model\.visual\.', forgotten.TEXT_ALONE))

# The conditioning of the last prompts, kept in RAM between images (the worker outlives a job):
# the same prompt drawn again with another seed does not bring the 5 GiB encoder back.
KEPT = OrderedDict()
KEEP = 8
# Video memory the encoder needs free beyond its weights to sit whole on the card, in GiB: what it
# takes while it reads a prompt (0.2 measured) and the margin the engine keeps under what is free (1).
TEXT_ROOM_GIB = 1.3


def _identity(path):
    return (str(Path(path).resolve()), *pieces.stamp(path))


class Held:
    """A file whose tensors stay on the card as they are stored, as many as `room` bytes hold; the others are read anew
    each time. For a model that passes over and over (a text it writes, token by token) on a card its weights do not fit
    on in the working precision: 4.9 GiB for the encoder of Krea 2, 7.5 once turned into 16-bit floats. The weights
    the layers compute with are the same."""

    def __init__(self, store, room, device):
        self.store, self.room, self.device, self.kept = store, room, device, {}

    def __getattr__(self, name):
        return getattr(self.store, name)

    def get_tensor(self, key):
        found = self.kept.get(key)
        if found is None:
            found = self.store.get_tensor(key)
            size = found.numel() * found.element_size()
            # (What a layer says of itself beside its weight and its scale is read on the processor.)
            computed = key.endswith(('.weight', *SCALES))
            if not computed or size <= self.room:
                self.room -= size if computed else 0
                found = self.kept[key] = found.to(self.device) if computed else found
        return found


def stream_weights(model, load, device):
    """For a card the model does not fit on: each module receives its own weights for the time of
    its forward and gives them back after it, so the card holds one layer at a time (and the
    table of the tokens, 0.8 GiB, while they are looked up). `load(name)` gives a parameter on
    the card, in the working precision. Read once per prompt, the model then costs one copy of
    its file to the card, as when it sits there whole; a text written token by token (the prompt
    expansion) pays at every token the copy of what the card does not hold as it is stored (Held).
    """
    from accelerate.utils import set_module_tensor_to_device
    from torch.nn import Parameter

    from runner.models import pool

    for prefix, module in model.named_modules():
        empty = dict(module.named_parameters(recurse=False))
        if not empty:
            continue

        # (Set by hand: the function of accelerate empties the cache of the card at each weight, half of the time of a
        # text written token by token.)
        def bring(module, _inputs, empty=empty, prefix=prefix):
            if pool.watch is not None:
                pool.watch()
            for name in empty:
                value = load(prefix + '.' + name if prefix else name)
                module._parameters[name] = Parameter(value, requires_grad=False)

        def leave(module, _inputs, _output, empty=empty):
            module._parameters.update(empty)

        module.register_forward_pre_hook(bring)
        module.register_forward_hook(leave, always_call=True)
    for name, _ in list(model.named_buffers()):
        set_module_tensor_to_device(model, name, device)
    return model


def encode_prompt(plan, files, tokenizer_path, tensor, device, dtype, progress, ram_reserve=None):
    from runner.models.conditioning import stamp

    # Rewritten first or taken as written, the same prompt gives the same words (its rewriting has a seed of its own):
    # the next version of an image does not wait for them again.
    rewriting = repr(plan['promptExpansion']) if plan['refine_enabled'] else None
    kept = (_identity(files['encoder']), repr(stamp(tokenizer_path)), plan['prompt'], str(dtype), rewriting)
    if kept in KEPT:
        KEPT.move_to_end(kept)
        conditioning, plan['prompt'] = KEPT[kept]
        progress('prompt already encoded')
        return conditioning.to(device=device, dtype=dtype)
    import torch
    from accelerate import init_empty_weights
    from accelerate.utils import set_module_tensor_to_device
    from transformers import Qwen3Config, Qwen3ForCausalLM, AutoTokenizer

    from runner.models.pool import PIECE, PIECE_RESERVE
    from runner.models.residency import open_store

    with torch.inference_mode():
        progress('loading text encoder')
        tokenizer = AutoTokenizer.from_pretrained(tokenizer_path, local_files_only=True)
        config = Qwen3Config(
            vocab_size=151936,
            hidden_size=2560,
            intermediate_size=9728,
            num_hidden_layers=36,
            num_attention_heads=32,
            num_key_value_heads=8,
            head_dim=128,
            rope_theta=5000000.0,
            rms_norm_eps=1e-6,
            max_position_embeddings=262144,
            tie_word_embeddings=True,
        )
        config._attn_implementation = 'sdpa'
        with init_empty_weights():
            text_model = Qwen3ForCausalLM(config)
        expected = {key: parameter for key, parameter in text_model.named_parameters() if key != 'lm_head.weight'}
        # In the working precision whatever the precision of its file: 7.5 GiB for Qwen3-VL-4B.
        size = sum(parameter.numel() for parameter in expected.values()) * torch.finfo(dtype).bits // 8
        free = hardware.free_bytes(torch) - TEXT_ROOM_GIB * 1024**3
        whole = size <= free
        # The file stays in RAM between images when it fits beside the model, never in its
        # place: the model is read at every step, the encoder once per prompt. Unlocked, for the
        # same reason: the share of locked RAM goes to the model (4.9 GiB of it held the 12.6 of
        # the model out).
        with open_store(str(files['encoder']), reserve=ram_reserve, evict=False, pin=False) as store:
            listed = set(store.keys())
            forgotten.built('krea2 text encoder', files['encoder'])

            def load(key):
                # The head writes with the table of the tokens: one tensor in the file.
                key = 'model.embed_tokens.weight' if key == 'lm_head.weight' else key
                value = tensor(store, key)
                if tuple(value.shape) != tuple(expected[key].shape):
                    raise ValueError('Text shape mismatch: ' + key)
                return value

            for key in expected:
                if key not in listed:
                    raise ValueError('Missing text weight: ' + key)
            if whole:
                for key in store.in_turn(expected, PIECE, PIECE_RESERVE):
                    set_module_tensor_to_device(text_model, key, device, value=load(key), dtype=dtype)
                text_model.lm_head.weight = text_model.model.embed_tokens.weight
                text_model.eval().to(device)
            else:
                # A card it does not fit on (8 GiB and less): its layers pass through one at a time. For a text it
                # writes, they pass at every token: what fits of its file stays there, beside the largest of them.
                if plan['refine_enabled']:
                    largest = max(parameter.numel() for parameter in expected.values()) * torch.finfo(dtype).bits // 8
                    store = Held(store, free - largest, device)
                stream_weights(text_model.eval(), load, device)
            progress('text encoder loaded', whole=whole)
            if plan['refine_enabled']:
                progress('expanding prompt')
                options = plan['promptExpansion']
                prompt = (
                    '<|im_start|>user\n'
                    + options['template'].replace('{{prompt}}', plan['prompt'])
                    + '<|im_end|>\n<|im_start|>assistant\n'
                )
                tokens = tokenizer(prompt, return_tensors='pt').to(device)
                torch.manual_seed(options['seed'])
                generated = text_model.generate(
                    **tokens,
                    do_sample=True,
                    max_new_tokens=options['maxTokens'],
                    temperature=options['temperature'],
                    top_k=options['topK'],
                    top_p=options['topP'],
                    min_p=options['minP'],
                    repetition_penalty=options['repetitionPenalty'],
                    eos_token_id=[151643, 151645],
                    pad_token_id=151643,
                )
                plan['prompt'] = tokenizer.decode(
                    generated[0, tokens.input_ids.shape[1] :], skip_special_tokens=True
                ).strip()
                if not plan['prompt']:
                    raise RuntimeError('Prompt expansion returned no text')
                plan['prompt'] += options['suffix']
                del generated, tokens
            progress('encoding prompt', prompt=plan['prompt'])
            prefix = '<|im_start|>system\nDescribe the image by detailing the color, shape, size, texture, quantity, text, spatial relationships of the objects and background:<|im_end|>\n<|im_start|>user\n'
            text = prefix + plan['prompt'] + '<|im_end|>\n<|im_start|>assistant\n'
            tokens = tokenizer(text, return_tensors='pt').to(device)
            outputs = text_model.model(**tokens, output_hidden_states=True, use_cache=False)
            prefix_length = len(tokenizer.encode(prefix))
            layers = (2, 5, 8, 11, 14, 17, 20, 23, 26, 29, 32, 35)
            conditioning = torch.stack([outputs.hidden_states[i][:, prefix_length:] for i in layers], dim=2).to(dtype)
            if isinstance(store, Held):
                # (The notes on the precision of its weights outlive this reading, and it with them.)
                store.kept.clear()
            del outputs, tokens, text_model
            gc.collect()
            torch.cuda.empty_cache()
            progress('prompt encoded')
        KEPT[kept] = conditioning.cpu(), plan['prompt']
        while len(KEPT) > KEEP:
            KEPT.popitem(last=False)
        return conditioning
