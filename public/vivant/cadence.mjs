/**
 * Le pas de tout ce qui bouge sans fin : 30 créneaux par seconde sur l'horloge de la page (performance.now, celle des
 * images et des animations). Chaque changement fait redessiner la fenêtre : au même créneau, une seule fois pour tous ;
 * chacun à son heure, une fois chacun, sur la carte graphique qui fait tourner les modèles.
 *
 * Une animation sans fin d'une feuille de style est donc en `steps()`, chacun de ses pas sur un créneau, et calée ici
 * (`calerLesAnimations`) ; ce qui se dessine par un script dort jusqu'à son créneau (vif.mjs, essence.mjs).
 */
export const PAS = 1000 / 30;

/** Le créneau commencé à `heure`. (À un dixième de milliseconde du sien, elle y est : les calculs à virgule.) */
export const creneau = heure => Math.floor((heure + 0.1) / PAS);

/** L'heure qu'il est, sur l'horloge des images ; dans une page qui n'en a pas (les essais), celle de l'image. */
export const maintenant = (vue, heure) => (vue.document.timeline ? vue.performance.now() : heure);

/**
 * Dans combien de millisecondes se réveiller pour le créneau `numero`. `avance` : un rien avant lui, pour être là à sa
 * première image.
 */
export const attenteDe = (numero, maintenant, avance = 1) => Math.max(0, numero * PAS - avance - maintenant);

/** Décale une animation sans fin de moins d'un créneau : ses changements tombent alors sur les créneaux. */
export function caler(animation) {
  const temps = animation.effect?.getTiming();
  if (temps?.iterations !== Infinity || animation.startTime === null) return;
  const reste = (((animation.startTime + temps.delay) % PAS) + PAS) % PAS;
  if (Math.min(reste, PAS - reste) > 0.1) animation.effect.updateTiming({ delay: temps.delay - reste });
}

/** Cale celles de la page, et chacune de celles qui commencent ensuite. */
export function calerLesAnimations(page = document) {
  const commence = geste => geste.target.getAnimations({ subtree: Boolean(geste.pseudoElement) }).forEach(caler);
  page.addEventListener('animationstart', commence, true);
  page.getAnimations().forEach(caler);
}
