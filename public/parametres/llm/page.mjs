/**
 * La page d'un LLM : son nom et ses fichiers, ce qui devine les mots suivants, ses réponses, son contexte. Chaque geste
 * s'enregistre seul, en n'envoyant que ce qui change.
 */
import { wholeWhenCut } from '../../help-tips.mjs';
import { short } from '../../settings-controls.mjs';
import { greyed } from '../moteurs.mjs';
import { memoryOf } from './modele.mjs';

/** Ce que s'envoie pour rendre un réglage à l'automatique. */
export const AUTOMATIQUE = Object.freeze({
  maxOutputTokens: null, gpuLayers: 999, mtp: 'auto', temperature: 'auto', topP: 'auto', topK: 'auto', dflash: 'auto', loras: [],
});
const AIDE_DEVINEUR = 'Il devine les mots suivants, pour écrire plus vite.';
/** Pourquoi ce qui devine est mis de côté, dit dans la bulle de sa ligne. */
const MIS_DE_COTE = {
  slower: 'Mis de côté : ici, il ne fait pas gagner de temps.',
  refused: 'Mis de côté : le moteur s’arrête avec lui, ou ne le connaît pas.',
  noRoom: 'Mis de côté : il ne tient pas ici, ou des couches ou le processeur ont été choisis.',
  unmeasured: 'Mis de côté : pas mesuré ici, la mémoire de la carte ne se lit pas.',
  paused: 'Pas essayé pour l’instant : un défaut de llama.cpp peut l’arrêter.',
  missing: 'Le fichier choisi manque, est abîmé ou est fait pour un autre modèle.',
};
/** La raison d'une ligne que le modèle en marche retient. */
export const EN_MARCHE = 'Il est en marche : arrêtez-le pour changer ceci.';
const RETENUES = ['model-row', 'projector-row', 'llm-draft-row', 'llm-context-row', 'llm-sortie-row', 'llm-couches-row', 'llm-toujours-row'];
/** Les trois réglages d'une réponse, et le nom de leurs commandes dans la page. */
export const REPONSES = Object.freeze({ temperature: 'temperature', topP: 'top-p', topK: 'top-k' });

/** « 84 tok/s avec, 36 sans », ou la seule mesure qu'on a ; rien sans mesure. */
export function vitesses({ with: avec, without: sans } = {}) {
  const [a, s] = [avec, sans].map(valeur => (typeof valeur === 'number' ? Math.round(valeur) : null));
  if (a !== null && s !== null) return `${a} tok/s avec, ${s} sans`;
  return a !== null ? `${a} tok/s avec` : s !== null ? `${s} tok/s sans` : '';
}

