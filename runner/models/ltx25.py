"""LTX2.5 checkpoint layouts and bounded INT8 loading, independent of ComfyUI."""

import functools
import json
import re

from runner.models.precision import scale_fits


# The layers that set how the text is read at each noise level, and diffusers' name for them. Its
# converter leaves the file's names. The model was built without them until 23/12, and nothing said
# so: every step read the prompt the same way, and two videos in three ignored it at 288 x 512.
PROMPT_LEVELS = {'prompt_adaln_single.': 'prompt_adaln.', 'audio_prompt_adaln_single.': 'audio_prompt_adaln.'}


def reads_prompt_levels(headers):
    """Whether the file has those layers: a version of the model may come without them."""
    names = [f'.{name}' for name in (*PROMPT_LEVELS, *PROMPT_LEVELS.values())]
    return any(name in '.' + key for key in headers.get('model', {}) for name in names)


# What links the text to the video and to the sound, as the file of the model names it and as diffusers does, which
# keeps it in a file of its own, the reading of the text included.
LINKS = {'video_embeddings_connector.': 'video_connector.', 'audio_embeddings_connector.': 'audio_connector.'}
READINGS = ('video_text_proj_in.', 'audio_text_proj_in.')


def linked(key):
    """The name diffusers has for a weight of the connectors, None for another one."""
    if key.startswith((*LINKS.values(), *READINGS)):
        return key
    theirs = next((name for name in LINKS if key.startswith(name)), None)
    if theirs is None:
        return None
    ours = LINKS[theirs] + key.removeprefix(theirs)
    ours = ours.replace('.transformer_1d_blocks.', '.transformer_blocks.')
    return ours.replace('.q_norm.', '.norm_q.').replace('.k_norm.', '.norm_k.')


@functools.cache
def called():
    """What diffusers calls a weight of the model: a LoRA has the names of Lightricks or those of diffusers."""
    from diffusers.loaders.single_file_utils import convert_ltx2_transformer_to_diffusers

    from runner.models import naming

    return naming.through(convert_ltx2_transformer_to_diffusers)


def has_bias(headers, feed):
    """Whether the feed-forwards `feed` of the blocks have a bias in the file (the sound's do)."""
    ours = re.compile(r'(^|\.)transformer_blocks\.\d+\.' + feed + r'\.net\..*\.bias$')
    return any(ours.search(key) for key in headers.get('model', {}) if not linked(key))


def text_config(header):
    """What the text encoder says of its own architecture: its layers alone do not tell how they are to be computed
    (which of them attend to the whole text, how positions are turned). A file without it is refused."""
    try:
        return json.loads(header['__metadata__']['gemma_config'])['text_config']
    except (KeyError, TypeError, ValueError):
        raise ValueError(
            'L’encodeur de texte choisi ne dit pas quel modèle il contient (« gemma_config » y manque) : '
            'choisissez celui fait pour LTX 2.5.'
        ) from None


def architectures(headers, roles=None):
    """The empty models of the roles asked for (all of them without `roles`): building one takes
    a fraction of a second, and a generation asked for all five three times over."""
    from accelerate import init_empty_weights
    from diffusers.utils import import_utils

    import_utils._sageattention_available = False
    from diffusers import LTX2VideoTransformer3DModel, AutoencoderKLLTX2Audio
    from diffusers.pipelines.ltx2.connectors import LTX2TextConnectors
    from diffusers.models.autoencoders.ltx2_diffusion_decoder import LTX2VideoDiffusionDecoderModel
    from transformers import Gemma4UnifiedTextConfig, Gemma4UnifiedTextModel

    config = text_config(headers['textEncoder'])
    supported = {
        'hidden_size': 3840,
        'intermediate_size': 15360,
        'num_hidden_layers': 48,
        'num_attention_heads': 16,
        'num_key_value_heads': 8,
        'num_global_key_value_heads': 1,
        'vocab_size': 262144,
        'head_dim': 256,
        'global_head_dim': 512,
        'hidden_size_per_layer_input': 0,
        'num_kv_shared_layers': 0,
        'enable_moe_block': False,
        'attention_k_eq_v': True,
        'use_double_wide_mlp': False,
        'layer_types': (['sliding_attention'] * 5 + ['full_attention']) * 8,
        'rms_norm_eps': 1e-6,
        'attention_bias': False,
        'hidden_activation': 'gelu_pytorch_tanh',
        'rope_parameters': {
            'full_attention': {'partial_rotary_factor': 0.25, 'rope_theta': 1000000.0, 'rope_type': 'proportional'},
            'sliding_attention': {'rope_theta': 10000.0, 'rope_type': 'default'},
        },
    }
    if any(config.get(key) != value for key, value in supported.items()):
        raise ValueError('Unsupported Gemma4 Unified architecture')
    if len(config.get('layer_types', [])) != 48:
        raise ValueError('Invalid Gemma4 attention layer count')
    with init_empty_weights():
        builders = dict(
            model=lambda: LTX2VideoTransformer3DModel(
                gated_attn=True,
                cross_attn_mod=True,
                audio_gated_attn=True,
                audio_cross_attn_mod=True,
                rope_type='split',
                use_prompt_embeddings=False,
                ff_bias=has_bias(headers, 'ff'),
                audio_ff_bias=has_bias(headers, 'audio_ff'),
                use_prompt_adaln_single=reads_prompt_levels(headers),
                use_keyframes_abs_pos_embedding=True,
            ),
            connectors=lambda: LTX2TextConnectors(
                video_connector_num_attention_heads=32,
                video_connector_num_layers=8,
                video_gated_attn=True,
                audio_connector_num_attention_heads=32,
                audio_connector_attention_head_dim=64,
                audio_connector_num_layers=8,
                audio_gated_attn=True,
                rope_type='split',
                per_modality_projections=True,
                proj_bias=True,
            ),
            textEncoder=lambda: Gemma4UnifiedTextModel(
                Gemma4UnifiedTextConfig(
                    **supported, sliding_window=1024, max_position_embeddings=262144, tie_word_embeddings=True
                )
            ),
            vae=LTX2VideoDiffusionDecoderModel,
            audioVae=AutoencoderKLLTX2Audio,
        )
        return {role: build() for role, build in builders.items() if roles is None or role in roles}


