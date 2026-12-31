<p align="center"><a href="README.fr.md">Lire en français</a></p>

<p align="center"><img src="public/favicon.svg" width="72" alt="Axolithe logo"></p>

<h1 align="center">Axolithe</h1>

<p align="center"><strong>Local-first AI studio for Windows. Chat, agents, images, video, sound and 3D in one app, on your own GPU.</strong><br>
Rust app, Python creation engine, llama.cpp for chat. Bring your own models. No subscription.</p>

<p align="center"><a href="../../releases/latest"><strong>Download for Windows</strong></a> · <a href="#numbers">Numbers</a> · <a href="#test-it-on-your-card">Test it on your card</a> · <a href="#what-doesnt-work-yet">What doesn't work yet</a></p>

<p align="center"><em>The interface is in French.</em></p>

<p align="center"><a href="docs/videos/peintre.mp4"><img src="docs/images/peintre.webp" width="720" alt="A painter in a wildflower meadow. A blue butterfly leaves her paint-stained fingers, crosses the field and lands on her canvas."></a></p>

<p align="center"><em>One continuous 8-second shot, 1920 × 1088 with sound, made in Axolithe 0.7.371 on an RTX 3090 in 4 min 50 s, model loading included. At 1344 × 768, with the model already loaded, the same request takes 1 min 41 s. LTX 2.5 INT8, with first and last frames from Krea 2. <a href="docs/videos/peintre.mp4">Watch it with sound</a>.</em></p>

<p align="center"><img src="docs/images/accueil.webp" width="900" alt="Axolithe's home screen: one text box, with an example video request being typed"></p>

| 17 s | 72 s | 100+ tokens/s | 1.2 s |
| :---: | :---: | :---: | :---: |
| First Krea 2 image, 1024 × 1024, on an RTX 3090. The next ones take 9 to 11 s. | A 6-second LTX 2.5 video with sound, 1344 × 768, on an RTX 3090. | A 30B LLM on a single 24 GB card, with speculative decoding. 39 without it. | From sending a message in a new chat to the first word, with a 35B MoE, after closing and reopening the app. |

