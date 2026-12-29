/**
 * La ville du Lab (public/lab/ville.mjs, scene/, plat.mjs, clavier.mjs, parties.mjs) : ses rangées, sa caméra, la souris et le clavier, et ce
 * qu'elle coûte. La carte graphique est une doublure qui compte les images ; ce qu'elles montrent se regarde (scripts/scenes/lab.mjs).
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { dejaVu } from '../public/page/deja-vu.mjs';
import { voisine } from '../public/lab/clavier.mjs';
import { expliquer, intituler, nommer, ranger } from '../public/lab/parties.mjs';
import { Camera } from '../public/lab/scene/camera.mjs';
import { Tours } from '../public/lab/scene/tours.mjs';
import { avecUnChat, lu } from './fixtures/lab.mjs';
import { chat, video } from './fixtures/lab-serveur.mjs';
import { attendre } from './fixtures/page.mjs';

const JAMAIS = 1e9,
  titre = f => (f.panneau() ? lu(f.panneau().querySelector('h2')) : '');

test('les noms du métier ; un nom inconnu reste celui du fichier', () => {
  assert.deepEqual(['attn_q', 'attn_qkv', 'ssm_beta', 'attn_v', 'ffn_down_exps', 'melange.neuf'].map(nommer), ['Attention', 'Attention', 'Attention, keys', 'Attention, values', 'MLP, output', 'melange.neuf']);
  assert.deepEqual(['ffn_down', 'ffn_down_exps', 'melange_exps'].map(intituler), ['MLP, output', 'Experts, output', 'melange_exps']);
  assert.equal(expliquer('ffn_down'), 'Ajoute ce qu’il sait à la réponse.');
  assert.equal(expliquer('attn_v'), 'Porte ce que chaque token apporte.');
  assert.equal(expliquer('melange.neuf'), '');
});

test('une rangée par sorte de partie ; deux du même nom la partagent, sauf dans la même layer', () => {
  const rangees = parties => new Map(ranger(parties).map(une => [`${une.couche} ${une.nom}`, une.rangee])),
    // Une layer sur deux n'a pas d'attention ordinaire.
    mele = rangees([['ffn_up', 'attn_qkv', 'ssm_beta'], ['ffn_up', 'attn_q', 'attn_k', 'attn_v']].flatMap((noms, i) => noms.map(nom => ({ couche: i + 1, nom }))));
  assert.equal(mele.get('1 attn_qkv'), mele.get('2 attn_q'));
  assert.equal(mele.get('1 ssm_beta'), mele.get('2 attn_k'));
  assert.deepEqual([mele.get('2 attn_q'), mele.get('2 attn_k'), mele.get('2 attn_v'), mele.get('2 ffn_up')], [0, 1, 2, 3], 'l’attention avant le MLP, dans quelque ordre que soit le fichier');
  const double = rangees([{ couche: 1, nom: 'attn_q' }, { couche: 1, nom: 'attn_qkv' }]);
  assert.notEqual(double.get('1 attn_q'), double.get('1 attn_qkv'));
  // Un nom inconnu : ceux qui commencent pareil se suivent.
  assert.deepEqual(ranger(['a.x', 'b.x', 'a.y'].map(nom => ({ couche: 1, nom }))).map(({ rangee, groupe }) => [rangee, groupe]), [[0, 0], [2, 1], [1, 0]]);
});

test('la ville entière tient dans son cadre, d’où que l’on regarde, qu’elle ait quatre layers ou quatre-vingts', () => {
  const cadre = { x: 48, y: 78, large: 900, haut: 490 };
  for (const couches of [4, 32, 80])
    for (const [tour, pente] of [[-57, 24], [-90, 8], [10, 80]]) {
      const tours = new Tours();
      tours.batir(Array.from({ length: couches * 3 }, (_, i) => ({ couche: Math.floor(i / 3) + 1, rangee: i % 3, groupe: 0, nombre: 1e6 })), couches);
      const camera = new Camera(tours, () => cadre);
      camera.regarder({ tour, pente });
      camera.avancer(0, 680, true);
      for (const x of [0, couches])
        for (const y of [0, tours.originale])
          for (const z of [0, tours.fond]) {
            const [px, py] = camera.projeter([x, y, z]);
            assert.ok(px > cadre.x - 1 && px < cadre.x + cadre.large + 1 && py > cadre.y - 1 && py < cadre.y + cadre.haut + 1, `${couches} layers, ${tour}°, ${pente}° : ${px.toFixed()} ${py.toFixed()}`);
          }
    }
});

test('viser un toit touche sa tour, et la plus proche cache les autres', () => {
  const tours = new Tours();
  tours.batir(Array.from({ length: 12 }, (_, i) => ({ couche: i + 1, rangee: 0, groupe: 0, nombre: 1e6 })), 12);
  for (let k = 0; k < 12; k++) tours.regler(k, { bits: 8, lumiere: 1 }, 0, true);
  const camera = new Camera(tours, () => ({ x: 0, y: 0, large: 1000, haut: 600 }));
  camera.regarder({ tour: -57, pente: 40 });
  camera.avancer(0, 600, true);
  for (const k of [0, 5, 11]) {
    const [x, y] = camera.projeter(tours.toit(k, JAMAIS));
    assert.equal(tours.toucher(camera.regardEn(x, y), JAMAIS), k);
  }
  assert.equal(tours.toucher(camera.regardEn(2, 2), JAMAIS), -1);
  // Dans l'axe de la rangée, au ras du sol : la première les cache toutes.
  camera.regarder({ tour: -90, pente: 4 });
  camera.avancer(0, 600, true);
  const [x, y] = camera.projeter([0, tours.etage * 4, tours.fond / 2]);
  assert.equal(tours.toucher(camera.regardEn(x, y), JAMAIS), 0);
});

test('les flèches vont le long de la rangée, ou de rangée en rangée ; au bord, on reste', () => {
  const siennes = [[1, 0], [1, 1], [2, 1], [3, 0]].map(([couche, rangee]) => ({ couche, rangee }));
  assert.equal(voisine(siennes, 0, 'ArrowRight'), 3, 'la layer 2 n’a pas cette partie');
  assert.equal(voisine(siennes, 3, 'ArrowLeft'), 0);
  assert.equal(voisine(siennes, 0, 'ArrowUp'), 1);
  assert.equal(voisine(siennes, 0, 'ArrowDown'), 0);
});

/** Où est le toit de la première tour : là où la souris de l'essai la trouve. */
function trouver(f) {
  for (let y = 100; y < 640; y += 8)
    for (let x = 60; x < 1000; x += 8) {
      f.souris('pointermove', x, y);
      if (f.bulle) return [x, y];
    }
  return assert.fail('aucune tour sous la souris');
}