def mappings(headers):
    from diffusers.loaders.single_file_utils import (
        convert_ltx2_transformer_to_diffusers,
        convert_ltx2_audio_vae_to_diffusers,
    )

    model = convert_ltx2_transformer_to_diffusers(
        {key: ('model', key, None) for key in headers['model'] if key != '__metadata__' and linked(key) is None}
    )
    for theirs, ours in PROMPT_LEVELS.items():
        for key in [key for key in model if key.startswith(theirs)]:
            model[ours + key.removeprefix(theirs)] = model.pop(key)
    connectors = {linked(key): ('model', key, None) for key in headers['model'] if linked(key)}
    for modality in ('video', 'audio'):
        for suffix in ('weight', 'bias'):
            # (Those that came with the connectors are the ones they were made with.)
            connectors.setdefault(
                modality + '_text_proj_in.' + suffix,
                ('textEncoder', 'text_embedding_projection.' + modality + '_aggregate_embed.' + suffix, None),
            )
    vae = {}
    for key in headers['vae']:
        if key == '__metadata__' or key.startswith('encoder.'):
            continue
        if '.qkv.' in key:
            for i, part in enumerate(('q', 'k', 'v')):
                vae[key.replace('.qkv.', '.to_' + part + '.')] = ('vae', key, i)
        else:
            name = (
                key.replace('.attn.proj.', '.attn.to_out.0.')
                .replace('.q_norm.', '.norm_q.')
                .replace('.k_norm.', '.norm_k.')
            )
            name = name.replace('.t_embedder.mlp.0.', '.t_embedder.timestep_embedder.linear_1.').replace(
                '.t_embedder.mlp.2.', '.t_embedder.timestep_embedder.linear_2.'
            )
            name = name.replace('per_channel_statistics.mean-of-means', 'latents_mean').replace(
                'per_channel_statistics.std-of-means', 'latents_std'
            )
            vae[name] = ('vae', key, None)
    audio = convert_ltx2_audio_vae_to_diffusers(
        {key: ('audioVae', key, None) for key in headers.get('audioVae', {}) if key.startswith('audio_vae.')}
    )
    return dict(
        model=model,
        connectors=connectors,
        textEncoder={
            key.removeprefix('model.'): ('textEncoder', key, None)
            for key in headers['textEncoder']
            if key.startswith('model.')
        },
        vae=vae,
        audioVae=audio,
    )


def validate_layout(headers, roles=None):
    models = architectures(headers, roles)
    names = mappings(headers)
    if 'connectors' in models and not any(linked(key) for key in headers['model']):
        # (diffusers keeps them in a file of their own, and so do the files made from its folder.)
        raise ValueError(
            'Il manque à ce fichier les couches qui relient le texte à la vidéo (« connectors ») : '
            'choisissez un fichier complet de LTX 2.5.'
        )
    for role, model in models.items():
        for key, value in model.state_dict().items():
            if key not in names[role]:
                raise ValueError('Unsupported LTX2.5 ' + role + ' tensor: ' + key)
            source, original, part = names[role][key]
            shape = list(headers[source][original]['shape'])
            rows = shape[0] if shape else 0
            if part is not None:
                if rows % 3:
                    raise ValueError('Incompatible LTX2.5 fused tensor: ' + original)
                shape[0] //= 3
            if shape != list(value.shape):
                raise ValueError('Incompatible LTX2.5 ' + role + ' shape: ' + key)
            if headers[source][original]['dtype'] == 'I8' and original.endswith('.weight'):
                scale = headers[source].get(original.removesuffix('.weight') + '.weight_scale', {})
                if not scale_fits(scale.get('shape', [None]), rows):
                    raise ValueError('Missing/incompatible INT8 scale: ' + original)
    return models, names


