/**
 * Le logo vivant dans la page : ce que fait Axolithe, et à quelle vitesse. Son dessin est dans axo.js ; vif.mjs le pose, le
 * fait avancer et l'arrête (`vif('logo')`, `animer`). Il ne demande rien à la carte graphique : une création la prend toute.
 *
 *   'travaille'         il lit, puis il écrit, et recommence : quand rien ne dit ce qu'il fait au juste
 *   'lit' · 'ecrit'     `vitesse`, en tokens par seconde ; en lecture, `part` : où il en est, de 0 à 1
 *   'charge'            `part`, de 0 à 1 : son modèle se charge
 *   'veille'            rien n'est chargé : une seule petite lumière
 *   'repos'             le logo ; s'il travaillait, son coup de queue d'abord
 *   'ecoute'            `voix`, le niveau du micro, de 0 à 1 : elle entre par sa queue ; 0, il se tait
 *   'demande'           il penche la tête ; sans réponse, il reste penché sans plus bouger, jusqu'au survol de ce qui le porte
 *   'fini' · 'rate'     un geste, puis le repos
 *   'parti' · 'perdu'   le travail est fini, ou raté : le même geste s'il travaillait, puis il s'efface. Sa toile reste, vide
 */
import './axo.js';

const { Axo, ETATS, sur } = globalThis.AXO,
  // Ce que la page dit de plus que le dessin (axo.js, ETATS).
  COMPOSES = ['travaille', 'parti', 'perdu'],
  // La durée d'un geste, et le fondu de celui qui s'en va, en secondes.
  GESTES = { fini: 1.9, rate: 2.7 },
  FONDU = 0.4,
  // Au repos, tout est en place au bout de POSE ; un reflet passe ensuite toutes les 6,5 s, sa traînée comprise.
  POSE = 1.6,
  REFLET = { tous: 6.5, de: 2.6, a: 4.6 },
  // Il attend votre réponse, des heures peut-être : `apres` secondes à bouger, puis il s'arrête penché, entre `de` et `a` de son tour.
  PENCHE = { apres: 30, tous: 3.4, de: 1.5, a: 1.7 },
  // Au-delà de cette taille, en pixels de la page, l'image de sa matière est plus fine.
  GRAND = 60,
  // Les petits dessins calés sur les pixels (axo.js, PETITS).
  CALES = [48, 40, 32, 24, 20, 16];

const auTravail = axo => axo?.e === 'lit' || axo?.e === 'ecrit',
  sEnVa = logo => logo.veut === 'parti' || logo.veut === 'perdu',
  // Son geste fini, il ne lui reste que le repos.
  seRepose = logo => logo.veut === 'repos' || logo.veut in GESTES || sEnVa(logo),
  borne = v => Math.min(1, Math.max(0, v));

/** `uni` : en aplat, pour un petit signe (un onglet, un sous-agent, un LLM). */
export function creer({ etat = 'repos', uni = false } = {}) {
  const logo = { uni, veut: 'repos', geste: null, lu: null, ecrit: null, part: null, voix: 0, axo: null, tour: 0, dure: 1, opacite: 1, souris: null, demande: 0, fige: false };
  dire(logo, etat);
  return logo;
}

/** Ce qu'il fait maintenant ; une vitesse ou une avancée qu'on ne dit pas garde la dernière. */
export function dire(logo, etat, { vitesse, part, voix } = {}) {
  if (!COMPOSES.includes(etat) && !Object.hasOwn(ETATS, etat)) throw new Error(`État inconnu : ${etat}`);
  if (etat !== logo.veut) {
    logo.part = null;
    logo.voix = 0;
    logo.demande = 0;
    logo.fige = false;
    if (GESTES[etat]) logo.geste = etat;
    else logo.geste = auTravail(logo.axo) ? { repos: 'fini', parti: 'fini', perdu: 'rate' }[etat] : null;
  }
  logo.veut = etat;
  if (vitesse > 0 && (etat === 'lit' || etat === 'ecrit')) logo[etat === 'lit' ? 'lu' : 'ecrit'] = vitesse;
  if (part !== undefined) logo.part = part === null ? null : borne(Number(part) || 0);
  if (voix !== undefined) logo.voix = borne(Number(voix) || 0);
}

/** L'état du dessin pour ce qu'on veut de lui, dans `dt` secondes. */
function suivant(logo, dt) {
  const { axo, veut } = logo;
  if (veut === 'travaille') {
    logo.tour -= dt;
    if (auTravail(axo) && logo.tour > 0) return axo.e;
    const lit = auTravail(axo) ? axo.e === 'ecrit' : Math.random() < 0.5;
    logo.tour = logo.dure = lit ? 0.8 + 1.3 * Math.random() : 3 + 4 * Math.random();
    return lit ? 'lit' : 'ecrit';
  }
  if (!seRepose(logo)) return veut;
  // Un geste commencé va au bout.
  if (axo.te < GESTES[axo.e]) return axo.e;
  const geste = logo.geste ?? 'repos';
  logo.geste = null;
  return geste;
}

