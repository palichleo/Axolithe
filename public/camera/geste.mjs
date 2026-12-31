/**
 * Ce que la main fait à la caméra, sans rien dessiner : ce que le modèle permet, le geste, son nom, et le chemin que la
 * caméra fera vraiment. Une boule est celle de camera-gesture.mjs, `{ start, end, aim, shift, effect }` ; une pose est ce
 * que la main règle, sept sens : `az`, `el` (des degrés à droite du sujet, au-dessus de lui), `pres` (une puissance de deux), et pour
 * une vidéo `px`, `py` (tournée sur place, `aim`) et `sx`, `sy` (portée de côté et vers le haut, `shift`), en degrés aussi.
 *
 * On attrape ce qu'on veut bouger (`limites`, `sens`) : la boule, la caméra va autour du sujet, ou monte droit pour un modèle qui lit un
 * seul mouvement ; le décor, elle tourne sur place ; le sujet, elle glisse de côté. Un sens que le modèle ne sait pas faire est
 * fermé, avec sa raison : jamais une orbite montrée qui ne viendra pas.
 * Un modèle qui ne sait faire qu'un mouvement : en commencer un autre remplace le premier.
 */
import { BALL_BOUNDS, angleOfPose, ballOf, ballPlayed, ballTaken, cameraFor, effectOff, gestureAmount, gesturesOf, holdLeft, speedOfAmount } from '../camera-gesture.mjs';
import { ANGLE_PLACES, angleId, angleMove, cameraOff, cameraSaid, cameraSpeedOver } from '../camera.mjs';
import { orbitBounds, orbitRefusal, orbitZone } from '../camera-orbit.mjs';
import { ease, poseAlong } from '../maquette.mjs';
import { croix, fois, moins, plus, unite } from './vecteurs.mjs';

const borne = (v, a, b) => Math.min(b, Math.max(a, v));
const LIBRE = { az: '', el: '', pres: '', px: '', py: '', sx: '', sy: '' };

/**
 * Ce que le modèle permet. `cas` : 'video' (le mouvement d'une vidéo), 'image' (l'angle d'une image) ou 'prise'
 * (changer l'angle d'une prise). `camera` : ce que le Studio sait du modèle (camera-gesture.mjs, cameraFor) ; `guide` :
 * la vidéo suivra le relief de son image de début, et les mouvements se combinent. `raisons` : pourquoi un sens est fermé, '' quand il
 * ne l'est pas. `monte` : le sens où la boule tirée vers le haut l'emmène, `el` ou `sy`. `tenues` : comment la caméra peut être
 * tenue, et pourquoi pas ; null quand la question ne se pose pas (une image, une prise).
 * `imageDeFin` : la vidéo en a une, et c'est elle qui commande l'arrivée. `pourquoi` : ce qui manque pour que la vidéo suive
 * le relief de son image ; `sansImage` : c'est l'image de début elle-même.
 */
