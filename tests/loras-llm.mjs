import test from 'node:test';
import assert from 'node:assert/strict';
import { choixDUnLora, nomsDesLoras } from '../public/composants/loras.mjs';

test('Les LoRA du menu : ceux qui vont d’abord, les autres grisés avec leur raison, « Choisir un fichier » en dernier', () => {
  const fichiers = [
      { path: '/m/autre.gguf', reason: '« autre.gguf » est fait pour un autre modèle (llama).' },
      { path: '/m/style.gguf', reason: '' },
      { path: '/loras/style.gguf', reason: '' },
      { path: '/m/pris.gguf', reason: '' },
    ],
    choisis = [{ path: '/m/pris.gguf', strength: 1, on: true }];
  let voulue = null;
  const lignes = choixDUnLora({ choisis, fichiers, changer: liste => (voulue = liste), choisirUnFichier: () => (voulue = 'fichier') });
  assert.deepEqual(
    lignes.map(ligne => ligne && [ligne.mot, ligne.eteint ?? null]),
    [
      ['style (m)', null],
      ['style (loras)', null],
      ['autre', '« autre.gguf » est fait pour un autre modèle (llama).'],
      null,
      ['Choisir un fichier', null],
    ],
  );
  lignes[1].action();
  assert.deepEqual(voulue, [...choisis, { path: '/loras/style.gguf', strength: 1, on: true }]);
  lignes.at(-1).action();
  assert.equal(voulue, 'fichier');
  // Rien dans les dossiers : il ne reste que le fichier à choisir, sans filet au-dessus.
  assert.equal(choixDUnLora({ choisis: [], fichiers: [] }).length, 1);
});

test('Deux LoRA du même nom se distinguent par leur dossier', () => {
  const noms = nomsDesLoras(['C:\\m\\un\\a.gguf', 'C:\\m\\deux\\a.gguf', 'C:\\m\\b.GGUF']);
  assert.deepEqual([...noms.values()], ['a (un)', 'a (deux)', 'b']);
});
