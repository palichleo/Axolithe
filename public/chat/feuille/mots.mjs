/** Les mots d'une feuille de calcul, dans le fil et ouverte. Tout va bien : elle ne dit rien de plus. */
import { noeud } from '../../composants/noeud.mjs';

/** « Feuille · Poutre sur deux appuis · v2 », sous sa carte : seul le titre se coupe. */
export const ligneDite = (titre, version, suite = null) => [
  noeud('span', { texte: 'Feuille · ' }),
  noeud('span', { classe: 'coupe', texte: titre }),
  noeud('span', { texte: ` · v${version}${suite ? `, puis v${suite.version} par vous` : ''}` }),
];
export const nomDit = (titre, version) => `${titre}, version ${version}`;

/** « sous la limite de 20 mm ». */
export function limiteDite({ borne, part }) {
  const place = part > 1 ? 'au-dessus de' : part === 1 ? 'juste à' : 'sous';
  return `${place} la limite de ${avecUnite(borne)}`;
}
/** « 14,4 mm », sans se couper ; un degré se colle à son nombre. */
export const avecUnite = ({ texte, unite }) => texte + (unite && !/^[°′″]/.test(unite) ? '\u00a0' : '') + unite;

const entre = (min, max) => (min === null ? `${max} au plus.` : max === null ? (min === '0' ? 'Pas sous 0.' : `${min} au moins.`) : `De ${min} à ${max}.`);
/** Pourquoi une valeur est impossible (`axolithe_outils::feuille::vue::raison`). */
export function raisonDite({ genre, min = null, max = null, nombre = '', libelle = '' }) {
  const DITES = {
    'pas-un-nombre': 'Ce n’est pas un nombre.',
    'hors-bornes': entre(min, max),
    division: 'Division par zéro.',
    racine: 'Racine d’un nombre négatif.',
    logarithme: 'Logarithme d’un nombre négatif.',
    'pas-entier': `Il faut un nombre entier, pas ${nombre}.`,
    'trop-de-lignes': `Trop long : ${Number(max).toLocaleString('fr-FR')} lignes au plus.`,
    solution: 'Pas une seule solution ici.',
    vide: 'Rien à parcourir.',
    'ligne-absente': 'Le tableau n’a plus cette ligne.',
    'trop-grand': 'Trop grand pour être calculé.',
    attend: `Attend : ${libelle}`,
  };
  return DITES[genre] ?? 'Impossible à calculer.';
}
