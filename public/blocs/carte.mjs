/**
 * La carte d'un bloc qui manque : ses gestes en carrés, gris puis en couleurs à mesure qu'il arrive, son nom, ce qu'il fait, ce qu'il
 * reste à télécharger, et « Ajouter ». Pendant qu'il s'ajoute, l'avancée prend la place du bouton : rien ne change de taille.
 */
import { bouton } from '../composants/bouton.mjs';
import { noeud } from '../composants/noeud.mjs';
import { sizeText } from '../missing-file.mjs';
import { sceneDe } from '../vivant/scenes/registre.mjs';
import { avancer, vif } from '../vivant/vif.mjs';
import { partDite } from './etat.mjs';

export function carteDuBloc(bloc, blocs) {
  const element = noeud('article', { classe: 'bloc-carte', 'aria-label': bloc.nom }),
    scene = vif('scene', { souris: element, scene: { gestes: bloc.scenes.map(geste => sceneDe(geste)) } }),
    taille = noeud('span', { classe: 'bloc-taille mono' }),
    phrase = noeud('p', { classe: 'bloc-phrase' }),
    part = noeud('span', { classe: 'bloc-part mono', role: 'progressbar', 'aria-label': 'Avancée', 'aria-valuemin': '0', 'aria-valuemax': '100' }),
    ajouter = bouton({ mot: 'Ajouter', sorte: 'oui', action: () => void blocs.ajouter(bloc.id) }),
    arreter = bouton({ mot: 'Arrêter', sorte: 'doux', action: () => void blocs.arreter(bloc.id) });
  element.append(
    scene,
    noeud(
      'div',
      { classe: 'bloc-mots' },
      noeud('div', { classe: 'bloc-tete' }, noeud('strong', { classe: 'bloc-titre', texte: bloc.nom }), taille),
      phrase,
      noeud('div', { classe: 'bloc-gestes' }, part, ajouter, arreter),
    ),
  );
  /** Ce que le serveur en dit maintenant. */
  function dire(neuf) {
    const enCours = neuf.etat === 'en-cours',
      tenait = element.contains(document.activeElement);
    taille.textContent = neuf.octets > 0 ? sizeText(neuf.octets) : '';
    phrase.textContent = neuf.erreur || [neuf.phrase, neuf.note].filter(Boolean).join(' ');
    phrase.classList.toggle('erreur', Boolean(neuf.erreur));
    ajouter.querySelector('span').textContent = neuf.erreur ? 'Réessayer' : 'Ajouter';
    [ajouter.hidden, arreter.hidden, part.hidden] = [enCours, !enCours, !enCours];
    part.textContent = partDite(neuf) || 'Préparation';
    part.setAttribute('aria-valuenow', String(neuf.part ?? 0));
    avancer(scene, enCours ? (neuf.part ?? 0) / 100 : 0);
    if (tenait && document.activeElement?.hidden !== false) (enCours ? arreter : ajouter).focus({ preventScroll: true });
  }
  dire(bloc);
  return { element, dire };
}
