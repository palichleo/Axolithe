/**
 * Paramètres › Application : une ligne par bloc, « Ajouter » ou « Retirer ». Retirer ne supprime rien, et le dit avant.
 */
import { bouton } from '../composants/bouton.mjs';
import { eteindre, noeud } from '../composants/noeud.mjs';
import { sizeText } from '../missing-file.mjs';
import { partDite } from './etat.mjs';

/** `place` : où vont les lignes. `retenu()` : pourquoi rien ne se retire maintenant, '' : on le peut. */
export function lignesDesBlocs(place, blocs, { retenu }) {
  /** Celui que l'on va retirer, et ce que le serveur a refusé. */
  let sur = '',
    refus = { id: '', dit: '' };
  const retirer = async id => {
      const dit = await blocs.retirer(id);
      [sur, refus] = ['', { id, dit }];
      dessiner();
    },
    choisir = id => {
      [sur, refus] = [id, { id: '', dit: '' }];
      dessiner();
    };
  function gestes(bloc) {
    if (bloc.etat === 'en-cours') return [noeud('span', { classe: 'bloc-part mono', texte: partDite(bloc) }), bouton({ mot: 'Arrêter', action: () => void blocs.arreter(bloc.id) })];
    if (bloc.etat !== 'present') return [bouton({ mot: bloc.erreur ? 'Réessayer' : 'Ajouter', action: () => void blocs.ajouter(bloc.id) })];
    if (sur === bloc.id) return [bouton({ mot: 'Retirer', sorte: 'oui', action: () => void retirer(bloc.id) }), bouton({ mot: 'Garder', sorte: 'doux', action: () => choisir('') })];
    const un = bouton({ mot: 'Retirer', action: () => choisir(bloc.id) });
    eteindre(un, retenu());
    return [un];
  }
  function dite(bloc) {
    if (refus.id === bloc.id && refus.dit) return refus.dit;
    if (sur === bloc.id) return bloc.reste;
    if (bloc.erreur) return bloc.erreur;
    return bloc.etat === 'absent' && bloc.octets > 0 ? `${bloc.phrase.replace(/\.$/, '')} · ${sizeText(bloc.octets)}` : bloc.phrase;
  }
  function dessiner() {
    const tenait = place.contains(document.activeElement);
    place.replaceChildren(
      ...blocs.tous().map(bloc =>
        noeud(
          'div',
          { classe: 'settings-row' },
          noeud('span', { classe: 'settings-row-name', texte: bloc.nom }, noeud('small', { role: 'status', texte: dite(bloc) })),
          noeud('span', { classe: 'settings-row-actions' }, ...gestes(bloc)),
        ),
      ),
    );
    if (tenait) place.querySelector('button')?.focus({ preventScroll: true });
    // La recherche les trouve par leur nom.
    const cadre = place.closest('[data-settings-item]');
    if (cadre) cadre.dataset.settingsKeywords = ['bloc blocs ajouter retirer', ...blocs.tous().flatMap(bloc => [bloc.nom, bloc.phrase])].join(' ');
  }
  blocs.suivre(dessiner);
  return { dessiner };
}
