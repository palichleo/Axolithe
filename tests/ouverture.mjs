/** L'ouverture (rust/crates/axolithe-app/dist/film.js, scene.js, attente.js) : ce qu'elle montre à chaque instant de l'horloge commune. */
import test from 'node:test';
import assert from 'node:assert/strict';
import '../public/vivant/forme.js';

globalThis.window = {};
await import('../rust/crates/axolithe-app/dist/film.js');
await import('../rust/crates/axolithe-app/dist/scene.js');
await import('../rust/crates/axolithe-app/dist/attente.js');
const { estimer, estUtilisable, PRUDENT } = globalThis.axolitheScene,
  { PIECES, TAILLE, VU, PARAIT, POSE, SAISIE, RECENTES, EXEMPLE, TARDE, RETARD, CHEMINS, ouvertureDe, lumiere, piece, nuit, montres, ligne } = globalThis.axolitheFilm,
  // La case et les trois récentes de l'accueil, autour du milieu de l'écran.
  PLACES = [{ x: -408, y: -143, l: 816, h: 148, rayon: 20 }, ...[-380, -121, 138].map(x => ({ x, y: 348, l: 243, h: 72, rayon: 14 }))];

/** L'écran de démarrage devant un serveur : ce qui est écrit sous le logo, à l'heure `t`. */
function devant({ retour = '' } = {}) {
  let t = 0;
  const vu = { mot: '', part: undefined, gestes: [], raison: '', demandes: [], reparti: 0 },
    scene = {
      attend: ({ mot = '', part, gestes = [] } = {}) => Object.assign(vu, { mot, part, gestes }),
      echec: raison => (vu.raison = raison),
      repartir: () => ((vu.raison = ''), vu.reparti++),
    },
    attente = globalThis.window.axolitheAttente.suivre({ scene, retour, demander: commande => vu.demandes.push(commande), maintenant: () => t });
  return {
    vu,
    attente,
    /** Jusqu'à `fin` (secondes), le serveur dit `dit` deux fois par seconde. */
    passer(fin, dit) {
      for (; t < fin * 1000; t += 500) attente.entendre(typeof dit === 'function' ? dit(t / 1000) : dit);
    },
    presser: mot => vu.gestes.find(geste => geste.mot === mot).faire(),
  };
}

test('au bout de cinq secondes, le logo dit ce qu’il attend ; prévu ou non, il ne propose rien tant que le serveur parle', () => {
  const { vu, passer } = devant({ retour: '0.7.378' });
  passer(5, null);
  assert.equal(vu.mot, '', 'un démarrage ordinaire reste sans un mot');
  passer(6, null);
  assert.match(vu.mot, /^Démarrage du serveur, depuis \d s$/);
  passer(90, t => ({ what: 'base', done: t, total: 100, beat: t }));
  assert.equal(vu.mot, 'Préparation de vos conversations');
  assert.ok(vu.part > 0.85 && vu.part < 0.9);
  assert.deepEqual(vu.gestes, []);
});

test('un serveur qui ne répond jamais, ou qui meurt en démarrant : c’est dit, avec « Réessayer » et la version d’avant', () => {
  const muet = devant({ retour: '0.7.378' });
  muet.passer(16, null);
  assert.equal(muet.vu.mot, 'Axolithe ne répond pas encore, depuis 16 s');
  assert.deepEqual(muet.vu.gestes.map(geste => geste.mot), ['Réessayer', 'Revenir à la 0.7.378']);
  muet.presser('Revenir à la 0.7.378');
  muet.passer(60, null);
  assert.deepEqual([muet.vu.mot, muet.vu.demandes], ['Retour à la version d’avant', ['revenir']]);

  // Mort tout de suite : pas d'attente. Sans version où revenir, réessayer seulement.
  const mort = devant();
  mort.passer(1, null);
  mort.attente.echec('Le disque est plein.');
  assert.deepEqual([mort.vu.raison, mort.vu.gestes.map(geste => geste.mot)], ['Le disque est plein.', ['Réessayer']]);
  mort.passer(20, null);
  assert.equal(mort.vu.mot, '', 'la raison reste seule');
  mort.presser('Réessayer');
  assert.deepEqual([mort.vu.raison, mort.vu.reparti, mort.vu.demandes], ['', 1, ['relancer']]);
  mort.passer(24, null);
  assert.equal(mort.vu.mot, '');
  mort.passer(26, null);
  assert.match(mort.vu.mot, /^Démarrage du serveur/);
});

test('trois branchies, trois étapes : chacune bat pendant la sienne, puis reste allumée ; la tête quand tout est prêt', () => {
  const a = (t, faites) => [0, 1, 2, 3].map(i => lumiere(i, t, faites));
  // Le serveur démarre : sa branchie bat, les autres sont éteintes.
  const battement = Array.from({ length: 60 }, (_, n) => a(1000 + 50 * n, {})[1]);
  assert.ok(Math.min(...battement) < 0.05 && Math.max(...battement) > 0.4 && Math.max(...battement) < 0.5);
  assert.deepEqual(a(1000, {}).filter((_, i) => i !== 1), [0, 0, 0]);
  // Il répond ; la page se dessine : à la suivante. (Une étape passée sans signal est faite dès que la suivante l'est.)
  assert.deepEqual([a(3000, { serveur: 900 })[1], a(3000, { page: 900 })[1], a(3000, { page: 900 })[2], a(3000, { page: 900 })[0]], [1, 1, 1, 0]);
  assert.ok(a(2200, { serveur: 900 })[2] > 0.3);
  assert.deepEqual(a(900 + VU, { utilisable: 900 }), [1, 1, 1, 1], 'entier avant de s’ouvrir');
  // « Moins d'animations » : elle ne bat pas.
  assert.equal(lumiere(1, 1000, {}, true), lumiere(1, 1700, {}, true));
});