export function capacites({ cas = 'video', camera = true, guide = false, modele = '', refilm = null, imageDeFin = false, pourquoi = '', sansImage = false }) {
  if (cas !== 'video') {
    const bornes = cas === 'prise' ? orbitBounds(refilm) : null,
      fixe = Boolean(bornes) && bornes.distance.min === bornes.distance.max;
    return {
      cas,
      camera,
      modele,
      bornes,
      seul: false,
      monte: 'el',
      tenues: null,
      raisons: { ...LIBRE, pres: fixe ? bornes.distance.unavailable || 'Ce modèle garde la distance de la prise.' : '' },
      note: '',
    };
  }
  const liste = camera?.moves,
    sait = move => guide || (liste ? liste.includes(move) : !cameraOff(move)),
    // (Ce qui manque, jamais qui le ferait : une fiche ne dit pas si son modèle est libre.)
    manque = (geste, tel) => (pourquoi ? `${tel} demande le relief de l’image. ${pourquoi}` : sansImage ? `Pour ${geste}, donnez une image de début.` : `${modele} ne sait pas ${geste}.`),
    // (Le relief ne donne que ces deux-là : le reste, un modèle le sait par les mots ou ne le sait pas.)
    monter = sait('crane_up') ? '' : manque('monter ou descendre', 'Monter ou descendre'),
    seulement = (move, geste) => (sait(move) ? '' : `${modele} ne sait pas ${geste}.`);
  return {
    cas,
    camera,
    modele,
    lit: Boolean(liste),
    guide,
    seul: !guide,
    monte: guide ? 'el' : 'sy',
    tenues: Object.fromEntries(['', 'handheld', 'follow'].map(tenue => [tenue, tenue && !guide ? effectOff(camera, tenue, modele) : ''])),
    raisons: {
      az: sait('orbit_right') ? '' : manque('tourner autour du sujet', 'Tourner autour du sujet'),
      el: monter,
      pres: seulement('dolly_in', 'avancer ni reculer'),
      px: seulement('pan_right', 'tourner sur place'),
      py: seulement('tilt_up', 'basculer vers le haut ni vers le bas'),
      sx: seulement('truck_right', 'glisser de côté'),
      sy: monter,
    },
    note: guide
      ? imageDeFin
        ? 'L’image de fin décide où la caméra arrive.'
        : ''
      : 'Un seul mouvement à la fois avec ce modèle.',
  };
}

const memePlace = (a, b) => a.azimuth === b.azimuth && a.elevation === b.elevation && a.distance === b.distance;
/** L'angle change-t-il du début à la fin ? */
export const bouge = boule => {
  const { start, end } = ballOf(boule);
  return !memePlace(start, end);
};
/**
 * L'angle d'une image ou d'une prise, changé à un bout. Tant que la fin n'a pas bougé, elle suit le début : le même
 * angle tout du long. Remise sur le début, elle le suit de nouveau.
 */
export function deplacer(boule, pose, bout = 'start') {
  const b = ballOf(boule),
    lies = memePlace(b.start, b.end),
    neuve = { ...b[bout], ...pose };
  return { ...b, [bout]: neuve, ...(bout === 'start' && lies && { end: { ...neuve } }) };
}

/** De plusieurs mouvements, celui de cette sorte, seul : pour un modèle qui n'en fait qu'un. */
function principal(boule, kind) {
  const { start, end, aim, shift, effect } = ballOf(boule),
    seul = {
      orbit: { end: { ...start, azimuth: end.azimuth } },
      arc: { end: { ...start, elevation: end.elevation } },
      dolly: { end: { ...start, distance: end.distance }, effect: effect === 'zoom' ? effect : null },
      pan: { aim: { x: aim.x, y: 0 } },
      tilt: { aim: { x: 0, y: aim.y } },
      truck: { shift: { x: shift.x, y: 0 } },
      crane: { shift: { x: 0, y: shift.y } },
    }[kind];
  return ballOf({ start, end: start, ...seul });
}

export const FACE = { az: 0, el: 0, pres: 0, px: 0, py: 0, sx: 0, sy: 0 };
export const deFace = ({ az, el, pres }) => !az && !el && !pres;
const presDe = distance => Math.log2(1 / distance),
  enPlace = ({ az, el, pres }) => ({ azimuth: az, elevation: el, distance: 2 ** -pres });
/** Ce que la main règle de cette boule, à ce bout. */
export function poseDe(boule, bout = 'end') {
  const { [bout]: place, aim, shift } = ballOf(boule);
  return { az: place.azimuth, el: place.elevation, pres: presDe(place.distance), px: aim.x, py: aim.y, sx: shift.x, sy: shift.y };
}
/** La distance (en puissance de deux) à l'instant `t` d'un plan qui va de son début à sa fin. */
export const presA = (boule, t) => {
  const { start, end } = ballOf(boule);
  return presDe(start.distance + (end.distance - start.distance) * ease(t));
};
/**
 * La boule menée à cette pose. Une vidéo à faire : c'est son arrivée. `bout` : celui d'une prise. Un modèle à un seul
 * mouvement ne garde que le sens tenu (`sens` : 'az', 'px'…) ; un sens qu'il ne sait pas faire ne change rien. `fine` : sans
 * l'arrondir au degré, pour la montrer pendant qu'elle bouge.
 */
