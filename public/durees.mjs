/**
 * Comment une durée s'écrit, partout sur la page : « 1,4 s », « 6 s », « 1 min 26 », « 2 min », « 1 h 05 ». Les centièmes
 * (« 06.04 ») ne restent qu'où l'on coupe à l'image près : la bobine (montage-model.mjs `mono`) et le lecteur
 * (take-player.mjs `figures`). Une durée proposée par le serveur s'écrit pareil (axolithe-create/src/choix/durees.rs).
 */
const deux = nombre => String(nombre).padStart(2, '0');

/** `secondes` : sous la minute au dixième, au-delà à la seconde. Inconnue : « 0 s » ; négative (un plan mal demandé) : « -3 s ». */
export function dureeDite(secondes) {
  if (secondes < 0) return '-' + dureeDite(-secondes);
  const dixiemes = Math.round((Number(secondes) || 0) * 10);
  if (dixiemes < 600) return `${String(dixiemes / 10).replace('.', ',')} s`;
  // (Arrondie avant d'être coupée en minutes : 119,6 s dit « 2 min », jamais « 1 min 60 ».)
  const total = Math.round(dixiemes / 10),
    heures = Math.floor(total / 3600),
    minutes = Math.floor(total / 60) % 60,
    reste = total % 60;
  if (heures) return minutes ? `${heures} h ${deux(minutes)}` : `${heures} h`;
  return reste ? `${minutes} min ${deux(reste)}` : `${minutes} min`;
}

/** Le temps que prendra un travail, à grands pas : « 45 s », « 3 min 40 », « 11 min ». */
export function workSaid(seconds) {
  if (seconds < 57.5) return Math.max(5, Math.round(seconds / 5) * 5) + ' s';
  if (seconds < 295) {
    const rounded = Math.round(seconds / 10) * 10;
    return Math.floor(rounded / 60) + ' min' + (rounded % 60 ? ' ' + String(rounded % 60).padStart(2, '0') : '');
  }
  return Math.round(seconds / 60) + ' min';
}

/**
 * Ce qui se dit à côté de « Créer » : « environ 4 min », pour `fois` créations de `secondes` chacune (`expected` du
 * serveur) ; '' quand il ne le sait pas, jamais un nombre inventé.
 */
export const tempsDeCreation = (secondes, fois = 1) => (typeof secondes === 'number' && secondes >= 0 ? 'environ ' + workSaid(secondes * fois) : '');
/** Celui d'une demande d'Axolithe, pour tout ce que « Créer » lance : d'une série, les prises qui restent. */
export const tempsDeLaDemande = ({ expected, series }) => tempsDeCreation(expected, (series?.total ?? 1) - (series?.index ?? 1) + 1);
