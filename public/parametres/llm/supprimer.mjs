/**
 * « Supprimer » d'un LLM : l'enlever de la liste (ses fichiers restent sur le disque), ou le supprimer avec ses fichiers,
 * ceux que le serveur montre. C'est la seule action qui ne se rattrape pas.
 */
import { fermer, ouvertIci, ouvrir, vientDeFermer } from '../../composants/panneau.mjs';
import { gigabytes } from '../../llm-lines.mjs';
import { greyed, isGreyed } from '../moteurs.mjs';

/** Pourquoi un fichier reste (`keep` du serveur). */
const RESTE = {
  shared: fichier => `sert aussi à ${fichier.usedBy.join(', ')}`,
  link: () => 'c’est un lien',
  missing: () => 'introuvable',
};

export function supprimerUnLLM(axolithe) {
  const { $, state, api, node, notice } = axolithe;
  const panneau = $('llm-supprimer'),
    bouton = $('remove-llm');
  let cible = '',
    liste = null,
    illisible = '',
    avec = false,
    encours = false,
    // La lecture de ses fichiers en cours (`AbortController`).
    lecture = null;

  const dire = refus => {
    $('llm-supprimer-refus').textContent = refus || '';
    $('llm-supprimer-refus').hidden = !refus;
  };
  function ligne(fichier) {
    const li = node('li', fichier.keep ? 'reste' : ''),
      nom = node('span', 'llm-fichier-nom', fichier.name);
    nom.title = fichier.path;
    li.append(nom, node('span', 'llm-fichier-poids', fichier.keep ? 'reste' : gigabytes(fichier.bytes)));
    if (fichier.keep) {
      const raison = node('small', '', (RESTE[fichier.keep] ?? (() => fichier.keep))(fichier));
      raison.title = raison.textContent;
      li.append(raison);
    }
    return li;
  }
  function peindre() {
    const rien = liste?.bytes === 0;
    if (!liste || rien) avec = false;
    for (const [id, choisi] of [['llm-enlever', !avec], ['llm-effacer', avec]]) {
      $(id).setAttribute('aria-checked', String(choisi));
      $(id).tabIndex = choisi ? 0 : -1;
    }
    greyed(
      $('llm-effacer'),
      !liste ? illisible || 'Lecture de ses fichiers…' : rien ? 'Aucun de ses fichiers ne peut être supprimé : ils restent tous.' : '',
    );
    $('llm-effacer-dit').textContent = !liste
      ? illisible
        ? 'Ses fichiers ne se lisent pas.'
        : 'Lecture de ses fichiers…'
      : rien
        ? 'Aucun ne peut partir.'
        : `Rend ${gigabytes(liste.bytes)}, pour de bon.`;
    const montres = liste && (avec || rien) ? liste.files : [];
    $('llm-supprimer-fichiers').replaceChildren(...montres.map(ligne));
    $('llm-supprimer-fichiers').hidden = !montres.length;
    $('llm-supprimer-oui').textContent = encours ? 'Suppression…' : avec ? `Supprimer ${gigabytes(liste.bytes)}` : 'Enlever de la liste';
    greyed($('llm-supprimer-oui'), encours ? 'Suppression en cours.' : '');
    greyed($('llm-supprimer-annuler'), encours ? 'Suppression en cours.' : '');
  }
  /** La liste de ses fichiers, demandée au serveur. */
  async function lire() {
    lecture?.abort();
    const celle = (lecture = new AbortController());
    let lue = null,
      refus = '';
    try {
      lue = await (await api('models/files?id=' + encodeURIComponent(cible), undefined, { signal: celle.signal })).json();
    } catch (error) {
      refus = error.message;
    }
    if (celle !== lecture) return;
    liste = lue;
    illisible = refus;
    peindre();
  }
  function ouvrirLaSuppression() {
    if (ouvertIci(panneau)) return void fermer(panneau);
    if (vientDeFermer(bouton) || bouton.disabled || isGreyed(bouton) || state.operation) return;
    const item = (state.detectedModels || []).find(entry => entry.id === state.llmPageId);
    if (!item || item.id === 'current') return;
    cible = item.id;
    liste = null;
    illisible = '';
    avec = false;
    encours = false;
    dire('');
    peindre();
    ouvrir(panneau, bouton, { aligne: 'end' });
    $('llm-enlever').focus();
    void lire();
  }
  function choisir(effacer) {
    if (encours || (effacer && isGreyed($('llm-effacer')))) return;
    avec = effacer;
    dire('');
    peindre();
  }
  async function confirmer() {
    if (encours || isGreyed($('llm-supprimer-oui')) || state.operation) return;
    const fichiers = avec ? liste.files : undefined;
    encours = true;
    // Confirmé avant que sa liste soit lue : elle ne sert plus, et il n'y sera plus.
    lecture?.abort();
    lecture = null;
    dire('');
    peindre();
    try {
      const { left = [] } = await axolithe.removeLLM(cible, fichiers);
      encours = false;
      fermer(panneau);
      if (left.length) {
        // Ce qui a résisté reste dit dans « Vos LLM ».
        $('models-status').textContent = left.map(un => `Resté sur le disque : ${un.name}. ${un.error}`).join('\n');
        $('models-status').hidden = false;
      }
    } catch (error) {
      encours = false;
      peindre();
      if (!ouvertIci(panneau)) return void notice(error.message);
      // Rien n'a été supprimé : la liste peut avoir changé.
      dire(error.message);
      await lire();
    }
  }

  bouton.onclick = ouvrirLaSuppression;
  $('llm-enlever').onclick = () => choisir(false);
  $('llm-effacer').onclick = () => choisir(true);
  $('llm-supprimer-annuler').onclick = () => (encours ? undefined : fermer(panneau));
  $('llm-supprimer-oui').onclick = confirmer;
  panneau.addEventListener('keydown', evenement => {
    if (evenement.key === 'Escape') {
      // Lui seul se ferme, pas la page autour.
      evenement.preventDefault();
      evenement.stopPropagation();
      if (!encours) fermer(panneau);
      return;
    }
    const radio = ['llm-enlever', 'llm-effacer'].includes(evenement.target?.id);
    if (!radio || !['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(evenement.key)) return;
    evenement.preventDefault();
    const autre = evenement.target.id === 'llm-enlever' ? 'llm-effacer' : 'llm-enlever';
    choisir(autre === 'llm-effacer');
    $(autre).focus();
  });
  return { ouvrirLaSuppression };
}
