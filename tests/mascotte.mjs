/** La mascotte (public/vivant/mascotte.mjs) : ce qu'elle dit du LLM dans les Paramètres, et du logo à la fin de l'installation. */
import test from 'node:test';
import assert from 'node:assert/strict';
import { humeurs } from '../public/parametres/logos.mjs';
import { LOGO, RAYON } from '../public/vivant/mascotte/dessin.mjs';
import { Mascotte } from '../public/vivant/mascotte/corps.mjs';

/** Son dessin, réduit aux pièces qu'elle tient : chacune garde ce qu'on y écrit. */
function dessin() {
  const pieces = { lumiere: 1, haut: 1, bas: 1, racine: 3, bout: 3, coupe: 1, cadre: 1, carre: 9, petale: 3, corps: 1, tete: 1, visage: 1, oeil: 2, eclat: 2, paupiere: 2, bouche: 1, etonne: 1 },
    toutes = Object.entries(pieces).flatMap(([p, n]) => Array.from({ length: n }, () => ({ dataset: { p }, traits: {}, setAttribute(nom, valeur) { this.traits[nom] = String(valeur); } })));
  return { querySelectorAll: () => toutes, getBoundingClientRect: () => ({ left: 0, top: 0, width: 98, height: 73 }), de: p => toutes.filter(une => une.dataset.p === p).map(une => une.traits) };
}
const vivre = (elle, secondes) => { for (let i = 0; i < 30 * secondes; i++) elle.pas(1 / 30); };

test('dans les Paramètres : LLM arrêté, elle dort ; il se charge, elle ouvre l’œil ; prêt, elle sourit un instant ; un clic la surprend', () => {
  const dites = [], minuteries = [];
  const { suivre, toucher } = humeurs({ va: ({ humeur }, vite) => dites.push(humeur + (vite ? ' d’emblée' : '')) }, {
    setTimeout: faire => minuteries.push(faire),
    clearTimeout: numero => numero && (minuteries[numero - 1] = () => {}),
  });
  const passe = () => minuteries.splice(0).forEach(faire => faire());
  suivre('veille');
  suivre('veille');
  suivre('charge');
  suivre('repos');
  assert.deepEqual(dites.splice(0), ['endormi d’emblée', 'curieux', 'content']);
  // Il répond pendant qu'elle sourit, puis finit : rien ne change pour elle.
  suivre('travaille');
  suivre('repos');
  passe();
  assert.deepEqual(dites.splice(0), ['calme']);
  suivre('veille');
  toucher();
  passe();
  assert.deepEqual(dites, ['endormi', 'surpris', 'endormi']);
});

test('elle regarde la souris, et la lumière en vient', () => {
  const d = dessin(), elle = new Mascotte(d), oeil = () => Number(/translate\((\S+)/.exec(d.de('oeil')[0].transform)[1]);
  elle.regarde([900, 40]);
  vivre(elle, 1);
  const droite = [oeil(), Number(d.de('eclat')[0].cx)];
  elle.regarde([-800, 40]);
  vivre(elle, 1);
  assert.ok(droite[0] > 26.5 && oeil() < 22.5, `${droite[0]} puis ${oeil()}`);
  assert.ok(droite[1] > 0 && Number(d.de('eclat')[0].cx) < 0);
});

test('à l’installation : d’abord le logo, sans visage, allumé pièce par pièce ; à la fin, elle en sort', () => {
  const d = dessin(), elle = new Mascotte(d), teintes = () => new Set(d.de('carre').slice(0, 7).filter((_, i) => i % 3 === 0).map(c => c.fill));
  elle.va({ mascotte: 0, part: 0 }, true);
  vivre(elle, 0.5);
  assert.deepEqual([d.de('visage')[0].opacity, d.de('petale').every(p => p.display === 'none')], ['0.00', true]);
  assert.ok(d.de('carre')[0].d.includes(`A${(LOGO.branchies[0].h / 2).toFixed(2)}`) && d.de('tete')[0].d.includes(`A${RAYON}`), 'ses trois branchies sont celles du logo');
  const eteinte = d.de('haut')[0]['stop-color'];
  assert.equal(teintes().size, 1);
  elle.va({ part: 0.4 });
  elle.pas(1 / 30);
  assert.ok(teintes().size > 1 && d.de('haut')[0]['stop-color'] === eteinte, 'les branchies d’abord, l’une après l’autre');
  elle.va({ part: 1 });
  elle.pas(1 / 30);
  assert.notEqual(d.de('haut')[0]['stop-color'], eteinte);
  elle.va({ part: null, mascotte: 1 });
  vivre(elle, 1.2);
  assert.deepEqual([d.de('visage')[0].opacity, d.de('petale').some(p => p.display === 'none')], ['1.00', false]);
});

test('« moins d’animations » : elle est où elle doit être tout de suite, et n’en bouge plus', () => {
  const d = dessin(), elle = new Mascotte(d, { calme: true }), vue = () => JSON.stringify([d.de('cadre'), d.de('carre'), d.de('petale'), d.de('oeil')]);
  elle.va({ humeur: 'endormi' });
  elle.pas(1 / 30);
  const avant = vue();
  vivre(elle, 5);
  assert.equal(vue(), avant);
});
