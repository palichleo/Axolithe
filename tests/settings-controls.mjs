import test from 'node:test';
import * as settingsControls from '../public/settings-controls.mjs';
import assert from 'node:assert/strict';
import {
  CONTEXT_SIZES,
  contextsUpTo,
  setupContextControl,
  setupSamplingControl,
  dismissSettingsOnOutsideClick,
} from '../public/settings-controls.mjs';

/** Une commande de la page, sans page : sa valeur, ses attributs, ses classes. */
function commande(traits = {}) {
  const classes = new Set();
  return {
    value: '0',
    textContent: '',
    attributes: {},
    dataset: {},
    style: { setProperty() {} },
    setAttribute(name, value) {
      this.attributes[name] = String(value);
    },
    classList: {
      add: nom => classes.add(nom),
      remove: nom => classes.delete(nom),
      contains: nom => classes.has(nom),
      toggle: (nom, oui) => (oui ? classes.add(nom) : classes.delete(nom)),
    },
    ...traits,
  };
}

/** Le contexte total : ses crans dessinés, ce que la page a demandé de garder. */
function contexte() {
  const saisie = commande(),
    dessins = [],
    marks = {
      ownerDocument: { createElement: () => ({ style: {} }) },
      replaceChildren: (...parts) => dessins.push(parts),
    },
    gardes = [],
    ui = setupContextControl(id => (id === 'context-size' ? saisie : marks), taille => gardes.push(taille));
  const crans = () => dessins.at(-1).filter(part => part.className.startsWith('notch-label')),
    lacher = rang => {
      saisie.value = String(rang);
      saisie.oninput();
      saisie.onchange();
    };
  return { saisie, ui, gardes, lacher, crans: () => crans().map(part => part.textContent.replace('\u202f', ' ')), trop: () => crans().filter(part => part.className.endsWith(' trop')).length };
}

test('le contexte total : ses crans de 32 K à 1 M, gardé quand la poignée est lâchée', () => {
  const { saisie, ui, gardes, lacher, crans, trop } = contexte();
  assert.deepEqual([ui.value(), saisie.max, crans(), trop()], [32768, '5', ['32 K', '64 K', '128 K', '256 K', '512 K', '1 M'], 0]);
  for (const [rang, tokens] of CONTEXT_SIZES.entries()) {
    lacher(rang);
    assert.equal(ui.value(), tokens);
    assert.equal(saisie.attributes['aria-valuetext'].replace(/\s/g, ''), `${tokens}tokens`);
  }
  assert.deepEqual(gardes, [...CONTEXT_SIZES]);
});

test('au-delà de ce que le modèle prend, les crans sont grisés et ne se choisissent pas', () => {
  const { saisie, ui, gardes, lacher, crans, trop } = contexte();
  ui.setValues({ contextSize: 32768, contextMax: 262144 });
  assert.deepEqual([saisie.max, trop(), ui.value()], ['5', 2, 32768]);
  lacher(5);
  assert.deepEqual([ui.value(), saisie.value, gardes], [262144, '3', [262144]]);
  // What a model takes is not always one of the choices: it takes the place of the next one.
  ui.setValues({ contextSize: 32768, contextMax: 128000 });
  assert.deepEqual([crans(), trop()], [['32 K', '64 K', '125 K', '256 K', '512 K', '1 M'], 3]);
  lacher(5);
  assert.equal(ui.value(), 128000);
  assert.deepEqual(contextsUpTo(128000), [32768, 65536, 128000]);
  // A model that says less than the least context keeps that one; one that says more than the largest, or nothing.
  assert.deepEqual(contextsUpTo(8192), [32768]);
  assert.deepEqual(contextsUpTo(4194304), [...CONTEXT_SIZES]);
  assert.deepEqual(contextsUpTo(undefined), [...CONTEXT_SIZES]);
  // A context kept beyond what the model takes stays shown and chosen: never changed in silence.
  ui.setValues({ contextSize: 262144, contextMax: 131072 });
  assert.deepEqual([ui.value(), saisie.value, trop()], [262144, '3', 2]);
  // Entre deux choix (écrit à la main), il a son cran et les autres restent.
  ui.setValues({ contextSize: 49152, contextMax: 131072 });
  assert.deepEqual([ui.value(), crans()], [49152, ['32 K', '48 K', '64 K', '128 K', '256 K', '512 K', '1 M']]);
  // The rule of every LLM: no context under 32 K, none over the largest choice.
  for (const contextSize of [1024, 32767, 2097152]) assert.throws(() => ui.setValues({ contextSize }), /Contexte invalide/);
});

