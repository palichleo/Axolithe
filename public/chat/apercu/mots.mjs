/** Les mots d'une maquette à l'écran : son nom, pourquoi elle est arrêtée, pourquoi elle n'a pas pu être montrée. */
import { icone, noeud } from '../../composants/noeud.mjs';

/** « Maquette · accueil.html · v2 », sous son image : seul le nom du fichier se coupe. */
export const ligneDite = (nom, version) => [
  noeud('span', { texte: 'Maquette · ' }),
  noeud('span', { classe: 'maquette-fichier coupe', texte: nom }),
  ...(version ? [noeud('span', { texte: ` · v${version}` })] : []),
];
/** « Maquette accueil.html v2 », pour l'étiquette de la vue des prises : seul le nom du fichier se coupe, jamais « Maquette » ni sa version. */
export const etiquette = (nom, version) => [
  icone('plein', 'petite'),
  noeud('span', { texte: 'Maquette' }),
  noeud('span', { classe: 'maquette-fichier coupe', texte: nom }),
  ...(version ? [noeud('span', { classe: 'maquette-version', texte: `v${version}` })] : []),
];
/** La même, à voix haute. */
export const nomDit = (nom, version) => `${nom}, version ${version}`;

/** Ce que `ouvrirUneMaquette` dit d'une maquette qu'elle a fermée (cadre.mjs), comme le serveur le dit d'une étape. */
export const ARRETS = {
  boucle: 'Arrêtée : son script tournait sans fin.',
  partie: 'Arrêtée : elle a voulu ouvrir une autre page.',
  figees: 'Une maquette tourne sans fin et bloque les autres. Fermez Axolithe, puis rouvrez-le.',
};
export const SANS_IMAGE = 'Son image n’a pas pu se faire.';

/** Les erreurs de l'outil sont écrites pour le modèle, en anglais (`axolithe_outils::apercu`, `lire`) : les voici pour vous. */
const ERREURS = [
  [/^File not found: /, nom => `${nom} est introuvable.`],
  [/^(?:preview shows \.html files only|Cannot read binary file): /, nom => `${nom} n’est pas une page HTML.`],
  [/^File is too large/, nom => `${nom} est trop lourd, 10 Mo au plus.`],
  [/^File is empty: /, nom => `${nom} est vide.`],
  [/^Path is a directory/, nom => `${nom} est un dossier.`],
  [/^Unable to read /, nom => `${nom} n’a pas pu être lu.`],
  [/^size must look like /, () => 'la taille d’écran demandée n’est pas possible.'],
  // (Sa raison est déjà en français : c'est celle du serveur.)
  [/^Unable to keep the preview: ([^]+)$/, (nom, raison) => `${nom} n’a pas pu être gardé. ${raison}`],
];
/** Pourquoi une maquette n'est pas là, en une ligne. */
export function erreurDite({ nom = '', erreur = '' } = {}, issue = '') {
  if (issue === 'refuse' || /^the user did not allow /.test(erreur)) return 'Maquette refusée.';
  for (const [forme, dire] of ERREURS) {
    const lue = forme.exec(erreur);
    if (lue) return `Maquette pas montrée : ${dire(nom || 'le fichier', ...lue.slice(1))}`;
  }
  return `Maquette pas montrée${nom ? ` : ${nom}` : ''}.`;
}

/** La retouche à la main (prises/maquette-retouche.mjs) : son bouton, sa phrase, sa barre, et pourquoi le bouton est grisé. */
export const RETOUCHE = {
  mot: 'Retoucher',
  dite: 'Cliquez sur un texte pour le changer, ou sur un bloc pour sa couleur.',
  faite: 'Vous l’avez retouchée.',
  pasActuelle: 'Revenez d’abord à cette version.',
  ecrit: 'Axolithe écrit : attendez qu’il ait fini.',
  arretee: 'Elle est arrêtée.',
  annuler: 'Annuler',
  rien: 'Rien à annuler.',
  texte: 'Texte',
  fond: 'Fond',
};
/** Pourquoi une pastille de couleur est grisée (le mot que la maquette en dit, retouche/couleurs.js). */
export const COULEUR_IMPOSSIBLE = {
  degrade: 'C’est un dégradé : demandez-le à Axolithe.',
  image: 'C’est une image : demandez-le à Axolithe.',
  script: 'C’est écrit par un script : demandez à Axolithe.',
};

/** Les notes posées sur une maquette (prises/maquette-notes.mjs) : leur champ, leur saisie, leur bulle. */
export const NOTES = {
  mot: 'Note',
  question: 'Que faut-il changer ici ?',
  effacer: 'Effacer',
  partie: 'Envoyée',
  retirer: 'Retirer les notes du message',
  impossible: 'Cet endroit ne se note pas : demandez-le à Axolithe.',
  combien: (n, nom) => `${n} ${n > 1 ? 'notes' : 'note'} sur ${nom}`,
  nombre: n => `${n} ${n > 1 ? 'notes' : 'note'}`,
  dite: ({ balise, texte, mots }) => `${balise}${texte ? ` « ${texte} »` : ''} : ${mots}`,
};
