/** La boule de la caméra (public/camera/) : ce que la main fait, ce que le modèle permet, les mots, et le chemin montré. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { ballFor, ballOf, gestureMove } from '../public/camera-gesture.mjs';
import { CAMERA_MOVES } from '../public/camera.mjs';
import { distanceA, prise } from '../public/camera/boule/dessin.mjs';
import { enLigne, motsDeLaPlace, motsDuMouvement, motsDuTrajet } from '../public/camera/boule/mots.mjs';
import { borner, pas, places, redresser, rejoindre, tenue } from '../public/camera/boule/pose.mjs';
import { FACE, allure, capacites, gestesDits, limites, mener, mouvements, noteDe, placer, poseA, poseDe, poser, refus, tenir, tenuePerdue } from '../public/camera/geste.mjs';
import { invitation } from '../public/camera/invitation.mjs';
import { lecture } from '../public/camera/lecture.mjs';
import { mannequinPlat } from '../public/camera/vue/plat.mjs';
import { lieuDe, pointsDe } from '../public/camera/vue/plans.mjs';
import { passeSurLeCote, quitteLaFace } from '../public/camera/vue/vue.mjs';
import { posesOf } from '../public/maquette.mjs';

const LISTE = { moves: CAMERA_MOVES.map(({ id }) => id).filter(id => !/zoom|handheld|follow/.test(id)), speed: true },
  guide = capacites({ guide: true, modele: 'Relief' }),
  mots = capacites({ modele: 'Mots' }),
  lit = capacites({ camera: LISTE, modele: 'Lecteur' }),
  creer = capacites({ cas: 'image', camera: 'angle', modele: 'Peintre' }),
  tourner = capacites({ cas: 'image', camera: 'turn', modele: 'Retoucheur' }),
  prise_ = capacites({ cas: 'prise', refilm: { distance: { min: 1, max: 1, unavailable: 'Il garde la distance.' } } }),
  pose = (az, el = 0, pres = 0, autres = {}) => ({ ...FACE, az, el, pres, ...autres }),
  tenueEn = azimuth => ({ start: { azimuth, elevation: 0, distance: 1 }, end: { azimuth, elevation: 0, distance: 1 } });

test('ce que la caméra montre est exactement le trajet du guide que le modèle reçoit', () => {
  const boule = { end: { azimuth: 45, elevation: 10, distance: 0.7 }, aim: { x: 12, y: -6 }, shift: { x: 8, y: 9 }, effect: 'handheld' },
    images = 49,
    poses = posesOf(boule, { distance: 4, fov: 38 }, images);
  for (const i of [0, 7, 24, 48]) {
    const { o, d, fov } = poseA(boule, i / (images - 1), { fov: 38, duree: (images - 1) / 24, allure: allure(boule, guide, images) }),
      { position, target } = poses[i],
      long = Math.hypot(...target.map((v, k) => v - position[k]));
    for (let k = 0; k < 3; k++) {
      assert.ok(Math.abs(o[k] - position[k] / 4) < 1e-9, `image ${i}, sa place`);
      assert.ok(Math.abs(d[k] - (target[k] - position[k]) / long) < 1e-9, `image ${i}, où elle regarde`);
    }
    assert.equal(fov, 38);
  }
});

test('guidée par le relief, tout se combine ; ailleurs, un seul mouvement, et le suivant remplace le précédent', () => {
  const tout = poser(mener(null, pose(40, 20, 0.6), guide), guide);
  assert.deepEqual(mouvements(tout).sort(), ['Orbite droite', 'Plongée', 'Travelling avant']);
  // Le décor tiré, puis le sujet, s'ajoutent à la boule.
  const plus = poser(mener(tout, { ...poseDe(tout), px: 30, sx: -30 }, guide), guide);
  assert.deepEqual(mouvements(plus).sort(), ['Orbite droite', 'Panoramique à droite', 'Plongée', 'Travelling avant', 'Travelling à gauche']);
  let boule = mener(null, pose(40), lit, { sens: 'az' });
  assert.deepEqual(poseDe(boule), pose(40));
  assert.equal(limites(lit).sens.tour[1], 'sy', 'la boule tirée vers le haut : il monte droit, c’est une grue');
  boule = mener(boule, pose(0, 0, 0, { sy: 25 }), lit, { sens: 'sy' });
  assert.deepEqual([gestureMove(boule).move, gestureMove(boule).lost, poseDe(boule)], ['crane_up', [], pose(0, 0, 0, { sy: 25 })]);
  boule = mener(boule, pose(0, 0, 0, { px: -40 }), lit, { sens: 'px' });
  assert.deepEqual([gestureMove(boule).move, gestureMove(boule).lost], ['pan_left', []]);
  boule = mener(boule, pose(0, 0, 0.6), lit, { sens: 'pres' });
  assert.deepEqual([gestureMove(boule).move, gestureMove(boule).lost], ['dolly_in', []]);
});

test('à l’épaule s’ajoute aux mouvements, suivre le sujet les remplace, et un geste reprend la main', () => {
  const tourne = mener(null, pose(40), guide);
  assert.deepEqual(gestesDits(tenir(tourne, 'handheld', guide)), ['Orbite droite', 'À l’épaule']);
  assert.deepEqual(gestesDits(tenir(tenir(tourne, 'handheld', guide), '', guide)), ['Orbite droite'], 'stable : le mouvement reste');
  const suit = tenir(tourne, 'follow', guide);
  assert.deepEqual([gestesDits(suit), poseDe(suit)], [['Suit le sujet'], FACE]);
  assert.deepEqual(gestesDits(mener(suit, pose(0, 0, 0, { px: 30 }), guide)), ['Panoramique à droite']);
  // Un seul à la fois : la main remplace le mouvement, et le mouvement la main.
  assert.deepEqual(gestesDits(tenir(mener(null, pose(0, 0, 0.6), mots, { sens: 'pres' }), 'handheld', mots)), ['À l’épaule']);
  assert.deepEqual(gestesDits(mener({ effect: 'handheld' }, pose(0, 0, 0, { sx: 30 }), mots, { sens: 'sx' })), ['Travelling à droite']);
  // Une image et une prise ne se tiennent pas.
  assert.deepEqual([creer.tenues, prise_.tenues], [null, null]);
});

test('un modèle qui ne tient pas la caméra ainsi le dit, et garde le mouvement', () => {
  assert.deepEqual(lit.tenues, { '': '', handheld: 'Lecteur ne le fait pas.', follow: 'Lecteur ne le fait pas.' });
  assert.deepEqual([mots.tenues, guide.tenues].map(tenues => Object.values(tenues).join('')), ['', '']);
  const garde = { effect: 'handheld', end: { azimuth: 40, elevation: 0, distance: 1 } };
  assert.deepEqual(gestesDits(poser(garde, lit)), ['Orbite droite']);
  assert.equal(tenuePerdue(garde, lit), 'Lecteur ne fait pas « À l’épaule ».');
  assert.equal(tenuePerdue(garde, guide), '');
  // Sans mouvement à côté, elle reste écrite, refusée : jamais effacée en silence.
  assert.deepEqual([gestesDits(poser({ effect: 'handheld' }, lit)), refus({ effect: 'handheld' }, lit)], [['À l’épaule'], 'Lecteur ne fait pas « À l’épaule ».']);
});

test('tiré à peu près droit, il va droit ; en biais, il fait deux mouvements', () => {
  const tire = (px, py) => redresser(pose(0, 0, 0, { px, py }), FACE, ['px', 'py']);
  assert.deepEqual([tire(20, 5).px, tire(20, 5).py], [20, 0]);
  assert.deepEqual([tire(-4, 20).px + 0, tire(-4, 20).py], [0, 20]);
  assert.ok(tire(20, 18).py > 15, 'en biais, les deux');
});

test('un sens que le modèle ne sait pas faire est fermé, avec ce qui manque, sans dire qui le ferait', () => {
  assert.deepEqual([limites(mots).az, limites(mots).el, limites(mots).pres], [[0, 0], [0, 0], [-1, 1]], 'par des mots seuls : avancer ou reculer');
  assert.deepEqual(mener(ballFor({ move: 'dolly_in', speed: 'normal' }), pose(60), mots, { sens: 'az' }), ballFor({ move: 'dolly_in', speed: 'normal' }));
  // Sur place et de côté, par des mots aussi ; de haut en bas, le sujet ne monte pas.
  assert.deepEqual(['px', 'py', 'sx', 'sy'].map(sens => limites(mots)[sens][1]), [60, 60, 60, 0]);
  assert.equal(capacites({ modele: 'Relief', sansImage: true }).raisons.sy, 'Pour monter ou descendre, donnez une image de début.');
  assert.equal(mots.raisons.az, 'Mots ne sait pas tourner autour du sujet.');
  assert.equal(capacites({ modele: 'Relief', sansImage: true }).raisons.az, 'Pour tourner autour du sujet, donnez une image de début.');
  assert.equal(capacites({ modele: 'Relief', pourquoi: 'La 3D n’est pas disponible ici.' }).raisons.az, 'Tourner autour du sujet demande le relief de l’image. La 3D n’est pas disponible ici.');
  assert.deepEqual([guide, lit].map(peut => Object.values(peut.raisons).join('')), ['', '']);
  assert.deepEqual([limites(prise_).pres, prise_.raisons.pres], [[0, 0], 'Il garde la distance.']);
  // Un mouvement gardé d'un autre modèle : dit, jamais montré comme s'il venait.
  assert.match(refus(ballFor({ move: 'orbit_left', speed: 'normal' }), mots), /^Mots ne sait pas tourner autour du sujet/);
  assert.equal(refus(ballFor({ move: 'orbit_left', speed: 'normal' }), guide), '');
});

test('lâchée, la caméra d’une image rejoint la place la plus proche que son modèle fait', () => {
  const tout = places(limites(creer));
  assert.equal(tout.length, 8 * 4 * 3);
  assert.deepEqual(rejoindre(pose(50, 20, 0.1), tout), pose(45, 30));
  // Le tour entier : passé le dos, elle ne revient pas en arrière.
  assert.deepEqual(rejoindre(pose(215), tout), pose(225));
  // Un modèle qui ne passe pas derrière s'arrête au profil, et la butée dit pourquoi.
  const court = limites(tourner);
  assert.deepEqual([court.az, court.bute], [[-90, 90], 'Retoucheur ne passe pas derrière le sujet.']);
  assert.equal(borner(pose(170, 80), court).az, 90);
  // Une vidéo à refilmer : ni la distance, ni les coins qu'il n'a pas appris, ni la face, qui ne change rien.
  const ici = places(limites(prise_));
  assert.ok(ici.every(({ pres }) => !pres) && !ici.some(({ az, el }) => Math.abs(az) === 90 && el));
  assert.deepEqual(rejoindre(pose(88, 28), ici), pose(90));
  assert.match(refus(placer(null), prise_), /Trop près/);
  // Une vidéo à créer va où elle veut.
  assert.deepEqual([places(limites(guide)), rejoindre(pose(37), [])], [[], pose(37)]);
});

test('tenue, la caméra traîne près des places et file entre deux ; le clavier va de l’une à l’autre', () => {
  const l = limites(creer),
    a = az => tenue(pose(az), l).az;
  assert.equal(a(45), 45);
  assert.ok(a(50) - 45 < 2 && a(70) > 67 && a(85) > 88, 'aimantée aux deux bouts');
  assert.equal(a(-180), -180);
  assert.deepEqual(tenue(pose(37, 12, 0.3), limites(guide)), pose(37, 12, 0.3), 'libre sans places');
  assert.deepEqual([pas(FACE, 'az', 1, l).az, pas(pose(180), 'az', 1, l).az, pas(FACE, 'el', -1, l).el, pas(pose(0, 60), 'el', 1, l).el], [45, 225, -30, 60]);
  assert.equal(pas(pose(90), 'az', 1, limites(tourner)).az, 90, 'au bout, elle reste');
  assert.equal(pas(pose(55), 'el', 1, limites(guide)).el, 8);
});

test('la boule se saisit au milieu, l’anneau autour ; il va de loin à près', () => {
  assert.deepEqual([prise(98, 92), prise(98, 13), prise(98, 200), prise(5, 5)], ['tour', 'loin', '', '']);
  const bornes = [-0.68, 0.74];
  assert.deepEqual([distanceA(0, bornes), distanceA(170, bornes), distanceA(-170, bornes)], [-0, 0.74, -0.68].map(v => v + 0));
});

test('trois mots disent où elle est ; ce qui s’écarte de l’ordinaire s’allume', () => {
  assert.deepEqual(motsDeLaPlace({ azimuth: 45, elevation: -30, distance: 1 }), [{ texte: '3/4 droit', dit: true }, { texte: 'Contre-plongée', dit: true }, { texte: 'Plan moyen', dit: false }]);
  assert.equal(enLigne(motsDeLaPlace({ azimuth: -90, elevation: 30, distance: 1.6 })), 'Profil gauche, plongée, plan large');
  assert.equal(enLigne(motsDeLaPlace({})), 'Face');
  assert.equal(enLigne(motsDuTrajet(tenueEn(45).start, tenueEn(-45).start)), '3/4 droit → 3/4 gauche');
  assert.deepEqual(motsDuMouvement(mouvements(ballFor({ move: 'orbit_left', speed: 'slow' }))), [{ texte: 'Orbite gauche lente', dit: true }]);
  assert.deepEqual(motsDuMouvement(mouvements(null)), [{ texte: 'Plan fixe', dit: false }]);
});

test('la note ne vient que pour une limite : un seul mouvement à la fois, jamais pour une image ni pour une prise', () => {
  assert.deepEqual([creer, tourner, prise_, guide].map(({ note }) => note), ['', '', '', '']);
  assert.deepEqual([mots, lit].map(({ note }) => note), ['Un seul mouvement à la fois avec ce modèle.', 'Un seul mouvement à la fois avec ce modèle.']);
});

test('chaque mouvement de la liste se redit sous le même nom, même ceux que la boule ne propose plus', () => {
  for (const { id, name } of CAMERA_MOVES) {
    const boule = poser(ballFor({ move: id, speed: 'normal' }), mots);
    assert.equal(enLigne(motsDuMouvement(gestesDits(boule))), name);
    assert.equal(gestureMove(boule).move, id);
  }
  assert.deepEqual(mouvements(ballFor({ move: 'pan_right', speed: 'slow' })), ['Panoramique lent à droite']);
  assert.deepEqual(mouvements({ end: { azimuth: 40, elevation: 30, distance: 1 } }), ['Plongée', 'Orbite droite']);
});

test('un petit geste revient à zéro ; un modèle à un seul mouvement garde le plus grand', () => {
  assert.deepEqual(mouvements(poser(mener(null, pose(4, 3), guide), guide)), []);
  assert.deepEqual(poser(ballOf({ end: { azimuth: 50, elevation: 10, distance: 1 } }), lit).end, { azimuth: 50, elevation: 0, distance: 1 });
});

test('un plan trop court pour un modèle qui lit la caméra : la part faite est montrée, et dite', () => {
  const normal = ballFor({ move: 'orbit_right', speed: 'normal' }),
    fort = { end: { azimuth: 60, elevation: 0, distance: 1 } };
  assert.ok(allure(normal, lit, 33).part > 0.95, 'le pas s’allonge sur un plan court');
  const { part } = allure(fort, lit, 33);
  assert.ok(part > 0.75 && part < 0.82, String(part));
  assert.match(noteDe(lit, { part }), /^Plan court : la caméra n’ira qu’à \d+ % de ce mouvement\.$/);
  assert.equal(allure(fort, guide, 33).part, 1);
});

test('sans profondeur, la photo ne reste que de face : la distance s’y montre, le moindre tour la remplace', () => {
  const quitte = boule => quitteLaFace(poseA(ballOf(boule), 1, { fov: 40 }));
  assert.deepEqual([null, { end: { distance: 0.6 } }, { effect: 'zoom', end: { distance: 0.6 } }].map(quitte), [false, false, false]);
  assert.deepEqual([{ end: { azimuth: 5 } }, { end: { elevation: -5 } }, { aim: { x: 5, y: 0 } }, { shift: { x: 0, y: 5 } }].map(quitte), [true, true, true, true]);
});

test('avec son relief, la photo montre le trajet de la vidéo : le sujet suit la main où qu’il soit, le décor bouge moins', () => {
  // Une vidéo de 800 × 450 ; le sujet à gauche, à quatre mètres ; le mur, trois fois plus loin.
  const info = { fov: 40, distance: 4, backdrop: 12, subject: [0, 0, -4] },
    [l, h] = [800, 450],
    plan = loin => ({ fov: info.fov, loin: loin / info.distance, rapport: l / h }),
    tirer = -200,
    boule = { shift: { x: ((-tirer / h) * 2 * Math.tan((20 * Math.PI) / 180) * 180) / Math.PI, y: 0 } },
    P = t => poseA(boule, t, { fov: info.fov }),
    bouge = (loin, x) => lieuDe(P(1), plan(loin), l, h)(x, 0.5)[0] - lieuDe(P(0), plan(loin), l, h)(x, 0.5)[0];
  assert.ok(Math.abs(lieuDe(P(0), plan(4), l, h)(0.2, 0.5)[0] - 160) < 1e-6, 'au départ, la photo est à sa place');
  assert.ok(Math.abs(bouge(4, 0.2) - tirer) < 1, `à gauche de l’image, il suit la main : ${bouge(4, 0.2)}`);
  assert.ok(Math.abs(bouge(12, 0.2) - tirer / 3) < 1, 'le mur, trois fois moins');
  // Le guide envoyé au modèle porte la caméra d'autant.
  const guide = posesOf(boule, info, 49).at(-1).position[0];
  assert.ok(Math.abs(P(1).o[0] * info.distance - guide) < 1e-9);
});

test('la forme du sujet se lit du relief : dehors, dedans, dehors, une ligne après l’autre', () => {
  assert.deepEqual([...pointsDe({ width: 4, height: 2, runs: '1 2 2 3' })], [0, 1, 1, 0, 0, 1, 1, 1]);
  assert.deepEqual([...pointsDe({ width: 2, height: 1, runs: '0 1 1' })], [1, 0]);
});

test('avec son relief, la photo reste quand la caméra tourne un peu ; très sur le côté, le mannequin prend sa place', () => {
  const passe = boule => passeSurLeCote(poseA(ballOf(boule), 1, { fov: 40 }));
  assert.deepEqual([null, { end: { azimuth: 45 } }, { aim: { x: 60, y: 0 } }, { shift: { x: 30, y: 0 } }, { end: { distance: 0.6 } }].map(passe), [false, false, false, false, false]);
  assert.deepEqual([{ end: { azimuth: 70 } }, { end: { azimuth: -180 } }].map(passe), [true, true]);
});

test('sans carte graphique, le mannequin plat se tourne avec la boule, et suit ce que la main déplace', () => {
  const vu = boule => {
    const formes = [];
    let fil = [];
    const c = { save() {}, restore() {}, clip() {}, stroke() {}, rect() {}, moveTo() {}, closePath() {}, beginPath: () => (fil = []), lineTo: (x, y) => fil.push([x, y]), fill: () => formes.push({ ton: c.fillStyle, x: fil.reduce((somme, [x]) => somme + x, 0) / fil.length }) };
    mannequinPlat(c, poseA(ballOf(boule), 1, { fov: 40 }), 300, 300);
    return formes;
  };
  const face = vu(null),
    { ton } = face.at(-1),
    nez = formes => formes.find(forme => forme.ton === ton).x;
  assert.ok(Math.abs(nez(face) - 150) < 1, 'de face, le nez au milieu, par-dessus');
  assert.ok(nez(vu({ end: { azimuth: -45 } })) > 160 && nez(vu({ end: { azimuth: 45 } })) < 140, 'tourné, il s’en va de l’autre côté');
  assert.notEqual(vu({ end: { azimuth: 180 } }).at(-1).ton, ton, 'de dos, la tête le cache');
  assert.ok(nez(vu({ shift: { x: 10, y: 0 } })) < 100 && nez(vu({ aim: { x: 10, y: 0 } })) < 100, 'la caméra à droite, il part à gauche');
});

test('la première fois, le décor glisse puis le sujet ; une seule fois, et jamais ce que le modèle ne fait pas', t => {
  const avant = globalThis.localStorage,
    garde = new Map();
  globalThis.localStorage = { getItem: cle => garde.get(cle) ?? null, setItem: (cle, mot) => garde.set(cle, mot) };
  t.after(() => (globalThis.localStorage = avant));
  const invite = invitation('video');
  invite.commencer(0, sens => sens !== 'sx');
  assert.deepEqual([invite.encours, garde.size], [false, 0], 'gardée pour un modèle qui le fait');
  invite.commencer(0, () => true);
  const vu = [100, 1030, 2530].map(heure => invite.a(heure));
  assert.deepEqual(vu.map(({ quoi }) => quoi), ['', 'decor', 'sujet']);
  assert.ok(Math.abs(vu[1].pose.px - 11) < 0.01 && Math.abs(vu[2].pose.sx + 11) < 0.01);
  assert.deepEqual([invite.a(9000), invite.encours, invite.finie(), invite.finie()], [null, false, true, false]);
  const encore = invitation('video');
  encore.commencer(0, () => true);
  assert.equal(encore.encours, false);
});

test('le mouvement se joue trois fois, puis attend à l’arrivée', () => {
  const plan = lecture();
  let arrivees = 0,
    avant = 0;
  plan.lancer();
  for (let i = 0; i < 2000 && plan.avancer(0.05, 5); i++) {
    if (plan.t === 1 && avant < 1) arrivees++;
    avant = plan.t;
  }
  assert.deepEqual([arrivees, plan.t, plan.joue], [3, 1, false]);
  plan.lancer();
  plan.aller(0.4);
  assert.deepEqual([plan.joue, plan.t], [false, 0.4], 'chercher un moment l’arrête');
});
