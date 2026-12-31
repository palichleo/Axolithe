/**
 * Axolithe a besoin d'un bloc qui manque pour ce que vous demandez : la carte, au bout du fil. Ajouté, d'ici ou d'ailleurs, le serveur
 * reprend la demande seul et retire la carte ; « Pas maintenant », il répond sans lui.
 */
import { blocDeDemande } from '../chat/demandes/bloc.mjs';
import { sizeText } from '../missing-file.mjs';
import { partDite } from './etat.mjs';

const titreDe = un => {
  const suite = un.etat === 'en-cours' ? partDite(un) : un.octets > 0 ? sizeText(un.octets) : '';
  return [`Ajouter ${un.leNom}`, suite].filter(Boolean).join(' · ');
};

/** `plusTard()` : la réponse part au serveur ; `change(bloc)` : la carte est redessinée. Rend `{ bloc, finir }`. */
export function demandeDUnBloc(id, blocs, { plusTard, change }) {
  const signeDe = un => JSON.stringify([un.etat, un.erreur]),
    dessiner = un =>
      blocDeDemande({
        nom: `Ajouter ${un.leNom}`,
        titre: titreDe(un),
        phrase: un.erreur || [un.phrase, un.note].filter(Boolean).join(' '),
        etat: un.etat === 'en-cours' ? 'en-cours' : 'a-vous',
        boutons:
          un.etat === 'en-cours'
            ? [{ mot: 'Arrêter', sorte: 'creux', action: () => void blocs.arreter(id) }]
            : [
                { mot: un.erreur ? 'Réessayer' : 'Ajouter', sorte: 'oui', action: () => void blocs.ajouter(id) },
                { mot: 'Pas maintenant', sorte: 'doux', action: plusTard },
              ],
      }),
    bloc = dessiner(blocs.de(id));
  let montre = bloc,
    signe = signeDe(blocs.de(id));
  const finir = blocs.suivre(() => {
    const un = blocs.de(id);
    // (Il est là : le serveur retire la carte.)
    if (un.etat === 'present') return;
    // D'un pour cent à l'autre, seul son titre change.
    if (signe === signeDe(un)) return void (montre.element.querySelector('.demande-titre').textContent = titreDe(un));
    signe = signeDe(un);
    montre = dessiner(un);
    change(montre);
  });
  return { bloc, finir };
}