test('le logo ne retarde pas l’accueil : ouvert dès qu’on a eu le temps de le voir, posé moins d’une seconde après', () => {
  assert.equal(ouvertureDe(1500, false), 1500 + VU);
  assert.equal(ouvertureDe(100, false), PARAIT + VU, 'pas avant que la fenêtre soit à l’écran');
  assert.equal(ouvertureDe(100, true), 100 + VU, 'une page rechargée : elle y est déjà');
  assert.ok(VU + POSE < 900);
});

test('le logo devient l’accueil : chaque pièce part de lui et finit à sa place exacte, évidée, sans saut', () => {
  PLACES.forEach((place, i) => {
    const debut = piece(i, 0, place, 1),
      fin = piece(i, POSE, place, 1);
    assert.deepEqual([debut.x, debut.y, debut.l, debut.h, debut.plein], [PIECES[i].x, PIECES[i].y, PIECES[i].l, PIECES[i].h, 1]);
    for (const cle of ['x', 'y', 'l', 'h']) assert.ok(Math.abs(fin[cle] - place[cle]) < 0.01, `${i} ${cle} : ${fin[cle]}`);
    assert.ok(fin.coins.every(coin => Math.abs(coin - place.rayon) < 0.01) && fin.verre < 0.001 && fin.bord < 0.001, 'la vraie la remplace');
    let avant = debut;
    for (let o = 4; o <= POSE; o += 4) {
      const p = piece(i, o, place, 1);
      assert.ok(Math.hypot(p.x - avant.x, p.y - avant.y) < 24 && Math.abs(p.l - avant.l) < 40, `${i} à ${o}`);
      avant = p;
    }
  });
  assert.ok(PIECES.every(({ x, y, l, h }) => x >= -TAILLE / 2 && y >= -TAILLE / 2 && x + l <= TAILLE / 2 && y + h <= TAILLE / 2));
});

test('moins de trois récentes, une conversation qui revient : la branchie sans place s’efface sur place', () => {
  assert.equal(piece(3, 0, undefined, 1).vu, 1);
  assert.ok(piece(3, 100, undefined, 1).vu < 0.6);
  const partie = piece(3, 250, undefined, 1);
  assert.deepEqual([partie.vu, partie.x], [0, PIECES[3].x]);
});

test('la lumière du fond sort du logo ; à la fin, plus rien ne la cache', () => {
  assert.deepEqual(nuit(0), { nuit: 1, echelle: 1, voile: 1 });
  const fin = nuit(POSE);
  assert.deepEqual([fin.nuit, fin.echelle, fin.voile], [0, 16, 0]);
  assert.ok(nuit(300).nuit === 0 && nuit(300).voile === 1 && nuit(300).echelle > 3);
});

test('l’accueil : la barre sous la lumière, la case, puis les récentes, quand leur pièce s’ouvre ; pressée, tout d’un coup', () => {
  const a = (...quoi) => montres(...quoi).join(' ');
  assert.deepEqual([a(-Infinity), a(0)], ['', '']);
  assert.equal(a(SAISIE - 1), 'barre capsule fil');
  assert.equal(a(SAISIE), 'barre capsule fil saisie');
  assert.equal(a(RECENTES), 'barre capsule fil saisie recentes');
  assert.equal(a(EXEMPLE), 'barre capsule fil saisie recentes exemple');
  assert.equal(a(0, true), 'barre capsule fil saisie recentes exemple');
  // La vraie vient pendant que sa pièce est encore là, et a fini de venir quand elle est posée.
  assert.ok(SAISIE > CHEMINS[0][2] && SAISIE + 180 <= CHEMINS[0][3] && RECENTES + 180 <= CHEMINS[1][3]);
  assert.deepEqual([estUtilisable('barre capsule fil', ''), estUtilisable('barre capsule fil saisie', ''), estUtilisable('', 'true')], [false, true, true]);
});

test('une étape qui tarde se nomme, dit depuis quand au bout de cinq secondes, et s’en va une fois faite', () => {
  const prevu = { serveur: 300, page: 500, utilisable: 2000 }, a = (t, faites) => ligne(t, prevu, faites);
  assert.equal(a(TARDE - 1, {}).mot, '');
  assert.deepEqual(a(TARDE + 150, {}), { mot: 'Démarrage du serveur', opacite: 0.5 });
  assert.equal(a(6400, {}).mot, 'Démarrage du serveur, depuis 6 s');
  // Un ordinateur où l'accueil met toujours deux secondes : rien à dire avant.
  assert.equal(a(2000 + RETARD - 1, { serveur: 290, page: 480 }).mot, '');
  assert.equal(a(2000 + RETARD + 300, { serveur: 290, page: 480 }).mot, 'Préparation de l’accueil');
  assert.ok(a(3000, { serveur: 2900 }).opacite < 1);
  assert.equal(a(3400, { utilisable: 3000 }).mot, '');
});

test('les durées prévues : la médiane des cinq derniers lancements de la même sorte, prudentes sans eux', () => {
  assert.deepEqual(estimer([], 'froid'), PRUDENT.froid);
  const lancements = [9000, 1500, 1300, 1400, 1700, 1600].map(utilisable => ({ sorte: 'froid', serveur: 400, page: 520, utilisable }));
  assert.deepEqual(estimer([...lancements, { sorte: 'maj', utilisable: 8000 }], 'froid'), { serveur: 400, page: 520, utilisable: 1500 });
  assert.deepEqual(estimer(lancements, 'recharge'), { serveur: 0, page: 300, utilisable: 300 + 1500 - 520 });
});
