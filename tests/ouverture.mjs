/** L'ouverture (rust/crates/axolithe-app/dist/scene.js) : ce qu'elle montre à chaque instant de l'horloge commune. */
import test from 'node:test';
import assert from 'node:assert/strict';

/** Une toile qui retient ce qu'on y a peint depuis qu'elle a été vidée ; ce qu'on y relit en dépend, comme de vrais points. */
function fausseToile() {
  const elle = { width: 0, height: 0, style: {}, peint: [] };
  const lire = (_x, _y, l, h) => {
    const data = new Uint8ClampedArray(4 * l * h);
    let graine = 7;
    for (const lettre of JSON.stringify(elle.peint)) graine = (Math.imul(graine, 31) + lettre.charCodeAt(0)) | 0;
    for (let i = 0; i < data.length; i++) data[i] = (graine = Math.imul(graine, 1103515245) + 12345) >>> 24;
    return { data };
  };
  const dit = valeur => (typeof valeur === 'object' ? (valeur?.points ?? 'image') : valeur);
  const contexte = new Proxy({}, {
    get: (_, nom) => {
      if (nom === 'canvas') return elle;
      if (nom === 'createImageData') return (l, h) => ({ data: new Uint8ClampedArray(4 * l * h) });
      if (nom === 'getImageData') return lire;
      if (nom === 'putImageData') return ({ data }) => (elle.points = data.reduce((somme, un) => (Math.imul(somme, 31) + un) | 0, 7));
      if (nom === 'clearRect') return () => void (elle.peint.length = 0);
      return (...valeurs) => (elle.peint.push([nom, ...valeurs.map(dit)]), { addColorStop() {} });
    },
    set: (_, nom, valeur) => (elle.peint.push([nom, dit(valeur)]), true),
  });
  elle.getContext = () => contexte;
  return elle;
}
globalThis.window = { devicePixelRatio: 1 };
globalThis.document = { createElement: fausseToile };
await import('../public/vivant/axo.js');
// Le logo de chaque scène posée, pour le regarder.
const logos = [];
globalThis.AXO = { ...AXO, Axo: class extends AXO.Axo { constructor(o) { super(o); logos.push(this); } } };
await import('../rust/crates/axolithe-app/dist/scene.js');
await import('../rust/crates/axolithe-app/dist/attente.js');
const { calculs, reglages } = globalThis.axolitheScene,
  { estimer, avancee, envolDe, nomDe, montres, ligne, vivant, estUtilisable } = calculs,
  { FIN, FIN_COURTE, POSE, LONG, NOM, NOM_TOT, EFFACE, SAISIE, RECENTES, EXEMPLE, SEUIL, RETARD, ATTENTE, PRUDENT } = reglages,
  JAMAIS = Infinity,
  prevoir = utilisable => ({ serveur: 300, page: 500, utilisable });

/** Une scène qui naît à `naissance` et montre une image toutes les `rythme` ms, jusqu'à `fin` compris. */
function vivre({ prevu = prevoir(2000), court = false, utilisable = JAMAIS, rate = JAMAIS, naissance = 0, rythme = 1000 / 60, fin }) {
  const toile = fausseToile();
  let t = naissance, vue = 0;
  // (La page utilisable, l'échec : connus à leur heure, pas avant.)
  const jusqua = vivant(toile, prevu, court, () => ({ utilisable: t >= utilisable ? utilisable : JAMAIS, rate: t >= rate ? rate : JAMAIS }));
  for (; t < fin; t += rythme) jusqua(t, 120);
  t = fin;
  vue = jusqua(t, 120);
  return { toile, vue, logo: logos.at(-1), peint: JSON.stringify(toile.peint) };
}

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
  assert.match(vu.mot, /^Axolithe démarre, depuis \d s$/);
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
  assert.match(mort.vu.mot, /^Axolithe démarre/);
});

test('le relais : partie en retard, ou à un autre rythme, une scène montre au même instant exactement la même image', () => {
  for (const fin of [560, 1210, 1900, 4300]) {
    const ecran = vivre({ naissance: 180, fin });
    for (const autre of [{ naissance: fin - 40 }, { naissance: fin - 40, rythme: 7 }, { naissance: 180, rythme: 143 }, { naissance: fin }]) {
      const page = vivre({ ...autre, fin });
      assert.equal(page.vue, ecran.vue);
      assert.ok(page.peint === ecran.peint, `à ${fin} ms, ${JSON.stringify(autre)}`);
    }
    assert.ok(vivre({ naissance: 180, fin: fin + 100 }).peint !== ecran.peint, 'elle vit : cent millisecondes après, une autre image');
  }
});

