/**
 * La version face à celles que tout le monde connaît : un classement, de la plus fidèle à la moins fidèle, le poids en face. La vôtre y
 * monte et y descend avec la taille. Son nom et sa bulle sont ceux que le serveur donne pour cette taille et ce contexte, tels quels.
 */
import { noeud } from '../../composants/noeud.mjs';
import { situer } from '../comparer.mjs';
import { goExact } from '../mots.mjs';
import { leCadre } from './cadre.mjs';

/** La hauteur d'une ligne, en pixels. */
const LIGNE = 28,
  /** Cet ordinateur n'a pas pu suivre la recette : sa version n'en porte pas le nom. */
  SANS_NOM = 'Votre version';

export function lesVersions(id, fermer) {
  const phrase = noeud('p', { 'aria-live': 'polite' }),
    /** Ce que la colonne pèse : le fichier, ou ce que la carte en porte quand une part reste sur le disque. */
    pesee = noeud('span'),
    rangs = noeud('ol'),
    cadre = leCadre(
      { nom: 'Votre version, face aux autres', id, fermer },
      noeud('h2', { texte: 'Version' }),
      phrase,
      noeud('p', { classe: 'lab-colonnes' }, noeud('span', { texte: 'La plus fidèle en haut' }), pesee),
      rangs,
    );
  /** Une ligne par version, posées une fois : la vôtre passe devant les autres sous les yeux. */
  let lignes = [];
  function poser(combien) {
    lignes = Array.from({ length: combien }, () => {
      const [nom, poids] = [noeud('span'), noeud('b')];
      return { nom, poids, element: noeud('li', { style: `height:${LIGNE}px`, 'aria-setsize': combien }, nom, poids) };
    });
    rangs.style.height = `${combien * LIGNE}px`;
    rangs.replaceChildren(...lignes.map(ligne => ligne.element));
  }
  return {
    element: cadre.element,
    montrer({ modele, place, panneau }) {
      const ouvert = panneau === 'versions';
      cadre.ouvrir(ouvert);
      if (!ouvert) return;
      const { connues } = modele,
        toutes = [...connues.map((une, i) => ({ nom: une.name, octets: une.card, rang: i < place.rang ? i : i + 1 })), { nom: place.nom || SANS_NOM, dit: place.dit, octets: place.porte, rang: place.rang, sienne: true }];
      phrase.textContent = situer(place, connues);
      pesee.textContent = place.porte < place.octets ? 'Sur la carte' : 'Poids';
      if (lignes.length !== toutes.length) poser(toutes.length);
      toutes.forEach((une, i) => {
        const { nom, poids, element } = lignes[i];
        nom.textContent = une.nom;
        poids.textContent = goExact(une.octets);
        element.classList.toggle('sienne', Boolean(une.sienne));
        if (une.dit) element.dataset.tip = une.dit;
        element.style.transform = `translateY(${une.rang * LIGNE}px)`;
        element.setAttribute('aria-posinset', une.rang + 1);
      });
    },
  };
}
