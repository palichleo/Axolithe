/**
 * Ce que le moteur fera d'une prise agrandie ou interpolée, calculé comme lui. `regles` : ce que le serveur dit du modèle
 * (`finish` : key, choices, standard ou factor ; maxSide, even, passes, maxPixels). `de` : la taille de la prise, ou null.
 */
import { roundHalfEven } from '../../valeurs.mjs';

/** Une passe : tenue par le plus grand côté que le modèle fait, chaque côté arrondi comme le moteur (Python, au pair). */
function unePasse({ maxSide, even }, { width, height }, facteur) {
  const large = width * facteur,
    haut = height * facteur,
    plusGrand = Math.max(large, haut);
  if (!(maxSide && plusGrand > maxSide)) return { width: Math.round(large), height: Math.round(haut) };
  const part = maxSide / plusGrand,
    cote = long => (even ? Math.max(2, roundHalfEven((long * part) / 2) * 2) : Math.max(16, roundHalfEven(long * part)));
  return { width: cote(large), height: cote(haut) };
}
/** La taille que ce facteur donne ; chaque passe (`passes`) agrandit encore, sauf si elle n'y gagne rien. */
export function tailleFinie(regles, de, facteur) {
  if (!de || !facteur) return null;
  let taille = de;
  for (let passe = 0; passe < (regles.passes ?? 1); passe++) {
    const suite = unePasse(regles, taille, facteur);
    if (passe && facteur > 1 && Math.max(suite.width, suite.height) <= Math.max(taille.width, taille.height)) break;
    taille = suite;
  }
  return taille;
}
/** Pourquoi la carte de cet ordinateur ne le peut pas : plus de points que sa mémoire n'en tient ; '' quand elle le peut. */
export function refusDeLaCarte(regles, de, facteur) {
  const faite = Number.isFinite(regles.maxPixels) ? tailleFinie(regles, de, facteur) : null;
  if (!faite || faite.width * faite.height <= regles.maxPixels) return '';
  return `× ${facteur} donnerait ${faite.width} × ${faite.height} : c’est trop pour la mémoire de la carte graphique de cet ordinateur.`;
}
/** Le facteur : celui du modèle, réglé dans Paramètres › Création ; un plus petit quand la carte ne tient pas celui-là. */
export function facteurDe(regles, de) {
  if (!regles.key) return regles.factor ?? null;
  const tient = facteur => !refusDeLaCarte(regles, de, facteur);
  return tient(regles.standard) ? regles.standard : (regles.choices.find(tient) ?? regles.standard);
}
