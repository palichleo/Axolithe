/**
 * La ligne d'Axolithe, sous sa réponse, ne saute pas. Un morceau arrive : elle descend de sa place d'avant à la nouvelle, d'un seul
 * mouvement, par une transformation (rien d'autre ne bouge pour elle). Ses étapes s'ouvrent ou se cachent au-dessus d'elle : elle
 * reste sous la souris, c'est le fil qui glisse.
 */
const DUREE = 460,
  COURBE = 'cubic-bezier(.2, .9, .25, 1)',
  /** En deçà, elle y est déjà ; au-delà, c'est un autre endroit : elle n'y glisse pas. En pixels. */
  PEU = 3,
  LOIN = 700,
  /** Sa réponse finie, ses derniers mots se mettent encore en forme, en millisecondes. */
  APRES = 1500;

/** `zone` : ce qui défile. */
export function descenteDuFil({ zone, view = globalThis }) {
  const calme = () => Boolean(view.matchMedia?.('(prefers-reduced-motion: reduce)').matches),
    /** ligne → `{haut, reste, voir, article}` : sa place dans sa réponse, et ce que le fil avait encore à défiler. */
    suivies = new Map(),
    reste = () => Math.max(0, zone.scrollHeight - zone.clientHeight);
  // Ce qui a été ajouté sous la conversation pour qu'une ligne puisse rester où elle est : `{fil, haut, contenu, veille}`.
  let reserve = null,
    // La ligne qu'on vient d'ouvrir ou de refermer, et la hauteur où elle doit rester : le fil défile par pixels entiers, leurs
    // restes s'ajouteraient d'un clic à l'autre.
    tenue = null;

  function placer(ligne, suivie) {
    Object.assign(suivie, { haut: ligne.hidden || !ligne.offsetParent ? null : ligne.offsetTop, reste: reste() });
  }
  function descendre(ligne, suivie) {
    const { haut, reste: avant } = suivie;
    placer(ligne, suivie);
    if (haut === null || suivie.haut === null || calme()) return;
    const bouge = suivie.haut - haut,
      sens = Math.sign(bouge),
      // Le fil suit sa fin : il a déjà défilé de ce qu'elle a bougé, ou de ce qu'il pouvait. Le reste se voit.
      suit = zone.scrollTop >= suivie.reste - 2,
      defile = suit ? sens * Math.min(Math.abs(bouge), Math.max(0, sens * (suivie.reste - avant))) : 0,
      ecart = bouge - defile;
    if (Math.abs(ecart) <= PEU || Math.abs(ecart) >= LOIN) return;
    // (Elle descendait encore : elle repart d'où elle est.)
    const { transform } = view.getComputedStyle(ligne),
      deja = transform && transform !== 'none' ? new view.DOMMatrixReadOnly(transform).m42 : 0;
    suivie.glisse?.cancel();
    suivie.glisse = ligne.animate([{ transform: `translateY(${deja - ecart}px)` }, { transform: 'none' }], { duration: DUREE, easing: COURBE });
  }
  const tailles =
    view.ResizeObserver &&
    new view.ResizeObserver(vues => {
      for (const { target } of vues) for (const [ligne, suivie] of suivies) if (suivie.article === target) descendre(ligne, suivie);
    });

  /** `haut` pixels sous la conversation `fil`, haute de `contenu` sans eux ; 0 : plus rien. */
  function reserver(fil, haut, contenu) {
    if (reserve && reserve.fil !== fil) reserver(reserve.fil, 0);
    reserve?.veille?.disconnect();
    fil.style.paddingBottom = haut > 0 ? `${haut}px` : '';
    reserve = haut > 0 ? { fil, haut, contenu } : null;
  }

  return {
    /** Sa réponse se fait (`oui`), ou est finie : elle glisse tant qu'elle peut encore bouger. */
    suivre(ligne, oui) {
      const article = ligne.closest?.('.message');
      if (!tailles || !article) return;
      const suivie = suivies.get(ligne);
      view.clearTimeout(suivie?.fin);
      if (oui && !suivie) {
        const neuve = { article, glisse: null, fin: 0 };
        placer(ligne, neuve);
        suivies.set(ligne, neuve);
        tailles.observe(article);
      } else if (!oui && suivie)
        suivie.fin = view.setTimeout(() => {
          tailles.unobserve(article);
          suivies.delete(ligne);
        }, APRES);
    },
    /** `changer()` ouvre ou cache ce qui est au-dessus de `ligne` : elle reste où elle est à l'écran. */
    surPlace(ligne, changer) {
      const fil = ligne.closest?.('.message')?.parentElement;
      if (!fil) return changer();
      const vue = ligne.getBoundingClientRect().top,
        haut = tenue?.ligne === ligne && Math.abs(tenue.haut - vue) < 1 ? tenue.haut : vue;
      tenue = { ligne, haut };
      changer();
      const cible = Math.max(0, zone.scrollTop + ligne.getBoundingClientRect().top - haut);
      // Une conversation courte n'a pas de quoi défiler : elle reçoit dessous ce qui lui manque, et pas plus. (Sa hauteur ne se lit
      // que si elle dépasse la zone : on l'y aide le temps de la lire.)
      fil.style.paddingBottom = `${zone.clientHeight}px`;
      const contenu = zone.scrollHeight - zone.clientHeight;
      reserver(fil, cible && Math.ceil(cible + zone.clientHeight - contenu), contenu);
      if (reserve && view.MutationObserver) {
        // La réponse s'en va (une autre conversation, relue) : ce qui était ajouté aussi.
        reserve.veille = new view.MutationObserver(() => ligne.isConnected || reserver(fil, 0));
        reserve.veille.observe(fil, { childList: true });
      }
      if (cible !== zone.scrollTop) zone.scrollTo({ top: cible, behavior: 'instant' });
      const suivie = suivies.get(ligne);
      if (suivie) placer(ligne, suivie);
    },
    /** Le fil va à sa fin : ce qui avait été ajouté dessous laisse la place à ce qui arrive. */
    suivreLaFin() {
      if (!reserve) return;
      const { fil, haut, contenu, veille } = reserve,
        venu = zone.scrollHeight - haut - contenu;
      if (venu <= 0) return;
      reserver(fil, haut - venu, contenu + venu);
      if (reserve) Object.assign(reserve, { veille }).veille?.observe(fil, { childList: true });
    },
  };
}
