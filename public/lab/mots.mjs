/** Les nombres et leurs unités, tels que le Lab les dit. Une unité ne quitte jamais son nombre. */
const GO = 2 ** 30,
  MO = 2 ** 20;
export const INSECABLE = '\u00a0';
export const nombre = (valeur, decimales = 1) => valeur.toLocaleString('fr-FR', { maximumFractionDigits: decimales });
export const avec = (valeur, unite) => (typeof valeur === 'number' ? nombre(valeur) : valeur) + INSECABLE + unite;

/** « 8,2 Go », d'un poids en octets. */
export const enGo = octets => avec(octets / GO, 'Go');
/** Le même, toujours avec une décimale : dans une colonne, les virgules s'alignent. */
export const goExact = octets => avec((octets / GO).toLocaleString('fr-FR', { minimumFractionDigits: 1, maximumFractionDigits: 1 }), 'Go');
export const enMo = octets => nombre(octets / MO, 0);

export const duree = secondes => (secondes < 60 ? avec(Math.max(5, 5 * Math.ceil(secondes / 5)), 's') : avec(Math.ceil(secondes / 60), 'min'));
/** « 128 K », « 1 M ». */
export const contexteDit = tokens => (tokens < MO ? avec(tokens / 1024, 'K') : avec(tokens / MO, 'M'));
/** Une part faite, de 0 à 1. (Le serveur dit des millièmes : comptés comme tels, 57 % ne devient pas 56. Jamais 100 avant la fin.) */
export const pourcent = part => avec(Math.min(99, Math.floor(Math.round(1000 * part) / 10)), '%');
/** De combien une version s'est rapprochée de son original, une part de 0 à 1 : « 7 % ». */
export const gagnee = part => avec(Math.round(100 * part), '%');
/** « environ… », au milieu d'une phrase. */
export const minuscule = phrase => phrase.charAt(0).toLowerCase() + phrase.slice(1);
