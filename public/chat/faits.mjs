/**
 * Sous une réponse qui a créé des fichiers : combien, dans quel dossier, et « Ouvrir le dossier ». Ce que le serveur sait d'elle
 * (`/api/changements`, lu par remettre.mjs) dit chaque chemin entier : le dossier montré est celui qui les contient tous.
 */
import { bouton } from '../composants/bouton.mjs';
import { icone, noeud } from '../composants/noeud.mjs';
import { dossierDe } from './demandes/fichiers.mjs';
import { compte, visible } from './demandes/mots.mjs';

/** Les noms que dit la bulle, au plus. */
const NOMS = 12;

/** `{nombre, dossier, nom, noms}` : les fichiers que cette réponse a créés, et qui sont toujours là ; null : aucun. */
export function faitsDe(reponse) {
  // (Une fiche qu'Axolithe ajoute de lui-même n'a pas d'appel.)
  const crees = (reponse?.fichiers ?? []).filter(({ quoi, dossier, etat, appels }) => quoi === 'cree' && !dossier && etat !== 'remis' && appels?.length);
  if (!crees.length) return null;
  const commun = dossierDe(crees.map(({ chemin }) => chemin)),
    // Aux quatre coins de l'ordinateur : le dossier du dernier, sans dire que les autres y sont.
    entier = commun || crees.at(-1).chemin.replace(/[^\\/]*$/, ''),
    dossier = entier.replace(/(?<=[^:\\/])[\\/]$/, '');
  return { nombre: crees.length, dossier, nom: commun && dossier.split(/[\\/]/).at(-1), noms: crees.map(({ nom }) => nom) };
}

/** `ouvrir(dossier)` : dans l'explorateur ; il rejette avec la raison. */
export function blocDesFaits({ nombre, dossier, nom, noms }, { ouvrir, notice }) {
  const titre = `${compte(nombre, 'fichier')} créé${nombre > 1 ? 's' : ''}${nom ? ` dans «\u00a0${visible(nom)}\u00a0»` : ''}`,
    reste = noms.length - NOMS,
    liste = [...noms.slice(0, NOMS).map(visible), reste > 0 && `et ${compte(reste, 'autre')}`].filter(Boolean).join('\n');
  return noeud(
    'div',
    { classe: 'faits' },
    icone('dossier'),
    noeud('span', { classe: 'faits-dit' }, noeud('span', { classe: 'coupe', texte: titre, data: { tip: liste } }), noeud('span', { classe: 'coupe mono', texte: visible(dossier), data: { tip: visible(dossier) } })),
    bouton({ mot: 'Ouvrir le dossier', action: () => void ouvrir(dossier).catch(erreur => notice(erreur.message)) }),
  );
}
