/** La ligne d'Axolithe ne saute pas (public/chat/fil/descente.mjs) : elle descend sous un morceau qui arrive, et reste sous la souris quand sa trace s'ouvre sous elle. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { descenteDuFil } from '../public/chat/fil/descente.mjs';
import { pinChat } from '../public/chat/fil/ecrire.mjs';

/**
 * Un fil de `haut` pixels à l'écran : ce qui précède la réponse (`avant`), ses mots (`mots`), sa ligne (34), sa trace ouverte, ce
 * qui suit (`apres`, et 50). `grandir(mots)` : elle a écrit ; la page va à la fin du fil si elle la suit (`colle`), puis le
 * navigateur mesure. `basculer(trace)` : un clic ouvre une trace de cette hauteur, ou la ferme (0).
 */
function fil({ haut = 600, avant = 100, mots = 0, apres = 0, calme = false, entiers = false } = {}) {
  let mesurer = null,
    minuterie = null,
    trace = 0;
  const glisses = [],
    avecElle = [],
    defiles = [],
    contenu = () => avant + mots + 34 + trace + apres + 50,
    zone = {
      clientHeight: haut,
      scrollTop: 0,
      get scrollHeight() {
        return Math.max(haut, contenu());
      },
      getBoundingClientRect: () => ({ top: 40 }),
      scrollTo({ top, behavior }) {
        if (behavior) defiles.push(behavior);
        const la = Math.min(Math.max(0, top), this.scrollHeight - haut);
        this.scrollTop = entiers ? Math.floor(la) : la;
      },
    },
    article = { getBoundingClientRect: () => ({ top: 40 + avant - zone.scrollTop, bottom: 40 + avant + mots + 34 + trace - zone.scrollTop }) },
    ligne = {
      hidden: false,
      isConnected: true,
      offsetParent: article,
      offsetHeight: 34,
      transform: 'none',
      get offsetTop() {
        return mots;
      },
      closest: () => article,
      get nextElementSibling() {
        return trace ? { matches: classe => classe === '.trace', animate: ([{ transform }]) => (avecElle.push(transform), { cancel() {} }) } : null;
      },
      getBoundingClientRect: () => ({ top: 40 + avant + mots - zone.scrollTop }),
      animate(images, options) {
        const glisse = { de: images[0].transform, vers: images[1].transform, ...options, annulee: false };
        glisses.push(glisse);
        return { cancel: () => (glisse.annulee = true) };
      },
    },
    view = {
      matchMedia: () => ({ matches: calme }),
      getComputedStyle: () => ({ transform: ligne.transform }),
      DOMMatrixReadOnly: class {
        constructor(dit) {
          this.m42 = Number(dit.match(/([-\d.]+)\)$/)[1]);
        }
      },
      ResizeObserver: class {
        constructor(geste) {
          mesurer = () => geste([{ target: article }]);
        }
        observe() {}
        unobserve() {
          mesurer = () => {};
        }
      },
      setTimeout: geste => ((minuterie = geste), 1),
      clearTimeout: () => (minuterie = null),
    },
    descente = descenteDuFil({ zone, view });
  const vers = () => zone.scrollTo({ top: Infinity });
  return {
    zone, ligne, descente, glisses, avecElle, defiles, vers,
    ecran: () => ligne.getBoundingClientRect().top,
    /** La ligne et le bout de sa trace se voient. */
    vue: () => [ligne.getBoundingClientRect().top >= 40, article.getBoundingClientRect().bottom <= 40 + haut],
    basculer(valeur) {
      trace = valeur;
      // (Plus court, le navigateur ramène le fil à sa fin.)
      zone.scrollTop = Math.min(zone.scrollTop, zone.scrollHeight - haut);
      descente.basculee(ligne, valeur > 0);
      mesurer?.();
    },
    grandir(valeur, { colle = false } = {}) {
      mots = valeur;
      if (colle) vers();
      mesurer();
    },
    finie: () => minuterie?.(),
  };
}

test('un morceau arrive : la ligne descend de sa place d’avant à la nouvelle, par une transformation, en 460 ms', () => {
  const f = fil();
  f.descente.suivre(f.ligne, true);
  f.grandir(48);
  assert.deepEqual(f.glisses, [{ de: 'translateY(-48px)', vers: 'none', duration: 460, easing: 'cubic-bezier(.2, .9, .25, 1)', annulee: false }]);
  assert.equal(f.zone.scrollTop, 0, 'rien d’autre ne bouge');
  // Un autre pendant qu'elle descend : elle repart d'où elle est, pas de sa place d'avant.
  f.ligne.transform = 'matrix(1, 0, 0, 1, 0, -20)';
  f.grandir(72);
  assert.deepEqual([f.glisses[1].de, f.glisses[0].annulee], ['translateY(-44px)', true]);
  // Ce qui était au-dessus s'en va : elle remonte pareil. Trois pixels, ou un autre endroit : elle y est, sans glisser.
  f.ligne.transform = 'none';
  f.grandir(24);
  assert.equal(f.glisses[2].de, 'translateY(48px)');
  f.grandir(27);
  f.grandir(900);
  assert.equal(f.glisses.length, 3);
});

