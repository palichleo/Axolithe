# Third-party components

Axolithe is licensed under PolyForm Noncommercial 1.0.0 (see `LICENSE`). This file lists the components it relies on and their licenses.

## Code included in this repository

Apart from those of `runner/trellis/`, `runner/trellis2/` and `runner/llama_cpp/` (below), no third-party source file is copied into this repository; some texts given to the chat model are copied from OpenCode and Mistral Vibe (below). Some network definitions are written after published architectures, whose licenses are reproduced here:

- `runner/models/rrdbnet.py` follows the RRDBNet architecture of [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN) — BSD 3-Clause License, Copyright (c) 2021, Xintao Wang. All rights reserved.
- `runner/models/rife.py` follows the IFNet architecture of [Practical-RIFE](https://github.com/hzwer/Practical-RIFE) — MIT License, Copyright (c) 2021 hzwer.
- `runner/models/seedvr2.py`, `runner/models/seedvr2_vae.py` and `runner/pipelines/seedvr2.py` follow the SeedVR2 architecture and one-step sampling of [SeedVR](https://github.com/ByteDance-Seed/SeedVR) — Apache License 2.0, Copyright (c) 2025 Bytedance Ltd. and/or its affiliates — as packaged by [ComfyUI-SeedVR2_VideoUpscaler](https://github.com/numz/ComfyUI-SeedVR2_VideoUpscaler) — Apache License 2.0, Copyright 2025 seed. `runner/models/seedvr2_color.py` implements the colour corrections described there (CIELAB histogram matching, wavelet, AdaIN).
- `runner/models/moss_sfx.py` and `runner/pipelines/moss_sfx.py` follow the text-to-sound inference of [MOSS-SoundEffect v2](https://github.com/OpenMOSS/MOSS-TTS/tree/main/moss_soundeffect_v2) — Apache License 2.0, Copyright the OpenMOSS Team — itself built on [DiffSynth-Studio](https://github.com/modelscope/DiffSynth-Studio) (Apache License 2.0, Copyright ModelScope) and the Wan transformer blocks of [Wan2.1](https://github.com/Wan-Video/Wan2.1) (Apache License 2.0, Copyright Alibaba). The audio decoder follows the DAC architecture of [descript-audio-codec](https://github.com/descriptinc/descript-audio-codec) — MIT License, Copyright (c) 2023-present, Descript. Changes: only the inference path is kept, the weight-normalised convolutions are folded at load time, the VAE file is read without running pickled code, and the text encoder, transformer and decoder take the GPU one after the other. Neither project ships a `NOTICE` file.
- `runner/models/moss_image.py`, `runner/models/moss_image_text.py` and `runner/pipelines/moss.py` follow the text-to-image inference of [MOSS-Image](https://github.com/OpenMOSS/MOSS-Image) (`pipeline_moss_image.py`: transformer, scheduler, prompt encoding, guidance and decoding) — Apache License 2.0, Copyright the OpenMOSS Team. Changes: only the inference path of the dense text-to-image model is kept, one picture at a time; the weights are found by the names of the published files and of the files repacked for ComfyUI alike (queries, keys and values in three matrices or one), and computed in the format their file stores them in; the positions of a size are computed once and kept; the text encoder (Qwen3.5 9B, through the `Qwen3_5TextModel` of transformers, Apache-2.0) reads the language model of its file only, and the conditioning of the last prompts is kept; the text encoder, the transformer and the VAE (the `AutoencoderKLFlux2` of diffusers, Apache-2.0) take the GPU one after the other; the negative prediction leaves its block out for the first half of the steps, as the workflow published for ComfyUI does. The project ships no `NOTICE` file.
- `runner/models/qwen_image.py`, `runner/models/qwen_image_text.py` and `runner/pipelines/qwen_image_edit.py` compute again what the Qwen-Image transformer and the Qwen-Image-Edit-Plus pipeline of [diffusers](https://github.com/huggingface/diffusers) compute (`models/transformers/transformer_qwenimage.py`, `pipelines/qwenimage/pipeline_qwenimage_edit_plus.py`: the blocks and their modulation, the positions of the text and of each image, the images given read at step 0 as Qwen-Image-Edit-2511 asks, the prompt template and the tokens of its system message left out, the sizes of the picture and of the images the text encoder sees, the latents of the VAE) — Apache License 2.0, Copyright 2025 Qwen-Image Team and The HuggingFace Team. Changes: the blocks run with the kernels of comfy-kitchen and the INT8 weights of their file, the feed-forward a slice of the tokens at a time; the modulations of every step are computed once and kept with the LoRAs that change them; the text encoder (Qwen2.5-VL-7B, through the `Qwen2_5_VLForConditionalGeneration` of transformers, Apache-2.0) reads the 8-bit float file of Comfy-Org, its images prepared by the `Qwen2VLImageProcessor` of transformers with the settings published with Qwen-Image-Edit-2511; the eight steps follow the scheduler settings published by lightx2v with [Qwen-Image-Lightning](https://github.com/ModelTC/LightX2V-Qwen-Image-Lightning) (Apache-2.0); with several images given, the picture takes the ratio of the first (the image to modify), where the pipeline takes the last one's; the share of the transformer that stays on the card, for the decoding and for the next picture, lends the text encoder and the VAE what they lack and takes it back.
- `runner/pipelines/acestep15.py` calls the `AceStepPipeline` of diffusers (Apache-2.0); no ACE-Step source is copied.
- `runner/models/wan22.py` and `runner/pipelines/wan22.py` are written after the official implementation of [Wan2.2](https://github.com/Wan-Video/Wan2.2) (`wan/image2video.py`, `wan/modules/model.py`, `wan/configs/wan_i2v_A14B.py`, `wan/configs/wan_t2v_A14B.py`, `wan/configs/shared_config.py`: what the model is given beside the latents, the two models and the noise level at which the second takes over, the guidance, the shift and the default negative prompt) — Apache License 2.0, Copyright 2024-2025 The Alibaba Wan Team Authors. Changes: Euler steps in the place of UniPC's, one model on the card at a time, its weights streamed. The repository ships no `NOTICE` file.
- `runner/video/camera.py` and the camera adapter of `runner/models/wan22.py` (`camera_adapter`, `seen`, and where `forward` adds its result to the tokens) are written after [VideoX-Fun](https://github.com/aigc-apps/VideoX-Fun) (`videox_fun/models/wan_camera_adapter.py`, `videox_fun/models/wan_transformer3d.py`, `process_pose_file` and `ray_condition` of `videox_fun/data/utils.py`, `videox_fun/pipeline/pipeline_wan2_2_fun_control.py`, the camera paths of `asset/*.txt`) — Apache License 2.0; its `wan_transformer3d.py` is headed "Copyright 2024-2025 The Alibaba Wan Team Authors" — whose camera rays are those of [CameraCtrl](https://github.com/hehao13/CameraCtrl) (`inference.py`) — Apache License 2.0. Changes: the poses are computed from a movement and a speed instead of read from a file; the rays are computed a few latent frames at a time; the adapter is read beside the model and run once for each of the two models, its result kept for every step; turning and orbiting movements are added, which VideoX-Fun does not ship. Neither repository ships a `NOTICE` file. No line of ComfyUI's own camera nodes was read or copied.
- `runner/models/wan_scail2.py`, `runner/models/wan_clip.py`, `runner/models/wan_text.py` and `runner/video/scail.py` are written after the official implementation of [SCAIL-2](https://github.com/zai-org/SCAIL-2) (`wan/modules/model_scail2.py`, `wan/modules/clip.py`, `wan/modules/t5.py`, `wan/scail.py`, `wan/utils/scail_utils.py`) — Apache License 2.0, Copyright 2024-2025 The Alibaba Wan Team Authors — itself the code of [Wan2.1](https://github.com/Wan-Video/Wan2.1) (Apache License 2.0). The repository ships no `NOTICE` file.
- `runner/models/sparse_attention.py` follows the method and the layout of the video sparse attention of [FastVideo](https://github.com/hao-ai-lab/FastVideo) (`fastvideo/attention/backends/video_sparse_attn_h3.py`) — Apache License 2.0, Copyright the FastVideo authors — written from its description. The repository ships no `NOTICE` file.
- `runner/models/sam3.py` renames the tensors of SAM 3.1 after the table of the conversion script of [transformers](https://github.com/huggingface/transformers) (`models/sam3/convert_sam3_to_hf.py`) — Apache License 2.0, Copyright 2025 The Meta AI Authors and The HuggingFace Inc. team.
- `runner/models/ltx25_block.py`, `runner/models/ltx25_decoder.py`, `runner/models/wan_block.py`, `runner/models/minimax_h3.py`, `runner/models/minimax_h3_vae.py` and `runner/pipelines/minimax_h3.py` compute again, with other kernels or for other file layouts, what the matching classes of [diffusers](https://github.com/huggingface/diffusers) compute — Apache License 2.0, Copyright 2025 The Lightricks team and The HuggingFace Team (LTX-2 transformer), Copyright 2026 Lightricks and The HuggingFace Team (LTX-2 decoder), Copyright 2025 The Wan Team and The HuggingFace Team (Wan), Copyright 2026 The MiniMax Team and The HuggingFace Team (MiniMax-H3).
- `runner/models/moge2.py` is written after the architecture and the inference of [MoGe](https://github.com/microsoft/MoGe) (`moge/model/v2.py`, `moge/model/modules`, `moge/utils/geometry_torch.py`, `moge/utils/geometry_numpy.py`) — MIT License, Copyright (c) Microsoft Corporation — and of its DINOv2 ViT-L/14 encoder, the code of [DINOv2](https://github.com/facebookresearch/dinov2) (`dinov2/models/vision_transformer.py`, `dinov2/layers`) — Apache License 2.0, Copyright (c) Meta Platforms, Inc. and affiliates. Changes: only what gives the depth is kept (no normals); the encoder computes in half precision on the GPU; the focal length and the shift of the point map are found by a least squares of our own. Neither repository ships a `NOTICE` file.
- `runner/video/camera_warp.py` draws the guides of the CrossView-Warp IC-LoRA after the conventions of the warp its author published with it, [ComfyUI-CrossViewWarp](https://github.com/cseti007/ComfyUI-CrossViewWarp) (`crossview_warp_node.py`: the frame and the lens of the camera, the orbit around a pivot and where it looks, the far points left out, the squares of five pixels drawn in 25 passes) — Apache License 2.0, Copyright cseti007 — written from those conventions: no line of it is copied. The repository ships no `NOTICE` file.
- `runner/video/ic_reference.py` appends the reference videos of an IC-LoRA to the sequence as the IC-LoRA and DFR pipelines of diffusers do for LTX-2 (`pipelines/ltx2/pipeline_ltx2_ic_lora.py`, `pipelines/ltx2/pipeline_ltx2_dfr.py`) — Apache License 2.0, Copyright 2025 Lightricks and The HuggingFace Team.
- `runner/models/minimax_h3_dwd.py` (the pixel head of pi H3) and, in `runner/pipelines/minimax_h3.py`, the schedule and the starting noise of pi H3 (`pi_sigmas`, `pi_noise`) are written after [ComfyUI-piFlow](https://github.com/Lakonik/ComfyUI-piFlow) (`piflow_scheduler.py`, `lakonlab_loaders.py`, `modules/architectures/minimax_h3_dwd.py`, `modules/architectures/dwd_head.py`, `modules/architectures/sol_h3.py`, `docs/piH3.md`: the grid of the schedule, which tensors of the adapter replace those of the model, the norm at the entrance of the head, how its tokens are laid out and how its pixels are read) — Apache License 2.0, Copyright 2025-2026 Hansheng Chen; the repository ships no `NOTICE` file. They are written from a description of what that code computes, and none of its lines is copied. The loop of its head follows the decoder of ComfyUI (GPL): ours is written from the rules of the layout alone (the windows, the global rows, the positions), set down as formulas.
- `runner/trellis/` (0.6.526, not offered by the application yet) holds files of [TRELLIS](https://github.com/microsoft/TRELLIS) (commit 193e050: `trellis/models`, `trellis/modules`, `trellis/pipelines/samplers`, `trellis/pipelines/trellis_image_to_3d.py`, `trellis/representations/mesh`) — MIT License, Copyright (c) Microsoft Corporation (`runner/trellis/LICENSE`) — with the FlexiCubes it carries (`flexicubes.py`, `flexicubes_tables.py`) — Apache License 2.0, Copyright (c) 2025 NVIDIA CORPORATION & AFFILIATES (`runner/trellis/LICENSE-Apache-2.0.txt`) — and of its DINOv2 image encoder, the code of [DINOv2](https://github.com/facebookresearch/dinov2) (commit 7764ea0: `dinov2/models/vision_transformer.py`, `dinov2/layers`) — Apache License 2.0, Copyright (c) Meta Platforms, Inc. and affiliates. Changes, written at the head of each file: only the inference path from one image to a mesh is kept (no radiance fields, no training), with, from 0.6.576, the decoder of the Gaussians (`SLatGaussianDecoder` in `models.py`, its settings in `slat_dec_gs_swin8_B_64l8gs32_fp16.json`, its reading in `gaussians.py`) used only to colour the mesh and its texture, never to render the Gaussians; the sparse convolutions of spconv and the attention of xformers and flash-attn are replaced by `submconv.py` and `sdpa.py`, written for Axolithe with PyTorch alone; FlexiCubes reads the occupied cubes only, without the dense grid of 256³; DINOv2 keeps the model with four registers in 518 pixels. Neither repository ships a `NOTICE` file. `runner/objects/` (the background cut, the reduction of the faces, the GLB and its picture) is Axolithe's own.

- `runner/trellis2/` (0.6.577) holds files of [TRELLIS.2](https://github.com/microsoft/TRELLIS.2) (commit 75fbf01: `trellis2/models`, `trellis2/modules`, `trellis2/pipelines/samplers`, `trellis2/pipelines/trellis2_image_to_3d.py`, `trellis2/representations`) — MIT License, Copyright (c) Microsoft Corporation (`runner/trellis2/LICENSE`). Changes, written at the head of each file: only the inference path from images to a mesh and its colours is kept (no encoders, no training, no rendering); the CUDA extensions it asks for (FlexGEMM, O-Voxel, CuMesh, flash-attn) are replaced by code written for Axolithe with PyTorch alone, and nvdiffrast and nvdiffrec (NVIDIA, non-commercial) are never used. Its reading of images, DINOv3 ViT-L/16, is written for Axolithe after the implementation of DINOv3 in [Transformers](https://github.com/huggingface/transformers) — Apache License 2.0, Copyright The HuggingFace Team. `runner/objects/holes.py`, which closes the small holes of its mesh as CuMesh does, is Axolithe's own.
- `runner/llama_cpp/` holds the converter of [llama.cpp](https://github.com/ggml-org/llama.cpp) (version b13712: `conversion/`, `gguf-py/gguf/` and `convert_lora_to_gguf.py`), which writes a language model published as a folder, or a LoRA for one, as a GGUF — MIT License, Copyright (c) 2023-2026 The ggml authors (`runner/llama_cpp/LICENSE`), and for `gguf-py`, MIT License, Copyright (c) 2023 Georgi Gerganov (`runner/llama_cpp/gguf-py/LICENSE`). No line is changed; only the command-line tools of `gguf-py/gguf/scripts` are left out. It is called by `runner/to_gguf.py` and `runner/lora_to_gguf.py`, which let no code of a model run.
- `runner/factory/` (a language model studied and rounded by the NVIDIA cards, 29/12/2026) computes again, for a card, what the processor computes in [llama.cpp](https://github.com/ggml-org/llama.cpp) (b13712 and b13759). `rounding/kernels/` is written after `ggml-quants.c`, `ggml-impl.h` and `llama-quant.cpp`: the search of the scales of each type, how its bytes are laid out, and what `compute_quant_error` makes of a rounding. `tuning/operations.py` does with PyTorch what each operation of a model means in `ggml.h` and `ops.cpp`. `engine.py` declares the start of the structures of `llama.h` and `ggml.h` it uses, and `container.py`, `heard.py` and `notes.py` read and write the GGUF files and that of `llama-imatrix` — MIT License, Copyright (c) 2023-2026 The ggml authors (`runner/llama_cpp/LICENSE`). Five published methods are written from their papers, no file of any program being copied: the error of a weight carried on to the next ones, [GPTQ](https://arxiv.org/abs/2210.17323) (Frantar and others, 2022); the scale chosen by playing the rounding to its end, [Schur Replay](https://arxiv.org/abs/2609.36654) (2026); and the weights gone over again once all the others are rounded, by coordinate descent, [QuantEase](https://arxiv.org/abs/2309.01885) (Behdin and others, 2023); the scales of the blocks alone learnt at the end, as in the second phase of [EfficientQAT](https://arxiv.org/abs/2407.11062) (Chen and others, 2024), from the answers of the original, as in [distillation](https://arxiv.org/abs/1503.02531) (Hinton, Vinyals and Dean, 2015).
- `runner/models/birefnet.py` (0.6.573) is adapted from the model code of [BiRefNet](https://github.com/ZhengPeng7/BiRefNet) as published with its weights (`birefnet.py` of `ZhengPeng7/BiRefNet` on Hugging Face), its inference path only — MIT License, Copyright (c) 2024 ZhengPeng — with the Swin Transformer backbone that file carries, from [Swin Transformer](https://github.com/microsoft/Swin-Transformer) — MIT License, Copyright (c) 2021 Microsoft. It cuts the object of an image out of its background before TRELLIS (Zheng et al., « Bilateral Reference for High-Resolution Dichotomous Image Segmentation », CAAI AIR 2024).
- `rust/crates/axolithe-outils/src/plan.rs` (the work plan of the chat model, 20/12/2026) gives the model the description of the `todowrite` tool of [OpenCode](https://opencode.ai) (`todowrite.txt`, as shipped with OpenCode 2.4.5) and the summary it returns after each call — MIT License, Copyright the OpenCode authors. Changes: three states instead of four (no `cancelled`), and one line added (« Keep only one item `in_progress` at a time. »). No code of OpenCode is copied.
- `rust/crates/axolithe-outils/src/web/lire.rs` (reading a web page, 21/12/2026) gives the model the description and the parameters of the `webfetch` tool of [OpenCode](https://opencode.ai) (`packages/core/src/tool/plugin/webfetch.ts` of OpenCode 2.4.5), without « Use a more targeted tool when one is available. », its `Accept` headers and its error messages for an unsupported content type, a too large response and too many redirects — MIT License, Copyright (c) 2025 opencode. No code of OpenCode is copied.
- `rust/crates/axolithe-outils/src/web/chercher.rs` (searching the web, 21/12/2026) gives the model the description and the parameter of the `websearch` tool of [OpenCode](https://opencode.ai) 2.4.5 (`packages/core/src/tool/plugin/websearch.ts`), without « using the user's selected search integration », and the form of its results and its message when nothing is found — MIT License, Copyright (c) 2025 opencode. No code of OpenCode is copied.
- `rust/crates/axolithe-net/src/exa.rs` (searching the web through Exa without a key, 21/12/2026) follows the Exa client of [OpenCode](https://opencode.ai) 2.4.5 (`packages/core/src/plugin/websearch/exa.ts` and `mcp.ts`): the public MCP endpoint, the call of `web_search_exa` with 8 results, the reading of its results and of the response stream, its limits (25 s, 256 KiB) and its error messages — MIT License, Copyright (c) 2025 opencode. No code of OpenCode is copied.
- `rust/crates/axolithe-outils/src/sous_agent.rs` and `src/sous_agent/` (the sub-agents of the chat model, 21/12/2026) give the model the description of the `task` tool of [OpenCode](https://opencode.ai) (`task.txt` of OpenCode 1.19.6), the descriptions of its `general` and `explore` agents, the prompt of `explore` (`explore.txt`), the first line of a sub-agent and the form of its result (`<task id=… state=…><task_result>…`) — MIT License, Copyright (c) 2025 opencode. Changes: the sentence about background tasks removed (Axolithe always waits for its sub-agents), the two agent types listed in the description of `subagent_type`, the tools called by their names in Axolithe (`read`, `glob`, `grep`, `shell`, `task`), `explore` told about files and folders, not only code, and its shell only for commands that read. No code of OpenCode is copied.
- The file tools of the chat model (`rust/crates/axolithe-outils/`: reading, writing, editing, searching and running a command) take their names, their parameters and their wording after the built-in tools of [OpenCode](https://opencode.ai), as do the limits on the size of a result (`src/taille.rs`) and the way the passage to replace is found (`src/modifier/correspondances.rs`) — MIT License, Copyright (c) 2025 opencode. No code of OpenCode is copied.
- `rust/crates/axolithe-boucle/src/conduite/manque.rs` (what the chat model reads after a tool call that could not be read or was cut off, 24/12/2026) takes the sentences of [Mistral Vibe](https://github.com/mistralai/mistral-vibe) 3.2.9 (`harness/core/src/core/features/text_tool_call_recovery.rs` and `output_limit_recovery.rs`) and when they are said; `rust/crates/axolithe-outils/src/modifier/correspondances.rs` finds the closest passage after a missed edit in the way its `_sandbox_helper.py` describes (shared pieces of three characters, 60% at least) — Apache License 2.0, Copyright Mistral AI. No code of Mistral Vibe is copied; its `NOTICE` only covers a library of its Linux packages, which Axolithe does not use.
- `runner/models/gguf.py` reads the block quantisation of GGUF files after the layouts of [ggml](https://github.com/ggml-org/ggml), written again for PyTorch from their description — MIT License, Copyright (c) 2023-2024 The ggml authors.
- `public/layout-boxes.mjs` builds the layout prompt of MOSS Image after the user guide and the prompt enhancer skill of [MOSS-Image](https://github.com/OpenMOSS/MOSS-Image) — Apache License 2.0, Copyright the OpenMOSS Team.

### License of OpenCode

The texts and behaviours taken from OpenCode, listed above, are under the MIT License:

> MIT License
>
> Copyright (c) 2025 opencode
>
> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

No line of ComfyUI or of its custom nodes is copied: the Python engine was compared line by line with an installed ComfyUI and its nodes on 17 November 2026 (17 trivial lines alike out of 3,662, never two in a row).

Any future adaptation of MIT, BSD or Apache-2.0 code must be listed here with its copyright line and license, and an Apache-2.0 `NOTICE` file must be reproduced when one exists. GPL and AGPL code (including ComfyUI) cannot be included.

## Fonts included in this repository

The interface uses two fonts served by the application itself (`public/fonts/`), so the page loads nothing from the web. Each is licensed under the [SIL Open Font License 1.1](https://openfontlicense.org), whose full text sits beside it. Geist (version 1.800) and Geist Mono (version 1.701) are here as the latin and latin-ext subsets of their variable fonts, in WOFF2. The window of Axolithe carries copies of the two latin files in `rust/crates/axolithe-app/dist/fonts/`, with the same license texts.

| Font       | File                                                                             | Copyright                                                                                | License                      |
| ---------- | -------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- | ---------------------------- |
| Geist      | `public/fonts/Geist-latin.woff2`, `public/fonts/Geist-latin-ext.woff2`           | Copyright 2024 The Geist Project Authors (https://github.com/vercel/geist-font.git)      | OFL-1.1 (`OFL-Geist.txt`)     |
| Geist Mono | `public/fonts/GeistMono-latin.woff2`, `public/fonts/GeistMono-latin-ext.woff2`   | Copyright 2024 The Geist Project Authors (https://github.com/vercel/geist-font.git)      | OFL-1.1 (`OFL-GeistMono.txt`) |

## Images, icons and sounds included in this repository

None of them comes from a third party: the textures and marks of the interface (`public/assets/`), its icons (`public/favicon.*`, `public/apple-touch-icon.png`, `public/icon-512.png`), those of the window (`rust/crates/axolithe-app/icons/`, `dist/tramage-64.png`), the watermarks of the exports (`rust/crates/axolithe-media/filigranes/`, `public/assets/watermark-*.svg`) and the screenshots of `docs/captures/` are Axolithe's own. The small files under `rust/crates/axolithe-store/essais/ancien/` are made for the tests by `essais/fabriquer.mjs`.

## Libraries included in this repository

The grey maquette of a video in the Studio (0.6.548, `public/maquette.mjs`) is drawn with three.js, served by the application itself: the unmodified `build/three.module.min.js` of its npm release, never a dependency of `package.json`.

| Library  | File                                | Version | Copyright                                                 | License                    |
| -------- | ----------------------------------- | ------- | --------------------------------------------------------- | -------------------------- |
| three.js | `public/vendor/three.module.min.js` | 0.170.0 | Copyright © 2010-2024 three.js authors (https://threejs.org) | MIT (`public/vendor/three.LICENSE`) |
| KaTeX | `public/vendor/katex/katex.min.js`, `public/vendor/katex/katex.min.css` | 0.19.1 | Copyright (c) 2013-2020 Khan Academy and other contributors (https://katex.org) | MIT (`public/vendor/katex/katex.LICENSE`) |

The formulas of an answer (24/12/2026, `public/composants/formule.mjs`) are drawn with KaTeX, served by the application itself: the unmodified `dist/katex.min.js`, `dist/katex.min.css` and the twenty WOFF2 fonts of its npm release, never a dependency of `package.json`. The repository of these fonts (https://github.com/KaTeX/katex-fonts) carries the MIT license of Khan Academy, but each font declares the SIL Open Font License 1.1, with a second author: Axolithe follows what the fonts say.

| Fonts | Files | Copyright | License |
| ----- | ----- | --------- | ------- |
| KaTeX_AMS, KaTeX_Caligraphic, KaTeX_Fraktur, KaTeX_Main, KaTeX_Math, KaTeX_SansSerif, KaTeX_Script, KaTeX_Size1 to KaTeX_Size4, KaTeX_Typewriter | `public/vendor/katex/fonts/` (20 `.woff2` files) | Copyright (c) 2009-2010 Design Science, Inc.; Copyright (c) 2014-2018 Khan Academy | OFL-1.1 (`public/vendor/katex/fonts/OFL-KaTeX.txt`) |

## Texts a chat model reads while the Lab studies it

`rust/crates/axolithe-models/donnees/etude/textes.txt`, kept inside the program, holds 485 short extracts of texts that already existed. Each is cut at a line or a sentence and is otherwise unchanged, but for some schemas put in the form a model reads its tools in; they follow one another, each after a line that says its kind. The program gives them to the model to see which of its weights work, and shows them nowhere.

**Wikipedia**, 328 extracts in 24 languages, by the contributors of each article (named in its history, behind its link) — [Creative Commons Attribution-ShareAlike 4.0 International](https://creativecommons.org/licenses/by-sa/4.0/). These extracts stay under that license.

- English: [18th & Addison](https://en.wikipedia.org/wiki/18th_%26_Addison), [1919 French legislative election](https://en.wikipedia.org/wiki/1919_French_legislative_election), [24-pounder long gun](https://en.wikipedia.org/wiki/24-pounder_long_gun), [91st Air Division](https://en.wikipedia.org/wiki/91st_Air_Division), [Acacia (fraternity)](https://en.wikipedia.org/wiki/Acacia_(fraternity)), [Accidental Life](https://en.wikipedia.org/wiki/Accidental_Life), [Alex Weisman](https://en.wikipedia.org/wiki/Alex_Weisman), [Andrew, Duke of Slavonia](https://en.wikipedia.org/wiki/Andrew%2C_Duke_of_Slavonia), [Anna Abrikosova](https://en.wikipedia.org/wiki/Anna_Abrikosova), [Battle of Doire Leathan](https://en.wikipedia.org/wiki/Battle_of_Doire_Leathan), [Bola Ajibola](https://en.wikipedia.org/wiki/Bola_Ajibola), [Bristol Ten-seater](https://en.wikipedia.org/wiki/Bristol_Ten-seater), [Chyorny (inhabited locality)](https://en.wikipedia.org/wiki/Chyorny_(inhabited_locality)), [Democratic Centre (France)](https://en.wikipedia.org/wiki/Democratic_Centre_(France)), [Dennis Lotis](https://en.wikipedia.org/wiki/Dennis_Lotis), [Franklin Dodge](https://en.wikipedia.org/wiki/Franklin_Dodge), [Glossary of pinball terms](https://en.wikipedia.org/wiki/Glossary_of_pinball_terms), [Harrow Green](https://en.wikipedia.org/wiki/Harrow_Green), [Jatts in Golmaal](https://en.wikipedia.org/wiki/Jatts_in_Golmaal), [Jeremy Tambling](https://en.wikipedia.org/wiki/Jeremy_Tambling), [Johnny Witts](https://en.wikipedia.org/wiki/Johnny_Witts), [Kale (Welsh Roma)](https://en.wikipedia.org/wiki/Kale_(Welsh_Roma)), [Kamijo (musician)](https://en.wikipedia.org/wiki/Kamijo_(musician)), [Kay Baxter](https://en.wikipedia.org/wiki/Kay_Baxter), [Lauritta Onye](https://en.wikipedia.org/wiki/Lauritta_Onye), [Lawrence Anthony](https://en.wikipedia.org/wiki/Lawrence_Anthony), [Levente Molnár](https://en.wikipedia.org/wiki/Levente_Moln%C3%A1r), [Lisa Law](https://en.wikipedia.org/wiki/Lisa_Law), [List of Days of Our Lives characters (1980s)](https://en.wikipedia.org/wiki/List_of_Days_of_Our_Lives_characters_(1980s)), [List of Knight's Cross of the Iron Cross with Oak Leaves recipients (1940–1941)](https://en.wikipedia.org/wiki/List_of_Knight's_Cross_of_the_Iron_Cross_with_Oak_Leaves_recipients_(1940%E2%80%931941)), [List of butterflies of Kenya](https://en.wikipedia.org/wiki/List_of_butterflies_of_Kenya), [Lucas Pepys](https://en.wikipedia.org/wiki/Lucas_Pepys), [Mal Aspey](https://en.wikipedia.org/wiki/Mal_Aspey), [Marius Niculae](https://en.wikipedia.org/wiki/Marius_Niculae), [Marko Vešović (writer)](https://en.wikipedia.org/wiki/Marko_Ve%C5%A1ovi%C4%87_(writer)), [Napa River Flood Project](https://en.wikipedia.org/wiki/Napa_River_Flood_Project), [Organisation suisse d'aide aux réfugiés](https://en.wikipedia.org/wiki/Organisation_suisse_d'aide_aux_r%C3%A9fugi%C3%A9s), [Pray & Prey](https://en.wikipedia.org/wiki/Pray_%26_Prey), [Quantum nanoscience](https://en.wikipedia.org/wiki/Quantum_nanoscience), [Radha Stirling](https://en.wikipedia.org/wiki/Radha_Stirling), [Ramadas P. Shenoy](https://en.wikipedia.org/wiki/Ramadas_P._Shenoy), [RaptorX](https://en.wikipedia.org/wiki/RaptorX), [Relocatable buildings](https://en.wikipedia.org/wiki/Relocatable_buildings), [Roger E. Combs](https://en.wikipedia.org/wiki/Roger_E._Combs), [Ron Currie Jr.](https://en.wikipedia.org/wiki/Ron_Currie_Jr.), [Silent Action](https://en.wikipedia.org/wiki/Silent_Action), [Sincura](https://en.wikipedia.org/wiki/Sincura), [The Blues Busters](https://en.wikipedia.org/wiki/The_Blues_Busters), [The Broken (film)](https://en.wikipedia.org/wiki/The_Broken_(film)), [The Centre Cumbernauld](https://en.wikipedia.org/wiki/The_Centre_Cumbernauld), [The Town (2010 film)](https://en.wikipedia.org/wiki/The_Town_(2010_film)), [Traditional Berber religion](https://en.wikipedia.org/wiki/Traditional_Berber_religion), [USBWA Most Courageous Award](https://en.wikipedia.org/wiki/USBWA_Most_Courageous_Award), [What Made the Red Man Red?](https://en.wikipedia.org/wiki/What_Made_the_Red_Man_Red%3F), [Yamaha V50 (motorcycle)](https://en.wikipedia.org/wiki/Yamaha_V50_(motorcycle)), [YouCaring](https://en.wikipedia.org/wiki/YouCaring)
- French: [9 mm P.A.K.](https://fr.wikipedia.org/wiki/9_mm_P.A.K.), [Affaire Tichborne](https://fr.wikipedia.org/wiki/Affaire_Tichborne), [Alfa Romeo Arna](https://fr.wikipedia.org/wiki/Alfa_Romeo_Arna), [Aéroport de Lannion](https://fr.wikipedia.org/wiki/A%C3%A9roport_de_Lannion), [Bi Kidude](https://fr.wikipedia.org/wiki/Bi_Kidude), [Blizzard de 2013 aux États-Unis](https://fr.wikipedia.org/wiki/Blizzard_de_2013_aux_%C3%89tats-Unis), [Bow Wow](https://fr.wikipedia.org/wiki/Bow_Wow), [Boyd Merriman](https://fr.wikipedia.org/wiki/Boyd_Merriman), [Bruno Sulak](https://fr.wikipedia.org/wiki/Bruno_Sulak), [Captain Tsubasa: Rising Sun](https://fr.wikipedia.org/wiki/Captain_Tsubasa%3A_Rising_Sun), [Chris Pine](https://fr.wikipedia.org/wiki/Chris_Pine), [Chute du Krak des Chevaliers](https://fr.wikipedia.org/wiki/Chute_du_Krak_des_Chevaliers), [Château du Villard (Savoie)](https://fr.wikipedia.org/wiki/Ch%C3%A2teau_du_Villard_(Savoie)), [Don Quijote (chaîne de magasins)](https://fr.wikipedia.org/wiki/Don_Quijote_(cha%C3%AEne_de_magasins)), [Dont'a Hightower](https://fr.wikipedia.org/wiki/Dont'a_Hightower), [Droit de l'Union africaine](https://fr.wikipedia.org/wiki/Droit_de_l'Union_africaine), [EventScripts](https://fr.wikipedia.org/wiki/EventScripts), [Faits de Kaldor](https://fr.wikipedia.org/wiki/Faits_de_Kaldor), [Fanja Andriamanantena](https://fr.wikipedia.org/wiki/Fanja_Andriamanantena), [Fire Emblem Engage](https://fr.wikipedia.org/wiki/Fire_Emblem_Engage), [Free State of Jones](https://fr.wikipedia.org/wiki/Free_State_of_Jones), [IPhone 8](https://fr.wikipedia.org/wiki/IPhone_8), [IPhone X](https://fr.wikipedia.org/wiki/IPhone_X), [Jean Merlin](https://fr.wikipedia.org/wiki/Jean_Merlin), [Josephine Crowell](https://fr.wikipedia.org/wiki/Josephine_Crowell), [José María Hinojosa](https://fr.wikipedia.org/wiki/Jos%C3%A9_Mar%C3%ADa_Hinojosa), [Kim Consigny](https://fr.wikipedia.org/wiki/Kim_Consigny), [Les Nuits de Paris (livre)](https://fr.wikipedia.org/wiki/Les_Nuits_de_Paris_(livre)), [Lucien Jacques](https://fr.wikipedia.org/wiki/Lucien_Jacques), [Macabre (groupe)](https://fr.wikipedia.org/wiki/Macabre_(groupe)), [María José Ferrada](https://fr.wikipedia.org/wiki/Mar%C3%ADa_Jos%C3%A9_Ferrada), [Mind Games (chanson)](https://fr.wikipedia.org/wiki/Mind_Games_(chanson)), [Monique Antoine](https://fr.wikipedia.org/wiki/Monique_Antoine), [Mont Snowdon (pays de Galles)](https://fr.wikipedia.org/wiki/Mont_Snowdon_(pays_de_Galles)), [Métalinguistique](https://fr.wikipedia.org/wiki/M%C3%A9talinguistique), [Métalinguistique (psychologie)](https://fr.wikipedia.org/wiki/M%C3%A9talinguistique_(psychologie)), [Méthode Suzuki](https://fr.wikipedia.org/wiki/M%C3%A9thode_Suzuki), [Oussama Darfalou](https://fr.wikipedia.org/wiki/Oussama_Darfalou), [Partenariat mondial de l'eau](https://fr.wikipedia.org/wiki/Partenariat_mondial_de_l'eau), [Parti libéral](https://fr.wikipedia.org/wiki/Parti_lib%C3%A9ral), [Que ma joie demeure !](https://fr.wikipedia.org/wiki/Que_ma_joie_demeure_!), [Quentin Voeltzel](https://fr.wikipedia.org/wiki/Quentin_Voeltzel), [Rock Goddess](https://fr.wikipedia.org/wiki/Rock_Goddess), [Rosario María Gutiérrez Eskildsen](https://fr.wikipedia.org/wiki/Rosario_Mar%C3%ADa_Guti%C3%A9rrez_Eskildsen), [Saisunee Jana](https://fr.wikipedia.org/wiki/Saisunee_Jana), [Septembre 2018](https://fr.wikipedia.org/wiki/Septembre_2018), [State Hospital](https://fr.wikipedia.org/wiki/State_Hospital), [Stations d'épuration d'Årsta](https://fr.wikipedia.org/wiki/Stations_d'%C3%A9puration_d'%C3%85rsta), [Steven Yeun](https://fr.wikipedia.org/wiki/Steven_Yeun), [Sémigalie](https://fr.wikipedia.org/wiki/S%C3%A9migalie), [Temple expiatoire du Christ-Roi](https://fr.wikipedia.org/wiki/Temple_expiatoire_du_Christ-Roi), [Thohanbwa](https://fr.wikipedia.org/wiki/Thohanbwa), [Triangulation](https://fr.wikipedia.org/wiki/Triangulation), [Union sportive L'Isle-Jourdain](https://fr.wikipedia.org/wiki/Union_sportive_L'Isle-Jourdain), [Walmaster Xe](https://fr.wikipedia.org/wiki/Walmaster_Xe), [Wassmer](https://fr.wikipedia.org/wiki/Wassmer)
- ar: [بيدرو داميانو](https://ar.wikipedia.org/wiki/%D8%A8%D9%8A%D8%AF%D8%B1%D9%88_%D8%AF%D8%A7%D9%85%D9%8A%D8%A7%D9%86%D9%88), [دوق برابانت](https://ar.wikipedia.org/wiki/%D8%AF%D9%88%D9%82_%D8%A8%D8%B1%D8%A7%D8%A8%D8%A7%D9%86%D8%AA), [عبد المجيد وارث](https://ar.wikipedia.org/wiki/%D8%B9%D8%A8%D8%AF_%D8%A7%D9%84%D9%85%D8%AC%D9%8A%D8%AF_%D9%88%D8%A7%D8%B1%D8%AB), [غاليليو (مسبار فضائي)](https://ar.wikipedia.org/wiki/%D8%BA%D8%A7%D9%84%D9%8A%D9%84%D9%8A%D9%88_(%D9%85%D8%B3%D8%A8%D8%A7%D8%B1_%D9%81%D8%B6%D8%A7%D8%A6%D9%8A)), [كولونيا (فيلم)](https://ar.wikipedia.org/wiki/%D9%83%D9%88%D9%84%D9%88%D9%86%D9%8A%D8%A7_(%D9%81%D9%8A%D9%84%D9%85)), [الحزب السوري القومي الاجتماعي](https://ar.wikipedia.org/wiki/%D8%A7%D9%84%D8%AD%D8%B2%D8%A8_%D8%A7%D9%84%D8%B3%D9%88%D8%B1%D9%8A_%D8%A7%D9%84%D9%82%D9%88%D9%85%D9%8A_%D8%A7%D9%84%D8%A7%D8%AC%D8%AA%D9%85%D8%A7%D8%B9%D9%8A), [عبد الله صوفان القدومي](https://ar.wikipedia.org/wiki/%D8%B9%D8%A8%D8%AF_%D8%A7%D9%84%D9%84%D9%87_%D8%B5%D9%88%D9%81%D8%A7%D9%86_%D8%A7%D9%84%D9%82%D8%AF%D9%88%D9%85%D9%8A), [متحف الأحياء القديمة (كولومبيا)](https://ar.wikipedia.org/wiki/%D9%85%D8%AA%D8%AD%D9%81_%D8%A7%D9%84%D8%A3%D8%AD%D9%8A%D8%A7%D8%A1_%D8%A7%D9%84%D9%82%D8%AF%D9%8A%D9%85%D8%A9_%28%D9%83%D9%88%D9%84%D9%88%D9%85%D8%A8%D9%8A%D8%A7%29), [وزارة التعليم (السعودية)](https://ar.wikipedia.org/wiki/%D9%88%D8%B2%D8%A7%D8%B1%D8%A9_%D8%A7%D9%84%D8%AA%D8%B9%D9%84%D9%8A%D9%85_%28%D8%A7%D9%84%D8%B3%D8%B9%D9%88%D8%AF%D9%8A%D8%A9%29), [جبهة شعبية](https://ar.wikipedia.org/wiki/%D8%AC%D8%A8%D9%87%D8%A9_%D8%B4%D8%B9%D8%A8%D9%8A%D8%A9), [لي جونغ جاي](https://ar.wikipedia.org/wiki/%D9%84%D9%8A_%D8%AC%D9%88%D9%86%D8%BA_%D8%AC%D8%A7%D9%8A), [ريجيتي للحوسبة](https://ar.wikipedia.org/wiki/%D8%B1%D9%8A%D8%AC%D9%8A%D8%AA%D9%8A_%D9%84%D9%84%D8%AD%D9%88%D8%B3%D8%A8%D8%A9), [أيت إيعزة](https://ar.wikipedia.org/wiki/%D8%A3%D9%8A%D8%AA_%D8%A5%D9%8A%D8%B9%D8%B2%D8%A9), [خيسوس إيفاريستو كاسارييغو فيرنانديز نورييغا](https://ar.wikipedia.org/wiki/%D8%AE%D9%8A%D8%B3%D9%88%D8%B3_%D8%A5%D9%8A%D9%81%D8%A7%D8%B1%D9%8A%D8%B3%D8%AA%D9%88_%D9%83%D8%A7%D8%B3%D8%A7%D8%B1%D9%8A%D9%8A%D8%BA%D9%88_%D9%81%D9%8A%D8%B1%D9%86%D8%A7%D9%86%D8%AF%D9%8A%D8%B2_%D9%86%D9%88%D8%B1%D9%8A%D9%8A%D8%BA%D8%A7)
- cs: [7. Republika](https://cs.wikipedia.org/wiki/7._Republika), [César pro nejlepší adaptaci](https://cs.wikipedia.org/wiki/C%C3%A9sar_pro_nejlep%C5%A1%C3%AD_adaptaci), [Rudolf Jindrák](https://cs.wikipedia.org/wiki/Rudolf_Jindr%C3%A1k), [Stanislav Malina](https://cs.wikipedia.org/wiki/Stanislav_Malina), [Zápasnická trojkoruna](https://cs.wikipedia.org/wiki/Z%C3%A1pasnick%C3%A1_trojkoruna)
- de: [Diem (Internetwährung)](https://de.wikipedia.org/wiki/Diem_(Internetw%C3%A4hrung)), [Eisenbahnunfall von Lagny](https://de.wikipedia.org/wiki/Eisenbahnunfall_von_Lagny), [Kabinett Dionne III](https://de.wikipedia.org/wiki/Kabinett_Dionne_III), [Odair Hellmann](https://de.wikipedia.org/wiki/Odair_Hellmann), [Polizeiruf 110: Der Hinterhalt](https://de.wikipedia.org/wiki/Polizeiruf_110%3A_Der_Hinterhalt), [Napoleon III.](https://de.wikipedia.org/wiki/Napoleon_III.), [Burg Landskron (Vorpommern)](https://de.wikipedia.org/wiki/Burg_Landskron_%28Vorpommern%29), [Karl-Michael Vogler](https://de.wikipedia.org/wiki/Karl-Michael_Vogler), [Orsanmichele](https://de.wikipedia.org/wiki/Orsanmichele), [Islamischer Kalender](https://de.wikipedia.org/wiki/Islamischer_Kalender), [Gruft](https://de.wikipedia.org/wiki/Gruft), [Evangelisch-reformierte Landeskirche des Kantons Zürich](https://de.wikipedia.org/wiki/Evangelisch-reformierte_Landeskirche_des_Kantons_Z%C3%BCrich), [Färöische Fußballmeisterschaft 1996](https://de.wikipedia.org/wiki/F%C3%A4r%C3%B6ische_Fu%C3%9Fballmeisterschaft_1996), [Wappen Argentiniens](https://de.wikipedia.org/wiki/Wappen_Argentiniens)
- el: [Βουλευτής](https://el.wikipedia.org/wiki/%CE%92%CE%BF%CF%85%CE%BB%CE%B5%CF%85%CF%84%CE%AE%CF%82), [Γιαν φαν Χόισουμ](https://el.wikipedia.org/wiki/%CE%93%CE%B9%CE%B1%CE%BD_%CF%86%CE%B1%CE%BD_%CE%A7%CF%8C%CE%B9%CF%83%CE%BF%CF%85%CE%BC), [Η κλέφτρα κίσσα](https://el.wikipedia.org/wiki/%CE%97_%CE%BA%CE%BB%CE%AD%CF%86%CF%84%CF%81%CE%B1_%CE%BA%CE%AF%CF%83%CF%83%CE%B1), [Ο δασκαλάκος ήταν λεβεντιά](https://el.wikipedia.org/wiki/%CE%9F_%CE%B4%CE%B1%CF%83%CE%BA%CE%B1%CE%BB%CE%AC%CE%BA%CE%BF%CF%82_%CE%AE%CF%84%CE%B1%CE%BD_%CE%BB%CE%B5%CE%B2%CE%B5%CE%BD%CF%84%CE%B9%CE%AC), [Χέντρικ Μάρτενσοον Σοργκ](https://el.wikipedia.org/wiki/%CE%A7%CE%AD%CE%BD%CF%84%CF%81%CE%B9%CE%BA_%CE%9C%CE%AC%CF%81%CF%84%CE%B5%CE%BD%CF%83%CE%BF%CE%BF%CE%BD_%CE%A3%CE%BF%CF%81%CE%B3%CE%BA)
- es: [Corte de los Milagros](https://es.wikipedia.org/wiki/Corte_de_los_Milagros), [Miren Iza](https://es.wikipedia.org/wiki/Miren_Iza), [Real Fábrica de Hojalata de San Miguel](https://es.wikipedia.org/wiki/Real_F%C3%A1brica_de_Hojalata_de_San_Miguel), [Todelar Radio](https://es.wikipedia.org/wiki/Todelar_Radio), [Trillayo](https://es.wikipedia.org/wiki/Trillayo), [Compuesto químico](https://es.wikipedia.org/wiki/Compuesto_qu%C3%ADmico), [Zuo Zhuan](https://es.wikipedia.org/wiki/Zuo_Zhuan), [Alejandro Calva](https://es.wikipedia.org/wiki/Alejandro_Calva), [Xosé Antonio Neira Cruz](https://es.wikipedia.org/wiki/Xos%C3%A9_Antonio_Neira_Cruz), [Andrew Jackson](https://es.wikipedia.org/wiki/Andrew_Jackson), [Barrio de Arriba (Riotuerto)](https://es.wikipedia.org/wiki/Barrio_de_Arriba_%28Riotuerto%29), [José Álvarez Junco](https://es.wikipedia.org/wiki/Jos%C3%A9_%C3%81lvarez_Junco), [Fabián Alarcón](https://es.wikipedia.org/wiki/Fabi%C3%A1n_Alarc%C3%B3n), [La ventana (álbum)](https://es.wikipedia.org/wiki/La_ventana_%28%C3%A1lbum%29)
- fa: [آنتونیو باتسینی](https://fa.wikipedia.org/wiki/%D8%A2%D9%86%D8%AA%D9%88%D9%86%DB%8C%D9%88_%D8%A8%D8%A7%D8%AA%D8%B3%DB%8C%D9%86%DB%8C), [آیفون ایکس](https://fa.wikipedia.org/wiki/%D8%A2%DB%8C%D9%81%D9%88%D9%86_%D8%A7%DB%8C%DA%A9%D8%B3), [تاشکورگان](https://fa.wikipedia.org/wiki/%D8%AA%D8%A7%D8%B4%DA%A9%D9%88%D8%B1%DA%AF%D8%A7%D9%86), [مهرزنی](https://fa.wikipedia.org/wiki/%D9%85%D9%87%D8%B1%D8%B2%D9%86%DB%8C), [کانون‌های دانشجویی](https://fa.wikipedia.org/wiki/%DA%A9%D8%A7%D9%86%D9%88%D9%86%E2%80%8C%D9%87%D8%A7%DB%8C_%D8%AF%D8%A7%D9%86%D8%B4%D8%AC%D9%88%DB%8C%DB%8C)
- he: [Id Tech 6](https://he.wikipedia.org/wiki/Id_Tech_6), [ג'ויס קארי](https://he.wikipedia.org/wiki/%D7%92'%D7%95%D7%99%D7%A1_%D7%A7%D7%90%D7%A8%D7%99), [גייל וות'רס](https://he.wikipedia.org/wiki/%D7%92%D7%99%D7%99%D7%9C_%D7%95%D7%95%D7%AA'%D7%A8%D7%A1), [ויליאם פוסי סילבה](https://he.wikipedia.org/wiki/%D7%95%D7%99%D7%9C%D7%99%D7%90%D7%9D_%D7%A4%D7%95%D7%A1%D7%99_%D7%A1%D7%99%D7%9C%D7%91%D7%94), [משאל העם במצרים (1956)](https://he.wikipedia.org/wiki/%D7%9E%D7%A9%D7%90%D7%9C_%D7%94%D7%A2%D7%9D_%D7%91%D7%9E%D7%A6%D7%A8%D7%99%D7%9D_(1956))
- hi: [जुताई](https://hi.wikipedia.org/wiki/%E0%A4%9C%E0%A5%81%E0%A4%A4%E0%A4%BE%E0%A4%88), [ट्युबिन्गन](https://hi.wikipedia.org/wiki/%E0%A4%9F%E0%A5%8D%E0%A4%AF%E0%A5%81%E0%A4%AC%E0%A4%BF%E0%A4%A8%E0%A5%8D%E0%A4%97%E0%A4%A8), [नंद चतुर्वेदी](https://hi.wikipedia.org/wiki/%E0%A4%A8%E0%A4%82%E0%A4%A6_%E0%A4%9A%E0%A4%A4%E0%A5%81%E0%A4%B0%E0%A5%8D%E0%A4%B5%E0%A5%87%E0%A4%A6%E0%A5%80), [बाक (असमिया लोककथा)](https://hi.wikipedia.org/wiki/%E0%A4%AC%E0%A4%BE%E0%A4%95_(%E0%A4%85%E0%A4%B8%E0%A4%AE%E0%A4%BF%E0%A4%AF%E0%A4%BE_%E0%A4%B2%E0%A5%8B%E0%A4%95%E0%A4%95%E0%A4%A5%E0%A4%BE)), [भोज राज](https://hi.wikipedia.org/wiki/%E0%A4%AD%E0%A5%8B%E0%A4%9C_%E0%A4%B0%E0%A4%BE%E0%A4%9C)
- id: [Ami Koshimizu](https://id.wikipedia.org/wiki/Ami_Koshimizu), [Bayangan Bumi](https://id.wikipedia.org/wiki/Bayangan_Bumi), [Margat](https://id.wikipedia.org/wiki/Margat), [Stranger Things](https://id.wikipedia.org/wiki/Stranger_Things), [Tari Ende Lio](https://id.wikipedia.org/wiki/Tari_Ende_Lio)
- it: [Ducks: due anni nelle sabbie bituminose](https://it.wikipedia.org/wiki/Ducks%3A_due_anni_nelle_sabbie_bituminose), [Keşkek](https://it.wikipedia.org/wiki/Ke%C5%9Fkek), [La storia di Lisey (miniserie televisiva)](https://it.wikipedia.org/wiki/La_storia_di_Lisey_(miniserie_televisiva)), [Taranto Football Club 1927 2021-2022](https://it.wikipedia.org/wiki/Taranto_Football_Club_1927_2021-2022), [The Colgate Comedy Hour](https://it.wikipedia.org/wiki/The_Colgate_Comedy_Hour), [Drow](https://it.wikipedia.org/wiki/Drow), [Peter Fonda](https://it.wikipedia.org/wiki/Peter_Fonda), [Elvin Jones](https://it.wikipedia.org/wiki/Elvin_Jones), [Magnus II di Norvegia](https://it.wikipedia.org/wiki/Magnus_II_di_Norvegia), [La città incantata](https://it.wikipedia.org/wiki/La_citt%C3%A0_incantata), [Christine - La macchina infernale (romanzo)](https://it.wikipedia.org/wiki/Christine_-_La_macchina_infernale_%28romanzo%29), [Armata della Repubblica di Bosnia ed Erzegovina](https://it.wikipedia.org/wiki/Armata_della_Repubblica_di_Bosnia_ed_Erzegovina), [Monetazione del Picenum](https://it.wikipedia.org/wiki/Monetazione_del_Picenum), [Consorzio Suonatori Indipendenti](https://it.wikipedia.org/wiki/Consorzio_Suonatori_Indipendenti)
- ja: [カンボ (カメラ)](https://ja.wikipedia.org/wiki/%E3%82%AB%E3%83%B3%E3%83%9C_(%E3%82%AB%E3%83%A1%E3%83%A9)), [トーホー](https://ja.wikipedia.org/wiki/%E3%83%88%E3%83%BC%E3%83%9B%E3%83%BC), [ノキシノブ](https://ja.wikipedia.org/wiki/%E3%83%8E%E3%82%AD%E3%82%B7%E3%83%8E%E3%83%96), [家格](https://ja.wikipedia.org/wiki/%E5%AE%B6%E6%A0%BC), [野島埼灯台](https://ja.wikipedia.org/wiki/%E9%87%8E%E5%B3%B6%E5%9F%BC%E7%81%AF%E5%8F%B0), [転車台](https://ja.wikipedia.org/wiki/%E8%BB%A2%E8%BB%8A%E5%8F%B0), [電動バイク](https://ja.wikipedia.org/wiki/%E9%9B%BB%E5%8B%95%E3%83%90%E3%82%A4%E3%82%AF), [村八分](https://ja.wikipedia.org/wiki/%E6%9D%91%E5%85%AB%E5%88%86), [奈良県立大宇陀高等学校](https://ja.wikipedia.org/wiki/%E5%A5%88%E8%89%AF%E7%9C%8C%E7%AB%8B%E5%A4%A7%E5%AE%87%E9%99%80%E9%AB%98%E7%AD%89%E5%AD%A6%E6%A0%A1), [ブシドーブレード](https://ja.wikipedia.org/wiki/%E3%83%96%E3%82%B7%E3%83%89%E3%83%BC%E3%83%96%E3%83%AC%E3%83%BC%E3%83%89), [村井仁](https://ja.wikipedia.org/wiki/%E6%9D%91%E4%BA%95%E4%BB%81), [皆実町六丁目停留場](https://ja.wikipedia.org/wiki/%E7%9A%86%E5%AE%9F%E7%94%BA%E5%85%AD%E4%B8%81%E7%9B%AE%E5%81%9C%E7%95%99%E5%A0%B4), [徐福](https://ja.wikipedia.org/wiki/%E5%BE%90%E7%A6%8F), [玉名駅](https://ja.wikipedia.org/wiki/%E7%8E%89%E5%90%8D%E9%A7%85)
- ko: [교황 니콜라오 4세](https://ko.wikipedia.org/wiki/%EA%B5%90%ED%99%A9_%EB%8B%88%EC%BD%9C%EB%9D%BC%EC%98%A4_4%EC%84%B8), [나일 해전](https://ko.wikipedia.org/wiki/%EB%82%98%EC%9D%BC_%ED%95%B4%EC%A0%84), [신흥무관학교](https://ko.wikipedia.org/wiki/%EC%8B%A0%ED%9D%A5%EB%AC%B4%EA%B4%80%ED%95%99%EA%B5%90), [뉴 스트레이츠 타임스](https://ko.wikipedia.org/wiki/%EB%89%B4_%EC%8A%A4%ED%8A%B8%EB%A0%88%EC%9D%B4%EC%B8%A0_%ED%83%80%EC%9E%84%EC%8A%A4), [이태진](https://ko.wikipedia.org/wiki/%EC%9D%B4%ED%83%9C%EC%A7%84), [홍콩의 보수주의](https://ko.wikipedia.org/wiki/%ED%99%8D%EC%BD%A9%EC%9D%98_%EB%B3%B4%EC%88%98%EC%A3%BC%EC%9D%98), [최부](https://ko.wikipedia.org/wiki/%EC%B5%9C%EB%B6%80), [혼마 마사하루](https://ko.wikipedia.org/wiki/%ED%98%BC%EB%A7%88_%EB%A7%88%EC%82%AC%ED%95%98%EB%A3%A8), [제너럴 다이내믹스 F-111 아드바크](https://ko.wikipedia.org/wiki/%EC%A0%9C%EB%84%88%EB%9F%B4_%EB%8B%A4%EC%9D%B4%EB%82%B4%EB%AF%B9%EC%8A%A4_F-111_%EC%95%84%EB%93%9C%EB%B0%94%ED%81%AC)
- nl: [Adriano di Castello](https://nl.wikipedia.org/wiki/Adriano_di_Castello), [Chassékerk](https://nl.wikipedia.org/wiki/Chass%C3%A9kerk), [Decet Romanum Pontificem (1521)](https://nl.wikipedia.org/wiki/Decet_Romanum_Pontificem_(1521)), [Eogyrinus](https://nl.wikipedia.org/wiki/Eogyrinus), [Exsurge Domine](https://nl.wikipedia.org/wiki/Exsurge_Domine), [Via ferrata](https://nl.wikipedia.org/wiki/Via_ferrata), [M3 (metro van Kopenhagen)](https://nl.wikipedia.org/wiki/M3_%28metro_van_Kopenhagen%29), [Mathieu Geelen](https://nl.wikipedia.org/wiki/Mathieu_Geelen), [Hiaatdelging](https://nl.wikipedia.org/wiki/Hiaatdelging), [De Da Vinci Code (boek)](https://nl.wikipedia.org/wiki/De_Da_Vinci_Code_%28boek%29), [Josip Weber](https://nl.wikipedia.org/wiki/Josip_Weber), [Luk Van Soom](https://nl.wikipedia.org/wiki/Luk_Van_Soom), [Andrij Hovorov](https://nl.wikipedia.org/wiki/Andrij_Hovorov), [Myra (plaats)](https://nl.wikipedia.org/wiki/Myra_%28plaats%29)
- pl: [Bitwa o Manado](https://pl.wikipedia.org/wiki/Bitwa_o_Manado), [Aleksander Żywiecki](https://pl.wikipedia.org/wiki/Aleksander_%C5%BBywiecki), [Głogówek (gmina)](https://pl.wikipedia.org/wiki/G%C5%82og%C3%B3wek_%28gmina%29), [Skorzeszyce](https://pl.wikipedia.org/wiki/Skorzeszyce), [Pawian](https://pl.wikipedia.org/wiki/Pawian), [Toto Cup](https://pl.wikipedia.org/wiki/Toto_Cup), [Gwiazda Bydgoszcz](https://pl.wikipedia.org/wiki/Gwiazda_Bydgoszcz), [Pokolgép](https://pl.wikipedia.org/wiki/Pokolg%C3%A9p), [Punktoza](https://pl.wikipedia.org/wiki/Punktoza)
- pt: [Cibelle](https://pt.wikipedia.org/wiki/Cibelle), [Escola Artística de Soares dos Reis](https://pt.wikipedia.org/wiki/Escola_Art%C3%ADstica_de_Soares_dos_Reis), [Life Is Wild](https://pt.wikipedia.org/wiki/Life_Is_Wild), [Lil Xan](https://pt.wikipedia.org/wiki/Lil_Xan), [Memória imunológica](https://pt.wikipedia.org/wiki/Mem%C3%B3ria_imunol%C3%B3gica), [Surrey](https://pt.wikipedia.org/wiki/Surrey), [Sistema APG III](https://pt.wikipedia.org/wiki/Sistema_APG_III), [Santo Amaro (Bahia)](https://pt.wikipedia.org/wiki/Santo_Amaro_%28Bahia%29), [Henry Bennet](https://pt.wikipedia.org/wiki/Henry_Bennet), [Jessie Redmon Fauset](https://pt.wikipedia.org/wiki/Jessie_Redmon_Fauset), [Revista do Museu Paulista](https://pt.wikipedia.org/wiki/Revista_do_Museu_Paulista), [Mário Neves](https://pt.wikipedia.org/wiki/M%C3%A1rio_Neves), [Problema de valor inicial](https://pt.wikipedia.org/wiki/Problema_de_valor_inicial), [Monster Hunter Rise](https://pt.wikipedia.org/wiki/Monster_Hunter_Rise)
- ru: [Герб Русского воеводства](https://ru.wikipedia.org/wiki/%D0%93%D0%B5%D1%80%D0%B1_%D0%A0%D1%83%D1%81%D1%81%D0%BA%D0%BE%D0%B3%D0%BE_%D0%B2%D0%BE%D0%B5%D0%B2%D0%BE%D0%B4%D1%81%D1%82%D0%B2%D0%B0), [Залеский, Александр](https://ru.wikipedia.org/wiki/%D0%97%D0%B0%D0%BB%D0%B5%D1%81%D0%BA%D0%B8%D0%B9%2C_%D0%90%D0%BB%D0%B5%D0%BA%D1%81%D0%B0%D0%BD%D0%B4%D1%80), [Рид, Огден](https://ru.wikipedia.org/wiki/%D0%A0%D0%B8%D0%B4%2C_%D0%9E%D0%B3%D0%B4%D0%B5%D0%BD), [Ханила](https://ru.wikipedia.org/wiki/%D0%A5%D0%B0%D0%BD%D0%B8%D0%BB%D0%B0), [Эфендизаде, Ровшан-бек](https://ru.wikipedia.org/wiki/%D0%AD%D1%84%D0%B5%D0%BD%D0%B4%D0%B8%D0%B7%D0%B0%D0%B4%D0%B5%2C_%D0%A0%D0%BE%D0%B2%D1%88%D0%B0%D0%BD-%D0%B1%D0%B5%D0%BA), [Клавесин](https://ru.wikipedia.org/wiki/%D0%9A%D0%BB%D0%B0%D0%B2%D0%B5%D1%81%D0%B8%D0%BD), [Убийство Анны Политковской](https://ru.wikipedia.org/wiki/%D0%A3%D0%B1%D0%B8%D0%B9%D1%81%D1%82%D0%B2%D0%BE_%D0%90%D0%BD%D0%BD%D1%8B_%D0%9F%D0%BE%D0%BB%D0%B8%D1%82%D0%BA%D0%BE%D0%B2%D1%81%D0%BA%D0%BE%D0%B9), [Демчог, Вадим Викторович](https://ru.wikipedia.org/wiki/%D0%94%D0%B5%D0%BC%D1%87%D0%BE%D0%B3,_%D0%92%D0%B0%D0%B4%D0%B8%D0%BC_%D0%92%D0%B8%D0%BA%D1%82%D0%BE%D1%80%D0%BE%D0%B2%D0%B8%D1%87), [Музыкальная рабочая станция](https://ru.wikipedia.org/wiki/%D0%9C%D1%83%D0%B7%D1%8B%D0%BA%D0%B0%D0%BB%D1%8C%D0%BD%D0%B0%D1%8F_%D1%80%D0%B0%D0%B1%D0%BE%D1%87%D0%B0%D1%8F_%D1%81%D1%82%D0%B0%D0%BD%D1%86%D0%B8%D1%8F), [Карин, Ерлан Тынымбайулы](https://ru.wikipedia.org/wiki/%D0%9A%D0%B0%D1%80%D0%B8%D0%BD,_%D0%95%D1%80%D0%BB%D0%B0%D0%BD_%D0%A2%D1%8B%D0%BD%D1%8B%D0%BC%D0%B1%D0%B0%D0%B9%D1%83%D0%BB%D1%8B), [Тамбовка (Кировский район)](https://ru.wikipedia.org/wiki/%D0%A2%D0%B0%D0%BC%D0%B1%D0%BE%D0%B2%D0%BA%D0%B0_%28%D0%9A%D0%B8%D1%80%D0%BE%D0%B2%D1%81%D0%BA%D0%B8%D0%B9_%D1%80%D0%B0%D0%B9%D0%BE%D0%BD%29), [Герб Нижнего Новгорода](https://ru.wikipedia.org/wiki/%D0%93%D0%B5%D1%80%D0%B1_%D0%9D%D0%B8%D0%B6%D0%BD%D0%B5%D0%B3%D0%BE_%D0%9D%D0%BE%D0%B2%D0%B3%D0%BE%D1%80%D0%BE%D0%B4%D0%B0), [Робсон, Флора](https://ru.wikipedia.org/wiki/%D0%A0%D0%BE%D0%B1%D1%81%D0%BE%D0%BD,_%D0%A4%D0%BB%D0%BE%D1%80%D0%B0), [Цепной мост (Будапешт)](https://ru.wikipedia.org/wiki/%D0%A6%D0%B5%D0%BF%D0%BD%D0%BE%D0%B9_%D0%BC%D0%BE%D1%81%D1%82_%28%D0%91%D1%83%D0%B4%D0%B0%D0%BF%D0%B5%D1%88%D1%82%29)
- sv: [Bileams Åsna](https://sv.wikipedia.org/wiki/Bileams_%C3%85sna), [Karolinska Institutets aula](https://sv.wikipedia.org/wiki/Karolinska_Institutets_aula), [Ohikkoshi](https://sv.wikipedia.org/wiki/Ohikkoshi), [Sout El-Hob Records](https://sv.wikipedia.org/wiki/Sout_El-Hob_Records), [Tyler Perry](https://sv.wikipedia.org/wiki/Tyler_Perry)
- th: [ฉันต้องคิดถึงเธอแบบไหน](https://th.wikipedia.org/wiki/%E0%B8%89%E0%B8%B1%E0%B8%99%E0%B8%95%E0%B9%89%E0%B8%AD%E0%B8%87%E0%B8%84%E0%B8%B4%E0%B8%94%E0%B8%96%E0%B8%B6%E0%B8%87%E0%B9%80%E0%B8%98%E0%B8%AD%E0%B9%81%E0%B8%9A%E0%B8%9A%E0%B9%84%E0%B8%AB%E0%B8%99), [บรี ลาร์สัน](https://th.wikipedia.org/wiki/%E0%B8%9A%E0%B8%A3%E0%B8%B5_%E0%B8%A5%E0%B8%B2%E0%B8%A3%E0%B9%8C%E0%B8%AA%E0%B8%B1%E0%B8%99), [มหาวิทยาลัยการกีฬาแห่งชาติ วิทยาเขตอุดรธานี](https://th.wikipedia.org/wiki/%E0%B8%A1%E0%B8%AB%E0%B8%B2%E0%B8%A7%E0%B8%B4%E0%B8%97%E0%B8%A2%E0%B8%B2%E0%B8%A5%E0%B8%B1%E0%B8%A2%E0%B8%81%E0%B8%B2%E0%B8%A3%E0%B8%81%E0%B8%B5%E0%B8%AC%E0%B8%B2%E0%B9%81%E0%B8%AB%E0%B9%88%E0%B8%87%E0%B8%8A%E0%B8%B2%E0%B8%95%E0%B8%B4_%E0%B8%A7%E0%B8%B4%E0%B8%97%E0%B8%A2%E0%B8%B2%E0%B9%80%E0%B8%82%E0%B8%95%E0%B8%AD%E0%B8%B8%E0%B8%94%E0%B8%A3%E0%B8%98%E0%B8%B2%E0%B8%99%E0%B8%B5), [วิกเตอร์ เมาซุล](https://th.wikipedia.org/wiki/%E0%B8%A7%E0%B8%B4%E0%B8%81%E0%B9%80%E0%B8%95%E0%B8%AD%E0%B8%A3%E0%B9%8C_%E0%B9%80%E0%B8%A1%E0%B8%B2%E0%B8%8B%E0%B8%B8%E0%B8%A5), [โทชิอากิ นิชิโอกะ](https://th.wikipedia.org/wiki/%E0%B9%82%E0%B8%97%E0%B8%8A%E0%B8%B4%E0%B8%AD%E0%B8%B2%E0%B8%81%E0%B8%B4_%E0%B8%99%E0%B8%B4%E0%B8%8A%E0%B8%B4%E0%B9%82%E0%B8%AD%E0%B8%81%E0%B8%B0)
- tr: [Serseri Mayın (albüm)](https://tr.wikipedia.org/wiki/Serseri_May%C4%B1n_%28alb%C3%BCm%29), [Change (Taylor Swift şarkısı)](https://tr.wikipedia.org/wiki/Change_%28Taylor_Swift_%C5%9Fark%C4%B1s%C4%B1%29), [Brandenburg Altın Sahili](https://tr.wikipedia.org/wiki/Brandenburg_Alt%C4%B1n_Sahili), [Araf](https://tr.wikipedia.org/wiki/Araf), [Suriye-SDG çatışması (2025-2026)](https://tr.wikipedia.org/wiki/Suriye-SDG_%C3%A7at%C4%B1%C5%9Fmas%C4%B1_%282025-2026%29), [Sovyetler Birliği tarihi](https://tr.wikipedia.org/wiki/Sovyetler_Birli%C4%9Fi_tarihi), [Microsoft Lumia 950](https://tr.wikipedia.org/wiki/Microsoft_Lumia_950), [Ahmet Tevfik Okday](https://tr.wikipedia.org/wiki/Ahmet_Tevfik_Okday), [Defans](https://tr.wikipedia.org/wiki/Defans)
- uk: [Балагурак Іван Васильович](https://uk.wikipedia.org/wiki/%D0%91%D0%B0%D0%BB%D0%B0%D0%B3%D1%83%D1%80%D0%B0%D0%BA_%D0%86%D0%B2%D0%B0%D0%BD_%D0%92%D0%B0%D1%81%D0%B8%D0%BB%D1%8C%D0%BE%D0%B2%D0%B8%D1%87), [Гібер-Спрінгс](https://uk.wikipedia.org/wiki/%D0%93%D1%96%D0%B1%D0%B5%D1%80-%D0%A1%D0%BF%D1%80%D1%96%D0%BD%D0%B3%D1%81), [Гігден (Арканзас)](https://uk.wikipedia.org/wiki/%D0%93%D1%96%D0%B3%D0%B4%D0%B5%D0%BD_(%D0%90%D1%80%D0%BA%D0%B0%D0%BD%D0%B7%D0%B0%D1%81)), [Гіґінсон (Арканзас)](https://uk.wikipedia.org/wiki/%D0%93%D1%96%D2%91%D1%96%D0%BD%D1%81%D0%BE%D0%BD_(%D0%90%D1%80%D0%BA%D0%B0%D0%BD%D0%B7%D0%B0%D1%81)), [Доманицький Василь Миколайович](https://uk.wikipedia.org/wiki/%D0%94%D0%BE%D0%BC%D0%B0%D0%BD%D0%B8%D1%86%D1%8C%D0%BA%D0%B8%D0%B9_%D0%92%D0%B0%D1%81%D0%B8%D0%BB%D1%8C_%D0%9C%D0%B8%D0%BA%D0%BE%D0%BB%D0%B0%D0%B9%D0%BE%D0%B2%D0%B8%D1%87), [Кубок африканських націй 2006](https://uk.wikipedia.org/wiki/%D0%9A%D1%83%D0%B1%D0%BE%D0%BA_%D0%B0%D1%84%D1%80%D0%B8%D0%BA%D0%B0%D0%BD%D1%81%D1%8C%D0%BA%D0%B8%D1%85_%D0%BD%D0%B0%D1%86%D1%96%D0%B9_2006), [Меморіал жертвам Голодомору (Харків)](https://uk.wikipedia.org/wiki/%D0%9C%D0%B5%D0%BC%D0%BE%D1%80%D1%96%D0%B0%D0%BB_%D0%B6%D0%B5%D1%80%D1%82%D0%B2%D0%B0%D0%BC_%D0%93%D0%BE%D0%BB%D0%BE%D0%B4%D0%BE%D0%BC%D0%BE%D1%80%D1%83_%28%D0%A5%D0%B0%D1%80%D0%BA%D1%96%D0%B2%29), [Довганич Омелян Дмитрович](https://uk.wikipedia.org/wiki/%D0%94%D0%BE%D0%B2%D0%B3%D0%B0%D0%BD%D0%B8%D1%87_%D0%9E%D0%BC%D0%B5%D0%BB%D1%8F%D0%BD_%D0%94%D0%BC%D0%B8%D1%82%D1%80%D0%BE%D0%B2%D0%B8%D1%87), [Когорта](https://uk.wikipedia.org/wiki/%D0%9A%D0%BE%D0%B3%D0%BE%D1%80%D1%82%D0%B0), [Сокілець (Кам'янець-Подільський район)](https://uk.wikipedia.org/wiki/%D0%A1%D0%BE%D0%BA%D1%96%D0%BB%D0%B5%D1%86%D1%8C_%28%D0%9A%D0%B0%D0%BC'%D1%8F%D0%BD%D0%B5%D1%86%D1%8C-%D0%9F%D0%BE%D0%B4%D1%96%D0%BB%D1%8C%D1%81%D1%8C%D0%BA%D0%B8%D0%B9_%D1%80%D0%B0%D0%B9%D0%BE%D0%BD%29), [Магічне число сім, плюс-мінус два](https://uk.wikipedia.org/wiki/%D0%9C%D0%B0%D0%B3%D1%96%D1%87%D0%BD%D0%B5_%D1%87%D0%B8%D1%81%D0%BB%D0%BE_%D1%81%D1%96%D0%BC,_%D0%BF%D0%BB%D1%8E%D1%81-%D0%BC%D1%96%D0%BD%D1%83%D1%81_%D0%B4%D0%B2%D0%B0), [Спускний апарат](https://uk.wikipedia.org/wiki/%D0%A1%D0%BF%D1%83%D1%81%D0%BA%D0%BD%D0%B8%D0%B9_%D0%B0%D0%BF%D0%B0%D1%80%D0%B0%D1%82), [Шок (медицина)](https://uk.wikipedia.org/wiki/%D0%A8%D0%BE%D0%BA_%28%D0%BC%D0%B5%D0%B4%D0%B8%D1%86%D0%B8%D0%BD%D0%B0%29), [Археологія Маріуполя](https://uk.wikipedia.org/wiki/%D0%90%D1%80%D1%85%D0%B5%D0%BE%D0%BB%D0%BE%D0%B3%D1%96%D1%8F_%D0%9C%D0%B0%D1%80%D1%96%D1%83%D0%BF%D0%BE%D0%BB%D1%8F)
- vi: [Điều dưỡng](https://vi.wikipedia.org/wiki/%C4%90i%E1%BB%81u_d%C6%B0%E1%BB%A1ng), [All for You (album)](https://vi.wikipedia.org/wiki/All_for_You_%28album%29), [Thống nhất Transylvania và România](https://vi.wikipedia.org/wiki/Th%E1%BB%91ng_nh%E1%BA%A5t_Transylvania_v%C3%A0_Rom%C3%A2nia), [Frankfurt am Main](https://vi.wikipedia.org/wiki/Frankfurt_am_Main), [Chris Jericho](https://vi.wikipedia.org/wiki/Chris_Jericho), [Hoàng Đình Tùng](https://vi.wikipedia.org/wiki/Ho%C3%A0ng_%C4%90%C3%ACnh_T%C3%B9ng), [Trung Quốc tại Thế vận hội Mùa hè 2024](https://vi.wikipedia.org/wiki/Trung_Qu%E1%BB%91c_t%E1%BA%A1i_Th%E1%BA%BF_v%E1%BA%ADn_h%E1%BB%99i_M%C3%B9a_h%C3%A8_2024), [Martin Bormann](https://vi.wikipedia.org/wiki/Martin_Bormann), [Những điểm chung giữa Nam truyền và Bắc truyền](https://vi.wikipedia.org/wiki/Nh%E1%BB%AFng_%C4%91i%E1%BB%83m_chung_gi%E1%BB%AFa_Nam_truy%E1%BB%81n_v%C3%A0_B%E1%BA%AFc_truy%E1%BB%81n)
- zh: [半生緣](https://zh.wikipedia.org/wiki/%E5%8D%8A%E7%94%9F%E7%B7%A3), [戴東雄](https://zh.wikipedia.org/wiki/%E6%88%B4%E6%9D%B1%E9%9B%84), [日本武道館](https://zh.wikipedia.org/wiki/%E6%97%A5%E6%9C%AC%E6%AD%A6%E9%81%93%E9%A4%A8), [狄邦就烈](https://zh.wikipedia.org/wiki/%E7%8B%84%E9%82%A6%E5%B0%B1%E7%83%88), [賴赫賴赫](https://zh.wikipedia.org/wiki/%E8%B3%B4%E8%B5%AB%E8%B3%B4%E8%B5%AB), [农作物](https://zh.wikipedia.org/wiki/%E5%86%9C%E4%BD%9C%E7%89%A9), [古墳](https://zh.wikipedia.org/wiki/%E5%8F%A4%E5%A2%B3), [贺岁片](https://zh.wikipedia.org/wiki/%E8%B4%BA%E5%B2%81%E7%89%87), [在天堂遇見的五個人](https://zh.wikipedia.org/wiki/%E5%9C%A8%E5%A4%A9%E5%A0%82%E9%81%87%E8%A6%8B%E7%9A%84%E4%BA%94%E5%80%8B%E4%BA%BA), [南百福郡](https://zh.wikipedia.org/wiki/%E5%8D%97%E7%99%BE%E7%A6%8F%E9%83%A1), [葉子楣](https://zh.wikipedia.org/wiki/%E8%91%89%E5%AD%90%E6%A5%A3), [籃球火](https://zh.wikipedia.org/wiki/%E7%B1%83%E7%90%83%E7%81%AB), [塔尔图莫斯科学派](https://zh.wikipedia.org/wiki/%E5%A1%94%E5%B0%94%E5%9B%BE%E8%8E%AB%E6%96%AF%E7%A7%91%E5%AD%A6%E6%B4%BE), [2019冠状病毒病疫情相关国际援助](https://zh.wikipedia.org/wiki/2019%E5%86%A0%E7%8A%B6%E7%97%85%E6%AF%92%E7%97%85%E7%96%AB%E6%83%85%E7%9B%B8%E5%85%B3%E5%9B%BD%E9%99%85%E6%8F%B4%E5%8A%A9)

**LibreTexts**, 14 extracts of courses, by their authors, named on each page — [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) (these stay under that license) or public domain:

- [ Graphing a Linear Equation](https://math.libretexts.org/Courses/Los_Angeles_City_College/Math_230-Mathematics_for_Liberal_Arts_Students/01%3A_Linear_Equations/1.01%3A_Graphing_a_Linear_Equation) — CC BY 4.0
- [ What is a statistical test](https://stats.libretexts.org/Bookshelves/Introductory_Statistics/Book%3A_Visual_Statistics_Use_R_(Shipunov)/05%3A_Two-Dimensional_Data_-_Differences/5.01%3A_What_is_a_statistical_test) — public domain
- [ Use the Rectangular Coordinate System](https://math.libretexts.org/Courses/Las_Positas_College/Foundational_Mathematics/08%3A_Geometry_and_Graphing/8.08%3A_Use_the_Rectangular_Coordinate_System) — CC BY 4.0
- [ The Rectangular Coordinate Systems and Graphs](https://math.libretexts.org/Bookshelves/Algebra/Algebra_and_Trigonometry_1e_(OpenStax)/02%3A_Equations_and_Inequalities/2.01%3A_The_Rectangular_Coordinate_Systems_and_Graphs) — CC BY 4.0
- [ Is there a difference Comparing two samples](https://stats.libretexts.org/Bookshelves/Introductory_Statistics/Book%3A_Visual_Statistics_Use_R_(Shipunov)/05%3A_Two-Dimensional_Data_-_Differences/5.02%3A_Is_there_a_difference_Comparing_two_samples) — public domain
- [ Science and the Universe - A Brief Tour](https://phys.libretexts.org/Bookshelves/Astronomy__Cosmology/Astronomy_1e_(OpenStax)/01%3A_Science_and_the_Universe_-_A_Brief_Tour) — CC BY 4.0
- [ Matter](https://eng.libretexts.org/Courses/Hawaii_Community_College/Ecology_and_Environment%3A_BIOL_124_at_Hawaii_Community_College/03%3A_Matter_Energy_and_Life/3.01%3A_Matter) — CC BY 4.0
- [ Linear Equations in One Variable](https://math.libretexts.org/Bookshelves/Algebra/Algebra_and_Trigonometry_1e_(OpenStax)/02%3A_Equations_and_Inequalities/2.02%3A_Linear_Equations_in_One_Variable) — CC BY 4.0
- [ Graph Linear Equations in Two Variables](https://math.libretexts.org/Courses/Las_Positas_College/Foundational_Mathematics/08%3A_Geometry_and_Graphing/8.10%3A_Graph_Linear_Equations_in_Two_Variables) — CC BY 4.0
- [ Numbers in Astronomy](https://phys.libretexts.org/Bookshelves/Astronomy__Cosmology/Astronomy_1e_(OpenStax)/01%3A_Science_and_the_Universe_-_A_Brief_Tour/1.04%3A_Numbers_in_Astronomy) — CC BY 4.0
- [ The United States Naval Observatorys Astronomical Applications](https://phys.libretexts.org/Bookshelves/Astronomy__Cosmology/Astronomy_Lab_(Lumen)/01%3A_Sunrise_Sunset_Moonrise_and_Moonset/1.06%3A_The_United_States_Naval_Observatorys_Astronomical_Applications) — CC BY 4.0
- [ Summary](https://eng.libretexts.org/Courses/Prince_Georges_Community_College/INT_1010%3A_Concepts_in_Computing/12%3A_Information_Systems_for_Business/12.03%3A_Software/12.3.06%3A_Summary) — CC BY-SA 4.0
- [ Energy](https://eng.libretexts.org/Courses/Hawaii_Community_College/Ecology_and_Environment%3A_BIOL_124_at_Hawaii_Community_College/03%3A_Matter_Energy_and_Life/3.02%3A_Energy) — CC BY 4.0
- [ Cloud Computing](https://eng.libretexts.org/Courses/Prince_Georges_Community_College/INT_1010%3A_Concepts_in_Computing/12%3A_Information_Systems_for_Business/12.03%3A_Software/12.3.05%3A_Cloud_Computing) — CC BY-SA 4.0

**Data**: descriptions of [JSON Schema Store](https://github.com/SchemaStore/schemastore) as of 30 September 2022, by Mads Kristensen and its contributors, Apache-2.0 (`anywork-ac-1.0.json`, `hemtt-0.6.2.json`, `ts-force-config.json`, `azure-iot-edge-deployment-template-3.0.json`, `proxies.json`, `band-manifest.json`, `codeclimate.json`, `opspec-io-0.1.7.json`, `sarif-external-property-file-2.1.0-rtm.1.json`, `jsbeautifyrc.json`, `project-1.0.0-beta5.json`, `airlock-microgateway-3.1.json`, `minecraft-recipe.json`, `ninjs-1.1.json`, `package.manifest.json`, `traefik-v2-file-provider.json`, `appveyor.json`, `cloud-sdk-pipeline-config-schema.json`, `dotnet-releases-index.json`, `lintstagedrc.schema.json`, `azure-iot-edge-deployment-1.0.json`); records of [Wikidata](https://www.wikidata.org), CC0 ([Q946617](https://www.wikidata.org/wiki/Q946617), [Q456611](https://www.wikidata.org/wiki/Q456611), [Q1587407](https://www.wikidata.org/wiki/Q1587407), [Q670518](https://www.wikidata.org/wiki/Q670518), [Q1072893](https://www.wikidata.org/wiki/Q1072893), [Q275172](https://www.wikidata.org/wiki/Q275172), [Q2520996](https://www.wikidata.org/wiki/Q2520996), [Q2257011](https://www.wikidata.org/wiki/Q2257011)).

**Free software**, 117 extracts of source files and documentation, all of versions published before November 2022:

| Project | Files | Copyright | License |
| ------- | ----- | --------- | ------- |
| [angular/angular](https://github.com/angular/angular) 13.3.0 | `aio/content/examples/forms/src/app/hero-form/hero-form.component.html`, `packages/router/src/router.ts`, `package.json` | Copyright (c) 2010-2022 Google LLC. https://angular.io/license | MIT |
| [antirez/kilo](https://github.com/antirez/kilo) 69c3ce609d1e8df3956cba6db3d296a7cf3af3de | `kilo.c` | Copyright (c) 2016, Salvatore Sanfilippo \<antirez at gmail dot com\> | BSD-2-Clause |
| [axios/axios](https://github.com/axios/axios) v0.27.0 | `lib/core/Axios.js` | Copyright (c) 2014-present Matt Zabriskie | MIT |
| [BurntSushi/ripgrep](https://github.com/BurntSushi/ripgrep) 13.0.0 | `crates/core/args.rs` | Copyright (c) 2015 Andrew Gallant | MIT |
| [clap-rs/clap](https://github.com/clap-rs/clap) v3.1.0 | `src/build/arg.rs` | Copyright (c) 2015-2016 Kevin B. Knapp | MIT |
| [django/django](https://github.com/django/django) 4.0 | `django/utils/text.py`, `django/contrib/admin/templates/admin/change_form.html`, `docs/intro/tutorial02.txt`, `django/views/templates/default_urlconf.html` | Copyright (c) Django Software Foundation and individual contributors. | BSD-3-Clause |
| [docker/awesome-compose](https://github.com/docker/awesome-compose) f571d32d60231e93d093009978642df565f18aab | `prometheus-grafana/compose.yaml`, `nginx-flask-mysql/compose.yaml` | its authors and contributors | CC0-1.0 |
| [dotnet/aspnetcore](https://github.com/dotnet/aspnetcore) v6.0.5 | `src/Http/Routing/src/RouteCollection.cs` | Copyright (c) .NET Foundation and Contributors | MIT |
| [dotnet/runtime](https://github.com/dotnet/runtime) v6.0.5 | `src/libraries/System.Private.CoreLib/src/System/Collections/Generic/List.cs` | Copyright (c) .NET Foundation and Contributors | MIT |
| [elastic/elasticsearch](https://github.com/elastic/elasticsearch) v7.10.0 | `libs/core/src/main/java/org/elasticsearch/common/unit/TimeValue.java` | its authors and contributors | Apache-2.0 |
| [electron/electron](https://github.com/electron/electron) v18.0.0 | `shell/browser/window_list.cc` | Copyright (c) Electron contributors; Copyright (c) 2013-2020 GitHub Inc. | MIT |
| [expressjs/express](https://github.com/expressjs/express) 4.18.1 | `lib/response.js` | Copyright (c) 2009-2014 TJ Holowaychuk \<tj@vision-media.ca\>; Copyright (c) 2013-2014 Roman Shtylman \<shtylman+expressjs@gmail.com\>; Copyright (c) 2014-2015 Douglas Christopher Wilson \<doug@somethingdoug.com\> | MIT |
| [facebook/react](https://github.com/facebook/react) v18.0.0 | `packages/react/src/ReactElement.js`, `CHANGELOG.md` | Copyright (c) Facebook, Inc. and its affiliates. | MIT |
| [gin-gonic/gin](https://github.com/gin-gonic/gin) v1.8.0 | `context.go` | Copyright (c) 2014 Manuel Martínez-Almeida | MIT |
| [gogs/gogs](https://github.com/gogs/gogs) v0.12.6 | `scripts/mysql.sql` | Copyright (c) The Gogs Authors | MIT |
| [gohugoio/hugo](https://github.com/gohugoio/hugo) v0.99.0 | `commands/server.go`, `Dockerfile` | its authors and contributors | Apache-2.0 |
| [golang/go](https://github.com/golang/go) go1.18 | `src/net/http/request.go`, `CONTRIBUTING.md` | Copyright (c) 2009 The Go Authors. All rights reserved. | BSD-3-Clause |
| [google/guava](https://github.com/google/guava) v31.1 | `guava/src/com/google/common/base/Splitter.java` | its authors and contributors | Apache-2.0 |
| [guzzle/guzzle](https://github.com/guzzle/guzzle) 7.4.3 | `src/Client.php` | Copyright (c) 2011 Michael Dowling \<mtdowling@gmail.com\>; Copyright (c) 2012 Jeremy Lindblom \<jeremeamia@gmail.com\>; Copyright (c) 2014 Graham Campbell \<hello@gjcampbell.co.uk\>; Copyright (c) 2015 Márk Sági-Kazár \<mark.sagikazar@gmail.com\> | MIT |
| [h5bp/html5-boilerplate](https://github.com/h5bp/html5-boilerplate) v8.0.0 | `dist/index.html` | Copyright (c) HTML5 Boilerplate | MIT |
| [huggingface/transformers](https://github.com/huggingface/transformers) v4.20.0 | `src/transformers/trainer_utils.py`, `README.md` | Copyright 2018- The Hugging Face team. All rights reserved. | Apache-2.0 |
| [iluwatar/java-design-patterns](https://github.com/iluwatar/java-design-patterns) 1.25.0 | `observer/src/main/java/com/iluwatar/observer/Weather.java` | Copyright � 2014-2021 Ilkka Sepp�l� | MIT |
| [JamesNK/Newtonsoft.Json](https://github.com/JamesNK/Newtonsoft.Json) 13.0.1 | `Src/Newtonsoft.Json/JsonConvert.cs` | Copyright (c) 2007 James Newton-King | MIT |
| [jekyll/minima](https://github.com/jekyll/minima) v2.5.1 | `_includes/header.html`, `_layouts/post.html` | Copyright (c) 2016-present Parker Moore and the minima contributors | MIT |
| [jgthms/bulma](https://github.com/jgthms/bulma) 0.9.4 | `package.json`, `css/bulma.css` | Copyright (c) 2022 Jeremy Thomas | MIT |
| [jquery/jquery](https://github.com/jquery/jquery) 3.6.0 | `src/event.js` | its authors and contributors | MIT |
| [Kong/kong](https://github.com/Kong/kong) 2.8.1 | `kong/router.lua` | Copyright 2016-2022 Kong Inc. | Apache-2.0 |
| [kubernetes/kubernetes](https://github.com/kubernetes/kubernetes) v1.24.0 | `pkg/kubelet/pod_workers.go`, `hack/lib/util.sh`, `cluster/kubectl.sh`, `cluster/addons/dns/coredns/coredns.yaml.base`, `cluster/addons/metrics-server/metrics-server-deployment.yaml`, `api/openapi-spec/v3/version_openapi.json` | its authors and contributors | Apache-2.0 |
| [laravel/framework](https://github.com/laravel/framework) v9.10.0 | `src/Illuminate/Support/Str.php` | Copyright (c) Taylor Otwell | MIT |
| [libuv/libuv](https://github.com/libuv/libuv) v1.44.0 | `src/unix/stream.c` | Copyright (c) 2015-present libuv project contributors. | MIT |
| [mdn/browser-compat-data](https://github.com/mdn/browser-compat-data) v4.2.1 | `api/AudioContext.json`, `css/properties/display.json` | its authors and contributors | CC0-1.0 |
| [microsoft/vscode](https://github.com/microsoft/vscode) 1.66.0 | `src/vs/editor/common/core/range.ts`, `README.md`, `src/vs/base/common/strings.ts`, `extensions/git/package.json`, `product.json`, `extensions/json-language-features/package.json`, `extensions/typescript-language-features/package.nls.json`, `extensions/theme-defaults/themes/dark_plus.json` | Copyright (c) 2015 - present Microsoft Corporation | MIT |
| [mrdoob/three.js](https://github.com/mrdoob/three.js) r140 | `src/math/Quaternion.js`, `examples/webgl_materials_envmaps.html`, `docs/api/en/core/BufferGeometry.html`, `examples/webgl_loader_gltf.html` | Copyright © 2010-2022 three.js authors | MIT |
| [neovim/neovim](https://github.com/neovim/neovim) v0.7.0 | `runtime/lua/vim/lsp/util.lua` | its authors and contributors | Apache-2.0 |
| [nlohmann/json](https://github.com/nlohmann/json) v3.10.5 | `include/nlohmann/detail/input/lexer.hpp` | Copyright (c) 2013-2022 Niels Lohmann | MIT |
| [numpy/numpy](https://github.com/numpy/numpy) v1.23.0 | `doc/source/user/absolute_beginners.rst`, `numpy/lib/arraysetops.py` | Copyright (c) 2005-2022, NumPy Developers. | BSD-3-Clause |
| [nvm-sh/nvm](https://github.com/nvm-sh/nvm) v0.39.1 | `nvm.sh` | Copyright (c) 2010 Tim Caswell; Copyright (c) 2014 Jordan Harband | MIT |
| [ohmyzsh/ohmyzsh](https://github.com/ohmyzsh/ohmyzsh) 706b2f3765d41bee2853b17724888d1a3f6f00d9 | `README.md`, `tools/install.sh` | Copyright (c) 2009-2021 Robby Russell and contributors (https://github.com/ohmyzsh/ohmyzsh/contributors) | MIT |
| [opencv/opencv](https://github.com/opencv/opencv) 4.6.0 | `modules/imgproc/src/filter.dispatch.cpp` | its authors and contributors | Apache-2.0 |
| [pallets/flask](https://github.com/pallets/flask) 2.1.0 | `src/flask/scaffold.py` | Copyright 2010 Pallets | BSD-3-Clause |
| [PowerShell/PowerShell](https://github.com/PowerShell/PowerShell) v7.2.0 | `tools/packaging/packaging.psm1`, `build.psm1` | Copyright (c) Microsoft Corporation. | MIT |
| [protocolbuffers/protobuf](https://github.com/protocolbuffers/protobuf) v3.20.0 | `src/google/protobuf/descriptor.cc` | Copyright 2008 Google Inc. All rights reserved. | BSD-3-Clause |
| [psf/requests](https://github.com/psf/requests) v2.28.0 | `requests/sessions.py` | its authors and contributors | Apache-2.0 |
| [python-poetry/poetry](https://github.com/python-poetry/poetry) 1.1.13 | `pyproject.toml` | Copyright (c) 2018 Sébastien Eustace | MIT |
| [pytorch/pytorch](https://github.com/pytorch/pytorch) v1.12.0 | `CONTRIBUTING.md`, `Dockerfile`, `torch/optim/lr_scheduler.py` | Copyright (c) 2016- Facebook, Inc (Adam Paszke); Copyright (c) 2014- Facebook, Inc (Soumith Chintala); Copyright (c) 2011-2014 Idiap Research Institute (Ronan Collobert); Copyright (c) 2012-2014 Deepmind Technologies (Koray Kavukcuoglu) | BSD-3-Clause |
| [rails/rails](https://github.com/rails/rails) v7.0.3 | `activesupport/lib/active_support/inflector/methods.rb`, `activerecord/lib/active_record/associations.rb` | Copyright (c) 2005-2022 David Heinemeier Hansson | MIT |
| [react-native-community/cli](https://github.com/react-native-community/cli) v8.0.0 | `package.json` | Copyright (c) 2018 react-native-community | MIT |
| [redis/redis](https://github.com/redis/redis) 6.2.6 | `src/t_hash.c`, `src/Makefile` | Copyright (c) 2006-2020, Salvatore Sanfilippo | BSD-3-Clause |
| [rust-lang/cargo](https://github.com/rust-lang/cargo) 0.61.0 | `Cargo.toml` | its authors and contributors | MIT |
| [rust-lang/rust](https://github.com/rust-lang/rust) 1.60.0 | `std/collections/struct.BTreeMap.html`, `error-index.html`, `rust-by-example/trait/iter.html`, `std/string/struct.String.html`, `nomicon/subtyping.html`, `rustc/codegen-options/index.html`, `std/option/enum.Option.html`, `book/ch04-01-what-is-ownership.html`, `edition-guide/rust-2021/disjoint-capture-in-closures.html`, `book/ch13-02-iterators.html`, `cargo/reference/features.html`, `reference/visibility-and-privacy.html`, `reference/types/closure.html` | its authors and contributors | MIT OR Apache-2.0 |
| [rust-lang/rust](https://github.com/rust-lang/rust) 1.60.0 | `library/alloc/src/vec/mod.rs`, `library/std/src/collections/hash/map.rs` | its authors and contributors | MIT |
| [scikit-learn/scikit-learn](https://github.com/scikit-learn/scikit-learn) 1.1.0 | `doc/modules/clustering.rst`, `sklearn/metrics/_ranking.py` | Copyright (c) 2007-2021 The scikit-learn developers. | BSD-3-Clause |
| [serde-rs/serde](https://github.com/serde-rs/serde) v1.0.137 | `serde_derive/src/internals/attr.rs` | its authors and contributors | MIT |
| [spring-projects/spring-framework](https://github.com/spring-projects/spring-framework) v5.3.20 | `spring-core/src/main/java/org/springframework/util/StringUtils.java` | its authors and contributors | Apache-2.0 |
| [sqlalchemy/sqlalchemy](https://github.com/sqlalchemy/sqlalchemy) rel_1_4_36 | `doc/build/orm/tutorial.rst` | Copyright 2005-2022 SQLAlchemy authors and contributors \<see AUTHORS file\>. | MIT |
| [symfony/symfony](https://github.com/symfony/symfony) v6.0.8 | `src/Symfony/Component/Console/Application.php` | Copyright (c) 2004-2022 Fabien Potencier | MIT |
| [tokio-rs/tokio](https://github.com/tokio-rs/tokio) tokio-1.18.0 | `tokio/Cargo.toml`, `tokio/src/sync/mutex.rs` | Copyright (c) 2022 Tokio Contributors | MIT |
| [twbs/bootstrap](https://github.com/twbs/bootstrap) v5.1.3 | `scss/_variables.scss`, `site/content/docs/5.1/examples/dashboard/index.html`, `site/content/docs/5.1/examples/checkout/index.html`, `dist/css/bootstrap.css`, `site/content/docs/5.1/examples/album/index.html`, `site/content/docs/5.1/examples/blog/index.html` | Copyright (c) 2011-2021 Twitter, Inc.; Copyright (c) 2011-2021 The Bootstrap Authors | MIT |
| [typeorm/typeorm](https://github.com/typeorm/typeorm) 0.3.6 | `src/query-builder/UpdateQueryBuilder.ts` | Copyright (c) 2015-2020 Yakdu. http://typeorm.github.io | MIT |
| [webpack/webpack](https://github.com/webpack/webpack) v5.70.0 | `lib/Compilation.js`, `package.json`, `schemas/WebpackOptions.json` | its authors and contributors | MIT |

The MIT License is the text given above for OpenCode, with the copyright line of each project. The BSD 3-Clause License, with the copyright line of each project (the 2-Clause one is the same without its third condition):

> Redistribution and use in source and binary forms, with or without
> modification, are permitted provided that the following conditions are
> met:
>
> 1.  Redistributions of source code must retain the above copyright
>     notice, this list of conditions and the following disclaimer.
>
> 2.  Redistributions in binary form must reproduce the above copyright
>     notice, this list of conditions and the following disclaimer in the
>     documentation and/or other materials provided with the distribution.
>
> 3.  Neither the name of the copyright holder nor the names of its
>     contributors may be used to endorse or promote products derived from
>     this software without specific prior written permission.
>
> THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
> "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
> LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A
> PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
> HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
> SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED
> TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
> PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
> LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
> NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
> SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

The Apache License 2.0:

> Apache License
>                            Version 2.0, January 2004
>                         http://www.apache.org/licenses/
>
>    TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION
>
>    1. Definitions.
>
>       "License" shall mean the terms and conditions for use, reproduction,
>       and distribution as defined by Sections 1 through 9 of this document.
>
>       "Licensor" shall mean the copyright owner or entity authorized by
>       the copyright owner that is granting the License.
>
>       "Legal Entity" shall mean the union of the acting entity and all
>       other entities that control, are controlled by, or are under common
>       control with that entity. For the purposes of this definition,
>       "control" means (i) the power, direct or indirect, to cause the
>       direction or management of such entity, whether by contract or
>       otherwise, or (ii) ownership of fifty percent (50%) or more of the
>       outstanding shares, or (iii) beneficial ownership of such entity.
>
>       "You" (or "Your") shall mean an individual or Legal Entity
>       exercising permissions granted by this License.
>
>       "Source" form shall mean the preferred form for making modifications,
>       including but not limited to software source code, documentation
>       source, and configuration files.
>
>       "Object" form shall mean any form resulting from mechanical
>       transformation or translation of a Source form, including but
>       not limited to compiled object code, generated documentation,
>       and conversions to other media types.
>
>       "Work" shall mean the work of authorship, whether in Source or
>       Object form, made available under the License, as indicated by a
>       copyright notice that is included in or attached to the work
>       (an example is provided in the Appendix below).
>
>       "Derivative Works" shall mean any work, whether in Source or Object
>       form, that is based on (or derived from) the Work and for which the
>       editorial revisions, annotations, elaborations, or other modifications
>       represent, as a whole, an original work of authorship. For the purposes
>       of this License, Derivative Works shall not include works that remain
>       separable from, or merely link (or bind by name) to the interfaces of,
>       the Work and Derivative Works thereof.
>
>       "Contribution" shall mean any work of authorship, including
>       the original version of the Work and any modifications or additions
>       to that Work or Derivative Works thereof, that is intentionally
>       submitted to Licensor for inclusion in the Work by the copyright owner
>       or by an individual or Legal Entity authorized to submit on behalf of
>       the copyright owner. For the purposes of this definition, "submitted"
>       means any form of electronic, verbal, or written communication sent
>       to the Licensor or its representatives, including but not limited to
>       communication on electronic mailing lists, source code control systems,
>       and issue tracking systems that are managed by, or on behalf of, the
>       Licensor for the purpose of discussing and improving the Work, but
>       excluding communication that is conspicuously marked or otherwise
>       designated in writing by the copyright owner as "Not a Contribution."
>
>       "Contributor" shall mean Licensor and any individual or Legal Entity
>       on behalf of whom a Contribution has been received by Licensor and
>       subsequently incorporated within the Work.
>
>    2. Grant of Copyright License. Subject to the terms and conditions of
>       this License, each Contributor hereby grants to You a perpetual,
>       worldwide, non-exclusive, no-charge, royalty-free, irrevocable
>       copyright license to reproduce, prepare Derivative Works of,
>       publicly display, publicly perform, sublicense, and distribute the
>       Work and such Derivative Works in Source or Object form.
>
>    3. Grant of Patent License. Subject to the terms and conditions of
>       this License, each Contributor hereby grants to You a perpetual,
>       worldwide, non-exclusive, no-charge, royalty-free, irrevocable
>       (except as stated in this section) patent license to make, have made,
>       use, offer to sell, sell, import, and otherwise transfer the Work,
>       where such license applies only to those patent claims licensable
>       by such Contributor that are necessarily infringed by their
>       Contribution(s) alone or by combination of their Contribution(s)
>       with the Work to which such Contribution(s) was submitted. If You
>       institute patent litigation against any entity (including a
>       cross-claim or counterclaim in a lawsuit) alleging that the Work
>       or a Contribution incorporated within the Work constitutes direct
>       or contributory patent infringement, then any patent licenses
>       granted to You under this License for that Work shall terminate
>       as of the date such litigation is filed.
>
>    4. Redistribution. You may reproduce and distribute copies of the
>       Work or Derivative Works thereof in any medium, with or without
>       modifications, and in Source or Object form, provided that You
>       meet the following conditions:
>
>       (a) You must give any other recipients of the Work or
>           Derivative Works a copy of this License; and
>
>       (b) You must cause any modified files to carry prominent notices
>           stating that You changed the files; and
>
>       (c) You must retain, in the Source form of any Derivative Works
>           that You distribute, all copyright, patent, trademark, and
>           attribution notices from the Source form of the Work,
>           excluding those notices that do not pertain to any part of
>           the Derivative Works; and
>
>       (d) If the Work includes a "NOTICE" text file as part of its
>           distribution, then any Derivative Works that You distribute must
>           include a readable copy of the attribution notices contained
>           within such NOTICE file, excluding those notices that do not
>           pertain to any part of the Derivative Works, in at least one
>           of the following places: within a NOTICE text file distributed
>           as part of the Derivative Works; within the Source form or
>           documentation, if provided along with the Derivative Works; or,
>           within a display generated by the Derivative Works, if and
>           wherever such third-party notices normally appear. The contents
>           of the NOTICE file are for informational purposes only and
>           do not modify the License. You may add Your own attribution
>           notices within Derivative Works that You distribute, alongside
>           or as an addendum to the NOTICE text from the Work, provided
>           that such additional attribution notices cannot be construed
>           as modifying the License.
>
>       You may add Your own copyright statement to Your modifications and
>       may provide additional or different license terms and conditions
>       for use, reproduction, or distribution of Your modifications, or
>       for any such Derivative Works as a whole, provided Your use,
>       reproduction, and distribution of the Work otherwise complies with
>       the conditions stated in this License.
>
>    5. Submission of Contributions. Unless You explicitly state otherwise,
>       any Contribution intentionally submitted for inclusion in the Work
>       by You to the Licensor shall be under the terms and conditions of
>       this License, without any additional terms or conditions.
>       Notwithstanding the above, nothing herein shall supersede or modify
>       the terms of any separate license agreement you may have executed
>       with Licensor regarding such Contributions.
>
>    6. Trademarks. This License does not grant permission to use the trade
>       names, trademarks, service marks, or product names of the Licensor,
>       except as required for reasonable and customary use in describing the
>       origin of the Work and reproducing the content of the NOTICE file.
>
>    7. Disclaimer of Warranty. Unless required by applicable law or
>       agreed to in writing, Licensor provides the Work (and each
>       Contributor provides its Contributions) on an "AS IS" BASIS,
>       WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
>       implied, including, without limitation, any warranties or conditions
>       of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
>       PARTICULAR PURPOSE. You are solely responsible for determining the
>       appropriateness of using or redistributing the Work and assume any
>       risks associated with Your exercise of permissions under this License.
>
>    8. Limitation of Liability. In no event and under no legal theory,
>       whether in tort (including negligence), contract, or otherwise,
>       unless required by applicable law (such as deliberate and grossly
>       negligent acts) or agreed to in writing, shall any Contributor be
>       liable to You for damages, including any direct, indirect, special,
>       incidental, or consequential damages of any character arising as a
>       result of this License or out of the use or inability to use the
>       Work (including but not limited to damages for loss of goodwill,
>       work stoppage, computer failure or malfunction, or any and all
>       other commercial damages or losses), even if such Contributor
>       has been advised of the possibility of such damages.
>
>    9. Accepting Warranty or Additional Liability. While redistributing
>       the Work or Derivative Works thereof, You may choose to offer,
>       and charge a fee for, acceptance of support, warranty, indemnity,
>       or other liability obligations and/or rights consistent with this
>       License. However, in accepting such obligations, You may act only
>       on Your own behalf and on Your sole responsibility, not on behalf
>       of any other Contributor, and only if You agree to indemnify,
>       defend, and hold each Contributor harmless for any liability
>       incurred by, or claims asserted against, such Contributor by reason
>       of your accepting any such warranty or additional liability.
>
>    END OF TERMS AND CONDITIONS
>
>    APPENDIX: How to apply the Apache License to your work.
>
>       To apply the Apache License to your work, attach the following
>       boilerplate notice, with the fields enclosed by brackets "[]"
>       replaced with your own identifying information. (Don't include
>       the brackets!)  The text should be enclosed in the appropriate
>       comment syntax for the file format. We also recommend that a
>       file or class name and description of purpose be included on the
>       same "printed page" as the copyright notice for easier
>       identification within third-party archives.
>
>    Copyright [yyyy] [name of copyright owner]
>
>    Licensed under the Apache License, Version 2.0 (the "License");
>    you may not use this file except in compliance with the License.
>    You may obtain a copy of the License at
>
>        http://www.apache.org/licenses/LICENSE-2.0
>
>    Unless required by applicable law or agreed to in writing, software
>    distributed under the License is distributed on an "AS IS" BASIS,
>    WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
>    See the License for the specific language governing permissions and
>    limitations under the License.

## Texts that judge what the Lab wrote

`rust/crates/axolithe-models/donnees/etude/juges.txt`, kept inside the program, holds 102 other extracts, that the study does not read. Each is cut at a line or a sentence and is otherwise unchanged; they follow one another, each after a line that says its kind. The original and each of its versions answer them, and the program counts what changed; it shows them nowhere.

**Wikipedia**, 34 extracts in French and 34 in English, by the contributors of each article (named in its history, behind its link), read in December 2026 — [Creative Commons Attribution-ShareAlike 4.0 International](https://creativecommons.org/licenses/by-sa/4.0/). These extracts stay under that license.

- In French: [Constitution iroquoise](https://fr.wikipedia.org/wiki/Constitution_iroquoise), [Château du Vivier (Fontenay-Trésigny)](https://fr.wikipedia.org/wiki/Ch%C3%A2teau_du_Vivier_%28Fontenay-Tr%C3%A9signy%29), [Radiodiffusion française](https://fr.wikipedia.org/wiki/Radiodiffusion_fran%C3%A7aise), [Phénomène périodique](https://fr.wikipedia.org/wiki/Ph%C3%A9nom%C3%A8ne_p%C3%A9riodique), [Baba Vanga](https://fr.wikipedia.org/wiki/Baba_Vanga), [Aydie](https://fr.wikipedia.org/wiki/Aydie), [John C. Eastman](https://fr.wikipedia.org/wiki/John_C._Eastman), [Principe d'explosion](https://fr.wikipedia.org/wiki/Principe_d%27explosion), [Charles William Oatley](https://fr.wikipedia.org/wiki/Charles_William_Oatley), [Jah](https://fr.wikipedia.org/wiki/Jah), [My Girl (film)](https://fr.wikipedia.org/wiki/My_Girl_%28film%29), [Sorbitol](https://fr.wikipedia.org/wiki/Sorbitol), [Loué](https://fr.wikipedia.org/wiki/Lou%C3%A9), [Eovi Mcd mutuelle](https://fr.wikipedia.org/wiki/Eovi_Mcd_mutuelle), [Club Med 2](https://fr.wikipedia.org/wiki/Club_Med_2), [Caméra](https://fr.wikipedia.org/wiki/Cam%C3%A9ra), [Madeleine Pauliac](https://fr.wikipedia.org/wiki/Madeleine_Pauliac), [1887 en Suisse](https://fr.wikipedia.org/wiki/1887_en_Suisse), [Cyrian Ravet](https://fr.wikipedia.org/wiki/Cyrian_Ravet), [Gare de Lille-Flandres](https://fr.wikipedia.org/wiki/Gare_de_Lille-Flandres), [Joey Aiuppa](https://fr.wikipedia.org/wiki/Joey_Aiuppa), [Cathédrale d'Uppsala](https://fr.wikipedia.org/wiki/Cath%C3%A9drale_d%27Uppsala), [Lloyd Triastino](https://fr.wikipedia.org/wiki/Lloyd_Triastino), [Hacène Benali](https://fr.wikipedia.org/wiki/Hac%C3%A8ne_Benali), [Advanced Accelerator Applications](https://fr.wikipedia.org/wiki/Advanced_Accelerator_Applications), [Trumans Water](https://fr.wikipedia.org/wiki/Trumans_Water), [Chasse au chevreuil](https://fr.wikipedia.org/wiki/Chasse_au_chevreuil), [Hydrophis cyanocinctus](https://fr.wikipedia.org/wiki/Hydrophis_cyanocinctus).
- In English: [Lee Hyun-seung (baseball)](https://en.wikipedia.org/wiki/Lee_Hyun-seung_%28baseball%29), [Life Alert Emergency Response](https://en.wikipedia.org/wiki/Life_Alert_Emergency_Response), [Pell Frischmann](https://en.wikipedia.org/wiki/Pell_Frischmann), [2005–06 Chelsea F.C. season](https://en.wikipedia.org/wiki/2005%E2%80%9306_Chelsea_F.C._season), [Felix Marggraff](https://en.wikipedia.org/wiki/Felix_Marggraff), [International relations of Wales](https://en.wikipedia.org/wiki/International_relations_of_Wales), [The Stronghold](https://en.wikipedia.org/wiki/The_Stronghold), [Roman Catholic Diocese of Duluth](https://en.wikipedia.org/wiki/Roman_Catholic_Diocese_of_Duluth), [Wolfgang Degenhardt](https://en.wikipedia.org/wiki/Wolfgang_Degenhardt), [History of submarines](https://en.wikipedia.org/wiki/History_of_submarines), [Michelle Belanger](https://en.wikipedia.org/wiki/Michelle_Belanger), [St. Louis County Police Department](https://en.wikipedia.org/wiki/St._Louis_County_Police_Department), [Roman Catholic Diocese of Crookston](https://en.wikipedia.org/wiki/Roman_Catholic_Diocese_of_Crookston), [VCU Rams](https://en.wikipedia.org/wiki/VCU_Rams), [DHC Cup Girls Bowling International](https://en.wikipedia.org/wiki/DHC_Cup_Girls_Bowling_International), [Dana Eveland](https://en.wikipedia.org/wiki/Dana_Eveland), [Horacio de la Iglesia](https://en.wikipedia.org/wiki/Horacio_de_la_Iglesia), [Arctic Region Supercomputing Center](https://en.wikipedia.org/wiki/Arctic_Region_Supercomputing_Center), [Club 1872](https://en.wikipedia.org/wiki/Club_1872), [Loretta Jacobus](https://en.wikipedia.org/wiki/Loretta_Jacobus), [Canning River Regional Park](https://en.wikipedia.org/wiki/Canning_River_Regional_Park), [Live at the Gods Festival 2002](https://en.wikipedia.org/wiki/Live_at_the_Gods_Festival_2002), [Tangle net](https://en.wikipedia.org/wiki/Tangle_net), [LED wallpaper](https://en.wikipedia.org/wiki/LED_wallpaper), [Serge Delaive](https://en.wikipedia.org/wiki/Serge_Delaive), [Camp Abbot](https://en.wikipedia.org/wiki/Camp_Abbot), [Courtney Schulhoff](https://en.wikipedia.org/wiki/Courtney_Schulhoff), [World Branding Forum](https://en.wikipedia.org/wiki/World_Branding_Forum), [C. Leroy Ellenberger](https://en.wikipedia.org/wiki/C._Leroy_Ellenberger), [Dan Plato](https://en.wikipedia.org/wiki/Dan_Plato).

**Free software**, 34 extracts of source files:

| Project | Files | Copyright | License |
| ------- | ----- | --------- | ------- |
| [llama.cpp](https://github.com/ggml-org/llama.cpp) b13712 | `src/llama-impl.cpp`, `gguf-py/gguf/vocab.py`, `src/llama-kv-cache-msa.cpp`, `gguf-py/gguf/scripts/gguf_new_metadata.py`, `src/llama-model.h`, `gguf-py/gguf/metadata.py`, `src/models/gptneox.cpp`, `gguf-py/gguf/utility.py`, `src/llama-kv-cache.cpp`, `gguf-py/gguf/scripts/gguf_dump.py`, `src/models/limite.cpp`, `gguf-py/gguf/gguf_reader.py`, `src/llama-vocab.h`, `gguf-py/gguf/constants.py` | Copyright (c) 2023-2026 The ggml authors | MIT |
| [tokio](https://github.com/tokio-rs/tokio) 1.54.2 | `src/runtime/io/registration_set.rs`, `src/runtime/task/core.rs`, `src/io/util/mem.rs`, `src/sync/mutex.rs`, `src/sync/mpsc/list.rs`, `src/fs/file.rs`, `src/fs/file/tests.rs` | Copyright (c) Tokio Contributors | MIT |
| [regex](https://github.com/rust-lang/regex) 1.13.2 | `src/regexset/string.rs`, `src/regex/bytes.rs`, `src/lib.rs`, `src/regex/string.rs`, `src/builders.rs`, `src/regexset/bytes.rs` | Copyright (c) 2014 The Rust Project Developers | MIT (or Apache-2.0) |
| [npm](https://github.com/npm/cli) 10.9.2 | `lib/commands/diff.js`, `lib/commands/owner.js`, `lib/utils/verify-signatures.js`, `lib/commands/fund.js`, `lib/commands/config.js`, `lib/commands/view.js`, `lib/commands/token.js` | Copyright (c) npm, Inc. and Contributors | Artistic-2.0 |

The MIT License is the text given above for OpenCode, with the copyright line of each project. The license of npm:

> The Artistic License 2.0
>
> Copyright (c) 2000-2006, The Perl Foundation.
>
> Everyone is permitted to copy and distribute verbatim copies
> of this license document, but changing it is not allowed.
>
> Preamble
>
> This license establishes the terms under which a given free software
> Package may be copied, modified, distributed, and/or redistributed.
> The intent is that the Copyright Holder maintains some artistic
> control over the development of that Package while still keeping the
> Package available as open source and free software.
>
> You are always permitted to make arrangements wholly outside of this
> license directly with the Copyright Holder of a given Package.  If the
> terms of this license do not permit the full use that you propose to
> make of the Package, you should contact the Copyright Holder and seek
> a different licensing arrangement.
>
> Definitions
>
>     "Copyright Holder" means the individual(s) or organization(s)
>     named in the copyright notice for the entire Package.
>
>     "Contributor" means any party that has contributed code or other
>     material to the Package, in accordance with the Copyright Holder's
>     procedures.
>
>     "You" and "your" means any person who would like to copy,
>     distribute, or modify the Package.
>
>     "Package" means the collection of files distributed by the
>     Copyright Holder, and derivatives of that collection and/or of
>     those files. A given Package may consist of either the Standard
>     Version, or a Modified Version.
>
>     "Distribute" means providing a copy of the Package or making it
>     accessible to anyone else, or in the case of a company or
>     organization, to others outside of your company or organization.
>
>     "Distributor Fee" means any fee that you charge for Distributing
>     this Package or providing support for this Package to another
>     party.  It does not mean licensing fees.
>
>     "Standard Version" refers to the Package if it has not been
>     modified, or has been modified only in ways explicitly requested
>     by the Copyright Holder.
>
>     "Modified Version" means the Package, if it has been changed, and
>     such changes were not explicitly requested by the Copyright
>     Holder.
>
>     "Original License" means this Artistic License as Distributed with
>     the Standard Version of the Package, in its current version or as
>     it may be modified by The Perl Foundation in the future.
>
>     "Source" form means the source code, documentation source, and
>     configuration files for the Package.
>
>     "Compiled" form means the compiled bytecode, object code, binary,
>     or any other form resulting from mechanical transformation or
>     translation of the Source form.
>
>
> Permission for Use and Modification Without Distribution
>
> (1)  You are permitted to use the Standard Version and create and use
> Modified Versions for any purpose without restriction, provided that
> you do not Distribute the Modified Version.
>
>
> Permissions for Redistribution of the Standard Version
>
> (2)  You may Distribute verbatim copies of the Source form of the
> Standard Version of this Package in any medium without restriction,
> either gratis or for a Distributor Fee, provided that you duplicate
> all of the original copyright notices and associated disclaimers.  At
> your discretion, such verbatim copies may or may not include a
> Compiled form of the Package.
>
> (3)  You may apply any bug fixes, portability changes, and other
> modifications made available from the Copyright Holder.  The resulting
> Package will still be considered the Standard Version, and as such
> will be subject to the Original License.
>
>
> Distribution of Modified Versions of the Package as Source
>
> (4)  You may Distribute your Modified Version as Source (either gratis
> or for a Distributor Fee, and with or without a Compiled form of the
> Modified Version) provided that you clearly document how it differs
> from the Standard Version, including, but not limited to, documenting
> any non-standard features, executables, or modules, and provided that
> you do at least ONE of the following:
>
>     (a)  make the Modified Version available to the Copyright Holder
>     of the Standard Version, under the Original License, so that the
>     Copyright Holder may include your modifications in the Standard
>     Version.
>
>     (b)  ensure that installation of your Modified Version does not
>     prevent the user installing or running the Standard Version. In
>     addition, the Modified Version must bear a name that is different
>     from the name of the Standard Version.
>
>     (c)  allow anyone who receives a copy of the Modified Version to
>     make the Source form of the Modified Version available to others
>     under
>
>         (i)  the Original License or
>
>         (ii)  a license that permits the licensee to freely copy,
>         modify and redistribute the Modified Version using the same
>         licensing terms that apply to the copy that the licensee
>         received, and requires that the Source form of the Modified
>         Version, and of any works derived from it, be made freely
>         available in that license fees are prohibited but Distributor
>         Fees are allowed.
>
>
> Distribution of Compiled Forms of the Standard Version
> or Modified Versions without the Source
>
> (5)  You may Distribute Compiled forms of the Standard Version without
> the Source, provided that you include complete instructions on how to
> get the Source of the Standard Version.  Such instructions must be
> valid at the time of your distribution.  If these instructions, at any
> time while you are carrying out such distribution, become invalid, you
> must provide new instructions on demand or cease further distribution.
> If you provide valid instructions or cease distribution within thirty
> days after you become aware that the instructions are invalid, then
> you do not forfeit any of your rights under this license.
>
> (6)  You may Distribute a Modified Version in Compiled form without
> the Source, provided that you comply with Section 4 with respect to
> the Source of the Modified Version.
>
>
> Aggregating or Linking the Package
>
> (7)  You may aggregate the Package (either the Standard Version or
> Modified Version) with other packages and Distribute the resulting
> aggregation provided that you do not charge a licensing fee for the
> Package.  Distributor Fees are permitted, and licensing fees for other
> components in the aggregation are permitted. The terms of this license
> apply to the use and Distribution of the Standard or Modified Versions
> as included in the aggregation.
>
> (8) You are permitted to link Modified and Standard Versions with
> other works, to embed the Package in a larger work of your own, or to
> build stand-alone binary or bytecode versions of applications that
> include the Package, and Distribute the result without restriction,
> provided the result does not expose a direct interface to the Package.
>
>
> Items That are Not Considered Part of a Modified Version
>
> (9) Works (including, but not limited to, modules and scripts) that
> merely extend or make use of the Package, do not, by themselves, cause
> the Package to be a Modified Version.  In addition, such works are not
> considered parts of the Package itself, and are not subject to the
> terms of this license.
>
>
> General Provisions
>
> (10)  Any use, modification, and distribution of the Standard or
> Modified Versions is governed by this Artistic License. By using,
> modifying or distributing the Package, you accept this license. Do not
> use, modify, or distribute the Package, if you do not accept this
> license.
>
> (11)  If your Modified Version has been derived from a Modified
> Version made by someone other than you, you are nevertheless required
> to ensure that your Modified Version complies with the requirements of
> this license.
>
> (12)  This license does not grant you the right to use any trademark,
> service mark, tradename, or logo of the Copyright Holder.
>
> (13)  This license includes the non-exclusive, worldwide,
> free-of-charge patent license to make, have made, use, offer to sell,
> sell, import and otherwise transfer the Package with respect to any
> patent claims licensable by the Copyright Holder that are necessarily
> infringed by the Package. If you institute patent litigation
> (including a cross-claim or counterclaim) against any party alleging
> that the Package constitutes direct or contributory patent
> infringement, then this Artistic License to you shall terminate on the
> date that such litigation is filed.
>
> (14)  Disclaimer of Warranty:
> THE PACKAGE IS PROVIDED BY THE COPYRIGHT HOLDER AND CONTRIBUTORS "AS
> IS' AND WITHOUT ANY EXPRESS OR IMPLIED WARRANTIES. THE IMPLIED
> WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE, OR
> NON-INFRINGEMENT ARE DISCLAIMED TO THE EXTENT PERMITTED BY YOUR LOCAL
> LAW. UNLESS REQUIRED BY LAW, NO COPYRIGHT HOLDER OR CONTRIBUTOR WILL
> BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
> DAMAGES ARISING IN ANY WAY OUT OF THE USE OF THE PACKAGE, EVEN IF
> ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## The program of Axolithe (`rust/`)

The program, `axolithe` (the window and the server in one program, `rust/crates/axolithe` and `rust/crates/axolithe-app`), is made by `rust/outils/livrer`, which writes beside it `BIBLIOTHEQUES.txt`: every Rust library compiled into it, with its version and the license it declares (the list for Windows x64 is kept in `rust/crates/axolithe/BIBLIOTHEQUES.txt`). None is under a GPL license: the tool refuses to make the program otherwise, and `cargo deny` (`rust/deny.toml`) allows MPL-2.0 for these five libraries only, named one by one. They are used unmodified; under the Mozilla Public License 2.0 (https://www.mozilla.org/MPL/2.0/), their source code is available at:

| Library | Version | License | Source |
|---|---|---|---|
| cssparser | 0.38.0 | MPL-2.0 | https://crates.io/crates/cssparser/0.38.0 (https://github.com/servo/rust-cssparser) |
| cssparser-macros | 0.7.1 | MPL-2.0 | https://crates.io/crates/cssparser-macros/0.7.1 (only writes code while the program compiles) |
| selectors | 0.41.0 | MPL-2.0 | https://crates.io/crates/selectors/0.41.0 (https://github.com/servo/stylo) |
| dtoa-short | 0.3.5 | MPL-2.0 | https://crates.io/crates/dtoa-short/0.3.5 (https://github.com/upsuper/dtoa-short) |
| option-ext | 0.2.0 | MPL-2.0 | https://crates.io/crates/option-ext/0.2.0 (https://github.com/soc/option-ext) |

One compiled part comes from Microsoft: the WebView2 loader (`WebView2LoaderStatic.lib`, brought by webview2-com-sys), from the Microsoft.Web.WebView2 SDK — Copyright (C) Microsoft Corporation. All rights reserved. Its license is a three-clause BSD-style one (redistribution in source and binary forms with the notice, the conditions and the disclaimer kept; the name of Microsoft Corporation not used to endorse derived products), to read in full at https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.2903.40/License.

The window is made with [Tauri](https://github.com/tauri-apps/tauri) (MIT or Apache-2.0, Copyright (c) 2017 - Present Tauri Apps Contributors); its pages and fonts are in `rust/crates/axolithe-app/dist/`. On Windows the page is shown by the WebView2 runtime of Microsoft Edge, on Linux by WebKitGTK and on Mac by WKWebView: parts of the system that are not included.

## Components installed separately

These are not distributed with the sources. llama.cpp is provided by the user or downloaded by the application from the official releases of its project on GitHub (the build that fits the computer, with the CUDA runtime libraries published beside it for an NVIDIA card). The Python packages are downloaded by uv into `data/runtime/` when generation is enabled, at the versions locked in `runner/uv.lock`.

| Component                        | Version              | License                                                                                                                          |
| -------------------------------- | -------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| llama.cpp (`llama-server`)       | official build or user-supplied | MIT; the CUDA runtime libraries published beside its CUDA builds are NVIDIA's, under NVIDIA's own license            |
| uv                               | 0.13.7               | MIT or Apache-2.0                                                                                                                |
| Python (python-build-standalone) | 3.13                 | PSF-2.0 (plus bundled component licenses)                                                                                        |
| torch                            | 2.14.0               | Apache-2.0 AND Apache-2.0 WITH LLVM-exception AND BSD-2-Clause AND BSD-3-Clause AND BSL-1.0 AND MIT (as declared by the package) |
| torchvision                      | 0.29.0               | BSD-3-Clause                                                                                                                     |
| diffusers                        | 0.41.0               | Apache-2.0                                                                                                                       |
| transformers                     | 5.17.0               | Apache-2.0                                                                                                                       |
| accelerate                       | 1.15.0               | Apache-2.0                                                                                                                       |
| safetensors                      | 0.8.0                | Apache-2.0                                                                                                                       |
| tokenizers                       | 0.23.2               | Apache-2.0                                                                                                                       |
| huggingface_hub                  | 1.33.0               | Apache-2.0                                                                                                                       |
| comfy-kitchen                    | 0.2.41               | Apache-2.0                                                                                                                       |
| triton / triton-windows          | 3.8.0 / 3.9.0.post30 | MIT                                                                                                                              |
| pillow                           | 12.3.0               | MIT-CMU                                                                                                                          |
| numpy                            | 2.5.3                | BSD-3-Clause (with bundled 0BSD, MIT, Zlib, CC0-1.0 parts)                                                                       |
| av (PyAV)                        | 19.0.2               | BSD-3-Clause; its wheel bundles FFmpeg libraries (built as LGPL v3 or later) with libx264 and libx265, which are GPL-2.0-or-later |
| imageio                          | 2.38.0               | BSD-2-Clause                                                                                                                     |
| imageio-ffmpeg                   | 0.6.0                | BSD-2-Clause; its wheel bundles an FFmpeg executable built with `--enable-gpl --enable-version3` (GPL v3 or later)               |
| sentencepiece                    | 0.2.2                | Apache-2.0                                                                                                                       |
| protobuf                         | 7.36.2               | BSD-3-Clause                                                                                                                     |
| spandrel                         | 0.4.2                | MIT; it holds upscaling networks under MIT, Apache-2.0 or in the public domain (`spandrel_extra_arches`, for the others, is not used) |
| einops                           | 0.8.2                | MIT                                                                                                                              |
| nvidia-\* (CUDA libraries pulled by torch: cuBLAS, cuDNN, cuFFT…) | as locked | NVIDIA proprietary licenses (as declared by the packages)                                                    |

The other packages of `runner/uv.lock` are dependencies of those above. None declares a GPL or AGPL license on PyPI (71 packages checked on 17 November 2026); certifi is under MPL-2.0 and tqdm under MPL-2.0 and MIT.

FFmpeg comes with two of these packages, and neither copy is distributed with Axolithe:

- the executable of imageio-ffmpeg is run as a separate program, to write and convert videos;
- the libraries of PyAV, with libx264 and libx265 (GPL), are loaded into the engine's own process, to read videos and sound.

An archive that shipped this Python environment together with Axolithe would therefore distribute GPL libraries combined with the engine, which a noncommercial or proprietary license does not fit: the environment must stay a download made on the user's computer, or video reading must first go through the FFmpeg executable. This is the project's own reading, not legal advice.

### FFmpeg for the Rust server (`rust/crates/axolithe-media`)

The Rust server writes the films of the Bobine, reads the wave and the pictures of a take, the first or last picture of a video and the sounds brought from the computer with the FFmpeg executables (`ffmpeg`, `ffprobe`), run as separate programs: FFmpeg is never linked into Axolithe nor loaded into its process, and it is never added to the repository. On first use it is either the FFmpeg already installed on the system (when it is version 7 or later with libx264, aac and the filters Axolithe uses), or downloaded by Axolithe on the user's computer into the data folder (`engines/ffmpeg/<version>/`), from the builds that ffmpeg.org links to, at a fixed version whose SHA-256 is checked before anything is unpacked:

| Systems                              | Build                                                                                                     | License                                                                                    |
| ------------------------------------ | --------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| Windows x64, Linux x64, Linux arm64  | FFmpeg n8.1.3 (release/8.1), BtbN FFmpeg-Builds `autobuild-2026-11-30-12-45`, `gpl` variant (https://github.com/BtbN/FFmpeg-Builds) | GPL (FFmpeg built with `--enable-gpl` for libx264 and the other GPL parts; its `LICENSE.txt`, kept beside the executables, says which version) |
| macOS (Intel; Apple Silicon through Rosetta) | FFmpeg 8.1 static build of evermeet.cx (https://evermeet.cx/ffmpeg/)                              | GPL (built with `--enable-gpl`, libx264 among others)                                     |

These executables are the unmodified builds of those projects; their sources are those of FFmpeg 8.1 (https://ffmpeg.org/download.html) and of the libraries each build lists. Axolithe passes them file names and numbers on their command line and reads what they write: the GPL of FFmpeg does not extend to Axolithe through that use. An Axolithe installer that ships FFmpeg itself, instead of downloading it, would have to give its license and offer its sources with it. This is the project's own reading, not legal advice.

To unpack those archives the server is built with the Rust libraries `zip` (MIT), `lzma-rs` (MIT) and `tar` (MIT or Apache-2.0). The four watermark pictures of the exports (`rust/crates/axolithe-media/filigranes/`) are Axolithe's own.

The agent reads Word, Excel, PowerPoint and LibreOffice documents with `zip` (MIT) and `quick-xml` (MIT, Copyright (c) 2016 Johann Tuffe), both linked into the server.

It reads the text of PDF files with `pdf-inspector` 1.27.2 (MIT, Copyright (c) 2026 Firecrawl, https://github.com/firecrawl/pdf-inspector) and `lopdf` 0.45.0 (MIT, https://github.com/J-F-Liu/lopdf), linked into the program without their options for character recognition: no PDFium, no model, no download. With them come data of other authors, whose notices follow.

- The predefined CMaps (character tables) of Adobe, as converted by pdf.js, embedded in the program — BSD-3-Clause; and the names of the Adobe Glyph List — BSD-3-Clause, Copyright 2002-2019 Adobe (http://www.adobe.com/), under the same conditions. No font is embedded: only the widths of the 14 standard fonts, from the Adobe Core 14 AFM files (Copyright (c) 1985-1997 Adobe Systems Incorporated).

> Copyright 1990-2009 Adobe Systems Incorporated.
> All rights reserved.
>
> Redistribution and use in source and binary forms, with or
> without modification, are permitted provided that the
> following conditions are met:
>
> Redistributions of source code must retain the above
> copyright notice, this list of conditions and the following
> disclaimer.
>
> Redistributions in binary form must reproduce the above
> copyright notice, this list of conditions and the following
> disclaimer in the documentation and/or other materials
> provided with the distribution.
>
> Neither the name of Adobe Systems Incorporated nor the names
> of its contributors may be used to endorse or promote
> products derived from this software without specific prior
> written permission.
>
> THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND
> CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES,
> INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF
> MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
> DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR
> CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
> SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT
> NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
> LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
> HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
> CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR
> OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
> SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

- `encoding_rs` 0.8.44 (Copyright Mozilla Foundation, MIT or Apache-2.0) includes data of the WHATWG Encoding Standard — BSD-3-Clause:

> Copyright © WHATWG (Apple, Google, Mozilla, Microsoft).
>
> Redistribution and use in source and binary forms, with or without
> modification, are permitted provided that the following conditions are met:
>
> 1. Redistributions of source code must retain the above copyright notice, this
> list of conditions and the following disclaimer.
>
> 2. Redistributions in binary form must reproduce the above copyright notice,
> this list of conditions and the following disclaimer in the documentation
> and/or other materials provided with the distribution.
>
> 3. Neither the name of the copyright holder nor the names of its
> contributors may be used to endorse or promote products derived from
> this software without specific prior written permission.
>
> THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
> AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
> IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
> DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
> FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
> DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
> SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
> CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
> OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
> OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

- `alloc-no-stdlib` 2.0.4 and `alloc-stdlib` 0.2.4 — BSD-3-Clause, Copyright (c) 2016 Dropbox, Inc., All rights reserved: the three conditions and the disclaimer just above, word for word.

- `unicode-properties` 0.1.5 (MIT or Apache-2.0) and the mirrored characters of `pdf-inspector` include data of the Unicode Character Database — Unicode License v3:

> UNICODE LICENSE V3
>
> COPYRIGHT AND PERMISSION NOTICE
>
> Copyright © 1991-2026 Unicode, Inc.
>
> NOTICE TO USER: Carefully read the following legal agreement. BY
> DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
> SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
> TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
> DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.
>
> Permission is hereby granted, free of charge, to any person obtaining a
> copy of data files and any associated documentation (the "Data Files") or
> software and any associated documentation (the "Software") to deal in the
> Data Files or Software without restriction, including without limitation
> the rights to use, copy, modify, merge, publish, distribute, and/or sell
> copies of the Data Files or Software, and to permit persons to whom the
> Data Files or Software are furnished to do so, provided that either (a)
> this copyright and permission notice appear with all copies of the Data
> Files or Software, or (b) this copyright and permission notice appear in
> associated Documentation.
>
> THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
> KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
> MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
> THIRD PARTY RIGHTS.
>
> IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
> BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
> OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
> WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
> ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
> FILES OR SOFTWARE.
>
> Except as contained in this notice, the name of a copyright holder shall
> not be used in advertising or otherwise to promote the sale, use or other
> dealings in these Data Files or Software without prior written
> authorization of the copyright holder.

### Remote chat models (optional)

When the user chooses one in Paramètres › Axolithe, the chat is answered by an online service under that service's own terms, with the user's own account: ChatGPT (the user's ChatGPT Plus or Pro plan, through OpenAI's [ChatGPT plan usage for open-source and locally hosted apps](https://developers.openai.com/siwc/token-sharing-open-source); offering it in a paid application requires OpenAI's interest form first), Claude (an API key of the user's Claude Console: Anthropic does not permit third-party applications to sign in with a Claude.ai account or to use Claude subscription plans), OpenRouter (a key of the user's account made by its official OAuth PKCE sign-in), or any server « compatible OpenAI » with its own key. Axolithe never reuses the identity of another tool (Codex, Claude Code…).

## Models

Checkpoints, text encoders, VAEs, LoRAs, tokenizers and GGUF files are never distributed with Axolithe. For a workflow it ships, Axolithe can download the missing files when the user asks for it, from the repositories listed in `runner/downloads.json` (Hugging Face, and GitHub for Real-ESRGAN): the files go from their publisher to the user's computer, and a file behind a license gate needs the user's own Hugging Face account. Each model keeps its own license, which may restrict commercial use, or the countries where the model may be used, independently of Atelier's license. Before a download, the application shows the license of each file (its name, a link to its text and its limits, as written in `runner/downloads.json` after the table below), and asks the user to confirm those with conditions (LTX 2.5, MiniMax H3, Krea 2, SAM 3.1, DINOv3); the choice stays the user's.

The licenses below were read at their source on 17 November 2026. A license can change with a new version of a model: read it again before relying on it. The last column is a summary, not legal advice; the text of each license prevails.

| Model (files of the shipped workflows) | License | Limits to know |
| --- | --- | --- |
| LTX 2.5 — `Lightricks/LTX-2.5` (transformer, Gemma 4 text encoder with its projection, VAEs, latent upscaler) | [LTX-2.x Community License Agreement](https://github.com/Lightricks/LTX-2/blob/main/LICENSE-2_x) (as amended on 11 November 2026, read at its source on 5 December 2026) | A paid license from US$10 million of annual revenue, affiliates included. Not in a product or service that directly competes with Lightricks' own, or is meant to replace them, without a separate license. Outputs published must be disclosed as machine-made; watermarking and provenance features must not be removed, or the license may be revoked. |
| LTX 2.5, subjects — the Multiple Subject Reference LoRA V1 of `LiconStudio/LTX-2.5-Multiple-Subject-Reference` (`LTX-2.5-Licon-MSR-V1.safetensors`), read when a request has subject images | Apache-2.0 | It only serves with LTX 2.5 above, under its own license. |
| MiniMax H3, FastH3 Omni — `FastVideo/FastH3-Omni-Comfy`, `Comfy-Org/MiniMax-H3` | [MiniMax H3 Community License Agreement](https://huggingface.co/MiniMaxAI/MiniMax-H3/blob/main/LICENSE) | Not licensed in the European Union, the United Kingdom, the Republic of Korea and the United States of America, for the model and for its outputs alike. Elsewhere: an authorization from US$20 million of yearly revenue, "MiniMax H3" shown in a commercial product, a `NOTICE` file with any copy. |
| pi H3 — the 4-step adapter with its pixel head of `Lakonik/pi-H3` (`pi_h3_4step_dwd_adapter_int8_convrot.safetensors`), a fine-tune of MiniMax H3 computed with the FL2VA model of `Comfy-Org/MiniMax-H3` and the text encoder and VAEs of MiniMax H3 above | [MiniMax H3 Community License Agreement](https://huggingface.co/MiniMaxAI/MiniMax-H3/blob/main/LICENSE) | Not licensed in the European Union, the United Kingdom, the Republic of Korea and the United States of America, for the model and for its outputs alike. Elsewhere: an authorization from US$20 million of yearly revenue, "MiniMax H3" shown in a commercial product, a `NOTICE` file with any copy. |
| Krea 2 Turbo — `Comfy-Org/Krea-2` | [Krea 2 Community License Agreement v.1](https://huggingface.co/Comfy-Org/Krea-2/blob/main/LICENSE.pdf) | Commercial use of the model and of its outputs only under US$1 million of total annual revenue. Content filters required. Krea may end the license with 30 days' notice. |
| SAM 3.1 — `Comfy-Org/sam3.1` (finds the characters for SCAIL-2) | [SAM License](https://huggingface.co/Comfy-Org/sam3.1/blob/main/LICENSE) (Meta) | Redistribution under the same license, with its copy. No use for military, nuclear or weapons purposes. |
| MOSS Image — `Comfy-Org/MOSS-Image`, from `OpenMOSS-Team/MOSS-Image-SFT`, with its Qwen3.5-9B text encoder | Apache-2.0 | Its VAE is the FLUX.2 VAE of Black Forest Labs, published under Apache-2.0 with FLUX.2 [klein] 4B and the FLUX.2 small decoder; the file used here, repackaged by Comfy-Org, carries no license label of its own. |
| Qwen-Image-Edit 2511 — `Comfy-Org/Qwen-Image-Edit` (INT8 conversion of `Qwen/Qwen-Image-Edit-2511`), with the Qwen2.5-VL-7B text encoder of `Comfy-Org/Qwen-Image` (8-bit float), the Qwen-Image VAE and the tokenizer of Krea 2, and the step LoRA of `lightx2v/Qwen-Image-Edit-2511-Lightning` (8 steps) | Apache-2.0 for Qwen-Image-Edit-2511, its conversion, Qwen2.5-VL-7B and Qwen-Image-Edit-2511-Lightning | Read at their source on 24 November 2026. |
| MOSS-SoundEffect v2 — `OpenMOSS-Team/MOSS-SoundEffect-v2.0`, with its Qwen3-1.7B text encoder | Apache-2.0 | |
| Dictée (Paramètres › Axolithe) — Qwen3-ASR 1.7B, the GGUF files of `ggml-org/Qwen3-ASR-1.7B-GGUF` (`Qwen3-ASR-1.7B-Q8_0.gguf` and its audio projector `mmproj-Qwen3-ASR-1.7B-BF16.gguf`), converted from `Qwen/Qwen3-ASR-1.7B` and run by llama.cpp | Apache-2.0 | Read at its source on 26 November 2026. |
| Voix (0.6.720) — ZONOS3 Mini, the GGUF files of `ggml-org/ZONOS3-Mini-GGUF` (`ZONOS3-Mini-Q8_0.gguf` and its speaker projector `mmproj-ZONOS3-Mini-F32.gguf`), converted from `Zyphra/ZONOS3-Mini` and run by llama.cpp | Apache-2.0 | Read at its source on 5 December 2026. What it says is written as a voice of synthesis in the sheet of its file. A recording is copied only when the user says it is their voice or that they have the consent of the person. |
| ACE-Step 1.5 XL — `ACE-Step/acestep-v15-xl-sft-diffusers` | MIT | |
| Wan 2.1 SCAIL-2 — `Comfy-Org/SCAIL-2`, with the UMT5 and CLIP encoders of `Comfy-Org/Wan-2.1`, the Wan VAE and the lightx2v LoRA of `Kijai/WanVideo_comfy` | MIT on the model page of `zai-org/SCAIL-2`, Apache-2.0 for its code, for Wan 2.1 and for lightx2v | `Kijai/WanVideo_comfy` declares no license of its own; its files are conversions of Apache-2.0 ones. |
| Wan 2.2 image to video 14B — `obsxrver/ComfyUI-Native-INT8_ConvRot` (INT8 conversions of `Wan-AI/Wan2.2-I2V-A14B`), with the UMT5 encoder of `Comfy-Org/Wan-2.1`, the Wan VAE of `Kijai/WanVideo_comfy` and the two step LoRAs of `lightx2v/Wan2.2-Lightning` (I2V-A14B, 4 steps, rank 64) | Apache-2.0 for Wan 2.2, Wan 2.1 and Wan2.2-Lightning | `obsxrver/ComfyUI-Native-INT8_ConvRot` and `Kijai/WanVideo_comfy` declare no license of their own; their files are conversions of Apache-2.0 ones. |
| Wan 2.2 Fun Camera 14B — `Comfy-Org/Wan-2.2` (8-bit float repackaging of `alibaba-pai/Wan2.2-Fun-A14B-Control-Camera`, itself a fine-tune of `Wan-AI/Wan2.2-I2V-A14B`), converted on the user's computer to the INT8 format of the engine, with the UMT5 encoder, the Wan VAE and the two step LoRAs of Wan 2.2 above | Apache-2.0 for Wan 2.2 Fun Camera, its repackaging, Wan 2.2, Wan 2.1 and Wan2.2-Lightning | Read at its source on 22 November 2026. |
| SeedVR2 7B — `Comfy-Org/SeedVR2` | Apache-2.0 | |
| Real-ESRGAN x2plus, x4plus — releases of `xinntao/Real-ESRGAN` | BSD-3-Clause | |
| RIFE 4.26 — `Comfy-Org/Frame-Interpolation` | MIT | |
| Changer la caméra (LTX 2.5) — the CrossView-Warp v2 IC-LoRA of `Cseti/LTX2.3-22B_IC-LoRA-CrossView-Warp_v2` (trained on LTX 2.3) and the depth of MoGe-2 ViT-L of `Comfy-Org/MoGe` (`geometry_estimation/moge_2_vitl_normal_fp16.safetensors`, the weights of `Ruicheng/moge-2-vitl-normal`), with the files of LTX 2.5 above | Apache-2.0 for the IC-LoRA; MIT for MoGe-2 (Copyright (c) Microsoft Corporation), whose DINOv2 encoder is under Apache-2.0 | What it makes with LTX 2.5 stays under the LTX license above. The [attribution of the LoRA](https://huggingface.co/Cseti/LTX2.3-22B_IC-LoRA-CrossView-Warp_v2/blob/17a34a4664586131340d68f73c4aa3152ed27efc/ATTRIBUTION.md) lists the CC-BY assets its training scenes were rendered with; it stays with the weights, which Axolithe does not distribute. Read at their source on 22 November 2026. |
| Objets 3D — TRELLIS-image-large of `microsoft/TRELLIS-image-large` (the four networks of the mesh and `pipeline.json`, and from 0.6.576 the decoder of the Gaussians `slat_dec_gs_swin8_B_64l8gs32_fp16`, for the colours and the texture), with the DINOv2 ViT-L/14 encoder with registers of Meta (`dinov2_vitl14_reg4_pretrain.pth`, from `dl.fbaipublicfiles.com`) and, to cut the object out of its background (0.6.573), BiRefNet of `ZhengPeng7/BiRefNet` (`model.safetensors`, kept as `birefnet_general_fp16.safetensors`) | MIT for TRELLIS-image-large (Copyright (c) Microsoft Corporation); Apache-2.0 for DINOv2; MIT for BiRefNet (Copyright (c) 2024 ZhengPeng) | Read at their source on 1 and 2 December 2026. |
| Objets 3D, TRELLIS.2 (0.6.577) — TRELLIS.2-4B of `microsoft/TRELLIS.2-4B` (`pipeline.json` and the networks of the structure, of the shape and of the texture, without its encoders), with the decoder of the structure of TRELLIS-image-large (`ss_dec_conv3d_16l8_fp16`), the DINOv3 ViT-L/16 encoder of Meta (`facebook/dinov3-vitl16-pretrain-lvd1689m`, behind a license gate) and BiRefNet above | MIT for TRELLIS.2-4B and TRELLIS-image-large (Copyright (c) Microsoft Corporation); [DINOv3 License](https://ai.meta.com/resources/models-and-libraries/dinov3-license/) (Meta) for DINOv3 | DINOv3: commercial use allowed; no use for military, warfare or weapons purposes, nor against export controls or sanctions; a copy of its license with any redistribution (it downloads with its `LICENSE.md`). TRELLIS.2 asks for RMBG-2.0 to cut the background (non-commercial): BiRefNet is used instead. Read at their source on 2 December 2026. |
| Maquette 3D (not offered by the application yet, 0.6.535) — the Layout to Render IC-LoRA of `Lightricks/LTX-2.5-22b-IC-LoRA-Layout-To-Render` (`ltx-2.5-22b-ic-lora-layout-to-render-1.0.safetensors`, behind a license gate), and the depth of Depth Anything V2 Small of `depth-anything/Depth-Anything-V2-Small-hf`, with the files of LTX 2.5 above | [LTX-2.x Community License Agreement](https://github.com/Lightricks/LTX-2/blob/main/LICENSE-2_x) for the IC-LoRA; Apache-2.0 for Depth Anything V2 Small | The IC-LoRA has the limits of LTX 2.5 above. Read at their source on 30 November and 1 December 2026. |
| Text encoders and VAE used by the models above: Gemma 4 12B (LTX 2.5), Qwen3-VL-4B and the Qwen-Image VAE (Krea 2; the VAE also for Qwen-Image-Edit), Qwen3-VL-32B (MiniMax H3) | Apache-2.0 | They come inside the repositories of their models. |
| Tokenizers — `Qwen/Qwen2.5-7B-Instruct`, `openai/clip-vit-large-patch14` | Apache-2.0; MIT (license of `openai/CLIP`) | The model page of the CLIP tokenizer declares no license. |

The acceptable use policies that the LTX and Krea licenses refer to are part of them and are not summarised here. The chat model is the user's choice and keeps the license of its publisher.

The two sound models chosen for Axolithe's own engine allow commercial use without a revenue or usage cap: [ACE-Step 1.5 XL](https://huggingface.co/ACE-Step/acestep-v15-xl-sft-diffusers) (music, MIT) and [MOSS-SoundEffect v2](https://huggingface.co/OpenMOSS-Team/MOSS-SoundEffect-v2.0) (sound effects, Apache-2.0, with a Qwen3-1.7B text encoder under Apache-2.0).
