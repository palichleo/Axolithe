import test from 'node:test';
import { familyCatalog } from './fixtures/contrats.mjs';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { validateNativeWorkflow } from './fixtures/contrats.mjs';
import { setupNativeWorkflows } from '../public/native-workflow-ui.mjs';
import { poserLesFichesLivrees } from './fixtures/fiches.mjs';

await poserLesFichesLivrees();
const html = readFileSync(new URL('../public/index.html', import.meta.url), 'utf8');
// (0.6.506) The engine of a new installation as the server says it on Windows (measured on 27/11): « 2,1 Go ».
const ENGINE = 2_300_676_470;

function fixture() {
  const nodes = new Map();
  class Element {
    constructor(tag = 'div', className = '', text = '') {
      this.tagName = tag.toUpperCase();
      this.className = className;
      this.textContent = text;
      this.children = [];
      this.listeners = {};
      this.hidden = false;
      this.value = '';
      this.checked = false;
      this.disabled = false;
      this.dataset = {};
      this.style = {};
      this.attributes = {};
      this.classList = { toggle() {}, add() {}, remove() {} };
    }
    set id(value) {
      this._id = value;
      nodes.set(value, this);
    }
    get id() {
      return this._id;
    }
    append(...items) {
      this.children.push(...items);
      for (const item of items) item.parent = this;
    }
    prepend(...items) {
      this.children.unshift(...items);
      for (const item of items) item.parent = this;
    }
    replaceChildren(...items) {
      this.children = [];
      this.append(...items);
    }
    remove() {
      if (this.parent) this.parent.children = this.parent.children.filter(child => child !== this);
    }
    setAttribute(key, value) {
      this.attributes[key] = value;
    }
    getAttribute(key) {
      return this.attributes[key] ?? null;
    }
    addEventListener(type, fn) {
      (this.listeners[type] ??= []).push(fn);
    }
    focus() {
      this.focused = true;
    }
    scrollIntoView() {}
    querySelectorAll() {
      return this.children
        .flatMap(child => [child, ...child.querySelectorAll()])
        .filter(child => ['INPUT', 'TEXTAREA', 'SELECT', 'BUTTON', 'FIELDSET'].includes(child.tagName));
    }
  }
  for (const match of html.matchAll(/<([a-z][a-z0-9]*)\b([^>]*\bid="([^"]+)"[^>]*)>/g)) {
    const element = new Element(match[1]);
    element.id = match[3];
    element.hidden = /\bhidden(?:\s|$)/.test(match[2]);
  }
  const $ = id => nodes.get(id) || null;
  // The page hears the keys too (Échap in the editor): `press` sends it one.
  const heard = {};
  const document = {
    getElementById: $,
    createElement: tag => new Element(tag),
    // Where the focus is when a model is opened: « Modèles », in the settings.
    activeElement: $('settings-tab-workflows'),
    addEventListener: (type, fn) => (heard[type] ??= []).push(fn),
    press: event => (heard.keydown ?? []).forEach(fn => fn(event)),
  };
  const template = {
    schemaVersion: 1,
    id: 'image-test',
    name: 'Portrait',
    description: 'Portraits in studio',
    enabled: false,
    pipeline: 'krea2',
    mediaType: 'image',
    components: {
      model: { policy: 'fixed', asset: 'model-one' },
      textEncoder: { policy: 'fixed', asset: 'encoder-one' },
      tokenizer: { policy: 'fixed', asset: 'tokenizer-one' },
      vae: { policy: 'fixed', asset: 'vae-one' },
    },
    parameters: {
      prompt: { policy: 'model', type: 'string', maxLength: 8000 },
      seed: { policy: 'random', type: 'integer' },
      width: { policy: 'fixed', value: 512 },
      height: { policy: 'fixed', value: 512 },
      steps: { policy: 'fixed', value: 8 },
    },
    loras: [],
    references: [],
  };
  const calls = [],
    tokenizerRequests = [],
    workflows = [structuredClone(template)];
  let failSave = false;
  const api = async (route, body) => {
    calls.push({ route, body: structuredClone(body) });
    if (route === 'generation')
      return Response.json({
        config: { enabled: true, autoAllow: false, maxIterations: 5, pythonPath: '' },
        folders: {
          model: 'C:/atelier/models/checkpoints',
          textEncoder: 'C:/atelier/models/LLMs',
          vae: 'C:/atelier/models/VAE',
          lora: 'C:/atelier/models/LoRa',
        },
        // (0.6.131) Where each kind of file is when no folder is set apart for it: the same here.
        defaultFolders: {
          model: 'C:/atelier/models/checkpoints',
          textEncoder: 'C:/atelier/models/LLMs',
          vae: 'C:/atelier/models/VAE',
          lora: 'C:/atelier/models/LoRa',
        },
        runner: { state: 'ready', capabilities: { krea2: true } },
        families: familyCatalog(),
        workflows,
        assets: [
          { id: 'model-one', kind: 'model', pipeline: 'krea2', path: 'model.safetensors' },
          { id: 'encoder-one', kind: 'textEncoder', pipeline: 'krea2', path: 'encoder.safetensors' },
          {
            id: 'tokenizer-one',
            kind: 'tokenizer',
            pipeline: 'krea2',
            path: 'C:/comfy/text_encoders/qwen25_tokenizer',
          },
          { id: 'vae-one', kind: 'vae', pipeline: 'krea2', path: 'vae.safetensors' },
          { id: 'lora-one', kind: 'lora', pipeline: 'krea2', path: 'lora.safetensors' },
        ],
      });
    if (route === 'files/choose') return Response.json({ path: 'C:/models/new.safetensors' });
    if (route === 'generation/assets')
      return Response.json({ asset: { id: 'model-new', path: body.path, kind: body.kind, family: body.family } });
    if (route === 'generation/tokenizer') {
      tokenizerRequests.push(body);
      return Response.json({
        asset: {
          id: 'tokenizer-one',
          kind: 'tokenizer',
          family: 'krea2',
          path: 'C:/comfy/text_encoders/qwen25_tokenizer',
        },
      });
    }
    if (route === 'generation/workflows' && body) {
      if (failSave) throw Error('Composant incompatible : choisissez un modèle Krea2.');
      const index = workflows.findIndex(item => item.id === body.id);
      if (index < 0) workflows.push(body);
      else workflows[index] = body;
      return Response.json({ workflow: body });
    }
    throw Error('Unexpected ' + route);
  };
  return {
    $,
    nodes,
    document,
    template,
    workflows,
    calls,
    tokenizerRequests,
    api,
    node: (...args) => new Element(...args),
    set failSave(value) {
      failSave = value;
    },
  };
}
async function setup(t) {
  const f = fixture(),
    previous = globalThis.document;
  globalThis.document = f.document;
  t.after(() => {
    globalThis.document = previous;
  });
  f.ui = setupNativeWorkflows({ api: f.api, state: {}, node: f.node, notice() {} });
  await f.ui.refresh();
  return f;
}

test('private setup progress refreshes without overwriting unsaved settings or blocking the editor', async t => {
  const f = await setup(t);
  f.$('generation-vae-root').value = 'D:/VAE';
  f.ui.updateRunner({ state: 'installing', progress: 'Installation des bibliothèques…' });
  assert.match(f.$('generation-status').textContent, /Préparation automatique.*bibliothèques/);
  assert.equal(f.$('generation-vae-root').value, 'D:/VAE');
  f.ui.updateRunner({ state: 'ready' });
  assert.match(f.$('generation-status').textContent, /Prêt/);
  assert.equal(f.$('generation-vae-root').value, 'D:/VAE');
});

test('the folder of the models not found is said over its field, in the place of its words, which come back with it', async t => {
  const f = await setup(t),
    line = f.$('generation-models-dir-said');
  line.textContent = 'Axolithe y cherche tous vos modèles';
  const ui = setupNativeWorkflows({ api: f.api, state: {}, node: f.node, notice() {} });
  ui.modelsFolderMissing('E:\\Modèles');
  assert.equal(line.textContent, 'Dossier des modèles introuvable : E:\\Modèles. Son disque est-il branché ?');
  ui.modelsFolderMissing('');
  assert.equal(line.textContent, 'Axolithe y cherche tous vos modèles');
});

test('invalid server save preserves editor and last valid workflow', async t => {
  const f = await setup(t);
  await f.ui.edit(f.template);
  f.$('native-workflow-description').value = 'Incompatible edit';
  f.failSave = true;
  assert.equal(await f.ui.saveEditor(), false);
  assert.equal(f.ui.isEditing(), true);
  assert.equal(f.workflows[0].description, 'Portraits in studio');
  assert.match(f.$('native-workflow-error').textContent, /incompatible/);
  assert.equal(f.$('native-workflow-description').value, 'Incompatible edit');
});

test('settings read native generation values and descriptions come from workflow records', async t => {
  const f = await setup(t);
  // (21/12) Ce qu'Axolithe lance seul n'est plus envoyé d'ici : le serveur garde ce qu'il a.
  assert.deepEqual(f.ui.values(), {
    enabled: true,
    pythonPath: '',
    modelsDir: '',
    modelRoot: '',
    vaeRoot: '',
    loraRoot: '',
    textEncoderRoot: '',
    tokenizerRoot: '',
    upscaleRoot: '',
    latentUpscaleRoot: '',
  });
  assert.equal(
    f.calls.some(call => call.route === 'comfy'),
    false,
  );
});

test('an unchanged native prompt policy remains valid against the shared catalog contract', async t => {
  const { validateNativeWorkflow } = await import('./fixtures/contrats.mjs');
  const f = await setup(t);
  await f.ui.edit(f.template);
  await f.ui.saveEditor();
  const saved = f.calls.find(call => call.route === 'generation/workflows').body;
  assert.doesNotThrow(() => validateNativeWorkflow(saved));
});

