/**
 * Les scènes d'une page, à tour de rôle : une seule bouge à la fois, celle sous la souris d'abord. Aux autres, leur image fixe. Seule
 * sous la souris, une scène joue tous ses gestes l'un après l'autre ; à son tour, le premier. D'un geste à l'autre, les carrés
 * de l'un prennent la place de l'autre. vif.mjs dit l'heure et peint ; ici, ni toile ni minuterie.
 *
 *   creer({ gestes, son, pas, muette, dire })   `gestes` : ses scènes, la première la montre au repos ; `muette` : elle ne joue
 *                                               jamais ; `dire(rang)` : le geste joué, -1 au repos
 *   avancer(tour, scenes, dt, immobile)         `immobile` : « moins d'animations », ou une création en cours
 *   attente(tour, scenes, immobile)             dans combien de secondes l'image change ; Infinity : rien ne bouge
 */
const FONDU = 0.42,
  DEBUT = 0.7,
  ENTRE = 0.9,
  APRES_LA_SOURIS = 1.2,
  // Quinze images par seconde : des carrés n'en demandent pas plus.
  PAS = 1 / 15;

export function creerTour() {
  return { joue: null, attend: DEBUT, passe: 0, suivante: 0 };
}

export function creer({ gestes, son = false, pas = 20, muette = false, dire = () => {} }) {
  return {
    gestes,
    son,
    pas,
    muette,
    dire,
    part: 1,
    rang: 0,
    t: gestes[0].fixe,
    avant: null,
    tous: false,
    survol: false,
    change: true,
  };
}

/** Un autre geste, ou un autre instant : ce qui était montré s'efface carré par carré. */
function passer(scene, rang, t) {
  scene.avant = { scene: scene.gestes[scene.rang], t: scene.t, k: 0 };
  scene.rang = rang;
  scene.t = t;
}
function commencer(tour, scene) {
  if (tour.joue) finir(tour);
  tour.joue = scene;
  scene.tous = scene.survol;
  passer(scene, 0, 0);
  scene.dire(0);
}
function finir(tour) {
  const scene = tour.joue;
  tour.joue = null;
  tour.attend = scene.tous ? APRES_LA_SOURIS : ENTRE;
  passer(scene, 0, scene.gestes[0].fixe);
  scene.dire(-1);
}

export function avancer(tour, scenes, dt, immobile) {
  if (immobile) {
    if (tour.joue) finir(tour);
    for (const scene of scenes) if (scene.avant) [scene.avant, scene.change] = [null, true];
    return;
  }
  tour.passe += dt;
  if (tour.passe < PAS * 0.9) return;
  const passe = tour.passe;
  tour.passe = 0;
  // Partie de l'écran en jouant : au suivant.
  if (tour.joue && !scenes.includes(tour.joue)) finir(tour);
  const sous = scenes.find(scene => scene.survol && !scene.muette);
  if (sous && !(tour.joue === sous && sous.tous)) commencer(tour, sous);
  else if (!sous && tour.joue?.tous) finir(tour);
  const scene = tour.joue;
  if (scene) {
    scene.t += passe;
    scene.change = true;
    if (scene.t >= scene.gestes[scene.rang].duree) {
      const suite = (scene.rang + 1) % scene.gestes.length;
      if (!scene.tous) finir(tour);
      else {
        scene.t = scene.gestes[scene.rang].duree - 0.01;
        passer(scene, suite, 0);
        scene.dire(suite);
      }
    }
  } else if ((tour.attend -= passe) <= 0) {
    const pretes = scenes.filter(une => !une.muette);
    if (pretes.length) commencer(tour, pretes[tour.suivante++ % pretes.length]);
  }
  for (const une of scenes)
    if (une.avant) {
      une.avant.k += passe / FONDU;
      if (une.avant.k >= 1) une.avant = null;
      une.change = true;
    }
}

export function attente(tour, scenes, immobile) {
  if (immobile) return scenes.some(scene => scene.change || scene.avant) ? 0 : Infinity;
  if (tour.joue || scenes.some(scene => scene.avant || scene.survol)) return PAS;
  return scenes.some(scene => !scene.muette) ? Math.max(PAS, tour.attend) : Infinity;
}