test('le fil suit sa fin : elle ne glisse que de ce qui se voit, et l’accroche à la fin ne bouge pas', () => {
  // Une longue conversation : la ligne reste au même endroit de l'écran, c'est le fil qui monte.
  const f = fil({ avant: 2000 });
  f.vers();
  f.descente.suivre(f.ligne, true);
  const ici = f.ecran();
  f.grandir(48, { colle: true });
  assert.deepEqual([f.glisses, f.ecran(), f.zone.scrollTop], [[], ici, f.zone.scrollHeight - 600]);
  // Elle remplit la fenêtre à l'instant : 30 px se voient, le reste défile.
  const court = fil({ avant: 416, mots: 70 });
  court.descente.suivre(court.ligne, true);
  court.grandir(118, { colle: true });
  assert.deepEqual([court.zone.scrollTop, court.glisses[0].de], [18, 'translateY(-30px)']);
  // Remonté dans le fil pour lire : rien ne le ramène.
  f.zone.scrollTop = 300;
  f.grandir(96);
  assert.deepEqual([f.zone.scrollTop, f.glisses[0].de], [300, 'translateY(-48px)']);
});

test('« moins d’animations », une ligne cachée, une réponse finie : elle se pose sans glisser', () => {
  const calme = fil({ calme: true });
  calme.descente.suivre(calme.ligne, true);
  calme.grandir(48);
  assert.deepEqual(calme.glisses, []);
  // Il vous attendait : elle revient où elle doit être.
  const f = fil();
  f.descente.suivre(f.ligne, true);
  f.ligne.hidden = true;
  f.grandir(48);
  f.ligne.hidden = false;
  f.grandir(96);
  assert.deepEqual(f.glisses, []);
  f.descente.suivre(f.ligne, false);
  f.grandir(120);
  assert.equal(f.glisses.length, 1, 'ses derniers mots se mettent encore en forme');
  f.finie();
  f.grandir(200);
  assert.equal(f.glisses.length, 1);
});

test('ouverte ou refermée, la ligne cliquée reste sous la souris, même dans une conversation courte', () => {
  // Longue, on est au milieu, et sa trace tient sous elle : rien ne défile.
  const f = fil({ avant: 2000, mots: 200, apres: 900 });
  f.zone.scrollTop = 2000;
  f.descente.suivre(f.ligne, true);
  const ici = f.ecran();
  f.basculer(300);
  assert.deepEqual([f.ecran(), f.zone.scrollTop, f.vue()], [ici, 2000, [true, true]]);
  f.basculer(0);
  assert.deepEqual([f.ecran(), f.zone.scrollTop, f.glisses], [ici, 2000, []]);
  // Courte : pareil, et rien ne lui est ajouté.
  const court = fil({ avant: 60, mots: 40 }),
    [la, longueur] = [court.ecran(), court.zone.scrollHeight];
  court.basculer(200);
  assert.deepEqual([court.ecran(), court.zone.scrollTop, court.zone.scrollHeight], [la, 0, longueur]);
  court.basculer(0);
  assert.deepEqual([court.ecran(), court.zone.scrollTop], [la, 0]);
});

test('ce qui s’ouvre dépasse du fil : il glisse juste de ce qu’il faut, et la ligne ne sort pas par le haut', () => {
  // Au bout du fil : il va à sa nouvelle fin, d'un mouvement ; refermée, tout est comme avant.
  const f = fil({ avant: 2000, mots: 200 });
  f.vers();
  const ici = f.ecran();
  f.basculer(300);
  assert.deepEqual([f.ecran(), f.zone.scrollTop, f.vue(), f.defiles], [ici - 300, f.zone.scrollHeight - 600, [true, true], ['smooth']]);
  assert.equal(f.descente.presDeLaFin(), true, 'il suit encore sa fin');
  f.basculer(0);
  assert.deepEqual([f.ecran(), f.zone.scrollTop], [ici, f.zone.scrollHeight - 600]);
  // Au milieu, d'autres réponses dessous : de quoi voir son bout et ses gestes, pas plus.
  const milieu = fil({ avant: 2000, mots: 200, apres: 900 });
  milieu.zone.scrollTop = 1700;
  milieu.basculer(300);
  assert.deepEqual([milieu.zone.scrollTop, milieu.vue()], [1700 + 284, [true, true]]);
  assert.equal(milieu.descente.presDeLaFin(), false);
  // Refermée, elle est encore sous la souris.
  const la = milieu.ecran();
  milieu.basculer(0);
  assert.equal(milieu.ecran(), la);
  // Plus haute que le fil : la ligne en haut, le début de la trace dessous. Tout près de la fin, il ne la suit pas pour autant.
  const haute = fil({ avant: 2000, mots: 200 });
  haute.vers();
  haute.basculer(560);
  assert.deepEqual([haute.ecran(), haute.vue(), haute.descente.presDeLaFin()], [40 + 18, [true, false], false]);
  haute.zone.scrollTop += 20;
  assert.equal(haute.descente.presDeLaFin(), true, 'vous êtes descendu : il la suit');
  haute.zone.scrollTop -= 20;
  haute.basculer(0);
  assert.equal(haute.descente.presDeLaFin(), true);
  // « Moins d'animations » : il y va sans glisser.
  const calme = fil({ avant: 2000, mots: 200, calme: true });
  calme.vers();
  calme.basculer(300);
  assert.deepEqual([calme.vue(), calme.defiles], [[true, true], ['instant']]);
});