test('shipped pipeline templates round-trip through the editor without corrupting their policy contract', async t => {
  const { validateNativeWorkflow } = await import('./fixtures/contrats.mjs'),
    { families, familyTemplate } = await import('./fixtures/contrats.mjs');
  for (const manifest of Object.values(families())) {
    const f = await setup(t),
      record = familyTemplate(manifest);
    await f.ui.edit(record);
    assert.equal(await f.ui.saveEditor(), true);
    assert.doesNotThrow(() => validateNativeWorkflow(f.calls.find(call => call.route === 'generation/workflows').body));
  }
});

test('closing settings cancels native refresh without surfacing an obsolete error', async t => {
  const f = await setup(t);
  const ui = setupNativeWorkflows({
    state: {},
    node: f.node,
    notice() {},
    api: async (route, body, { signal } = {}) => {
      if (route === 'generation')
        await new Promise((resolve, reject) =>
          signal.addEventListener('abort', () => reject(signal.reason), { once: true }),
        );
      return f.api(route, body);
    },
  });
  const pending = ui.refresh();
  ui.cancelSettings();
  await assert.doesNotReject(pending);
});

// (0.6.547) Settings opened in the first second: their refresh was overtaken by the one of the start of the
// page and resolved with the fields still empty, kept as such, and « Annuler » asked about changes.
for (const later of [undefined, { settings: false }])
  test('a refresh overtaken by a newer one resolves once the settings fields are filled (' +
    (later ? 'newer without settings' : 'newer with settings') + ')', async t => {
    const f = fixture(),
      previous = globalThis.document;
    globalThis.document = f.document;
    t.after(() => {
      globalThis.document = previous;
    });
    let calls = 0,
      open;
    const gate = new Promise(resolve => (open = resolve));
    const ui = setupNativeWorkflows({
      state: {},
      node: f.node,
      notice() {},
      api: async (route, body) => {
        if (route === 'generation' && ++calls === 2) await gate;
        return f.api(route, body);
      },
    });
    const first = ui.refresh(),
      second = ui.refresh(later);
    setTimeout(open, 20);
    await first;
    assert.equal(f.$('generation-vae-root').value, 'C:/atelier/models/VAE');
    await second;
  });

