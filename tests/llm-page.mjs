/** La page d'un LLM : ce qui devine les mots suivants, dans chacun de ses états ; « Supprimer » et ses refus. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { pageDUnLLM, REPONSES, vitesses } from '../public/parametres/llm/page.mjs';
import { modelesLocaux } from '../public/parametres/llm/modele.mjs';
import { lorasDuLLM } from '../public/parametres/llm/loras.mjs';
import { supprimerUnLLM } from '../public/parametres/llm/supprimer.mjs';
import { setupContextControl, setupSamplingControl } from '../public/settings-controls.mjs';
import { assembler } from './fixtures/axolithe.mjs';
import { attendre, poserPage } from './fixtures/page.mjs';

const GO = 1024 ** 3;
const DFLASH = 'D:/LLM/muse/dflash.gguf';
const devineur = autre => ({ kind: 'dflash', path: DFLASH, found: DFLASH, auto: true, with: null, without: null, state: 'used', ...autre });
const tete = autre => ({ kind: 'mtp', path: '', found: '', auto: false, with: null, without: null, state: 'paused', ...autre });

/** La page d'un LLM posée : `valeurs` ses réglages, `faits` ce que dit son fichier, `serveur(route)` ce qui répond. */
function poser(t, { valeurs = {}, faits = {}, serveur, supprimer } = {}) {
  const { $ } = poserPage(t),
    modele = { id: 'm', name: 'Muse', modelPath: 'D:/LLM/muse/muse.gguf', projectorPath: '' },
    etat = {
      config: { modelPath: '', projectorPath: '', contextSize: 32768, gpuLayers: 999 },
      detectedModels: [modele],
      models: [modele],
      llmPageId: 'm',
      llmValues: { m: { contextSize: 32768, maxOutputTokens: null, gpuLayers: 999, ...valeurs } },
      llmFacts: { m: faits },
    },
    demandes = [],
    signaux = [],
    supprimes = [],
    avis = [];
  $('context-size').style.setProperty = () => {};
  Object.assign($('llm-temperature'), { min: '0', max: '2', step: '0.05' });
  Object.assign($('llm-top-p'), { min: '0', max: '1', step: '0.01' });
  Object.assign($('llm-top-k'), { min: '0', max: '200', step: '1' });
  $('settings').open = true;
  const axolithe = assembler(
    {
      $,
      state: etat,
      node(balise, classe, texte) {
        const element = document.createElement(balise);
        if (classe) element.className = classe;
        if (texte !== undefined) element.textContent = texte;
        return element;
      },
      api: async (route, _corps, options) => {
        demandes.push(route);
        if (options?.signal) signaux.push(options.signal);
        const rendu = await serveur?.(route);
        return { json: async () => rendu ?? { facts: etat.llmFacts, files: [], preparing: [] } };
      },
      notice: mots => avis.push(mots),
      updateControls() {},
      keepSetting: async () => true,
      settingsPages: { page: () => 'llm', open() {} },
      removeLLM: async (id, fichiers) => {
        supprimes.push([id, fichiers]);
        return supprimer ? supprimer(id, fichiers) : {};
      },
    },
    modelesLocaux,
    pageDUnLLM,
    lorasDuLLM,
    supprimerUnLLM,
  );
  axolithe.contextControl = setupContextControl($, contextSize => axolithe.reglerLeLLM({ contextSize }));
  axolithe.samplingControls = Object.fromEntries(
    Object.entries(REPONSES).map(([cle, nom]) => [cle, setupSamplingControl($, 'llm-' + nom, nom, valeur => axolithe.reglerLeLLM({ [cle]: valeur }))]),
  );
  axolithe.paintLLMPage();
  return { $, axolithe, etat, demandes, signaux, supprimes, avis };
}

