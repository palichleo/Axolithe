/**
 * Ce qui se voit : le signe d'Axolithe, immobile, et l'écran dessous. Ils montent ou descendent ensemble d'un écran à
 * l'autre. Un écran (ecrans.mjs, entretien.mjs, modele.mjs) rend :
 *
 *   place     « grande », des boutons sous le titre ; « basse », rien dessous ; « moyenne », une liste ; « petite », un bloc
 *   avance    () => de 0 à 1, la barre sous la phrase, relue à chaque nouvelle sans refaire l'écran ; `garde` : sans nombre
 *   attend    quelque chose se fait et rien ne le mesure : un court segment glisse dans la barre
 *   etape     () => la phrase sous le titre, relue elle aussi ; `suivi` : ce que l'écran met à jour lui-même (le journal)
 *   titre, phrase, suite, liste, gestes      la colonne sous le signe
 *   bloc, bas, coin, retour, valider          le reste de la fenêtre
 *   gele      des fichiers s'écrivent : la croix s'efface
 */
import '/vivant/axo.js';
import { relierOnglets } from '/fenetre/decoupe-onglets.mjs';
import { accorderDedans } from './accorder.mjs';
import { noeud } from './pieces.mjs';
import { T } from './textes.mjs';

/** Les deux tailles du signe : seul sur son écran, ou au-dessus d'une liste ou d'un bloc. */
const GRAND = 120,
  PETIT = 60;
/** Le haut du titre, et la taille du signe juste au-dessus. (Les mêmes titres dans installeur.css : leur taille.) */
const PLACES = { grande: [232, GRAND], basse: [246, GRAND], moyenne: [136, PETIT], petite: [112, PETIT] };
const ECART = 16,
  PART = 170; // ce qui s'en va (installeur.css, « part »)

const $ = id => document.getElementById(id);
const calme = matchMedia('(prefers-reduced-motion: reduce)');
let ecran = null,
  onglets = null;

// Le signe est le dessin d'Axolithe (/vivant/axo.js, le seul endroit où le changer), arrêté sur une image.
const { Axo, peindre } = globalThis.AXO;
let taille = GRAND,
  peint = '';
/** Peint aux pixels mêmes de l'écran, sa matière aussi (une image de 150 % de son côté) : jamais agrandi. */
function peindreLeSigne() {
  const echelle = Math.min(3, devicePixelRatio || 1),
    voulu = `${taille} ${echelle}`;
  if (voulu === peint) return;
  peint = voulu;
  const image = Object.assign(new Axo({ fin: Math.ceil(1.5 * taille * echelle) }), { calme: true }).pose('repos');
  peindre($('signe').firstElementChild, taille, image);
}
/** La fenêtre passe sur un écran d'une autre échelle : repeint. */
function suivreLEchelle() {
  matchMedia(`(resolution: ${devicePixelRatio}dppx)`).addEventListener('change', () => (peindreLeSigne(), suivreLEchelle()), { once: true });
}
suivreLEchelle();

/** Montre `suivant`. `neuf` : un autre écran, qui vient ; sinon le même, avec ce qui a changé. */
export function montrer(suivant, neuf) {
  const premier = !ecran;
  ecran = suivant;
  const [titre, signe] = PLACES[ecran.place];
  $('fenetre').dataset.place = ecran.place;
  taille = signe;
  peindreLeSigne();
  $('signe').style.translate = `0 ${titre - ECART - taille}px`;
  const colonne = [
    // Avant le titre pour le clavier, sous la phrase à l'écran (installeur.css).
    (ecran.avance || ecran.attend) && barre(),
    noeud('h1', { texte: ecran.titre, tabindex: -1 }),
    (ecran.phrase || ecran.etape) && noeud('p', { classe: 'phrase' }, ...[ecran.etape?.() ?? ecran.phrase].flat()),
    ecran.suite && noeud('p', { classe: 'phrase suite', texte: ecran.suite }),
    ecran.liste,
    ecran.gestes && noeud('div', { classe: 'gestes' }, ...ecran.gestes.filter(Boolean)),
  ];
  poser($('colonne'), colonne, neuf, `${titre}px`);
  poser($('bloc'), [ecran.bloc].flat(), neuf);
  poser($('bas'), ecran.bas ?? [], neuf);
  poser($('coin'), [ecran.coin], neuf);
  poser($('pied'), ecran.retour || ecran.valider ? [noeud('span', {}, ecran.retour), noeud('span', {}, ecran.valider)] : [], neuf);
  $('fermer').disabled = Boolean(ecran.gele);
  relier();
  suivre();
  if (neuf) $('colonne').querySelector('h1').focus({ preventScroll: true });
  // La fenêtre s'ouvre avec son écran déjà écrit : rien n'y arrive en retard.
  if (premier) for (const zone of document.querySelectorAll('.vient')) zone.classList.remove('vient');
}

