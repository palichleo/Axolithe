/**
 * La partie « LoRA » de la page d'un LLM : ses lignes (composants/loras.mjs), les fichiers que le serveur propose avec ce qui
 * les empêche d'aller au modèle, et ce qui s'y règle, gardé comme le reste de sa mémoire.
 */
import { choixDUnLora, lignesLoras } from '../../composants/loras.mjs';
import { ouvrirMenu } from '../../composants/menu.mjs';
import { vientDeFermer } from '../../composants/panneau.mjs';

export function lorasDuLLM(axolithe) {
  const { $, state, api, reglerLeLLM } = axolithe;
  const ajouter = $('llm-lora-add'),
    changer = loras => reglerLeLLM({ loras });
  /** Le LLM montré, les fichiers lus pour lui, ses choix : ce que la partie dessine. */
  let montre = { id: '', fichiers: [], choisis: [] },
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
      ...lignesLoras({ ...montre, changer, classes: { ligne: 'settings-row', nom: 'settings-row-name' } }),
    );
    // Sans LoRA, la partie tient sur la ligne de son titre.
    boite.hidden = !montre.choisis.length;
    $('llm-lora-add-mot').textContent = montre.choisis.length ? 'Ajouter un autre LoRA' : 'Ajouter un LoRA';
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
    let files;
    try {
      ({ files } = await (await api('models/loras?id=' + encodeURIComponent(id))).json());
    } catch {
      // Ceux d'avant restent : relus à la prochaine ouverture.
      return;
    }
    if (session !== state.settingsSession || montre.id !== id) return;
    montre = { ...montre, fichiers: files };
    dessiner();
  }
  /** La partie du LLM `id` (aucun : rien à montrer), avec ces choix. */
  function peindreLesLoras(id, choisis) {
    $('llm-lora-fields').hidden = !id;
    const autre = id !== montre.id;
    montre = { id, fichiers: autre ? [] : montre.fichiers, choisis };
    if (autre) $('llm-lora-error').hidden = true;
    dessiner();
    if (autre || aRelire) void lireLesLoras(id);
    aRelire = false;
  }
  /** La page s'ouvre : ses fichiers ont pu changer depuis la dernière fois. */
  const relireAuProchainDessin = () => (aRelire = true);
  function choisirUnFichier() {
    $('llm-lora-error').hidden = true;
    void axolithe.choisirUnFichier('model', $('model-path').value, path => {
      const { choisis } = montre;
      if (!choisis.some(lora => lora.path === path)) changer([...choisis, { path, strength: 1, on: true }]);
    });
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
    const menu = ouvrirMenu(ajouter, choixDUnLora({ ...montre, changer, choisirUnFichier }), { nom: 'Ajouter un LoRA' });
    // La raison d'un refus se lit à côté du menu : au-dessus, elle cachait les autres choix.
    for (const ligne of menu?.querySelectorAll('[aria-disabled="true"]') ?? []) ligne.dataset.tipSide = 'left';
  };
  /** Un réglage de la mémoire du LLM refusé : d'un LoRA, sous ses lignes ; d'autre chose, là où les Paramètres le disent. */
  function refusDeLaMemoire(error) {
    if (!$('settings').open || !error?.code?.startsWith('llm-lora-')) return axolithe.settingsRefused(error);
    $('llm-lora-error').textContent = error.message;
    $('llm-lora-error').hidden = false;
  }
  return { peindreLesLoras, lireLesLoras, relireAuProchainDessin, refusDeLaMemoire };
}
