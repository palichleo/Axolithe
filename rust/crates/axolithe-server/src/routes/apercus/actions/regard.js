/*
 * Ce que la maquette montre, comme un œil le lit : chaque phrase visible, chaque valeur, chaque dessin, chaque aspect ; et ce qui
 * sépare deux de ces regards. Rien de ce qui est caché, coupé par un bloc ou hors de la page.
 */
({ fenetres, ligneDe }) => {
  const racine = document.documentElement,
    MUETS = /^(script|style|noscript|template|head|option|optgroup|datalist)$/,
    DANS_LA_PHRASE = /^(b|i|em|strong|span|small|mark|code|u|s|sub|sup|abbr|time|kbd|br|bdi|q|cite|var|output)$/,
    BOUTON = /^(button|submit|reset|image)$/,
    CASE = /^(checkbox|radio)$/,
    ELEMENTS_MAX = 5000,
    // Ce qui se voit d'un élément, hors de son texte et de sa place.
    TRAITS =
      'color backgroundColor backgroundImage backgroundPosition backgroundSize borderTopColor borderRightColor borderBottomColor borderLeftColor borderTopWidth borderRightWidth borderBottomWidth borderLeftWidth borderTopStyle borderTopLeftRadius borderBottomRightRadius boxShadow textShadow opacity visibility transform translate rotate scale filter backdropFilter clipPath maskImage fontSize fontWeight fontStyle fontFamily lineHeight letterSpacing textDecorationLine textTransform textAlign outlineStyle outlineColor listStyleType objectFit objectPosition fill stroke strokeWidth strokeDashoffset strokeDasharray d zIndex animationName'.split(' ');

  // Ce qui se clique sans le dire dans son code, et les parties privées des composants, même fermées.
  const ecoutes = new WeakSet(),
    ombres = new WeakMap(),
    ecouter = EventTarget.prototype.addEventListener,
    ombrer = Element.prototype.attachShadow;
  EventTarget.prototype.addEventListener = function (type, ...suite) {
    if (this instanceof Element && /^(click|dblclick|(mouse|pointer)(down|up)|touchstart)$/.test(type)) ecoutes.add(this);
    return ecouter.call(this, type, ...suite);
  };
  const ombreDe = el => el.shadowRoot ?? ombres.get(el),
    /** Les éléments touchés depuis `oublier()`, vus ou non. */
    touches = new Set(),
    noter = changes => {
      for (const { type, target, attributeName, oldValue } of changes) {
        const el = target.nodeType === 1 ? target : (target.parentElement ?? target.host);
        if (el && (type !== 'attributes' || el.getAttribute(attributeName) !== oldValue)) touches.add(el);
      }
    },
    guet = new MutationObserver(noter),
    guetter = ou => guet.observe(ou, { subtree: true, childList: true, characterData: true, attributes: true, attributeOldValue: true });
  guetter(document);
  Element.prototype.attachShadow = function (choix) {
    const ombre = ombrer.call(this, choix);
    ombres.set(this, ombre);
    guetter(ombre);
    return ombre;
  };
  // Un dessin en 3D garde ses pixels, pour qu'on puisse les relire.
  const contexte = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (genre, choix) {
    return contexte.call(this, genre, /webgl/.test(genre) ? { ...choix, preserveDrawingBuffer: true } : choix);
  };

  const serre = texte => String(texte ?? '').replace(/\s+/g, ' ').trim();
  const estChamp = el => (/^(input|textarea|select)$/.test(el.localName) && !BOUTON.test(el.type) && el.type !== 'hidden') || (el.isContentEditable && !el.parentElement?.isContentEditable);
  /** Ce qu'un champ dit ; d'un bouton, s'il répond. */
  function valeurDe(el) {
    if (!estChamp(el)) return 'disabled' in el ? (el.disabled ? 'disabled' : 'enabled') : null;
    if (CASE.test(el.type)) return el.checked ? 'checked' : 'unchecked';
    if (el.localName === 'select') return [...el.selectedOptions].map(({ text }) => serre(text)).join(', ');
    return el.isContentEditable ? el.textContent : el.type === 'file' ? '' : el.value;
  }
  /** Le texte d'un élément, avec ce qui se lit dans la même phrase. */
  function phrase(el) {
    let dit = '';
    for (const noeud of el.childNodes)
      if (noeud.nodeType === 3) dit += noeud.data;
      else if (noeud.localName === 'br') dit += ' ';
      else if (DANS_LA_PHRASE.test(noeud.localName) && !ecoutes.has(noeud) && noeud.checkVisibility?.({ visibilityProperty: true }) !== false) dit += phrase(noeud);
    return dit;
  }
  /** Les pixels d'un dessin, en un nombre. */
  let toile;
  function dessinDe(canvas) {
    const { width, height } = canvas;
    if (!width || !height) return '';
    toile ??= contexte.call(document.createElement('canvas'), '2d', { willReadFrequently: true });
    Object.assign(toile.canvas, { width, height });
    try {
      toile.drawImage(canvas, 0, 0);
      let somme = 7;
      for (const point of new Uint32Array(toile.getImageData(0, 0, width, height).data.buffer)) somme = (Math.imul(somme, 31) + point) | 0;
      return somme;
    } catch {
      return '';
    }
  }
  function aspectDe(el, s) {
    const traits = TRAITS.map(nom => s[nom]);
    // (Un dessin en SVG se tient dans ses attributs : ses points, sa taille.)
    if (el instanceof SVGElement) traits.push(...[...el.attributes].filter(({ name }) => !/^(class|style|id|data-.*|aria-.*)$/.test(name)).map(({ value }) => value));
    else traits.push(el.offsetLeft, el.offsetTop, el.offsetWidth, el.offsetHeight);
    traits.push(el.scrollLeft | 0, el.scrollTop | 0, el.currentSrc ?? '', /^(progress|meter)$/.test(el.localName) ? el.value : '');
    for (const autour of ['::before', '::after']) {
      const a = getComputedStyle(el, autour);
      if (!/^(none|normal)$/.test(a.content)) traits.push(a.content, a.color, a.backgroundColor, a.transform, a.opacity, a.width, a.height, a.left, a.top);
    }
    return traits.join('|');
  }

  const vide = ({ left, right, top, bottom }) => right - left < 2 || bottom - top < 2,
    commun = (a, b) => ({ left: Math.max(a.left, b.left), top: Math.max(a.top, b.top), right: Math.min(a.right, b.right), bottom: Math.min(a.bottom, b.bottom) }),
    PARTOUT = { left: -Infinity, top: -Infinity, right: Infinity, bottom: Infinity };
  /** Chaque élément visible, dans l'ordre de la page : `{ el, chemin, rang, dit, valeur, aspect, dessin }`. */
  function regarder() {
    const vus = new Map(),
      ecran = { left: 0, top: 0, right: innerWidth, bottom: innerHeight },
      page = { left: -scrollX, top: -scrollY, right: Math.max(innerWidth, racine.scrollWidth) - scrollX, bottom: Math.max(innerHeight, racine.scrollHeight) - scrollY };
    /** `cadre` : ce que ses parents en laissent voir ; `pose` : de même pour ce qui est posé à part (`absolute`) ; `lu` : dans une phrase. */
    function voir(el, chemin, cadre, pose, opacite, lu) {
      if (vus.size >= ELEMENTS_MAX || MUETS.test(el.localName) || fenetres.has(el)) return;
      const s = getComputedStyle(el);
      if (s.display === 'none') return;
      const boite = el.getBoundingClientRect(),
        autour = s.position === 'fixed' ? ecran : s.position === 'absolute' ? pose : cadre,
        ici = commun(autour, boite),
        opaque = opacite * Number(s.opacity),
        ferme = el.localName === 'details' && !el.open,
        nu = !ferme && !estChamp(el) && (el instanceof SVGElement ? el.localName === 'text' : [...el.childNodes].some(noeud => noeud.nodeType === 3 && noeud.data.trim())),
        deborde = s.overflowX + s.overflowY;
      if (s.visibility === 'visible' && opaque > 0.02 && (s.display === 'contents' || (ici.right > ici.left && ici.bottom > ici.top))) {
        const dit = lu || vide(ici) ? '' : el.localName === 'input' && BOUTON.test(el.type) ? serre(el.value) : !nu ? '' : serre(el instanceof SVGElement ? el.textContent : phrase(el));
        vus.set(el, { el, chemin, rang: vus.size, dit, valeur: valeurDe(el), aspect: aspectDe(el, s), dessin: el instanceof HTMLCanvasElement ? dessinDe(el) : null });
      }
      if (s.contentVisibility === 'hidden') return;
      // Un bloc qui défile montre tout ; un bloc qui coupe, sa boîte seulement. (La page elle-même défile toujours.)
      const suite = el === racine || el === document.body ? autour : /hidden|clip/.test(deborde) ? commun(autour, boite) : /auto|scroll/.test(deborde) ? (vide(boite) ? boite : PARTOUT) : autour,
        apart = s.position !== 'static' || s.transform !== 'none' ? suite : pose,
        ombre = ombreDe(el);
      [...(ombre ?? el).children].forEach((enfant, place) => {
        if (!ferme || enfant.localName === 'summary') voir(enfant, `${chemin}/${place}`, suite, apart, opaque, lu || (nu && DANS_LA_PHRASE.test(enfant.localName) && !ecoutes.has(enfant)));
      });
      // (Ce qu'un composant reçoit de la page, à côté de sa partie privée.)
      if (ombre) [...el.children].forEach((enfant, place) => enfant.assignedSlot !== null && voir(enfant, `${chemin}/+${place}`, suite, apart, opaque, false));
    }
    voir(racine, '', page, page, 1, false);
    return vus;
  }

  /** Ce qui sépare deux regards : des valeurs, des phrases changées, venues, parties ou déplacées, des dessins, des aspects. */
  function comparer(avant, apres) {
    const change = { valeur: [], devient: [], vient: [], part: [], ordre: [], dessin: [], aspect: [] },
      partis = new Set([...avant.values()].filter(({ el }) => !apres.has(el)));
    let venus = [];
    function rapprocher(deja, la) {
      if (deja.valeur !== la.valeur) change.valeur.push(la);
      if (deja.dit !== la.dit) {
        if (!la.dit) change.part.push(deja);
        else if (!deja.dit) change.vient.push(la);
        else change.devient.push({ ...la, de: deja.dit });
      } else if (deja.dessin !== la.dessin) change.dessin.push(la);
      else if (deja.aspect !== la.aspect) change.aspect.push(la);
    }
    for (const la of apres.values())
      if (avant.has(la.el)) rapprocher(avant.get(la.el), la);
      else venus.push(la);
    // Une liste redessinée en entier : ce qui y est encore n'a pas bougé ; à la même place, ce qui est autre chose l'est devenu.
    function rejoindre(cle, faire) {
      const attendent = new Map();
      for (const parti of partis) {
        const siens = attendent.get(cle(parti)) ?? [];
        siens.push(parti);
        attendent.set(cle(parti), siens);
      }
      venus = venus.filter(venu => {
        const parti = cle(venu) && attendent.get(cle(venu))?.shift();
        if (!parti) return true;
        partis.delete(parti);
        faire(parti, venu);
        return false;
      });
    }
    rejoindre(({ chemin, dit }) => `${chemin} ${dit}`, rapprocher);
    rejoindre(({ dit }) => dit, () => {});
    rejoindre(({ chemin }) => chemin, rapprocher);
    for (const la of venus) (la.dit ? change.vient : change.aspect).push(la.dit ? la : { ...la, neuf: true });
    for (const deja of partis) (deja.dit ? change.part : change.aspect).push(deja);
    const phrases = (siens, autres) => {
        const connues = new Set([...autres.values()].map(({ dit }) => dit));
        return [...siens.values()].filter(({ dit }) => dit && connues.has(dit));
      },
      [ici, la] = [phrases(avant, apres), phrases(apres, avant)],
      ecart = la.findIndex(({ dit }, place) => dit !== ici[place]?.dit);
    if (ecart >= 0 && ici.length === la.length) change.ordre.push(...la.slice(ecart, ecart + 3));
    return change;
  }

  /** Sa ligne dans le fichier, ou celle de ce qui le contient ; celle de la page entière n'apprend rien. */
  function ligne(el) {
    let porteur = el?.closest?.('[data-axolithe-ligne]');
    for (let hote = el; !porteur && (hote = hote?.getRootNode?.().host); ) porteur = hote.closest('[data-axolithe-ligne]');
    return porteur && porteur !== document.body && porteur !== racine ? ligneDe(porteur) : 0;
  }
  const nomme = el => el.localName + (el.id ? `#${el.id}` : el.classList?.[0] ? `.${el.classList[0]}` : '');
  /** Ses noms, le plus visible d'abord. */
  function nomsDe(el) {
    const de = nom => el.getAttribute(nom),
      // (Un grand bloc n'a pas de nom.)
      texte = autre => (autre.textContent.length > 600 ? '' : (autre.innerText ?? autre.textContent)),
      etiquettes = [...(el.labels ?? [])].map(etiquette => serre([...etiquette.childNodes].map(noeud => (noeud === el || noeud.contains(el) ? '' : noeud.textContent)).join(' ')) || texte(etiquette)),
      parIds = (de('aria-labelledby') ?? '').split(/\s+/).map(id => (id && el.getRootNode().getElementById?.(id)?.textContent) || '');
    return [
      ...etiquettes,
      parIds.join(' '),
      el.localName === 'input' && BOUTON.test(el.type) ? el.value : estChamp(el) ? '' : texte(el),
      ...['aria-label', 'placeholder', 'alt'].map(de),
      ...(el.matches('a, button, label, [role]') ? [el.querySelector('img[alt]')?.alt, el.querySelector('svg > title')?.textContent] : []),
      ...['title', 'name', 'id'].map(de),
      CASE.test(el.type) ? de('value') : '',
    ]
      .map(serre)
      .filter(Boolean);
  }
  /** Son nom, comme on le lit : sans les deux-points ni l'étoile d'une étiquette. */
  const nom = el => nomsDe(el)[0]?.replace(/(.)[\s:*]+$/, '$1') ?? nomme(el);

  /**
   * Les faits d'une comparaison, du plus parlant au moins parlant ; un aspect n'est dit que si rien d'autre ne l'est. `vise` : le
   * champ du geste, dont la valeur est dite à part.
   */
  function faitsDe(change, vise) {
    const faits = [];
    function ajouter(genre, siens, combien, dire) {
      siens.sort((a, b) => a.rang - b.rang);
      for (const [place, un] of siens.slice(0, combien).entries()) faits.push({ genre, ligne: ligne(un.el), plus: place === combien - 1 ? siens.length - combien : 0, ...dire(un) });
    }
    ajouter('valeur', change.valeur.filter(({ el }) => el !== vise || !estChamp(el)), 2, ({ el, valeur }) => ({ texte: nom(el), valeur }));
    ajouter('devient', change.devient, 3, ({ de, dit }) => ({ texte: de, valeur: dit }));
    // (Un champ venu sans étiquette se dit par son nom : c'est par lui que l'agent y écrira.)
    const champs = change.aspect.filter(({ el, neuf }) => neuf && estChamp(el)).map(la => ({ ...la, dit: nom(la.el) }));
    ajouter('vient', [...change.vient, ...champs.filter(({ dit }) => !change.vient.some(autre => autre.dit.startsWith(dit)))], 3, ({ dit }) => ({ texte: dit }));
    ajouter('part', change.part, 2, ({ dit }) => ({ texte: dit }));
    if (!faits.length && change.ordre.length) faits.push({ genre: 'ordre', parmi: change.ordre.map(({ dit }) => dit) });
    ajouter('dessin', change.dessin, 1, ({ el }) => ({ texte: nomme(el) }));
    if (faits.length || !change.aspect.length) return faits;
    // Celui que le geste a touché lui-même plutôt que ce qui a bougé autour ; à défaut, le plus grand.
    const touche = change.aspect.filter(({ el }) => touches.has(el)),
      [{ el, neuf }] = (touche.length ? touche : change.aspect).sort((a, b) => a.rang - b.rang);
    if (!touche.length && change.aspect.every(({ el: un }) => un === racine || un === document.body)) return [{ genre: 'defile' }];
    return [{ genre: neuf ? 'parait' : el.isConnected ? 'aspect' : 'disparait', texte: nomme(el), valeur: serre(el.getAttribute('class')), ligne: ligne(el), plus: Math.max(0, touche.length - 1) }];
  }

  return {
    regarder,
    comparer,
    faitsDe,
    serre,
    estChamp,
    valeurDe,
    ligne,
    nom,
    nomme,
    nomsDe,
    ombreDe,
    MUETS,
    BOUTON,
    CASE,
    trop: vus => vus.size >= ELEMENTS_MAX,
    /** Peut-on le cliquer ? Ce qu'il est, ou ce qu'un script y écoute. */
    seClique: el => ecoutes.has(el) || Boolean(el.onclick) || el.matches('a[href], button, input, select, textarea, summary, label, [role="button"], [role="tab"], [role="menuitem"], [role="option"], [role="switch"], [role="checkbox"], [role="radio"], [role="link"], [tabindex]'),
    oublier: () => (guet.takeRecords(), touches.clear()),
    touches: () => (noter(guet.takeRecords()), touches),
    /** Tous ceux qu'un sélecteur désigne, dans les composants aussi. */
    tous(choisir, ou = document) {
      const trouves = [...ou.querySelectorAll(choisir)];
      for (const hote of ou.querySelectorAll('*')) if (ombreDe(hote) && !fenetres.has(hote)) trouves.push(...this.tous(choisir, ombreDe(hote)));
      return trouves;
    },
  };
}