/** Température, Top P ou Top K : sa glissière, sa case, son « Automatique ». */
function reponse(nom, bornes) {
  const nodes = new Map([['glissiere', commande(bornes)], [nom + '-value', commande()], [nom + '-auto', commande()]]),
    gardes = [],
    ui = setupSamplingControl(id => nodes.get(id), 'glissiere', nom, valeur => gardes.push(valeur)),
    [glissiere, boite, reprise] = [...nodes.values()];
  const vu = () => [boite.value, reprise.textContent, reprise.attributes['aria-disabled'], glissiere.classList.contains('au-repos')];
  const taper = (texte, geste = 'change') => {
    boite.value = texte;
    if (geste === 'change') boite.onchange();
    else boite.onkeydown({ key: geste, preventDefault() {} });
  };
  return { ui, glissiere, boite, reprise, gardes, vu, taper };
}

test('une réponse : « Automatique » à la valeur conseillée, un nombre choisi, « Rétablir » le rend', () => {
  const { ui, glissiere, reprise, gardes, vu } = reponse('temperature', { min: '0', max: '2', step: '0.05' });
  // Pas encore sue : sans nombre, la glissière au repos, jamais 0.
  assert.deepEqual([vu(), glissiere.value, glissiere.attributes['aria-valuetext']], [['', 'Automatique', 'true', true], '1', 'Automatique']);
  assert.equal(reprise.dataset.tip, 'La valeur conseillée pour ce modèle');
  ui.setValues({ automatic: null });
  assert.equal(vu()[0], '');
  ui.setValues({ automatic: 0.7 });
  assert.deepEqual([vu(), glissiere.value], [['0,7', 'Automatique', 'true', false], '0.7']);
  // « Automatique » ne fait rien tant que rien n'est choisi.
  reprise.onclick();
  assert.deepEqual(gardes, []);
  // Pendant le geste, le nombre suit ; lâchée, elle est gardée. Zéro en est une.
  glissiere.value = '0';
  glissiere.oninput();
  assert.deepEqual([vu()[0], gardes], ['0', []]);
  glissiere.onchange();
  assert.deepEqual([vu(), gardes], [['0', 'Rétablir', 'false', false], [0]]);
  assert.equal(reprise.dataset.tip, 'Reprendre 0,7, la valeur conseillée pour ce modèle');
  reprise.onclick();
  assert.deepEqual([vu(), gardes], [['0,7', 'Automatique', 'true', false], [0, 'auto']]);
  // Celle gardée est montrée, même sans savoir ce que vaut l'automatique.
  ui.setValues({ chosen: 0.63 });
  assert.deepEqual(vu(), ['0,63', 'Rétablir', 'false', false]);
  assert.equal(reprise.dataset.tip, 'Reprendre la valeur conseillée pour ce modèle');
});

test('un nombre tapé : virgule ou point, ignoré hors des bornes, et rien quand il ne change rien', () => {
  const { ui, gardes, vu, taper } = reponse('top-p', { min: '0', max: '1', step: '0.01' });
  ui.setValues({ automatic: 0.95 });
  for (const tape of ['0,8', '0.5', ' 1 ', '0']) taper(tape);
  assert.deepEqual(gardes, [0.8, 0.5, 1, 0]);
  ui.setValues({ automatic: 0.95 });
  for (const faux of ['1,01', '-0,1', 'abc', '', '  ', '0,95']) {
    taper(faux);
    assert.deepEqual(vu(), ['0,95', 'Automatique', 'true', false], faux);
  }
  assert.equal(gardes.length, 4);
  // Entrée le prend ; Échap rend celui d'avant.
  taper('0,4', 'Enter');
  assert.deepEqual(gardes.at(-1), 0.4);
  taper('0,9', 'Escape');
  assert.deepEqual([vu()[0], gardes.length], ['0,4', 5]);
});

