/** La retouche à la main d'une maquette (public/prises/maquette-retouche.mjs et sa barre) : ce qui est cru, envoyé, défait. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { placeDeLaBarre } from '../public/prises/maquette-retouche-barre.mjs';
import { portDeLaMaquette } from '../public/prises/maquette-port.mjs';
import { couleursLues, rectLu, retoucheDeLaMaquette, retoucheLue } from '../public/prises/maquette-retouche.mjs';
import { poserPage } from './fixtures/page.mjs';

const titre = { quoi: 'texte', balise: 12, rang: 0, avant: 'Bienvenue', apres: 'Salut' };
const fond = { quoi: 'couleur', cible: { fichier: 'a.html', regle: 7 }, propriete: 'fond', avant: '#000000', apres: '#ff0000', alpha: 1, nom: '.card' };

test('de ce que dit la maquette, seuls les champs attendus sont crus, dans leurs formes', () => {
  assert.deepEqual(retoucheLue({ ...titre, autre: 'x' }), titre);
  assert.deepEqual(retoucheLue({ ...titre, balise: null }), { ...titre, balise: null });
  assert.deepEqual(retoucheLue({ ...fond, cible: { balise: 4, fichier: 'x' } }).cible, { balise: 4 });
  assert.deepEqual(retoucheLue(fond), fond);
  for (const faux of [
    null, {}, { ...titre, rang: -1 }, { ...titre, balise: '1' }, { ...titre, apres: 3 }, { ...titre, apres: 'x'.repeat(20_001) },
    { ...fond, propriete: 'border' }, { ...fond, apres: 'red' }, { ...fond, alpha: 2 }, { ...fond, cible: { regle: 1 } }, { ...fond, nom: {} },
  ])
    assert.equal(retoucheLue(faux), null, JSON.stringify(faux));
  assert.equal(rectLu({ x: 1, y: 2, l: 3, h: NaN }), null);
  const une = { valeur: '#ffffff', alpha: 0, raison: 'script' };
  assert.deepEqual(couleursLues({ texte: une, fond: une, autre: 1 }), { texte: une, fond: une });
  for (const faux of [{ texte: une }, { texte: une, fond: { ...une, raison: '<b>' } }, { texte: une, fond: { ...une, valeur: 'white' } }])
    assert.equal(couleursLues(faux), null);
});

test('la barre se pose sous ce qu’elle touche, au-dessus sans place, et reste dans la maquette', () => {
  const ecran = { largeur: 800, hauteur: 600 },
    barre = { largeur: 200, hauteur: 36 };
  assert.deepEqual(placeDeLaBarre({ x: 100, y: 50, l: 40, h: 20 }, 1, ecran, barre), { x: 100, y: 78 });
  assert.deepEqual(placeDeLaBarre({ x: 100, y: 50, l: 40, h: 20 }, 0.5, ecran, barre), { x: 50, y: 43 });
  assert.deepEqual(placeDeLaBarre({ x: 790, y: 560, l: 10, h: 30 }, 1, ecran, barre), { x: 592, y: 516 });
  assert.deepEqual(placeDeLaBarre({ x: -30, y: 0, l: 800, h: 600 }, 1, ecran, barre), { x: 8, y: 556 });
});

/** Le temps que les messages passent par leur port : plusieurs tours, un seul peut finir avant eux sur un ordinateur chargé. */
const bientot = async () => {
  for (let tour = 0; tour < 6; tour++) await new Promise(ok => setTimeout(ok, 4));
};