test('l’interrupteur est allumé quand « Toujours » est choisi, ou quand l’automatique s’en sert ; il envoie ce qu’il faut', t => {
  for (const [auto, mtp, allume, envoye] of [
    [true, undefined, true, 'never'],
    [true, 'never', false, 'auto'],
    [true, 'always', true, 'never'],
    [false, undefined, false, 'always'],
    [false, 'never', false, 'always'],
    [false, 'always', true, 'auto'],
  ]) {
    const page = poser(t, { valeurs: mtp ? { mtp } : {}, faits: { draft: tete({ auto }) } }),
      interrupteur = page.$('llm-draft');
    assert.equal(interrupteur.getAttribute('aria-checked'), String(allume), `${auto} ${mtp}`);
    if (!auto && !allume)
      assert.equal(interrupteur.dataset.tip, 'Un défaut de llama.cpp peut l’arrêter après une réponse vide. Allumez-le pour essayer.');
    interrupteur.onclick();
    assert.equal(page.etat.llmDrafts.m.mtp, envoye, `${auto} ${mtp}`);
    assert.deepEqual(Object.keys(page.etat.llmDrafts.m), ['mtp']);
    assert.equal(interrupteur.getAttribute('aria-checked'), String(!allume));
  }
});

test('la ligne de ce qui devine : absente sans rien à deviner, DFLASH ou MTP, ses vraies vitesses, sa mise de côté dite', t => {
  const rien = poser(t, { faits: { draft: null } });
  assert.equal(rien.$('llm-draft-row').hidden, true);
  const dflash = poser(t, { faits: { draft: devineur({ with: 84.4, without: 36 }) } });
  assert.deepEqual(
    ['llm-draft-name', 'llm-draft-speed'].map(id => dflash.$(id).textContent),
    ['DFLASH', '84 tok/s avec, 36 sans'],
  );
  assert.deepEqual([dflash.$('draft-path').value, dflash.$('draft-pick').hidden, dflash.$('draft-reset').hidden], [DFLASH, false, true]);
  const mtp = poser(t, { faits: { draft: tete({ without: 66 }) } });
  assert.deepEqual(['llm-draft-name', 'llm-draft-speed'].map(id => mtp.$(id).textContent), ['MTP', '66 tok/s sans']);
  assert.deepEqual([mtp.$('draft-path').value, mtp.$('draft-pick').hidden, mtp.$('draft-reset').hidden], ['', true, true]);
  // Une tête MTP livrée à part : son fichier, là où Axolithe l'a trouvée.
  const TETE = 'D:/modeles/mtp_dflash/mtp-muse.gguf';
  const aPart = poser(t, { faits: { draft: tete({ path: TETE, found: TETE, auto: true, state: 'untried' }) } });
  assert.deepEqual(
    [aPart.$('llm-draft-name').textContent, aPart.$('draft-path').value, aPart.$('draft-pick').hidden, aPart.$('draft-reset').hidden],
    ['MTP', TETE, true, true],
  );
  assert.deepEqual([vitesses({ with: 108 }), vitesses({ with: null, without: null }), vitesses({ with: 0, without: 5 })], ['108 tok/s avec', '', '0 tok/s avec, 5 sans']);
  const aide = 'Il devine les mots suivants, pour écrire plus vite.';
  const dites = Object.fromEntries(
    ['used', 'untried', 'off', 'slower', 'refused', 'noRoom', 'unmeasured', 'paused', 'missing'].map(state => [
      state,
      poser(t, { faits: { draft: devineur({ state }) } }).$('llm-draft-said').dataset.tip,
    ]),
  );
  assert.deepEqual([dites.used, dites.untried, dites.off], [aide, aide, aide]);
  const ecartes = ['slower', 'refused', 'noRoom', 'unmeasured', 'paused', 'missing'].map(state => dites[state]);
  assert.ok(ecartes.every(mots => mots.startsWith(aide + ' ') && !/bientôt/i.test(mots)));
  assert.equal(new Set(ecartes).size, 6);
  // Personne n'a mesuré : la page ne dit pas qu'il ne tient pas.
  assert.match(dites.unmeasured, /pas mesuré ici/);
  assert.doesNotMatch(dites.unmeasured, /ne tient pas/);
});

