/**
 * Ce qui se demande avant de télécharger ou d'effacer une version : sa licence quand elle a des conditions, le compte de l'éditeur quand il en
 * veut un, et « Effacer ». Les phrases d'une licence sont celles que le serveur donne (runner/downloads.json), mot pour mot.
 */
import { demander } from '../../composants/question.mjs';
import { noeud } from '../../composants/noeud.mjs';
import { restrictedOf } from '../../model-licenses.mjs';
import { sizeText } from '../../models-page.mjs';

export const lien = (texte, adresse) =>
  noeud('a', { href: adresse, target: '_blank', rel: 'noopener noreferrer', texte });

/** Les licences à conditions de ces fichiers, pas encore acceptées, l'une après l'autre. Faux dès que l'une est refusée. */
export async function lireLesLicences(fichiers) {
  for (const licence of restrictedOf(fichiers)) {
    const oui = await demander(licence.name, {
      classe: 'modeles-question',
      sorte: 'creux',
      mots: licence.limits,
      dessous: [
        licence.url && noeud('p', { classe: 'modeles-lien' }, lien('Lire la licence entière', licence.url)),
        noeud('p', { texte: 'Vous avez lu cette licence et vous en acceptez les conditions ?' }),
      ],
      oui: 'Accepter',
      non: 'Refuser',
      entree: false,
    });
    if (!oui) return false;
  }
  return true;
}

/** L'éditeur demande un compte Hugging Face, et aucun n'est relié. */
export function relierLeCompte({ page, maker, byHand }) {
  const editeur = maker || 'l’éditeur';
  return demander(`${maker || 'L’éditeur'} demande un compte Hugging Face`, {
    classe: 'modeles-question',
    sorte: 'creux',
    mots: `Il est gratuit. Reliez-le une fois, puis acceptez les conditions sur la page de ${editeur}.${byHand ? ` ${maker} répond à la main : cela peut prendre du temps.` : ''}`,
    dessous: [page && noeud('p', { classe: 'modeles-lien' }, lien(`Ouvrir la page de ${editeur}`, page))],
    oui: 'Relier le compte',
    non: 'Plus tard',
  });
}

/** Pourquoi une version ne s'efface pas maintenant, ou rien. `travaille` : une création tourne. */
export function gardee(version, { travaille = false, telecharge = false } = {}) {
  if (travaille) return 'Une création est en cours : attendez sa fin.';
  if (telecharge) return 'Un téléchargement est en cours : attendez sa fin.';
  return version.poids ? version.poids.keep : 'Ses fichiers ne se lisent pas encore.';
}

export function confirmerEffacer(version) {
  const { free, here } = version.poids,
    partage = free < here * 0.95 ? ' Les fichiers dont une autre version se sert restent aussi.' : '';
  return demander(`Effacer « ${version.titre} » ?`, {
    classe: 'modeles-question',
    sorte: 'creux',
    mots: `${sizeText(free)} se libèrent. Ce que vous avez créé avec lui reste.${partage}`,
    oui: 'Effacer',
    non: 'Garder',
    entree: false,
  });
}
