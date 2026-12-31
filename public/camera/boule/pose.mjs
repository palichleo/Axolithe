/**
 * Où la caméra se pose, d'après la main : une pose a un nombre par sens (geste.mjs, `FACE`). Rien ici ne dessine ni ne sait quel
 * modèle répond : les limites et les places viennent de qui emploie la boule (geste.mjs, `limites`).
 */
const TOUR = 360;
const borne = (v, [a, b]) => Math.min(b, Math.max(a, v));
/** Le même côté, sans les tours faits en trop : de -180 à 180. */
export const sansTour = az => ((((az + TOUR / 2) % TOUR) + TOUR) % TOUR) - TOUR / 2;

/** L'aimant : la main avance d'un pas égal, la caméra traîne près de chaque place connue et file entre deux. */
export function aimanter(v, places) {
  if (places.length < 2) return places[0];
  const i = Math.max(0, places.findLastIndex((place, k) => k < places.length - 1 && v >= place)),
    [a, b] = [places[i], places[i + 1]],
    f = borne((v - a) / (b - a), [0, 1]);
  return a + (b - a) * (f < 0.5 ? 2 * f * f : 1 - 2 * (1 - f) ** 2);
}
/** Les côtés qui entourent celui-ci quand on fait le tour : les places d'un tour, reprises au suivant. */
function coteAlentour(az, cotes) {
  const base = az - sansTour(az);
  return [...cotes.map(c => c - TOUR), ...cotes, ...cotes.map(c => c + TOUR)].map(c => c + base);
}
/** Ce que la main demande, tenu dans ses limites ; un sens sans limite reste tel quel. */
export const borner = (brute, limites) => Object.fromEntries(Object.entries(brute).map(([sens, v]) => [sens, limites[sens] ? borne(v, limites[sens]) : v]));
/** Ce sens seul : les autres reviennent à zéro. */
export const seule = (pose, garde) => Object.fromEntries(Object.entries(pose).map(([sens, v]) => [sens, sens === garde ? v : 0]));
// L'écart de la main sur le côté, pour qui tire droit : en dessous de cette part de son chemin, il ne compte pas.
const TRAVERS = 0.35;
/** Tirée à peu près droit depuis `base`, elle va droit ; en biais, elle fait les deux mouvements. `sens` : les deux qu'elle tire. */
export function redresser(brute, base, sens) {
  const d = sens.map(n => brute[n] - base[n]),
    petit = Math.abs(d[0]) >= Math.abs(d[1]) ? 1 : 0;
  d[petit] = (Math.sign(d[petit]) * Math.max(0, Math.abs(d[petit]) - TRAVERS * Math.abs(d[1 - petit]))) / (1 - TRAVERS);
  return { ...brute, ...Object.fromEntries(sens.map((n, i) => [n, base[n] + d[i]])) };
}
/** La pose tenue : celle de la main, attirée par les places connues quand il y en a. */
export function tenue(brute, limites) {
  if (!limites.cotes) return { ...brute };
  const { az, cotes, hauteurs, plans } = limites;
  return { ...brute, az: aimanter(brute.az, az ? cotes : coteAlentour(brute.az, cotes)), el: aimanter(brute.el, hauteurs), pres: aimanter(brute.pres, plans) };
}

/** Toutes les places qui se font, une fois pour ces limites : `[{ az, el, pres }]`. */
export function places({ cotes, hauteurs, plans, refus }) {
  if (!cotes) return [];
  return cotes.flatMap(az => hauteurs.flatMap(el => plans.map(pres => ({ az, el, pres })))).filter(place => !refus(place));
}
// Changer de plan vaut à peu près un demi-tour de côté : la caméra lâchée garde son plan, et cherche l'angle.
const PLAN = 90;
/** La place qui se fait la plus proche de cette pose, sur le même tour ; la pose elle-même quand rien n'est imposé. */
export function rejoindre(pose, liste) {
  if (!liste.length) return pose;
  const loin = place => Math.hypot(sansTour(pose.az - place.az), pose.el - place.el, (pose.pres - place.pres) * PLAN),
    place = liste.reduce((a, b) => (loin(b) < loin(a) ? b : a));
  return { ...pose, ...place, az: pose.az - sansTour(pose.az - place.az) };
}
// Un pas du clavier quand la caméra va où elle veut.
const PAS = { az: 10, el: 8, pres: 0.2, px: 10, py: 8, sx: 10, sy: 8 };
/** Un pas du clavier dans ce sens (`vers` : 1 ou -1) : la place suivante, ou un petit pas. */
export function pas(pose, sens, vers, limites) {
  const liste = { az: limites.cotes, el: limites.hauteurs, pres: limites.plans }[sens];
  if (!liste) return borner({ ...pose, [sens]: pose[sens] + vers * PAS[sens] }, limites);
  const rangs = sens === 'az' && !limites.az ? coteAlentour(pose.az, liste) : liste,
    suivants = rangs.filter(v => (v - pose[sens]) * vers > 0.01);
  return { ...pose, [sens]: suivants.length ? (vers > 0 ? Math.min(...suivants) : Math.max(...suivants)) : pose[sens] };
}
