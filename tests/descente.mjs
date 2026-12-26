/** La ligne d'Axolithe ne saute pas (public/chat/fil/descente.mjs) : elle descend sous un morceau qui arrive, et reste sous la souris quand on l'ouvre. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { descenteDuFil } from '../public/chat/fil/descente.mjs';

/**
 * Un fil de `haut` pixels à l'écran : ce qui précède la réponse (`avant`), ses mots (`mots`), sa ligne (34), ce qui suit (50).
 * `grandir(mots)` : elle a écrit ; la page va à la fin du fil si elle la suit (`colle`), puis le navigateur mesure.
 */
function fil({ haut = 600, avant = 100, mots = 0, calme = false, entiers = false } = {}) {
  let mesurer = null,
    minuterie = null;
  const glisses = [],
    messages = { style: {} },
    pied = () => parseFloat(messages.style.paddingBottom) || 0,
    contenu = () => avant + mots + 34 + pied() + 50,
    zone = {
      clientHeight: haut,
      scrollTop: 0,
      get scrollHeight() {
        return Math.max(haut, contenu());
      },
      scrollTo({ top }) {
        const la = Math.min(Math.max(0, top), this.scrollHeight - haut);
        this.scrollTop = entiers ? Math.floor(la) : la;
      },
    },
    article = { parentElement: messages },
    ligne = {
      hidden: false,
      isConnected: true,
      offsetParent: article,
      transform: 'none',
      get offsetTop() {
        return mots;
      },
      closest: () => article,
      getBoundingClientRect: () => ({ top: avant + mots - zone.scrollTop }),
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
    zone, ligne, descente, glisses, pied, vers,
    ecran: () => ligne.getBoundingClientRect().top,
    changer: valeur => (mots = valeur),
    grandir(valeur, { colle = false } = {}) {
      mots = valeur;
      if (colle) {
        descente.suivreLaFin();
        vers();
      }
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
  // Longue, on est au milieu : le fil défile de ce qui s'ouvre au-dessus d'elle.
  const f = fil({ avant: 2000, mots: 400 });
  f.zone.scrollTop = 1700;
  f.descente.suivre(f.ligne, true);
  const ici = f.ecran();
  f.descente.surPlace(f.ligne, () => f.changer(700));
  assert.deepEqual([f.ecran(), f.zone.scrollTop, f.pied()], [ici, 2000, 0]);
  f.descente.surPlace(f.ligne, () => f.changer(400));
  assert.deepEqual([f.ecran(), f.zone.scrollTop, f.pied()], [ici, 1700, 0]);
  assert.deepEqual(f.glisses, []);
  // Courte : elle n'a pas de quoi défiler, elle reçoit dessous ce qui manque, et le rend.
  const court = fil({ avant: 60, mots: 40 }),
    la = court.ecran();
  court.descente.surPlace(court.ligne, () => court.changer(240));
  assert.deepEqual([court.ecran(), court.zone.scrollTop, court.pied()], [la, 200, 416]);
  court.descente.surPlace(court.ligne, () => court.changer(40));
  assert.deepEqual([court.ecran(), court.zone.scrollTop, court.pied()], [la, 0, 0]);
  // Ce qui arrive ensuite prend d'abord cette place.
  court.descente.surPlace(court.ligne, () => court.changer(240));
  court.grandir(340, { colle: true });
  assert.equal(court.pied(), 316);
  court.grandir(900, { colle: true });
  assert.equal(court.pied(), 0);
});

test('ouverte et refermée dix fois, elle n’a pas bougé d’un pixel : les restes du défilement ne s’ajoutent pas', () => {
  const f = fil({ avant: 2000, mots: 400, entiers: true });
  f.zone.scrollTop = 1700;
  const ici = f.ecran();
  for (let fois = 0; fois < 10; fois++)
    for (const mots of [700.6, 400]) {
      f.descente.surPlace(f.ligne, () => f.changer(mots));
      assert.ok(Math.abs(f.ecran() - ici) < 1, `${fois} : ${f.ecran()} au lieu de ${ici}`);
    }
});