test('la souris : survoler nomme, cliquer ouvre la fiche de la partie, recliquer la ferme', async t => {
  const f = await avecUnChat(t, chat());
  f.regler(0, 12);
  f.tourner();
  const [x, y] = trouver(f);
  assert.match(f.bulle, /^(Attention|MLP).*, layer \d+ : \d bits$/);
  f.cliquer(x, y);
  const texte = lu(f.panneau());
  assert.match(texte, /Layer \d+ sur 32/);
  assert.match(texte, /Précision\d bits au lieu de 16Paramètres[\d,]+ millionsVRAM\d+ Mo au lieu de \d+/);
  assert.match(texte, /Cette partie sert (surtout (au code|au JSON|aux langues)\. Réduite à 2 bits, elle y changerait|un peu à tout\. Réduite à 2 bits, elle changerait) \d+ tokens? sur 100\./);
  assert.equal(f.bulle, '');
  f.panneau().querySelector('.lab-fermer').click();
  assert.equal(titre(f), 'Version');
  f.souris('pointerleave', 0, 0);
  // Pendant l'étude ou la réduction, rien ne se choisit.
  await f.lab.suivre({ state: 'running', path: f.demandes('lab/preview')[0].path, written: 0, total: 1, error: '' });
  f.tourner();
  f.cliquer(x, y);
  assert.equal(f.panneau(), null);
});

test('tirer tourne sans choisir, « Vue entière » rend la ville ; la molette avance, et revient', async t => {
  const f = await avecUnChat(t, chat());
  f.tourner();
  f.souris('pointerdown', 700, 500);
  for (let i = 1; i < 9; i++) f.souris('pointermove', 700 - 15 * i, 500);
  f.souris('pointerup', 580, 500);
  assert.equal(titre(f), 'Version');
  const entiere = f.bouton('Vue entière');
  assert.equal(entiere.hidden, false);
  entiere.click();
  assert.ok(entiere.hidden);
  f.tourner();
  assert.ok(f.souris('wheel', 500, 300, { deltaY: -600, deltaMode: 0 }).defaultPrevented);
  assert.equal(entiere.hidden, false);
  assert.ok(f.tourner() > 0);
});

test('le clavier : la ville montre une tour, Entrée la choisit, les flèches se promènent, Échap ferme une chose à la fois', async t => {
  const f = await avecUnChat(t, chat());
  f.tourner();
  const toile = f.toile();
  assert.equal(f.touche('ArrowRight'), false, 'rien de montré : la flèche n’est pas à la ville');
  toile.focus();
  toile.dire('focusin');
  assert.match(f.bulle, /layer 16/);
  assert.equal(titre(f), 'Version', 'montrée, pas choisie');
  f.touche('Enter', toile);
  assert.match(lu(f.panneau()), /Layer 16 sur 32/);
  assert.equal(f.bulle, '');
  f.touche('ArrowRight');
  assert.match(lu(f.panneau()), /Layer 17 sur 32/);
  const glissiere = Object.assign(f.tous('input')[0], { type: 'range' });
  assert.equal(f.touche('ArrowRight', glissiere), false, 'une glissière garde ses flèches');
  assert.ok(f.touche('Escape'));
  assert.equal(titre(f), 'Version');
  assert.ok(f.touche('Escape'));
  assert.equal(f.panneau(), null);
  assert.equal(f.touche('Escape'), false, 'plus rien : il est aux Paramètres');
  // Revenu sur la ville : la dernière choisie.
  toile.dire('focusout');
  toile.dire('focusin');
  assert.match(f.bulle, /layer 17/);
});

