/**
 * La première fois, il manque au Lab Python et ses bibliothèques, communs à tout Axolithe (blocs/etat.mjs, `piece`) : leur poids, leur
 * téléchargement, puis le modèle choisi est repris. On peut s'en passer : l'outil de llama.cpp fait alors le travail.
 */
import { bouton } from '../composants/bouton.mjs';
import { noeud } from '../composants/noeud.mjs';
import { sizeText } from '../missing-file.mjs';

const PYTHON = 'python';

/** `change()` : ce qui se dit a changé ; `reprendre({ sansPython })` : le modèle qui attendait est repris. */
export function laPreparation(blocs, { change, reprendre }) {
  const prendre = bouton({ mot: 'Télécharger', sorte: 'oui', action: () => void blocs.preparer(PYTHON) }),
    sans = bouton({ mot: 'Continuer sans', sorte: 'doux', bulle: 'L’outil de llama.cpp réduira vos modèles, moins fidèlement', action: () => reprendre({ sansPython: true }) }),
    arreter = bouton({ mot: 'Arrêter', action: () => void blocs.nePlusPreparer(PYTHON) }),
    gestes = noeud('div', { classe: 'lab-preparer' }),
    enCours = () => Number.isFinite(blocs.piece(PYTHON)?.part);
  let etait = blocs.piece(PYTHON)?.la;
  blocs.suivre(() => {
    const la = blocs.piece(PYTHON)?.la,
      arrive = la && !etait;
    etait = la;
    if (arrive) reprendre();
    else change();
  });
  return {
    gestes,
    /** Le titre, puis la phrase ; ses boutons ne sont là que tant qu'un modèle l'attend (`attendu`). */
    dire(attendu) {
      const voulus = !attendu ? [] : enCours() ? [arreter] : [prendre, sans];
      if (voulus.length !== gestes.children.length || voulus.some((un, i) => un !== gestes.children[i])) gestes.replaceChildren(...voulus);
      const { octets = 0, part, erreur } = blocs.piece(PYTHON) ?? {};
      if (enCours()) return ['Le Lab se prépare', `${part}\u00a0%`];
      return ['Préparer le Lab', erreur || `${sizeText(octets)} à télécharger, une seule fois, pour étudier et réduire vos modèles.`];
    },
  };
}