test('un fichier DFLASH choisi se rend par « Rétablir » quand un autre est à côté, ou quand il manque', t => {
  const choisi = 'E:/autre/dflash.gguf';
  for (const [found, state, rendu] of [
    [DFLASH, 'used', true],
    ['', 'used', false],
    ['', 'missing', true],
    [choisi, 'used', false],
  ]) {
    const page = poser(t, { valeurs: { dflash: choisi }, faits: { draft: devineur({ path: choisi, found, state }) } });
    assert.equal(page.$('draft-reset').hidden, !rendu, `${found} ${state}`);
    assert.equal(page.$('draft-path').value, choisi);
    if (!rendu) continue;
    page.$('draft-reset').onclick();
    assert.equal(page.etat.llmDrafts.m.dflash, 'auto');
    assert.equal(page.$('draft-reset').hidden, true);
  }
});

test('ce qui vaut l’automatique n’est pas encore su : « Automatique » sans nombre, et rien n’est envoyé', t => {
  const page = poser(t, { faits: { temperature: null, topP: 0.95 } });
  assert.deepEqual(
    ['temperature-value', 'temperature-auto', 'top-p-value', 'top-k-value'].map(id => page.$(id).value || page.$(id).textContent),
    ['', 'Automatique', '0,95', ''],
  );
  assert.equal(page.etat.llmDrafts, undefined);
});

/** Ce que le serveur montre des fichiers d'un LLM. */
const fichier = (name, role, octets, autre = {}) => ({ path: 'D:/LLM/muse/' + name, name, role, bytes: octets, stamp: 'x', usedBy: [], keep: '', ...autre });
const LISTE = {
  id: 'm',
  bytes: 14.6 * GO,
  files: [
    fichier('muse.gguf', 'model', 14.6 * GO),
    fichier('mmproj.gguf', 'vision', 1.5 * GO, { keep: 'shared', usedBy: ['Muse Q8', 'Muse F16'] }),
    fichier('dflash.gguf', 'dflash', 1.8 * GO, { keep: 'link' }),
    fichier('parti.gguf', 'vision', 0, { keep: 'missing' }),
  ],
};
/** « Supprimer » ouvert, la liste lue. */
async function ouvrir(t, liste = LISTE, supprimer) {
  const page = poser(t, { serveur: route => (route.startsWith('models/files') ? liste : null), supprimer });
  page.$('remove-llm').onclick();
  await attendre();
  return page;
}
const coche = page => ['llm-enlever', 'llm-effacer'].map(id => page.$(id).getAttribute('aria-checked'));
const lignes = page => page.$('llm-supprimer-fichiers').children.map(li => li.children.map(part => part.textContent));

test('« L’enlever de la liste » est coché d’abord : rien des fichiers n’est envoyé', async t => {
  const page = await ouvrir(t);
  assert.equal(page.$('llm-supprimer').montre, true);
  assert.equal(document.activeElement, page.$('llm-enlever'));
  assert.deepEqual(page.demandes.filter(route => route.startsWith('models/files')), ['models/files?id=m']);
  assert.deepEqual([coche(page), page.$('llm-supprimer-fichiers').hidden, page.$('llm-supprimer-oui').textContent], [['true', 'false'], true, 'Enlever de la liste']);
  await page.$('llm-supprimer-oui').onclick();
  assert.deepEqual(page.supprimes, [['m', undefined]]);
  assert.equal(page.$('llm-supprimer').montre, false);
});

test('enlevé avant que la liste de ses fichiers soit lue : elle n’est plus demandée, et rien ne se redessine d’elle', async t => {
  let lue;
  const page = poser(t, { serveur: route => (route.startsWith('models/files') ? new Promise(resolve => (lue = resolve)) : null) });
  page.$('remove-llm').onclick();
  await attendre();
  await page.$('llm-supprimer-oui').onclick();
  assert.deepEqual([page.signaux.length, page.signaux[0].aborted], [1, true]);
  lue(LISTE);
  await attendre();
  assert.deepEqual(page.supprimes, [['m', undefined]]);
  assert.equal(page.$('llm-effacer-dit').textContent, 'Lecture de ses fichiers…');
});