export function mener(boule, pose, peut, { sens = '', bout = 'start', fine = false } = {}) {
  const rendre = fine ? menee => menee : ballOf,
    b = ballOf(boule);
  if (peut.cas === 'image') return rendre({ start: enPlace(pose), end: enPlace(pose) });
  if (peut.cas === 'prise') return rendre(deplacer(b, enPlace(pose), bout));
  if (peut.seul && (!sens || peut.raisons[sens])) return b;
  const { px, py, sx, sy, ...place } = peut.seul ? { ...FACE, [sens]: pose[sens] } : pose,
    menee = { end: enPlace(place), aim: { x: px, y: py }, shift: { x: sx, y: sy } };
  // Suivre le sujet : le modèle conduit seul. Un geste reprend la main.
  return rendre(peut.seul ? menee : { ...b, ...menee, effect: b.effect === 'follow' ? null : b.effect });
}
/**
 * La caméra tenue autrement (`tenue` : '', 'handheld' ou 'follow'). À l'épaule s'ajoute aux mouvements, sauf pour un modèle qui n'en
 * fait qu'un ; suivre le sujet les remplace.
 */
export function tenir(boule, tenue, peut) {
  const b = ballOf(boule);
  if (tenue === 'follow' || (tenue && peut.seul)) return ballOf({ effect: tenue });
  return { ...b, effect: tenue || (b.effect === 'zoom' ? b.effect : null) };
}
/** Comment elle est tenue : '', 'handheld' ou 'follow'. */
export const tenueDe = boule => (['handheld', 'follow'].includes(boule?.effect) ? boule.effect : '');
/** Ce qui est dit d'une façon de la tenir que ce modèle ne fait pas, alors que le mouvement reste ; '' sinon. */
export const tenuePerdue = (boule, peut) => (peut.tenues && !peut.guide ? holdLeft(peut.camera, boule, peut.modele) : '');
/**
 * Jusqu'où va la main, dans chaque sens, du plus petit au plus grand (`az` à null : tout le tour) ; `seul` : un sens à la fois.
 * `sens` : les deux sens où l'on tire ce qu'on a saisi, de côté et de haut en bas ('tour' : la boule ; 'decor', 'sujet' : dans l'image).
 * Une image ou une prise a des places que le modèle connaît (`cotes`, `hauteurs`, `plans`), où la caméra se pose une fois
 * lâchée ; `refus(pose)` dit pourquoi l'une d'elles ne se fait pas, '' quand elle se fait ; `bute` : pourquoi elle ne tourne pas plus loin.
 * Une vidéo va où elle veut.
 */
