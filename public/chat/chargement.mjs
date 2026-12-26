/**
 * Un message envoyé pendant que le modèle s'ouvre : « Charge Qwen 3 · 35 % » sur la ligne d'Axolithe ; sa bulle dit ce qui se passe.
 * Ce que le moteur dit d'un modèle qui sera lent se lit au-dessus, à la place de la réponse ; quand le contexte réglé le ralentit,
 * un plus petit y est proposé : un clic le prend, et le modèle se rouvre ; sans clic, rien ne change.
 */
import { bouton } from '../composants/bouton.mjs';
import { eteindre, noeud } from '../composants/noeud.mjs';
import { enK } from './demandes/blocage.mjs';

const EN_ATTENDANT =
  'Votre message partira dès qu’Axolithe sera prêt. Le premier chargement peut prendre quelques minutes.';

const chaqueSeconde = faire => {
  const id = setInterval(faire, 1000);
  return () => clearInterval(id);
};

/**
 * `view` : la réponse en cours (sa trace, son corps) ; `etat()` : celui du modèle, tel que le serveur le dit ;
 * `nom()` : celui qui s'ouvre ; `accepter(contexte)` : garde ce contexte et rouvre le modèle ; `attente` : ce que dit la bulle en
 * attendant (après une création, Axolithe revient sur la carte pour répondre).
 */
export function chargementDuModele({
  view,
  nom = () => '',
  etat,
  accepter,
  attente = EN_ATTENDANT,
  every = chaqueSeconde,
}) {
  const dit = noeud('span'),
    ligne = noeud('p', { classe: 'message-waiting' }, dit);
  let arreter = null,
    propose = null,
    geste = null;
  /** Le bouton du contexte proposé, le même tant que la proposition ne change pas. */
  const proposer = contexte => {
    if (contexte === propose) return;
    propose = contexte;
    geste?.remove();
    geste =
      contexte &&
      bouton({
        mot: `Passer à ${enK(contexte)}`,
        sorte: 'doux',
        action: () => {
          const voulu = geste;
          eteindre(voulu, 'Le modèle se rouvre.');
          // Refusé (la raison est dite) : il se clique de nouveau.
          void accepter(contexte).then(pris => pris || eteindre(voulu));
        },
      });
    if (geste) ligne.append(' ', geste);
  };
  const battre = () => {
    const { progress, notice, suggestedContext } = etat() ?? {};
    // Où il en est, quand le moteur sait le dire.
    view.trace.charge({ nom: nom(), part: Number.isInteger(progress) ? progress / 100 : null, aide: attente });
    dit.textContent = notice || (suggestedContext ? attente : '');
    proposer(suggestedContext ?? null);
    // (Le même bloc d'une seconde à l'autre : un clic en cours n'est pas perdu.)
    if (!dit.textContent) ligne.remove();
    else if (ligne.parentElement !== view.body) view.body.replaceChildren(ligne);
  };
  return {
    show() {
      if (arreter) return;
      battre();
      arreter = every(battre);
    },
    stop() {
      arreter?.();
      arreter = null;
      view.trace.charge(null);
      ligne.remove();
    },
  };
}
