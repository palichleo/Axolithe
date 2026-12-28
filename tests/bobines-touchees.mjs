import test from 'node:test';
import assert from 'node:assert/strict';
import { blocDesBobines } from '../public/conversations/bobines-touchees.mjs';
import { removalWords } from '../public/take-delete.mjs';
import { poserPage } from './fixtures/page.mjs';

const prises = (combien, media = 'video', nom = 'p', de = 'c') =>
  Array.from({ length: combien }, (_, i) => ({ de, cle: nom + i, media, numero: i + 1, image: '/' + i }));

test('(lot 351) la phrase : un seul nombre, le mot du genre, « prise » pour un mélange, le nom ou le nombre de bobines', () => {
  const renard = ['Le renard'],
    medias = (media, combien) => Array(combien).fill(media);
  assert.equal(removalWords([], renard), '');
  assert.equal(removalWords(medias('video', 1), renard), '1 vidéo sera retirée de la bobine «\u00a0Le renard\u00a0».');
  assert.equal(removalWords(medias('video', 5), renard), '5 vidéos seront retirées de la bobine «\u00a0Le renard\u00a0».');
  assert.equal(removalWords(medias('video', 20), ['A', 'B', 'C']), '20 vidéos seront retirées de 3 bobines.');
  assert.equal(removalWords(['image'], renard), '1 image sera retirée de la bobine «\u00a0Le renard\u00a0».');
  assert.equal(removalWords(['audio'], renard), '1 son sera retiré de la bobine «\u00a0Le renard\u00a0».');
  assert.equal(removalWords(['audio', 'audio'], renard), '2 sons seront retirés de la bobine «\u00a0Le renard\u00a0».');
  assert.equal(removalWords(['image', 'audio'], renard), '2 prises seront retirées de la bobine «\u00a0Le renard\u00a0».');
});

test('(lot 351) le bloc : rien sans bobine ; une vignette par prise, le nom de chaque bobine quand il y en a plusieurs', t => {
  poserPage(t);
  assert.equal(blocDesBobines({ bobines: [] }), null);
  const une = blocDesBobines({ bobines: [{ nom: 'Le renard', prises: prises(1) }] });
  assert.equal(une.querySelector('.bobines-nom'), null);
  assert.equal(une.querySelectorAll('.bobines-vignette').length, 1);
  // Vingt prises dans trois bobines, l'une dans deux : la phrase la compte une fois, chaque bobine la montre.
  const trois = blocDesBobines({
    bobines: [
      { nom: 'A', prises: prises(10) },
      { nom: 'B', prises: prises(10, 'video', 'q') },
      { nom: 'C', prises: prises(1) },
    ],
  });
  assert.equal(trois.querySelector('.bobines-phrase').textContent, '20 vidéos seront retirées de 3 bobines.');
  assert.deepEqual(trois.querySelectorAll('.bobines-nom').map(nom => nom.textContent), ['A', 'B', 'C']);
  assert.equal(trois.querySelectorAll('.bobines-vignette').length, 21);
  // Une seule conversation de la réponse : la ligne de la Corbeille.
  assert.equal(blocDesBobines({ bobines: [{ nom: 'A', prises: prises(2) }] }, 'autre'), null);
  // Un son sans vignette, et une bobine qui ne se lit pas.
  const son = blocDesBobines({ bobines: [{ nom: 'A', prises: [{ de: 'c', cle: 's', media: 'audio', numero: null, image: null }] }], illisible: true });
  assert.equal(son.querySelector('.bobines-vignette').getAttribute('aria-label'), 'Son');
  assert.deepEqual(
    son.querySelectorAll('.bobines-phrase').map(phrase => phrase.textContent),
    ['1 son sera retiré de la bobine «\u00a0A\u00a0».', 'Impossible de vérifier ce que vos bobines utilisent.'],
  );
});
