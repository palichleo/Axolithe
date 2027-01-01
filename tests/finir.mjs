/** « Upscale » et « Interpoler » (public/studio/suite/finir/) : ce qui s'annonce avant le clic est ce que le moteur fera. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { cases, instants } from '../public/studio/suite/finir/bande.mjs';
import { facteurDe, refusDeLaCarte, tailleFinie } from '../public/studio/suite/finir/calcul.mjs';

const dite = taille => taille && taille.width + ' × ' + taille.height,
  carre = cote => ({ width: cote, height: cote });

test('la taille annoncée est celle du moteur : tenue par son plus grand côté, arrondie comme lui, chaque passe comptée', () => {
  const faite = (regles, de, facteur) => dite(tailleFinie(regles, de, facteur)),
    seedvr = { maxSide: 8192 },
    esrgan = { maxSide: 3840, even: true };
  assert.equal(faite(seedvr, { width: 2688, height: 1536 }, 2), '5376 × 3072');
  // 10752 × 6144 tenu à 8192 : 4681,14 au pair, comme Python.
  assert.equal(faite(seedvr, { width: 2688, height: 1536 }, 4), '8192 × 4681');
  // 1607,4 amené à un côté pair.
  assert.equal(faite(esrgan, { width: 3440, height: 1440 }, 2), '3840 × 1608');
  // Deux passes : × 2 deux fois, tenu à 2048 (runner/pipelines/seedvr2.py, _sizes) ; une passe qui n'y gagne rien n'est pas comptée.
  assert.equal(faite({ maxSide: 2048 }, { width: 640, height: 366 }, 2), '1280 × 732');
  assert.equal(faite({ maxSide: 2048, passes: 2 }, { width: 640, height: 366 }, 2), '2048 × 1171');
  assert.equal(faite({ maxSide: 1280, passes: 3 }, { width: 640, height: 366 }, 2), '1280 × 732');
  // Une prise venue d'ailleurs, sans sa taille : rien à annoncer.
  assert.equal(tailleFinie(seedvr, null, 2), null);
});

test('un facteur trop grand pour la carte laisse la place à un plus petit qu’elle tient ; sans aucun, la raison le nomme', () => {
  // Ce que le moteur dit d'une RTX 4070 SUPER de 12 Go : 5120 × 5120 s'y fait, 6144 × 6144 non.
  const regles = { key: 'scale', choices: [2, 4], standard: 2, maxSide: 8192, maxPixels: 35320320 },
    trop = (facteur, cote) => `× ${facteur} donnerait ${cote} × ${cote} : c’est trop pour la mémoire de la carte graphique de cet ordinateur.`;
  assert.deepEqual([1024, 1280].map(cote => facteurDe({ ...regles, standard: 4 }, carre(cote))), [4, 4]);
  assert.deepEqual([1536, 2048].map(cote => facteurDe({ ...regles, standard: 4 }, carre(cote))), [2, 2]);
  assert.equal(facteurDe(regles, carre(4096)), 2);
  assert.equal(refusDeLaCarte(regles, carre(4096), 2), trop(2, 8192));
  // Un facteur que le modèle fixe se refuse de même ; au point près.
  assert.equal(facteurDe({ factor: 4, maxPixels: regles.maxPixels }, carre(2048)), 4);
  assert.equal(refusDeLaCarte({ factor: 4, maxPixels: regles.maxPixels }, carre(2048), 4), trop(4, 8192));
  assert.deepEqual([4096 ** 2, 4096 ** 2 - 1].map(maxPixels => refusDeLaCarte({ maxPixels }, carre(1024), 4)), ['', trop(4, 4096)]);
  // Sa mémoire inconnue, ou la prise sans sa taille : rien n'est refusé, le serveur répondra.
  assert.deepEqual([refusDeLaCarte({ maxSide: 8192 }, carre(4096), 2), refusDeLaCarte(regles, null, 4)], ['', '']);
});

test('la bande : autant de places à venir entre deux vraies images que le modèle en fera', () => {
  const vue = facteur => cases(facteur).map(vraie => (vraie ? 'I' : '_')).join('');
  assert.deepEqual([2, 3, 4, 8].map(vue), ['I_I_I', 'I__I', 'I___I', 'I_______I']);
});

test('ses images se suivent depuis celle de l’écran, à intervalles égaux, et ne dépassent pas la fin', () => {
  const ecarts = liste => liste.slice(1).map((instant, rang) => Number((instant - liste[rang]).toFixed(6)));
  assert.deepEqual(instants(2, 5, 10).map(instant => Number(instant.toFixed(3))), [2.1, 2.3, 2.5, 2.7, 2.9]);
  const auBout = instants(9.9, 5, 10);
  assert.deepEqual([ecarts(auBout), auBout.every(instant => instant >= 9 && instant < 10)], [[0.2, 0.2, 0.2, 0.2], true]);
  // Une vidéo plus courte que la bande : toute sa longueur.
  assert.deepEqual(instants(0, 5, 0.5).map(instant => Number(instant.toFixed(3))), [0.05, 0.15, 0.25, 0.35, 0.45]);
});
