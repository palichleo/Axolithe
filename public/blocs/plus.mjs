/**
 * Le « + » des blocs, à droite des lieux de la barre : il n'est là que tant qu'un bloc manque. Un clic ouvre une carte par bloc à
 * ajouter ; un filet, sous lui, dit celui qui s'ajoute.
 */
import { noeud } from '../composants/noeud.mjs';
import { basculer, fermer, panneau, replacer } from '../composants/panneau.mjs';
import { carteDuBloc } from './carte.mjs';
import { partDite } from './etat.mjs';

const NOM = 'Ajouter à Axolithe';

export function leBoutonDesBlocs(ancre, blocs) {
  const place = noeud('div', { classe: 'blocs-cartes' }),
    ouvert = panneau({ nom: NOM, parties: [place], classe: 'blocs-panneau' }),
    cartes = new Map();
  ancre.onclick = () => basculer(ouvert, ancre, { aligne: 'end' });

  blocs.suivre(() => {
    const absents = blocs.absents(),
      restent = new Set(absents.map(bloc => bloc.id));
    for (const [id, carte] of cartes)
      if (!restent.has(id)) {
        carte.element.remove();
        cartes.delete(id);
      }
    for (const bloc of absents) {
      if (cartes.has(bloc.id)) cartes.get(bloc.id).dire(bloc);
      else {
        const carte = carteDuBloc(bloc, blocs);
        cartes.set(bloc.id, carte);
        place.append(carte.element);
      }
    }
    const enCours = absents.find(bloc => bloc.etat === 'en-cours'),
      dit = enCours ? [`${enCours.nom} s’ajoute`, partDite(enCours)].filter(Boolean).join(' · ') : NOM;
    ancre.dataset.tip = dit;
    ancre.setAttribute('aria-label', dit);
    ancre.toggleAttribute('data-avance', Boolean(enCours));
    ancre.style.setProperty('--part', String((enCours?.part ?? 0) / 100));
    if (!absents.length) fermer(ouvert);
    ancre.hidden = !absents.length;
    replacer(ouvert, ancre);
  });
}
