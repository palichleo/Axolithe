/**
 * La boule : la caméra se tient et se déplace autour du sujet. Elle ne sait ni où elle est posée, ni quel modèle répond, ni ce qui
 * sera créé : qui l'emploie lui donne ses limites et reçoit ses changements.
 *
 *   const b = boule({ debut, tient, lache, refuse, recentrer, sortir });
 *   lieu.append(b.element);
 *   b.mettre({ limites, resume, centre: { nom, eteint }, raisons });
 *   b.dessiner({ camera, pres, chemin, vive });   à chaque image de qui l'emploie : elle ne tourne pas seule
 *
 * `limites` : geste.mjs, `limites`. `debut()` rend la pose d'où part la main ; `tient(pose, sens)` et `lache()` : gestes.mjs ; `refuse(raison)` : la
 * main tire là où elle ne peut pas ; `recentrer()` : la cible ; `sortir()` : Échap. `raisons` : pourquoi un sens est fermé.
 */
import { icone, noeud } from '../../composants/noeud.mjs';
import { BOULE, autour, dessinateur, prise } from './dessin.mjs';
import { gestes } from './gestes.mjs';
import { pas, places, seule } from './pose.mjs';

// Une flèche va de côté (0) ou de haut en bas (1), dans les deux sens de ce qu'elle déplace.
const FLECHES = { ArrowLeft: [0, -1], ArrowRight: [0, 1], ArrowUp: [1, 1], ArrowDown: [1, -1] };
const DISTANCE = { '+': 1, '=': 1, '-': -1 };
const AIDES = { tour: 'Déplacer la caméra', loin: 'Reculer, approcher' };
// Le temps de voir où l'on est avant qu'un mot ne vienne.
const ATTENTE = 450;

export function boule({ decor = null, debut, tient, lache, refuse, recentrer, sortir, change = () => {} }) {
  let limites = null,
    connues = [],
    points = [],
    raisons = {},
    sur = '',
    tenu = '',
    dire = 0,
    dessine = dessinateur(decor);
  const toile = noeud('canvas'),
    saisie = noeud('button', { type: 'button', classe: 'boule-saisie' }, toile),
    aide = noeud('span', { classe: 'boule-aide', role: 'status' }),
    cible = noeud('button', { type: 'button', classe: 'boule-cible' }, icone('cible')),
    element = noeud('div', { classe: 'camera-boule' }, saisie, aide, cible);

  function aider(texte) {
    clearTimeout(dire);
    if (texte) aide.textContent = texte;
    aide.classList.toggle('mise', Boolean(texte));
  }
  /** Où est la souris, dans les mesures de la boule en vraie grandeur. */
  const surLaBoule = ({ clientX, clientY }) => {
    const { left, top, width } = saisie.getBoundingClientRect(),
      k = BOULE.l / width;
    return [(clientX - left) * k, (clientY - top) * k];
  };
  const main = gestes({
    limites: () => limites,
    surLaBoule,
    echelle: () => saisie.clientWidth / BOULE.l || 1,
    debut: quoi => {
      tenu = quoi;
      aider('');
      element.dataset.tenu = quoi;
      return debut(quoi);
    },
    tient,
    lache: () => {
      tenu = '';
      delete element.dataset.tenu;
      lache();
    },
    refuse: sens => raisons[sens] && refuse(raisons[sens]),
  });
  saisie.onpointerdown = main.prendre;
  saisie.onpointermove = evenement => {
    if (tenu) return;
    const ici = prise(...surLaBoule(evenement));
    if (ici === sur) return;
    sur = ici;
    element.dataset.sur = sur;
    aider('');
    if (sur) dire = setTimeout(() => aider((sur === 'loin' && limites.pres[0] === limites.pres[1] && raisons.pres) || AIDES[sur]), ATTENTE);
    change();
  };
  saisie.onpointerleave = () => {
    sur = '';
    delete element.dataset.sur;
    if (!tenu) aider('');
    change();
  };
  saisie.addEventListener('wheel', main.molette, { passive: false });
  saisie.ondblclick = () => recentrer();
  cible.onclick = () => cible.getAttribute('aria-disabled') !== 'true' && recentrer();
  element.onkeydown = evenement => {
    const { key, altKey, ctrlKey, metaKey, shiftKey } = evenement,
      ici = evenement.target === saisie,
      { decor, sujet, tour } = limites.sens,
      sens = ctrlKey ? sujet : shiftKey && decor ? decor : tour;
    if (altKey || metaKey || (ctrlKey && !(ici && sujet && FLECHES[key]))) return;
    if (key === 'Escape') sortir();
    else if (key === 'Home') recentrer();
    else if (ici && FLECHES[key]) pousser(sens[FLECHES[key][0]], FLECHES[key][1]);
    else if (ici && DISTANCE[key]) pousser('pres', DISTANCE[key]);
    else return;
    evenement.preventDefault();
    evenement.stopPropagation();
  };
  /** Un pas du clavier. Un sens fermé, ou une place que le modèle ne fait pas : rien ne bouge, et la raison se dit. */
  function pousser(sens, vers) {
    const ici = debut('tour'),
      depart = limites.seul ? seule(ici, sens) : ici,
      la = pas(depart, sens, vers, limites),
      non = la[sens] === depart[sens] ? raisons[sens] || limites.bute : limites.refus?.(la);
    if (!non) tient(la, limites.seul ? sens : '');
    lache();
    if (non) refuse(non);
  }

  return {
    element,
    /** Les places qui se font (pose.mjs, `places`). */
    places: () => connues,
    tirerLImage: main.tirerLImage,
    tirerLeBouton: main.tirerLeBouton,
    molette: main.molette,
    viser: () => saisie.focus({ preventScroll: true }),
    get survolee() {
      return Boolean(sur);
    },
    mettre({ limites: neuves, resume, centre, raisons: pourquoi = {} }) {
      if (neuves && neuves !== limites) {
        limites = neuves;
        connues = places(limites);
        points = connues.filter(({ pres }) => !pres).map(autour);
      }
      raisons = pourquoi;
      saisie.setAttribute('aria-label', `La caméra : ${resume}. Flèches pour tourner et monter, plus et moins pour la distance${limites.sens.decor ? ', Maj et flèches pour tourner sur place, Ctrl et flèches pour glisser de côté' : ''}.`);
      cible.setAttribute('aria-label', centre.nom);
      cible.dataset.tip = centre.nom;
      cible.setAttribute('aria-disabled', String(centre.eteint));
    },
    /** `echelle` : sa taille, 1 en vraie grandeur. */
    tailler(echelle, px) {
      Object.assign(toile, { width: Math.round(BOULE.l * echelle * px), height: Math.round(BOULE.h * echelle * px) });
    },
    /** La carte graphique est revenue, ou partie. */
    equiper: neuf => (dessine = dessinateur(neuf)),
    dessiner({ camera, pres, chemin = null, vive }) {
      const ferme = limites.pres[0] === limites.pres[1];
      dessine(toile.getContext('2d'), toile.width / BOULE.l, { camera, pres, bornes: ferme ? null : limites.pres, points, chemin, vive, tenu: tenu || sur });
    },
    fermer() {
      clearTimeout(dire);
      main.fermer();
    },
  };
}