def video_encoder(headers):
    import torch
    from accelerate import init_empty_weights
    from diffusers import AutoencoderKLLTX2Video
    from diffusers.loaders.single_file_utils import convert_ltx2_vae_to_diffusers

    with init_empty_weights():
        model = AutoencoderKLLTX2Video(
            block_out_channels=(256, 512, 1024, 1024),
            layers_per_block=(4, 6, 4, 2, 2),
            spatial_compression_ratio=32,
            temporal_compression_ratio=8,
        )
    model.decoder = torch.nn.Identity()
    names = convert_ltx2_vae_to_diffusers(
        {key: ('vae', key, None) for key in headers['vae'] if key.startswith(('encoder.', 'per_channel_statistics.'))}
    )
    for key, value in model.state_dict().items():
        if key not in names or list(value.shape) != headers['vae'][names[key][1]]['shape']:
            raise ValueError('Unsupported LTX2.5 encoder tensor: ' + key)
    return model, names


def latent_upscaler(header, source=None):
    """Checks the ×2 latent upscaler's file; with `source` (its open store), builds it on the GPU.

    A small convolutional model (1 GiB) that doubles the width and height of video latents:
    the bridge between the half-size first pass and the full-size refining pass.
    """
    try:
        config = json.loads(header['__metadata__']['config'])
    except (KeyError, TypeError, ValueError):
        raise ValueError('Unsupported latent upscaler: no configuration in the file') from None
    wanted = dict(dims=3, spatial_upsample=True, temporal_upsample=False, spatial_scale=2.0, rational_resampler=False)
    if any(config.get(key) != value for key, value in wanted.items()):
        raise ValueError('Unsupported latent upscaler: a spatial ×2 upscaler is expected')
    settings = dict(
        in_channels=config.get('in_channels'),
        mid_channels=config.get('mid_channels'),
        num_blocks_per_stage=config.get('num_blocks_per_stage'),
    )
    if settings['in_channels'] != 128 or any(type(value) is not int or value < 1 for value in settings.values()):
        raise ValueError('Unsupported latent upscaler configuration')
    mid = settings['mid_channels']
    if header.get('upsampler.0.weight', {}).get('shape') != [4 * mid, mid, 3, 3]:
        raise ValueError('Unsupported latent upscaler layout')
    if source is None:
        return None
    import torch
    from diffusers.pipelines.ltx2.latent_upsampler import LTX2LatentUpsamplerModel

    # Built without values: those PyTorch draws for a new layer (1.6 s) were replaced by the file's at once.
    with torch.device('meta'):
        model = LTX2LatentUpsamplerModel(
            **settings, dims=3, spatial_upsample=True, temporal_upsample=False, use_rational_resampler=False
        )
    model.load_state_dict({key: source.get_tensor(key) for key in source.keys()}, strict=True, assign=True)
    return model.eval().to('cuda', dtype=torch.bfloat16)


def kept_text(video, audio, mask):
    """In the place of the text connectors in diffusers' pipeline: what they gave for this
    prompt (the text as the video and the sound read it, and its mask), whatever it is called
    with."""
    import torch

    class KeptText(torch.nn.Module):
        def forward(self, *args, **kwargs):
            return video, audio, mask

    return KeptText()


def chunk_feed_forwards(transformer, rows=8192):
    """Run each block's feed-forward a few thousand tokens at a time.

    Its inner layer is four times as wide as the tokens: for a large video that is one block of
    700 MiB per layer, asked from a GPU already full of smaller pieces. In slices the result is
    the same and the largest block is the size of the tokens themselves.
    """
    import torch

    class Chunked(torch.nn.Module):
        def __init__(self, inner):
            super().__init__()
            self.inner = inner

        def forward(self, hidden, *args, **kwargs):
            if hidden.shape[1] <= rows:
                return self.inner(hidden, *args, **kwargs)
            return torch.cat([self.inner(part, *args, **kwargs) for part in hidden.split(rows, dim=1)], dim=1)

    for block in transformer.transformer_blocks:
        block.ff = Chunked(block.ff)
    return transformer
