# Axolithe's generation engine

This folder is Axolithe's own generation engine: local PyTorch/Diffusers pipelines, started by the server of Axolithe. It never imports the ComfyUI runtime; the separate `comfy-kitchen` package only supplies CUDA INT8 kernels.

The server owns one Python worker (`python -m runner --config …`), idle on the processor between two jobs. Before a generation the server validates the resolved job, unloads a local chat model and its vision projector (unless making the creation beside it is shorter: `beside.py` says so, and keeps to the room it said), runs the pipeline, checks that video memory was released, then reloads the chat model. Cancelling terminates and reaps the worker. A worker failure does not close the chat server.

## What runs here

A family (`runner/families/*.json`) describes a model: its components, its settings, the tasks it takes and the hardware it needs. It also says what the model is for (`usages`: a rank for each use, the highest first, with the `source` and `date` of any published ranking) and what its licence is (`model.license`: `open`, `open_except_arms` or `conditions`, its name and its address): the application chooses from that, no code names a model. Its pipeline is in `runner/pipelines/`, its model code in `runner/models/`, and what videos share (frames, continuation, export, sound) in `runner/video/`. A family takes no code from another, so that any can be taken out (`tests/test_families_apart.py`).

| Family | Tasks | Needs an NVIDIA card |
| --- | --- | --- |
| Krea 2 | images, edits of an image | yes |
| MOSS Image | images: posters, layouts, written text | yes |
| Qwen-Image-Edit (`qwen_image_edit`; 0.6.264: Qwen-Image-Edit-2511 and its Lightning LoRA, 8 steps; in the Studio, offered to Axolithe only once « Proposé à Axolithe » is switched on) | an image modified with words, from one to three images | yes |
| LTX 2.5 | videos with sound, continuations | yes |
| MiniMax H3 | videos with sound, continuations | yes |
| Wan 2.1 SCAIL-2 | a character replaced in a video; the character of an image animated by a video (`mode: animate`, 0.6.185: the engine only, not asked by the application yet) | yes |
| Wan 2.2 | an image animated (image to video, two models) | yes |
| Wan 2.2 Caméra (`wan22_camera`; shipped since 0.6.223, its two files converted to INT8 on the user's computer once downloaded) | an image animated along a camera movement that is named: Wan 2.2 Fun Camera, the two models of Wan 2.2 with an adapter that reads where the camera is at each frame (`runner/video/camera.py`) | yes |
| Wan 2.2 Texte (`wan22_text`; its two files converted to INT8 on the user's computer once downloaded) | a video from a text alone, without sound: the two models of Wan 2.2 that are given no image, each tried on a known picture before its first video (`runner/models/trial.py`) | yes |
| Changer la caméra (`ltx25_refilm`; 0.6.242, asked by hand in the Studio only) | a video made filmed again from another camera, its scene, gestures and sound kept: the depth of each frame by MoGe-2 (`runner/models/moge2.py`), the clip drawn from the new camera (`runner/video/camera_warp.py`), then LTX 2.5 with the CrossView-Warp IC-LoRA and its two reference videos (`runner/video/refilm.py`) | yes |
| SeedVR2 | image upscaling and restoration | yes |
| Real-ESRGAN (image, video) | upscaling | no |
| RIFE | frame interpolation | no |
| ACE-Step 1.5 | music | no |
| MOSS-SoundEffect v2 | sound effects | no |

Every family has its pipeline here, **MOSS Image** included since 0.6.124 (`runner/pipelines/moss.py`): no other program is asked for a creation.

The workflows shipped with Axolithe are the JSON files of `runner/workflows/`, replaced by updates; `runner/workflow-history.json` lists the fingerprints of their earlier versions, so that a copy the user never edited follows the new one. The user's own workflows and edits live in `workflow/` at the root. `runner/downloads.json` says where each file of a shipped workflow can be downloaded from, with its size, its SHA-256 and its license.

## Setup

On Windows and Linux x64, Axolithe prepares a private Python 3.13 environment and its libraries in `data/runtime/` the first time generation needs it. No system Python is required or modified: Python is not registered with Windows and the system PATH is not changed. The first setup downloads several GB; later launches reuse the environment. The chat stays available meanwhile.

The [uv-managed Python installation](https://docs.astral.sh/uv/guides/install-python/) and the versions of the libraries are pinned: `pyproject.toml` declares the supported packages, and `uv.lock` locks their transitive dependencies and wheel hashes. PyTorch comes from the official CUDA 13.0 wheel index. Python, uv, libraries, temporary files and caches stay in `data/`, which Git ignores and updates preserve.

At every start `uv sync --locked` makes sure each locked package is installed. The libraries are then imported in a process of its own (7 s) to make sure they open: once per lock, and again whenever uv installed or removed something; while nothing changed and the engine imports its libraries as it starts, that import is left to the engine (0.6.110), which says when one does not open. The application then makes the whole check again.

After an application update, the libraries are checked by the new version, once its sources (including `pyproject.toml` and `uv.lock`) are in place. Synchronization keeps the same `data/runtime/venv`, installs only the missing or changed locked packages and reuses the others. If it is interrupted, the chat stays available, generation stays unavailable until it succeeds, and a later launch tries again.

For a release that changes the libraries, update `pyproject.toml`, regenerate `uv.lock` with `uv lock --project runner`, test and publish both files together. Startup uses `uv sync --locked`: a stale or missing lockfile produces a visible environment error instead of resolving untested versions on the user's computer.

The worker starts offline (`HF_HUB_OFFLINE`, `TRANSFORMERS_OFFLINE`) and with `-s`, apart from the user's own Python packages. It downloads nothing: model files are downloaded by the server, and only when the user asks.

## A language model published as a folder

`python -s -m runner.to_gguf` writes such a folder as a GGUF, on the processor: the converter is llama.cpp's own (`runner/llama_cpp`, whose `README.md` says how to renew it), closed to the code of a model and to the network. With `--outline` it writes the headers alone, which is enough for llama.cpp to say what it can do with the model.

`python -s -m runner.lora_to_gguf` does the same for a LoRA published for a language model (`adapter_config.json` and its weights): it finds the `config.json` that describes the model among the folders it is given, sets the strength of each pair as PEFT applies it, and lets llama.cpp's converter write the rest.

## The factory: a language model reduced by the cards

`runner/factory` studies a language model and writes its versions on the NVIDIA cards, in minutes. `--study STUDY.json` and `--plan PLAN.json` go with `runner.to_gguf` for a folder, with `runner.factory` for a GGUF; `--learn ASKED.json`, with `runner.factory` and a version, whatever its original is. What to choose stays the application's: the factory measures, then writes what it is told.

- `original`, `container`, `lazy`: the tensors of an original, row by row: where they lie in its files, or what the converter computes of them. A matrix already in 8 bits is unpacked as it is read (`rounding/types.py`, `PACKED`), and copied byte for byte when the version keeps it so. A model the converter knows needs nothing here.
- `line`: the assembly line. Several pieces go forward on each card, read while others are computed. `room` says how much each may take: a share of what is free at that moment, on the card, in the RAM and in what Windows can still promise, less what the process holds already. When another program takes that room meanwhile, the work begins again by itself, from where it was.
- `disk`, `output`: reading and writing past the system's cache. What is written is noted beside the file: stopped, even by force, the same command goes on from there. It stops before a disk is full (`spared`), and says what ran out, the disk or the memory (`short`).
- `rounding`: the types of ggml, on the card. `plain` gives the very bytes of `llama-quantize`; for the types whose weights are written by groups (`GRIDS`), it tries every point of their table where `llama-quantize` tries a few. `replay` carries each error on to the next weights, for the types made of blocks of 256: a matrix 896 or 1,152 columns wide takes none of them, and `plain` rounds it. `reading` goes the other way: what the bytes of a type say, and where each block keeps its scale. A type or a way of rounding is a file.
- `engine`, `shared`: llama.cpp, called in the same process, and its numbers seen where they lie on the card. What this knows of its structures is checked before anything is opened: another version, or one that does not compute on NVIDIA cards, is refused (`unknown`).
- `hearing`, `heard`: what each matrix hears while a version reads texts, and the file it goes to, read again for every size; made again alone when it is gone (`only_heard`).
- `judging`: how far each type moves what comes out of a matrix. `probing`: how much the answers mind when a matrix is moved so; `weighing`: what is read and moved for that, and what is made of it. Pieces of text change from a matrix to the next, each matrix is told as a part of what all of them lose together, and those that make a tenth of a loss are moved as each of their types. The matrices of experts are moved four layers at a time: one alone does less than the floor.
- `shaping`: for these, the errors are laid where a rounding leaves them, and not alike for every column: without it, the last layers of Qwen 4 seemed to cost nothing, and they cost most.
- `gauging`: what carrying the errors on gains on this model, on texts it is not set on.
- `whole`: what whole versions lose, read at once with all their matrices moved: what is told of a version, where a sum of what each matrix loses would not do.
- `tuning`: once a version is written, or whenever it is asked, the scales of its blocks learn from the answers its reader gave during the study (`lessons`: a small file, kept for good). It is a program of its own, that begins with all the room the writing gave back. `calculation` takes from the engine itself, operation by operation, what it computes, and cuts it where one tensor goes through; `passing` keeps what the engine finds at each cut as it reads, then does the few operations between two cuts again in PyTorch (`operations`, `products`), from the last to the first, and goes back through them; `learning` moves each scale, a thousandth at a time at the most, and keeps the average of the places it went by, as good whenever it stops. An operation it does not know is taken as the engine finds it. `placing` says where the version lies meanwhile: whole on a card, on all of them, or on them but for some matrices, the widest first and spread over the layers, that stay in its file: the engine has the cards read them there each time (`Model`, `aside`), and their scales of now are put in each copy. It learns the same, only slower, and it is given less of the cards each time the room runs out all the same. What it could not do is said (`unlearnt`: `memory`, `engine`, `else`). Now and then `tuner` looks at what it gained on pieces it does not learn from, and says it with what is to come (`gains`); it stops when it gains no more, or at the step the application asks for (`orders`: a line of JSON on its input), and keeps the best it was. Nothing else of the file changes, and only if the version is closer to its original on texts no one learnt from, compared before and after with answers noted apart (`comparing`).
- `comparing`: how a version answers beside its original, on texts the study does not read. When the original goes on the cards, its answers are noted during the study; each version then answers before and after it learns (`judged`).

What the recipe sets is told, never written here: how much each kind of text counts, how much is added to how the columns go together (`share`, `unsettled`, `cleaned`). To set each layer on what the version made so far sends it, the originals of the rows and the file of what is heard would come from elsewhere; nothing else would change.


## Diagnosis

Each stage of a generation (time, video memory, what failed) is appended to `data/generation-journal.jsonl` as it happens, so a generation that hangs, fails or is cancelled can be read afterwards; the file keeps the recent ones. `data/runner-errors.log` keeps the tracebacks.

## LTX 2.5

**Large LTX 2.5 videos run in two passes**, as the model's own recipe does, when the optional `upscaler` component (the ×2 latent spatial upscaler) is set and the shorter side is at least 512 px: eight steps at half the size, the latents doubled by the upscaler, then three steps at the full size with the start image held exactly. Without the upscaler the eight steps run at the full size: several times slower, and beyond what a 12 GB card holds at 896×1600.

The distilled LTX 2.5 pipeline takes 8 steps, CFG 1, dimensions divisible by 32 and frame counts of 8n+1. Its audio VAE is required even when no sound is exported.

## Formats of a model file

The same weights go under several names, one tool after another. What a family takes is written in its manifest: `naming` of a component gives the prefixes to take off (`prefixes`), how the names begin and how they begin for the engine (`renames`, `{}` being a number), and the tables a `.pth` keeps its weights in (`inside`). The engine (`runner/models/naming.py`) and the application (`rust/crates/axolithe-models/src/rangement.rs`) read the same rule, so neither takes a file the other refuses; every weight must then find its place at its size. `runner/tests/fixtures/modeles/` holds the headers of public files, and `modeles-verdicts.json` what both must answer of them.

A model in several files is read as one. The application joins them (`axolithe_models::reunis`: an index, a series, a part kept in a file of its own, which the signature of the family describes under `apart`) and gives them with the job, in order (`pieces`); the first stands for them all in the engine (`runner/models/pieces.py`), and nothing is written or copied. Such a file is read by one thread where a whole one is read by several, when it finds no room in RAM.

A model saved by diffusers names its weights its own way (Krea 2: `img_in` for `first`). Where the engine builds the model from the table diffusers has for it, both names are read, in the model and in its LoRAs, by that table (`runner.models.naming.through`): no list of names is kept here, but the two or three by which the application knows the family.

A file quantised by torchao (Unsloth's) keeps the same numbers under other names, and says what they are in its header: it is told once as the others are, for every family (`runner/models/torchao.py`), its rotation included. Integers of 8 bits and 8-bit floats are read, with one scale a row or one for the matrix; any other type, block, setting or rotation is refused with its name. A file in the layout of diffusers may also lack a part (the « connectors » of LTX 2.5): the refusal says so.

Upscalers other than Real-ESRGAN (DAT, HAT, SPAN, Compact, RealPLKSR, SwinIR…) are computed by spandrel (`runner/models/enlargers.py`). The networks taken, and the names each is known by, are in `runner/networks.json`: what spandrel itself looks for, checked by a test and read by the application too. Real-ESRGAN keeps its own code. The file is never opened by spandrel's loader, and a model is tried once on a small picture before it serves: brought back to its size, what it gives must be that picture.

The sizes of a model are read from its file (MOSS Image, SeedVR2 7B and 3B, RIFE, Real-ESRGAN), and every weight must fit. Where the sizes do not tell the whole computation, only the versions known are taken: RIFE « 4.25 heavy » is, « 4.25 lite » is not (its public ports do not agree on its scales).

The engine reads safetensors files, in the precision they store: INT8 ConvRot (the note `.comfy_quant` beside each layer), 8-bit floats (« fp8 scaled » or not), 16 and 32-bit floats. On an RTX 4070 Super the INT8 files are the fast ones: a layer computes three times faster from 8-bit integers than from floats, whatever the floats were stored as (LTX 2.5: 1.25 s a step against 2.74 s from an « fp8 scaled » file), and INT8 ConvRot rounds less than 8-bit floats do (measured on 19 November 2026).

`python -s -m runner.convert SOURCE TARGET.safetensors` writes a model's file again as INT8 ConvRot: an original in 16 or 32-bit floats (its blocks; what is alone of its kind stays in 16 bits, as in the files published for these models), an « fp8 scaled » safetensors file, or a GGUF file (Q8_0, Q4_0, Q4_1, Q5_0, Q5_1, Q4_K, Q5_K, Q6_K; `runner/models/gguf.py` reads them without llama.cpp). 20 GiB of LTX 2.5 take 40 s. GGUF files are not read in place: they are converted first. With `--device cpu` it runs on the processor (86 s for 14 GiB of Wan 2.2 Fun Camera, 30 s on the card): what the application does of a file it downloaded in a format the engine does not read (`convert` in `downloads.json`), so that the card stays with whatever holds it.

## LoRAs

Krea 2, LTX 2.5, MOSS Image, Qwen-Image-Edit, the three Wan 2.2 and SCAIL-2 read the LoRAs of the user through one path (`runner/models/adapters`): `check` refuses a file from its header, before the chat model is unloaded, and the pool applies the others as the layers run. A kind of adapter is a module of that folder, and adding one touches nothing else: LoRA (PEFT, diffusers, kohya; rsLoRA by its alpha), LoKr, LoHa, GLoRA, OFT and BOFT, IA3, whole differences (`diff`, `diff_b`, `diff_m`, `w_norm`, `b_norm`), and DoRA over the first four, on the outputs or on the inputs. A file may mix them, and several files add up in any order.

Each kind gives the same form (`form.py`): small matrices whose product is added to what the layer gives, factors or small rotations on what it reads or gives, and what is added to its bias. The weights are never changed: written again in INT8, a LoRA that moves a layer by 3 % loses a quarter of what it adds, and 0.2 % beside it. DoRA, GLoRA and the factors of PEFT on a bias read the model's own matrix once, as the model is built.

The layer a tensor is for is found by the names of the model's own file, or by those diffusers has for them, whatever the tool puts before them, with `_` for `.` or not (`names.py`): there is no list of LoRAs. Three matrices one file keeps as one (`qkv`) may be apart in the other. A family drawn by two models (Wan 2.2) gives a file that says « high » or « low » to its own, and any other to both (`shared.py`).

The `loras` of a manifest are all a family needs to take them: `max` and `strength`, `says` (patterns of what a LoRA of this model calls it in its header; another name is told to the user, and stops nothing), and for a family of several models `parts` (the component of each, its name for the user, how a file says it is for it) and `ignore` (what only looks like it). Its pipeline gives `check_lora(entries, model)` and opens them in its pool. The Studio asks the engine what the model chosen takes of the folder (`loras` of the protocol, `library.py`).

`runner/tests/fixtures/loras.json` holds the headers of public LoRAs (names, types and sizes), what each is and the models that take it.

## Checks

From the root of the repository, with the interpreter of the private environment (`data/runtime/venv/Scripts/python.exe` on Windows, `data/runtime/venv/bin/python` on Linux):

```sh
python -s -m unittest discover -s runner/tests
```

The tests need no graphics card and no model file. Code style: `ruff format --config runner/pyproject.toml` on the files you touch (lines of 120 characters at most).

`python -s -m runner.bench <family> …` runs a pipeline alone, outside the application, to measure it (see the top of `bench.py`; each family says its options in `runner/benches/`).

Generation on Linux has not been tried on a real card yet.
