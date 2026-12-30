/** Un modèle de chat (routes/lab_chat.rs) : une version par taille et par contexte, chaque partie à son type. */
import { lesParties } from './couches.mjs';

const GO = 2 ** 30,
  DEVINEURS = { mtp: 'MTP', dflash: 'DFLASH' },
  /** Le contexte de départ, quand la prévision n'en dit pas : 128 K, ou le plus long avant lui. */
  DEPART = 2 ** 17;

export function unChat({ file, layers, contexts, grid, forecast, types, known, guess = null, kinds = {} }, memoire) {
  // Le moteur n'a su compter la place d'aucun contexte : rien ne se prévoit.
  if (!grid.length) return null;
  const parContexte = new Map(grid.map(({ context, sizes }) => [context, sizes.map(place)])),
    contexte = forecast?.context ?? (grid.findLast(bloc => bloc.context <= DEPART) ?? grid[0]).context,
    premieres = parContexte.get(contexte),
    type = (place, partie) => types[Number.parseInt(place.types[partie.case], 36)];
  return {
    file,
    chat: true,
    couches: layers?.count ?? 0,
    parties: lesParties(layers),
    contextes: contexts.map(({ tokens, available, why = '', guess: devine = 0 }) => ({ tokens, permis: available, pourquoi: why, devine })),
    devineur: guess && { nom: DEVINEURS[guess.kind], mis: guess.on },
    carte: forecast?.go ?? Math.ceil((memoire ?? 0) / GO),
    depart: { contexte, taille: (premieres.find(une => une.go === forecast?.go) ?? premieres.find(une => une.tient) ?? premieres.at(-1)).go },
    connues: known?.versions ?? [],
    sortes: kinds,
    tailles: voulu => parContexte.get(voulu) ?? [],
    bits: (place, partie) => type(place, partie).bits,
    pese: (place, partie) => partie.nombre * type(place, partie).weighs,
    // (Il tient en entier, ou pas du tout.)
    surLaCarte: () => true,
    /** Les parties écrites que dit le serveur, par leur couche et leur nom. */
    ecrites: ({ parts = [] }) => {
      const faites = new Set(parts.map(une => `${une.layer} ${une.part}`));
      return partie => faites.has(`${partie.couche - 1} ${partie.nom}`);
    },
  };
}
const place = une => ({
  go: une.go,
  tient: une.fits,
  entier: une.already,
  octets: une.bytes,
  porte: une.card,
  table: une.table,
  hauteur: une.fits ? une.height : null,
  faite: une.fits ? une.made : null,
  juste: une.safe ?? null,
  appris: une.learnt ?? 0,
  vive: false,
  qualite: null,
  rang: une.rank ?? null,
  vaut: une.equals ?? '',
  nom: une.name ?? '',
  dit: une.said ?? '',
  secondes: une.seconds ?? null,
  manque: une.short ?? 0,
  types: une.types,
});
