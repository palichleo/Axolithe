/** La taille de la prochaine création, au bord du cadre (public/studio/ecran/bord.mjs) : sur l'écran montré, et sans bouger sous la main. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { bordDuCadre } from '../public/studio/ecran/bord.mjs';

const boite = nom => ({
  nom,
  style: {},
  dataset: {},
  parentElement: null,
  append(enfant) {
    enfant.parentElement = this;
  },
  remove() {
    this.parentElement = null;
  },
});

function studio() {
  const bobine = boite('bobine'), ecran = boite('écran'), porte = boite('porte');
  const face = boite('bouton'), shapePicker = { element: boite('choix'), face, open: false, update() {}, close: () => (shapePicker.open = false) };
  const etat = { aimed: [], screenOn: 'media', bound: null };
  const parties = bordDuCadre({
    etat, shapePicker, node: () => porte, aiTarget() {}, shapeModel: () => ({}),
    $: () => ({ querySelector: () => bobine }),
  });
  return { ...parties, etat, porte, face, shapePicker, ecran, ou: () => porte.parentElement?.nom ?? null };
}

test('elle suit l’écran montré : celui du Studio, ou la bobine ; elle dit « À créer » quand autre chose y est', () => {
  const s = studio();
  s.tailleAuBord({}, { box: s.ecran, record: null }, false);
  assert.deepEqual([s.ou(), s.face.dataset.mot], ['écran', '']);
  s.etat.screenOn = 'reel';
  s.poserAuBord();
  assert.deepEqual([s.ou(), s.face.dataset.mot], ['bobine', 'À créer']);
  s.etat.screenOn = 'media';
  s.tailleAuBord({}, { box: s.ecran, record: {} }, false);
  assert.deepEqual([s.ou(), s.face.dataset.mot], ['écran', 'À créer']);
  // Un son, « Upscale » : rien à régler, et la bobine qui revient ne la ramène pas.
  s.tailleAuBord({}, { box: s.ecran, record: {} }, true);
  s.etat.screenOn = 'reel';
  s.poserAuBord();
  assert.equal(s.ou(), null);
});

test('son panneau ouvert, elle reste où elle était pendant que le cadre change ; fermé, elle rejoint le bord', () => {
  const s = studio(), avant = globalThis.getComputedStyle;
  let bord = '454px';
  globalThis.getComputedStyle = () => ({ top: bord });
  try {
    s.tailleAuBord({}, { box: s.ecran, record: null }, false);
    s.shapePicker.open = true;
    s.tenirAuBord();
    bord = '361px';
    s.tenirAuBord();
    assert.equal(s.porte.style.top, '454px');
    s.shapePicker.open = false;
    s.tenirAuBord();
    assert.equal(s.porte.style.top, '');
  } finally {
    globalThis.getComputedStyle = avant;
  }
});
