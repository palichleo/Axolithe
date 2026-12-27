/** Un tableau d'une feuille de calcul : ses lignes, ou les mêmes regroupées (« Année »). Ses données se changent dans leurs cases. */
import { bouton } from '../composants/bouton.mjs';
import { noeud } from '../composants/noeud.mjs';
import { champNombre } from './feuille-nombres.mjs';

const majuscule = mot => mot.charAt(0).toUpperCase() + mot.slice(1);

/** `gestes(place)` : ceux d'un nombre (feuille-nombres.mjs) ; `place` : `{ table, colonne, ligne }`. */
export function tableau({ gestes }) {
  const corps = noeud('tbody'),
    tete = noeud('tr'),
    choix = noeud('div', { classe: 'tableau-choix' }),
    element = noeud('div', { classe: 'tableau' }, choix, noeud('div', { classe: 'tableau-defile', tabindex: '0' }, noeud('table', {}, noeud('thead', {}, tete), corps)));
  let groupe = null,
    forme = '',
    cases = [],
    ici = null;

  function dessiner() {
    const { bloc, fige, faux } = ici,
      { colonnes, groupes, compte } = bloc,
      groupees = Boolean(groupes) && groupe !== false,
      lignes = groupees ? groupes.lignes : bloc.lignes,
      neuve = JSON.stringify([colonnes, lignes.length, groupees, lignes.map(ligne => (groupees ? '' : ligne[0]))]);
    if (neuve !== forme) {
      forme = neuve;
      const mots = groupes ? [[true, groupes.libelle || 'Regroupé'], [false, majuscule(compte) || 'Tout']] : [];
      choix.replaceChildren(
        ...mots.map(([sorte, mot]) => {
          const element = bouton({ mot, sorte: 'doux', action: () => ((groupe = sorte), dessiner()) });
          element.setAttribute('aria-pressed', String(sorte === groupees));
          return element;
        }),
      );
      choix.hidden = !mots.length;
      tete.replaceChildren(
        noeud('th', { scope: 'col', texte: groupees ? groupes.libelle : majuscule(compte) }),
        ...colonnes.map(({ libelle, unite, aide }) =>
          noeud('th', { scope: 'col', data: aide ? { tip: aide } : {} }, noeud('span', { texte: libelle }), unite && noeud('span', { classe: 'unite', texte: unite })),
        ),
      );
      cases = lignes.map((ligne, rang) =>
        ligne.slice(1).map((_, colonne) => {
          const place = !groupees && colonnes[colonne].place;
          return place ? champNombre({ nom: `${colonnes[colonne].libelle}, ${ligne[0]}`, gestes: gestes({ ...place, ligne: rang }) }) : noeud('span');
        }),
      );
      corps.replaceChildren(
        ...lignes.map((ligne, rang) => noeud('tr', {}, noeud('th', { scope: 'row', texte: ligne[0] }), ...cases[rang].map(une => noeud('td', {}, une.element ?? une)))),
      );
    }
    lignes.forEach((ligne, rang) =>
      ligne.slice(1).forEach((texte, colonne) => {
        const une = cases[rang][colonne],
          place = colonnes[colonne].place;
        if (une.dire) {
          const sienne = faux?.table === place.table && faux.colonne === place.colonne && faux.ligne === rang;
          une.dire({ texte: sienne ? faux.texte : texte, fige, faux: sienne, bulle: sienne ? faux.raison : '' });
        } else if (une.textContent !== texte) une.textContent = texte;
      }),
    );
  }
  return {
    element,
    dire(suite) {
      ici = suite;
      dessiner();
    },
  };
}
