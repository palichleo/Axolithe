/**
 * Le champ d'une note, posé près de ce qu'elle vise : une ligne qui grandit. Entrée ou un clic ailleurs la gardent, Échap
 * l'abandonne ; une note déjà là s'efface d'ici, une note partie ne se change plus.
 */
import { NOTES } from '../chat/apercu/mots.mjs';
import { bouton } from '../composants/bouton.mjs';
import { noeud } from '../composants/noeud.mjs';
import { placeDeLaBarre } from './maquette-retouche-barre.mjs';

/** `zone` : le cadre de la prise ; `garder(note, mots)`, `effacer(note)` ; `note` : celle qu'on change, ou null pour une neuve. */
export function champDeNote({ zone, garder, effacer }) {
  let ouvert = null;
  function fermer(gardee = false) {
    const ici = ouvert;
    if (!ici) return;
    ouvert = null;
    ici.couche.remove();
    const mots = ici.saisie.value.trim();
    if (gardee && !ici.note?.envoyee && mots && mots !== (ici.note?.mots ?? '')) garder(ici.note, mots, ici.endroit);
  }
  return {
    ouvert: () => Boolean(ouvert),
    /** `rect` : ce qu'elle vise, à la taille de la maquette ; `endroit` : ce qu'une neuve retiendra. */
    ouvrir({ note = null, endroit = null, rect, part, ecran }) {
      fermer(true);
      const saisie = noeud('textarea', { classe: 'maquette-note-saisie', rows: '1', maxlength: '500', placeholder: NOTES.question, 'aria-label': NOTES.question, readonly: note?.envoyee }),
        retirer = note && !note.envoyee && bouton({ mot: NOTES.effacer, icone: 'corb', action: () => (fermer(), effacer(note)) }),
        champ = noeud('div', { classe: 'maquette-note-champ', role: 'group', 'aria-label': NOTES.mot }, saisie, retirer, note?.envoyee && noeud('span', { classe: 'maquette-note-partie', texte: NOTES.partie })),
        couche = noeud('div', { classe: 'maquette-retouche' }, champ),
        grandir = () => {
          saisie.style.height = 'auto';
          saisie.style.height = `${saisie.scrollHeight}px`;
        };
      saisie.value = note?.mots ?? '';
      saisie.oninput = grandir;
      saisie.onkeydown = evenement => {
        if (evenement.key !== 'Enter' && evenement.key !== 'Escape') return;
        if (evenement.key === 'Enter' && (evenement.shiftKey || evenement.isComposing)) return;
        // (Échap ferme le champ seulement : la retouche, la vue restent.)
        evenement.preventDefault();
        evenement.stopPropagation();
        fermer(evenement.key === 'Enter');
      };
      champ.addEventListener('focusout', evenement => !champ.contains(evenement.relatedTarget) && fermer(true));
      ouvert = { note, endroit, saisie, couche };
      zone.append(couche);
      Object.assign(couche.style, { width: `${ecran.largeur * part}px`, height: `${ecran.hauteur * part}px` });
      grandir();
      const { x, y } = placeDeLaBarre(rect, part, ecran, { largeur: champ.offsetWidth, hauteur: champ.offsetHeight });
      Object.assign(champ.style, { left: `${x}px`, top: `${y}px` });
      saisie.focus({ preventScroll: true });
    },
    fermer,
  };
}
