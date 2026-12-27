/**
 * « Il ne demande plus rien. », au bout du fil, là où vous venez de le choisir, et « Redemander ». Ensuite, la puce du dossier le dit
 * (workspace.mjs) : cette ligne n'est pas gardée avec la conversation.
 */
import { bouton } from '../composants/bouton.mjs';
import { noeud } from '../composants/noeud.mjs';
import { signe } from '../composants/signe.mjs';
import { LIBRE, REDEMANDER } from '../workspace.mjs';

/** `redemander()` : vrai, c'est fait. */
export function ligneDuPermis({ redemander }) {
  const phrase = noeud('span', { texte: `${LIBRE}.` }),
    marque = signe('non-vu'),
    ligne = noeud('div', { classe: 'tout-permis', role: 'status' }, marque, phrase),
    retour = bouton({
      ...REDEMANDER,
      sorte: 'doux',
      action: async () => {
        retour.disabled = true;
        if (!(await redemander())) return void (retour.disabled = false);
        marque.replaceWith(signe('arrete'));
        phrase.textContent = 'Il vous demandera de nouveau.';
        retour.remove();
      },
    });
  ligne.append(retour);
  return ligne;
}
