/**
 * L'ouverture d'Axolithe : le logo devient l'accueil. Ce qu'elle montre à chaque instant est dans film.js ; ici, elle est posée, et suit le
 * démarrage. À deux endroits, sur une seule horloge (le lancement du programme, donné par la fenêtre) :
 * - dans l'écran de démarrage (index.html), dès sa première image ;
 * - dans la page d'Axolithe (mod.rs, script d'initialisation : dansLaPage), dès sa première image, sous la barre de 40 px
 *   que la page dessine (`haut`) : au même instant, elle y est identique à celle de l'écran de démarrage, qui se ferme
 *   alors sans que rien ne change (le relais).
 *
 * Rien n'attend le film : la page est déjà là, derrière. Une touche, un clic y passe tout de suite (presser). Il avance à l'horloge,
 * jamais à l'image : une page occupée en montre moins, elle ne le rallonge pas.
 */
(() => {
  'use strict';
  if (globalThis.axolitheScene) return;
  const { ETAPES, PIECES, POSE, SAISIE, RECENTES, EXEMPLE, ouvertureDe, lumiere, piece, nuit, montres, ligne } = globalThis.axolitheFilm;

  // ---------------------------------------------------------------- les réglages, chacun en un seul endroit
  // Sans film (une touche, « moins d'animations », une page qui ne pose pas la scène) : le logo s'efface sur place.
  const EFFACE = 340;
  const EFFACE_PRESSE = 100;
  // Une page jamais utilisable (une erreur) : la scène part quand même.
  const LIMITE = 30000;
  // Pendant l'attente, le processeur est au serveur et à la page : 30 images par seconde.
  const REPOS = 33;
  // Avant tant, une récente n'est pas encore partie : sa place se relit, les récentes arrivent parfois juste après la saisie.
  const RELIRE = 140;
  // Les morceaux de l'accueil (public/app.js, data-pret) : utilisable dès les quatre premiers. La scène dit lesquels
  // peuvent se montrer (data-montre), et quand l'exemple de la saisie peut s'écrire (« exemple »).
  const MORCEAUX = ['barre', 'capsule', 'fil', 'saisie', 'recentes'];
  const UTILES = MORCEAUX.slice(0, 4);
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

  // ---------------------------------------------------------------- la scène dans une page
  const STYLE = `
    :host { all: initial; position: fixed; inset: 0; display: block; overflow: hidden; pointer-events: none; contain: strict; }
    :host([data-calque='fond']) { z-index: -1; }
    :host([data-calque='avant']) { z-index: 2147483646; }
    .nuit, .voile { position: absolute; inset: 0; background: var(--fond, #0c0b0e); will-change: opacity, transform; }
    /* La lumière du fond sort du logo : un trou dans le voile, qui grandit. */
    .voile { background: radial-gradient(circle, color-mix(in srgb, var(--fond, #0c0b0e) 25%, transparent), color-mix(in srgb, var(--fond, #0c0b0e) 50%, transparent) 70px,
      color-mix(in srgb, var(--fond, #0c0b0e) 86%, transparent) 170px, var(--fond, #0c0b0e) 270px); }
    .marque { position: absolute; left: 50%; top: 50%; }
    .marque i { position: absolute; left: 0; top: 0; box-sizing: border-box; will-change: transform, width, height; }
    /* Une étape qui tarde ; l'échec, puis ce qu'on attend : du même dessin que la mise à jour dans la page, une phrase, un trait fin, des
       gestes en toutes lettres. */
    .ligne, .dit { position: absolute; top: calc(50% + 94px); left: 50%; width: min(520px, calc(100% - 32px)); transform: translateX(-50%); color: #c2beb6;
      text-align: center; font: 400 14.5px/20px Geist, 'Segoe UI', system-ui, sans-serif; font-variant-numeric: tabular-nums; }
    .ligne { opacity: 0; }
    .echec { color: #eee8de; text-wrap: balance; }
    .attente p { margin: 0; text-wrap: balance; }
    .attente i { position: relative; display: block; overflow: hidden; width: 236px; height: 2px; margin: 12px auto 0; background: rgba(238, 232, 222, .12); }
    .attente i::after { content: ''; position: absolute; inset: 0 auto 0 0; width: var(--part); background: #eee8de; transition: width .3s; }
    .attente div { display: flex; justify-content: center; gap: 18px; margin-top: 12px; }
    .attente button { padding: 0; border: 0; background: none; color: #c2beb6; font: 500 14px/24px Geist, 'Segoe UI', system-ui, sans-serif;
      cursor: pointer; pointer-events: auto; }
    .attente button:hover, .attente button:focus-visible { color: #eee8de; text-decoration: underline; text-underline-offset: 5px; outline: none; }
  `;
  const MARQUE = `<div class="marque" role="img" aria-label="Axolithe">${'<i></i>'.repeat(PIECES.length)}</div>
    <div class="ligne" role="status"></div>
    <div class="dit"><div class="echec" role="alert"></div><div class="attente" role="status" hidden></div></div>`;
  const px = v => v.toFixed(2) + 'px';
  /** Une pièce du film (film.js), dans son élément. */
  function habiller({ style }, p) {
    const couleur = p.couleur.join();
    style.transform = `translate(${px(p.x)}, ${px(p.y)})`;
    style.width = px(p.l);
    style.height = px(p.h);
    style.borderRadius = p.coins.map(px).join(' ');
    style.background = p.plein ? `rgb(${couleur})` : `rgba(9, 9, 8, ${p.verre.toFixed(3)})`;
    style.boxShadow = p.bord ? `inset 0 0 0 ${px(p.trait)} rgba(${couleur}, ${p.bord.toFixed(3)})` : 'none';
    style.opacity = p.vu;
  }

  /**
   * La scène dans ce document, sous deux calques sans souris : derrière la page, la nuit ; devant, le logo, la ligne, l'échec.
   * `o` : depart (ms depuis 1970), historique et sorte, court, fond, haut (la place laissée en haut, en px : la barre que la page
   * dessine), faites, limite, `places()` (où sont la case et les récentes, dans la fenêtre : { x, y, l, h, rayon } ou rien), et ce
   * qu'elle dit : dessinee(quand), montrer(morceaux), envol(debut), calme(), fin().
   */
  function poser(o = {}) {
    const reduit = matchMedia('(prefers-reduced-motion: reduce)').matches,
      court = Boolean(o.court),
      depart = Number.isFinite(o.depart) ? o.depart : horloge(),
      depuis = () => horloge() - depart,
      prevu = estimer(o.historique, court ? 'recharge' : o.sorte),
      faites = { ...o.faites };
    // Quand (ms depuis le départ) ; Infinity : pas encore. `presse` : rien n'attend plus ; `ouvre` : le film est commencé.
    let envol = Infinity,
      reprise = 0,
      presse = reduit,
      ouvre = false,
      parti = false,
      finie = false,
      rate = false,
      signalee = false,
      vus = '',
      places = [];
    const feuille = new CSSStyleSheet();
    feuille.replaceSync(STYLE);
    const calque = (nom, contenu) => {
      const hote = document.createElement('axolithe-scene'),
        racine = hote.attachShadow({ mode: 'closed' });
      // Sous la barre : la règle de la page passe devant celle du calque (:host).
      if (o.haut) hote.style.top = o.haut + 'px';
      hote.setAttribute('data-calque', nom);
      racine.adoptedStyleSheets = [feuille];
      racine.innerHTML = contenu;
      if (o.fond) hote.style.setProperty('--fond', o.fond);
      return { hote, trouver: selecteur => racine.querySelector(selecteur) };
    };
    const fond = calque('fond', '<div class="voile"></div><div class="nuit"></div>'),
      avant = calque('avant', MARQUE),
      [voile, obscur] = ['.voile', '.nuit'].map(fond.trouver),
      [marque, texte, raison, attente] = ['.marque', '.ligne', '.echec', '.attente'].map(avant.trouver);
    document.documentElement.append(fond.hote, avant.hote);
    // (Une vue cachée ne dessine rien : dite dessinée quand même.)
    requestAnimationFrame(() => requestAnimationFrame(signaler));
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
    function regarderMontres() {
      const liste = montres(finie ? Infinity : depuis() - envol, presse);
      if (liste.join(' ') === vus) return;
      vus = liste.join(' ');
      o.montrer?.(liste);
    }

    /** Le logo s'ouvre ; sans le film, il s'efface sur place, et la nuit avec lui. */
    function partir() {
      // (Une minuterie peut sonner un rien trop tôt.)
      if (parti || finie || depuis() < envol - 2) return;
      parti = true;
      o.envol?.(depart + envol);
      ouvre = !presse;
      if (ouvre) {
        for (const quand of [SAISIE, RECENTES, EXEMPLE]) quandOn(envol + quand, regarderMontres);
        quandOn(envol + POSE, terminer);
      } else effacer(EFFACE_PRESSE);
      regarderMontres();
    }
    /** Joué par la carte graphique : la page, qui travaille peut-être encore, ne le retient pas. */
    function effacer(duration) {
      for (const { hote } of [avant, fond]) hote.animate?.([{ opacity: 1 }, { opacity: 0 }], { duration, easing: 'ease-in-out', fill: 'forwards' });
      setTimeout(terminer, duration);
    }
    function terminer() {
      if (finie) return;
      finie = true;
      fond.hote.remove();
      avant.hote.remove();
      regarderMontres();
      o.calme?.();
      o.fin?.();
    }
    function dessiner(t) {
      partir();
      const ouverte = ouvre ? Math.max(0, t - envol) : 0,
        [large, haut] = [innerWidth / 2, (innerHeight - (o.haut ?? 0)) / 2];
      if (ouverte && ouverte < RELIRE)
        places = (o.places?.() ?? []).map(place => place && { ...place, x: place.x - large, y: place.y - (o.haut ?? 0) - haut });
      [...marque.children].forEach((element, i) => habiller(element, piece(i, ouverte, places[i], lumiere(i, t, faites, reduit))));
      const lumieres = nuit(ouverte);
      obscur.style.opacity = lumieres.nuit;
      voile.style.transform = `scale(${lumieres.echelle.toFixed(3)})`;
      voile.style.opacity = lumieres.voile;
      const dite = rate || !attente.hidden ? { mot: '', opacite: 0 } : ligne(t - reprise, prevu, Object.fromEntries(Object.entries(faites).map(([etape, quand]) => [etape, quand - reprise])));
      if (dite.mot && texte.textContent !== dite.mot) texte.textContent = dite.mot;
      texte.style.opacity = dite.opacite;
      regarderMontres();
    }
    // Chaque image à l'heure de l'image (le même instant dans chaque vue de la fenêtre), pas à celle où la page a pu
    // la calculer.
    const image = moment => {
      if (finie) return;
      dessiner(performance.timeOrigin + moment - depart);
      if (depuis() < envol - REPOS) setTimeout(() => requestAnimationFrame(image), REPOS / 2);
      else requestAnimationFrame(image);
    };
    const scene = {
      prevu,
      /** Une étape faite (ms depuis le départ) : le serveur répond, la page est dessinée. */
      etape(nom, quand = depuis()) {
        if (ETAPES.includes(nom) && Number.isFinite(Number(quand)) && !Number.isFinite(faites[nom]))
          faites[nom] = Number(quand);
      },
      /** La page utilisable : le logo finit de s'allumer, puis s'ouvre. Vrai la première fois. */
      utilisable() {
        if (envol < Infinity || rate || finie) return false;
        faites.utilisable = depuis();
        envol = presse ? faites.utilisable : ouvertureDe(faites.utilisable, court);
        quandOn(envol, partir);
        return true;
      },
      /** Une touche, un clic : la scène ne fait plus rien attendre, l'accueil vient en entier dès qu'il est là. */
      presser() {
        if (presse || finie || rate) return;
        presse = true;
        // (Déjà ouvert : ce qui restait du film s'efface où il en est.)
        if (parti) {
          regarderMontres();
          effacer(EFFACE_PRESSE);
        } else if (envol < Infinity) {
          envol = Math.min(envol, depuis());
          partir();
        }
      },
      /** Une page qui ne pose pas la scène (l'écran de démarrage) : le logo s'efface tout de suite. */
      effacer() {
        if (envol < Infinity || rate || finie) return;
        faites.utilisable = depuis();
        effacer(EFFACE);
      },
      /** Le serveur n'a pas démarré : la raison s'écrit sous le logo, et sa branchie bat toujours. */
      echec(dite) {
        rate = true;
        raison.textContent = String(dite ?? '');
      },
      /**
       * Ce qu'on attend, sous le logo, à la place de la ligne : `mot` ; `part`, où ça en est (absente : ça ne se mesure pas, la
       * branchie qui bat suffit) ; `gestes` : [{ mot, faire }]. Sans rien : plus rien n'est attendu.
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
        attente.querySelector('i')?.style.setProperty('--part', (part * 100).toFixed(1) + '%');
      },
      /** « Réessayer » : tout recommence, la raison s'efface. */
      repartir() {
        rate = false;
        reprise = depuis();
        raison.textContent = '';
      },
      fond(couleur) {
        for (const { hote } of [fond, avant]) hote.style.setProperty('--fond', couleur);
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
  const estUtilisable = (pret, ready) => ready === 'true' || UTILES.every(morceau => mots(pret).includes(morceau));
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
        // Où vont les pièces du logo : la case où l'on écrit (au premier lancement, la carte à sa place), puis les récentes déjà là.
        const ou = element => {
            const r = element?.checkVisibility() && element.getBoundingClientRect();
            return r?.width ? { x: r.left, y: r.top, l: r.width, h: r.height, rayon: parseFloat(getComputedStyle(element).borderTopLeftRadius) || 0 } : null;
          },
          places = () => [
            ou(document.querySelector('.composer')) ?? ou(document.querySelector('#welcome > :first-child')),
            ...(mots(racine.dataset.pret).includes('recentes') ? [...document.querySelectorAll('.resume-item')].slice(0, 3).map(ou) : []),
          ];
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
            places,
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
          pretes = ready === 'true' || MORCEAUX.every(morceau => mots(pret).includes(morceau));
          nettoyer();
        };
        regard = new MutationObserver(regarder);
        regard.observe(racine, { attributes: true, attributeFilter: ['data-pret', 'data-ready'] });
        regarder();
      },
    );
  }

  // (`estimer`, `estUtilisable` : pour les essais, tests/ouverture.mjs.)
  globalThis.axolitheScene = { poser, dansLaPage, estimer, estUtilisable, PRUDENT };
})();