export function pageDUnLLM(axolithe) {
  const { $, state, api, llmServerId, llmValues, updateControls, loadModelDraft, estCeluiDuChat } = axolithe;
  const pageItem = () => (state.detectedModels || []).find(entry => entry.id === state.llmPageId);
  const pageFacts = () => state.llmFacts?.[llmServerId(pageItem())];
  const visible = () => $('settings').open && axolithe.settingsPages?.page?.('ai') === 'llm';

  /** La ligne de ce qui devine les mots suivants : son fichier, ses vitesses, son interrupteur. Sans rien à deviner, pas de ligne. */
  function paintDraft(values, draft) {
    $('llm-draft-row').hidden = !draft;
    if (!draft) return;
    const dflash = draft.kind === 'dflash',
      choisi = dflash && values.dflash && values.dflash !== 'auto' ? values.dflash : '',
      mtp = values.mtp ?? 'auto',
      allume = mtp === 'always' || (draft.auto && mtp === 'auto'),
      // Une tête MTP livrée à part a son fichier ; celle du modèle n'en a pas.
      chemin = dflash ? choisi || draft.path || draft.found : draft.path;
    $('llm-draft-name').textContent = dflash ? 'DFLASH' : 'MTP';
    $('llm-draft-speed').textContent = vitesses(draft);
    $('llm-draft-said').dataset.tip = [AIDE_DEVINEUR, MIS_DE_COTE[draft.state]].filter(Boolean).join(' ');
    $('draft-path').value = chemin;
    $('draft-path').classList.toggle('coupe2', !allume);
    $('draft-pick').hidden = !dflash;
    $('draft-reset').hidden = !(choisi && choisi !== draft.found && (draft.found || draft.state === 'missing'));
    $('llm-draft').setAttribute('aria-checked', String(allume));
    $('llm-draft').dataset.tip = allume
      ? mtp === 'always'
        ? 'Deviner les mots suivants : à chaque réponse.'
        : 'Deviner les mots suivants : en Automatique. Axolithe s’en sert quand il fait gagner du temps.'
      : draft.auto
        ? 'Deviner les mots suivants : coupé'
        : 'Un défaut de llama.cpp peut l’arrêter après une réponse vide. Allumez-le pour essayer.';
  }
  /** Ce qui n'est plus proposé mais a été choisi : montré, avec « Rétablir ». */
  function paintChosen(values, draft) {
    const montrer = (id, mots) => {
      $(id + '-row').hidden = !mots;
      $(id).textContent = mots || '';
    };
    const sortie = values.maxOutputTokens,
      couches = values.gpuLayers;
    montrer('llm-sortie', Number.isInteger(sortie) && `${new Intl.NumberFormat('fr-FR').format(sortie)} tokens`);
    montrer(
      'llm-couches',
      Number.isInteger(couches) && couches !== AUTOMATIQUE.gpuLayers &&
        (couches === 0 ? 'Processeur' : `Carte graphique · ${couches} couche${couches > 1 ? 's' : ''}`),
    );
    montrer('llm-toujours', values.mtp === 'always' && (!draft || draft.auto) && 'Toujours');
  }
  /** Ce que la page d'un LLM montre : ses fichiers, ce qui devine, ses réponses, son contexte. */
  function paintLLMPage() {
    const item = pageItem(),
      facts = pageFacts(),
      values = llmValues(item);
    $('llm-page-title').textContent = item?.name || '';
    paintDraft(values, facts?.draft);
    for (const key of Object.keys(REPONSES))
      axolithe.samplingControls[key].setValues({ chosen: values[key], automatic: facts?.[key] ?? null });
    const contextMax = facts?.contextMax;
    try {
      axolithe.contextControl.setValues({ contextSize: values.contextSize, contextMax });
    } catch {
      // Une valeur que la page ne sait pas montrer (écrite à la main) : le premier cran.
      axolithe.contextControl.setValues({ contextMax });
    }
    $('llm-context-name').dataset.tip =
      'Ce qu’il garde en tête pendant une conversation.' +
      (contextMax < 1048576 ? ` Ce modèle s’arrête à ${short(Math.max(32768, contextMax))}.` : '');
    paintChosen(values, facts?.draft);
    axolithe.peindreLesLoras(llmServerId(item), values.loras ?? []);
    $('remove-llm').hidden = !item || item.id === 'current';
    updateControls();
  }
  /** Le modèle en marche retient ses fichiers, son contexte et sa suppression : grisés, leur raison dite. */
  function verrouillerLaPage(running) {
    const retenu = Boolean(running && axolithe.llmPageIsActive());
    $('llm-files').disabled = retenu;
    for (const id of RETENUES) {
      if (retenu) $(id).dataset.tip = EN_MARCHE;
      else delete $(id).dataset.tip;
    }
    greyed($('remove-llm'), retenu ? 'Arrêtez-le d’abord.' : '');
  }
  /** The page of the LLM `id` opened (its line's icon Réglages). */
  function openLLMPage(id) {
    const item = (state.detectedModels || []).find(entry => entry.id === id);
    if (!item) return false;
    // (A field of the page left meanwhile is kept by its own part, before this one shows: nothing to ask.)
    if (state.llmPageId !== id) loadModelDraft(item);
    axolithe.relireAuProchainDessin();
    paintLLMPage();
    $('model-paths').open = true;
    axolithe.settingsPages?.open?.('ai', 'llm', { focus: true });
    showPathEnds();
    return true;
  }
  /** The paths of the files at their end in their fields: the name of the file is what is read. */
  function showPathEnds() {
    for (const id of ['model-path', 'projector-path', 'draft-path']) {
      const field = $(id);
      if (field && typeof field.scrollWidth === 'number') field.scrollLeft = field.scrollWidth;
    }
  }
  /** Un ou des réglages du LLM de la page choisis : ce qui change part, et lui seul. */
  function reglerLeLLM(patch) {
    const item = pageItem(),
      id = llmServerId(item);
    if (!id) return;
    const values = llmValues(item),
      changed = Object.entries(patch).filter(([key, value]) => value !== (values[key] ?? AUTOMATIQUE[key]));
    if (!changed.length) return;
    state.llmDrafts ??= {};
    state.llmDrafts[id] = { ...state.llmDrafts[id], ...Object.fromEntries(changed) };
    paintLLMPage();
    void axolithe.keepSetting('llm-memory');
  }
  /** Ce qui est tapé et pas encore quitté, pris ; puis gardé. */
  function keepLLMMemory() {
    for (const [key, nom] of Object.entries(REPONSES))
      if (document.activeElement === $(nom + '-value')) axolithe.samplingControls[key].saisir();
    return axolithe.keepSetting('llm-memory');
  }
  /** Ce que les fichiers disent (ce qui devine et où il en est), relu après un enregistrement. */
  async function relireLesFaits() {
    const session = state.settingsSession;
    try {
      const library = await (await api('models')).json();
      if (session !== state.settingsSession) return;
      state.llmFacts = library.facts || {};
    } catch {
      // Ceux d'avant restent : relus à la prochaine ouverture.
      return;
    }
    if (!visible()) return;
    const values = llmValues(pageItem()),
      draft = pageFacts()?.draft;
    paintDraft(values, draft);
    paintChosen(values, draft);
    showPathEnds();
    void axolithe.lireLesLoras();
  }
  async function saveLLMMemory() {
    const llms = Object.fromEntries(Object.entries(state.llmDrafts || {}).map(([id, draft]) => [id, { ...draft }]));
    // Those of the LLM in use go to its engine as well (the server puts them in config.json).
    await axolithe.keepSettings({ llms });
    state.llmValues ??= {};
    for (const [id, sent] of Object.entries(llms)) {
      const kept = { ...(state.llmValues[id] ?? memoryOf(state.config)), ...sent };
      for (const key of ['mtp', 'temperature', 'topP', 'topK', 'dflash']) if (kept[key] === 'auto') delete kept[key];
      state.llmValues[id] = kept;
      // What changed again while it was being kept stays in hand.
      const draft = state.llmDrafts[id];
      for (const key of Object.keys(sent)) if (draft?.[key] === sent[key]) delete draft[key];
      if (draft && !Object.keys(draft).length) delete state.llmDrafts[id];
    }
    void relireLesFaits();
  }
  /** The memory refused: what each LLM keeps, on its page again. */
  function showKeptLLMMemory() {
    state.llmDrafts = {};
    if (visible()) paintLLMPage();
  }
  /** A LLM refused: the round back on the one config.json runs, the page of a LLM as its name and files are kept. */
  function showKeptLLM() {
    const kept = (state.detectedModels || []).find(estCeluiDuChat);
    // (None runs: no round.)
    $('detected-model').value = kept ? kept.id : '';
    const item = pageItem();
    if (item) loadModelDraft(item);
    if (!$('settings').open) return;
    if (axolithe.settingsPages?.page?.('ai') === 'llm') {
      paintLLMPage();
      showPathEnds();
    } else updateControls();
    axolithe.renderLLMList();
  }
  /** The same for a LLM, in its page when it is the one shown. */
  function llmRefused(error) {
    if (!visible() || $('settings').dataset.tab !== 'ai') return axolithe.settingsRefused(error);
    $('llm-error').textContent = error?.message || String(error);
    $('llm-error').hidden = false;
  }

  // Quitté (au clavier aussi), un chemin se relit par sa fin : le navigateur le ramène à son début.
  for (const id of ['model-path', 'projector-path', 'draft-path']) {
    wholeWhenCut($(id));
    $(id).addEventListener?.('blur', () => setTimeout(showPathEnds));
  }
  $('llm-draft').onclick = () => {
    const draft = pageFacts()?.draft;
    if (!draft) return;
    const oui = $('llm-draft').getAttribute('aria-checked') !== 'true';
    reglerLeLLM({ mtp: oui ? (draft.auto ? 'auto' : 'always') : draft.auto ? 'never' : 'auto' });
  };
  // Sa ligne partie avec lui, le clavier reste dans le bloc.
  for (const [id, patch] of [
    ['llm-sortie', { maxOutputTokens: AUTOMATIQUE.maxOutputTokens }],
    ['llm-couches', { gpuLayers: AUTOMATIQUE.gpuLayers }],
    ['llm-toujours', { mtp: AUTOMATIQUE.mtp }],
  ])
    $(id + '-reset').onclick = () => {
      reglerLeLLM(patch);
      $('context-size').focus?.({ preventScroll: true });
    };
  $('draft-reset').onclick = () => {
    reglerLeLLM({ dflash: AUTOMATIQUE.dflash });
    $('draft-pick').focus?.({ preventScroll: true });
  };
  return {
    paintLLMPage, openLLMPage, showPathEnds, reglerLeLLM, verrouillerLaPage, showKeptLLM, keepLLMMemory, saveLLMMemory,
    showKeptLLMMemory, llmRefused,
  };
}
