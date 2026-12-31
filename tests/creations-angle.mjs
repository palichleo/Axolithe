/** Une prise vue d'un autre angle, demandée au Chat : ce que sa carte montre, et le Studio qui s'ouvre depuis elle. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { leBouton, poserPage } from './fixtures/page.mjs';

const { bouleDeLaDemande, priseDeLaDemande } = await import('../public/chat/creations/angle.mjs');
const { demandeDeCreation } = await import('../public/chat/creations/demande.mjs');
const { quiDemande } = await import('../public/chat/creations/demander.mjs');

const ici = (azimuth, elevation = 0, distance = 1) => ({ azimuth, elevation, distance }),
  appel = { id: 'a1', type: 'function', function: { name: 'change_angle', arguments: '{"source":{"output":"p3"},"side":"left"}' } },
  video = (refilm, plus = {}) => ({
    requestId: 'r1', approvalToken: 'j1', call: appel, tool: 'refilm_video', mediaType: 'video', refilm, expected: 34,
    cadre: { media: 'video', largeur: 1024, hauteur: 576, image: '/v/p3.jpg' }, resolution: { width: 1024, height: 576 },
    choix: [{ cle: 'modele', mot: 'Refilmeur', liste: [] }],
    plan: { prompt: 'crossview', references: [{ output_id: 'p3', output_index: 0 }] }, ...plus,
  }),
  image = { requestId: 'r2', approvalToken: 'j2', call: appel, tool: 'create_image', camera: { move: 'turn:left:elevated:close', speed: 'normal' },
    cadre: { media: 'image', largeur: 768, hauteur: 1344, image: '/v/p4.jpg' }, plan: { prompt: 'Profil gauche, plongée, gros plan', references: [{ output_id: 'p4', output_conversation: 'c9' }] } },
  carte = (request, gestes = {}) => demandeDeCreation(request, { creer() {}, refuser() {}, changer() {}, ...gestes }).element;

test('la carte montre la prise, la nouvelle vue et son angle en mots, sans texte à lire ni réglage', t => {
  poserPage(t);
  const dite = request => {
    const element = carte(request),
      bloc = element.querySelector('.creation-angle');
    return [element.querySelector('.demande-titre').textContent, bloc.querySelector('img').getAttribute('src'), bloc.querySelector('p').textContent, element.querySelector('.demande-temps')?.textContent ?? '',
      element.querySelector('.creation-texte'), element.querySelector('.creation-reglages')];
  };
  assert.deepEqual(dite(video({ camera: ici(-76, 24) })), ['Changer d’angle', '/v/p3.jpg', 'Profil gauche, plongée', 'environ 35 s', null, null]);
  // Une caméra qui tourne dit d'où à où.
  assert.equal(dite(video({ camera: ici(90), camera_start: ici(0) }))[2], 'Face → profil droit');
  // Une image se dit pareil, à sa forme.
  assert.deepEqual(dite(image).slice(0, 4), ['Changer d’angle', '/v/p4.jpg', 'Profil gauche, plongée, gros plan', '']);
  assert.deepEqual(carte(image).querySelector('.creation-angle').style.cssText, '--l: 67; --h: 118');
  // Un mouvement de caméra d'une vidéo neuve, ou l'angle d'une image à créer, ne montre pas une prise d'ailleurs.
  for (const camera of [{ move: 'dolly_in' }, { move: 'angle:left:level:medium' }]) assert.equal(bouleDeLaDemande({ camera }), null);
  assert.equal(carte({ requestId: 'r', call: { ...appel, function: { name: 'create_image', arguments: '{"prompt":"Un port"}' } } }).querySelector('.creation-angle'), null);
});

test('« Ouvrir dans le Studio » mène à la prise avec cet angle ; son bouton répond à la carte avec ce que la main en a fait', async t => {
  poserPage(t);
  assert.deepEqual(priseDeLaDemande(image, 'c1'), { id: 'p4', index: 0, conversation: 'c9' });
  const partis = [],
    ouvertes = [],
    dites = [];
  let refus = 'Hors de ce que le modèle sait faire.';
  const demander = quiDemande({
      api: async (adresse, corps) => (partis.push([adresse, corps]), refus ? Promise.reject(new Error(refus)) : { json: async () => ({ requestId: 'r3', approvalToken: 'j3', refilm: { camera: ici(45) } }) }),
      studio: () => ({ accepts: () => true, propose: () => assert.fail('le Studio ne relit pas cette demande') }),
      ouvrirLeStudio: async () => {},
      voirDAilleurs: (prise, demandee) => ouvertes.push([prise, demandee]),
      lancerSeul: async () => {},
      notice: texte => dites.push(texte),
    });
  let bloc = null;
  const ou = { poser: un => (bloc = un), changer: un => (bloc = un), retirer() {} },
    request = video({ camera: ici(-90) }),
    reponse = demander({ ou, request, talkId: 'c1', signal: new AbortController().signal, redessiner() {} });
  leBouton(bloc.element, 'Ouvrir dans le Studio').click();
  const [[prise, demandee]] = ouvertes;
  assert.deepEqual([prise, demandee.boule.end, demandee.boule.start, demandee.taille, demandee.signal.aborted], [{ id: 'p3', index: 0, conversation: 'c1' }, ici(-90), ici(-90), '1024x576', false]);
  // La carte attend toujours : rien n'est parti.
  assert.deepEqual(partis, []);
  // Un angle que le serveur refuse ne fait pas partir l'ancien.
  await demandee.creer({ camera: ici(170) });
  assert.deepEqual([dites, demandee.signal.aborted], [[refus], false]);
  refus = '';
  partis.length = 0;
  await demandee.creer({ camera: ici(45), size: { width: 768, height: 448 }, source: { output: 'p3' }, intention: 'x' });
  assert.equal(await reponse, 'creer');
  assert.deepEqual(partis, [['tools/revise', { requestId: 'r1', approvalToken: 'j1', edits: { camera: ici(45), camera_start: null, size: { width: 768, height: 448 } } }]]);
  assert.equal(request.requestId, 'r3', 'acceptée telle qu’elle vient d’être changée');
  assert.equal(demandee.signal.aborted, true, 'répondue : le Studio crée de nouveau pour lui');
});
