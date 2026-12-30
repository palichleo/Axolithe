/*
 * L'utilisateur retouche sa maquette à la main : un texte écrit sur place, une couleur. Une pièce de `sonde.js`, que copie.rs n'y
 * met, avec couleurs.js, que dans le cadre qu'il retouche : la maquette ne réagit plus à ses propres clics. La page d'Axolithe
 * donne un port au cadre (`retoucher`) : tout passe par lui, et la maquette ne l'a jamais.
 *   reçoit { quoi: 'couleur', propriete, valeur, fini }, { quoi: 'annuler', id }, { quoi: 'finir' }
 *   envoie { quoi: 'prete' } (le port reçu : plus rien ne réagit), { quoi: 'finie' } (après finir : ce qui était en cours
 *          d'écriture est parti), { quoi: 'choix', rect, couleurs } (rien de choisi : rect null), { quoi: 'rect', rect }, { quoi: 'retouche', id,
 *          retouche }, { quoi: 'echap' }, { quoi: 'annuler' } (Ctrl+Z)
 */
({ page, couleur }) => {
  // Tenus avant que la maquette ne tourne : elle ne peut pas les remplacer pour prendre le port.
  const lire = nom => Object.getOwnPropertyDescriptor(MessageEvent.prototype, nom).get,
    [source, donnees, ports] = ['source', 'data', 'ports'].map(lire),
    arreter = Event.prototype.stopImmediatePropagation,
    poster = MessagePort.prototype.postMessage,
    ecouterLePort = Object.getOwnPropertyDescriptor(MessagePort.prototype, 'onmessage').set;
  const couleurs = (null /* couleurs */)({ couleur }),
    BLANCS = /^([\t\n\f\r ]*)([^]*?)([\t\n\f\r ]*)$/,
    MUETS = /^(script|style|textarea|option|title|noscript)$/,
    faites = new Map();
  let port = null,
    suivant = 0,
    choisi = null,
    saisie = null,
    essai = null,
    traits = null;
  const dire = message => port && poster.call(port, message);

  // --- Ce qu'on voit : un trait fin sous la souris, un autre autour de ce qui est choisi.
  function poserLesTraits() {
    const hote = document.createElement('axolithe-traits');
    hote.style.cssText = 'display:block;position:fixed;inset:0;pointer-events:none;z-index:2147483647';
    const ombre = hote.attachShadow({ mode: 'closed' }),
      trait = epais => {
        const un = document.createElement('div');
        un.style.cssText = `display:none;position:fixed;box-sizing:border-box;border-radius:2px;outline:${epais}px solid #fff;box-shadow:0 0 0 ${epais + 1}px rgba(0,0,0,.6)`;
        ombre.append(un);
        return un;
      };
    traits = { survol: trait(1), choix: trait(2) };
    document.documentElement.append(hote);
  }
  function tracer(trait, element) {
    if (!element?.isConnected || element === document.documentElement) return void (trait.style.display = 'none');
    const { left, top, width, height } = element.getBoundingClientRect();
    Object.assign(trait.style, { display: 'block', left: `${left}px`, top: `${top}px`, width: `${width}px`, height: `${height}px` });
  }
  const rectDe = element => {
    const { left: x, top: y, width: l, height: h } = element.getBoundingClientRect();
    return { x, y, l, h };
  };
  function montrerLeChoix() {
    if (!choisi?.isConnected) choisi = null;
    tracer(traits.choix, choisi);
    dire(choisi ? { quoi: 'choix', rect: rectDe(choisi), couleurs: couleurs.de(choisi) } : { quoi: 'choix', rect: null });
  }
  function bouger() {
    if (!port) return;
    traits.survol.style.display = 'none';
    tracer(traits.choix, choisi);
    if (choisi?.isConnected) dire({ quoi: 'rect', rect: rectDe(choisi) });
  }

  // --- Les retouches faites, chacune avec de quoi la défaire.
  function noter(retouche, annuler) {
    const id = ++suivant;
    faites.set(id, annuler);
    dire({ quoi: 'retouche', id, retouche });
  }

  // --- Un texte écrit sur place, dans sa police et à sa taille.
  /** Le texte de `element` qui est sous ce point, s'il y en a un. */
  function texteSous(element, x, y) {
    const plage = document.createRange();
    return [...(element.childNodes ?? [])].find(noeud => {
      if (noeud.nodeType !== 3 || !noeud.data.trim()) return false;
      plage.selectNodeContents(noeud);
      return [...plage.getClientRects()].some(({ left, right, top, bottom }) => x >= left && x <= right && y >= top && y <= bottom);
    });
  }
  const ecrivable = noeud => noeud.parentElement instanceof HTMLElement && !MUETS.test(noeud.parentElement.localName);
  /** Combien de textes pareils sont avant `noeud` dans son élément : le fichier les a dans le même ordre. */
  function rang(element, noeud, coeur) {
    const marche = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
    let pareils = 0;
    for (let autre; (autre = marche.nextNode()) && autre !== noeud; )
      if (!MUETS.test(autre.parentElement.localName) && autre.data.replace(BLANCS, '$2') === coeur) pareils++;
    return pareils;
  }
  function ouvrirLaSaisie(noeud, x, y) {
    const parent = noeud.parentElement,
      [, tete, coeur, queue] = BLANCS.exec(noeud.data),
      balise = parent.getAttribute('data-axolithe-place'),
      element = document.createElement('axolithe-saisie'),
      fin = document.createTextNode(queue);
    saisie = { element, noeud, fin, tete, coeur, queue, balise: balise === null ? null : Number(balise), rang: rang(parent, noeud, coeur) };
    try {
      element.contentEditable = 'plaintext-only';
    } catch {
      element.contentEditable = 'true';
    }
    element.style.outline = 'none';
    element.textContent = coeur;
    noeud.data = tete;
    noeud.after(element, fin);
    element.addEventListener('blur', () => finirLaSaisie(true));
    element.focus();
    // Le curseur là où l'on a cliqué.
    const ou = document.caretPositionFromPoint?.(x, y),
      plage = ou ? null : document.caretRangeFromPoint?.(x, y),
      [dans, a] = ou ? [ou.offsetNode, ou.offset] : [plage?.startContainer, plage?.startOffset];
    if (dans && element.contains(dans)) getSelection().collapse(dans, a);
    else getSelection().selectAllChildren(element);
  }
  /** Entrée ou un clic ailleurs gardent ce qui est écrit ; Échap le rend comme avant. */
  function finirLaSaisie(garder) {
    const ici = saisie;
    if (!ici) return;
    saisie = null;
    const { element, noeud, fin, tete, coeur, queue } = ici;
    let ecrit = element.textContent;
    // (Le navigateur tient deux espaces par une espace insécable : ce n'en était pas une.)
    if (!coeur.includes('\u00a0')) ecrit = ecrit.replaceAll('\u00a0', ' ');
    ecrit = ecrit.replace(BLANCS, '$2');
    const change = garder && ecrit && ecrit !== coeur;
    element.remove();
    fin.remove();
    noeud.data = tete + (change ? ecrit : coeur) + queue;
    if (change)
      noter(
        { quoi: 'texte', balise: ici.balise, rang: ici.rang, avant: coeur.replace(/\r\n?/g, '\n'), apres: ecrit },
        () => (noeud.data = tete + coeur + queue),
      );
    montrerLeChoix();
  }

  // --- Une couleur : essayée pendant qu'il choisit, gardée quand il a choisi.
  function colorer({ propriete, valeur, fini }) {
    if (!choisi?.isConnected) return;
    if (essai?.element !== choisi || essai.propriete !== propriete) {
      essai?.rendre();
      essai = couleurs.prendre(choisi, propriete);
    }
    if (!essai) return;
    essai.poser(valeur);
    if (!fini) return tracer(traits.choix, choisi);
    const { cible, nom, avant, alpha, rendre } = essai;
    essai = null;
    if (valeur === avant) rendre();
    else noter({ quoi: 'couleur', cible, propriete, avant, apres: valeur, alpha, nom }, rendre);
    montrerLeChoix();
  }

  function recevoir(evenement) {
    const message = donnees.call(evenement);
    if (message?.quoi === 'finir') {
      finirLaSaisie(true);
      dire({ quoi: 'finie' });
    } else if (message?.quoi === 'couleur') colorer(message);
    else if (message?.quoi === 'annuler') {
      finirLaSaisie(false);
      faites.get(message.id)?.();
      faites.delete(message.id);
      montrerLeChoix();
    }
  }

  // --- La maquette ne réagit plus : tout ce qui vient de la souris et du clavier s'arrête ici.
  function choisir(evenement) {
    const [cible] = evenement.composedPath(),
      { clientX: x, clientY: y } = evenement;
    finirLaSaisie(true);
    if (!(cible instanceof Element)) return;
    const noeud = texteSous(cible, x, y);
    choisi = noeud ? noeud.parentElement : cible;
    essai = null;
    montrerLeChoix();
    if (noeud && ecrivable(noeud)) ouvrirLaSaisie(noeud, x, y);
  }
  function clavier(evenement, dansLaSaisie) {
    const { key, shiftKey, ctrlKey, metaKey } = evenement;
    if (evenement.isComposing) return;
    if (dansLaSaisie) {
      if ((key === 'Enter' && !shiftKey) || key === 'Escape') {
        evenement.preventDefault();
        finirLaSaisie(key === 'Enter');
      }
      return;
    }
    if (key === 'Escape') dire({ quoi: 'echap' });
    else if ((ctrlKey || metaKey) && !shiftKey && key.toLowerCase() === 'z') dire({ quoi: 'annuler' });
    else if (key !== 'Enter' && key !== ' ' && key !== 'Tab') return;
    evenement.preventDefault();
  }
  const RETENUS = 'click dblclick auxclick mousedown mouseup mouseover mouseout mouseenter mouseleave mousemove pointerdown pointerup pointerover pointerout pointerenter pointerleave pointermove contextmenu dragstart submit keydown keyup keypress beforeinput input change touchstart touchend'.split(' '),
    // Ce que le navigateur ferait de lui-même : suivre un lien, ouvrir une liste, prendre le curseur.
    EMPECHES = /^(click|dblclick|auxclick|mousedown|contextmenu|dragstart|submit)$/;
  function retenir(evenement) {
    if (!port) return;
    arreter.call(evenement);
    const { type } = evenement,
      dansLaSaisie = Boolean(saisie) && evenement.composedPath().includes(saisie.element);
    if (type === 'keydown') clavier(evenement, dansLaSaisie);
    else if (type === 'pointermove') {
      const [cible] = evenement.composedPath();
      if (cible instanceof Element) tracer(traits.survol, texteSous(cible, evenement.clientX, evenement.clientY)?.parentElement ?? cible);
    } else if (!dansLaSaisie && EMPECHES.test(type)) {
      evenement.preventDefault();
      if (type === 'click') choisir(evenement);
    }
  }
  for (const type of RETENUS) window.addEventListener(type, retenir, { capture: true });
  window.addEventListener('scroll', bouger, { capture: true, passive: true });
  window.addEventListener('resize', bouger);
  window.addEventListener(
    'message',
    evenement => {
      if (source.call(evenement) !== page || donnees.call(evenement)?.axolithe !== 'apercu' || donnees.call(evenement).quoi !== 'retoucher') return;
      arreter.call(evenement);
      const [recu] = ports.call(evenement);
      if (!recu) return;
      port = recu;
      ecouterLePort.call(port, recevoir);
      if (!traits) poserLesTraits();
      dire({ quoi: 'prete' });
    },
    true,
  );
}
