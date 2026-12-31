/**
 * Ce qui se voit : le signe d'Axolithe et l'écran dessous. Ils montent ou descendent ensemble d'un écran à
 * l'autre. Un écran (ecrans.mjs, entretien.mjs, modele.mjs) rend :
 *
 *   place     « grande », des boutons sous le titre ; « basse », rien dessous ; « moyenne », une liste ; « petite », un bloc
 *   avance    () => de 0 à 1, la barre sous la phrase, relue à chaque nouvelle sans refaire l'écran ; `garde` : sans nombre
 *             le logo s'allume avec elle, sauf `plein` (une désinstallation)
 *   mascotte  c'est installé : le logo devient la mascotte, qui sourit
 *   attend    quelque chose se fait et rien ne le mesure : un court segment glisse dans la barre
 *   etape     () => la phrase sous le titre, relue elle aussi ; `suivi` : ce que l'écran met à jour lui-même (le journal)
 *   titre, phrase, suite, liste, gestes      la colonne sous le signe
 *   bloc, bas, coin, retour, valider          le reste de la fenêtre
 *   gele      des fichiers s'écrivent : la croix s'efface
 */
import { relierOnglets } from '/fenetre/decoupe-onglets.mjs';
import { mascotte } from '/vivant/mascotte.mjs';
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

// Le signe est le logo d'Axolithe (/vivant/forme.js, le seul endroit où le changer), que tient la mascotte : à la fin, elle en sort.
const elle = mascotte({ mascotte: 0 }),
  // Elle a fini de pousser, puis elle sourit, en millisecondes.
  SORTIE = 650,
  SOURIRE = 2600;
$('signe').append(elle.element);
let suite = 0,
  sortie = false;
function sortir(oui) {
  if (oui === sortie) return;
  sortie = oui;
  clearTimeout(suite);
  elle.va({ mascotte: oui ? 1 : 0, humeur: 'calme' });
  if (!oui) return;
  suite = setTimeout(() => {
    elle.va({ humeur: 'content' });
    suite = setTimeout(() => elle.va({ humeur: 'calme' }), SOURIRE);
  }, SORTIE);
}

/** Montre `suivant`. `neuf` : un autre écran, qui vient ; sinon le même, avec ce qui a changé. */
export function montrer(suivant, neuf) {
  const premier = !ecran;
  ecran = suivant;
  const [titre, signe] = PLACES[ecran.place];
  $('fenetre').dataset.place = ecran.place;
  $('signe').style.setProperty('--cote', `${signe}px`);
  $('signe').style.translate = `0 ${titre - ECART - signe}px`;
  $('signe').classList.toggle('sortie', Boolean(ecran.mascotte));
  sortir(Boolean(ecran.mascotte));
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
  const avance = ecran.avance?.() ?? null;
  elle.va({ part: ecran.garde || ecran.plein ? null : avance });
  montrerLAvancee(avance);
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