/** Il avance de `dt` secondes ; `passees` : le vrai temps, plus long quand rien ne bougeait. */
export function avancer(logo, dt, passees = dt) {
  const { axo } = logo;
  if (!axo || (logo.fige && !logo.souris)) return;
  if (attente(logo) > 0) {
    axo.t += passees - dt;
    axo.te += passees - dt;
  }
  let etat = suivant(logo, dt);
  axo.lu = logo.lu ?? axo.lu;
  axo.ecrit = logo.ecrit ?? axo.ecrit;
  // (Jamais vide : son dessin s'en inventerait une.)
  axo.voix = logo.voix;
  axo.part = logo.veut !== 'travaille' ? logo.part : etat === 'lit' ? 1 - logo.tour / logo.dure : null;
  // Son modèle chargé, il finit de s'allumer avant de faire autre chose.
  if (etat !== 'charge' && etat !== 'veille') {
    if (axo.e === 'charge') {
      axo.part = 1;
      etat = 'charge';
    } else if (axo.e === 'ouverture' && axo.te < 2.6) etat = 'ouverture';
  }
  if (etat !== axo.e) axo.va(etat);
  axo.souris = logo.souris;
  axo.pas(dt);
  if (axo.e === 'demande') {
    const tour = axo.te % PENCHE.tous;
    logo.demande = logo.souris ? 0 : logo.demande + dt;
    logo.fige = logo.demande > PENCHE.apres && tour > PENCHE.de && tour < PENCHE.a;
  }
  logo.opacite = !sEnVa(logo) ? 1 : GESTES[axo.e] ? borne((GESTES[axo.e] - axo.te) / FONDU) : 0;
}

/** Dans combien de secondes il bougera : 0, il bouge ; Infinity, l'image qu'il a lui suffit. */
export function attente(logo) {
  const { axo } = logo;
  if (logo.fige && !logo.souris) return Infinity;
  if (!axo || logo.geste || !seRepose(logo)) return 0;
  if (sEnVa(logo) && !logo.opacite) return Infinity;
  if (axo.e !== 'repos' || axo.te < POSE || logo.souris || axo.sf > 0.01) return 0;
  if (logo.uni) return Infinity;
  const u = axo.te % REFLET.tous;
  return u > REFLET.de && u < REFLET.a ? 0 : (REFLET.de - u + REFLET.tous) % REFLET.tous;
}

/**
 * À une échelle d'écran comme 125 %, 40 points font 50 pixels : aucun petit dessin n'a cette taille, et l'agrandir le floute. Le
 * plus grand qui y tient, s'il en est à moins d'un dixième (48 pour 50, 24 pour 25) ; sinon 0.
 */
export function cale(taille, px) {
  if (CALES.includes(px) || px % taille === 0) return 0;
  const dessin = CALES.find(un => un < px) ?? 0;
  return px - dessin < px / 10 ? dessin : 0;
}

/**
 * Le dessine dans sa toile : `taille`, en pixels de la page ; `px`, ceux de l'écran. `calme` (« moins d'animations ») : une
 * seule image de ce qu'il fait.
 */
export function tracer(logo, toile, contexte, taille, px, calme) {
  const neuf = () => new Axo({ uni: logo.uni, graine: logo.uni ? 1 + Math.floor(9 * Math.random()) : 0, fin: taille > GRAND ? 200 : 80 });
  if (calme) {
    logo.axo = Object.assign(neuf(), { calme: true, part: logo.part, voix: 0 });
    logo.axo.pose(logo.veut === 'travaille' ? 'ecrit' : seRepose(logo) ? 'repos' : logo.veut);
    logo.geste = null;
    logo.opacite = sEnVa(logo) ? 0 : 1;
  } else if (!logo.axo) {
    logo.axo = neuf();
    // (Parti avant d'avoir été vu : rien à montrer.)
    avancer(logo, 0);
  }
  if (!logo.opacite) {
    contexte.setTransform(1, 0, 0, 1, 0, 0);
    return contexte.clearRect(0, 0, px, px);
  }
  const dessin = cale(taille, px);
  if (dessin) {
    const brouillon = (logo.brouillon ??= document.createElement('canvas')),
      bord = Math.floor((px - dessin) / 2);
    if (brouillon.width !== dessin) brouillon.width = brouillon.height = dessin;
    sur(brouillon, dessin, dessin, logo.axo);
    contexte.setTransform(1, 0, 0, 1, 0, 0);
    contexte.clearRect(0, 0, px, px);
    contexte.drawImage(brouillon, bord, bord);
  } else sur(toile, px, taille, logo.axo);
  if (logo.opacite === 1) return;
  contexte.setTransform(1, 0, 0, 1, 0, 0);
  contexte.globalCompositeOperation = 'destination-in';
  contexte.fillStyle = `rgba(0,0,0,${logo.opacite})`;
  contexte.fillRect(0, 0, px, px);
  contexte.globalCompositeOperation = 'source-over';
}
