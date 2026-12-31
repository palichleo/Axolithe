/** La page d'une famille : ce qu'elle fait, sa licence, puis une carte par chose à faire. Rien à sélectionner : chaque carte a son bouton. */
import { noeud } from '../../composants/noeud.mjs';
import { wholeWhenCut } from '../../help-tips.mjs';
import { sizeText } from '../../models-page.mjs';
import { lien } from './demandes.mjs';
import { carteDeLaVersion } from './version.mjs';

/** Une, sa scène à gauche ; deux ou quatre, sur deux colonnes ; sinon trois. */
const disposition = n => (n === 1 ? 'une' : n === 2 || n === 4 ? 'deux' : '');

export function dessinerFamille(famille, { cartes, gestes }) {
  const { licence, versions } = famille,
    moteur = Math.max(0, ...versions.map(version => Number(version.offre?.offer.engine?.bytes) || 0)),
    sur = noeud('span', { classe: 'modeles-sur', texte: famille.sur }),
    dite =
      licence &&
      noeud(
        'span',
        { classe: 'modeles-licence' },
        [licence.mot, licence.name].filter(Boolean).join(' · '),
        licence.url && ' · ',
        licence.url && lien('Lire', licence.url),
      );
  wholeWhenCut(sur);
  if (dite) wholeWhenCut(dite);
  for (const version of versions)
    version.autreLicence =
      licence && version.licence && version.licence.name !== licence.name ? version.licence.mot : '';
  return [
    noeud('div', { classe: 'neuf modeles-sous' }, sur, dite),
    noeud(
      'div',
      { classe: ['neuf modeles-cartes', disposition(versions.length)].filter(Boolean).join(' ') },
      ...versions.map(version => carteDeLaVersion(version, { son: famille.son, cartes, gestes })),
    ),
    moteur > 0 &&
      noeud('p', {
        classe: 'neuf modeles-note',
        texte: `La première fois, Axolithe télécharge aussi ${sizeText(moteur)} pour préparer la création. Une seule fois.`,
      }),
  ].filter(Boolean);
}