export function limites(peut) {
  if (peut.cas === 'video') {
    const { azimuth, elevation, distance, aim, shift } = BALL_BOUNDS,
      bornes = {
        az: [azimuth.min, azimuth.max],
        el: [elevation.min, elevation.max],
        pres: [presDe(distance.max), presDe(distance.min)],
        px: [-aim, aim],
        py: [-aim, aim],
        sx: [-shift, shift],
        sy: [-shift, shift],
      };
    return {
      ...Object.fromEntries(Object.entries(bornes).map(([sens, l]) => [sens, peut.raisons[sens] ? [0, 0] : l])),
      sens: { tour: ['az', peut.monte], decor: ['px', 'py'], sujet: ['sx', 'sy'] },
      seul: peut.seul,
      bute: '',
    };
  }
  const l = peut.bornes,
    ici = (az, el = 0, pres = 0) => refus(mener(null, { ...FACE, az, el, pres }, peut), peut),
    dans = (places, bornes) => places.map(({ value }) => value).filter(v => !bornes || (v >= bornes.min && v <= bornes.max)).sort((a, b) => a - b),
    tous = dans(ANGLE_PLACES.views),
    // (De face, rien n'est demandé : ce n'est pas un angle refusé.)
    cotes = dans(ANGLE_PLACES.views, l?.azimuth).filter(az => !az || !ici(az)),
    hauteurs = dans(ANGLE_PLACES.heights, l?.elevation),
    plans = dans(ANGLE_PLACES.shots, l?.distance).map(presDe).reverse(),
    plusLoin = tous.find(az => !cotes.includes(az));
  return {
    az: plusLoin === undefined ? null : [cotes[0], cotes.at(-1)],
    el: [hauteurs[0], hauteurs.at(-1)],
    pres: [plans[0], plans.at(-1)],
    cotes,
    hauteurs,
    plans,
    sens: { tour: ['az', peut.monte] },
    seul: false,
    bute: plusLoin === undefined ? '' : ici(plusLoin),
    refus: pose => (deFace(pose) ? '' : ici(pose.az, pose.el, pose.pres)),
  };
}

/**
 * La boule une fois lâchée : un petit mouvement revient à zéro ; une image prend l'angle le plus proche. Pour un modèle
 * à un seul mouvement, ce qu'un autre combinait se réduit au geste qui partira.
 */
export function poser(boule, peut) {
  const b = ballOf(boule);
  if (peut.cas === 'video') {
    if (b.effect === 'zoom' && !gesturesOf(b).some(({ kind }) => kind === 'dolly')) {
      b.effect = null;
      b.end.distance = b.start.distance;
    }
    const joue = ballPlayed(peut.guide ? b : ballTaken(peut.camera, b)),
      gestes = gesturesOf(joue);
    if (!peut.seul || !gestes.length) return joue;
    if (tenueDe(joue)) return ballOf({ effect: joue.effect });
    return gestes.length > 1 ? principal(joue, gestes[0].kind) : joue;
  }
  const l = peut.bornes,
    pres = pose => {
      const { azimuth, elevation, distance } = angleMove(angleId('angle', angleOfPose(pose))),
        nette = {
          azimuth: l ? borne(azimuth, l.azimuth.min, l.azimuth.max) : azimuth,
          elevation: l ? borne(elevation, l.elevation.min, l.elevation.max) : elevation,
          distance: l ? borne(distance, l.distance.min, l.distance.max) : distance,
        };
      // (« Profil gauche, plongée », demandé au Chat : dans ces mots, le modèle ne tient qu'un peu avant la place ; elle y reste.)
      return l && orbitZone(nette, l) === 'out' && orbitZone(pose, l) !== 'out' ? pose : nette;
    };
  return ballOf({ start: pres(b.start), end: pres(b.end) });
}
export const auRepos = boule => {
  const b = ballOf(boule);
  return !b.effect && !gesturesOf(b).length && !b.start.azimuth && !b.start.elevation && b.start.distance === 1;
};
/** Toutes les images partent d'une place : la boule d'un angle gardé pour un modèle ou pour l'autre. */
export const placer = boule => {
  const b = ballOf(boule),
    face = p => !p.azimuth && !p.elevation && p.distance === 1,
    ici = face(b.end) ? b.start : b.end;
  return ballOf({ start: ici, end: ici });
};
/** Pourquoi cet angle ou ce mouvement ne sera pas fait, '' quand il le sera : une prise trop près (camera-orbit.mjs), une image de dos… */
export const refus = (boule, peut) => {
  if (peut.bornes) return orbitRefusal(camerasDe(boule), peut.bornes);
  // (Guidée par son relief, une vidéo fait tout ; de face ou fixe, rien n'est refusé.)
  if (peut.guide || (peut.cas === 'video' && auRepos(boule))) return '';
  const { state, why, limit } = cameraFor(peut.camera, ballOf(boule), peut.modele);
  return state === 'off' ? (limit ?? why) : '';
};
/** La caméra d'une prise comme camera-orbit.mjs la lit : tenue, ou du début à la fin. */
export const camerasDe = boule => {
  const { start, end } = ballOf(boule);
  return memePlace(start, end) ? { mode: 'fixed', fixed: end } : { mode: 'move', start, end };
};
export const bouleDe = ({ mode, fixed, start, end }) => ballOf(mode === 'move' ? { start, end } : { start: fixed, end: fixed });

