/**
 * Ce qu'une toile d'attente montre d'une image à la suivante : l'avancée qui rejoint son but en douceur, l'aperçu neuf qui se
 * fond dans l'ancien, la fin. Le dessin des carrés est dans attente.mjs ; vif.mjs pose la toile et la fait vivre
 * (`vif('attente')`, `animer`) : 30 images par seconde, rien d'une toile cachée, rien à la carte graphique d'une création.
 *
 *   'avance'   `fraction`, de 0 à 1 ; `graine`
 *   'depart'   `image` : celle dont une vidéo part, dans les carrés dès le premier pourcentage
 *   'apercu'   `image` : un aperçu neuf
 *   'finit'    `image` : la finie (sans elle, tout s'efface sur place) ; `fini()` quand la fin est jouée
 *   'rate'     ratée ou arrêtée : tout s'efface sur place ; `fini()`
 */
import { peindre } from './attente.mjs';

/** En secondes : l'avancée rejoint son but ; elle arrive au bout avant la fin ; un aperçu se fond ; la fin, avec ou sans image. */
const ADOUCI = 0.22,
  AMENEE = 0.2,
  FONDU = 0.35,
  FIN = 0.8,
  RATE = 0.4,
  // À cette distance, l'avancée est arrivée.
  PRES = 0.001;
/** En dessous, en pixels de la page : une petite place (carrés plus fins, pourcentage dans le coin). */
const ETROIT = 150,
  BAS = 90;

const borne = v => Math.min(1, Math.max(0, v));
const mesures = image => [image.naturalWidth || image.width, image.naturalHeight || image.height];
/** L'image couvre la toile, centrée. */
function couvrir(contexte, image, large, haut) {
  const [l, h] = mesures(image),
    k = Math.max(large / l, haut / h);
  contexte.drawImage(image, (large - l * k) / 2, (haut - h * k) / 2, l * k, h * k);
}

/** `toile()` : une petite toile hors de la page ; `ajuster(petit)` : la place est petite, ou ne l'est plus. */
export function creer({ toile, graine = 1, ajuster = () => {} }) {
  return { toile, graine, ajuster, petit: null, but: null, ici: null, depart: null, apercu: null, avant: null, mele: null, vue: false, fin: null, change: true };
}

/** Ce qui est dans les fenêtres : l'aperçu, fondu dans ce qui le précédait, ou l'image de départ. */
function montre({ apercu, depart, avant, mele }) {
  if (!apercu) return depart;
  if (apercu.t >= 1) return apercu.image;
  const d = mele.getContext('2d');
  d.globalAlpha = 1;
  d.drawImage(avant, 0, 0);
  d.globalAlpha = apercu.t;
  d.drawImage(apercu.image, 0, 0, mele.width, mele.height);
  return mele;
}
/** Un aperçu neuf : ce qui était montré passe dessous, et il monte par-dessus. Le premier vient d'un coup. */
function fondre(carres, image) {
  const vieux = montre(carres);
  if (!vieux) return void (carres.apercu = { image, t: 1 });
  const [large, haut] = mesures(image),
    avant = (carres.avant ??= carres.toile()),
    mele = (carres.mele ??= carres.toile());
  // (`vieux` est peut-être `mele` : recopié avant que `mele` ne change de taille, ce qui l'efface.)
  [avant.width, avant.height] = [large, haut];
  couvrir(avant.getContext('2d'), vieux, large, haut);
  [mele.width, mele.height] = [large, haut];
  carres.apercu = { image, t: 0 };
}

export function dire(carres, quoi, { fraction, graine, image, fini } = {}) {
  carres.change = true;
  if (graine) carres.graine = graine;
  // Une fin commencée va au bout, sauf arrêtée.
  if (carres.fin && quoi !== 'rate') return;
  if (quoi === 'avance') {
    if (!Number.isFinite(fraction)) return;
    carres.but = borne(fraction);
    carres.ici ??= 0;
  } else if (quoi === 'depart') carres.depart = image;
  else if (quoi === 'apercu') fondre(carres, image);
  else if (quoi === 'finit') carres.fin = { image: image ?? null, duree: image ? FIN : RATE, de: carres.ici ?? 0, amene: 0, joue: 0, fini };
  // (Arrêtée avant d'avoir avancé : la préparation s'efface telle qu'elle est, sans la grille d'une avancée.)
  else if (quoi === 'rate') carres.fin = { image: null, duree: RATE, de: carres.ici, amene: 1, joue: 0, fini };
}

/** `dt` secondes passent. Rend vrai quand la toile est à redessiner : toujours, sauf « moins d'animations » sans rien de neuf. */
export function avancer(carres, dt, calme) {
  const { apercu, fin, change } = carres;
  carres.change = false;
  if (carres.ici !== null && !fin) {
    const reste = carres.but - carres.ici;
    carres.ici = calme || Math.abs(reste) < PRES ? carres.but : carres.ici + reste * (1 - Math.exp(-dt / ADOUCI));
  }
  if (apercu && apercu.t < 1) apercu.t = calme ? 1 : Math.min(1, apercu.t + dt / FONDU);
  if (fin) {
    if (calme) [fin.amene, fin.joue] = [1, fin.duree];
    else if (fin.amene < 1) fin.amene = Math.min(1, fin.amene + dt / AMENEE);
    else fin.joue = Math.min(fin.duree, fin.joue + dt);
  }
  return change || !calme;
}

/** La toile n'a plus rien à montrer d'elle-même : « moins d'animations », ou la fin jouée. */
export const auRepos = (carres, calme) => !carres.change && (calme || Boolean(carres.fin?.dite));

/** `largeur`, `hauteur` : la place, en pixels de la page ; `temps` : en secondes, la même horloge pour toutes les toiles. */
export function tracer(carres, contexte, largeur, hauteur, temps, calme) {
  const petit = largeur < ETROIT || hauteur < BAS;
  if (petit !== carres.petit) carres.ajuster((carres.petit = petit));
  const { fin, graine } = carres,
    commun = { largeur, hauteur, temps, graine, petit: largeur < ETROIT, calme };
  // (`vierge` sans image casse attente.mjs, qui la peindrait.)
  if (fin && fin.amene >= 1 && fin.de !== null)
    peindre(contexte, { ...commun, etat: 'finit', avancee: fin.joue / fin.duree, image: fin.image, vierge: Boolean(fin.image) && !carres.vue });
  else {
    const avancee = !fin ? carres.ici : fin.de === null ? null : fin.de + (1 - fin.de) * fin.amene,
      image = avancee === null ? null : montre(carres);
    if (image && avancee > 0) carres.vue = true;
    peindre(contexte, { ...commun, etat: avancee === null ? 'prepare' : 'avance', avancee, image });
    if (fin?.de === null) {
      contexte.globalCompositeOperation = 'destination-in';
      contexte.fillStyle = `rgba(0,0,0,${1 - fin.joue / fin.duree})`;
      contexte.fillRect(0, 0, contexte.canvas.width, contexte.canvas.height);
      contexte.globalCompositeOperation = 'source-over';
    }
  }
  if (fin && !fin.dite && fin.joue >= fin.duree) {
    fin.dite = true;
    fin.fini?.();
  }
}
