/** Un bloc et une ligne des pages d'un modèle : les mêmes que partout dans les Paramètres (parametres/bloc.css). */
import { eteindre, eteint, icone, noeud } from '../../composants/noeud.mjs';

/** Son titre, ce qui le finit à droite (`bout`), puis ses lignes. */
export const bloc = (titre, lignes, { bout = null, classe = '', bulle = '' } = {}) =>
  noeud(
    'section',
    { classe: ['settings-block', classe].filter(Boolean).join(' ') },
    titre && noeud('h3', { texte: titre, data: bulle ? { tip: bulle } : {} }),
    bout,
    noeud('div', { classe: 'mx-card' }, ...lignes.filter(Boolean)),
  );

/** Son nom, ce qui le suit en gris (`mono` pour des données), ses gestes à droite. */
export function ligne(nom, dit, gestes = [], { mono = false, bulle = '' } = {}) {
  const sous =
    dit && noeud('div', { classe: 'mx-sub' + (mono ? ' is-mono' : ''), texte: dit, data: bulle ? { tip: bulle } : {} });
  return Object.assign(
    noeud(
      'div',
      { classe: 'mx-line' },
      noeud('div', { classe: 'mx-about' }, noeud('div', { classe: 'mx-name', texte: nom }), sous),
      noeud('div', { classe: 'mx-actions' }, ...gestes.filter(Boolean)),
    ),
    { sous },
  );
}

/** Un geste d'une page de modèle ; grisé pendant un travail, comme ses réglages (`setBusy`). */
export function geste(
  mot,
  action,
  { sorte = 'creux', dessin = '', id = null, bulle = '', classe = '', eteint: raison = '' } = {},
) {
  const element = noeud(
    'button',
    {
      type: 'button',
      id,
      classe: ['mx-btn bouton', sorte, classe].filter(Boolean).join(' '),
      data: { nativeControl: 'true', ...(bulle && { tip: bulle }) },
      onclick: () => !eteint(element) && action(),
    },
    dessin && icone(dessin),
    noeud('span', { texte: mot }),
  );
  if (raison) eteindre(element, raison);
  return element;
}
export const badge = (mot, { accent = false, bulle = '' } = {}) =>
  noeud('span', { classe: 'mx-badge' + (accent ? ' is-accent' : ''), texte: mot, data: bulle ? { tip: bulle } : {} });
/** Un lien qui s'ouvre dans le navigateur. */
export const dehors = (mot, adresse, bulle) =>
  noeud(
    'a',
    {
      classe: 'mx-btn bouton creux',
      href: adresse,
      target: '_blank',
      rel: 'noopener noreferrer',
      data: { tip: bulle },
    },
    noeud('span', { texte: mot }),
  );