test('au repos, aucune image ; cachée, la carte graphique est rendue ; revenue, la ville se redessine où l’on en était', async t => {
  const f = await avecUnChat(t, chat(), { mouvement: true });
  assert.ok(f.tourner(20) > 10, 'elle s’est dressée');
  assert.equal(f.tourner(), 0);
  f.regler(0, 12);
  assert.ok(f.tourner(20) > 0);
  assert.equal(f.tourner(), 0);
  const [premiere] = f.cartes;
  f.placer(0);
  assert.ok(premiere.perdue);
  assert.equal(f.un('canvas'), null);
  f.regler(0, 13);
  assert.equal(f.tourner(), 0);
  f.placer(1032);
  assert.equal(f.cartes.length, 2);
  assert.ok(f.tourner(20) > 0);
  assert.equal(lu(f.un('.lab-reglage').children.at(-1)), '13 Go');
});

test('la carte graphique perdue puis revenue : tout se repose ; perdue pour de bon, les bits à plat', async t => {
  const f = await avecUnChat(t, chat());
  f.tourner();
  const [carte] = f.cartes;
  carte.perdue = true;
  assert.ok(f.toile().dire('webglcontextlost').defaultPrevented, 'sans quoi elle ne revient jamais');
  f.regler(0, 12);
  const avant = carte.images;
  f.tourner();
  assert.equal(carte.images, avant, 'rien ne se dessine sans elle');
  carte.perdue = false;
  f.toile().dire('webglcontextrestored');
  f.tourner();
  assert.ok(carte.images > avant);
  t.mock.timers.enable({ apis: ['setTimeout'] });
  // Perdue, puis la page quittée : l'attente s'en va avec la ville, et la page revenue en ouvre une neuve.
  carte.perdue = true;
  f.toile().dire('webglcontextlost');
  f.placer(0);
  t.mock.timers.tick(5000);
  assert.equal(f.un('.lab-plat'), null);
  f.placer(1032);
  f.cartes.at(-1).perdue = true;
  f.toile().dire('webglcontextlost');
  t.mock.timers.tick(5000);
  t.mock.timers.reset();
  assert.ok(f.un('.lab-plat') && !f.un('canvas'));
});

test('la carte graphique perdue pour de bon pendant la visite : elle s’arrête, et la taille est rendue', async t => {
  const f = await avecUnChat(t, chat(), { vues: [] });
  assert.ok(f.un('.lab-conte').classList.contains('vue'));
  t.mock.timers.enable({ apis: ['setTimeout'] });
  f.cartes[0].perdue = true;
  f.toile().dire('webglcontextlost');
  t.mock.timers.tick(5000);
  t.mock.timers.reset();
  assert.ok(f.un('.lab-plat') && !f.un('.lab-conte').classList.contains('vue'));
  assert.equal(lu(f.un('.lab-reglage').children.at(-1)), '24 Go');
});

test('sans WebGL2 : une barre par layer, à la hauteur de ses bits ; le reste de la page est le même', async t => {
  const f = await avecUnChat(t, chat(), { sansCarte: true });
  const hauteurs = () => f.un('.lab-plat').children.map(un => Number(un.style.backgroundSize.match(/([\d.]+)%$/)[1]));
  assert.equal(hauteurs().length, 32);
  const large = hauteurs()[0];
  f.regler(0, 12);
  assert.ok(hauteurs()[0] < large);
  assert.match(f.dit(), /tokens sûrs/);
  assert.equal(titre(f), 'Version');
  assert.equal(f.touche('z'), false);
});

test('une vidéo, puis un modèle sans couches qui se répètent : la ville suit, ou reste vide', async t => {
  const f = await avecUnChat(t, chat());
  f.reponses['lab/preview'] = video();
  await f.lab.prendre('F:\\Modeles\\ltx-2.5-bf16.safetensors');
  f.tourner();
  trouver(f);
  assert.match(f.bulle, /^(attn|ff)[\w.]+, layer \d+ : 8 bits$/);
  const nu = video();
  f.reponses['lab/preview'] = { ...nu, layers: null, file: { ...nu.file, path: 'F:\\nu.safetensors' } };
  await f.lab.prendre('F:\\nu.safetensors');
  assert.match(f.dit(), /^Comme l’original, estimation/);
  assert.ok(f.un('.lab-scene').hidden, 'la ville d’avant ne reste pas');
});

test('ce qui a été vu une fois se garde avec les réglages, et s’ajoute à ce que le serveur en savait', async () => {
  const appels = [],
    vues = dejaVu(async (route, demande) => void appels.push([route, demande]));
  vues.relire(['lab-analyse']);
  assert.ok(vues.vue('lab-analyse') && !vues.vue('lab-resultat'));
  vues.voir('lab-analyse');
  vues.voir('lab-resultat');
  await attendre();
  assert.deepEqual(appels, [['preferences', { seen: ['lab-analyse', 'lab-resultat'] }]]);
});
