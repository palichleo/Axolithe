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