test('la fin aussi ne dépend que de l’horloge', () => {
  const suite = { utilisable: 1500, fin: 1790 };
  assert.ok(vivre({ ...suite }).peint === vivre({ ...suite, naissance: 1400, rythme: 33 }).peint);
});

test('l’avancée : jamais en arrière, elle attend une page en retard sans finir, et finit quand elle est là', () => {
  for (const court of [false, true])
    for (const [attendu, utilisable] of [[2000, 300], [2000, 1900], [2000, 9000], [400, 380]]) {
      let avant = 0;
      for (let t = 0; t < utilisable + 1000; t += 10) {
        const part = avancee(t, prevoir(attendu), utilisable, court);
        assert.ok(part >= avant && part <= 1);
        if (t <= utilisable) assert.ok(part <= ATTENTE, 'elle ne dit jamais que c’est fini avant');
        avant = part;
      }
      assert.equal(avant, 1);
    }
  assert.equal(avancee(30000, prevoir(2000), JAMAIS, false), ATTENTE);
});

test('elle attend, vivante : les dernières cases cherchent encore', () => {
  assert.ok(vivre({ fin: 6000 }).peint !== vivre({ fin: 6200 }).peint);
});

/** L'instant où le nom est entier : dévoilé jusqu'au bout. */
const nomEntier = (prevu, utilisable, court) => {
  for (let t = 0; ; t += 5) if (nomDe(t, prevu, utilisable, court) >= 1) return t;
};
const RAPIDES = [[300, 250], [5000, 250], [1100, 600], [2000, 700], [1400, 1200], [1500, 1500], [5000, LONG - 1]],
  ENTIER = (cas, prevu, court, utilisable, envol) => {
    const depart = vivre({ prevu, court, utilisable, rythme: 400, fin: envol }).logo;
    assert.equal(depart.e, 'ouverture', cas + ' : la face est entière, le reflet passe');
    // Le premier tiers du fondu : on le voit encore.
    const { logo } = vivre({ prevu, court, utilisable, rythme: 400, fin: envol + 150 });
    assert.ok(logo.te > 2.25, cas + ' : le reflet a passé la face');
  };

test('un démarrage rapide : on a le temps de voir le logo s’allumer et de lire son nom, environ deux secondes en tout', () => {
  for (const [attendu, utilisable] of RAPIDES) {
    const prevu = prevoir(attendu),
      envol = envolDe(utilisable, prevu, false),
      cas = `prévu ${attendu}, utilisable à ${utilisable}`;
    // Carré par carré : presque rien d'allumé avant que la fenêtre soit à l'écran, tout ne l'est pas avant une seconde.
    assert.ok(avancee(300, prevu, utilisable, false) < 0.25 && avancee(POSE.entier - 50, prevu, utilisable, false) < 1, cas);
    assert.ok(nomDe(NOM_TOT, prevu, utilisable, false) === 0, cas + ' : le nom vient après');
    // Le nom entier reste une demi-seconde avant que rien ne s'efface.
    assert.ok(envol - nomEntier(prevu, utilisable, false) >= POSE.lecture - 5, cas + ' : le nom se lit');
    ENTIER(cas, prevu, false, utilisable, envol);
    // Un rythme, pas une attente : le logo parti 2,2 s après le lancement, ou 1,3 s après une page qui vient plus tard.
    assert.ok(envol + EFFACE <= Math.max(2200, utilisable + NOM + POSE.lecture + EFFACE), cas);
  }
});

