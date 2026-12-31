/**
 * Le temps d'une vidéo, dans la barre du bas : jouer, le début, le moment du plan, la fin, sa durée. `reglable` : le début se règle
 * aussi (une vidéo déjà faite) ; sinon il est l'image dont elle part.
 *
 *   trajet({ reglable, jouer(), bout('start' | 'end'), aller(t) })  →  { element, vues, mettre({ joue, immobile, bout, duree }), marquer(t) }
 */
import { boutonIcone } from '../composants/bouton.mjs';
import { eteindre, eteint, icone, noeud } from '../composants/noeud.mjs';
import { dureeDite } from '../durees.mjs';

const PAS = 1000;

export function trajet({ reglable, jouer, bout, aller }) {
  const lire = boutonIcone({ icone: 'play', nom: 'Voir le mouvement', action: jouer }),
    vignette = (mot, lequel, dit) => {
      const vue = noeud('canvas'),
        element = noeud('button', { type: 'button', classe: 'trajet-bout', data: { tip: dit } }, vue, noeud('span', { texte: mot }));
      element.onclick = () => bout(lequel);
      element.vue = vue;
      return element;
    },
    debut = vignette('Début', 'start', reglable ? 'Régler le début' : 'La vidéo commence ici'),
    fin = vignette('Fin', 'end', reglable ? 'Régler la fin' : 'Où la caméra arrive'),
    moment = noeud('input', { type: 'range', min: 0, max: PAS, step: 1, value: 0, 'aria-label': 'Le moment du plan' }),
    duree = noeud('span', { classe: 'mono trajet-duree' }),
    element = noeud('div', { classe: 'neuf trajet' }, lire, debut, moment, fin, duree);
  moment.oninput = () => aller(moment.value / PAS);
  return {
    element,
    vues: { debut: debut.vue, fin: fin.vue },
    mettre({ joue, immobile, bout: tenu, duree: secondes }) {
      const mot = joue ? 'Pause' : 'Voir le mouvement';
      if (lire.dataset.nom !== mot) lire.replaceChildren(icone(joue ? 'pause' : 'play'));
      lire.setAttribute('aria-label', mot);
      lire.dataset.nom = lire.dataset.tip = mot;
      if (immobile || eteint(lire)) eteindre(lire, immobile);
      debut.setAttribute('aria-pressed', String(tenu === 'start'));
      fin.setAttribute('aria-pressed', String(tenu === 'end'));
      duree.textContent = dureeDite(secondes);
    },
    marquer(t) {
      const ici = String(Math.round(t * PAS));
      if (moment.value !== ici) moment.value = ici;
      moment.style.setProperty('--part', t * 100 + '%');
    },
  };
}
