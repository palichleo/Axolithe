/** La bande du bas quand la vue des prises montre une feuille de calcul : comparer, revenir, copier, imprimer. */
import { action, dessin, griser } from './bande.mjs';
import { noeud } from '../composants/noeud.mjs';

const COMPARER = 'Ce qui a changé',
  REVENIR = 'Revenir à cette version';

/** `gestes` : `comparer()`, `revenir()`, `copier()`, `imprimer()`. */
export function bandeDeLaFeuille({ milieu, bout, gestes, notice }) {
  let comparer = null,
    revenir = null,
    pourquoi = {};
  const permis = (nom, faire) => () => (pourquoi[nom] ? notice(pourquoi[nom]) : faire());
  return {
    dessiner() {
      const ici = document.activeElement,
        tenu = milieu.contains(ici) ? ici.dataset.action : '';
      comparer = action({ id: 'comparer', mot: COMPARER, signe: dessin('fluid'), geste: permis('comparer', gestes.comparer) });
      revenir = action({ id: 'revenir', mot: REVENIR, signe: dessin('annule'), geste: permis('revenir', gestes.revenir) });
      milieu.replaceChildren(
        noeud('div', { classe: 'media-bar-group' }, comparer, revenir),
        noeud('span', { classe: 'media-bar-dot', 'aria-hidden': 'true' }),
        noeud(
          'div',
          { classe: 'media-bar-group' },
          action({ id: 'copier', mot: 'Copier', signe: dessin('copie'), geste: gestes.copier }),
          action({ id: 'imprimer', mot: 'Imprimer', dit: 'Imprimer, ou enregistrer en PDF', signe: dessin('imprime'), geste: gestes.imprimer }),
        ),
      );
      bout.replaceChildren();
      if (tenu) [...milieu.querySelectorAll('button')].find(bouton => bouton.dataset.action === tenu)?.focus({ preventScroll: true });
    },
    /** `premiere`, `derniere` : la version regardée est l'une ou l'autre ; `comparee` : ce qui a changé est montré. */
    dire({ premiere, derniere, comparee }) {
      pourquoi = { comparer: premiere ? 'C’est la première version.' : '', revenir: derniere ? 'C’est déjà la dernière.' : '' };
      griser(comparer, COMPARER, pourquoi.comparer);
      griser(revenir, REVENIR, pourquoi.revenir);
      comparer.setAttribute('aria-pressed', String(comparee));
    },
  };
}
