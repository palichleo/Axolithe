/** Ce qu'une feuille de calcul dit d'un nombre, dans le fil et ouverte : son signe, un doute, où l'on en est d'une limite (jauge.css). */
import { noeud } from './noeud.mjs';

/** « Acier », « Acier et Profil », « Acier, Profil et Poids ». */
export const enumeres = noms => (noms.length < 2 ? noms.join('') : `${noms.slice(0, -1).join(', ')} et ${noms.at(-1)}`);

/** Les nombres que personne n'a donnés : un mot discret, et lesquels dans sa bulle. */
export function doutesDits(doutes) {
  if (!doutes?.length) return null;
  const noms = enumeres(doutes.map(({ libelle }) => libelle)),
    seul = doutes.length === 1;
  return noeud(
    'span',
    { classe: 'feuille-doute', data: { tip: `${noms} : Axolithe ${seul ? 'l’a écrit' : 'les a écrits'} de mémoire.` } },
    signeDe('vide'),
    noeud('span', { texte: 'Non vérifié' }),
  );
}

/** Le signe d'un résultat : `plein`, `moitie`, `vide`, `faux`. Muet : ce qu'il dit est dans la bulle de ce qui le porte. */
const SIGNES = { plein: 'non-vu', moitie: 'arrete', vide: 'a-venir', faux: 'rate' };
export const signeDe = nom => noeud('span', { classe: `signe ${SIGNES[nom]}`, 'aria-hidden': 'true' });

/** Où l'on en est d'une limite : une barre, et son trait. `part` : 0,58 pour 11,5 sur 20. */
export function jauge({ part, tient }) {
  if (!Number.isFinite(part)) return null;
  const large = Math.max(1.25, part * 1.06),
    pc = x => `${((100 * Math.max(0, x)) / large).toFixed(2)}%`,
    depasse = !tient && part > 1;
  return noeud(
    'div',
    { classe: 'jauge', role: 'img', 'aria-label': `${Math.round(part * 100)} % de la limite` },
    noeud('i', { style: `width:${pc(depasse ? 1 : part)}` }),
    depasse && noeud('i', { classe: 'trop', style: `left:${pc(1)};width:${pc(part - 1)}` }),
    noeud('i', { classe: 'borne', style: `left:${pc(1)}` }),
  );
}
