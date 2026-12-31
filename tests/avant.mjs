/** « Upscale » et « Interpoler » avant de cliquer (public/studio/suite/avant/) : ce qui est montré est vrai, ce qui viendra est vide. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { cases, instants } from '../public/studio/suite/avant/bande.mjs';
import { coinDetaille } from '../public/studio/suite/avant/cadres.mjs';

test('la bande : autant de places vides entre deux vraies images que le modèle en fera', () => {
  const dite = facteur => cases(facteur).map(vraie => (vraie ? 'I' : '_')).join('');
  assert.deepEqual([2, 3, 4, 8].map(dite), ['I_I_I', 'I__I', 'I___I', 'I_______I']);
});

test('les vraies images de la bande se suivent, depuis celle de l’écran, et ne dépassent pas la fin', () => {
  const rangs = (...donnees) => instants(...donnees).map(instant => instant * 24);
  assert.deepEqual(rangs(0, 3, 24, 5).map(Math.floor), [0, 1, 2]);
  // Le lecteur dit 2,0833 s : l'image 50, pas la 49.
  assert.deepEqual(rangs(50 / 24, 3, 24, 5).map(Math.floor), [50, 51, 52]);
  assert.deepEqual(rangs(5, 3, 24, 5).map(Math.floor), [117, 118, 119]);
  // Au milieu de chaque image : aucune n'est lue deux fois.
  assert.ok(rangs(1, 3, 24, 5).every(rang => Math.abs(rang % 1 - 0.5) < 1e-6));
});

test('la loupe s’ouvre sur un détail, pas sur un ciel', () => {
  const large = 40, haut = 24, points = new Uint8ClampedArray(large * haut * 4).fill(200);
  for (let y = 12; y < 18; y++) for (let x = 26; x < 32; x++) points.fill((x + y) % 2 ? 0 : 255, 4 * (y * large + x), 4 * (y * large + x) + 3);
  const { x, y } = coinDetaille(points, large, 6);
  assert.ok(Math.abs(x * large - 29) <= 2 && Math.abs(y * haut - 15) <= 2, `${x * large}, ${y * haut}`);
  // Une image unie : son milieu.
  const { x: milieu } = coinDetaille(new Uint8ClampedArray(large * haut * 4).fill(90), large, 6);
  assert.equal(milieu, 0.5);
});