test('sa trace ouverte, ses mots arrivent au-dessus d’elle : au bout du fil, ni elle ni ses étapes ne bougent à l’écran', () => {
  const f = fil({ avant: 2000, mots: 200 });
  f.vers();
  f.descente.suivre(f.ligne, true);
  f.basculer(300);
  const ici = f.ecran();
  f.grandir(248, { colle: true });
  f.grandir(272, { colle: true });
  assert.deepEqual([f.ecran(), f.glisses], [ici, []]);
  // Remonté dans le fil : elle descend, et sa trace avec elle, d'un même mouvement.
  f.zone.scrollTop -= 200;
  f.grandir(320);
  assert.deepEqual([f.glisses.map(({ de }) => de), f.avecElle], [['translateY(-48px)'], ['translateY(-48px)']]);
});

test('sa trace plus haute que le fil, pendant qu’il écrit : la ligne descend sous ses mots, puis le fil les suit ; elle ne sort jamais', () => {
  const f = fil({ avant: 2000, mots: 200 });
  f.vers();
  f.descente.suivre(f.ligne, true);
  f.basculer(900);
  const la = f.zone.scrollTop;
  f.grandir(300);
  assert.deepEqual([f.ecran(), f.zone.scrollTop, f.glisses.at(-1).de], [40 + 18 + 100, la, 'translateY(-100px)'], 'de la place dessous : elle descend');
  f.grandir(900);
  assert.deepEqual([f.ecran(), f.zone.scrollTop > la], [40 + 600 - 34 - 50, true], 'elle s’arrête au bas du fil');
  const [bas, combien] = [f.ecran(), f.glisses.length];
  f.grandir(948);
  assert.deepEqual([f.ecran(), f.glisses.length], [bas, combien], 'ses mots montent, elle ne bouge plus');
  // Remonté pour lire : rien ne vous ramène.
  f.zone.scrollTop -= 300;
  const ici = f.zone.scrollTop;
  f.grandir(1200);
  assert.equal(f.zone.scrollTop, ici);
});

test('ouverte et refermée dix fois, elle n’a pas bougé d’un pixel : les restes du défilement ne s’ajoutent pas', () => {
  const f = fil({ avant: 2000, mots: 400, apres: 900, entiers: true });
  f.zone.scrollTop = 1700;
  f.basculer(300.6);
  const ici = f.ecran();
  for (let fois = 0; fois < 10; fois++)
    for (const trace of [0, 300.6]) {
      f.basculer(trace);
      assert.ok(Math.abs(f.ecran() - ici) < 1, `${fois} : ${f.ecran()} au lieu de ${ici}`);
    }
});

test('une réponse qui grandit d’un coup ne décroche pas le fil ; seul qui remonte le décolle', () => {
  const f = fil({ avant: 2000, mots: 200 });
  let colle = true;
  // La page : à chaque défilement lu, elle redemande (app.js).
  const lu = () => (colle = f.descente.presDeLaFin(colle));
  pinChat(f.zone);
  lu();
  // Le fil est à sa fin ; avant que son défilement soit lu, la demande ajoute 120 pixels.
  f.descente.suivre(f.ligne, true);
  f.grandir(320);
  assert.ok(f.zone.scrollHeight - 600 - f.zone.scrollTop > 100, 'il est à plus de 100 pixels de sa fin');
  assert.equal(lu(), true);
  // Remonté pour lire : décollé. Redescendre un peu ne recolle pas, revenir près de la fin si.
  f.zone.scrollTop -= 200;
  assert.equal(lu(), false);
  f.zone.scrollTop += 50;
  assert.equal(lu(), false);
  f.zone.scrollTop = f.zone.scrollHeight - 600 - 40;
  assert.equal(lu(), true);
});

test('une conversation courte à la place d’une longue : le fil posé à sa fin n’est pas « remonté »', () => {
  const f = fil({ avant: 5000 });
  pinChat(f.zone);
  f.descente.presDeLaFin(true);
  // La même zone, une autre conversation, posée à sa fin ; puis 120 pixels avant que le défilement soit lu.
  let contenu = 1600;
  Object.defineProperty(f.zone, 'scrollHeight', { get: () => contenu });
  pinChat(f.zone);
  contenu += 120;
  assert.equal(f.descente.presDeLaFin(true), true);
});
