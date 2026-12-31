/*
 * L'agent essaie sa maquette (`preview`, `try`) : il clique, écrit, choisit, et apprend ce que chaque geste a changé. Une pièce de
 * `sonde.js`, que copie.rs n'y met, avec les quatre autres de ce dossier, que dans le cadre caché où il essaie : la maquette que
 * l'utilisateur regarde n'en a rien.
 *   { quoi: 'action', demande, faits }              ce qu'un geste a changé : une réponse par geste, dans l'ordre
 *   { quoi: 'apres', demande, releve, image, … }    après le dernier : les défauts qui n'y étaient pas, et l'image si on la veut
 */
({ dire, defauts, erreurs, fenetres, finir, photo, ligneDe }) => {
  const temps = (null /* temps */)(),
    regard = (null /* regard */)({ fenetres, ligneDe }),
    cherche = (null /* chercher */)({ regard, temps, finir }),
    mains = (null /* mains */)({ regard, lignee: cherche.lignee }),
    { regarder, comparer, faitsDe, serre, estChamp, valeurDe, ligne, nom, nomme, BOUTON, CASE } = regard,
    { plat, designes, lignee, viser, parmi, trouver, trouverChamp } = cherche;

  // Ce qu'un geste fait sans que la page le montre : noté ici pendant qu'il se joue.
  let hors = [],
    reclames = [];
  const noter = (genre, valeur = '') => void hors.push({ genre, valeur });
  addEventListener('invalid', evenement => reclames.push(evenement), true);
  for (const [ou, quoi] of [[window, 'prompt'], [window, 'print'], [window, 'open'], [Element.prototype, 'requestFullscreen'], [HTMLInputElement.prototype, 'showPicker']])
    ou[quoi] = () => (noter('ferme', `${quoi}()`), quoi === 'requestFullscreen' ? Promise.resolve() : null);
  for (const [Genre, quoi] of [[window.HTMLMediaElement, 'play'], [window.AudioScheduledSourceNode, 'start']]) {
    const jouerVraiment = Genre?.prototype[quoi];
    if (jouerVraiment)
      Genre.prototype[quoi] = function (...choix) {
        noter('son');
        return jouerVraiment.apply(this, choix);
      };
  }
  const clicVrai = HTMLElement.prototype.click;
  HTMLElement.prototype.click = function () {
    if (this.matches('a[download]')) noter('ferme', 'a download');
    else clicVrai.call(this);
  };
  // (`mailto:`, `tel:` : un autre programme, qu'une maquette ne peut pas ouvrir.)
  addEventListener('click', evenement => {
    const lien = evenement.composedPath().find(el => el.localName === 'a' && el.href);
    if (evenement.defaultPrevented || !lien || /^(https?|javascript):/.test(lien.protocol)) return;
    evenement.preventDefault();
    noter('lien', lien.getAttribute('href'));
  });
  // Un geste vient de la faire repartir, ou de la quitter.
  let sEnVa = false;
  addEventListener('beforeunload', () => (sEnVa = true), true);
  // Un défilement doux prendrait du vrai temps.
  for (const [ou, gestes] of [[window, ['scroll', 'scrollTo', 'scrollBy']], [Element.prototype, ['scroll', 'scrollTo', 'scrollBy', 'scrollIntoView']]])
    for (const quoi of gestes) {
      const defiler = ou[quoi];
      ou[quoi] = function (choix, ...suite) {
        return defiler.call(this, ...(choix && typeof choix === 'object' ? [{ ...choix, behavior: 'instant' }] : arguments.length ? [choix, ...suite] : []));
      };
    }
  const sansDouceur = new CSSStyleSheet();
  sansDouceur.replaceSync('*{scroll-behavior:auto!important}');
  document.adoptedStyleSheets.push(sansDouceur);

  /** Les animations à leur fin ; celles qui ne finissent pas, arrêtées : elles ne répondent à personne. Rend ce qui bougeait. */
  function calmer() {
    const vives = document.getAnimations().filter(({ playState }) => playState === 'running');
    finir();
    for (const animation of vives) if (animation.playState === 'running') animation.pause();
    return vives.map(({ effect }) => effect?.target).filter(Boolean);
  }
  const tousDe = change => Object.values(change).flat(),
    erreursDites = new Set();

  /**
   * Joue `geste`, et rend ce qu'il a changé. « Rien n'a changé » ne se dit que si rien n'a bougé, et une horloge qui tourne ne répond
   * pas au clic : pendant un geste, les minuteries de la page se taisent.
   *   1. Avant, trois secondes d'elle seule : ce qui y bouge déjà, et ses minuteries qui sonnent souvent.
   *   2. Le geste, et les seules minuteries qu'il a posées : trois secondes, davantage tant que rien n'a changé.
   *   3. Celles qui sonnaient souvent sans toucher à ce qui change là : elles dessinent ce que le geste a décidé (un jeu).
   *   4. Rien encore : les autres. Ce qu'elles changent vient sans doute d'elles, et c'est dit ainsi (`seul`).
   * `vise` : le champ dont la valeur est dite à part. `attente` : seulement du temps qui passe, toutes minuteries comprises.
   */
  async function jouer(geste, { vise = null, attente = 0 } = {}) {
    calmer();
    let avant = regarder();
    const connus = new Set(),
      souvent = new Set(),
      retenir = change => tousDe(change).forEach(({ el, chemin }) => connus.add(el).add(chemin)),
      parentDe = chemin => chemin.replace(/[^/]*$/, '*');
    /** Ce qui ne se laisse pas lire : un dessin qui bouge, un bloc où la page pose et ôte des éléments sans arrêt. */
    let agite = null;
    if (!attente && temps.posees().length) {
      const anciens = new WeakSet(regard.tous('*'));
      temps.sonnees.clear();
      // (En deux fois : ce qui tourne en rond, un tour juste, aurait l'air de n'avoir pas bougé.)
      for (const ms of [1100, 1900]) {
        await temps.avancer(ms);
        calmer();
        const apres = regarder(),
          change = comparer(avant, apres);
        retenir(change);
        agite ??= change.dessin[0]?.el;
        for (const { el, chemin } of tousDe(change))
          if (!anciens.has(el) || !el.isConnected) {
            connus.add(parentDe(chemin));
            agite ??= el.parentElement;
          }
        avant = apres;
      }
      for (const [source, fois] of temps.sonnees) if (fois > 2) souvent.add(source);
    }
    [hors, reclames] = [[], []];
    regard.oublier();
    const depart = temps.dernier(),
      siennes = temps.posees().length > 0 && !attente,
      erreursAvant = erreurs.length,
      fenetresAvant = new Set(fenetres.keys());
    if (!attente) temps.taire(({ id }) => id <= depart);

    let vu = avant,
      vuA = 0,
      anime = null;
    const passages = [];
    async function regardDeplus() {
      const [bouge] = calmer();
      if (bouge) {
        anime ??= bouge;
        await temps.deuxImages();
      }
      vu = regarder();
      vuA = temps.maintenant();
      passages.push(vu);
    }
    geste();
    await temps.souffler();
    await temps.deuxImages();
    await regardDeplus();
    // (Pas à chaque image d'une animation : les premières, puis deux fois par seconde.)
    const suivre = ms => temps.avancer(ms, () => (passages.length < 6 || temps.maintenant() - vuA > 500 ? regardDeplus() : null)),
      attendues = () => temps.posees(depart).filter(({ chaque, image }) => !chaque && !image);
    if (attente) await suivre(attente);
    else if (temps.posees(depart).length) {
      await suivre(attendues().length ? 3000 : 1000);
      if (attendues().length && !tousDe(comparer(avant, vu)).length) await suivre(Math.min(15_000, 10 + Math.max(...attendues().map(({ a }) => a - temps.maintenant()))));
    }
    await regardDeplus();
    const touche = [...regard.touches()].find(el => el.isConnected && el !== document.body),
      change = comparer(avant, vu),
      faits = [...faitsDe(change, vise), ...faitsPasses(avant, passages, vu)];
    retenir(change);
    /** Une seconde de plus, sans `muettes` : ce qui change encore, hors de ce qui bougeait déjà et de ce que le geste a changé. */
    async function ensuite(muettes) {
      temps.taire(muettes);
      await temps.avancer(1000);
      calmer();
      const neufs = vus => new Map([...vus].filter(([el, { chemin }]) => ![el, chemin, parentDe(chemin)].some(un => connus.has(un)))),
        la = regarder();
      regard.touches();
      return faitsDe(comparer(neufs(vu), neufs(la)), vise);
    }
    if (siennes && souvent.size) faits.push(...(await ensuite(({ id, source }) => id <= depart && !souvent.has(source))));
    faits.unshift(...faitsHors(erreursAvant, fenetresAvant));
    if (!faits.length && anime) faits.push({ genre: 'anime', texte: nomme(anime), ligne: ligne(anime) });
    // (Un éclair rouge, puis plus rien : à aucun des deux bouts non plus.)
    const [eclair] = faits.length ? [] : passages.flatMap(passage => tousDe(comparer(avant, passage))).filter(({ el }) => el !== vise || !estChamp(el));
    if (eclair) faits.push({ genre: 'eclair', texte: nomme(eclair.el), ligne: ligne(eclair.el) });
    if (!faits.length) {
      const pourquoi = hors.some(({ genre }) => genre === 'envoi') ? 'envoi' : regard.trop(vu) ? 'trop' : touche ? 'cache' : '';
      faits.push({ genre: 'rien', valeur: pourquoi, ...(touche && { texte: nomme(touche), ligne: ligne(touche) }) });
      if (agite) faits.push({ genre: 'bouge', texte: nomme(agite), ligne: ligne(agite), seul: true });
      else if (siennes) faits.push(...(await ensuite(() => false)).map(fait => ({ ...fait, seul: true })));
    }
    temps.parler();
    return faits;
  }
  /** Ce que la page ne montre pas d'elle-même : une erreur, une fenêtre d'`alert`, un champ réclamé, un lien, un son. */
  function faitsHors(erreursAvant, fenetresAvant) {
    const faits = [];
    for (const erreur of erreurs.slice(erreursAvant, erreursAvant + 2)) {
      erreursDites.add(erreur);
      faits.push({ genre: 'erreur', valeur: erreur.valeur, ligne: erreur.ligne });
    }
    for (const [hote, boite] of fenetres)
      if (!fenetresAvant.has(hote)) faits.push({ genre: boite.querySelectorAll('button').length > 1 ? 'question' : 'alerte', texte: serre(boite.querySelector('p').textContent) });
    for (const { target: champ } of reclames.filter(({ defaultPrevented }) => !defaultPrevented).slice(0, 3))
      faits.push({ genre: 'reclame', texte: nom(champ), valeur: champ.validity.valueMissing ? 'required' : champ.validity.typeMismatch ? champ.type : '', ligne: ligne(champ) });
    return [...faits, ...hors.filter(({ genre }) => genre !== 'envoi').slice(0, 2)];
  }
  /** Une phrase venue puis repartie (« Copié ! ») : elle n'est à aucun des deux bouts. */
  function faitsPasses(avant, passages, fin) {
    const restes = new Set([...avant.values(), ...fin.values()].map(({ dit }) => dit)),
      dits = new Map();
    for (const passage of passages) {
      const { vient, devient } = comparer(avant, passage);
      for (const { el, dit } of [...vient, ...devient])
        if (!restes.has(dit) && (avant.get(el)?.dit ?? '') === (fin.get(el)?.dit ?? '')) dits.set(dit, { genre: 'passe', texte: dit, ligne: ligne(el) });
    }
    return [...dits.values()].slice(0, 2);
  }

  // Les gestes. Chacun rend ses `faits` ; `arret` : la suite en dépendait.
  const arreter = fait => ({ faits: [fait], arret: true }),
    sansEffet = (el, valeur) => ({ faits: [{ genre: 'rien', valeur, ligne: ligne(el) }] }),
    direSaValeur = el => [{ genre: CASE.test(el.type) ? 'coche' : el.localName === 'select' ? 'choisi' : 'champ', valeur: el.type === 'password' && el.value ? '•••' : valeurDe(el) }],
    choixDe = el => parmi([...el.options].map(({ text }) => text)),
    caseDe = el => (CASE.test(el.type) ? el : el.localName === 'label' && CASE.test(el.control?.type) ? el.control : null);
  /** Le geste sur `el`. `dit(el)` : ce qu'il dit de lui-même après, en plus de ce qui a changé ailleurs ; `vise` : lui, ou sa case. */
  async function sur({ el, combien }, geste, dit = () => [], vise = el) {
    const ou = () => viser(estChamp(el) && !regarder().has(el) && el.labels?.[0] ? el.labels[0] : el),
      { couvert } = ou(),
      plusieurs = combien > 1 ? [{ genre: 'plusieurs', plus: combien }] : [];
    if (lignee(el).some(un => un.matches(':disabled'))) return sansEffet(el, 'grise');
    if (couvert) return arreter({ genre: 'couvert', texte: nomme(couvert), ligne: ligne(couvert) });
    // (Défiler jusqu'à lui n'est pas une réponse.)
    await temps.deuxImages();
    const faits = await jouer(() => geste(ou()), { vise }),
      siens = el.isConnected ? dit(vise) : [];
    return { faits: [...plusieurs, ...siens, ...(siens.length ? faits.filter(({ genre }) => genre !== 'rien') : faits)] };
  }
  async function cliquer(trouve, fois) {
    const { el } = trouve,
      sienne = caseDe(el),
      clic = ou => mains.cliquer(ou, fois);
    if (sienne) return sur(trouve, clic, direSaValeur, sienne);
    if (el.localName === 'select') return sur(trouve, clic, () => [{ genre: 'choix', ...choixDe(el) }]);
    if ((el.control ?? el).type === 'file') return sur(trouve, clic, () => [{ genre: 'ferme', valeur: 'the file picker' }]);
    const { faits, arret } = await sur(trouve, clic),
      { genre, valeur } = faits.at(-1);
    return estChamp(el) && genre === 'rien' && !valeur ? { faits: [{ genre: 'pret' }] } : { faits, arret };
  }
  const ecrivable = el => estChamp(el) && !CASE.test(el.type) && el.localName !== 'select' && el.type !== 'file';
  const GESTES = {
    async clic({ cible, texte }) {
      const trouve = await trouver(cible);
      return trouve.fait ? arreter(trouve.fait) : cliquer(trouve, texte === 'double' ? 2 : 1);
    },
    async cocher({ cible, texte }) {
      const trouve = await trouver(cible, el => Boolean(caseDe(el)), el => CASE.test(el.type));
      if (trouve.fait) return arreter(trouve.fait);
      const sienne = caseDe(trouve.el);
      return sienne.checked === (texte !== 'non') ? { faits: direSaValeur(sienne) } : cliquer(trouve);
    },
    async survoler({ cible }) {
      const trouve = await trouver(cible);
      if (trouve.fait) return arreter(trouve.fait);
      const { faits, arret } = await sur(trouve, mains.aller);
      return { faits: faits.map(fait => (fait.genre === 'rien' ? { ...fait, valeur: 'survol' } : fait)), arret };
    },
    async ecrire({ cible, texte }) {
      const ici = mains.ici(),
        el = cible ? null : ici && ecrivable(ici) ? ici : [...regarder().keys()].find(ecrivable),
        trouve = cible ? await trouverChamp(cible, ecrivable) : el ? { el, combien: 1 } : { fait: { genre: 'introuvable' } };
      if (trouve.fait) {
        // (« set Ville to Paris », « type Paris in Ville » : c'est une liste, ou une case.)
        const autre = trouve.fait.genre === 'introuvable' && cible ? (await trouverChamp(cible, estChamp)).el : null;
        return autre ? (autre.localName === 'select' ? GESTES.choisir : GESTES.cocher)({ cible, texte }) : arreter(trouve.fait);
      }
      if (trouve.el.readOnly) return sansEffet(trouve.el, 'fige');
      return sur(trouve, ou => (mains.cliquer(ou), mains.ecrire(trouve.el, texte)), direSaValeur);
    },
    async choisir({ cible, texte }) {
      const estListe = el => el.localName === 'select' && (cible || designes(texte, el.options, () => false).length),
        el = cible ? null : [...regarder().keys()].find(estListe),
        liste = cible ? await trouverChamp(cible, estListe) : el ? { el, combien: 1 } : { fait: { genre: 'introuvable', texte } };
      if (liste.fait) return choisirAilleurs({ cible, texte }, liste.fait);
      const [voulu] = [...designes(texte, liste.el.options, () => false), ...[...liste.el.options].filter(({ value }) => value && plat(value) === plat(texte))];
      if (!voulu) return arreter({ genre: 'introuvable', texte, ...choixDe(liste.el) });
      if (voulu.disabled) return sansEffet(liste.el, 'grise');
      const choix = ou => {
        mains.cliquer(ou);
        voulu.selected = !liste.el.multiple || !voulu.selected;
        mains.changer(liste.el);
      };
      return sur(liste, choix, direSaValeur);
    },
    async touche({ cible, texte }) {
      if (cible) {
        const trouve = await trouverChamp(cible, el => estChamp(el) || regard.seClique(el));
        if (trouve.fait) return arreter(trouve.fait);
        mains.prendre(trouve.el);
      }
      return { faits: await jouer(() => mains.presser(texte)) };
    },
    attendre: async ({ ms }) => ({ faits: await jouer(() => {}, { attente: ms }) }),
  };
  /** Une liste faite à la main, ou des ronds : l'un de ses choix, comme on le voit, près de ce que `cible` nomme. */
  async function choisirAilleurs({ cible, texte }, fait) {
    const ou = cible ? await trouver(cible) : {},
      vus = [...regarder().keys()],
      autour = ou.el && lignee(ou.el).slice(0, 3).find(el => designes(texte, vus.filter(un => un !== el && el.contains(un))).length),
      choix = await trouver(texte, el => !autour || (el !== autour && autour.contains(el)));
    return choix.fait ? arreter(cible && ou.fait ? fait : choix.fait) : cliquer(choix);
  }
  /** La fenêtre d'un `confirm` : « OK » et « Annuler » sont pour elle. Tout autre geste la referme sans y répondre. */
  async function repondre({ geste, cible, texte }) {
    const ouvertes = [...fenetres.values()];
    if (!ouvertes.length) return null;
    const [ok, annuler = ok] = ouvertes.at(-1).querySelectorAll('button'),
      dit = plat(geste === 'clic' ? cible : geste === 'touche' && !cible ? texte : ''),
      bouton = /^(ok|enter)$/.test(dit) ? ok : /^(annuler|cancel|escape|esc)$/.test(dit) ? annuler : null;
    if (bouton) return { faits: await jouer(() => bouton.click()) };
    for (const boite of ouvertes) [...boite.querySelectorAll('button')].at(-1).click();
    return null;
  }

  /** L'image d'après : à la hauteur où l'on est, ce qui est posé par-dessus la page à sa place, et le choix d'une liste. */
  function retoucher(vrais, faux) {
    faux[0].style.marginTop = `${-scrollY}px`;
    for (const [place, el] of vrais.entries()) {
      if (el.localName === 'option') faux[place].toggleAttribute('selected', el.selected);
      if (!el.matches('dialog:modal, [popover]:popover-open')) continue;
      const { left, top, width, height } = el.getBoundingClientRect(),
        { boxShadow, display } = getComputedStyle(el),
        ombre = [boxShadow === 'none' ? '' : boxShadow, `0 0 0 9999px ${getComputedStyle(el, '::backdrop').backgroundColor || 'transparent'}`].filter(Boolean).join(',');
      faux[place].style.cssText += `;display:${display};position:fixed;inset:auto;left:${left}px;top:${top}px;width:${width}px;height:${height}px;max-width:none;max-height:none;margin:0;box-sizing:border-box;z-index:2147483647;box-shadow:${ombre}`;
    }
  }

  return {
    noter,
    /** `deja` : les défauts relevés à l'ouverture. */
    async essayer({ demande, actions, image: voulue }, deja) {
      const cle = ({ genre, quoi, ligne: la, texte, valeur }) => [genre, quoi, la, texte, valeur].join('|'),
        connus = new Set(deja.map(cle));
      // (Fermées à l'ouverture, avant l'image.)
      for (const hote of fenetres.keys()) if (!hote.isConnected) fenetres.delete(hote);
      // Une page qui se charge en deux secondes a fini.
      if (temps.posees().length) await temps.avancer(3000);
      for (const action of actions) {
        const { faits, arret } = (await repondre(action)) ?? (await GESTES[action.geste](action));
        // Sur un ordinateur occupé, elle met du temps à partir : ce que le geste a changé n'est pas « rien ». Restée là, on continue.
        if (sEnVa) await new Promise(ok => temps.vrai.attendre(ok, 5000));
        sEnVa = false;
        dire({ quoi: 'action', demande, faits });
        if (arret) break;
      }
      await temps.deuxImages();
      const bouges = finir(),
        dites = new Set([...erreursDites].map(({ valeur, ligne: la }) => cle({ genre: 'script', quoi: '', valeur, ligne: la }))),
        releve = defauts();
      releve.defauts = releve.defauts.filter(un => !connus.has(cle(un)) && !dites.has(cle(un)));
      let image = '',
        erreur = '';
      if (voulue)
        try {
          image = await Promise.race([photo(bouges, retoucher), new Promise((_, non) => temps.vrai.attendre(() => non(new Error('too slow to draw')), 4000))]);
        } catch (raison) {
          erreur = String(raison);
        }
      dire({ quoi: 'apres', demande, releve, image, erreur });
    },
  };
}
