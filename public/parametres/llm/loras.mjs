/**
 * La partie « LoRA » de la page d'un LLM : ses lignes (composants/loras.mjs), les fichiers que le serveur propose avec ce qui
 * les empêche d'aller au modèle, ceux qui se préparent (le serveur les suit, le fil dit où ils en sont), et ce qui s'y règle,
 * gardé comme le reste de sa mémoire.
 */
import { choixDUnLora, lignesLoras } from '../../composants/loras.mjs';
import { ouvrirMenu } from '../../composants/menu.mjs';
import { vientDeFermer } from '../../composants/panneau.mjs';
import { memoryOf } from './modele.mjs';

export function lorasDuLLM(axolithe) {
  const { $, state, api, reglerLeLLM } = axolithe;
  const ajouter = $('llm-lora-add'),
    changer = loras => reglerLeLLM({ loras });
  /** Le LLM montré, les fichiers lus pour lui, ceux qui se préparent, ses choix : ce que la partie dessine. */
  let montre = { id: '', fichiers: [], preparations: [], choisis: [] },
    dessine = '',
    aRelire = false,
    lecture = null;

  function dessiner() {
    const cle = JSON.stringify(montre);
    if (cle === dessine) return;
    dessine = cle;
    const boite = $('llm-loras'),
      tenait = boite.contains(document.activeElement) ? document.activeElement : null;
    boite.replaceChildren(
      ...lignesLoras({ ...montre, changer, prendre, annuler, classes: { ligne: 'settings-row', nom: 'settings-row-name' } }),
    );
    // Sans LoRA, la partie tient sur la ligne de son titre.
    const vide = !montre.choisis.length && !montre.preparations.length;
    boite.hidden = vide;
    $('llm-lora-add-mot').textContent = !vide ? 'Ajouter un autre LoRA' : 'Ajouter un LoRA';
    // La ligne redessinée, ou partie avec son LoRA : le clavier reste dans le bloc.
    if (tenait) {
      const sienne = [...boite.querySelectorAll('[data-foyer]')].find(element => element.dataset.foyer === tenait.dataset.foyer);
      (sienne ?? ajouter).focus({ preventScroll: true });
    }
  }
  /** Les fichiers proposés à ce LLM, relus : à l'ouverture de sa page, et après un enregistrement. */
  function lireLesLoras(id = montre.id) {
    const lue = lire(id).finally(() => lecture === lue && (lecture = null));
    return (lecture = lue);
  }
  async function lire(id) {
    if (!id) return;
    const session = state.settingsSession;
    let files, preparing;
    try {
      ({ files, preparing } = await (await api('models/loras?id=' + encodeURIComponent(id))).json());
    } catch {
      // Ceux d'avant restent : relus à la prochaine ouverture.
      return;
    }
    if (session !== state.settingsSession || montre.id !== id) return;
    montre = { ...montre, fichiers: files, preparations: preparing };
    dessiner();
  }
  const refuser = error => {
    $('llm-lora-error').textContent = error.message;
    $('llm-lora-error').hidden = false;
  };
  /** Demande au serveur ce qu'il fait de ce fichier, ou de cette préparation ; sa réponse est pour le LLM montré à cet instant. */
  async function demander(route, corps) {
    const { id } = montre;
    $('llm-lora-error').hidden = true;
    try {
      const dit = await (await api(route, { id, ...corps })).json();
      if (montre.id !== id) return null;
      if (dit.preparing) {
        montre = { ...montre, preparations: dit.preparing };
        dessiner();
      }
      return dit;
    } catch (error) {
      if (montre.id === id) refuser(error);
      return null;
    }
  }
  /** Ce fichier est choisi : prêt, il s'ajoute ; sinon il se prépare, et le serveur l'ajoutera. `accords` : ce qu'il peut prendre. */
  async function prendre(path, accords = {}) {
    const pret = (await demander('models/loras/prepare', { path, ...accords }))?.ready,
      { choisis } = montre;
    if (pret && !choisis.some(lora => lora.path === pret)) changer([...choisis, { path: pret, strength: 1, on: true }]);
  }
  const annuler = path => demander('models/loras/prepare/cancel', { path });
  /** Le fil : où en sont les préparations d'un LLM, et ses LoRA quand l'un d'eux vient de le rejoindre. */
  function suivreLesLoras({ llm, preparing, loras }) {
    if (loras && state.llmValues) state.llmValues[llm] = { ...(state.llmValues[llm] ?? memoryOf(state.config)), loras };
    if (llm !== montre.id) return;
    montre = { ...montre, preparations: preparing, choisis: loras ?? montre.choisis };
    dessiner();
    // Ce que la liste en dit a changé avec lui : son fichier est là, ou il est refusé.
    if (loras || preparing.some(une => une.state === 'error')) void lireLesLoras();
  }
  /** La partie du LLM `id` (aucun : rien à montrer), avec ces choix. */
  function peindreLesLoras(id, choisis) {
    $('llm-lora-fields').hidden = !id;
    const autre = id !== montre.id;
    montre = { id, fichiers: autre ? [] : montre.fichiers, preparations: autre ? [] : montre.preparations, choisis };
    if (autre) $('llm-lora-error').hidden = true;
    dessiner();
    if (autre || aRelire) void lireLesLoras(id);
    aRelire = false;
  }
  /** La page s'ouvre : ses fichiers ont pu changer depuis la dernière fois. */
  function relireAuProchainDessin() {
    aRelire = true;
    // Un refus d'une visite d'avant ne dit plus rien.
    $('llm-lora-error').hidden = true;
  }
  function choisirUnFichier() {
    $('llm-lora-error').hidden = true;
    void axolithe.choisirUnFichier('lora', $('model-path').value, prendre);
  }
  ajouter.onclick = async () => {
    // Le dossier se lit encore (un disque endormi) : sans ses fichiers, le menu dirait qu'il est vide.
    if (lecture && !vientDeFermer(ajouter)) {
      if (ajouter.hasAttribute('aria-busy')) return;
      const { id } = montre;
      ajouter.setAttribute('aria-busy', 'true');
      while (lecture) await lecture;
      ajouter.removeAttribute('aria-busy');
      // Parti ailleurs pendant ce temps : rien ne s'ouvre dans son dos.
      if (montre.id !== id || !ajouter.getClientRects().length) return;
    }
    const menu = ouvrirMenu(ajouter, choixDUnLora({ ...montre, prendre, choisirUnFichier }), { nom: 'Ajouter un LoRA' });
    // La raison d'un refus se lit à côté du menu : au-dessus, elle cachait les autres choix.
    for (const ligne of menu?.querySelectorAll('[aria-disabled="true"]') ?? []) ligne.dataset.tipSide = 'left';
  };
  /** Un réglage de la mémoire du LLM refusé : d'un LoRA, sous ses lignes ; d'autre chose, là où les Paramètres le disent. */
  function refusDeLaMemoire(error) {
    if (!$('settings').open || !error?.code?.startsWith('llm-lora-')) return axolithe.settingsRefused(error);
    refuser(error);
  }
  return { peindreLesLoras, lireLesLoras, suivreLesLoras, relireAuProchainDessin, refusDeLaMemoire };
}
