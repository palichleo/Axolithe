/*
 * Les mains d'une vraie personne : la souris qui entre, appuie et relâche, les touches une à une, et ce que le navigateur en ferait.
 * Tout est imité, événement par événement : le vrai curseur reste où l'utilisateur écrit.
 */
({ regard, lignee }) => {
  const { regarder, estChamp, valeurDe, tous, BOUTON, CASE } = regard,
    PRENABLE = 'a[href], button, input, select, textarea, summary, [tabindex], [contenteditable]',
    envoyer = (el, Genre, type, traits) => el.dispatchEvent(new Genre(type, { bubbles: true, cancelable: true, composed: true, view: window, ...traits })),
    changer = el => ['input', 'change'].forEach(type => envoyer(el, Event, type, { cancelable: false }));

  // La maquette croit avoir le curseur là où elle le demande.
  let curseur = null,
    souris = null;
  function prendre(el) {
    if (curseur === el) return;
    const avant = curseur;
    curseur = el;
    for (const [ou, types, autre] of [[avant, ['blur', 'focusout'], el], [el, ['focus', 'focusin'], avant]])
      if (ou?.isConnected) for (const type of types) envoyer(ou, FocusEvent, type, { bubbles: type.length > 5, cancelable: false, relatedTarget: autre });
  }
  const ici = () => (curseur?.isConnected ? curseur : null);
  HTMLElement.prototype.focus = function () {
    if (this.isConnected && !this.matches(':disabled')) prendre(this);
  };
  HTMLElement.prototype.blur = function () {
    if (curseur === this) prendre(null);
  };
  Object.defineProperty(document, 'activeElement', { get: () => ici() ?? document.body, configurable: true });

  const pointer = (el, type, { x, y }, traits) =>
    envoyer(el, type.startsWith('mouse') ? MouseEvent : PointerEvent, type, { clientX: x, clientY: y, screenX: x, screenY: y, button: 0, buttons: /down/.test(type) ? 1 : 0, detail: /click|mouse(down|up)/.test(type) ? 1 : 0, pointerId: 1, pointerType: 'mouse', isPrimary: true, ...traits });
  /** La souris va là : elle quitte ce qu'elle quitte, elle entre où elle entre. */
  function aller(ou) {
    const { cible } = ou;
    if (souris === cible) return;
    const [anciens, neufs] = [souris?.isConnected ? lignee(souris) : [], lignee(cible)],
      [avant = null] = anciens,
      seul = { bubbles: false, cancelable: false };
    souris = cible;
    for (const genre of ['pointer', 'mouse']) {
      if (avant) pointer(avant, `${genre}out`, ou, { relatedTarget: cible });
      for (const el of anciens.filter(un => !neufs.includes(un))) pointer(el, `${genre}leave`, ou, { ...seul, relatedTarget: cible });
      pointer(cible, `${genre}over`, ou, { relatedTarget: avant });
      for (const el of neufs.filter(un => !anciens.includes(un)).reverse()) pointer(el, `${genre}enter`, ou, { ...seul, relatedTarget: avant });
      pointer(cible, `${genre}move`, ou);
    }
  }
  function cliquer(ou, fois = 1) {
    const { cible } = ou;
    aller(ou);
    for (let detail = 1; detail <= fois; detail++) {
      pointer(cible, 'pointerdown', ou);
      if (pointer(cible, 'mousedown', ou, { detail })) prendre(lignee(cible).find(el => el.matches(PRENABLE) && !el.matches(':disabled')) ?? null);
      pointer(cible, 'pointerup', ou);
      pointer(cible, 'mouseup', ou, { detail });
      pointer(cible, 'click', ou, { detail });
    }
    if (fois > 1) pointer(cible, 'dblclick', ou, { detail: fois });
  }

  /** Sa valeur, posée comme par le navigateur : une page qui surveille la sienne le voit. */
  function remplir(el, valeur, inputType = 'insertText', data = null) {
    if (el.isContentEditable) el.textContent = valeur;
    else Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), 'value').set.call(el, valeur);
    envoyer(el, InputEvent, 'input', { cancelable: false, inputType, data });
  }
  const CODES = { Backspace: 8, Tab: 9, Enter: 13, Escape: 27, ' ': 32, PageUp: 33, PageDown: 34, End: 35, Home: 36, ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40, Delete: 46 },
    AUTREMENT = { esc: 'Escape', return: 'Enter', space: ' ', spacebar: ' ', up: 'ArrowUp', down: 'ArrowDown', left: 'ArrowLeft', right: 'ArrowRight', del: 'Delete' };
  function toucher(el, type, key, avec) {
    const lettre = /^[a-z]$/i.test(key),
      code = key === ' ' ? 'Space' : lettre ? `Key${key.toUpperCase()}` : /^\d$/.test(key) ? `Digit${key}` : key.length > 1 ? key : '',
      keyCode = CODES[key] ?? key.toUpperCase().charCodeAt(0);
    return envoyer(el, KeyboardEvent, type, { key, code, keyCode, which: keyCode, ...avec });
  }
  /** Une frappe, lettre par lettre, à la place de ce qui y était. */
  function ecrire(el, texte) {
    if (valeurDe(el)) remplir(el, '', 'deleteContentBackward');
    if (/^(number|range|date|time|month|week|datetime-local|color)$/.test(el.type)) remplir(el, texte);
    else
      for (const lettre of texte) {
        const passe = toucher(el, 'keydown', lettre) && toucher(el, 'keypress', lettre) && envoyer(el, InputEvent, 'beforeinput', { inputType: 'insertText', data: lettre });
        if (passe && !(el.maxLength >= 0 && el.value.length >= el.maxLength)) remplir(el, valeurDe(el) + lettre, 'insertText', lettre);
        toucher(el, 'keyup', lettre);
      }
    envoyer(el, Event, 'change', { cancelable: false });
  }
  /** Une touche (`Escape`, `a`, `Control+k`), et ce que le navigateur en fait quand la page ne s'en sert pas. */
  function presser(ecrite) {
    const morceaux = ecrite.length > 1 ? ecrite.split('+').map(un => un.trim()) : [ecrite],
      dite = morceaux.pop() || '+',
      avec = nom => morceaux.some(un => un.toLowerCase().startsWith(nom)),
      modifiee = { ctrlKey: avec('ctrl') || avec('control'), altKey: avec('alt'), metaKey: avec('meta') || avec('cmd'), shiftKey: avec('shift') },
      seule = modifiee.shiftKey || !morceaux.length ? dite : dite.replace(/^[A-Z]$/, lettre => lettre.toLowerCase()),
      touche = AUTREMENT[dite.toLowerCase()] ?? Object.keys(CODES).find(nom => nom.toLowerCase() === dite.toLowerCase()) ?? seule,
      fenetre = tous('dialog').filter(un => un.matches(':modal')).at(-1),
      el = ici() ?? fenetre ?? document.body;
    if (toucher(el, 'keydown', touche, modifiee) && !modifiee.ctrlKey && !modifiee.altKey && !modifiee.metaKey) laisserFaire(el, touche, fenetre, modifiee.shiftKey);
    toucher(el, 'keyup', touche, modifiee);
  }
  function laisserFaire(el, touche, fenetre, retour) {
    const champ = estChamp(el) && !CASE.test(el.type) && el.localName !== 'select',
      uneLigne = champ && el.localName === 'input';
    if (touche === 'Escape') {
      const volet = tous('[popover]').filter(un => un.matches(':popover-open')).at(-1);
      if (volet) volet.hidePopover();
      else if (fenetre && envoyer(fenetre, Event, 'cancel', { bubbles: false })) fenetre.close();
    } else if (touche === 'Tab') {
      const siens = [...regarder().keys()].filter(un => un.matches(PRENABLE) && un.tabIndex >= 0 && !un.matches(':disabled') && (!fenetre || fenetre.contains(un)));
      // (Au bout de la page, le curseur en sort.)
      prendre(siens[siens.indexOf(el) + (retour ? -1 : 1)] ?? null);
    } else if (touche === 'Enter' && uneLigne) {
      // (Un formulaire sans bouton : sonde.js l'envoie déjà.)
      const bouton = [...(el.form?.elements ?? [])].find(({ type }) => type === 'submit' || type === 'image');
      if (bouton && !bouton.disabled) bouton.click();
    } else if (/^Arrow/.test(touche) && /^(range|number)$/.test(el.type)) {
      el[/Up|Right/.test(touche) ? 'stepUp' : 'stepDown']();
      changer(el);
    } else if (champ) {
      if (touche === 'Enter') remplir(el, `${valeurDe(el)}\n`, 'insertLineBreak');
      else if (touche === 'Backspace' && valeurDe(el)) remplir(el, valeurDe(el).slice(0, -1), 'deleteContentBackward');
      else if (touche.length === 1) remplir(el, valeurDe(el) + touche, 'insertText', touche);
    } else if ((touche === 'Enter' && el.matches('a[href], button, summary')) || (touche === ' ' && (CASE.test(el.type) || BOUTON.test(el.type) || el.matches('button, summary')))) el.click();
  }

  return { ici, prendre, aller, cliquer, ecrire, presser, changer };
}
