// Le contexte d'un LLM local (rust/crates/axolithe-models/src/contexte.rs) : jamais sous 32 K, le premier choix, celui d'un
// LLM jamais réglé ; jusqu'à ce que le modèle dit prendre (`contextMax` de ses faits), 1 M au plus et pour un modèle qui ne
// le dit pas.
export const CONTEXT_SIZES = Object.freeze([32768, 65536, 131072, 262144, 524288, 1048576]);
const tokens = nombre => `${new Intl.NumberFormat('fr-FR').format(nombre)} tokens`;
// L'échelle du contexte : ses crans à intervalles égaux, la poignée de 14 px.
const SCALE = 348,
  EDGE = 29,
  THUMB = 14;
/** « 256 K », « 1 M ». */
export const short = nombre => {
  const [amount, unit] = nombre >= 1048576 ? [nombre / 1048576, 'M'] : [nombre / 1024, 'K'];
  return (Number.isInteger(amount) ? String(amount) : amount.toFixed(1).replace('.', ',')) + '\u202f' + unit;
};
/** The contexts a model can be given: the choices up to what it takes, and that last one itself. */
export function contextsUpTo(contextMax) {
  const [least, most] = [CONTEXT_SIZES[0], CONTEXT_SIZES.at(-1)],
    top = Number.isInteger(contextMax) ? Math.min(most, Math.max(least, contextMax)) : most;
  return [...new Set([...CONTEXT_SIZES.filter(size => size <= top), top])];
}

/**
 * The notches of a control on the scale: its rail (lit up to the value), a notch and its label for each of `labels`,
 * the value's label lit, those after `limit` greyed. The range of the page lies over its notches, its steps on theirs.
 */
function drawScale(control, marks, labels, selected, limit) {
  const step = labels.length > 1 ? (SCALE - 2 * EDGE) / (labels.length - 1) : 0,
    start = EDGE,
    at = index => start + index * step;
  control.style.setProperty('--notch-left', start - THUMB / 2 + 'px');
  control.style.setProperty('--notch-width', (labels.length - 1) * step + THUMB + 'px');
  const page = marks?.ownerDocument;
  if (!page?.createElement) return;
  const make = (className, style = {}, text = '') => {
    const element = page.createElement('span');
    element.className = className;
    element.textContent = text;
    Object.assign(element.style, style);
    return element;
  };
  const parts = [
    make('notch-rail', { left: at(0) + 'px', width: (labels.length - 1) * step + 'px' }),
    make('notch-rail is-lit', { left: at(0) + 'px', width: selected * step + 'px' }),
  ];
  labels.forEach((label, index) => {
    const trop = index > limit ? ' trop' : '';
    parts.push(
      make('notch' + (index <= selected ? ' is-lit' : '') + trop, { left: at(index) + 'px' }),
      make('notch-label' + (index === selected ? ' is-chosen' : '') + trop, { left: at(index) + 'px' }, label),
    );
  });
  marks.replaceChildren(...parts);
}

/**
 * Le contexte total d'un LLM : ses crans, ceux au-delà de ce que le modèle prend grisés et non choisis. `regle(taille)` :
 * la poignée lâchée sur un autre.
 */
export function setupContextControl($, regle = () => {}) {
  const saisie = $('context-size');
  let choix = [...CONTEXT_SIZES],
    limite = choix.length - 1;
  function montrer() {
    if (Number(saisie.value) > limite) saisie.value = String(limite);
    const rang = Number(saisie.value);
    saisie.setAttribute('aria-valuetext', tokens(choix[rang]));
    drawScale(saisie, $('context-marks'), choix.map(short), rang, limite);
  }
  /**
   * `contextMax` : ce que le modèle prend au plus (ses faits). Un contexte gardé au-delà reste montré et choisi, jamais
   * changé en silence : le moteur dit « Hors contexte » en démarrant.
   */
  function setValues({ contextSize = CONTEXT_SIZES[0], contextMax } = {}) {
    if (!Number.isInteger(contextSize) || contextSize < CONTEXT_SIZES[0] || contextSize > CONTEXT_SIZES.at(-1))
      throw new Error('Contexte invalide.');
    const prises = [...new Set([...contextsUpTo(contextMax), contextSize])].sort((a, b) => a - b),
      haut = prises.at(-1);
    choix = [...prises, ...CONTEXT_SIZES.slice(CONTEXT_SIZES.filter(taille => taille < haut).length + 1)];
    limite = prises.length - 1;
    saisie.min = '0';
    saisie.max = String(choix.length - 1);
    saisie.step = '1';
    saisie.value = String(choix.indexOf(contextSize));
    montrer();
  }
  saisie.oninput = montrer;
  saisie.onchange = () => regle(choix[Number(saisie.value)]);
  setValues();
  return { setValues, value: () => choix[Number(saisie.value)] };
}

/** Un nombre tel qu'il se lit : « 0,95 », « 64 ». */
const nombreDit = nombre => new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 2, useGrouping: false }).format(nombre);

