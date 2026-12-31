/**
 * Les notes posées sur une maquette, dans la saisie du chat de sa conversation (« 3 notes sur boulangerie.html », avec sa croix),
 * et dans la bulle du message qui les a emportées. Rien ne part sans que vous envoyiez ; la croix les retire de la saisie, elles
 * restent sur la maquette.
 */
import { NOTES } from '../apercu/mots.mjs';
import { noeud, icone } from '../../composants/noeud.mjs';

export const motDesNotes = ({ nom, liste }) => NOTES.combien(liste.length, nom);

/** La liste courte d'une bulle : « 1. h1 « Chez Lucie » : plus grand ». */
export function notesDites(notes) {
  return noeud(
    'div',
    { classe: 'message-notes' },
    noeud('p', { classe: 'message-notes-titre' }, icone('bulle', 'petite'), noeud('span', { texte: motDesNotes(notes) })),
    noeud('ol', {}, ...notes.liste.map(note => noeud('li', { texte: NOTES.dite(note) }))),
  );
}

export function notesDansLaSaisie(axolithe) {
  const { state } = axolithe;
  /** Conversation → `{ numero, version, nom, liste }`. */
  const attente = new Map();
  const ici = () => attente.get(state.conversationId) ?? null;
  const change = () => {
    axolithe.renderAttachments();
    axolithe.updateControls();
  };
  const notesJointes = {
    /** Ce qui attend sur une version ; aucune note : plus rien dans la saisie. */
    proposer(de, notes) {
      if (notes.liste.length) attente.set(de, notes);
      else if (attente.get(de)?.numero === notes.numero) attente.delete(de);
      else return;
      change();
    },
    joint: () => Boolean(ici()),
    /** La pièce jointe, dans la liste de celles de la saisie. */
    rendre(hote) {
      const notes = ici();
      if (!notes) return;
      const croix = noeud('button', { type: 'button', 'aria-label': NOTES.retirer }, icone('x', 'petite'));
      croix.onclick = () => {
        attente.delete(state.conversationId);
        change();
      };
      hote.append(noeud('div', { classe: 'attachment is-notes' }, icone('bulle'), noeud('span', { classe: 'attachment-notes coupe', texte: motDesNotes(notes) }), croix));
    },
    /** Elles partent avec le message, de la conversation montrée ou de `de`. */
    prendre(de = state.conversationId) {
      const notes = attente.get(de) ?? null;
      attente.delete(de);
      return notes;
    },
    /** Le message n'est pas parti : elles reviennent. */
    reprendre(de, notes) {
      if (!notes || attente.has(de)) return;
      attente.set(de, notes);
      change();
    },
  };
  return { notesJointes };
}
