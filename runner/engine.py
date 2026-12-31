"""Worker methods: diagnostics, CPU preflight, generation dispatch and GPU release.

Nothing here names a family: each one is described by its manifest and implemented by
``runner.pipelines.<family>`` (see runner.registry).
"""

import gc
from pathlib import Path
import sys

from runner import hardware, warm
from runner.beside import Lesson, Short, room
from runner.contracts import validate_config
from runner.journal import Journal
from runner.media import sweep
from runner.models import forgotten, naming, pieces, precision
from runner.models.headers import whole
from runner.models.ladder import short
from runner.models.pool import NoRoom
from runner.registry import capabilities, family, pipeline, validate_job
from runner.said import about


def diagnostics(config):
    # (Being imported in the background, it is half made: not there yet.)
    torch = warm.whole('torch')
    return dict(
        protocol=1,
        python=sys.version.split()[0],
        executable=sys.executable,
        capabilities=capabilities(),
        torchImported=torch is not None,
        cudaInitialized=bool(torch and torch.cuda.is_initialized()),
    )


def _check_reference(item, media):
    if media == 'image':
        from PIL import Image

        # (0.6.364) Said as a clip that cannot be read is, below. What PIL says of an image cut short went
        # to the user as it was, in English, with the path of the copy the application made of it:
        # « cannot identify image file '…/data/runner-input/….png' ».
        try:
            with Image.open(item['path']) as image:
                image.verify()
        except (OSError, SyntaxError, ValueError) as error:
            raise ValueError('Reference ' + item['input'] + ' is not a readable file') from error
    elif not Path(item['path']).is_file():
        raise ValueError('Reference ' + item['input'] + ' is not a readable file')


def preflight(job, config):
    """Everything that can fail without the GPU fails here, before the chat model is unloaded."""
    # What it imports is kept as what a creation imports (runner.warm, 0.6.106): the application
    # asks for this check before every creation, and most of the libraries are imported here.
    # Kept from the creation alone, the list held 128 modules of the 3000.
    with warm.watch(config, job):
        return _preflight(job, config)


def _preflight(job, config):
    validate_job(job)
    config = validate_config(config)
    manifest = family(job['pipeline'])
    capability = capabilities()[job['pipeline']]
    if not capability['ready']:
        raise RuntimeError(capability['reason'])
    # A card the driver lists and PyTorch cannot compute on is said now, not once the chat model
    # is unloaded.
    hardware.confirm(manifest['label'], manifest.get('hardware'))
    naming.declare(manifest, job['components'])
    pieces.declare(job['components'], job.get('pieces'))
    files = [piece for path in job['components'].values() for piece in pieces.of(path)]
    for path in [*files, *(item['path'] for item in job['loras'])]:
        if str(path).lower().endswith('.safetensors') and Path(path).is_file():
            whole(path)
    # The model itself, where its family says the formats it reads: told now, not once the chat model is unloaded.
    for role, path in job['components'].items():
        if manifest['components'][role].get('reads') and Path(path).is_file():
            with about(path):
                precision.check(path)
    module = pipeline(job['pipeline'])
    if hasattr(module, 'preflight'):
        module.preflight(job, config)
    for item in job['references']:
        _check_reference(item, manifest['roles'][item['role']]['media'])
    return dict(ready=True, pipeline=job['pipeline'], mediaType=job['mediaType'])


VRAM_MARGIN = 1024**3


def _vram_ceiling(torch, margin=VRAM_MARGIN, always=False):
    """Keep PyTorch inside the video memory that is free now, less a margin.

    PyTorch keeps freed blocks for reuse and takes new ones while the driver gives any. On
    Windows the driver never refuses: past the card's own memory it hands out system RAM, and
    every step then runs two to three times slower. Under a ceiling PyTorch reuses what it
    holds instead. Returns whether a ceiling was set. (`always`: beside a chat model that stays open.)
    """
    if torch is None or not torch.cuda.is_available():
        return False
    # (What is free is asked of the driver too: PyTorch alone does not see the other programs.)
    free, total = hardware.free_bytes(torch), torch.cuda.mem_get_info()[1]
    # The ceiling is on all this process holds: with what is free goes what it holds already,
    # a model left on the card by the last generation (runner.models.kept).
    free += torch.cuda.memory_reserved()
    if not always and free - margin < total * 0.25:  # too little is free for a ceiling to help
        return False
    if free <= margin:
        raise Short('No video memory is left beside the chat model')
    torch.cuda.set_per_process_memory_fraction((free - margin) / total)
    return True


