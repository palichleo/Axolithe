/**
 * Les feuilles de calcul à l'écran : leur carte dans une réponse (public/chat/feuille/), leurs versions, et ce que la feuille ouverte dit
 * d'un nombre (public/prises/feuille*.mjs). `fixtures/feuille-poutre.json` : ce que le serveur rend vraiment (axolithe_outils::feuille).
 * La feuille ouverte, ses gestes et son alignement : scripts/check-ui.mjs, dans un vrai navigateur.
 */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { feuillesDeReponse } from '../public/chat/feuille/carte.mjs';
import { avecUnite, limiteDite, raisonDite } from '../public/chat/feuille/mots.mjs';
import { duMemeTitre, suiteDeVous, versionsDesFeuilles } from '../public/chat/feuille/versions.mjs';
import { contenuDit } from '../public/chat/trace/contenu.mjs';
import { etapeLue, ligneDite } from '../public/chat/trace/etapes.mjs';
import { seLit } from '../public/chat/trace/ligne.mjs';
import { enumeres } from '../public/composants/jauge.mjs';
import { feuilleEnTexte } from '../public/prises/feuille.mjs';
import { preuveDite } from '../public/prises/feuille-rangs.mjs';
import { attendre, poserPage } from './fixtures/page.mjs';

const POUTRE = JSON.parse(readFileSync(new URL('./fixtures/feuille-poutre.json', import.meta.url), 'utf8'));
const version = (numero, rang, plus = {}) => ({ numero, version: rang, titre: POUTRE.titre, auteur: 'axolithe', ouverte: false, derniere: false, creeLe: '2026-12-27T10:00:00Z', vue: POUTRE, ...plus });
const vous = { auteur: 'vous', ouverte: true, derniere: true };
const texteDe = element => element.textContent.replaceAll('\u00a0', ' ');

function reponse(t, versions) {
  const { corps } = poserPage(t),
    ouvertes = [],
    plusTard = [],
    connues = versionsDesFeuilles({ api: async () => ({ json: async () => ({ versions: [...versions] }) }) }),
    fin = document.createElement('p');
  corps.append(fin);
  const feuilles = feuillesDeReponse({
    ...{ conversation: 'c1', versions: connues, ouvrir: numero => ouvertes.push(numero), poser: element => fin.before(element) },
    plusTard: geste => plusTard.push(geste),
  });
  return { corps, ouvertes, connues, feuilles, blocs: () => corps.querySelectorAll('.feuilles'), attendre: () => (plusTard.splice(0).forEach(geste => geste()), attendre()) };
}
const etape = (appel, feuille, plus = {}) => ({ genre: 'calcule', appel, resume: POUTRE.titre, ms: 12, feuille, ...plus });

test('la carte dit la réponse en grand, sa limite et ses doutes ; tout va bien, elle n’ajoute aucun mot', async t => {
  const a = reponse(t, [version(1, 1), version(2, 2, { ...vous })]);
  // Le modèle demande d'abord comment écrire : rien à montrer.
  a.feuilles.dire([etape('zero', undefined, { resume: '' })], true);
  await a.attendre();
  assert.equal(a.blocs().length, 0);
  a.feuilles.dire([etape('un', { numero: 1, version: 1 })], true);
  await a.attendre();
  const [bloc] = a.blocs(),
    carte = bloc.querySelector('.carte-dit');
  assert.equal(texteDe(carte.querySelector('.carte-grand b')), '11,5 mm');
  assert.match(texteDe(carte), /sous la limite de 20 mm/);
  assert.equal(texteDe(carte.querySelector('.feuille-doute')), 'Non vérifié');
  assert.match(carte.querySelector('.feuille-doute').dataset.tip, /^Acier et Profil : Axolithe les a écrits de mémoire\.$/);
  assert.equal(texteDe(bloc.querySelector('.bloc-nom')), 'Feuille · Poutre sur deux appuis · v1, puis v2 par vous');
  bloc.querySelector('.creation-image').onclick();
  assert.deepEqual(a.ouvertes, [1]);
  assert.doesNotMatch(texteDe(carte), /[Cc]alculs? vérifiés?|Vérifié\b/);
});

