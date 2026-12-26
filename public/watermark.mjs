/**
 * (0.6.187) Le watermark des vidéos qui sortent d'Axolithe (claude_design/maquettes/watermark-maquette.md) :
 * l'export de la Bobine, « Un seul fichier » comme « Un fichier par prise ». Jamais dans le fichier
 * d'une prise : Axolithe s'en sert pour les suites, les interpolations et la Bobine.
 *
 * Réglé seulement dans Paramètres › Interface (décision du 21/11 : « réglable uniquement dans
 * paramètres › interface », le logo par défaut). Lu et posé par le serveur à chaque export (axolithe-media), lu par
 * la page (parametres/interface.mjs). Les valeurs gardées, « eclipse » et « eclipse-nom », datent de l'ancien logo :
 * elles sont chez les utilisateurs, elles ne changent pas.
 */
export const WATERMARKS = ['aucun', 'eclipse', 'eclipse-nom'];
export const WATERMARK_NAMES = { aucun: 'Aucun', eclipse: 'Le logo', 'eclipse-nom': 'Avec le nom' };
/** Le dessin posé sur chaque image (assets/watermark-….svg). */
export const WATERMARK_IMAGES = { eclipse: 'logo', 'eclipse-nom': 'logo-nom' };
/** Sans choix enregistré : le logo. */
export const WATERMARK_DEFAULT = 'eclipse';

/** Le watermark enregistré, ou celui par défaut quand il n'y en a pas (ou qu'il est illisible). */
export function watermarkSetting(value) {
  return WATERMARKS.includes(value) ? value : WATERMARK_DEFAULT;
}