def _kept():
    return sys.modules.get('runner.models.kept')


def generate(job, config, progress):
    # What this creation imports that the process had not is kept for the next start of the
    # worker (runner.warm, 0.6.105): paid there, in the background, not by a first creation.
    with warm.watch(config, job):
        return _generate(job, config, progress)


def _made(torch, make, journal, report):
    """(the creation, whether it took a second attempt), the card its own."""
    if not _vram_ceiling(torch):
        return make(), False
    try:
        return make(), False
    except RuntimeError as error:
        if not short(error, torch):
            raise
        # Left below, once the failed attempt's tensors are out of scope.
        journal.write(event='out of video memory under the ceiling', error=str(error)[:300])
    finally:
        torch.cuda.set_per_process_memory_fraction(1.0)
    # This job needs more than the card has free: better slow than failed, so run
    # it again without the ceiling, as before.
    gc.collect()
    torch.cuda.empty_cache()
    report(stage='retrying without the video memory ceiling')
    return make(), True


def _made_beside(torch, make):
    """The creation in the room a chat model leaves (runner.beside.room): never a second attempt without the ceiling, as
    the memory it would take is the chat model's. What lacks is said (Short), everything given back."""
    if torch is None or not torch.cuda.is_available():
        raise Short('No card to share with the chat model')
    try:
        _vram_ceiling(torch, always=True)
        return make()
    except (RuntimeError, MemoryError) as error:
        known = isinstance(error, (Short, NoRoom, MemoryError)) or short(error, torch)
        if not known and 'not enough memory' not in str(error):
            raise
        lacking = f'{type(error).__name__}: {error}'[:300]
    finally:
        torch.cuda.set_per_process_memory_fraction(1.0)
    release()
    raise Short(lacking)


def _generate(job, config, progress):
    preflight(job, config)
    module, config = pipeline(job['pipeline']), validate_config(config)
    # What it keeps to beside a chat model that stays open (runner.beside); None: the card is its own.
    job, limits = dict(job), job.get('beside')
    job.pop('beside', None)
    lesson = Lesson(module, job, config, limits)
    # What a worker killed half-way left in the folder of the outputs, once it is old enough.
    sweep(config)
    journal = Journal(config, job)
    kept = _kept()
    if kept is not None and kept.only(job['pipeline']):
        # The card is this pipeline's: what another left there for its next generation went, and
        # goes back to the driver. Left in PyTorch's reserve, it was missing from the free
        # memory a pipeline reads to size the share of its own model.
        gc.collect()
        sys.modules['torch'].cuda.empty_cache()

    watched = None

    def report(**data):
        # The picture so far is for the page: kilobytes at every step, nothing to diagnose.
        if 'preview' not in data:
            journal.write(**data)
            lesson.told(data)
            if watched is not None:
                watched.told(data)
        progress(**data)

    try:
        import torch
    except ImportError:
        torch = None
    def make():
        return module.generate(job, config, report)

    try:
        lesson.begin(torch)
        if limits is not None:
            with room(limits) as watched:
                result, again = _made_beside(torch, make), False
        else:
            result, again = _made(torch, make, journal, report)
        if not again:
            lesson.end(torch)
    except BaseException as error:
        journal.write(event='failed', error=f'{type(error).__name__}: {error}'[:500])
        if isinstance(error, Short):
            lesson.end(torch, given_up=True)
        raise
    for left in forgotten.found():
        journal.write(event='weights not read', **left)
    journal.write(event='done')
    return result


def frames(params, config):
    """A few small pictures of a video made earlier (runner.video.frames), for the application to
    describe it. Only a file of the folder of the outputs is read."""
    from runner.registry import fields
    from runner.video.frames import sample

    config = validate_config(config)
    fields(params, ('path', 'count', 'side'), ('path',), 'frames request')
    path = params['path']
    count, side = params.get('count', 3), params.get('side', 512)
    if not isinstance(path, str) or not path or '\0' in path:
        raise ValueError('Invalid video path')
    # (0.6.411) 512 px at most, what the application asks (lib/generation-service.mjs): eight pictures of
    # 1024 px were accepted, whose answer does not fit the line it reads (2 MiB: beyond, it stops the engine).
    if type(count) is not int or not 1 <= count <= 8 or type(side) is not int or not 64 <= side <= 512:
        raise ValueError('Invalid frames request')
    root, target = Path(config['outputRoot']).resolve(), Path(path).resolve()
    if root not in target.parents:
        raise ValueError('Only a video of the outputs is read')
    return dict(frames=sample(target, count, side))


