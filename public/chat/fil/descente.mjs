/**
 * La ligne d'Axolithe, sous sa réponse, ne saute pas. Un morceau arrive : elle descend de sa place d'avant à la nouvelle, d'un seul
 * mouvement, par une transformation (rien d'autre ne bouge pour elle). Ses étapes s'ouvrent sous elle : elle ne bouge pas, sauf si
 * elles dépassent du fil, qui glisse alors de ce qu'il faut.
 */
const DUREE = 460,
  COURBE = 'cubic-bezier(.2, .9, .25, 1)',
  /** En deçà, elle y est déjà ; au-delà, c'est un autre endroit : elle n'y glisse pas. En pixels. */
  PEU = 3,
  LOIN = 700,
  /** Sa réponse finie, ses derniers mots se mettent encore en forme, en millisecondes. */
  APRES = 1500,
  /** Au-dessus de la ligne et sous sa trace quand le fil glisse, en pixels : son bord fondu, la place des gestes (fil.css). */
  DESSUS = 18,
  DESSOUS = 50,
  /** Le fil suit sa fin quand il en est à moins, en pixels. */
  PRES = 100;

/** `zone` : ce qui défile. */
export function descenteDuFil({ zone, view = globalThis }) {
  const calme = () => Boolean(view.matchMedia?.('(prefers-reduced-motion: reduce)').matches),
    /** ligne → `{haut, reste, glisses, article}` : sa place dans sa réponse, et ce que le fil avait encore à défiler. */
    suivies = new Map(),
    reste = () => Math.max(0, zone.scrollHeight - zone.clientHeight);
  // La ligne qu'on vient d'ouvrir sur une trace plus haute que le fil, et où il s'est arrêté pour qu'elle se voie : `{ligne, la}`.
  let tenue = null;

  function placer(ligne, suivie) {
    Object.assign(suivie, { haut: ligne.hidden || !ligne.offsetParent ? null : ligne.offsetTop, reste: reste() });
  }
  /** Sous une trace plus haute que le fil, ses mots la poussent vers le bas : le fil les suit dès qu'elle en sortirait. En pixels. */
  function pousser(ligne) {
    // (Vous avez défilé depuis : rien ne vous ramène.)
    if (tenue?.ligne !== ligne || Math.abs(zone.scrollTop - tenue.la) > 1) return 0;
    const article = ligne.closest('.message').getBoundingClientRect(),
      sort = article.top + ligne.offsetTop + ligne.offsetHeight + DESSOUS - zone.getBoundingClientRect().top - zone.clientHeight;
    if (sort <= 0) return 0;
    tenue.la = zone.scrollTop + sort;
    zone.scrollTo({ top: tenue.la, behavior: 'instant' });
    return sort;
  }
  function descendre(ligne, suivie) {
    const { haut, reste: avant } = suivie;
    placer(ligne, suivie);
    if (haut === null || suivie.haut === null) return;
    const pousse = pousser(ligne);
    if (calme()) return;
    const bouge = suivie.haut - haut,
      sens = Math.sign(bouge),
      // Le fil suit sa fin : il a déjà défilé de ce qu'elle a bougé, ou de ce qu'il pouvait. Le reste se voit.
      suit = zone.scrollTop >= suivie.reste - 2,
      defile = suit ? sens * Math.min(Math.abs(bouge), Math.max(0, sens * (suivie.reste - avant))) : 0,
      ecart = bouge - defile - pousse;
    if (Math.abs(ecart) <= PEU || Math.abs(ecart) >= LOIN) return;
    // (Elle descendait encore : elle repart d'où elle est.)
    const { transform } = view.getComputedStyle(ligne),
      deja = transform && transform !== 'none' ? new view.DOMMatrixReadOnly(transform).m42 : 0;
    for (const glisse of suivie.glisses) glisse.cancel();
    // (Ouverte, sa trace descend avec elle.)
    const dessous = ligne.nextElementSibling;
    suivie.glisses = [ligne, ...(dessous?.matches('.trace') ? [dessous] : [])].map(element =>
      element.animate([{ transform: `translateY(${deja - ecart}px)` }, { transform: 'none' }], { duration: DUREE, easing: COURBE }),
    );
  }
  const tailles =
    view.ResizeObserver &&
    new view.ResizeObserver(vues => {
      for (const { target } of vues) for (const [ligne, suivie] of suivies) if (suivie.article === target) descendre(ligne, suivie);
    });

  return {
    /** Sa réponse se fait (`oui`), ou est finie : elle glisse tant qu'elle peut encore bouger. */
    suivre(ligne, oui) {
      const article = ligne.closest?.('.message');
      if (!tailles || !article) return;
      const suivie = suivies.get(ligne);
      view.clearTimeout(suivie?.fin);
      if (oui && !suivie) {
        const neuve = { article, glisses: [], fin: 0 };
        placer(ligne, neuve);
        suivies.set(ligne, neuve);
        tailles.observe(article);
      } else if (!oui && suivie)
        suivie.fin = view.setTimeout(() => {
          tailles.unobserve(article);
          suivies.delete(ligne);
        }, APRES);
    },
    /**
     * La trace de `ligne` vient de s'ouvrir sous elle (`ouverte`), ou de se fermer. Elle dépasse du fil : il glisse de ce qu'il faut
     * pour la montrer jusqu'au bout, sans que la ligne sorte par le haut.
     */
    basculee(ligne, ouverte) {
      tenue = null;
      // (Il glissait encore : il s'arrête où il est.)
      if (!ouverte) return zone.scrollTo({ top: zone.scrollTop, behavior: 'instant' });
      const article = ligne.closest?.('.message');
      if (!article) return;
      // (La place de la ligne sans la transformation qui la fait descendre.)
      const vue = zone.getBoundingClientRect().top,
        { top, bottom } = article.getBoundingClientRect(),
        cache = bottom + DESSOUS - vue - zone.clientHeight,
        marge = Math.max(0, top + ligne.offsetTop - vue - DESSUS),
        bouge = Math.min(cache, marge);
      if (cache > marge) tenue = { ligne, la: zone.scrollTop + marge };
      if (bouge > 0) zone.scrollTo({ top: zone.scrollTop + bouge, behavior: calme() ? 'instant' : 'smooth' });
    },
    /**
     * Le fil suit-il sa fin ? Il y est, ou presque ; ou il la suivait (`colle`) et n'est pas remonté depuis : une réponse qui
     * grandit d'un coup, avant que le défilement soit lu, l'en éloigne sans que vous ayez bougé. Seul qui remonte le décolle.
     * (`zone.repere` : où il était la dernière fois, lu ici ou posé par `pinChat`.) Pas tant qu'il montre le début d'une trace
     * plus haute que lui : elle en sortirait.
     */
    presDeLaFin(colle = false) {
      const haut = zone.scrollTop,
        remonte = haut < zone.repere - 1;
      zone.repere = haut;
      if (tenue?.ligne.offsetParent && haut <= tenue.la + 1) return false;
      return reste() - haut < PRES || (colle && !remonte);
    },
  };
}