/**
 * Température, Top P ou Top K d'un LLM : sa glissière (`id`), son nombre à taper (`<nom>-value`, virgule ou point), et
 * « Automatique » ou « Rétablir » (`<nom>-auto`). Rien de choisi : la glissière est à ce que vaut l'automatique ; pas encore
 * su, elle est au repos, sans nombre. `regle(valeur)` : un nombre choisi, ou « auto ».
 */
export function setupSamplingControl($, id, nom, regle = () => {}) {
  const glissiere = $(id),
    boite = $(nom + '-value'),
    reprise = $(nom + '-auto'),
    bornes = () => [Number(glissiere.min), Number(glissiere.max)],
    entier = () => Number.isInteger(Number(glissiere.step));
  let choisi = null,
    conseille = null;
  const vaut = () => choisi ?? conseille;
  function montrer() {
    const [bas, haut] = bornes(),
      nombre = vaut(),
      dit = nombre === null ? '' : nombreDit(nombre);
    glissiere.value = String(nombre ?? (bas + haut) / 2);
    glissiere.classList.toggle('au-repos', nombre === null);
    glissiere.setAttribute('aria-valuetext', dit || 'Automatique');
    boite.value = dit;
    reprise.textContent = choisi === null ? 'Automatique' : 'Rétablir';
    reprise.classList.toggle('on', choisi !== null);
    reprise.setAttribute('aria-disabled', String(choisi === null));
    reprise.dataset.tip =
      choisi === null
        ? 'La valeur conseillée pour ce modèle'
        : conseille === null
          ? 'Reprendre la valeur conseillée pour ce modèle'
          : `Reprendre ${nombreDit(conseille)}, la valeur conseillée pour ce modèle`;
  }
  function choisir(nombre) {
    choisi = nombre;
    montrer();
    regle(nombre);
  }
  /** Ce qui est tapé, pris s'il est dans les bornes ; sinon la case revient à ce qui vaut. */
  function saisir() {
    const tape = boite.value.trim().replace(',', '.'),
      nombre = Number(tape),
      [bas, haut] = bornes();
    if (!tape || !(nombre >= bas && nombre <= haut) || (entier() && !Number.isInteger(nombre)) || nombre === vaut())
      return montrer();
    choisir(nombre);
  }
  /** `chosen` : le sien (rien ou « auto » : automatique) ; `automatic` : ce que vaut l'automatique (`null` : pas su). */
  function setValues({ chosen, automatic = null } = {}) {
    choisi = typeof chosen === 'number' ? chosen : null;
    conseille = automatic;
    montrer();
  }
  glissiere.oninput = () => {
    glissiere.classList.remove('au-repos');
    boite.value = nombreDit(Number(glissiere.value));
    glissiere.setAttribute('aria-valuetext', boite.value);
  };
  glissiere.onchange = () => choisir(Number(glissiere.value));
  boite.onchange = saisir;
  boite.onkeydown = event => {
    if (event.key === 'Enter') {
      event.preventDefault();
      saisir();
    } else if (event.key === 'Escape') montrer();
  };
  reprise.onclick = () => {
    if (choisi === null) return;
    choisi = null;
    montrer();
    regle('auto');
  };
  setValues();
  return { setValues, saisir };
}

/**
 * A window closed by a click beside it: pressed and released outside its box. `empty(element, event)`:
 * an element of the window that counts as beside it too (a part of its box with nothing in it), at
 * the point of the event.
 */
export function dismissSettingsOnOutsideClick(dialog, requestClose = () => dialog.close(), { empty = () => false } = {}) {
  let startedOutside = false;
  const beyond = event => {
    const bounds = dialog.getBoundingClientRect();
    return (
      event.target === dialog &&
      (event.clientX < bounds.left ||
        event.clientX > bounds.right ||
        event.clientY < bounds.top ||
        event.clientY > bounds.bottom)
    );
  };
  // What is under the pointer when it is released. A press in an empty part released on what the
  // window shows (a drag, a selection of text ended on the text) sends its click to what holds both,
  // an empty part again: the element at that point says where it really ended.
  const releasedOn = event => globalThis.document?.elementFromPoint?.(event.clientX, event.clientY) ?? event.target;
  dialog.addEventListener('pointerdown', event => {
    startedOutside = beyond(event) || empty(event.target, event);
  });
  dialog.addEventListener('pointercancel', () => {
    startedOutside = false;
  });
  // (0.6.194, audit of 21/11, B13) The second click of a double click (or a third) never closes it: the
  // first one opened it. A sound double-clicked in the Studio or the Archives showed its take, and the
  // second click, beside its narrow window, closed it at once.
  const again = event => event.detail >= 2;
  dialog.addEventListener('click', event => {
    if (startedOutside && !again(event) && (beyond(event) || (empty(event.target, event) && empty(releasedOn(event), event)))) requestClose();
    startedOutside = false;
  });
  dialog.addEventListener('close', () => {
    startedOutside = false;
  });
}