test('top K : un nombre entier, de 0 (sans limite) à 200', () => {
  const { ui, gardes, vu, taper } = reponse('top-k', { min: '0', max: '200', step: '1' });
  ui.setValues({ automatic: 0 });
  assert.deepEqual(vu(), ['0', 'Automatique', 'true', false]);
  for (const faux of ['201', '-1', '1,5']) taper(faux);
  assert.deepEqual(gardes, []);
  taper('200');
  taper('40');
  assert.deepEqual([gardes, vu()[0]], [[200, 40], '40']);
});

test('settings close on a backdrop click and stay open after inside clicks or slider drags', () => {
  const listeners = {};
  let closed = 0;
  const dialog = {
    addEventListener(name, fn) {
      listeners[name] = fn;
    },
    getBoundingClientRect: () => ({ left: 100, right: 600, top: 80, bottom: 700 }),
    close: () => {
      closed++;
    },
  };
  dismissSettingsOnOutsideClick(dialog);
  const event = (x, y, target = dialog) => ({ clientX: x, clientY: y, target });
  listeners.pointerdown(event(200, 100, {}));
  listeners.click(event(200, 100, {}));
  assert.equal(closed, 0);
  listeners.pointerdown(event(200, 100, {}));
  listeners.click(event(20, 10));
  assert.equal(closed, 0);
  listeners.pointerdown(event(20, 10));
  listeners.click(event(20, 10));
  assert.equal(closed, 1);
  listeners.pointerdown(event(20, 10));
  listeners.pointercancel();
  listeners.click(event(20, 10));
  assert.equal(closed, 1);
});
test('a take opened closes on a click in the empty margins of its window, not on the take, its panel or its arrows', () => {
  const listeners = {};
  let closed = 0;
  const dialog = {
      addEventListener(name, fn) {
        listeners[name] = fn;
      },
      // The window of 1180 px around a narrow take (9:16) and its panel.
      getBoundingClientRect: () => ({ left: 115, right: 1295, top: 60, bottom: 830 }),
      close: () => closed++,
    },
    layout = { classList: { contains: name => name === 'media-details-layout' } },
    inside = { classList: { contains: () => false } };
  dismissSettingsOnOutsideClick(dialog, undefined, {
    empty: target => target === dialog || target?.classList?.contains('media-details-layout'),
  });
  const press = (x, y, target) => {
    listeners.pointerdown({ clientX: x, clientY: y, target });
    listeners.click({ clientX: x, clientY: y, target });
  };
  // The take, its panel, an arrow: it stays.
  press(500, 400, inside);
  assert.equal(closed, 0);
  // Its margins: the padding of the window (the window itself) and the grid around the take.
  press(160, 400, dialog);
  assert.equal(closed, 1);
  press(260, 400, layout);
  assert.equal(closed, 2);
  // Pressed on the take and released in a margin (a selection, a drag): it stays.
  listeners.pointerdown({ clientX: 500, clientY: 400, target: inside });
  listeners.click({ clientX: 260, clientY: 400, target: layout });
  assert.equal(closed, 2);
  // Outside its box, as before.
  press(20, 10, dialog);
  assert.equal(closed, 3);
});
test('pressed in a margin and released on the take or its words, the window stays: what is under the pointer decides', t => {
  const listeners = {};
  let closed = 0,
    under = null;
  const previous = globalThis.document;
  // As Chromium does: the click of a press and a release on two elements goes to what holds both
  // (the grid, the window), and `elementFromPoint` gives the element where it was released.
  globalThis.document = { elementFromPoint: () => under };
  t.after(() => {
    globalThis.document = previous;
  });
  const dialog = {
      addEventListener(name, fn) {
        listeners[name] = fn;
      },
      getBoundingClientRect: () => ({ left: 115, right: 1295, top: 60, bottom: 830 }),
      close: () => closed++,
    },
    layout = { classList: { contains: name => name === 'media-details-layout' } },
    inside = { classList: { contains: () => false } },
    seen = [];
  dismissSettingsOnOutsideClick(dialog, undefined, {
    empty: (target, event) => {
      seen.push(event?.clientX);
      return target === dialog || Boolean(target?.classList?.contains('media-details-layout'));
    },
  });
  const drag = (from, to, clicked) => {
    listeners.pointerdown({ clientX: from[0], clientY: from[1], target: from[2] });
    under = to[2];
    listeners.click({ clientX: to[0], clientY: to[1], target: clicked });
  };
  // From the gap between the take and its panel to the words of the panel (a selection of text).
  drag([700, 400, layout], [900, 400, inside], layout);
  assert.equal(closed, 0);
  // From the padding of the window to the take.
  drag([160, 400, dialog], [500, 400, inside], dialog);
  assert.equal(closed, 0);
  // Pressed and released in the margins: it closes, as before.
  drag([160, 400, dialog], [260, 400, layout], dialog);
  assert.equal(closed, 1);
  drag([260, 400, layout], [262, 401, layout], layout);
  assert.equal(closed, 2);
  // `empty` is given the event too (where the pointer is: the place of an arrow not shown).
  assert.ok(seen.length > 0 && seen.every(x => Number.isFinite(x)));
  // Outside the box, what is under the pointer is not asked: the backdrop closes, whatever is there.
  under = inside;
  listeners.pointerdown({ clientX: 20, clientY: 10, target: dialog });
  listeners.click({ clientX: 20, clientY: 10, target: dialog });
  assert.equal(closed, 3);
});
test('a window without empty parts: only its backdrop closes it, whatever is under the pointer', t => {
  const listeners = {};
  let closed = 0;
  const previous = globalThis.document,
    dialog = {
      addEventListener(name, fn) {
        listeners[name] = fn;
      },
      getBoundingClientRect: () => ({ left: 100, right: 600, top: 80, bottom: 700 }),
      close: () => closed++,
    };
  globalThis.document = { elementFromPoint: () => dialog };
  t.after(() => {
    globalThis.document = previous;
  });
  dismissSettingsOnOutsideClick(dialog);
  // Pressed inside, released on the backdrop (a slider dragged out): it stays.
  listeners.pointerdown({ clientX: 200, clientY: 100, target: {} });
  listeners.click({ clientX: 20, clientY: 10, target: dialog });
  assert.equal(closed, 0);
  // Inside its box, on the window itself (its padding): it stays.
  listeners.pointerdown({ clientX: 110, clientY: 90, target: dialog });
  listeners.click({ clientX: 110, clientY: 90, target: dialog });
  assert.equal(closed, 0);
  listeners.pointerdown({ clientX: 20, clientY: 10, target: dialog });
  listeners.click({ clientX: 20, clientY: 10, target: dialog });
  assert.equal(closed, 1);
});
test('the second click of a double click never closes a window: the first one opened it (0.6.194)', () => {
  // (Audit of 21/11, B13: a sound double-clicked in the Studio or the Archives showed its take, and the
  // second click, beside the narrow window, closed it at once.)
  const listeners = {};
  let closed = 0;
  const dialog = {
      addEventListener(name, fn) {
        listeners[name] = fn;
      },
      getBoundingClientRect: () => ({ left: 115, right: 1295, top: 60, bottom: 830 }),
      close: () => closed++,
    },
    layout = { classList: { contains: name => name === 'media-details-layout' } };
  dismissSettingsOnOutsideClick(dialog, undefined, {
    empty: target => target === dialog || Boolean(target?.classList?.contains('media-details-layout')),
  });
  const press = (x, y, target, detail) => {
    listeners.pointerdown({ clientX: x, clientY: y, target });
    listeners.click({ clientX: x, clientY: y, target, detail });
  };
  // Beside its box, in an empty part of it: the second click of a double click (and a third) leaves it open.
  press(20, 10, dialog, 2);
  press(260, 400, layout, 2);
  press(20, 10, dialog, 3);
  assert.equal(closed, 0);
  // A click of its own there closes it, as before.
  press(20, 10, dialog, 1);
  press(260, 400, layout, 1);
  assert.equal(closed, 2);
});
