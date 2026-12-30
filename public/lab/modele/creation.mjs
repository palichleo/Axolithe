/** Un modèle d'image, de vidéo, de son ou de 3D (routes/lab.rs) : une seule version, en 8 bits, qui peut attendre en partie en mémoire vive. */
import { lesParties } from './couches.mjs';

const GO = 2 ** 30,
  /** La hauteur de chaque note sur la courbe, de 0 à 3 ; l'original, tout en haut, vaut 1. */
  HAUTEURS = [0, 0.45, 0.75, 0.91];

export function uneCreation({ file, layers, forecast }) {
  if (!forecast) return null;
  const { bytes, seconds, disk, card, sizes } = forecast,
    parties = lesParties(layers),
    places = sizes.map(une => ({
      go: une.go,
      // (Rien de dit : Axolithe ne sait pas le faire tourner, ou sa famille ne dit pas ce qu'elle prend. Il se réduit quand même.)
      tient: une.fits !== false,
      entier: une.already,
      octets: bytes,
      porte: bytes,
      table: 0,
      hauteur: une.fits === false ? null : une.already ? 1 : HAUTEURS[une.quality],
      faite: une.fits === false ? null : une.made,
      juste: null,
      /** Une part attend en mémoire vive, et passe sur la carte à son tour. */
      vive: une.ram > 0,
      apprend: false,
      ignore: '',
      inutile: false,
      qualite: une.quality,
      rang: null,
      vaut: '',
      nom: '',
      dit: '',
      secondes: seconds ?? null,
      manque: disk && !disk.enough ? disk.needed - disk.free : 0,
      gardees: new Set(layers?.order.slice(0, une.layers ?? layers.count)),
    })),
    carte = Math.round((card ?? 0) / GO),
    [premiere, derniere] = [places[0].go, places.at(-1).go];
  return {
    file,
    chat: false,
    couches: layers?.count ?? 0,
    parties,
    contextes: [],
    devineur: null,
    cartes: carte ? [{ go: carte, mot: 'votre carte' }] : [],
    garde: 0,
    depart: { contexte: 0, taille: carte ? Math.min(derniere, Math.max(premiere, carte)) : (places.find(une => une.tient) ?? places.at(-1)).go },
    connues: [],
    sortes: {},
    tailles: () => places,
    bits: (_, partie) => layers.parts[partie.rang].bits,
    pese: (_, partie) => (partie.nombre * layers.parts[partie.rang].bits) / 8,
    surLaCarte: (place, partie) => place.gardees.has(partie.couche - 1),
    /** Ses couches s'écrivent dans l'ordre du fichier : une couche est faite quand la fin de la sienne est écrite. */
    ecrites:
      ({ written }) =>
      partie =>
        layers.written[partie.couche - 1] <= written,
  };
}