test('une feuille sans doute ni limite : ni « Non vérifié », ni jauge ; et une qui rate ne laisse rien', async t => {
  const calme = { ...POUTRE, doutes: [], grand: { ...POUTRE.grand, limite: null }, trait: null },
    a = reponse(t, [version(1, 1, { vue: calme })]);
  a.feuilles.dire([etape('un', { numero: 1, version: 1 })], false);
  await a.attendre();
  assert.equal(a.blocs()[0].querySelector('.feuille-doute'), null);
  assert.equal(a.blocs()[0].querySelector('.jauge'), null);
  assert.match(texteDe(a.blocs()[0]), /Flèche/);
  const b = reponse(t, []);
  b.feuilles.dire([etape('deux', undefined, { issue: 'echec' })], false);
  await b.attendre();
  assert.equal(b.blocs().length, 0);
  assert.equal(b.corps.querySelectorAll('.message-note').length, 0);
});

test('refusée puis corrigée, elle se prépare à la même place ; abandonnée, elle s’en va', async t => {
  const a = reponse(t, [version(1, 1)]),
    cadre = () => a.blocs()[0]?.querySelector('.creation').dataset.etat;
  const ratee = etape('un', undefined, { issue: 'echec' });
  a.feuilles.dire([etape('un', undefined, { vivante: true })], true);
  await a.attendre();
  assert.equal(cadre(), 'encours');
  const bloc = a.blocs()[0];
  a.feuilles.dire([ratee], true);
  a.feuilles.dire([ratee, etape('deux', undefined, { resume: '', vivante: true })], true);
  assert.equal(a.blocs()[0], bloc, 'le même cadre, sans clignoter');
  a.feuilles.dire([ratee, etape('deux', { numero: 1, version: 1 })], true);
  await a.attendre();
  assert.deepEqual([a.blocs().length, cadre()], [1, 'faite']);
  const b = reponse(t, []);
  b.feuilles.dire([ratee], true);
  await b.attendre();
  assert.equal(b.blocs().length, 1);
  b.feuilles.dire([ratee], false);
  assert.equal(b.blocs().length, 0);
});

test('un nombre changé prend sa place dans la liste sans attendre le serveur ; revenu, il ne laisse rien', async () => {
  const rendus = [
      { version: version(2, 2, { ...vous }) },
      { raison: { genre: 'hors-bornes', min: '0', max: null } },
      { version: version(1, 1, { derniere: true }) },
    ],
    envois = [],
    versions = versionsDesFeuilles({
      api: async (route, corps) => (corps ? (envois.push([route, corps]), { json: async () => rendus.shift() }) : { json: async () => ({ versions: [version(1, 1, { derniere: true })] }) }),
    });
  let dites = 0;
  const ordre = [];
  versions.ecouter(() => (dites++, ordre.push('liste')));
  await versions.lire('c1');
  assert.equal((await versions.changer('c1', 1, { nom: 'q', crans: 3 }, ({ numero }) => ordre.push(numero))).version.numero, 2);
  assert.deepEqual(ordre, ['liste', 2, 'liste'], 'la feuille ouverte la tient avant que la vue ne suive la liste');
  assert.deepEqual(envois[0], ['feuilles/c1/1/changer', { nom: 'q', crans: 3 }]);
  assert.deepEqual(versions.toutes('c1').map(({ numero, derniere }) => [numero, derniere]), [[1, false], [2, true]]);
  assert.deepEqual((await versions.changer('c1', 2, { nom: 'L', texte: '-6' })).raison, { genre: 'hors-bornes', min: '0', max: null });
  await versions.changer('c1', 2, { nom: 'q', texte: '12' });
  assert.deepEqual(versions.toutes('c1').map(({ numero }) => numero), [1]);
  assert.equal(dites, 3);
});

