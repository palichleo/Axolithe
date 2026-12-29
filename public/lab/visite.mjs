/**
 * La visite : une seule fois, au premier modèle. Trois phrases pendant son étude, qui prend du temps, puis une devant le résultat, chacune
 * avec son vol. Une étude dure : on peut fermer Axolithe entre les deux moitiés, chacune se retient donc à part.
 */
import { bouton } from '../composants/bouton.mjs';
import { noeud } from '../composants/noeud.mjs';
import { laPlusLourde } from './parties.mjs';
import { borner } from './scene/camera.mjs';

/** De combien de Go le résultat se montre plus grand, avant de descendre à la taille choisie, et ce que dure la descente. */
const PLUS_GRAND = 14,
  DESCENTE = 2900,
  PAS = 90;

/** Chaque phrase, et ce que la caméra fait pendant qu'elle se lit : `aller({ vue, ville, etat })` ; rend ce qui l'arrête, s'il le faut. */
const PHRASES = {
  'lab-analyse': [
    {
      dit: ({ couches }) => `Voici votre modèle. L’input entre d’un côté, traverse ses ${couches} layers, et l’output sort de l’autre.`,
      aller({ vue }) {
        const { couches: n, etage, fond } = vue.tours;
        vue.regarder({ tour: -78, pente: 15, pres: 3.2, x: 0, y: etage * 5, z: fond / 2 }, 2);
        if (vue.calme) return;
        let parcouru = 0;
        vue.voyager(secondes => {
          parcouru += secondes * n * 0.16;
          vue.camera.voulu.x = borner(parcouru - n * 0.14, 0, n);
          return parcouru < n * 1.14;
        });
      },
    },
    {
      dit: () => 'Chaque tour est une partie du modèle, et chaque étage un bit de précision. L’original en a seize.',
      aller({ vue, ville, etat }) {
        const { parties, couches } = etat.modele,
          montree = laPlusLourde(parties, Math.min(couches, Math.max(2, Math.round(couches * 0.32)))),
          tour = vue.tours.liste[montree];
        ville.visitee = montree;
        vue.regarder({ tour: -34, pente: 20, pres: 2.3, x: tour.x, y: 7 * vue.tours.etage, z: tour.z }, 2);
      },
    },
    {
      dit: () => 'Axolithe essaie chaque partie. Plus une tour s’éclaire, plus la réponse dépend d’elle.',
      aller: ({ vue }) => vue.regarder({ tour: -38, pente: 52, pres: 1, x: null }, 2),
    },
  ],
  'lab-resultat': [
    {
      dit: () => 'Pour tenir, les tours les moins utiles perdent leurs étages en premier. Les points au-dessus marquent la hauteur de l’original.',
      aller({ vue, etat }) {
        vue.regarder({ tour: -58, pente: 24, pres: 1, x: null }, 2);
        if (vue.calme) return;
        const { taille: vers, modele, contexte } = etat,
          de = Math.min(modele.tailles(contexte).at(-1).go, vers + PLUS_GRAND),
          depart = performance.now(),
          horloge = setInterval(() => {
            const part = Math.min(1, (performance.now() - depart) / DESCENTE),
              taille = Math.round(de + (vers - de) * part);
            if (taille !== etat.taille) etat.changer({ taille });
            if (part === 1) clearInterval(horloge);
          }, PAS);
        return () => clearInterval(horloge);
      },
    },
  ],
};

/** `vues` : `{ vue(nom), voir(nom) }`, ce que l'utilisateur a déjà vu une fois, gardé avec ses réglages. */
export function laVisite(etat, ville, vues) {
  const phrase = noeud('p', { role: 'status' }),
    points = noeud('span', { classe: 'lab-points', 'aria-hidden': 'true' }),
    passer = bouton({ mot: 'Passer', sorte: 'doux', action: () => finir(true) }),
    suivant = bouton({ mot: 'Suivant', action: () => aller(etat.visite + 1) }),
    element = noeud('div', { classe: 'lab-conte', role: 'group', 'aria-label': 'La visite' }, phrase, noeud('div', {}, points, passer, suivant));
  let moitie = '',
    /** La taille choisie, que la dernière phrase fait bouger. */
    gardee = 0,
    arreter;

  /** Le vol de la phrase s'arrête. */
  function poser() {
    arreter?.();
    arreter = null;
    ville.vue?.voyager(null);
    ville.visitee = -1;
  }
  function aller(rang) {
    poser();
    if (rang >= PHRASES[moitie].length) return finir(false);
    etat.changer({ visite: rang, choisie: -1, libre: false });
    arreter = PHRASES[moitie][rang].aller({ vue: ville.vue, ville, etat });
    ville.montrer();
  }
  /** `tout` : l'utilisateur n'en veut pas, l'autre moitié ne viendra pas non plus. */
  function finir(tout) {
    poser();
    moitie = '';
    if (tout) for (const nom of Object.keys(PHRASES)) vues.voir(nom);
    etat.changer({ visite: -1, choisie: -1, libre: false, taille: gardee });
  }
  /** La moitié qui conviendrait maintenant ; '' : aucune. */
  function laquelle() {
    const { phase, arrive, etude, modele } = etat;
    if (phase === 'analyse') return !arrive && etude.state === 'running' && etude.step ? 'lab-analyse' : '';
    const mesure = phase === 'pret' && modele.parties.some(partie => partie.change !== null);
    return mesure && etat.place.tient && !etat.entier ? 'lab-resultat' : '';
  }
  return {
    element,
    passer: () => finir(true),
    /** La page se montre de nouveau : la phrase en cours reprend son vol. */
    reprendre: () => etat.visite >= 0 && aller(etat.visite),
    montrer() {
      // Le modèle est parti pendant la visite, un autre a pris sa place, ou la carte graphique : elle s'arrête avec eux.
      if (etat.visite >= 0 && (!etat.modele || ville.vue?.vole === false)) return finir(false);
      if (etat.visite < 0 && moitie) {
        poser();
        moitie = '';
      }
      const nom = etat.visite < 0 && ville.vue?.vole && etat.modele?.parties.length ? laquelle() : '';
      if (nom && !vues.vue(nom)) {
        vues.voir(nom);
        [moitie, gardee] = [nom, etat.taille];
        return aller(0);
      }
      const ouverte = etat.visite >= 0;
      element.classList.toggle('vue', ouverte);
      if (!ouverte) return;
      const phrases = PHRASES[moitie],
        derniere = etat.visite === phrases.length - 1;
      phrase.textContent = phrases[etat.visite].dit(etat.modele);
      points.replaceChildren(...phrases.map((_, i) => noeud('i', { classe: i === etat.visite ? 'la' : '' })));
      suivant.lastElementChild.textContent = derniere ? 'J’ai compris' : 'Suivant';
      passer.hidden = derniere;
    },
  };
}
