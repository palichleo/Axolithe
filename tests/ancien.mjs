import test from 'node:test';
import assert from 'node:assert/strict';
import { avant } from '../public/ancien-nom.mjs';
import { phrase, setupAncien } from '../public/parametres/ancien.mjs';

function page({ gardees = true, repond }) {
  const elements = {},
    demandes = [];
  let relues = 0;
  const $ = id =>
    (elements[id] ??= {
      dataset: { settingsKeywords: 'reprendre' },
      textContent: '',
      attributs: {},
      setAttribute(nom, valeur) {
        this.attributs[nom] = valeur;
      },
      removeAttribute(nom) {
        delete this.attributs[nom];
      },
      getAttribute(nom) {
        return this.attributs[nom] ?? null;
      },
    });
  const api = async (route, corps) => {
    demandes.push([route, corps]);
    return Response.json(await repond(route, corps, elements));
  };
  const ancien = setupAncien({ $, api, gardees: () => gardees, relire: async () => relues++ });
  ancien.peindre();
  return { $, demandes, relues: () => relues };
}

test('ce qui est retrouvé se dit en une phrase', () => {
  assert.equal(
    phrase({ conversations: 30, creations: 159, references: 1, bobines: 0 }),
    '30 conversations, 159 créations et 1 référence de plus.',
  );
  assert.equal(phrase({ conversations: 1, creations: 0, references: 0, bobines: 0 }), '1 conversation de plus.');
  assert.equal(phrase({ conversations: 0, creations: 0, references: 0, bobines: 0 }), 'Rien de plus à retrouver.');
  assert.equal(
    phrase({ conversations: 2, creations: 0, references: 0, bobines: 0, illisibles: 1 }),
    '2 conversations de plus. 1 conversation illisible y reste.',
  );
});

test('le choix s’ouvre sur le dossier connu, la page relit ce qui est revenu', async () => {
  const p = page({
    repond: (route, corps, elements) => {
      if (route === 'files/choose') return { path: 'D:/ancien' };
      if (!corps) return { dossier: 'D:/connu' };
      // Pendant la copie, un second appui ne fait rien.
      assert.equal(elements['ancien-dit'].textContent, 'Copie en cours…');
      assert.equal(elements['ancien-choisir'].dataset.tip, 'Copie en cours');
      return { conversations: 2, creations: 1, references: 0, bobines: 0, illisibles: 0 };
    },
  });
  assert.equal(p.$('ancien-nom').textContent, avant('Ancien Axolithe'));
  await p.$('ancien-choisir').onclick();
  assert.deepEqual(p.demandes, [
    ['ancien', undefined],
    ['files/choose', { kind: 'project', initialPath: 'D:/connu' }],
    ['ancien', { dossier: 'D:/ancien' }],
  ]);
  assert.equal(p.$('ancien-dit').textContent, '2 conversations et 1 création de plus.');
  assert.equal(p.relues(), 1);
  assert.equal(p.$('ancien-choisir').getAttribute('aria-disabled'), null);
});

test('rien n’est choisi, ou le dossier est refusé : rien ne se relit, et le refus se lit', async () => {
  const annule = page({ repond: route => (route === 'files/choose' ? { path: null } : { dossier: null }) });
  await annule.$('ancien-choisir').onclick();
  assert.equal(annule.demandes.length, 2);
  assert.equal(annule.$('ancien-dit').textContent, '');
  const refuse = page({
    repond: (route, corps) => {
      if (route === 'ancien' && corps) throw new Error('Pas un ancien dossier.');
      return { path: 'D:/x', dossier: null };
    },
  });
  await refuse.$('ancien-choisir').onclick();
  assert.equal(refuse.$('ancien-dit').textContent, 'Pas un ancien dossier.');
  assert.equal(refuse.relues() + annule.relues(), 0);
});

test('les conversations ne sont pas conservées : grisé, avec sa raison', async () => {
  const p = page({ gardees: false, repond: () => assert.fail('rien ne se demande') });
  assert.match(p.$('ancien-choisir').dataset.tip, /Conserver les conversations/);
  await p.$('ancien-choisir').onclick();
  assert.equal(p.demandes.length, 0);
});