Every number comes with its card, its version and its conditions, [below](#numbers).

<p align="center"><img src="docs/images/conversation.webp" width="900" alt="A chat: a request for a photo of a fishing harbour before sunrise, with the generated image below it"></p>

<table align="center">
<tr>
<td align="center"><img src="docs/images/port.webp" width="280" alt="A fishing harbour before sunrise"><br>15 s</td>
<td align="center"><img src="docs/images/chien.webp" width="280" alt="A wet border collie on a windy cliff"><br>18 s</td>
<td align="center"><img src="docs/images/potiere.webp" width="280" alt="A potter at her wheel"><br>17 s</td>
</tr>
<tr>
<td align="center"><img src="docs/images/rue.webp" width="280" alt="An old street at night in the rain"><br>14 s</td>
<td align="center"><img src="docs/images/mains.webp" width="280" alt="Weathered hands mending a fishing net"><br>15 s</td>
<td align="center"><img src="docs/images/figues.webp" width="280" alt="Three ripe figs on wet slate"><br>16 s</td>
</tr>
</table>

<p align="center"><em>Six Krea 2 images, with the time Axolithe showed for each: 8 steps, about one megapixel, RTX 3090, model already loaded, no chat model open (0.7.371). The last two are cropped here. Nobody in these pictures is real. Every image and video on this page was made with Axolithe; the chats shown are examples.</em></p>

## Why new chats start fast

Before it answers anything, the model has to read about 11,500 tokens of instructions and tool definitions. Axolithe has it read them once, saves the model's state to disk (about 340 MB), and loads that state back in under 0.4 s. It works like a bookmark: close the app, reopen it, start a new chat, and the model picks up right after the instructions.

| First word of a new chat | Qwen 4 35B | Muse Glimmer 30B |
| --- | --- | --- |
| The very first time | 4.1 s | 9.1 s |
| After closing and reopening Axolithe | **1.2 s** | **1.7 s** |

<sub>0.7.371, 27 December 2026, one run each, cards reserved. Timed once the model is loaded, which takes about 20 s. Qwen 4 runs on both cards, Glimmer on the RTX 3090.</sub>

## Numbers

Measured on 27 December 2026 unless noted, on Windows 11, with an **RTX 3090** (24 GB, capped at 280 W) and an **RTX 4070 SUPER** (12 GB, PCIe 4.0 ×4). "Before" always means an earlier version of Axolithe. We have not benchmarked any other software.

### Creation

| What | Card | Result | Version |
| --- | --- | --- | --- |
| Krea 2 Turbo INT8, 1024 × 1024, 8 steps | RTX 3090 | **17 s** for the first image, then 9 to 11 s | 0.7.362 |
| Same | RTX 4070 SUPER | **19 s** for the first image, then 11 to 13 s | 0.7.362 |
| LTX 2.5 INT8, 1344 × 768, 6 s with sound | RTX 3090 | **72 s** | 0.7.362 |
| UltraSharp V2 upscale, 768 to 3,072 pixels a side | RTX 4070 SUPER | peaks at 4.8 GiB of VRAM; 0.35 GiB with the Lite version | 0.7.369 |
| LTX 2.5 converted from BF16 to INT8 in the Lab | | **39 to 20 GiB in 2 min 12 s** | 0.7.370 |
| Qwen 4 35B A3B shrunk for 24 GB and 128K, from the published folder | RTX 3090 | **ten minutes**, study included; 36% less divergence from the original than a Q4_K_M | 0.7.376 |

<details><summary>Conditions</summary>

- **Engine time only.** The engine is running, the model is not loaded, the chat is closed. The time shown in the app includes preparation, so it is longer.
- **Krea 2.** The first image loads the model. The next ones use a new prompt (11 and 13 s) or the same prompt (9 and 11 s). No prompt enhancement, which is what Axolithe does when your prompt is already detailed.
- **LTX 2.5.** Distilled model, 145 frames from a start image, 8 steps plus a full-size refining pass. One run.
- **Qwen 4, shrunk.** Divergence is Kullback–Leibler against the 16-bit original, over 138 passages of 512 tokens from 23 kinds of text the study never read. The Q4_K_M was made by llama.cpp from the same notes. Ours takes 20.3 GB on the card instead of 22.0, and 42.1 GB on disk instead of 36.1. It writes 11% slower: 128 tokens/s instead of 144. A version also learns from the original once it is written (since 0.7.379), or later, when you ask (since 0.7.380). That time is not counted here.
- **How quiet the machine was.** For the 0.7.362 timings the cards were reserved, but we did not check that the rest of the computer was idle. It was idle for the 0.7.370 conversion.

</details>

<p align="center"><img src="docs/images/studio.webp" width="900" alt="The Studio: prompt on the left, video in the middle, takes on the right, timeline at the bottom"></p>

### Chat and agents

| LLM | Cards | Generation | Context window |
| --- | --- | --- | --- |
| Muse Glimmer 1.5 30B, INT4, with its DFLASH draft model (speculative decoding) | RTX 3090 only | **102 to 123 tokens/s**; 134 to 210 when copying text | 262,144 |
| Same, without DFLASH | RTX 3090 only | 39 tokens/s; 36 to 37 when copying | 262,144 |
| Qwen 4 35B-A3B (MoE), Q4_K_M | RTX 3090 + RTX 4070 SUPER | **90 to 98 tokens/s**; 95 to 106 when copying; prompt processing around 3,000 tokens/s | **524,288** |

| Under load, and over time | Result | Version |
| --- | --- | --- |
| Ten new chats sent in the same second | all ten answered in **17 s** with Qwen 4 (both cards), **27 s** with Glimmer | 0.7.349, 26 December |
| Picking a long chat back up after a second image | **450 tokens re-read out of 20,922** | 0.7.370, and 450 out of 20,095 in 0.7.371 |
| Idle interface on a 240 Hz screen | **33 frames drawn per second**, 238 before, so the GPU stays free for your models | 0.7.362 |

<details><summary>Conditions</summary>

- llama.cpp b13712 with CUDA, GGUF models (a variant of the model for Qwen 4), 8-bit KV cache, quiet machine.
- **Generation.** About 200 words of free writing, then one passage copied three times. Copying is the best case for speculative decoding, so the first number is the one to expect from a real answer.
- **Glimmer.** Versions 0.7.362 to 0.7.371, same evening. The run without DFLASH used a development build that failed to load it, with two copied passages.
- **Qwen 4.** Versions 0.7.362 to 0.7.371, same evening. One copied passage out of twelve dropped to 49 tokens/s. We don't know why.
- **Context window.** This is the size that was open. Speed was measured after reading 14,000 to 18,000 tokens, not with a full window.
- **Ten chats.** With a model that had been used once before. The very first time, Glimmer took 93 s.
- **After an image.** In one trial out of two, the first image made the model re-read everything (19,039 tokens). Fixed since.

</details>

<p align="center"><img src="docs/images/tableau.webp" width="900" alt="A chat answer: a table comparing BF16, INT8 and Q4_K_M, with generation speed below"></p>

### Before every release

**2,957 tests** for the Rust app, **2,103** for the interface code, **918** for the creation engine (50 of them skipped on our machine), and **609 interface steps** replayed in a browser (0.7.371).

We also remade 14 creations with the same seeds on two versions, 0.7.362 and a development build. Images and videos came out identical, pixel for pixel. Only LTX 2.5 sound varies slightly from run to run.

## What it does

- **Create by chatting.** Say what you want. Axolithe picks a model, a format and a length, you change what you like, then hit go. A failed creation keeps its settings.
- **Create by hand in the Studio.** Video, image, sound or 3D, with your own start images and a queue. Edit a take, animate it, upscale it, or smooth out a video.
- **Make a film shot by shot.** Redo one bad shot without touching the rest. Play the timeline, export it.
- **Move the camera** around the subject with the mouse or the keyboard, for models that support it.
- **Hand work to agents.** They read, search, write and edit files, run commands, search the web, and split the job between sub-agents while you keep chatting. They read Word, Excel, PowerPoint and PDF, and follow `AGENTS.md` or `CLAUDE.md`. You can review every step, and one click restores your files.
- **Plug in your tools.** **MCP** servers and **skills** (`SKILL.md`, the open format).
- **Mock up a page or a screen.** Live HTML, right in the chat, with every version kept.
- **Shrink a model in the Lab.** Turn a 16-bit chat model (a GGUF, or the published folder), or a Q8 GGUF when that is all you find, into a version made for your card. Axolithe studies it, keeps more bits where the answers depend on them, and ranks its version among the usual ones. It leaves room for the context, the vision and the draft that guesses the next words (MTP or DFLASH), which you can switch off. Image and video models become INT8. The page tells you first whether it will fit.
- **Remember.** Axolithe keeps the lasting things you tell it. See them, fix them, delete them, or turn memory off.
- **Dictate.** One click installs the speech model (2.6 GB). Audio stays on your computer.
- **Find anything** in the Archives, by prompt, model, chat or film.

<p align="center"><img src="docs/images/lab.webp" width="900" alt="The Lab: Qwen 4 in 3D, one tower per part, one floor per bit, and its smaller version ranked among the usual ones"></p>

## Install

**Windows**

1. Get `Installer-Axolithe-<version>-windows-x86_64.exe` from the [latest release](../../releases/latest). It is about 57 MB.
2. Run it and pick a folder. It downloads the engines your computer needs. If it gets interrupted, it resumes. The Studio (images, videos, sounds, 3D: 2.1 GB more) can be added here, or later in Axolithe with the "+" at the top right.
3. Windows may say "Windows protected your PC", because the app has no Windows code-signing certificate. Click "More info", then "Run anyway".

**Linux** (x86_64, WebKitGTK 4.1): get `Installer-Axolithe-<version>-linux-x86_64.tar.gz`, extract it, then run `Installer Axolithe.sh` (right-click, "Run as a program", or from a terminal). If WebKitGTK is missing, it says what to install.

**Mac** (Apple Silicon): **a trial version, never opened on a real Mac by us.** Open `Installer-Axolithe-<version>-macos-aarch64.dmg` and run the app once; macOS blocks it, because we have no Apple certificate. Then open System Settings, Privacy & Security, scroll down, click "Open Anyway", and confirm with "Open". Creating images and videos does not work on a Mac yet.

To check the Windows file first, in PowerShell:

```powershell
Get-FileHash .\Installer-Axolithe-<version>-windows-x86_64.exe -Algorithm SHA256
```

Compare it with the SHA-256 on the release page, under « Vérifier le fichier ». Upper or lower case does not matter.

### Requirements

| | |
| --- | --- |
| **OS** | 64-bit Windows, with WebView2 (part of Microsoft Edge). |
| **Local creation** | An NVIDIA RTX 20 series card or newer, with a recent driver. We have no minimum VRAM figure: it depends on the model and the size you ask for. |
| **No NVIDIA card** | Chat runs on the CPU. Images, video and sound can be made online with a paid account. |
| **Disk** | Several GB for the creation libraries, plus the models, often 5 to 60 GB each. |

### Update

Click « Mettre à jour » at the bottom left of Settings. Axolithe waits for the current creation, restarts, and puts you back where you were. It only accepts signed versions. If a version can't update itself yet, its release page says so: run the next installer over it and you lose nothing.

## Test it on your card

Axolithe has been measured on two cards. **Yours will teach us something**, especially if you have:

- an **8 GB** card, or any other RTX 20, 30, 40 or 50;
- an **AMD or Intel** card, for chat;
- a real **MCP** server or your own **skills** to plug in.

Install it, make a 1024 × 1024 Krea 2 image, and [open an issue](../../issues/new) with your card and its VRAM, the Axolithe version, the model, the size, and the time shown with the image. A failure is as useful as a record. Issues are public, so read your logs before attaching them: they can contain file and folder names.

### What doesn't work yet

Or hasn't been tried:

- **8 GB cards.** Never tried on a real one. On an RTX 4070 SUPER held to 7 GiB, an image worked. Several in a row have not been proven yet.
- **Linux.** Creation has never run on a real card. **Mac: a trial version, never opened on a real Mac by us**, without image or video creation.
- **AMD and Intel.** No local creation. Chat has not been tried on these cards.
- **MCP and skills.** New. Tried with local 9B and 30B models: no extension is started or called without your approval. No third-party extension has been tried yet. A small model does not always think of a skill by itself: name it.
- **The Lab.** Chat models: three families tried end to end (Qwen 3.5, Qwen 4, SmolLM3). Its recipe, TRESSE, needs an NVIDIA RTX 20 or newer; without one, llama.cpp's own tool takes over, slower and further from the original. Image and video models stay 8-bit.
- **Online creation.** Only tried against fake services.
- **LTX 2.5 in final quality** fails at a length of 9 frames.
- **Other languages.** The interface is only in French.

## Models

Axolithe ships with no models. At install time it suggests a chat model that fits your card. For the creation models it knows, it offers to download the missing files from their publisher. Nothing downloads without your click, and you see any license conditions first.

| Type | Supported models |
| --- | --- |
| Images | Krea 2, MOSS Image, Qwen-Image-Edit |
| Video | LTX 2.5, MiniMax H3, pi H3, Wan 2.2, Wan 2.2 Camera, Wan 2.1 SCAIL-2 (character replacement) |
| Sound | ACE-Step 1.5 (music), MOSS-SoundEffect v2 (sound effects) |
| 3D | TRELLIS, TRELLIS.2 |
| Upscaling, frame interpolation | SeedVR2, Real-ESRGAN, UltraSharp V2, DAT, HAT, SPAN, Compact; RIFE |
| Chat | Your own GGUF models, through llama.cpp. The assistant needs a model that can call tools. |

Each model keeps its own license. Some restrict commercial use or countries. MiniMax H3 is not licensed in the European Union, the United Kingdom, South Korea or the United States. See the [license table](THIRD_PARTY_NOTICES.md#models).

You are responsible for the models you use, convert or publish with Axolithe, and for following their licenses.

## Your data

**On your computer:** creations, chats, memories and settings. With a local chat model and local creation, your requests are processed on your machine. Axolithe's server only listens on `127.0.0.1`.

**What Axolithe downloads:** its updates, the engines and libraries it installs, and the models you ask for.

**What can leave, depending on what you choose:**

- An online model (ChatGPT, Claude, OpenRouter or another compatible service) receives your messages, the images you attach or show it, a reduced copy of your creations if it can see images, the project instructions (`AGENTS.md`), what the agent reads in your files, relevant memories, and what it finds in your past chats.
- Online creation (OpenRouter, Runware) receives your request. It costs money.
- The agent's web search goes through Exa. An Exa key is optional.
- An MCP server receives what your model sends it.
- Pages the agent reads and commands it runs can also reach the network.

Keys and accounts are stored in the system credential store.

**What needs your approval.** You pick a level for each chat provider:

- « Toujours demander » (always ask): only reading inside the project folder is free. Default for online models.
- « Dans le dossier » (in the folder): reading is free anywhere on the computer, writing is free inside the project folder, and a command that changes something asks first. Default for local models.
- « Tout autoriser » (allow everything): the agent never asks, MCP servers included. Know what you are choosing.

Local creations never start without your click, unless you pick « Tout autoriser ». Online creations always ask, and show the price.

## Coming from the old version

The old version, written in Node, does not upgrade by itself. Run the installer: it finds the old folder from its shortcut and shows you what is in it. If it can't find it, click « Modifier », then « Localiser » on the « Ancienne version » line.

It brings over chats, takes, references, films, settings, trash and keys. The old folder is left untouched. Creations and attachments are copied, so plan for the space. Your models can stay where they are.

If you updated the old folder with `git pull`, the old program is gone from it, but your chats, creations and models are still there and the installer will find them. To keep the old version instead, run `git fetch --tags`, then `git checkout v0.6.947` in that folder.

## Build from source

You need stable Rust (1.89 or newer), Node.js 22 and the Visual Studio C++ build tools. From the repository root:

```sh
cargo run --manifest-path rust/Cargo.toml -p axolithe
cargo test --manifest-path rust/Cargo.toml --workspace
node --test tests/*.mjs
node rust/outils/fabriquer.mjs
```

The last command builds the installer into `rust/target/paquet/`. Design decisions are in [rust/ARCHITECTURE.md](rust/ARCHITECTURE.md), in French.

## License and credits

**The source is open to read, and free for noncommercial use.** Axolithe is licensed under [PolyForm Noncommercial 1.0.0](LICENSE): use it, change it and share it for any noncommercial purpose. Commercial use needs permission. This is not an "open source" license as the OSI defines it.

The [terms of use](TERMS.md) fit on one page: Axolithe is a tool, you choose what you do with it, and you are responsible for it. A model made with TRESSE, the recipe of the Lab, may be published freely, as long as it credits Axolithe.

Engines, libraries, fonts and models keep their own licenses, listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Local chat runs on [llama.cpp](https://github.com/ggml-org/llama.cpp). TRESSE, the recipe of the Lab, braids published methods together: [GPTQ](https://arxiv.org/abs/2210.17323), [Schur Replay](https://arxiv.org/abs/2609.36654), [QuantEase](https://arxiv.org/abs/2309.01885) and, once the version is written, learning only the scales of its blocks from the answers of the original ([EfficientQAT](https://arxiv.org/abs/2407.11062), [distillation](https://arxiv.org/abs/1503.02531)).
