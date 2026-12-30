/**
 * L'ouverture d'Axolithe (maquette du 26/12/2026) : sur la couleur de la salle, une seule petite lumière, puis les
 * carrés du logo s'allument, puis sa face, un reflet passe, le nom se dévoile à droite, et l'application apparaît. Le
 * logo est dessiné par public/vivant/axo.js, que la fenêtre donne avant ce fichier (mod.rs, LOGO).
 *
 * Elle est posée à deux endroits, réglée sur une seule horloge (le lancement du programme, donné par la fenêtre) :
 * - dans l'écran de démarrage (index.html), dès sa première image ;
 * - dans la page d'Axolithe (mod.rs, script d'initialisation : dansLaPage), dès sa première image, sous la barre de 40 px
 *   que la page dessine (`haut`) : au même instant, elle y est identique à celle de l'écran de démarrage, qui se ferme
 *   alors sans que rien ne change (le relais).
 * Le logo a des ressorts, du hasard et une traînée : ce qu'il montre dépend de tout ce qui précède. Il avance donc par
 * pas égaux, comptés depuis le lancement ; posé en retard, il refait d'abord les pas passés (`vivant`).
 *
 * Le logo suit la vraie avancée : les durées prévues sont les médianes des derniers lancements de cet ordinateur
 * (data/demarrage.json, notés par la fenêtre ; estimer). Les morceaux de l'accueil viennent quand il reste SEUIL
 * prévues. La page utilisable, il finit de deux façons :
 * - POSE, au lancement, quand elle l'est en moins de LONG (Léo, 27/12) : on a le temps de le voir s'allumer et de lire
 *   son nom, environ deux secondes en tout. Une touche, un clic passe tout de suite à la page (presser) ;
 * - COURTE, un démarrage plus long, une page rechargée : FIN au plus, il ne fait pas attendre davantage.
 * Les fondus de la fin sont joués par la carte graphique (Web Animations) sur l'horloge commune : la page, qui
 * travaille encore, ne les retient pas.
 */