test('« Supprimer aussi ses fichiers » : la liste du serveur, ce qui reste et pourquoi, le bouton dit combien ; renvoyée telle quelle', async t => {
  let finir;
  const page = await ouvrir(t, LISTE, () => new Promise(resolve => (finir = resolve)));
  page.$('llm-effacer').onclick();
  assert.deepEqual(coche(page), ['false', 'true']);
  assert.equal(page.$('llm-effacer-dit').textContent, 'Rend 14,6 Go, pour de bon.');
  assert.deepEqual(lignes(page), [
    ['muse.gguf', '14,6 Go'],
    ['mmproj.gguf', 'reste', 'sert aussi à Muse Q8, Muse F16'],
    ['dflash.gguf', 'reste', 'c’est un lien'],
    ['parti.gguf', 'reste', 'introuvable'],
  ]);
  const oui = page.$('llm-supprimer-oui');
  assert.equal(oui.textContent, 'Supprimer 14,6 Go');
  const fini = oui.onclick();
  // Pendant la suppression, il ne se clique plus.
  assert.deepEqual([oui.textContent, oui.getAttribute('aria-disabled')], ['Suppression…', 'true']);
  await oui.onclick();
  assert.equal(page.supprimes.length, 1);
  assert.deepEqual(page.supprimes[0], ['m', LISTE.files]);
  finir({ left: [{ name: 'muse.gguf', path: 'x', error: 'Un programme le tient.' }] });
  await fini;
  assert.equal(page.$('llm-supprimer').montre, false);
  assert.deepEqual([page.$('models-status').textContent, page.$('models-status').hidden], ['Resté sur le disque : muse.gguf. Un programme le tient.', false]);
});

test('un refus du serveur se lit dans le panneau, la liste se relit, rien n’est parti', async t => {
  for (const code of ['modele-fichiers-changes', 'modele-a-arreter', 'modele-fichier-ouvert', 'modele-fichier-protege', 'modele-fichier-reste', 'operation-en-cours']) {
    const page = await ouvrir(t, LISTE, () => {
      throw Object.assign(new Error('Refus : ' + code), { status: 409, code });
    });
    page.$('llm-effacer').onclick();
    await page.$('llm-supprimer-oui').onclick();
    assert.equal(page.$('llm-supprimer').montre, true, code);
    assert.deepEqual([page.$('llm-supprimer-refus').textContent, page.$('llm-supprimer-refus').hidden], ['Refus : ' + code, false]);
    assert.equal(page.demandes.filter(route => route.startsWith('models/files')).length, 2);
    assert.deepEqual([page.$('llm-supprimer-oui').textContent, page.$('llm-supprimer-oui').getAttribute('aria-disabled')], ['Supprimer 14,6 Go', 'false']);
  }
});

test('rien à rendre : « Supprimer aussi ses fichiers » est grisé, et la liste dit pourquoi', async t => {
  const page = await ouvrir(t, { id: 'm', bytes: 0, files: [LISTE.files[1]] });
  const effacer = page.$('llm-effacer');
  assert.deepEqual([effacer.getAttribute('aria-disabled'), page.$('llm-effacer-dit').textContent], ['true', 'Aucun ne peut partir.']);
  effacer.onclick();
  assert.deepEqual(coche(page), ['true', 'false']);
  assert.deepEqual(lignes(page), [['mmproj.gguf', 'reste', 'sert aussi à Muse Q8, Muse F16']]);
});

test('au clavier : les flèches changent de choix, Échap ferme sans rien faire', async t => {
  const page = await ouvrir(t),
    enlever = page.$('llm-enlever');
  // (Comme dans une page, le geste remonte au panneau.)
  page.$('llm-supprimer').append(enlever, page.$('llm-effacer'));
  enlever.dire('keydown', { key: 'ArrowDown' });
  assert.equal(document.activeElement, page.$('llm-effacer'));
  assert.deepEqual(coche(page), ['false', 'true']);
  page.$('llm-effacer').dire('keydown', { key: 'Escape' });
  assert.equal(page.$('llm-supprimer').montre, false);
  assert.deepEqual(page.supprimes, []);
});
