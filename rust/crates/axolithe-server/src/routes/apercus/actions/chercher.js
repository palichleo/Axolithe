/*
 * Trouver un élément comme on le nomme en le voyant : le texte d'un bouton, l'étiquette d'un champ, son exemple grisé ; ou comme il
 * est écrit dans le fichier (`#id`, `.classe`).
 */
({ regard, temps, finir }) => {
  const { regarder, serre, estChamp, nomsDe, seClique, tous } = regard,
    racine = document.documentElement;

  /** Pareil sans majuscules ni accents, sans les deux-points ou l'étoile d'une étiquette. */
  function plat(texte) {
    const nu = serre(texte).normalize('NFD').replace(/\p{M}/gu, '').replace(/[’`]/g, "'").toLowerCase();
    return nu.replace(/^["'«“\s]+|[\s:*…"'»”]+$/g, '') || nu;
  }
  /**
   * Ceux que `voulu` désigne parmi `siens`, les meilleurs seulement, dans leur ordre : le nom exact, puis son début, puis un morceau.
   * Ce qui se clique passe avant un simple texte (`mieux`).
   */
  function designes(voulu, siens, mieux = seClique) {
    const cherche = plat(voulu);
    let haut = 0,
      gardes = [];
    for (const el of siens) {
      let note = 0;
      for (const sien of nomsDe(el).map(plat)) {
        const force = sien === cherche ? 100 : sien.length > 90 || cherche.length < 2 ? 0 : sien.startsWith(cherche) ? 60 : sien.includes(cherche) ? 40 : 0;
        note = Math.max(note, force && force - (sien.length - cherche.length) / 10);
      }
      if (note && mieux(el)) note += 50;
      if (!note || note < haut) continue;
      if (note > haut) [haut, gardes] = [note, []];
      gardes.push(el);
    }
    // (Un bouton et le mot qu'il contient, une étiquette et son champ : le même endroit.)
    return gardes.filter(el => !gardes.some(autre => autre !== el && (autre.contains(el) || [...(el.labels ?? [])].includes(autre))));
  }
  /** Comme il est écrit dans le fichier ; rien quand ce n'est pas un sélecteur. */
  function parCode(ecrit) {
    try {
      return tous(ecrit);
    } catch {
      return [];
    }
  }
  const estDuCode = ecrit => /^[#.[]|^[a-z][\w-]*([#.[:]|\s*>|\s+[#.[])/i.test(ecrit);
  /** Une case dessinée autrement, la vraie cachée dessous : son étiquette se voit. */
  const parEtiquette = (el, vus) => [...(el.labels ?? [])].some(etiquette => vus.has(etiquette));

  const lignee = el => {
    const siens = [];
    for (let a = el; a; a = a.parentElement ?? a.getRootNode().host ?? null) siens.push(a);
    return siens;
  };
  /** Où la souris se pose : un point de `el` que rien ne couvre, et ce qui s'y trouve ; ou `couvert`, ce qui est devant. */
  function viser(el) {
    const dehors = ({ left, top, right, bottom }) => left < 0 || top < 0 || right > innerWidth || bottom > innerHeight;
    if (dehors(el.getBoundingClientRect())) el.scrollIntoView({ block: 'center', inline: 'center' });
    const { left, top, width, height } = el.getBoundingClientRect();
    let couvert = null;
    for (const [dx, dy] of [[0.5, 0.5], [0.25, 0.5], [0.75, 0.5], [0.5, 0.25], [0.5, 0.75]]) {
      const [x, y] = [left + width * dx, top + height * dy],
        la = el.getRootNode().elementFromPoint?.(x, y);
      // (Rien dessous, ou la page : ce navigateur ne le dit pas.)
      if (!la || la === racine || la === document.body || lignee(el).includes(la)) return { cible: el, x, y };
      if (lignee(la).includes(el)) return { cible: la, x, y };
      couvert ??= la;
    }
    return { couvert };
  }
  /** Ceux que rien ne couvre ; tous couverts par une fenêtre, ceux du même nom qui sont dedans. */
  function atteignables(voulu, siens, visibles) {
    const { couvert } = viser(siens[0]);
    if (!couvert) return siens;
    const libres = siens.filter(el => !viser(el).couvert),
      fenetre = lignee(couvert).filter(el => !el.contains(siens[0])).at(-1),
      dedans = libres.length || !fenetre ? libres : designes(voulu, visibles.filter(el => fenetre.contains(el)));
    return dedans.length ? dedans : siens;
  }

  /** Ce qu'il y avait à la place, en peu de mots. */
  function parmi(noms) {
    const uns = [...new Set(noms.map(serre).filter(Boolean).map(un => (un.length > 30 ? `${un.slice(0, 29)}…` : un)))];
    return { parmi: uns.slice(0, 10), plus: Math.max(0, uns.length - 10) };
  }
  /**
   * `{ el, combien }` (le premier, et combien sont pareils), ou pourquoi personne : `{ fait }`. `convient` : ce qu'on cherche ;
   * `cite` : ce qui se dit s'il n'y est pas.
   */
  async function trouver(voulu, convient = () => true, cite = seClique) {
    for (let essai = 0; ; essai++) {
      const vus = regarder(),
        visibles = [...vus.keys()].filter(convient),
        ecrits = estDuCode(voulu) ? parCode(voulu).filter(convient) : [];
      let siens = ecrits.length ? ecrits.filter(el => vus.has(el) || parEtiquette(el, vus)) : designes(voulu, visibles);
      if (!siens.length && !ecrits.length) siens = parCode(voulu).filter(el => vus.has(el) && convient(el));
      if (siens.length) {
        siens = atteignables(voulu, siens, visibles);
        return { el: siens[0], combien: siens.length };
      }
      const [cache] = ecrits.length ? ecrits : designes(voulu, tous('*').filter(el => !vus.has(el) && !regard.MUETS.test(el.localName) && convient(el)));
      if (cache && essai) return { fait: { genre: 'cache', texte: voulu, ligne: regard.ligne(cache) } };
      if (!cache) return { fait: { genre: 'introuvable', texte: voulu, ...parmi(visibles.filter(cite).map(regard.nom)) } };
      // (Ce qui n'apparaît qu'une fois la page défilée jusqu'à lui.)
      cache.scrollIntoView({ block: 'center' });
      await temps.deuxImages();
      finir();
    }
  }
  /** Un champ, par son nom ; à défaut, celui qui suit le texte écrit devant lui. */
  async function trouverChamp(voulu, convient) {
    const trouve = await trouver(voulu, convient, convient);
    if (trouve.fait?.genre !== 'introuvable') return trouve;
    const vus = [...regarder().keys()],
      [devant] = designes(voulu, vus.filter(el => !estChamp(el)), () => false),
      suivant = devant && vus.slice(vus.indexOf(devant)).find(convient);
    return suivant ? { el: suivant, combien: 1 } : trouve;
  }

  return { plat, designes, lignee, viser, parmi, trouver, trouverChamp };
}