(() => {
  'use strict';
  if (globalThis.axolitheScene) return;

  // ---------------------------------------------------------------- les réglages, chacun en un seul endroit
  // Sa décision (4/12) : les morceaux de l'accueil viennent quand il reste environ 1,3 s prévues (plus tôt si la page
  // est utilisable avant).
  const SEUIL = 1300;
  // La page utilisable, le logo finit de s'allumer (en `allume` s'il restait tout ; pas avant `entier`), puis un reflet
  // passe, `vite` fois plus vite que d'ordinaire, et le quitte dans le fondu. Il s'efface FIN au plus après elle (il
  // restait tout), FIN_COURTE au moins (presque rien) ; et jamais avant que son nom soit resté `lecture` en entier.
  const FIN = 550;
  const FIN_COURTE = 130;
  const COURTE = { allume: 280, vite: 2.8, entier: 0, lecture: -Infinity };
  // `entier` et NOM_TOT comptent les 0,3 s que la fenêtre met à paraître : vus, le logo prend 0,7 s et le nom suit.
  const POSE = { allume: 600, vite: 1.8, entier: 1000, lecture: 500 };
  const LONG = 2000;
  // Le nom se dévoile en NOM : fini à l'heure prévue si le démarrage est long, sinon dès la page utilisable ; au
  // lancement, jamais commencé avant NOM_TOT, quand le logo se finit.
  const NOM = 450;
  const NOM_TOT = 900;
  // Il s'efface, avant que la saisie ne vienne à sa place ; le fond, un peu après.
  // Pressé, il laisse la place d'un coup : la saisie vient aussitôt, il ne passe pas par-dessus ce qu'on écrit.
  const EFFACE = 340;
  const EFFACE_PRESSE = 100;
  const FOND = { retard: 100, duree: 600 };
  // Après son départ : la saisie, puis les récentes ; l'exemple qui s'écrit et son icône, EXEMPLE après la saisie.
  const SAISIE = 220;
  const RECENTES = 470;
  const EXEMPLE = 500;
  // La ligne d'une étape qui dépasse de tant ce qui était prévu ; son fondu.
  const RETARD = 800;
  const FONDU = 300;
  // Une page jamais utilisable (une erreur) : la scène part quand même.
  const LIMITE = 30000;
  // L'avancée du logo : d'où elle part dans une page rechargée (ses carrés allumés), et où elle attend la page quand
  // c'est plus long que prévu (les dernières cases de la face cherchent encore, à CHERCHE par seconde).
  const DEBUT_COURT = 0.42;
  const ATTENTE = 0.68;
  const CHERCHE = 5;
  // Le logo et le nom de la maquette, en px : les tailles, l'écart ; plus petits dans une fenêtre étroite (MARGE autour).
  const TAILLE = 120;
  const MOT = { largeur: 577.1, hauteur: 107.1, ecart: 41 };
  const MARGE = 48;
  // Un pas du logo ; une image tous les deux pas pendant le démarrage (le processeur est au serveur et à la page), à
  // chaque pas pour la fin. Sa traînée ne garde rien de plus vieux que TRAINE. FINESSE : l'image de sa matière.
  const PAS = 1000 / 60;
  const TRAINE = 1100;
  const FINESSE = 120;
  // Raté : son geste fini, il reste.
  const GESTE = 4000;
  // Les étapes, et leur ligne (en capitales à l'écran).
  const ETAPES = ['serveur', 'page', 'utilisable'];
  const LIGNES = {
    serveur: 'Démarrage du serveur',
    page: 'Ouverture de la page',
    utilisable: 'Préparation de l’accueil',
  };
  // Les morceaux de l'accueil (public/app.js, data-pret) : utilisable dès les quatre premiers. La scène dit lesquels
  // peuvent se montrer (data-montre), et quand l'exemple de la saisie peut s'écrire (« exemple »).
  const PIECES = ['barre', 'capsule', 'fil', 'saisie', 'recentes'];
  const UTILES = PIECES.slice(0, 4);
  const MONTRES = [...PIECES, 'exemple'];
  // Au premier lancement d'une sorte sur cet ordinateur, des valeurs prudentes (ms depuis le lancement) ; ensuite, la
  // médiane de ses derniers lancements de la même sorte.
  const PRUDENT = {
    froid: { serveur: 2500, page: 3200, utilisable: 5000 },
    ouvert: { serveur: 300, page: 1500, utilisable: 2600 },
    maj: { serveur: 6000, page: 6800, utilisable: 9000 },
    // Une page rechargée (F5, « Redémarrer », après une mise à jour), depuis le début de son document.
    recharge: { serveur: 0, page: 300, utilisable: 1600 },
  };
  const DERNIERS = 5;

  // ---------------------------------------------------------------- le temps
  /** L'heure (ms depuis 1970), précise et la même dans toutes les vues de la fenêtre. */
  const horloge = () => performance.timeOrigin + performance.now();
  const borne = x => Math.min(1, Math.max(0, x));
  const lisse = x => borne(x) ** 2 * (3 - 2 * borne(x));

  // ---------------------------------------------------------------- ce que cet ordinateur met à démarrer
  const duree = v => typeof v === 'number' && Number.isFinite(v) && v > 0 && v < 600000;
  function mediane(valeurs) {
    const v = [...valeurs].sort((a, b) => a - b),
      m = v.length >> 1;
    return v.length % 2 ? v[m] : (v[m - 1] + v[m]) / 2;
  }
  /**
   * Les durées prévues de chaque étape (ms depuis le départ) : la médiane des cinq derniers lancements de la même
   * sorte (« froid » : le serveur démarré par la fenêtre ; « ouvert » : il tournait déjà ; « maj » : le premier après
   * une mise à jour), des valeurs prudentes sans eux ; « recharge » : ce que la page met ici de son dessin à l'accueil.
   */
  function estimer(historique, sorte) {
    const lancements = (Array.isArray(historique) ? historique : []).filter(l => l && typeof l === 'object');
    if (sorte === 'recharge') {
      const base = PRUDENT.recharge,
        ecarts = lancements
          .filter(l => duree(l.page) && duree(l.utilisable) && l.utilisable > l.page)
          .slice(-DERNIERS)
          .map(l => l.utilisable - l.page);
      const reste = ecarts.length ? mediane(ecarts) : base.utilisable - base.page;
      return { serveur: 0, page: base.page, utilisable: Math.round(base.page + Math.max(400, reste)) };
    }
    const prudent = PRUDENT[sorte] ?? PRUDENT.froid,
      memes = lancements.filter(l => l.sorte === sorte),
      prevu = {};
    for (const etape of ETAPES) {
      const vus = memes
        .filter(l => duree(l[etape]))
        .slice(-DERNIERS)
        .map(l => l[etape]);
      prevu[etape] = vus.length ? Math.round(mediane(vus)) : prudent[etape];
    }
    // Dans l'ordre : le serveur, la page, l'accueil.
    prevu.page = Math.max(prevu.page, prevu.serveur + 100);
    prevu.utilisable = Math.max(prevu.utilisable, prevu.page + 300);
    return prevu;
  }

  // ---------------------------------------------------------------- ce que la scène montre à un instant
  /** La façon de finir : posée au lancement, si la page est utilisable en moins de LONG. */
  const facon = (utilisable, court) => (court || utilisable >= LONG ? COURTE : POSE);
  /**
   * L'avancée du logo à `t` (ms depuis le départ), de 0 à 1, jamais en arrière : vers ATTENTE sur le temps prévu, où
   * elle attend la page si c'est plus long ; la page utilisable, jusqu'au bout.
   */
  function avancee(t, prevu, utilisable, court) {
    const debut = court ? DEBUT_COURT : 0,
      attendu = Math.max(prevu.utilisable, court ? 1 : POSE.entier),
      avant = debut + (ATTENTE - debut) * lisse(Math.min(t, utilisable) / attendu);
    if (t <= utilisable) return avant;
    const { allume, entier } = facon(utilisable, court),
      duree = Math.max((1 - avant) * allume, entier - utilisable);
    return avant + (1 - avant) * borne((t - utilisable) / duree);
  }
  /** Le nom commence : pour finir à l'heure prévue, au plus tard à `signal` (la page utilisable, l'échec). */
  const debutNom = (prevu, signal, court) => Math.max(Math.min(prevu.utilisable - NOM, signal), court ? -Infinity : NOM_TOT);
  /** Le nom dévoilé, de 0 à 1. */
  const nomDe = (t, prevu, signal, court) => lisse((t - debutNom(prevu, signal, court)) / NOM);
  /** Le départ du logo : selon ce qui lui restait à allumer, et une fois son nom lu ; sans page utilisable, jamais. */
  function envolDe(utilisable, prevu, court) {
    const reste = 1 - avancee(utilisable, prevu, utilisable, court),
      lu = debutNom(prevu, utilisable, court) + NOM + facon(utilisable, court).lecture;
    return Math.max(utilisable + Math.round(FIN_COURTE + (FIN - FIN_COURTE) * reste), lu);
  }
  /**
   * Ce qui peut se montrer de l'accueil à `t` : la barre, la capsule et le fil quand il reste SEUIL prévues (ou dès la
   * page utilisable) ; la saisie SAISIE après le départ du logo, les récentes ensuite, l'exemple EXEMPLE après la
   * saisie ; tout, tout de suite, quand on l'a pressé.
   */
  function montres(t, prevu, utilisable, envol, presse = false) {
    const vus = [],
      apres = t - envol;
    if (t >= Math.min(prevu.utilisable - SEUIL, utilisable) || presse) vus.push('barre', 'capsule', 'fil');
    if (apres >= (presse ? 0 : SAISIE)) vus.push('saisie');
    if (apres >= (presse ? 0 : RECENTES)) vus.push('recentes');
    if (apres >= (presse ? 0 : SAISIE + EXEMPLE)) vus.push('exemple');
    return vus;
  }
  /** Quand `etape` est faite : à son signal, ou à celui d'une étape après elle arrivé avant (Infinity : pas encore). */
  function faite(etape, faites) {
    let quand = Infinity;
    for (const suivante of ETAPES.slice(ETAPES.indexOf(etape)))
      if (Number.isFinite(faites?.[suivante])) quand = Math.min(quand, faites[suivante]);
    return quand;
  }
  /**
   * La ligne à `t` : l'étape en cours quand elle dépasse de RETARD ce qui était prévu, qui apparaît en FONDU ; faite,
   * elle s'efface en FONDU, et la suivante ne vient qu'ensuite.
   */
  function ligne(t, prevu, faites) {
    let libre = -Infinity;
    for (const etape of ETAPES) {
      const fin = faite(etape, faites),
        debut = Math.max(prevu[etape] + RETARD, libre);
      if (debut >= fin) continue;
      if (t < debut) break;
      if (t < fin) return { etape, opacite: borne((t - debut) / FONDU) };
      const reste = borne((fin - debut) / FONDU) * (1 - (t - fin) / FONDU);
      if (reste > 0) return { etape, opacite: reste };
      libre = fin + FONDU;
    }
    return { etape: null, opacite: 0 };
  }

  // ---------------------------------------------------------------- le logo, sur l'horloge commune
  /**
   * Le logo dans `toile`. `jusqua(t, taille)` le mène à l'instant `t` (ms depuis le départ) et rend celui de l'image
   * qu'il montre. Il ne saute aucun pas : une vue posée ou réveillée en retard refait ceux qui lui manquent (sans rien
   * peindre de plus vieux que TRAINE), et montre ce qu'elle aurait montré sans retard. `etat()` : { utilisable, rate },
   * quand (ms).
   */
  function vivant(toile, prevu, court, etat) {
    const axo = new AXO.Axo({ fin: FINESSE });
    let fait = -1;
    axo.va('charge');
    return function jusqua(t, taille) {
      const { utilisable, rate } = etat(),
        serre = pas => pas * PAS > Math.min(utilisable, rate),
        dessine = pas => pas % 2 === 0 || serre(pas);
      let but = Math.floor(t / PAS);
      if (!dessine(but)) but--;
      while (fait < but) {
        const quand = ++fait * PAS,
          fini = quand > utilisable;
        if (quand > rate && axo.e !== 'rate') axo.va('rate');
        axo.part = avancee(quand, prevu, utilisable, court);
        axo.tb += (CHERCHE * PAS) / 1000;
        axo.muet = fait < but;
        axo.pas(((fini ? facon(utilisable, court).vite : 1) * PAS) / 1000);
        if (dessine(fait) && quand > but * PAS - TRAINE) AXO.peindre(toile, taille, axo);
      }
      return fait * PAS;
    };
  }

  // ---------------------------------------------------------------- la scène dans une page
  const STYLE = `
    :host { all: initial; position: fixed; inset: 0; display: block; pointer-events: none; contain: strict; }
    :host([data-calque='fond']) { z-index: -1; background: var(--fond, #0c0b0e); }
    :host([data-calque='avant']) { z-index: 2147483646; }
    .marque { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; }
    canvas, svg { display: block; flex: none; }
    .ligne, .dit { position: absolute; top: calc(50% + 94px); text-align: center; }
    .ligne { width: 100%; color: #85818b; white-space: nowrap; opacity: 0; letter-spacing: .1em;
      text-transform: uppercase; font: 400 10.5px/1 'Axolithe Scene Mono', ui-monospace, 'Cascadia Mono', Consolas,
      monospace; will-change: opacity; }
    /* L'échec, puis ce qu'on attend, du même dessin que la mise à jour dans la page : une phrase, un trait fin, des gestes en toutes
       lettres. */
    .dit { left: 50%; width: min(520px, calc(100% - 32px)); transform: translateX(-50%); color: #c2beb6;
      font: 400 14.5px/20px Geist, 'Segoe UI', system-ui, sans-serif; font-variant-numeric: tabular-nums; }
    .echec { color: #eee8de; text-wrap: balance; }
    .attente p { margin: 0; text-wrap: balance; }
    .attente i { position: relative; display: block; overflow: hidden; width: 236px; height: 2px; margin: 12px auto 0; background: rgba(238, 232, 222, .12); }
    .attente i::after { content: ''; position: absolute; inset: 0 auto 0 0; width: var(--part, 28%); background: #eee8de; transition: width .3s; }
    .attente i[data-glisse]::after { animation: glisse 2.6s steps(78) infinite; }
    @keyframes glisse { from { transform: translateX(-100%); } to { transform: translateX(357%); } }
    @media (prefers-reduced-motion: reduce) { .attente i[data-glisse]::after { left: 36%; animation: none; } }
    .attente div { display: flex; justify-content: center; gap: 18px; margin-top: 12px; }
    .attente button { padding: 0; border: 0; background: none; color: #c2beb6; font: 500 14px/24px Geist, 'Segoe UI', system-ui, sans-serif;
      cursor: pointer; pointer-events: auto; }
    .attente button:hover, .attente button:focus-visible { color: #eee8de; text-decoration: underline; text-underline-offset: 5px; outline: none; }
  `;
  // « Axolithe » en Geist 600, tracé (la maquette, ouverture.html).
  const TRACE =
    'M2.7 0 38.76 -100H61.13L97.18 0H77.97L69.72 -23.66H30.11L21.86 0ZM35.49 -39.32H64.39L49.97 -81.49ZM99.32 0 126.39 -38.31 100.28 -75.21H119.83L137.1 -49.63L153.92 -75.21H173.86L147.92 -38.14L174.79 0H155.24L137.32 -27.1L119.27 0ZM212.65 1.69Q201.52 1.69 193.18 -3.15Q184.85 -8 180.25 -16.86Q175.66 -25.72 175.66 -37.61Q175.66 -49.58 180.25 -58.37Q184.85 -67.15 193.18 -72.03Q201.52 -76.9 212.65 -76.9Q223.77 -76.9 232.07 -72.03Q240.37 -67.15 244.96 -58.37Q249.55 -49.58 249.55 -37.61Q249.55 -25.72 244.96 -16.86Q240.37 -8 232.07 -3.15Q223.77 1.69 212.65 1.69ZM212.65 -12.9Q221.35 -12.9 226.13 -19.42Q230.9 -25.94 230.9 -37.61Q230.9 -49.21 226.13 -55.76Q221.35 -62.31 212.65 -62.31Q203.94 -62.31 199.13 -55.76Q194.31 -49.21 194.31 -37.61Q194.31 -25.94 199.13 -19.42Q203.94 -12.9 212.65 -12.9ZM279.49 0Q271.21 0 266.34 -4.23Q261.46 -8.45 261.46 -17.8V-100H279.49V-19.63Q279.49 -16.7 280.94 -15.34Q282.39 -13.97 285.1 -13.97H290.62V0ZM299.35 0V-75.21H317.38V0ZM299.01 -85.27V-101.21H317.72V-85.27ZM359.8 0Q348.59 0 343.31 -5.18Q338.03 -10.37 338.03 -21.52V-92.85H356.06V-23.27Q356.06 -17.97 358.34 -15.97Q360.62 -13.97 365.32 -13.97H375.92V0ZM326.25 -61.24V-75.21H375.92V-61.24ZM385.27 0V-100H403.3V-58L400.99 -58.06Q402.17 -64.54 405.52 -68.68Q408.87 -72.82 413.83 -74.86Q418.79 -76.9 424.7 -76.9Q433.01 -76.9 438.66 -73.28Q444.31 -69.66 447.2 -63.2Q450.08 -56.73 450.08 -48.37V0H432.06V-43.92Q432.06 -53.13 429 -57.69Q425.94 -62.25 419.24 -62.25Q411.92 -62.25 407.61 -57.49Q403.3 -52.73 403.3 -43.49V0ZM497.69 1.69Q486.45 1.69 478.18 -3.15Q469.92 -8 465.39 -16.86Q460.87 -25.72 460.87 -37.61Q460.87 -49.49 465.39 -58.28Q469.92 -67.07 478.1 -71.99Q486.28 -76.9 497.35 -76.9Q508.08 -76.9 516.14 -72.1Q524.2 -67.3 528.61 -58.28Q533.01 -49.27 533.01 -36.62V-32.59H479.58Q480.11 -22.65 484.97 -17.69Q489.83 -12.73 497.92 -12.73Q503.94 -12.73 507.93 -15.42Q511.92 -18.11 513.52 -23.07L531.94 -21.92Q528.93 -11.01 519.82 -4.66Q510.7 1.69 497.69 1.69ZM479.58 -44.7H514.31Q513.75 -53.86 509.14 -58.28Q504.54 -62.7 497.35 -62.7Q490.11 -62.7 485.39 -58.07Q480.68 -53.44 479.58 -44.7Z';
  const MARQUE = `<div class="marque"><canvas role="img" aria-label="Axolithe"></canvas>
    <svg viewBox="0 -100 538.6 100" overflow="visible" aria-hidden="true"><path fill="#eee8de" d="${TRACE}"/></svg></div>
    <div class="ligne" role="status"></div>
    <div class="dit"><div class="echec" role="alert"></div><div class="attente" role="status" hidden></div></div>`;
  /** Une animation jouée par la carte graphique, calée sur l'horloge commune (`debut`, ms depuis 1970). */
  function jouer(element, images, debut, duration) {
    const animation = element.animate?.(images, { duration, easing: 'ease-in-out', fill: 'forwards' });
    if (animation) animation.startTime = debut - performance.timeOrigin;
  }
  /**
   * La scène dans ce document, sous deux calques sans souris : derrière, le fond ; devant, le logo et le nom, la ligne,
   * l'échec. `o` : depart (ms depuis 1970), historique et sorte, court, fond, haut (la place laissée en haut, en px : la
   * barre que la page dessine), police (son adresse ici), faites, limite, et ce qu'elle dit : dessinee(quand),
   * montrer(morceaux), envol(debut), calme(), fin().
   */
  function poser(o = {}) {
    const reduit = matchMedia('(prefers-reduced-motion: reduce)').matches,
      court = Boolean(o.court),
      depart = Number.isFinite(o.depart) ? o.depart : horloge(),
      depuis = () => horloge() - depart,
      prevu = estimer(o.historique, court ? 'recharge' : o.sorte),
      faites = { ...o.faites };
    // Quand (ms depuis le départ) ; Infinity : pas encore.
    let utilisable = Infinity,
      envol = Infinity,
      rate = Infinity,
      presse = false,
      parti = false,
      finie = false,
      signalee = false,
      vus = '';
    const feuille = new CSSStyleSheet();
    feuille.replaceSync(STYLE);
    const calque = (nom, contenu = '') => {
      const hote = document.createElement('axolithe-scene'),
        racine = hote.attachShadow({ mode: 'closed' });
      // Sous la barre : la règle de la page passe devant celle du calque (:host).
      if (o.haut) hote.style.top = o.haut + 'px';
      hote.setAttribute('data-calque', nom);
      racine.adoptedStyleSheets = [feuille];
      racine.innerHTML = contenu;
      return { hote, trouver: selecteur => racine.querySelector(selecteur) };
    };
    const fond = calque('fond'),
      avant = calque('avant', MARQUE),
      [toile, mot, texte, raison, attente] = ['canvas', 'svg', '.ligne', '.echec', '.attente'].map(avant.trouver);
    if (o.fond) fond.hote.style.setProperty('--fond', o.fond);
    document.documentElement.append(fond.hote, avant.hote);
    const logo = reduit ? null : vivant(toile, prevu, court, () => ({ utilisable, rate }));
    // La police de la ligne (celle de la page, Geist Mono) : la scène se dit dessinée quand elle est là (au relais,
    // rien ne doit changer), une demi-seconde au plus.
    let police = null;
    if (o.police) {
      police = new FontFace('Axolithe Scene Mono', `url(${JSON.stringify(o.police)})`, { weight: '100 900' });
      document.fonts.add(police);
    }
    Promise.race([police?.load().catch(() => {}), new Promise(fait => setTimeout(fait, 500))]).then(() =>
      requestAnimationFrame(() => requestAnimationFrame(signaler)),
    );
    // Une vue cachée ne dessine rien : dite dessinée quand même.
    setTimeout(signaler, 1200);
    function signaler() {
      if (signalee || finie) return;
      signalee = true;
      o.dessinee?.(depuis());
    }
    /** `faire` à l'instant `t` (ms depuis le départ) de l'horloge commune, ou tout de suite s'il est passé. */
    const quandOn = (t, faire) => setTimeout(faire, Math.max(0, t - depuis()));
    if (o.limite) quandOn(LIMITE, () => scene.utilisable());
    // Les morceaux de l'accueil qui peuvent se montrer (dansLaPage : data-montre) : vus à chaque image, et à chaque
    // instant où cela change, même sans image (une vue cachée).
    function regarderMontres(t = depuis()) {
      const liste = finie ? MONTRES : montres(t, prevu, utilisable, envol, presse);
      if (liste.join(' ') === vus) return;
      vus = liste.join(' ');
      o.montrer?.(liste);
    }
    quandOn(prevu.utilisable - SEUIL, () => regarderMontres());

    /** Le logo s'efface sur place, puis le fond : joué par la carte graphique. */
    function partir() {
      // (Une minuterie peut sonner un rien trop tôt.)
      if (parti || finie || depuis() < envol - 2) return;
      parti = true;
      const debut = depart + envol,
        efface = presse ? EFFACE_PRESSE : EFFACE;
      jouer(avant.hote, [{ opacity: 1, transform: 'none' }, { opacity: 0, transform: 'scale(.96)' }], debut, efface);
      jouer(fond.hote, [{ opacity: 1 }, { opacity: 0 }], debut + FOND.retard, FOND.duree);
      o.envol?.(debut);
      quandOn(envol + efface, () => o.calme?.());
      for (const delai of [SAISIE, RECENTES, SAISIE + EXEMPLE]) quandOn(envol + delai, () => regarderMontres());
      // (Finie, elle laisse tout se montrer : pas avant l'heure de l'exemple.)
      quandOn(envol + Math.max(FOND.retard + FOND.duree, SAISIE + EXEMPLE), terminer);
    }
    function terminer() {
      if (finie) return;
      finie = true;
      fond.hote.remove();
      avant.hote.remove();
      regarderMontres();
      o.fin?.();
    }
    let taillee = 0;
    /** Le logo et le nom à la taille de la fenêtre. */
    function tailler() {
      const taille = TAILLE * Math.min(1, (innerWidth - MARGE) / (TAILLE + MOT.ecart + MOT.largeur)),
        a = px => (px * taille) / TAILLE + 'px';
      if (taille === taillee) return taille;
      taillee = taille;
      Object.assign(mot.style, { width: a(MOT.largeur), height: a(MOT.hauteur), marginLeft: a(MOT.ecart) });
      if (reduit) {
        const axo = new AXO.Axo({ uni: true });
        axo.calme = true;
        AXO.peindre(toile, taille, axo.pose('repos', 0.1));
      }
      return taille;
    }
    function dessiner(t) {
      const taille = tailler();
      regarderMontres(t);
      if (logo) {
        const part = nomDe(logo(t, taille), prevu, Math.min(utilisable, rate), court),
          bord = part * 118;
        mot.style.maskImage = part >= 1 ? 'none' : `linear-gradient(90deg, #000 ${bord - 17}%, transparent ${bord}%)`;
      }
      const dite = rate < Infinity || !attente.hidden ? { opacite: 0 } : ligne(t, prevu, { ...faites, utilisable });
      if (dite.etape && texte.textContent !== LIGNES[dite.etape]) texte.textContent = LIGNES[dite.etape];
      texte.style.opacity = dite.opacite;
      partir();
    }
    // Chaque image à l'heure de l'image (le même instant dans chaque vue de la fenêtre), pas à celle où la page a pu
    // la calculer.
    const image = moment => {
      const t = performance.timeOrigin + moment - depart;
      if (finie || t > rate + GESTE) return;
      dessiner(t);
      requestAnimationFrame(image);
    };
    const scene = {
      prevu,
      /** Une étape faite (ms depuis le départ) : le serveur répond, la page est dessinée. */
      etape(nom, quand = depuis()) {
        if (ETAPES.includes(nom) && Number.isFinite(Number(quand)) && !Number.isFinite(faites[nom]))
          faites[nom] = Number(quand);
      },
      /** La page utilisable : le logo finit, puis part (envolDe). Vrai la première fois. */
      utilisable() {
        if (utilisable < Infinity || rate < Infinity || finie) return false;
        utilisable = depuis();
        envol = reduit || presse ? utilisable : envolDe(utilisable, prevu, court);
        regarderMontres();
        quandOn(envol, partir);
        return true;
      },
      /** Une touche, un clic : la scène ne fait plus rien attendre, l'accueil vient en entier dès qu'il est là. */
      presser() {
        if (presse || finie || rate < Infinity) return;
        presse = true;
        if (utilisable < Infinity) envol = Math.min(envol, depuis());
        partir();
        regarderMontres();
      },
      /** Une page qui ne pose pas la scène (l'écran de démarrage) : le logo s'efface tout de suite. */
      effacer() {
        if (utilisable < Infinity || rate < Infinity || finie) return;
        utilisable = envol = depuis();
        partir();
      },
      /** Le serveur n'a pas démarré : la raison s'écrit sous le logo, qui fait son geste, puis reste. */
      echec(dite) {
        if (rate === Infinity) rate = depuis();
        raison.textContent = String(dite ?? '');
      },
      /**
       * Ce qu'on attend, sous le logo, à la place de la ligne : `mot` ; `part`, où ça en est (null : ça ne se mesure pas ; absent :
       * rien n'avance) ; `gestes` : [{ mot, faire }]. Sans rien : plus rien n'est attendu.
       */
      attend({ mot = '', part, gestes = [] } = {}) {
        attente.hidden = !mot && !gestes.length;
        const dits = mot + '|' + (part === undefined ? '' : 'trait') + '|' + gestes.map(geste => geste.mot).join('|');
        // (Les boutons ne sont refaits que quand ils changent : un bouton visé reste sous la souris.)
        if (attente.dataset.dits !== dits) {
          const faire = (balise, traits = {}) => Object.assign(document.createElement(balise), traits),
            boutons = faire('div'),
            memes = attente.dataset.gestes === gestes.map(geste => geste.mot).join('|') && attente.querySelector('div');
          boutons.append(...gestes.map(geste => faire('button', { type: 'button', textContent: geste.mot, onclick: geste.faire })));
          attente.replaceChildren(...[mot && faire('p', { textContent: mot }), part !== undefined && faire('i'), gestes.length && (memes || boutons)].filter(Boolean));
          attente.dataset.dits = dits;
          attente.dataset.gestes = gestes.map(geste => geste.mot).join('|');
        }
        const trait = attente.querySelector('i');
        if (!trait) return;
        trait.toggleAttribute('data-glisse', part === null);
        if (part === null) trait.style.removeProperty('--part');
        else trait.style.setProperty('--part', (part * 100).toFixed(1) + '%');
      },
      /** « Réessayer » : le logo repart, la raison s'efface. */
      repartir() {
        rate = Infinity;
        raison.textContent = '';
        requestAnimationFrame(image);
      },
      fond(couleur) {
        fond.hote.style.setProperty('--fond', couleur);
      },
      get finie() {
        return finie;
      },
    };
    dessiner(depuis());
    requestAnimationFrame(image);
    return scene;
  }

  // ---------------------------------------------------------------- dans la page d'Axolithe (mod.rs)
  /** `faire(x)` dès que `trouver()` rend quelque chose, pendant que la page se lit. */
  function quand(trouver, faire) {
    const trouve = trouver();
    if (trouve) return void faire(trouve);
    const regard = new MutationObserver(() => {
      const vu = trouver();
      if (!vu) return;
      regard.disconnect();
      faire(vu);
    });
    regard.observe(document, { childList: true, subtree: true });
  }
  const mots = dits => String(dits ?? '').split(/\s+/);
  /** Utilisable : la barre, la capsule, le fil et la saisie sont là, ou la page s'est dite prête (data-ready). */
  const estUtilisable = (pret, ready) => ready === 'true' || UTILES.every(piece => mots(pret).includes(piece));
  /**
   * Posée par la fenêtre dans la page d'Axolithe, à sa création (`o` : ce que la fenêtre sait au lancement). Dès la
   * première image, la même scène que l'écran de démarrage, à la même horloge ; elle le dit à la fenêtre par le titre
   * (« scène » : dessinée, l'écran de démarrage se ferme ; « utilisable »). Les morceaux de l'accueil attendent d'être
   * prêts et que la scène les montre (`data-scene`, `data-montre` sur <html>, public/chat/accueil.css) ; `data-scene`
   * vaut « fin » quand le logo est parti (public/page/demarrage.mjs y attend pour le travail lourd). Rechargée (F5,
   * après une mise à jour), la même scène en court, à son horloge à elle. Une page qui ne la reçoit pas (sans
   * `<meta name="axolithe-scene">`, d'avant la 0.6.601) reste comme avant.
   */
  function dansLaPage(o = {}) {
    if (location.hostname !== '127.0.0.1') return;
    const CLE = 'axolithe-scene',
      SALLE = 'axolithe-scene-salle',
      lire = cle => {
        try {
          return sessionStorage.getItem(cle);
        } catch {
          return null;
        }
      },
      ecrire = (cle, valeur) => {
        try {
          sessionStorage.setItem(cle, valeur);
        } catch {
          // (Sans stockage : chaque page reprend la scène entière.)
        }
      },
      dire = (cle, dits) => globalThis.axolitheDire?.(cle, dits);
    // Déjà dessinée dans cet onglet depuis ce lancement : une page rechargée.
    const court = lire(CLE) === String(o.depart);
    let gardee = null;
    try {
      gardee = JSON.parse(lire(SALLE) || 'null');
    } catch {
      gardee = null;
    }
    const salle = court ? gardee?.salle : o.salle,
      fond = (court && gardee?.fond) || o.fond,
      depart = court ? performance.timeOrigin : o.depart;
    // Avant toute image : <html> marqué, dans la salle enregistrée (son fond et les coins du cadre, dès le début).
    quand(
      () => document.documentElement,
      racine => {
        racine.dataset.scene = court ? 'court' : 'lancement';
        racine.dataset.montre = '';
        if (salle) racine.dataset.room = salle;
      },
    );
    quand(
      () => document.body,
      () => {
        const racine = document.documentElement;
        const sans = () => {
          delete racine.dataset.scene;
          delete racine.dataset.montre;
        };
        if (!document.querySelector('meta[name="axolithe-scene"]')) return void sans();
        let pretes = false,
          regard = null,
          scene = null;
        // Ce qui a été montré, et quand (repères « axolithe:montre-… », pour les mesures et la vérification).
        const dejaMontres = new Set();
        // La salle de la page, gardée pour la scène en court d'une page rechargée (elle a pu en changer depuis le
        // lancement), à chacun de ses changements.
        const garderSalle = () => {
          const couleur = getComputedStyle(racine).getPropertyValue('--room-bg').trim().toLowerCase();
          if (racine.dataset.room && /^#[0-9a-f]{6}$/.test(couleur))
            ecrire(SALLE, JSON.stringify({ salle: racine.dataset.room, fond: couleur }));
        };
        new MutationObserver(garderSalle).observe(racine, { attributes: true, attributeFilter: ['data-room'] });
        garderSalle();
        // Une touche, un clic avant la fin : plus rien n'attend. La touche s'écrit dans la saisie, même encore cachée
        // (la page garde ce qui y est écrit avant qu'elle soit prête : `ecritAuDepart`), sauf si un autre a le clavier.
        const presser = geste => {
          if (geste.type === 'keydown' && geste.key !== 'Tab' && document.activeElement === document.body)
            document.getElementById('prompt')?.focus({ preventScroll: true });
          scene?.presser();
        };
        addEventListener('keydown', presser, { capture: true, passive: true });
        addEventListener('pointerdown', presser, { capture: true, passive: true });
        // La scène partie, et tous les morceaux là : la page redevient la page de tous les jours.
        const nettoyer = () => {
          if (!scene?.finie || !pretes) return;
          regard?.disconnect();
          removeEventListener('keydown', presser, { capture: true });
          removeEventListener('pointerdown', presser, { capture: true });
          sans();
        };
        try {
          scene = poser({
            ...o,
            depart,
            court,
            fond,
            // La barre de la fenêtre, dessinée par la page au-dessus de la scène (public/fenetre/fenetre.mjs).
            haut: o.barre,
            police: '/fonts/GeistMono-latin.woff2',
            // Le serveur a répondu avant que la page soit demandée.
            faites: { serveur: court ? 0 : Math.max(0, performance.timeOrigin - o.depart) },
            limite: true,
            dessinee: moment => {
              ecrire(CLE, String(o.depart));
              scene?.etape('page', moment);
              performance.mark?.('axolithe:scene');
              dire('scene', 'scène');
            },
            montrer: liste => {
              for (const morceau of liste)
                if (!dejaMontres.has(morceau)) dejaMontres.add(morceau), performance.mark?.('axolithe:montre-' + morceau);
              if (racine.dataset.scene) racine.dataset.montre = liste.join(' ');
            },
            // Le repère du départ à son heure prévue, celle du fondu joué par la carte graphique.
            envol: debut =>
              performance.mark?.('axolithe:envol', { startTime: Math.max(0, debut - performance.timeOrigin) }),
            calme: () => {
              if (racine.dataset.scene) racine.dataset.scene = 'fin';
            },
            fin: () => nettoyer(),
          });
        } catch (erreur) {
          // Jamais un accueil caché pour une scène qui n'a pas pu se poser.
          sans();
          throw erreur;
        }
        const regarder = () => {
          const { pret, ready } = racine.dataset;
          if (estUtilisable(pret, ready) && scene.utilisable()) {
            performance.mark?.('axolithe:utilisable');
            dire('utilisable', 'utilisable');
          }
          pretes = ready === 'true' || PIECES.every(piece => mots(pret).includes(piece));
          nettoyer();
        };
        regard = new MutationObserver(regarder);
        regard.observe(racine, { attributes: true, attributeFilter: ['data-pret', 'data-ready'] });
        regarder();
      },
    );
  }

  // (Pour les essais : tests/ouverture.mjs.)
  const calculs = { estimer, avancee, envolDe, nomDe, montres, ligne, vivant, estUtilisable };
  const reglages = { FIN, FIN_COURTE, POSE, LONG, NOM, NOM_TOT, EFFACE, SAISIE, RECENTES, EXEMPLE, SEUIL, RETARD, FONDU, ATTENTE, DEBUT_COURT, PAS, TRAINE, PRUDENT };
  globalThis.axolitheScene = { poser, dansLaPage, calculs, reglages };
})();