test('un démarrage long, une page rechargée : le logo part 550 ms après la page utilisable au plus, comme avant', () => {
  const longs = [[2000, LONG], [5000, 2500], [2000, 9000]].map(cas => [...cas, false]),
    recharges = [[5000, 250], [2000, 700], [1400, 1200], [1500, 1500], [2000, 9000]].map(cas => [...cas, true]);
  for (const [attendu, utilisable, court] of [...longs, ...recharges]) {
    const prevu = prevoir(attendu),
      envol = envolDe(utilisable, prevu, court),
      cas = `prévu ${attendu}, utilisable à ${utilisable}${court ? ', en court' : ''}`;
    assert.ok(envol - utilisable >= FIN_COURTE && envol - utilisable <= FIN, cas);
    assert.ok(nomDe(envol, prevu, utilisable, court) > 0.8 && nomDe(envol + 100, prevu, utilisable, court) > 0.98, cas);
    ENTIER(cas, prevu, court, utilisable, envol);
  }
  // Presque rien ne restait : elle part bien plus vite que quand tout reste à allumer.
  assert.ok(envolDe(9000, prevoir(2000), false) - 9000 < envolDe(LONG, prevoir(9000), false) - LONG - 200);
});

test('le nom : fini à l’heure prévue d’un long démarrage, sinon il commence avec la page utilisable ; au lancement, après le logo', () => {
  const prevu = prevoir(2000);
  assert.deepEqual([nomDe(2000 - NOM, prevu, JAMAIS), nomDe(2000, prevu, JAMAIS)], [0, 1]);
  assert.deepEqual([nomDe(1200, prevu, 1200), nomDe(1200 + NOM, prevu, 1200)], [0, 1]);
  assert.deepEqual([nomDe(NOM_TOT, prevu, 700), nomDe(NOM_TOT + NOM, prevu, 700)], [0, 1]);
  assert.deepEqual([nomDe(700, prevu, 700, true), nomDe(700 + NOM, prevu, 700, true)], [0, 1]);
});

test('le serveur n’a pas démarré : le logo fait son geste, puis reste entier', () => {
  assert.deepEqual([vivre({ rate: 900, rythme: 400, fin: 1700 }).logo.e, vivre({ rate: 900, rythme: 400, fin: 1700 }).logo.eteint > 0.9], ['rate', true]);
  const { logo } = vivre({ rate: 900, rythme: 400, fin: 4900 });
  assert.deepEqual([logo.chu, logo.ouvre, logo.plat()], [0, 9, true]);
  assert.ok(logo.eteint < 0.001);
});

test('l’accueil pièce par pièce ; pressée, tout d’un coup', () => {
  const prevu = prevoir(2000), a = (t, ...suite) => montres(t, prevu, ...suite).join(' ');
  assert.equal(a(2000 - SEUIL - 1, JAMAIS, JAMAIS), '');
  assert.equal(a(2000 - SEUIL, JAMAIS, JAMAIS), 'barre capsule fil');
  assert.equal(a(500, 500, 900), 'barre capsule fil');
  assert.equal(a(900 + SAISIE, 500, 900), 'barre capsule fil saisie');
  assert.equal(a(900 + RECENTES, 500, 900), 'barre capsule fil saisie recentes');
  assert.equal(a(900 + SAISIE + EXEMPLE, 500, 900), 'barre capsule fil saisie recentes exemple');
  assert.equal(a(900, 500, 900, true), 'barre capsule fil saisie recentes exemple');
  assert.deepEqual([estUtilisable('barre capsule fil', ''), estUtilisable('barre capsule fil saisie', ''), estUtilisable('', 'true')], [false, true, true]);
});

test('la ligne d’une étape : seulement quand elle tarde, et elle s’en va une fois faite', () => {
  const prevu = prevoir(2000), a = (t, faites) => ligne(t, prevu, faites);
  assert.equal(a(300 + RETARD - 1, {}).etape, null);
  assert.deepEqual(a(300 + RETARD + 150, {}), { etape: 'serveur', opacite: 0.5 });
  assert.ok(a(3000, { serveur: 2900 }).opacite < 1);
  assert.equal(a(2000, { serveur: 290, page: 480 }).etape, null);
});

test('les durées prévues : la médiane des cinq derniers lancements de la même sorte, prudentes sans eux', () => {
  assert.deepEqual(estimer([], 'froid'), PRUDENT.froid);
  const lancements = [9000, 1500, 1300, 1400, 1700, 1600].map(utilisable => ({ sorte: 'froid', serveur: 400, page: 520, utilisable }));
  assert.deepEqual(estimer([...lancements, { sorte: 'maj', utilisable: 8000 }], 'froid'), { serveur: 400, page: 520, utilisable: 1500 });
  assert.deepEqual(estimer(lancements, 'recharge'), { serveur: 0, page: 300, utilisable: 300 + 1500 - 520 });
});