test('ce que vous avez changé après une réponse, jusqu’à ce qu’Axolithe y revienne', () => {
  const liste = [version(1, 1), version(2, 2, vous), version(3, 3, vous), version(4, 4), version(5, 5, vous), version(6, 1, { titre: 'Autre', ...vous })];
  assert.equal(suiteDeVous(liste, 1).numero, 3);
  assert.equal(suiteDeVous(liste, 4).numero, 5);
  assert.equal(suiteDeVous(liste, 5), null);
  assert.deepEqual(duMemeTitre(liste, POUTRE.titre).map(({ numero }) => numero), [5, 4, 3, 2, 1]);
});

test('les mots d’une feuille : courts, et rien quand tout va bien', () => {
  assert.equal(avecUnite({ texte: '30', unite: '°' }), '30°');
  assert.equal(limiteDite({ borne: { texte: '20', unite: 'mm' }, part: 1.4 }), 'au-dessus de la limite de 20\u00a0mm');
  assert.equal(raisonDite({ genre: 'hors-bornes', min: '0', max: null }), 'Pas sous 0.');
  assert.equal(raisonDite({ genre: 'hors-bornes', min: '1', max: '60' }), 'De 1 à 60.');
  assert.equal(raisonDite({ genre: 'jamais vu' }), 'Impossible à calculer.');
  assert.equal(enumeres(['a', 'b', 'c']), 'a, b et c');
  assert.equal(preuveDite({ signe: 'plein' }), 'Retrouvé par un autre calcul.');
  assert.equal(preuveDite({ signe: 'moitie', doutes: ['Acier'] }), 'Dépend d’un nombre non vérifié : Acier.');
  for (const signe of ['plein', 'moitie', 'faux']) assert.ok(preuveDite({ signe }).length < 60, 'une bulle tient sur une ligne');
});

test('la feuille entière se copie en texte', () => {
  const texte = feuilleEnTexte(POUTRE).replaceAll('\u00a0', ' ');
  assert.match(texte, /^Poutre sur deux appuis\n\nCharge : 12 kN\/m\nLongueur : 6 m\n/);
  assert.match(texte, /Moment : 54 kN·m\nFlèche : 11,5 mm\nLimite : 20 mm/);
  assert.match(texte, /sous la limite de 20 mm\.\nPas regardé : /);
});

test('la trace dit « Calculé », et montre les lignes que le modèle a écrites', () => {
  const faite = etape('un', { numero: 1, version: 1 }, { contenu: { arguments: JSON.stringify({ lines: 'a = 1\nb = a*2' }), resultat: 'Shown to the user, version 1.' } });
  assert.equal(ligneDite(faite).verbe, 'Calculé');
  assert.deepEqual(etapeLue(faite).feuille, { numero: 1, version: 1 }, 'relue du serveur, elle garde sa feuille');
  assert.deepEqual(contenuDit(faite), [{ sorte: 'journal', lignes: [['fort', 'a = 1'], ['fort', 'b = a*2']] }]);
  const ratee = { ...faite, issue: 'echec', contenu: { ...faite.contenu, resultat: 'Error: Nothing shown yet.' } };
  assert.equal(contenuDit(ratee).length, 2);
});

test('son étape s’ouvre sur les lignes écrites, et, refusée, sur la raison', () => {
  const contenu = { arguments: JSON.stringify({ lines: 'C [N.m] = 100\nP [kW] = C*n' }), resultat: 'Error: Nothing shown yet.\n- P [kW] = C*n: write 2*pi*n\n\nOne line each: name [unit]' },
    lue = etape => contenuDit(etape).flatMap(({ lignes }) => lignes.map(([, texte]) => texte));
  const ratee = etape('un', undefined, { issue: 'echec', contenu });
  assert.ok(seLit(ratee) && seLit(etape('un')));
  assert.deepEqual(lue(ratee), ['C [N.m] = 100', 'P [kW] = C*n', 'Nothing shown yet.', '- P [kW] = C*n: write 2*pi*n']);
  assert.ok(!seLit(etape('un', undefined, { resume: '' })), 'il demandait seulement comment écrire');
});