test('every static control used during settings initialization exists in the shipped HTML', async t => {
  const f = await setup(t);
  assert.ok(f.ui);
  // (0.6.664) Génération in the groups of the maquette. (21/12) « Ce qu'Axolithe lance seul » l'a quittée pour les
  // Autorisations d'Axolithe, avec la ligne « Une création cloud ».
  assert.doesNotMatch(html, /data-settings-section="Ce qu’Axolithe lance seul"|id="generation-auto|id="generation-cloud"/);
  assert.match(html, /class="workflow-settings" data-settings-section="Modèles"/);
  // (0.6.119) The page « Création »: its tab, no word of help, the buttons of before never shown,
  // and at its foot « Fichiers »: the folder of the models and the token.
  assert.match(html, /<span class="settings-tab-label">Création<\/span>/);
  assert.doesNotMatch(html, /<span class="settings-tab-label">Workflows<\/span>|<h2 class="settings-panel-title">Workflows<\/h2>/);
  const page = html.slice(html.indexOf('id="settings-panel-workflows"'), html.indexOf('id="settings-panel-interface"'));
  // (0.6.650) Its own page without a word of help; « Localiser mes modèles », a sub-page of it, has the folders.
  assert.doesNotMatch(page.slice(0, page.indexOf('data-settings-page="localiser"')), /help-tip|ComfyUI n’est pas|Enregistrer le jeton/);
  // Le dossier des modèles sert à tous, ceux du chat compris : il est dans Application.
  assert.match(html.slice(html.indexOf('id="settings-panel-application"')), /<label for="generation-models-dir">Dossier des modèles<\/label>.*<button id="generation-models-dir-browse"[^>]*>Localiser<\/button>/);
  // (0.6.784, retour du 05/12) No block « Hugging Face » in this tab any more, nor « Ajouter un modèle »: the token is
  // asked for by the download that needs it (Paramètres › Cloud), and the button of the head is « Modèles cloud ».
  const tab = page.slice(0, page.indexOf('id="settings-panel-cloud"'));
  assert.doesNotMatch(tab, /Hugging Face|hf-token|Coller une clé|Ajouter un modèle|Un fichier sur cet ordinateur|Un LoRA/);
  assert.match(page, /<button type="button" id="models-cloud-open" class="bouton creux settings-head-button" data-settings-open="ajouter">.*<\/svg>Modèles en ligne<\/button>/);
  assert.match(page, /data-settings-page="ajouter"[^>]*>.*<h2 class="settings-panel-title">Modèles en ligne<\/h2>/s);
  assert.match(html, /<symbol id="k-regl"/);
  assert.doesNotMatch(
    html,
    /Importer un JSON natif|Convertir Krea avec sauvegarde|Format d’origine|Seuls ces deux formats/,
  );
  const ids = [...html.matchAll(/\bid="([^"]+)"/g)].map(match => match[1]);
  assert.equal(new Set(ids).size, ids.length);
  assert.equal(html.includes('native-comfy-file'), false);
});

test('Krea 2 is created by Atelier’s engine: its tokenizer is asked for, and proposed from the encoder', async t => {
  const f = await setup(t),
    record = structuredClone(f.template);
  delete record.components.tokenizer;
  await f.ui.edit(record);
  await new Promise(resolve => setImmediate(resolve));
  const ids = element => [element.id, ...element.children.flatMap(ids)].filter(Boolean);
  assert.ok(ids(f.$('native-workflow-components')).includes('native-component-textEncoder'));
  assert.ok(ids(f.$('native-workflow-components')).includes('native-component-tokenizer'));
  // The one that matches the encoder is asked of the server, and taken.
  assert.deepEqual(f.tokenizerRequests, [{ encoder: 'encoder-one', family: 'krea2' }]);
  assert.equal(await f.ui.saveEditor(), true);
  assert.deepEqual(f.workflows.at(-1).components.tokenizer, { policy: 'fixed', asset: 'tokenizer-one' });
});

// (The page of the models has its own tests: tests/page-des-modeles.mjs.)
const find = (root, name) => under(root).filter(item => String(item.className).split(' ').includes(name)),
  words = root => under(root).map(item => item.textContent).filter(Boolean);

test('an existing tokenizer is never replaced by a suggestion, and families without one show no tokenizer', async t => {
  const f = await setup(t);
  await f.ui.edit(f.template);
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(f.tokenizerRequests, []);
  const video = structuredClone(f.template);
  video.pipeline = 'ltx25';
  video.mediaType = 'video';
  delete video.components.tokenizer;
  f.ui.cancelSettings();
  await f.ui.edit(video);
  await new Promise(resolve => setImmediate(resolve));
  const ids = element => [element.id, ...element.children.flatMap(ids)].filter(Boolean);
  assert.ok(ids(f.$('native-workflow-components')).includes('native-component-audioVae'));
  assert.ok(!ids(f.$('native-workflow-components')).includes('native-component-tokenizer'));
  assert.deepEqual(f.tokenizerRequests, []);
});

test('every shipped workflow comes out of the editor unchanged when saved untouched', async t => {
  const { readdir, readFile } = await import('node:fs/promises');
  const folder = new URL('../runner/workflows/', import.meta.url);
  for (const name of (await readdir(folder)).filter(name => name.endsWith('.json'))) {
    const stored = JSON.parse(await readFile(new URL(name, folder), 'utf8'));
    const f = await setup(t);
    await f.ui.edit(structuredClone(stored));
    assert.equal(f.ui.editorDirty(), false, name + ' is dirty right after opening');
    assert.equal(await f.ui.saveEditor(), true, name + ': ' + f.$('native-workflow-error').textContent);
    const saved = f.calls.findLast(call => call.route === 'generation/workflows').body;
    // The file name is added on save; an empty reference description is the same as none.
    const strip = value =>
      JSON.parse(
        JSON.stringify(value, (key, item) =>
          key === 'file' || (key === 'description' && item === '') ? undefined : item,
        ),
      );
    const diff = (a, b, path = '') => {
      if (JSON.stringify(a) === JSON.stringify(b)) return [];
      if (a && b && typeof a === 'object' && typeof b === 'object')
        return [...new Set([...Object.keys(a), ...Object.keys(b)])].flatMap(k => diff(a[k], b[k], path + '.' + k));
      return [path + ': ' + JSON.stringify(b) + ' -> ' + JSON.stringify(a)];
    };
    assert.deepEqual(diff(strip(saved), strip(stored)), [], name);
  }
});

// ------------------------------------------------------------------ The page of a model (0.6.128)
// Maquette v2 du 19/11 : « Proposé à Axolithe » en tête, une ligne par fichier, une ligne par réglage.
// A setting is the user's alone, never Axolithe's: no « Fixe / Assistant », no bounds to type. What is
// part of a request (the prompt, the size, the length, the denoise of an image to modify) has no line.
const shippedWorkflow = async pipeline => {
  const { readdir, readFile } = await import('node:fs/promises');
  const folder = new URL('../runner/workflows/', import.meta.url);
  for (const name of (await readdir(folder)).filter(name => name.endsWith('.json'))) {
    const workflow = JSON.parse(await readFile(new URL(name, folder), 'utf8'));
    if (workflow.pipeline === pipeline) return workflow;
  }
};
const under = node => [node, ...(node.children ?? []).flatMap(under)];
/** The lines of a block of the page, by the name each begins with. */
const linesOf = (f, id) => f.$(id).children.filter(child => String(child.className).startsWith('set-line'));
const namesOf = (f, id) => linesOf(f, id).map(line => line.children[0].textContent);
/** What the user types in a field, or picks in a list: the page hears it. */
const typed = (control, value) => {
  control.value = value;
  for (const listener of control.listeners.input ?? []) listener();
};
const ticked = (control, value) => {
  control.checked = value;
  control.onchange?.();
  for (const listener of control.listeners.change ?? []) listener();
};
const lastSave = f => f.calls.findLast(call => call.route === 'generation/workflows').body;

test('the page of a model opens on « Proposé à Axolithe »: what it is offered for, what Axolithe then chooses, what it is told', async t => {
  const f = await setup(t);
  assert.equal(await f.ui.edit({ ...structuredClone(f.template), enabled: true }, { name: 'Krea 2' }), true);
  assert.equal(f.$('settings-form').hidden, true);
  assert.equal(f.$('workflow-editor').hidden, false);
  assert.equal(f.$('native-workflow-title').textContent, 'Réglages de Krea 2');
  assert.equal(f.$('native-workflow-offer').textContent, 'Axolithe peut choisir Krea 2 quand vous lui demandez une image.');
  // This one fixes its size: Axolithe only writes its prompt.
  assert.equal(f.$('native-workflow-chosen').textContent, 'Il écrit le prompt ; les réglages plus bas restent les vôtres.');
  assert.equal(f.$('native-workflow-chosen').hidden, false);
  // On: its frame is lit; off, it goes out, and the model is no longer offered.
  assert.equal(f.$('native-workflow-enabled').checked, true);
  assert.equal(f.$('native-workflow-hero').dataset.off, 'false');
  ticked(f.$('native-workflow-enabled'), false);
  assert.equal(f.$('native-workflow-hero').dataset.off, 'true');
  // « Il le choisit pour » : what Axolithe knows of the model, written in place.
  f.$('native-workflow-description').value = 'Portraits en lumière douce';
  assert.equal(await f.ui.saveEditor(), true);
  // (0.6.784) Saved, the window stays open on what the user sees: nothing is left by a save.
  assert.equal(f.$('settings-form').hidden, true);
  assert.deepEqual([lastSave(f).enabled, lastSave(f).description, lastSave(f).name], [false, 'Portraits en lumière douce', 'Portrait']);
  await f.ui.edit(f.workflows[0]);
  assert.equal(f.$('native-workflow-description').value, 'Portraits en lumière douce');
  // Without a word of what it is for, nothing is saved: Axolithe would choose it blind.
  f.$('native-workflow-description').value = '  ';
  assert.equal(await f.ui.saveEditor(), false);
  assert.match(f.$('native-workflow-error').textContent, /pour quoi Axolithe choisit ce modèle/);
});

test('what Axolithe chooses of a request is said model by model, as its workflow leaves it: the size, the length, the denoise', async t => {
  // (19/11: « le débruitage, la résolution, le temps doivent encore être choisis par Axolithe ».)
  const said = async (pipeline, name) => {
    const f = await setup(t);
    assert.equal(await f.ui.edit(await shippedWorkflow(pipeline), { name }), true);
    return [f.$('native-workflow-title').textContent, f.$('native-workflow-offer').textContent, f.$('native-workflow-chosen').textContent];
  };
  const kept = ' ; les réglages plus bas restent les vôtres.';
  assert.deepEqual(await said('krea2', 'Krea 2'), [
    'Réglages de Krea 2',
    'Axolithe peut choisir Krea 2 quand vous lui demandez une image.',
    'Il écrit le prompt et choisit la taille et le débruitage' + kept,
  ]);
  assert.deepEqual(await said('moss', 'MOSS Image'), [
    'Réglages de MOSS Image',
    'Axolithe peut choisir MOSS Image quand vous lui demandez une image.',
    'Il écrit le prompt et choisit la taille' + kept,
  ]);
  assert.deepEqual(await said('ltx25', 'LTX 2.5'), [
    'Réglages de LTX 2.5',
    'Axolithe peut choisir LTX 2.5 quand vous lui demandez une vidéo.',
    'Il écrit le prompt et choisit le format, la durée et la version (brouillon ou finale)' + kept,
  ]);
  // (« d’ » before a vowel.)
  assert.deepEqual(await said('acestep15', 'ACE-Step 1.5'), [
    'Réglages d’ACE-Step 1.5',
    'Axolithe peut choisir ACE-Step 1.5 quand vous lui demandez un son.',
    'Il écrit le prompt et choisit la durée et les paroles' + kept,
  ]);
  assert.deepEqual(await said('rife', 'RIFE'), [
    'Réglages de RIFE',
    'Axolithe peut choisir RIFE quand vous lui demandez de rendre une vidéo plus fluide.',
    'Il choisit la fluidité' + kept,
  ]);
  assert.deepEqual(await said('realesrgan_video', 'Real-ESRGAN · Vidéos'), [
    'Réglages de Real-ESRGAN · Vidéos',
    'Axolithe peut choisir Real-ESRGAN · Vidéos quand vous lui demandez d’agrandir une vidéo.',
    'Il choisit l’agrandissement' + kept,
  ]);
  assert.deepEqual((await said('wan_scail2', 'Wan 2.1 SCAIL-2')).slice(1), [
    'Axolithe peut choisir Wan 2.1 SCAIL-2 quand vous lui demandez de remplacer un personnage dans une vidéo.',
    'Il écrit le prompt et choisit qui remplacer' + kept,
  ]);
});

test('a setting is one line: its name, its value, its « ? »; neither « Fixe » nor « Assistant », no bounds; what is part of a request has no line and stays as written', async t => {
  const f = await setup(t),
    record = structuredClone(f.template),
    size = { policy: 'model', type: 'integer', default: 512, min: 256, max: 1024 };
  record.parameters.width = size;
  record.parameters.height = size;
  await f.ui.edit(record);
  assert.deepEqual(namesOf(f, 'native-workflow-parameters'), ['Étapes', 'Enrichir le prompt avant chaque image']);
  assert.equal(f.$('native-workflow-empty').hidden, true);
  for (const id of [
    'native-policy-steps',
    'native-min-steps',
    'native-max-steps',
    'native-use-default-steps',
    'native-description-steps',
    'native-policy-width',
    'native-value-width',
    'native-value-seed',
    'native-policy-seed',
    'native-value-prompt',
    'native-workflow-name',
    'native-workflow-pipeline',
  ])
    assert.equal(f.$(id), null, id);
  const steps = f.$('native-value-steps'),
    line = steps.parent.parent;
  assert.deepEqual([steps.tagName, steps.type, steps.value, steps.attributes['aria-label']], ['INPUT', 'number', 8, 'Étapes']);
  assert.deepEqual(
    line.children.map(child => [child.tagName, child.className]),
    [['LABEL', 'set-name'], ['DIV', 'set-side'], ['SPAN', 'help-tip set-help']],
  );
  assert.equal(line.children[0].attributes.for, 'native-value-steps');
  // Its « ? »: what it does, under the pointer and on the focus (help-tips.mjs).
  const help = line.children[2];
  assert.equal(help.dataset.help, 'Nombre de passes de calcul. Plus il y en a, plus la création est longue.');
  assert.equal(help.attributes['aria-label'], 'Aide : ' + help.dataset.help);
  // What is no value is refused in the user's words, and nothing is sent.
  typed(steps, '');
  assert.equal(await f.ui.saveEditor(), false);
  assert.equal(f.$('native-workflow-error').textContent, 'Étapes : ajoutez une valeur.');
  typed(steps, '8.5');
  assert.equal(await f.ui.saveEditor(), false);
  assert.equal(f.$('native-workflow-error').textContent, 'Étapes : un nombre entier.');
  assert.equal(
    f.calls.some(call => call.route === 'generation/workflows'),
    false,
  );
  // Changed: kept « Fixe » at the user's value (which holds Axolithe, never the user).
  typed(steps, '12');
  assert.equal(f.ui.editorDirty(), true);
  assert.equal(await f.ui.saveEditor(), true, f.$('native-workflow-error').textContent);
  const saved = lastSave(f);
  assert.deepEqual(saved.parameters.steps, { policy: 'fixed', value: 12 });
  // The size, the seed, the prompt: the request's, as the workflow wrote them.
  assert.deepEqual(
    [saved.parameters.width, saved.parameters.height, saved.parameters.seed, saved.parameters.prompt],
    [size, size, f.template.parameters.seed, f.template.parameters.prompt],
  );
  assert.doesNotThrow(() => validateNativeWorkflow(saved));
});

test('« Version du modèle » of Qwen-Image-Edit: three choices, shown too in a workflow written before it was a setting', async t => {
  const { families, familyTemplate } = await import('./fixtures/contrats.mjs'),
    f = await setup(t),
    record = familyTemplate(families().qwen_image_edit);
  delete record.parameters.edition;
  await f.ui.edit(record);
  assert.deepEqual(namesOf(f, 'native-workflow-parameters'), ['Étapes', 'Guidage', 'Version du modèle']);
  const edition = f.$('native-value-edition');
  assert.deepEqual(
    [edition.value, edition.children.map(option => option.textContent)],
    ['file', ['Dite par le fichier', '2511', '2509 ou avant']],
  );
  edition.value = '2511';
  edition.dispatchEvent?.({ type: 'change' });
  assert.equal(await f.ui.saveEditor(), true, f.$('native-workflow-error').textContent);
  assert.deepEqual(lastSave(f).parameters.edition, { policy: 'fixed', value: '2511' });
  assert.doesNotThrow(() => validateNativeWorkflow(lastSave(f)));
});

test('a setting a workflow of before left to the assistant is shown at its default and saved « Fixe », within the bounds it had', async t => {
  const f = await setup(t),
    record = structuredClone(f.template);
  record.parameters.steps = { policy: 'model', type: 'integer', default: 10, min: 4, max: 12, description: 'More steps.' };
  await f.ui.edit(record);
  assert.equal(f.$('native-value-steps').value, 10);
  assert.equal(f.ui.editorDirty(), false);
  assert.equal(await f.ui.saveEditor(), true);
  // Its bounds are those of the Studio for one creation: they stay with a value within them…
  assert.deepEqual(lastSave(f).parameters.steps, { policy: 'fixed', value: 10, min: 4, max: 12 });
  await f.ui.edit(structuredClone(lastSave(f)));
  typed(f.$('native-value-steps'), '6');
  assert.equal(await f.ui.saveEditor(), true);
  assert.deepEqual(lastSave(f).parameters.steps, { policy: 'fixed', value: 6, min: 4, max: 12 });
  // …and go with a value beyond, which is then the user's whole choice.
  await f.ui.edit(structuredClone(lastSave(f)));
  typed(f.$('native-value-steps'), '20');
  assert.equal(await f.ui.saveEditor(), true);
  assert.deepEqual(lastSave(f).parameters.steps, { policy: 'fixed', value: 20 });
  // A value left as it was is written as it was stored, to the letter: what it holds beside its value too.
  const other = await setup(t),
    kept = structuredClone(other.template);
  kept.parameters.steps = { policy: 'fixed', value: 8, type: 'integer', description: 'Eight for this model.' };
  await other.ui.edit(kept);
  other.$('native-workflow-description').value = 'Autres portraits';
  assert.equal(await other.ui.saveEditor(), true);
  assert.deepEqual(lastSave(other).parameters.steps, kept.parameters.steps);
});

test('« Valeur de base »: what the user changed says the value of Axolithe before it, takes it again at a click, and « Remettre les valeurs de base » takes them all', async t => {
  const f = await setup(t),
    record = {
      ...structuredClone(f.template),
      builtin: true,
      customized: true,
      ready: false,
      unavailableReason: 'Aucune carte NVIDIA.',
      unavailableKind: 'hardware',
      // What Axolithe ships of it, as the list says it (NativeWorkflowCatalog.list).
      base: { description: 'Portraits in studio', parameters: structuredClone(f.template.parameters) },
    };
  record.parameters.steps = { policy: 'fixed', value: 12 };
  await f.ui.edit(record);
  const steps = f.$('native-value-steps'),
    side = steps.parent,
    back = side.children.find(child => child.className === 'set-base'),
    help = side.parent.children.at(-1),
    reset = f.$('native-workflow-reset');
  assert.equal(steps.value, 12);
  assert.deepEqual([back.hidden, back.children[1].textContent, side.dataset.changed], [false, 'Valeur de base : 8', 'true']);
  assert.match(help.dataset.help, / Valeur de base : 8\.$/);
  assert.deepEqual([reset.hidden, reset.disabled, reset.dataset.unavailable], [false, false, 'false']);
  // What is in its way is said under the sentence of the model.
  assert.deepEqual([f.$('native-workflow-capability').textContent, f.$('native-workflow-capability').hidden], ['Aucune carte NVIDIA.', false]);
  // At a click, the value of Axolithe again: nothing left to take back.
  back.onclick();
  assert.deepEqual([steps.value, back.hidden, side.dataset.changed], [8, true, 'false']);
  assert.deepEqual([reset.disabled, reset.dataset.unavailable], [true, 'true']);
  // Changed again, then all at once from the foot.
  typed(steps, '20');
  assert.deepEqual([back.hidden, reset.disabled], [false, false]);
  reset.onclick();
  assert.deepEqual([steps.value, back.hidden, reset.disabled], [8, true, true]);
  // Nothing is saved before « Enregistrer »; what the list said of the workflow is never sent back.
  assert.equal(
    f.calls.some(call => call.route === 'generation/workflows'),
    false,
  );
  assert.equal(await f.ui.saveEditor(), true, f.$('native-workflow-error').textContent);
  const saved = lastSave(f);
  assert.deepEqual(saved.parameters.steps, { policy: 'fixed', value: 8 });
  for (const key of ['base', 'builtin', 'customized', 'ready', 'unavailableReason', 'unavailableKind', 'automatic', 'digest'])
    assert.equal(Object.hasOwn(saved, key), false, key);
  assert.doesNotThrow(() => validateNativeWorkflow(saved));

  // A model as Axolithe ships it: its own values are the base. Nothing is said until one changes.
  const shipped = await setup(t);
  await shipped.ui.edit({ ...structuredClone(shipped.template), builtin: true });
  const own = shipped.$('native-value-steps'),
    again = own.parent.children.find(child => child.className === 'set-base');
  assert.deepEqual([again.hidden, shipped.$('native-workflow-reset').disabled], [true, true]);
  typed(own, '9');
  assert.deepEqual([again.hidden, again.children[1].textContent, shipped.$('native-workflow-reset').disabled], [false, 'Valeur de base : 8', false]);

  // A workflow Axolithe does not ship has no value of Axolithe to take again.
  const user = await setup(t);
  await user.ui.edit(structuredClone(user.template));
  assert.equal(user.$('native-workflow-reset').hidden, true);
  assert.equal(
    user.$('native-value-steps').parent.children.some(child => child.className === 'set-base'),
    false,
  );
});

test('a video model: the size of its draft and of its final on a line each, what both make the same on one line, a single value greyed and said why; the length has no line', async t => {
  const f = await setup(t),
    ltx = await shippedWorkflow('ltx25');
  await f.ui.edit({ ...structuredClone(ltx), builtin: true }, { name: 'LTX 2.5' });
  // (0.6.198) « Son », as the Studio says it; the settings of the subjects say « sujets » (« … des références MSR »
  // before); the compression is that of the images, start and end, as its help says (« Compression des références
  // (CRF) » before; « … des images de début et de fin (CRF) » went to two lines in the Studio and on a card).
  assert.deepEqual(namesOf(f, 'native-workflow-parameters'), [
    'Taille du brouillon',
    'Taille de la vidéo finale',
    'Étapes',
    'Images par seconde',
    'Son',
    'Influence de l’image de début',
    'Influence de l’image de fin',
    'Compression des images (CRF)',
    'Influence des sujets',
    'Durée latente des sujets',
    'Images de chevauchement',
    // (0.6.721) Read with a reply only (runner/video/dialogue.py).
    'Suivre le son',
  ]);
  const size = stage => ['width', 'height'].map(key => f.$(`native-profile-${stage}-${key}`).value);
  assert.deepEqual([size('draft'), size('final')], [[512, 288], [1600, 896]]);
  // Eight steps, the only value a distilled model takes: greyed, with why in the place of its base.
  const steps = f.$('native-value-steps');
  assert.deepEqual([steps.value, steps.disabled, steps.dataset.unavailable], [8, true, 'true']);
  // (22/12) Dans la bulle de la valeur grisée, et pour qui n'y voit pas : plus dans la ligne.
  assert.equal(steps.parent.children.find(child => child.className === 'set-reason sr-only').textContent, 'Seule valeur que ce modèle accepte');
  assert.equal(steps.parent.title, 'Seule valeur que ce modèle accepte');
  assert.equal(steps.parent.parent.dataset.held, 'true');
  // A list of values is a list: the frames a continuation takes up.
  const overlap = f.$('native-value-overlap_frames');
  assert.deepEqual([overlap.tagName, overlap.children.map(option => option.value)], ['SELECT', ['1', '9', '17', '25', '33']]);
  // The sound: a switch.
  assert.deepEqual([f.$('native-value-audio').type, f.$('native-value-audio').checked], ['checkbox', true]);
  // The length, the version, the size and the seed of a request: no line.
  const shown = under(f.$('native-workflow-parameters')).map(node => node.id).filter(Boolean);
  for (const id of ['native-value-frames', 'native-value-stage', 'native-value-width', 'native-value-seed', 'native-profile-draft-frames', 'native-profile-final-steps', 'native-value-attention'])
    assert.equal(shown.includes(id), false, id);
  assert.equal(f.ui.editorDirty(), false);
  // The frames a second, the same in the draft and the final: one line, written into both.
  typed(f.$('native-value-fps'), '30');
  typed(f.$('native-profile-final-width'), '1024');
  const sizeBack = f.$('native-profile-final-width').parent.children.find(child => child.className === 'set-base');
  assert.deepEqual([sizeBack.hidden, sizeBack.children[1].textContent], [false, 'Valeur de base : 1600 × 896']);
  assert.equal(await f.ui.saveEditor(), true, f.$('native-workflow-error').textContent);
  const saved = lastSave(f);
  assert.deepEqual(saved.profiles, {
    draft: { parameters: { ...ltx.profiles.draft.parameters, fps: 30 } },
    final: { parameters: { ...ltx.profiles.final.parameters, fps: 30, width: 1024 } },
  });
  // What the versions replace stays as written; so does everything of a request.
  for (const name of ['fps', 'width', 'height', 'steps', 'frames', 'stage', 'seed', 'prompt'])
    assert.deepEqual(saved.parameters[name], ltx.parameters[name], name);
  assert.doesNotThrow(() => validateNativeWorkflow(saved));
  // The LoRA of the subject references: on by itself with them, a file of the model among its files.
  // (0.6.198) « LoRA des sujets » (« LoRA des sujets de référence » before).
  const subjects = linesOf(f, 'native-workflow-components').at(-1);
  assert.deepEqual(
    [namesOf(f, 'native-workflow-components').at(-1), subjects.children[0].title, subjects.children[1].attributes['aria-label']],
    ['LoRA des sujets', 'LoRA des sujets', 'Fichier · LoRA des sujets'],
  );
  assert.match(subjects.children.at(-3).dataset.help, /^Activé seul quand un sujet est donné, jamais autrement\./);
  assert.deepEqual(saved.loras, ltx.loras);
  // (22/12) Sans LoRA, « Ajouter un LoRA » suffit : rien ne le redit.
  assert.equal(f.$('native-lora-note').textContent, '');

  // The draft and the final differ on it: a line each.
  const two = await setup(t),
    own = structuredClone(ltx);
  own.profiles.draft.parameters.fps = 12;
  await two.ui.edit(own);
  const names = namesOf(two, 'native-workflow-parameters');
  assert.deepEqual(
    names.filter(name => name.startsWith('Images par seconde')),
    ['Images par seconde · brouillon', 'Images par seconde · vidéo finale'],
  );
  assert.deepEqual([two.$('native-profile-draft-fps').value, two.$('native-profile-final-fps').value], [12, 24]);
  typed(two.$('native-profile-final-fps'), '25');
  assert.equal(await two.ui.saveEditor(), true);
  assert.deepEqual([lastSave(two).profiles.draft.parameters.fps, lastSave(two).profiles.final.parameters.fps], [12, 25]);
});

test('a text to write comes after the figures; a model without a setting says so', async t => {
  const f = await setup(t);
  await f.ui.edit(await shippedWorkflow('moss'), { name: 'MOSS Image' });
  // (0.6.129) Its shift is a setting like the others: it was a constant of the engine.
  assert.deepEqual(namesOf(f, 'native-workflow-parameters'), ['Étapes', 'Guidage', 'Décalage (shift)', 'Prompt négatif']);
  assert.deepEqual([f.$('native-value-steps').value, f.$('native-value-cfg').value, f.$('native-value-shift').value], [50, 3, 5]);
  assert.match(f.$('native-value-shift').parent.parent.children.at(-1).dataset.help, /^Répartit les étapes entre la composition/);
  const negative = f.$('native-value-negative_prompt');
  assert.deepEqual([negative.type, negative.value, negative.placeholder], ['text', '', 'aucun']);
  const none = await setup(t);
  await none.ui.edit(await shippedWorkflow('rife'), { name: 'RIFE' });
  assert.deepEqual(namesOf(none, 'native-workflow-parameters'), []);
  assert.equal(none.$('native-workflow-empty').hidden, false);
});

test('a file is one line: its name, the file, « Localiser », « Détecter », « ? »; found by itself or standing in for one that is gone, it is named', async t => {
  const f = await setup(t),
    record = {
      ...structuredClone(f.template),
      // What the server found in the folders of the settings (NativeWorkflowCatalog.list).
      automatic: { textEncoder: 'qwen3vl_4b_int8_convrot.safetensors', vae: 'vae-du-dossier.safetensors' },
    };
  delete record.components.textEncoder;
  record.components.vae = { policy: 'fixed', asset: 'vae-gone' };
  await f.ui.edit(record);
  const field = role => f.$('native-component-' + role + '-file'),
    part = (role, at) => field(role).parent.children[at];
  assert.deepEqual(
    field('model').parent.children.slice(0, 5).map(child => [child.tagName, child.textContent || child.className]),
    [['LABEL', 'Modèle'], ['INPUT', ''], ['BUTTON', 'Localiser'], ['BUTTON', 'Détecter'], ['SPAN', '?']],
  );
  assert.equal(field('model').parent.className, 'set-line set-file');
  // A file chosen: its name on the line, where it is in its « ? ».
  assert.equal(field('model').value, 'model.safetensors');
  assert.equal(part('model', 4).dataset.help, 'model.safetensors');
  assert.deepEqual([part('model', 3).disabled, part('model', 3).title], [false, 'Ne plus fixer ce fichier : prendre celui du dossier des modèles.']);
  // Chosen by nobody: the folder answers, and its file is named where a chosen one's would be.
  assert.deepEqual([field('textEncoder').value, field('textEncoder').placeholder, field('textEncoder').dataset.automatic], ['', 'qwen3vl_4b_int8_convrot.safetensors', 'true']);
  assert.equal(part('textEncoder', 4).dataset.help, 'Trouvé seul dans le dossier des modèles : qwen3vl_4b_int8_convrot.safetensors.');
  assert.deepEqual([part('textEncoder', 3).disabled, part('textEncoder', 3).title], [true, 'Déjà pris seul dans le dossier des modèles.']);
  // The one the workflow names is gone: the one found stands in for it, and is the one named
  // (until 0.6.127: « Ce fichier n’est plus à sa place : X le remplace », under the field).
  assert.equal(field('vae').value, 'vae-du-dossier.safetensors');
  assert.equal(part('vae', 4).dataset.help, 'Pris dans le dossier des modèles : vae-du-dossier.safetensors.');
  // Its tokenizer says what it is, then where.
  assert.match(part('tokenizer', 4).dataset.help, /^Dossier qui découpe le prompt en tokens.* C:\/comfy\/text_encoders\/qwen25_tokenizer$/);
  assert.equal(f.ui.editorDirty(), false);
  // « Détecter »: the file of the folder again, for a component that had one chosen here.
  part('model', 3).onclick();
  assert.deepEqual([f.$('native-component-model').value, field('model').dataset.automatic, part('model', 3).disabled], ['', 'true', true]);
  assert.equal(await f.ui.saveEditor(), true, f.$('native-workflow-error').textContent);
  const saved = lastSave(f);
  // Only what is chosen is fixed in the workflow; the rest is left to the folders.
  assert.deepEqual(saved.components, { tokenizer: f.template.components.tokenizer, vae: { policy: 'fixed', asset: 'vae-gone' } });
  assert.equal(saved.automatic, undefined, 'what the server found is not part of the workflow');
});

test('a file that is nowhere on this computer says so in the place of its name, and is kept as written (0.6.133)', async t => {
  // (A model not downloaded yet. It read « Fichier à retrouver », as if that were a file's name.)
  const gone = await setup(t),
    lacking = structuredClone(gone.template);
  lacking.components.vae = { policy: 'fixed', asset: 'vae-gone' };
  await gone.ui.edit(lacking);
  const vae = gone.$('native-component-vae-file');
  assert.deepEqual([vae.value, vae.dataset.missing, gone.$('native-component-model-file').dataset.missing], ['Introuvable', 'true', 'false']);
  assert.equal(
    vae.parent.children[4].dataset.help,
    'Ce fichier n’est pas sur cet ordinateur : téléchargez le modèle, ou choisissez-le avec « Localiser ».',
  );
  assert.equal(gone.ui.editorDirty(), false);
  gone.$('native-workflow-description').value = 'Autres portraits';
  assert.equal(await gone.ui.saveEditor(), true, gone.$('native-workflow-error').textContent);
  assert.deepEqual(lastSave(gone).components.vae, { policy: 'fixed', asset: 'vae-gone' });
  // Focused, the field empties for the suggestions; left as it was, it says « Introuvable » again.
  await gone.ui.edit(structuredClone(lacking));
  const again = gone.$('native-component-vae-file');
  again.onfocus();
  assert.equal(again.value, '');
  again.onblur();
  assert.deepEqual([again.value, again.dataset.missing], ['Introuvable', 'true']);
});

test('a model folder cannot be told from another: « Détecter » is greyed and says why; without it nothing is saved', async t => {
  const { families, familyTemplate } = await import('./fixtures/contrats.mjs');
  const f = await setup(t);
  await f.ui.edit({ ...familyTemplate(families().acestep15), name: 'Musique', description: 'Chansons', components: {} });
  const field = f.$('native-component-musicModel-file'),
    detect = field.parent.children[3];
  assert.match(field.placeholder, /^Choisir un dossier/);
  assert.deepEqual([detect.disabled, detect.dataset.unavailable], [true, 'true']);
  assert.equal(detect.title, 'Ce fichier ne se reconnaît pas seul : choisissez-le avec « Localiser ».');
  assert.equal(await f.ui.saveEditor(), false);
  assert.match(f.$('native-workflow-error').textContent, /Choisissez un fichier pour « Modèle de musique/);
});

test('a file field takes a listed file or a pasted path, and never saves text it does not recognise', async t => {
  const f = await setup(t);
  await f.ui.edit(f.template);
  const field = f.$('native-component-model-file');
  assert.equal(field.value, 'model.safetensors');
  assert.equal(field.attributes.list, 'native-component-model-files');
  assert.deepEqual(
    f.$('native-component-model-files').children.map(option => [option.value, option.label]),
    [['model.safetensors', 'model.safetensors']],
  );
  // Focused, it empties so every file is suggested; left untouched, it shows the choice again.
  field.onfocus();
  assert.equal(field.value, '');
  field.onblur();
  assert.equal(field.value, 'model.safetensors');
  // A name that is not a file and not a path: reported, kept dirty, not saved.
  field.value = 'new-model';
  field.onchange();
  assert.match(f.$('native-workflow-error').textContent, /Aucun fichier « new-model »/);
  assert.equal(f.ui.editorDirty(), true);
  assert.equal(await f.ui.saveEditor(), false);
  assert.match(f.$('native-workflow-error').textContent, /Fichier non reconnu pour « Modèle »/);
  assert.equal(f.ui.isEditing(), true);
  // A pasted path is registered, and Save waits for it.
  field.value = 'C:/models/pasted.safetensors';
  field.onchange();
  assert.equal(await f.ui.saveEditor(), true);
  const registered = f.calls.find(call => call.route === 'generation/assets');
  assert.deepEqual(registered.body, { path: 'C:/models/pasted.safetensors', kind: 'model', family: 'krea2' });
  assert.equal(lastSave(f).components.model.asset, 'model-new');
  // The name of a listed file, typed: taken at once, without a path.
  const other = await setup(t),
    record = structuredClone(other.template);
  delete record.components.model;
  await other.ui.edit(record);
  const empty = other.$('native-component-model-file');
  assert.deepEqual([empty.value, empty.placeholder], ['', 'Choisir un fichier…']);
  empty.value = 'model.safetensors';
  empty.oninput();
  assert.equal(other.$('native-component-model').value, 'model-one');
  assert.equal(
    other.calls.some(call => call.route === 'generation/assets'),
    false,
  );
});

test('« Localiser » opens where the file is, else in the folder of its kind, the one typed in the settings before « Enregistrer » included', async t => {
  const f = await setup(t);
  // The folder shown is the default one; only one the user types is kept.
  assert.equal(f.$('native-convert-root').value, 'C:/atelier/models/checkpoints');
  assert.equal(f.ui.values().modelRoot, '');
  await f.ui.edit(f.template);
  await f.$('native-component-model-file').parent.children[2].onclick();
  assert.deepEqual(f.calls.find(call => call.route === 'files/choose').body, { kind: 'generation', initialPath: 'model.safetensors' });
  // The file just registered is the one the model is made with at once.
  assert.equal(f.$('native-component-model').value, 'model-new');
  assert.equal(await f.ui.saveEditor(), true);
  assert.deepEqual(lastSave(f).components.model, { policy: 'fixed', asset: 'model-new' });
  assert.equal(f.calls.find(call => call.route === 'generation/assets').body.family, 'krea2');
  // No file yet: the folders of the settings, as they stand on the page.
  f.$('native-convert-root').value = 'D:/other checkpoints';
  f.$('generation-vae-root').value = 'D:/my VAE';
  f.$('generation-lora-root').value = 'D:/my LoRA';
  await f.ui.refresh({ settings: false });
  assert.deepEqual([f.ui.values().modelRoot, f.ui.values().vaeRoot, f.ui.values().loraRoot], ['D:/other checkpoints', 'D:/my VAE', 'D:/my LoRA']);
  const record = structuredClone(f.template);
  delete record.components.model;
  delete record.components.vae;
  await f.ui.edit(record);
  const asked = () => f.calls.filter(call => call.route === 'files/choose').at(-1).body.initialPath;
  await f.$('native-component-model-file').parent.children[2].onclick();
  assert.equal(asked(), 'D:/other checkpoints');
  await f.$('native-component-vae-file').parent.children[2].onclick();
  assert.equal(asked(), 'D:/my VAE');
  f.$('native-workflow-add-lora').onclick();
  await linesOf(f, 'native-workflow-loras')[0].children[1].onclick();
  assert.equal(asked(), 'D:/my LoRA');
  // The folders themselves are browsed from the settings.
  f.ui.cancelSettings();
  await f.$('generation-vae-root-browse').onclick();
  assert.deepEqual(f.calls.filter(call => call.route === 'files/choose').at(-1).body, { kind: 'directory', initialPath: 'D:/my VAE' });
  assert.equal(f.$('generation-vae-root').value, 'C:/models/new.safetensors');
});

test('a file the family can do without has its switch: off, it is not part of the model', async t => {
  const f = await setup(t),
    ltx = await shippedWorkflow('ltx25');
  await f.ui.edit(structuredClone(ltx));
  const active = f.$('native-component-upscaler-enabled'),
    line = f.$('native-component-upscaler-file').parent;
  assert.deepEqual([line.className, active.checked, active.attributes['aria-label']], ['set-line set-file is-optional', true, 'Utiliser Agrandisseur de latents ×2']);
  assert.equal(line.dataset.off, 'false');
  ticked(active, false);
  assert.deepEqual([line.dataset.off, f.$('native-component-upscaler-file').disabled], ['true', true]);
  assert.equal(await f.ui.saveEditor(), true, f.$('native-workflow-error').textContent);
  assert.equal(Object.hasOwn(lastSave(f).components, 'upscaler'), false);
  assert.deepEqual(Object.keys(lastSave(f).components), Object.keys(ltx.components).filter(role => role !== 'upscaler'));
});

test('a LoRA is one line: its file, its strength, when it is on; « Au choix d’Axolithe » asks what it brings, and its strength is never Axolithe’s', async t => {
  const f = await setup(t),
    record = structuredClone(f.template),
    lora = {
      id: 'style',
      asset: 'lora-one',
      description: 'Soft light',
      enabled: { policy: 'model', default: true },
      strength: { policy: 'fixed', value: 0.55 },
    };
  record.loras = [lora];
  await f.ui.edit(record);
  const choice = f.$('native-lora-enabled-style'),
    strength = f.$('native-lora-strength-value-style'),
    told = f.$('native-lora-description-style').parent;
  assert.deepEqual(
    choice.children.map(option => [option.value, option.textContent]),
    [['fixed', 'Toujours actif'], ['model', 'Au choix d’Axolithe'], ['off', 'Désactivé']],
  );
  assert.deepEqual([choice.value, strength.value, told.hidden, f.$('native-lora-description-style').value], ['model', 0.55, false, 'Soft light']);
  assert.equal(f.$('native-lora-asset-style-file').value, 'lora.safetensors');
  for (const id of ['native-lora-strength-policy-style', 'native-lora-strength-min-style', 'native-lora-strength-max-style', 'native-lora-default-style'])
    assert.equal(f.$(id), null, id);
  // Saved untouched: as it was written.
  assert.equal(f.ui.editorDirty(), false);
  assert.equal(await f.ui.saveEditor(), true);
  assert.deepEqual(lastSave(f).loras, [lora]);
  // Off: what it brings is asked of nobody, its strength is greyed; a strength typed is the user's.
  await f.ui.edit(structuredClone(record));
  const off = f.$('native-lora-enabled-style');
  off.value = 'off';
  off.onchange();
  assert.deepEqual([f.$('native-lora-description-style').parent.hidden, f.$('native-lora-strength-value-style').disabled], [true, true]);
  typed(f.$('native-lora-strength-value-style'), '0.8');
  assert.equal(await f.ui.saveEditor(), true);
  assert.deepEqual([lastSave(f).loras[0].enabled, lastSave(f).loras[0].strength], [{ policy: 'off' }, { policy: 'fixed', value: 0.8 }]);
  // Always on; then given to Axolithe again: off until it turns it on for a request it fits.
  await f.ui.edit(structuredClone(lastSave(f)));
  const always = f.$('native-lora-enabled-style');
  assert.equal(always.value, 'off');
  always.value = 'fixed';
  always.onchange();
  assert.equal(await f.ui.saveEditor(), true);
  assert.deepEqual(lastSave(f).loras[0].enabled, { policy: 'fixed', value: true });
  await f.ui.edit(structuredClone(lastSave(f)));
  f.$('native-lora-enabled-style').value = 'model';
  f.$('native-lora-enabled-style').onchange();
  assert.equal(await f.ui.saveEditor(), true);
  assert.deepEqual(lastSave(f).loras[0].enabled, { policy: 'model', default: false });
  assert.doesNotThrow(() => validateNativeWorkflow(lastSave(f)));
  // A strength a workflow of before left to the assistant: shown at its default, kept « Fixe ».
  const before = await setup(t),
    old = structuredClone(before.template);
  old.loras = [{ ...lora, enabled: { policy: 'fixed', value: true }, strength: { policy: 'model', type: 'number', min: 0, max: 1, default: 0.4 } }];
  await before.ui.edit(old);
  assert.equal(before.$('native-lora-strength-value-style').value, 0.4);
  assert.equal(await before.ui.saveEditor(), true);
  assert.deepEqual(lastSave(before).loras[0].strength, { policy: 'fixed', value: 0.4 });
});

test('a LoRA is added on and removed by its cross; a model that takes none says so, greyed', async t => {
  const f = await setup(t);
  await f.ui.edit(f.template, { name: 'Krea 2' });
  assert.deepEqual([f.$('native-lora-note').textContent, f.$('native-lora-note').hidden], ['', true]);
  assert.equal(f.$('native-lora-section').dataset.off, 'false');
  f.$('native-workflow-add-lora').onclick();
  f.$('native-workflow-add-lora').onclick();
  assert.equal(linesOf(f, 'native-workflow-loras').filter(line => line.className.includes('set-lora')).length, 2);
  assert.equal(f.$('native-lora-note').hidden, true);
  const [first] = linesOf(f, 'native-workflow-loras');
  // Added to be used: on.
  assert.equal(first.children[3].value, 'fixed');
  assert.deepEqual([first.children[4].className, first.children[4].attributes['aria-label']], ['icon-button set-remove', 'Retirer ce LoRA']);
  // (0.6.784) Without its file, a line is no LoRA yet: left out of what is saved, and nothing is refused for it (each
  // change is saved as it is made, and a line just added has no file).
  assert.equal(await f.ui.saveEditor(), true);
  assert.deepEqual(lastSave(f).loras, []);
  assert.equal(f.$('native-workflow-error').hidden, true);
  first.children[4].onclick();
  linesOf(f, 'native-workflow-loras')[0].children[4].onclick();
  assert.deepEqual([f.$('native-workflow-loras').children.length, f.$('native-lora-note').hidden], [0, true]);
  assert.equal(await f.ui.saveEditor(), true, f.$('native-workflow-error').textContent);
  assert.deepEqual(lastSave(f).loras, []);
  // Real-ESRGAN takes none: greyed, and said.
  await f.ui.edit(await shippedWorkflow('realesrgan_image'), { name: 'Real-ESRGAN · Images' });
  assert.equal(f.$('native-workflow-add-lora').dataset.unavailable, 'true');
  assert.deepEqual([f.$('native-lora-note').textContent, f.$('native-lora-note').hidden], ['Real-ESRGAN · Images ne prend pas de LoRA.', false]);
  assert.equal(f.$('native-lora-section').dataset.off, 'true');
  f.$('native-workflow-add-lora').onclick();
  assert.equal(f.$('native-workflow-loras').children.length, 0, 'nothing added');
  f.ui.setBusy(false);
  assert.equal(f.$('native-workflow-add-lora').disabled, true, 'stays greyed after a busy spell');
});

test('(0.6.198) MiniMax H3: the file it reads for subjects says « sujets », as its case « SUJET 1 » does', async t => {
  // (Vérification du 21/11, D1) « Modèle pour les références », read « quand la demande a des images de référence ».
  const f = await setup(t),
    minimax = structuredClone(await shippedWorkflow('minimax_h3'));
  // (Its line shows once the model has that file: FastH3 Omni, shipped, needs none.)
  minimax.components.referenceModel = { policy: 'fixed', asset: '' };
  await f.ui.edit(minimax, { name: 'MiniMax H3' });
  const names = namesOf(f, 'native-workflow-components');
  assert.ok(names.includes('Modèle pour les sujets'), names.join(' | '));
  assert.ok(!names.some(name => /référence/.test(name)), names.join(' | '));
  // Its note, which the server says when a file is not the one expected (lib/generation-assets.mjs), and the note
  // of the model: « sujets » too (« images de référence », « FastH3 Omni (références) » before).
  const { components } = familyCatalog().find(item => item.family === 'minimax_h3');
  assert.match(components.referenceModel.note, /celui-ci \(Ref2VA\) est lu quand la demande a des sujets\./);
  // (0.6.430) Its two versions by the names the list gives them, « Omni » and « De base »: « FastH3 » is said nowhere.
  assert.match(components.model.note, /Omni \(distillé, 8 étapes\) : texte, image de début\/fin, sujets\./);
  assert.match(components.model.note, /De base \(20 étapes, le plus fidèle\)/);
  assert.doesNotMatch(JSON.stringify(familyCatalog().filter(item => /minimax_h3|pi_h3/.test(item.family))), /FastH3/);
  assert.doesNotMatch(components.referenceModel.note + components.model.note, /référence/);
});

test('« Enrichir le prompt » is one line with its switch, whose instruction is saved with the model (« Améliorer » before 0.6.198)', async t => {
  const f = await setup(t);
  await f.ui.edit(f.template);
  const toggle = f.$('native-enhance-switch'),
    instruction = f.$('native-enhance-template');
  assert.deepEqual([toggle.type, toggle.checked], ['checkbox', false]);
  // (0.6.198) In the words of the wand of the Studio, « Enrichir », and of the page of a take, « Prompt enrichi ».
  assert.deepEqual(
    [toggle.attributes['aria-label'], instruction.attributes['aria-label'], instruction.parent.children[0].textContent],
    ['Enrichir le prompt avant chaque image', 'Consigne d’enrichissement du prompt', 'Consigne d’enrichissement'],
  );
  assert.match(instruction.value, /\{\{prompt\}\}/, 'the family default instruction is proposed');
  assert.deepEqual([instruction.parent.className, instruction.parent.hidden], ['set-more', true], 'the instruction only shows when it is on');
  // Off in a workflow that never had the setting: nothing is added to it.
  assert.equal(f.ui.editorDirty(), false);
  ticked(toggle, true);
  assert.equal(instruction.parent.hidden, false);
  instruction.value = 'Describe {{prompt}} in rich detail.';
  assert.equal(await f.ui.saveEditor(), true);
  let saved = lastSave(f);
  assert.deepEqual(saved.parameters.expandPrompt, { policy: 'fixed', value: true });
  assert.equal(saved.promptExpansion.template, 'Describe {{prompt}} in rich detail.');
  assert.equal(
    saved.promptExpansion.maxTokens,
    familyCatalog().find(item => item.family === 'krea2').promptExpansionDefault.maxTokens,
  );
  assert.ok(validateNativeWorkflow(saved), 'what the page saves is a valid workflow');

  await f.ui.edit(saved);
  assert.equal(f.$('native-enhance-switch').checked, true);
  assert.equal(f.ui.editorDirty(), false);
  f.$('native-enhance-template').value = 'No placeholder';
  assert.equal(await f.ui.saveEditor(), false);
  assert.equal(f.$('native-workflow-error').textContent, 'La consigne d’enrichissement doit contenir {{prompt}} exactement une fois.');
  ticked(f.$('native-enhance-switch'), false);
  assert.equal(await f.ui.saveEditor(), true);
  saved = lastSave(f);
  assert.deepEqual(saved.parameters.expandPrompt, { policy: 'fixed', value: false });
  assert.equal(saved.promptExpansion.template, 'Describe {{prompt}} in rich detail.', 'turning it off keeps the saved instruction');
  // A family that has none: no such line.
  await f.ui.edit(await shippedWorkflow('ltx25'));
  assert.equal(
    under(f.$('native-workflow-parameters')).some(node => node.id === 'native-enhance-switch'),
    false,
  );
});

test('the prompt, the seed and the size are no lines: what a workflow holds of them is kept to the letter; a fixed prompt of before leaves with a change', async t => {
  const { workflowFingerprint } = await import('./fixtures/contrats.mjs');
  const f = await setup(t),
    record = structuredClone(f.template);
  record.parameters.prompt = { policy: 'model', type: 'string', maxLength: 4000, default: 'Un chat roux', description: 'Décris la scène en anglais.' };
  record.parameters.seed = { policy: 'model', type: 'integer', default: 3 };
  record.parameters.width = { policy: 'model', type: 'integer', default: 512, min: 256, max: 1024, description: 'Wider for a landscape.' };
  await f.ui.edit(record);
  f.$('native-workflow-description').value = 'Chats';
  assert.equal(await f.ui.saveEditor(), true, f.$('native-workflow-error').textContent);
  for (const name of ['prompt', 'seed', 'width', 'height']) assert.deepEqual(lastSave(f).parameters[name], record.parameters[name], name);
  // A prompt fixed in a workflow of before was refused at each creation (a locked setting cannot
  // be written). Saved untouched, the workflow is the one that was stored…
  const fixed = structuredClone(f.template);
  fixed.parameters.prompt = { policy: 'fixed', value: 'Un portrait' };
  await f.ui.edit(fixed);
  assert.equal(f.ui.editorDirty(), false);
  assert.equal(await f.ui.saveEditor(), true, f.$('native-workflow-error').textContent);
  const untouched = lastSave(f);
  assert.deepEqual(untouched.parameters.prompt, { policy: 'fixed', value: 'Un portrait' });
  // (nor is a setting it never had added to it: « Enrichir le prompt », off)
  assert.equal(untouched.parameters.expandPrompt, undefined);
  assert.equal(workflowFingerprint(untouched), workflowFingerprint(fixed));
  // …and with a change of the user's, the prompt is written at each creation from then on.
  await f.ui.edit(structuredClone(untouched));
  f.$('native-workflow-description').value = 'Portraits serrés';
  assert.equal(f.ui.editorDirty(), true);
  assert.equal(await f.ui.saveEditor(), true, f.$('native-workflow-error').textContent);
  assert.deepEqual(lastSave(f).parameters.prompt, { policy: 'model', type: 'string' });
});

test('Krea 2: its denoise is Axolithe’s, no line; one a copy of before fixed at 1 with an image to modify is said to ignore it', async t => {
  const f = await setup(t),
    krea = await shippedWorkflow('krea2');
  await f.ui.edit(structuredClone(krea), { name: 'Krea 2' });
  assert.deepEqual(namesOf(f, 'native-workflow-parameters'), ['Étapes', 'Guidage', 'Enrichir le prompt avant chaque image']);
  assert.equal(
    under(f.$('native-workflow-parameters')).some(node => node.id === 'native-value-denoise'),
    false,
  );
  assert.equal(f.$('native-workflow-warning').hidden, true);
  // The only guidance a distilled model takes: greyed, and said.
  assert.equal(f.$('native-value-cfg').disabled, true);
  assert.equal(await f.ui.saveEditor(), true, f.$('native-workflow-error').textContent);
  assert.deepEqual(lastSave(f).parameters.denoise, krea.parameters.denoise);
  // A copy the user fixed at 1 (« Fixe », until 0.6.127): the image to modify would be ignored.
  const own = structuredClone(krea);
  own.parameters.denoise = { policy: 'fixed', value: 1 };
  await f.ui.edit(own, { name: 'Krea 2' });
  assert.equal(f.$('native-workflow-warning').hidden, false);
  assert.match(f.$('native-workflow-warning').textContent, /image à modifier est ignorée/);
  assert.equal(f.$('native-workflow-chosen').textContent, 'Il écrit le prompt et choisit la taille ; les réglages plus bas restent les vôtres.');
  assert.equal(await f.ui.saveEditor(), true);
  assert.deepEqual(lastSave(f).parameters.denoise, { policy: 'fixed', value: 1 }, 'theirs, kept as it is');
});

/** (0.6.784) What the window hears of its controls: a `change`, a click (on one of its buttons or not). */
const heard = (f, type, target = {}) =>
  f
    .$('native-workflow-fields')
    .listeners[type].forEach(listen => listen({ target: { closest: () => null, ...target } }));
const settled = async () => {
  for (let turn = 0; turn < 8; turn++) await new Promise(resolve => setTimeout(resolve, 2));
};
const saves = f => f.calls.filter(call => call.route === 'generation/workflows' && call.body);

test('(0.6.784) each change is saved as it is made: no « Enregistrer », nothing asked when leaving', async t => {
  const f = await setup(t);
  await f.ui.edit(f.template);
  // Nothing changed: nothing is sent, whatever is heard.
  heard(f, 'change');
  await settled();
  assert.equal(saves(f).length, 0);
  // A field left (its `change`): saved, the window still open, the cursor where it was.
  f.$('native-workflow-description').value = 'Portraits de nuit';
  heard(f, 'change');
  await settled();
  assert.deepEqual(saves(f).map(call => call.body.description), ['Portraits de nuit']);
  assert.equal(f.ui.isEditing(), true);
  assert.equal(f.ui.editorDirty(), false);
  assert.equal(f.workflows[0].description, 'Portraits de nuit');
  assert.notEqual(f.$('native-workflow-error').focused, true);
  // A click in a field saves nothing; on a button of the window (a LoRA removed, « Valeur de base »), what it changed.
  f.$('native-workflow-description').value = 'Portraits de jour';
  heard(f, 'click');
  await settled();
  assert.equal(saves(f).length, 1);
  heard(f, 'click', { closest: selector => (selector === 'button' ? {} : null) });
  await settled();
  assert.deepEqual(saves(f).map(call => call.body.description), ['Portraits de nuit', 'Portraits de jour']);
  // Back: nothing is asked, and what was typed and not left yet is saved first; the focus back where it was.
  f.$('native-workflow-description').value = 'Portraits de studio';
  await f.ui.requestBack();
  assert.equal(f.ui.isEditing(), false);
  assert.equal(f.$('workflow-editor').hidden, true);
  assert.equal(f.document.activeElement.focused, true);
  assert.equal(f.workflows[0].description, 'Portraits de studio');
});

test('(0.6.784) what cannot be saved is said without taking the cursor; leaving says it once, then gives it up', async t => {
  const f = await setup(t);
  await f.ui.edit(f.template);
  f.$('native-workflow-description').value = '  ';
  heard(f, 'change');
  await settled();
  assert.equal(saves(f).length, 0);
  assert.match(f.$('native-workflow-error').textContent, /pour quoi Axolithe choisit ce modèle/);
  assert.notEqual(f.$('native-workflow-error').focused, true, 'the cursor stays in the field');
  // Leaving: said once, in sight (the window stays); again, the model stays as it was saved last.
  await f.ui.requestBack();
  assert.equal(f.ui.isEditing(), true);
  assert.equal(f.$('native-workflow-error').focused, true);
  let after = 0;
  await f.ui.requestBack(() => after++);
  assert.equal(f.ui.isEditing(), false);
  assert.equal(after, 1);
  assert.equal(f.workflows[0].description, 'Portraits in studio');
  // Refused by the server: said the same way, and the next change it takes is saved.
  await f.ui.edit(f.workflows[0]);
  f.$('native-workflow-description').value = 'Incompatible';
  f.failSave = true;
  heard(f, 'change');
  await settled();
  assert.match(f.$('native-workflow-error').textContent, /incompatible/);
  assert.equal(f.ui.editorDirty(), true);
  f.failSave = false;
  f.$('native-workflow-description').value = 'Portraits de nuit';
  heard(f, 'change');
  await settled();
  assert.equal(f.$('native-workflow-error').hidden, true);
  assert.equal(f.workflows[0].description, 'Portraits de nuit');
});

test('(0.6.784) two windows for a model: « Localiser », its files alone; « Modifier », its settings and its LoRA', async t => {
  const f = await setup(t);
  await f.ui.edit(f.template, { name: 'Krea 2', part: 'files' });
  assert.deepEqual(
    [f.$('workflow-editor').dataset.part, f.$('native-workflow-title').textContent],
    ['files', 'Fichiers de Krea 2'],
  );
  await f.ui.requestBack();
  await f.ui.edit(f.template, { name: 'Krea 2' });
  assert.deepEqual(
    [f.$('workflow-editor').dataset.part, f.$('native-workflow-title').textContent],
    ['settings', 'Réglages de Krea 2'],
  );
});

test('Échap in the window of a model is answered at the key: back to its page, what was typed saved, never the settings closed', async t => {
  const f = await setup(t);
  f.$('settings').open = true;
  await f.ui.edit(f.template);
  f.$('native-workflow-description').value = 'Portraits de nuit';
  const press = (extra = {}) => {
    const event = {
      key: 'Escape',
      defaultPrevented: false,
      stopped: false,
      preventDefault() {
        this.defaultPrevented = true;
      },
      stopPropagation() {
        this.stopped = true;
      },
      ...extra,
    };
    f.document.press(event);
    return event;
  };
  // A page may refuse a close request only once per user activation, and Échap is not one: prevented at the key,
  // none is made. (0.6.784) Nothing is asked: what was typed is saved, and the window leaves for the page of the model.
  let event = press({ target: { closest: () => f.$('settings') } });
  assert.equal(event.defaultPrevented, true);
  assert.equal(event.stopped, true, 'the guard of the settings does not hear it');
  await settled();
  assert.equal(f.ui.isEditing(), false);
  assert.equal(f.$('workflow-editor').hidden, true);
  assert.equal(f.$('settings').open, true);
  assert.equal(f.workflows[0].description, 'Portraits de nuit');
  // Answered already (a list of glass closes on Échap), another key, another window over the
  // settings: not this window's.
  await f.ui.edit(f.workflows[0]);
  for (const extra of [{ defaultPrevented: true }, { key: 'Enter' }, { isComposing: true }, { target: { closest: () => ({}) } }]) {
    event = press(extra);
    assert.equal(event.stopped, false);
    await settled();
    assert.equal(f.ui.isEditing(), true);
  }
  await f.ui.requestBack();
  // No model open: the key is the settings' (their guard answers it).
  event = press();
  assert.equal(event.defaultPrevented, false);
  assert.equal(event.stopped, false);
});

test('« Dossiers à part »: a folder a line (its name, the folder, « Localiser », « Détecter », « ? »); « Détecter » gives back the one of the models folder, kept as no folder apart (0.6.131)', async t => {
  const f = await setup(t);
  // The folder of the models folder: nothing to detect, and its « ? » says what it holds, and where.
  const vae = f.$('generation-vae-root'),
    detect = f.$('generation-vae-root-detect'),
    help = f.$('generation-vae-root-help'),
    heard = () => vae.listeners.input.forEach(listener => listener());
  assert.equal(vae.value, 'C:/atelier/models/VAE');
  assert.deepEqual([detect.disabled, detect.dataset.unavailable, detect.title], [true, 'true', 'C’est déjà le dossier du dossier des modèles.']);
  assert.equal(help.dataset.help, 'Les fichiers qui transforment le calcul d’un modèle en image, en vidéo ou en son. Dans le dossier des modèles : C:/atelier/models/VAE.');
  assert.equal(help.attributes['aria-label'], 'Aide : ' + help.dataset.help);
  assert.equal(f.ui.values().vaeRoot, '');
  // A folder apart, typed: « Détecter » lights up and says which folder it gives back.
  vae.value = 'D:/my VAE';
  heard();
  assert.deepEqual([detect.disabled, detect.dataset.unavailable, detect.title], [false, 'false', 'Reprendre le dossier du dossier des modèles : C:/atelier/models/VAE']);
  assert.match(help.dataset.help, / Dossier à part, choisi par vous : D:\/my VAE\.$/);
  assert.equal(f.ui.values().vaeRoot, 'D:/my VAE');
  detect.onclick();
  assert.deepEqual([vae.value, detect.disabled, f.ui.values().vaeRoot], ['C:/atelier/models/VAE', true, '']);
  // Browsed: the same.
  await f.$('generation-vae-root-browse').onclick();
  assert.deepEqual([vae.value, detect.disabled, f.ui.values().vaeRoot], ['C:/models/new.safetensors', false, 'C:/models/new.safetensors']);
  // (The folders nobody touched keep theirs greyed.)
  assert.equal(f.$('generation-lora-root-detect').disabled, true);

  // A folder that was kept apart: detected, nothing is kept of it (not the default one spelled out,
  // which would stay behind when the models folder is changed).
  const kept = await setup(t),
    api = kept.api;
  kept.api = async (route, body) => {
    if (route !== 'generation') return api(route, body);
    const answer = await (await api('generation')).json();
    return Response.json({ ...answer, config: { ...answer.config, vaeRoot: 'E:/vae' }, folders: { ...answer.folders, vae: 'E:/vae' } });
  };
  const state = {};
  kept.ui = setupNativeWorkflows({ api: (...args) => kept.api(...args), state, node: kept.node, notice() {} });
  await kept.ui.refresh();
  assert.deepEqual([kept.$('generation-vae-root').value, kept.ui.values().vaeRoot, kept.$('generation-vae-root-detect').disabled], ['E:/vae', 'E:/vae', false]);
  kept.$('generation-vae-root-detect').onclick();
  assert.deepEqual([kept.$('generation-vae-root').value, kept.ui.values().vaeRoot], ['C:/atelier/models/VAE', '']);
});

test('le dossier des modèles changé : les « Dossiers à part » montrés sont ceux du nouveau dossier', async t => {
  const f = fixture(),
    previous = globalThis.document;
  globalThis.document = f.document;
  t.after(() => {
    globalThis.document = previous;
  });
  let dossier = 'C:/atelier/models';
  const api = async (route, body) => {
    const response = await f.api(route, body);
    if (route !== 'generation') return response;
    const read = await response.json(),
      sous = Object.fromEntries(Object.entries(read.folders).map(([role, path]) => [role, path.replace('C:/atelier/models', dossier)]));
    return Response.json({ ...read, config: { ...read.config, modelsDir: dossier }, folders: sous, defaultFolders: sous });
  };
  const state = {},
    ui = setupNativeWorkflows({ api, state, node: f.node, notice() {} });
  await ui.refresh();
  assert.equal(f.$('generation-vae-root').value, 'C:/atelier/models/VAE');
  // Enregistré : le serveur rend le réglage, sans redire les dossiers.
  dossier = 'D:/autres';
  // Comme app.js : l'état porte déjà le réglage gardé quand la page le reçoit.
  state.generation = { enabled: true, pythonPath: '', modelsDir: dossier };
  ui.saved({ generation: state.generation });
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(f.$('generation-vae-root').value, 'D:/autres/VAE');
});
