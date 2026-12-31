/** Des points en fichiers : PNG, et ICO (les PNG de chaque taille, l'un après l'autre). */
import { crc32, deflateSync, inflateSync } from 'node:zlib';

/** `opaque` : sans transparence, comme iOS la veut. */
export function png(points, large, haut = large, { opaque = false } = {}) {
  const n = opaque ? 3 : 4,
    lignes = Buffer.alloc(haut * (1 + n * large));
  for (let y = 0; y < haut; y++) for (let x = 0; x < large; x++) for (let z = 0; z < n; z++) lignes[y * (1 + n * large) + 1 + n * x + z] = points[4 * (y * large + x) + z];
  const morceau = (nom, donnees) => {
      const corps = Buffer.concat([Buffer.from(nom, 'latin1'), donnees]),
        autour = Buffer.alloc(8);
      autour.writeUInt32BE(donnees.length, 0);
      autour.writeUInt32BE(crc32(corps), 4);
      return Buffer.concat([autour.subarray(0, 4), corps, autour.subarray(4)]);
    },
    tete = Buffer.alloc(13);
  tete.writeUInt32BE(large, 0);
  tete.writeUInt32BE(haut, 4);
  tete[8] = 8;
  tete[9] = opaque ? 2 : 6;
  return Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), morceau('IHDR', tete), morceau('IDAT', deflateSync(lignes, { level: 9 })), morceau('IEND', Buffer.alloc(0))]);
}

/** Les octets d'un de nos PNG, avant compression : ce qui se compare, quelle que soit la version de la compression. */
export function lire(fichier) {
  let ou = 8;
  const morceaux = {};
  while (ou < fichier.length) {
    const long = fichier.readUInt32BE(ou);
    morceaux[fichier.toString('latin1', ou + 4, ou + 8)] = fichier.subarray(ou + 8, ou + 8 + long);
    ou += 12 + long;
  }
  return Buffer.concat([morceaux.IHDR, inflateSync(morceaux.IDAT)]);
}

/** `images` : [[taille, png], …]. */
export function ico(images) {
  const table = Buffer.alloc(6 + 16 * images.length);
  table.writeUInt16LE(1, 2);
  table.writeUInt16LE(images.length, 4);
  let ou = table.length;
  images.forEach(([px, { length }], i) => {
    const la = 6 + 16 * i;
    table[la] = table[la + 1] = px % 256;
    table.writeUInt16LE(1, la + 4);
    table.writeUInt16LE(32, la + 6);
    table.writeUInt32LE(length, la + 8);
    table.writeUInt32LE(ou, la + 12);
    ou += length;
  });
  return Buffer.concat([table, ...images.map(([, image]) => image)]);
}
/** Les images d'un ICO. */
export const imagesDe = fichier =>
  Array.from({ length: fichier.readUInt16LE(4) }, (_, i) => {
    const [long, ou] = [fichier.readUInt32LE(14 + 16 * i), fichier.readUInt32LE(18 + 16 * i)];
    return fichier.subarray(ou, ou + long);
  });