// Monter ou descendre en tournant autour du sujet : le modèle guidé le fait, ce n'est pas une grue.
const AUTOUR = { crane_up: { name: 'Plongée', she: true }, crane_down: { name: 'Contre-plongée', she: true } };
/** Les mouvements d'une vidéo, le plus grand d'abord : « Orbite droite lente » ; vide sans mouvement. */
export const mouvements = boule =>
  gesturesOf(boule).map(({ kind, move, amount }) => cameraSaid(move, speedOfAmount(Math.abs(amount)), kind === 'arc' ? AUTOUR[move] : {}));
/** Tout ce que fait la caméra d'une vidéo, un mot par ligne : ses mouvements, puis comment elle est tenue. */
export function gestesDits(boule) {
  const tenue = tenueDe(boule),
    dits = tenue === 'follow' ? [] : mouvements(boule);
  return tenue ? [...dits, cameraSaid(tenue)] : dits;
}

/**
 * Ce que la caméra fera vraiment : `part`, ce qu'elle parcourt du geste avant la fin de la vidéo ; `doux`, si elle part
 * et s'arrête doucement. Un modèle qui lit la caméra va d'un pas égal, et n'accélère que jusqu'à un point : sur un plan
 * très court, il s'arrête avant (runner/video/camera.py, `poses`).
 */
export function allure(boule, peut, images = 81) {
  if (peut.cas !== 'video' || !peut.lit) return { part: 1, doux: true };
  const voulu = gestureAmount(boule);
  if (!voulu) return { part: 1, doux: false };
  const fait = (cameraSpeedOver(voulu, images) * Math.max(1, images - 1)) / 81;
  return { part: Math.min(1, fait / voulu), doux: false };
}
/** Ce qu'il faut savoir de ce mouvement : un plan trop court, un seul à la fois. */
export const noteDe = (peut, { part }) => (part < 0.93 ? `Plan court : la caméra n’ira qu’à ${Math.round(part * 100)} % de ce mouvement.` : peut.note);

export const SUJET = [0, 0, -1];
/** Entre deux vues, `part` de la seconde. */
export function entre(a, b, part) {
  const o = plus(fois(a.o, 1 - part), fois(b.o, part)),
    d = unite(plus(fois(a.d, 1 - part), fois(b.d, part))),
    r = unite(croix(d, [0, 1, 0]));
  return { ...a, o, d, r, u: croix(r, d) };
}
/**
 * Où est la caméra à l'instant `t` (de 0 à 1) d'un plan de `duree` secondes, le sujet à une unité devant l'image de
 * début : `{ o, d, r, u, fov }`, sa place, ses trois axes (devant, à droite, en haut) et son champ en degrés.
 * C'est le trajet du guide que le modèle reçoit (maquette.mjs).
 */
export function poseA(boule, t, { fov, duree = 5, allure: { part, doux } = { part: 1, doux: true } }) {
  const { position, target, fov: champ } = poseAlong(boule, {
      eye: [0, 0, 0],
      subject: SUJET,
      fov,
      gone: (doux ? ease(t) : t) * part,
      at: t * duree,
    }),
    d = unite(moins(target, position)),
    r = unite(croix(d, [0, 1, 0]));
  return { o: position, d, r, u: croix(r, d), fov: champ };
}