/** Une séance ouverte sur une version, la maquette jouée par le bout du port qu'elle reçoit. */
function seance(t, refuser = () => null) {
  const { corps: zone } = poserPage(t),
    envois = [],
    notices = [],
    finies = [],
    recus = [],
    suffixes = [],
    port = portDeLaMaquette();
  let maquette;
  const retouche = retoucheDeLaMaquette({
    zone,
    port,
    cadre: { ou: () => ({ page: 'contact.html#bas' }), rouvrir: suffixe => suffixes.push(suffixe) },
    versions: {
      async retoucher(conversation, numero, envoi) {
        envois.push({ conversation, numero, ...structuredClone(envoi) });
        const refus = refuser(envoi);
        if (refus) throw Object.assign(new Error(refus.message), { code: refus.code });
        return envoi.retouches.length ? 5 + envois.length : null;
      },
    },
    part: () => 1,
    ecran: () => ({ largeur: 800, hauteur: 600 }),
    quandChange: () => {},
    quandFinie: (record, numero) => finies.push([record, numero]),
    notice: mot => notices.push(mot),
  });
  const record = { conversationId: 'c', maquette: { numero: 3, nom: 'a.html' } };
  retouche.commencer(record);
  assert.deepEqual(suffixes, ['&retouche=1']);
  port.relier({
    envoyer(message, [bout]) {
      assert.deepEqual(message, { quoi: 'port' });
      maquette = bout;
      maquette.onmessage = ({ data }) => {
        recus.push(data);
        if (data.quoi === 'finir') maquette.postMessage({ quoi: 'finie' });
      };
    },
  });
  maquette.postMessage({ quoi: 'prete' });
  t.after(() => (maquette.close(), port.fermer()));
  return { retouche, envois, notices, finies, recus, record, dire: message => maquette.postMessage(message) };
}

test('chaque retouche part avec celles d’avant, Annuler les renvoie sans la dernière, la fin le dit', async t => {
  const { retouche, envois, finies, recus, record, dire } = seance(t);
  assert.ok(retouche.ouverte());
  await bientot();
  dire({ quoi: 'retouche', id: 1, retouche: titre });
  await bientot();
  dire({ quoi: 'retouche', id: 2, retouche: fond });
  dire({ quoi: 'retouche', id: 3, retouche: { quoi: 'n’importe' } });
  await bientot();
  retouche.annuler();
  await bientot();
  await retouche.finir();
  const page = 'contact.html';
  assert.deepEqual(envois, [
    { conversation: 'c', numero: 3, retouches: [titre], seance: null, fin: false, page },
    { conversation: 'c', numero: 3, retouches: [titre, fond], seance: 6, fin: false, page },
    { conversation: 'c', numero: 3, retouches: [titre], seance: 7, fin: false, page },
    { conversation: 'c', numero: 3, retouches: [titre], seance: 8, fin: true, page },
  ]);
  assert.deepEqual(recus.map(({ quoi, id }) => [quoi, id]), [['annuler', 2], ['finir', undefined]]);
  assert.deepEqual([retouche.ouverte(), finies], [false, [[record, 9]]]);
});

test('une retouche refusée se défait et se dit ; un fichier changé ailleurs arrête la séance sans rien renvoyer', async t => {
  const refus = envoi => (envoi.retouches.some(une => une.apres === 'Non') ? { code: 'apercu-texte-de-script', message: 'Écrit par un script.' } : null);
  const script = seance(t, refus);
  script.dire({ quoi: 'retouche', id: 1, retouche: { ...titre, apres: 'Non' } });
  await bientot();
  assert.deepEqual([script.notices.at(-1), script.recus, script.retouche.ouverte()], ['Écrit par un script.', [{ quoi: 'annuler', id: 1 }], true]);
  await script.retouche.finir();
  // Plus rien à dire : aucune retouche gardée, aucune version.
  assert.equal(script.envois.length, 1);

  const ailleurs = seance(t, () => ({ code: 'apercu-change-entre-temps', message: 'Le fichier a changé.' }));
  ailleurs.dire({ quoi: 'retouche', id: 1, retouche: titre });
  await bientot();
  assert.deepEqual([ailleurs.retouche.ouverte(), ailleurs.envois.length, ailleurs.finies.length], [false, 1, 1]);
});
