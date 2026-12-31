/**
 * Les blocs d'Axolithe (rust/crates/axolithe-server/src/blocs.rs) : lesquels sont là, lequel s'ajoute. La page entière le demande ici.
 * Tout élément marqué `data-avec="<ce qu'il lui faut>"` (« creation ») n'est à l'écran qu'avec un bloc qui l'apporte, qu'il soit dans
 * la page ou dessiné plus tard. Aucun bloc n'est nommé dans ce dossier : leurs fiches disent leurs mots.
 */
export function lesBlocs({ api, page = document, rater = () => {} }) {
  let vue = { blocs: [], pieces: {} };
  const suivis = new Set(),
    cache = typeof CSSStyleSheet === 'function' && page.adoptedStyleSheets ? new CSSStyleSheet() : null;
  if (cache) page.adoptedStyleSheets = [...page.adoptedStyleSheets, cache];

  const de = id => vue.blocs.find(bloc => bloc.id === id) ?? null,
    la = bloc => bloc?.etat === 'present',
    apporte = (quoi, dans = vue) => dans.blocs.some(bloc => la(bloc) && bloc.apporte.includes(quoi)),
    /** Ce que personne n'apporte, tel qu'un élément le demande. */
    manquent = () => [...new Set(vue.blocs.flatMap(bloc => bloc.apporte))].filter(quoi => !apporte(quoi)).map(quoi => `[data-avec="${quoi}"]`);
  /** Ce que dit le serveur ; chacun apprend ce qui était dit avant. */
  function recevoir(neuve) {
    const avant = vue;
    vue = neuve;
    const caches = manquent().join(',');
    cache?.replaceSync(caches && `${caches}{display:none!important}`);
    for (const suivre of suivis) suivre(avant);
  }
  const demander = async (route, demande) => {
    try {
      recevoir(await (await api(['blocs', route].filter(Boolean).join('/'), demande)).json());
      return '';
    } catch (erreur) {
      rater(erreur);
      return erreur.message;
    }
  };

  return {
    recevoir,
    /** `suivre(avant)` : tout de suite, puis à chaque changement ; rend de quoi cesser. `avant` : la vue d'avant. */
    suivre(suivre) {
      suivis.add(suivre);
      suivre(vue);
      return () => suivis.delete(suivre);
    },
    de,
    tous: () => vue.blocs,
    absents: () => vue.blocs.filter(bloc => !la(bloc)),
    la: id => la(de(id)),
    /** Un des blocs présents apporte-t-il `quoi` (« creation ») ? */
    apporte,
    piece: nom => vue.pieces[nom] ?? null,
    /** Cet élément demande ce que personne n'apporte. */
    cache: element => manquent().some(marque => element.closest?.(marque)),
    /** Ce qui a changé pendant que la page n'écoutait plus. */
    relire: () => demander(''),
    ajouter: id => demander('ajouter', { id }),
    arreter: id => demander('arreter', { id }),
    retirer: id => demander('retirer', { id }),
    preparer: nom => demander('pieces/preparer', { id: nom }),
    nePlusPreparer: nom => demander('pieces/arreter', { id: nom }),
  };
}

/** Il s'ajoute : « 42 % », rien tant que sa part n'est pas connue. */
export const partDite = bloc => (bloc.etat === 'en-cours' && Number.isFinite(bloc.part) ? `${bloc.part}\u00a0%` : '');