def loras(params, config):
    """What a family takes of the LoRAs of a folder (runner.models.adapters.library), from their headers alone: asked
    by the Studio for its list, before one is chosen."""
    from runner.models.adapters.library import told
    from runner.registry import absolute, fields

    needed = ('pipeline', 'components', 'loras')
    fields(params, (*needed, 'pieces'), needed, label='LoRAs asked of a family')
    for path in [*params['components'].values(), *params['loras']]:
        absolute(path, 'a file')
    validate_config(config)
    return told(params)


def make_scene(params, config):
    """(0.6.536) The grey scene of a first image, for the page to film along the camera of the ball
    (runner.scene): on the processor, no video memory. It serves one model, and leaves with it."""
    try:
        from runner.scene import make_scene as made
    except ModuleNotFoundError as error:
        if error.name != 'runner.scene':
            raise
        raise ValueError('La maquette 3D n’est pas disponible ici.') from None

    return made(params, validate_config(config))


def unload():
    """Everything the worker keeps between generations leaves RAM and VRAM: the model files
    held in RAM (and pinned for fast transfers), then the GPU allocator's cache."""
    scene = sys.modules.get('runner.scene')
    if scene is not None:
        scene.drop()
    residency = sys.modules.get('runner.models.residency')
    freed = 0.0
    if residency is not None:
        freed = sum(arena.size for arena in residency.RESIDENCY.arenas.values()) / 1024**3
        residency.RESIDENCY.clear()
    return dict(release(), freedRamGiB=round(freed, 2))


def release(keep_above=None, between=False):
    """The GPU's memory goes back to the driver. With `keep_above` (bytes) the chat model is about
    to load: the model files kept in RAM between generations leave, least recently used first,
    until the machine has that much available (see Residency.leave_room).

    `between` is the worker's own release after a generation: the model that generation left on
    the card for the next one stays (runner.models.kept). Asked for by the application (the chat
    model comes back, the user stops everything, nothing was created for a while, it closes),
    that model leaves with the rest."""
    kept = _kept()
    held = 0
    if kept is not None:
        if between:
            held = kept.allocated()
        else:
            kept.drop()
    gc.collect()
    freed = 0
    if keep_above:
        residency = sys.modules.get('runner.models.residency')
        if residency is not None:
            freed = residency.RESIDENCY.leave_room(keep_above)
    # (Being imported in the background, it is half made, and nothing has used the card.)
    torch = warm.whole('torch')
    allocated = 0
    if torch is not None and torch.cuda.is_initialized():
        torch.cuda.synchronize()
        # PyTorch retains an 8 MiB cuBLAS scratch buffer after all model tensors have been freed.
        clear_blas = getattr(torch._C, '_cuda_clearCublasWorkspaces', None)
        if clear_blas is not None:
            clear_blas()
        # comfy-kitchen keeps one of its own (4 MiB a card) once one of its products went through
        # cuBLAS, as those of very small matrices do: asked for again, it is made again.
        kitchen = sys.modules.get('comfy_kitchen.backends.cuda')
        workspaces = getattr(kitchen, '_cublas_workspaces', None)
        if workspaces:
            workspaces.clear()
        # It also keeps, for ever, the rotation matrix of a ConvRot group size it has no fused
        # kernel for (64: the files of Wan 2.2, 0.6.134; 8 KiB on the card, and the card was said
        # not to be empty after the first video). Asked for again, it is built again.
        rotations = getattr(sys.modules.get('comfy_kitchen.tensor.int8_utils'), '_HADAMARD_CACHE', None)
        if rotations:
            rotations.clear()
        torch.cuda.empty_cache()
        allocated = max(0, torch.cuda.memory_allocated() - held) / 1024**3
    if allocated:
        raise RuntimeError(f'GPU cleanup incomplete: {allocated:.6f} GiB still allocated')
    if keep_above is not None:
        return dict(released=True, allocatedGiB=allocated, freedRamGiB=round(freed / 1024**3, 2))
    return dict(released=True, allocatedGiB=allocated)
