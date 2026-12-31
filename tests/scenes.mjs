/**
 * Les petites scènes de la page des modèles (public/vivant/scenes) : une par usage, une seule qui bouge à la fois, et rien de dessiné
 * quand personne ne regarde ou qu'une création tourne. La fenêtre est fausse : l'essai avance l'heure et compte les images.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { readFile } from 'node:fs/promises';
import { carres } from '../public/vivant/scenes/peindre.mjs';
import { DESSINES, sceneDe } from '../public/vivant/scenes/registre.mjs';
import { creerMoteur } from '../public/vivant/vif.mjs';

const usages = JSON.parse(await readFile(new URL('../rust/crates/axolithe-agent/textes/usages.json', import.meta.url), 'utf8')).map(usage => usage.id);

function fenetre({ calme = false } = {}) {
  const demandes = [], attentes = [], observes = new Map(), vue = { heure: 1000, peintes: 0 };
  const toile = () => {
    const gestes = {}, elle = { clientWidth: 280, clientHeight: 114, width: 0, height: 0, gestes, setAttribute() {}, addEventListener: (nom, geste) => (gestes[nom] = geste) },
      contexte = { canvas: elle, createImageData: (l, h) => ({ data: new Uint8ClampedArray(l * h * 4) }), putImageData() {}, drawImage: () => (vue.peintes++, (elle.fois = (elle.fois ?? 0) + 1)) };
    elle.getContext = () => contexte;
    return elle;
  };
  return Object.assign(vue, {
    document: { hidden: false, createElement: toile, addEventListener() {} },
    matchMedia: () => ({ matches: calme }),
    requestAnimationFrame: geste => demandes.push(geste),
    setTimeout: (geste, delai) => attentes.push({ geste, a: vue.heure + delai }),
    clearTimeout: numero => numero && attentes[numero - 1] && (attentes[numero - 1].geste = () => {}),
    devicePixelRatio: 1,
    IntersectionObserver: class {
      constructor(geste) { this.geste = geste; }
      observe(cible) { observes.set(cible, this.geste); }
    },
    toile,
    voir: (cible, oui = true) => observes.get(cible)([{ target: cible, isIntersecting: oui }]),
    /** `secondes` d'écran ; rend `[réveils, scènes peintes]`. */
    passer(secondes) {
      const avant = vue.peintes;
      let reveils = 0;
      for (let i = 0; i < Math.round(60 * secondes); i++) {
        vue.heure += 1000 / 60;
        for (const une of attentes) if (une.a <= vue.heure) (une.geste(), (une.a = Infinity));
        for (const geste of demandes.splice(0)) (reveils++, geste(vue.heure));
      }
      return [reveils, vue.peintes - avant];
    },
  });
}
/** Trois cartes à l'écran, chacune sa scène ; `joues` : les gestes joués, dans l'ordre. */
function trois(options) {
  const vue = fenetre(options), moteur = creerMoteur(vue), joues = [],
    cartes = ['image', 'video', 'music'].map(usage => {
      const carte = vue.toile(),
        toile = moteur.vif('scene', { p: 1, souris: carte, scene: { gestes: [sceneDe(usage), sceneDe('extend')], dire: rang => rang >= 0 && joues.push(usage + rang) } });
      vue.voir(toile);
      return { carte, toile };
    });
  return { vue, moteur, cartes, joues };
}

test('chaque usage a sa scène, à toute taille et à tout instant ; un usage inconnu a la neutre', () => {
  assert.deepEqual(usages.filter(id => !DESSINES.includes(id)), []);
  const neutre = sceneDe('jamais vu');
  for (const usage of DESSINES)
    for (const [media, vues] of [['image', 1], ['video', 4]]) {
      const scene = sceneDe(usage, { media, vues });
      assert.notEqual(scene, neutre, usage);
      for (const t of [0, scene.fixe, scene.duree / 2, scene.duree - 0.01])
        for (const [large, haut] of [[280, 114], [420, 176], [60, 92]]) {
          const { px, L, T } = carres(scene, t, { large, haut, son: true, part: 0.5, pas: 4 });
          assert.equal(px.length, L * T * 4, usage);
          assert.ok(px.every((v, i) => i % 4 !== 3 || v === 255), `${usage} : un carré n’est pas peint à ${t} s`);
        }
    }
});

test('ce qui n’est pas là est gris ; les couleurs viennent carré par carré', () => {
  const colores = part => {
    const { px } = carres(sceneDe('video'), 5, { large: 280, haut: 114, part });
    let n = 0;
    for (let i = 0; i < px.length; i += 4) n += Math.max(px[i], px[i + 1], px[i + 2]) - Math.min(px[i], px[i + 1], px[i + 2]) > 12;
    return n;
  };
  const [rien, moitie, tout] = [0, 0.5, 1].map(colores);
  assert.equal(rien, 0);
  assert.ok(moitie > tout * 0.4 && moitie < tout * 0.6, `${moitie} sur ${tout}`);
});

test('une seule bouge à la fois, chacune son tour, à quinze images par seconde au plus', () => {
  const { vue, cartes, joues } = trois();
  vue.passer(0.1);
  assert.deepEqual(cartes.map(({ toile }) => toile.fois), [1, 1, 1], 'chacune sa première image');
  vue.passer(27);
  assert.deepEqual(joues.slice(0, 3), ['image0', 'video0', 'music0']);
  const [reveils, peintes] = vue.passer(3);
  assert.ok(peintes <= 3 * 15 + 16 && reveils <= 3 * 15 + 2, `${peintes} peintes, ${reveils} réveils`);
});

test('sous la souris, elle joue tout de suite, tous ses gestes l’un après l’autre', () => {
  const { vue, cartes, joues } = trois();
  vue.passer(1);
  joues.length = 0;
  cartes[2].carte.gestes.pointerenter();
  vue.passer(0.2);
  assert.deepEqual(joues, ['music0']);
  vue.passer(sceneDe('music').duree + 0.5);
  assert.deepEqual(joues, ['music0', 'music1']);
  cartes[2].carte.gestes.pointerleave();
  vue.passer(3);
  assert.notEqual(joues.at(-1), 'music1');
});

test('page cachée, cartes hors de l’écran, création en cours, « moins d’animations » : aucun réveil, aucun dessin', () => {
  const { vue, moteur, cartes } = trois();
  vue.passer(3);
  vue.document.hidden = true;
  vue.passer(0.2);
  assert.deepEqual(vue.passer(10), [0, 0], 'page cachée');
  vue.document.hidden = false;
  moteur.figer(true);
  vue.passer(0.2);
  assert.deepEqual(vue.passer(10), [0, 0], 'une création tourne');
  // Un téléchargement avance pendant ce temps : sa scène se peint une fois.
  moteur.avancer(cartes[0].toile, 0.5);
  assert.deepEqual(vue.passer(5), [1, 1]);
  moteur.figer(false);
  assert.ok(vue.passer(5)[1] > 20, 'elle finit : les scènes repartent');
  for (const { toile } of cartes) vue.voir(toile, false);
  vue.passer(0.2);
  assert.deepEqual(vue.passer(10), [0, 0], 'hors de l’écran');

  const autre = trois({ calme: true });
  autre.vue.passer(0.5);
  assert.deepEqual([autre.vue.passer(10), autre.cartes.map(({ toile }) => toile.fois)], [[0, 0], [1, 1, 1]]);
});