/** La barre d'avancée et son nombre ; `montrerLAvancee` les remplit. */
const barre = () => noeud('div', { classe: 'avancee' }, noeud('span', { classe: 'filet' }, noeud('i')), noeud('button', { id: 'nombre', type: 'button' }));

/** Ce qui avance, sans refaire l'écran : la barre, son nombre, une phrase. */
export function suivre() {
  if (!ecran) return;
  if (ecran.etape) {
    const phrase = $('colonne').querySelector('.phrase'),
      dit = ecran.etape();
    if (phrase.textContent !== dit) phrase.textContent = dit;
  }
  ecran.suivi?.();
  montrerLAvancee(ecran.avance?.() ?? null);
}

function montrerLAvancee(avance) {
  const la = $('colonne').querySelector('.avancee');
  if (!la) return;
  const attend = avance === null && Boolean(ecran.attend),
    mesure = avance !== null && !ecran.garde,
    plein = avance === null ? '' : `width:${(avance * 100).toFixed(1)}%`,
    dit = mesure ? `${Math.round(avance * 100)} %` : '',
    filet = la.querySelector('i'),
    nombre = la.querySelector('button');
  la.hidden = avance === null && !attend;
  la.classList.toggle('attend', attend);
  if ((filet.getAttribute('style') ?? '') !== plein) filet.setAttribute('style', plein);
  if (nombre.textContent !== dit) nombre.textContent = dit;
  // Petite, au-dessus d'un bloc, il ramène à l'installation.
  const lien = ecran.place === 'petite' && mesure;
  nombre.disabled = !lien;
  nombre.setAttribute('aria-hidden', String(!lien));
  if (lien) nombre.setAttribute('aria-label', T.revenir);
  else nombre.removeAttribute('aria-label');
}

/** `contenu` dans une zone. Un autre écran : ce qui y était s'efface, le neuf vient de dessous. */
function poser(zone, contenu, neuf, haut) {
  const suivant = noeud('div', {}, ...contenu.filter(Boolean)),
    pareil = memes(zone, suivant);
  if (!neuf || pareil) accorderDedans(zone, suivant);
  else {
    if (zone.firstChild && !calme.matches) {
      const part = zone.cloneNode(true);
      part.removeAttribute('id');
      part.inert = true;
      part.classList.remove('vient');
      part.classList.add('part');
      zone.before(part);
      setTimeout(() => part.remove(), PART);
    }
    zone.replaceChildren(...suivant.childNodes);
    zone.classList.remove('vient');
    zone.style.transition = 'none';
  }
  if (haut) zone.style.translate = `0 ${haut}`;
  if (neuf && !pareil) {
    void zone.offsetWidth;
    zone.style.transition = '';
    zone.classList.add('vient');
  }
}
const memes = (un, autre) => un.childNodes.length === autre.childNodes.length && [...un.childNodes].every((enfant, i) => enfant.isEqualNode(autre.childNodes[i]));

/** Les services : l'onglet ouvert est relié à son bloc, comme dans Axolithe. */
function relier() {
  const rangee = $('bloc').querySelector('.onglets');
  if (rangee === onglets?.rangee) return;
  onglets?.arreter();
  onglets = rangee && { rangee, ...relierOnglets(rangee) };
}
