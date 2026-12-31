/**
 * Le film de l'ouverture d'Axolithe (validé par Léo le 31/12/2026) : le logo devient l'accueil. Ses trois branchies sont les trois étapes
 * du démarrage : chacune bat pendant la sienne et s'allume quand elle est faite. Prêt, il s'ouvre : sa tête devient la case où l'on écrit,
 * ses branchies les trois conversations récentes, et la lumière du fond sort de lui.
 *
 * Ici, ce qu'il montre à chaque instant, sans rien lire de la vue où il est : posé deux fois (scene.js), il y est identique au même instant.
 * La forme du logo est celle de la page (public/vivant/forme.js), que la fenêtre donne avant ce fichier (mod.rs, LOGO).
 */
(() => {
  'use strict';
  if (globalThis.axolitheFilm) return;

  // En millisecondes. Une pièce s'allume en ALLUME ; le logo entier, on a VU pour le voir ; la fenêtre met PARAIT à paraître, à compter
  // du lancement du programme.
  const ALLUME = 130,
    VU = 210,
    PARAIT = 300,
    // Une étape qui dépasse de RETARD ce qu'elle met d'habitude ici, et jamais avant TARDE, se nomme ; au bout de DEPUIS, elle dit depuis quand.
    TARDE = 1500,
    RETARD = 800,
    DEPUIS = 5000,
    FONDU = 300;
  // Le chemin de la tête, puis des branchies de haut en bas, depuis l'ouverture : quand la pièce part de côté, de haut en bas, quand elle
  // s'ouvre, et quand elle est posée. Pleines, les branchies partent les premières, chacune par où elle ne touche rien. La case se pose
  // avant les récentes, qui suivent de gauche à droite.
  const CHEMINS = [[95, 60, 112, 560], [15, 50, 170, 610], [95, 14, 160, 640], [80, 0, 150, 670]],
    POSE = 670,
    // Quand la vraie case, puis les vraies récentes, prennent la place de leur pièce ; quand l'exemple s'écrit.
    SAISIE = 363,
    RECENTES = 420,
    EXEMPLE = 560;
  // Les étapes, et leur ligne.
  const ETAPES = ['serveur', 'page', 'utilisable'],
    LIGNES = { serveur: 'Démarrage du serveur', page: 'Ouverture de la page', utilisable: 'Préparation de l’accueil' };
  // Le logo : sa taille ; le ton d'une pièce éteinte.
  const TAILLE = 120,
    FROID = '#2a292d';

  const borne = v => Math.min(1, Math.max(0, v)),
    doux = v => borne(v) ** 2 * (3 - 2 * borne(v)),
    entre = (a, b, t) => a + (b - a) * t,
    rvb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
  /** Départ franc, arrivée très douce : cubic-bezier(.5, 0, .1, 1). */
  function glisse(x) {
    if (x <= 0 || x >= 1) return borne(x);
    let t = x;
    for (let i = 0; i < 6; i++) {
      const u = 1 - t,
        ecart = 1.5 * u * u * t + 0.3 * u * t * t + t ** 3 - x,
        pente = 1.5 * u * u - 2.4 * u * t + 2.7 * t * t;
      t = borne(t - ecart / Math.max(0.05, pente));
    }
    return 3 * (1 - t) * t * t + t ** 3;
  }

  /** Les pièces du logo, autour du milieu de l'écran : { x, y, l, h, coins (haut gauche, haut droit, bas droit, bas gauche), ton }. */
  const PIECES = (() => {
    const { tete, branchies } = AXO.forme(TAILLE),
      piece = ({ x, y, l, h, coin }, coins, ton) => ({ x: x - TAILLE / 2, y: y - TAILLE / 2, l, h, coins: coins(h / 2, coin), ton: rvb(ton) });
    return [piece(tete, (r, c) => [c, r, r, c], AXO.TONS.tete), ...branchies.map(b => piece(b, (r, c) => [r, c, c, r], AXO.TONS.branchie))];
  })();

  /** Quand `etape` est faite : à son signal, ou à celui d'une étape après elle arrivé avant (Infinity : pas encore). */
  function faite(etape, faites) {
    let quand = Infinity;
    for (const suivante of ETAPES.slice(ETAPES.indexOf(etape))) if (Number.isFinite(faites?.[suivante])) quand = Math.min(quand, faites[suivante]);
    return quand;
  }
  /** Le logo s'ouvre : entier depuis VU, et la fenêtre à l'écran (`court` : elle y est déjà). */
  const ouvertureDe = (utilisable, court) => (court ? utilisable : Math.max(utilisable, PARAIT)) + VU;

  /**
   * La lumière d'une pièce à `t` (ms depuis le départ), de 0 à 1 : la tête quand tout est prêt ; une branchie bat pendant son étape, et reste
   * allumée une fois faite. `calme` (« moins d'animations ») : elle ne bat pas.
   */
  function lumiere(i, t, faites, calme = false) {
    if (!i) return doux((t - faite('utilisable', faites) - 30) / ALLUME);
    const debut = i === 1 ? 0 : faite(ETAPES[i - 2], faites),
      // (Le battement suit l'horloge, pas le début de l'étape : les deux vues ne l'apprennent pas au même instant.)
      bat = calme ? (t >= debut ? 0.24 : 0) : 0.24 * (1 - Math.cos(t / 230)) * doux((t - debut) / 400);
    return entre(bat, 1, doux((t - faite(ETAPES[i - 1], faites)) / ALLUME));
  }

  /**
   * Une pièce, `o` ms après l'ouverture (0 avant) : elle file à sa `place` ({ x, y, l, h, rayon }, autour du même milieu), s'y ouvre en
   * s'évidant, puis laisse la place à la vraie. Sans place (moins de trois récentes, une conversation qui revient), elle s'efface.
   */
  function piece(i, o, place, eclat) {
    const { x, y, l, h, coins, ton } = PIECES[i],
      couleur = ton.map((v, z) => Math.round(entre(rvb(FROID)[z], v, eclat)));
    if (!place || o <= 0) return { x, y, l, h, coins, couleur, plein: 1, trait: 0, bord: 0, vu: place ? 1 : 1 - doux(o / 200) };
    const [cote, bas, ouvre] = CHEMINS[i].slice(0, 3).map(debut => borne((o - debut) / (CHEMINS[i][3] - debut))),
      g = glisse(ouvre),
      large = entre(l, place.l, g),
      haut = entre(h, place.h, g);
    return {
      x: entre(x + l / 2, place.x + place.l / 2, glisse(cote)) - large / 2,
      y: entre(y + h / 2, place.y + place.h / 2, glisse(bas)) - haut / 2,
      l: large,
      h: haut,
      coins: coins.map(coin => entre(coin, place.rayon, g)),
      couleur,
      // Pleine jusqu'à ce qu'elle s'ouvre ; puis le verre de la case, qui s'en va avec son trait.
      plein: ouvre ? 0 : 1,
      verre: ouvre ? 0.76 * (1 - doux((ouvre - 0.6) / 0.36)) : 0,
      trait: 1.25 + (Math.min(large, haut) / 2) * (1 - doux((ouvre - 0.1) / 0.36)),
      bord: ouvre ? 1 - doux((ouvre - 0.5) / 0.46) : 0,
      vu: 1,
    };
  }
  /** La nuit, puis le voile percé d'une lumière qui grandit : ce qui cache encore le fond, `o` ms après l'ouverture. */
  function nuit(o) {
    const tout = borne(o / POSE);
    return { nuit: 1 - doux((tout - 0.06) / 0.3), echelle: 1 + 15 * glisse(borne(tout * 1.06)), voile: 1 - doux((tout - 0.5) / 0.42) };
  }

  /** Ce qui peut se montrer de l'accueil, `o` ms après l'ouverture : sous la lumière, la barre et le fil ; puis chaque pièce posée. */
  function montres(o, presse = false) {
    const quand = { barre: 40, capsule: 40, fil: 40, saisie: SAISIE, recentes: RECENTES, exemple: EXEMPLE };
    return Object.keys(quand).filter(morceau => o >= (presse ? 0 : quand[morceau]));
  }
  /**
   * La ligne à `t` : l'étape en cours quand elle tarde, qui apparaît en FONDU ; faite, elle s'efface en FONDU, et la suivante ne vient
   * qu'ensuite. `prevu` : ce que chaque étape met d'habitude ici.
   */
  function ligne(t, prevu, faites) {
    let libre = -Infinity;
    for (const etape of ETAPES) {
      const fin = faite(etape, faites),
        debut = Math.max(TARDE, prevu[etape] + RETARD, libre);
      if (debut >= fin) continue;
      if (t < debut) break;
      const mot = LIGNES[etape] + (Math.min(t, fin) > DEPUIS ? `, depuis ${Math.floor(Math.min(t, fin) / 1000)} s` : '');
      if (t < fin) return { mot, opacite: borne((t - debut) / FONDU) };
      const reste = borne((fin - debut) / FONDU) * (1 - (t - fin) / FONDU);
      if (reste > 0) return { mot, opacite: reste };
      libre = fin + FONDU;
    }
    return { mot: '', opacite: 0 };
  }

  globalThis.axolitheFilm = {
    ETAPES, LIGNES, PIECES, TAILLE, ALLUME, VU, PARAIT, POSE, SAISIE, RECENTES, EXEMPLE, TARDE, RETARD, FONDU, CHEMINS,
    faite, ouvertureDe, lumiere, piece, nuit, montres, ligne,
  };
})();
