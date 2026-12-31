/**
 * Ce que la main fait à la caméra, sans rien dessiner : ce que le modèle permet, le geste, son nom, et le chemin que la
 * caméra fera vraiment. Une boule est celle de camera-gesture.mjs, `{ start, end, aim, shift, effect }` ; une pose est ce
 * que la main règle, `{ az, el, pres }` : des degrés à droite du sujet, au-dessus de lui, et plus près (une puissance de deux).
 *
 * De côté, la caméra va autour du sujet (`end`) ; en hauteur aussi, ou, pour un modèle qui lit un seul mouvement, elle monte
 * droit (`grue`, dans `shift`). Un sens que le modèle ne sait pas faire est fermé, avec sa raison : jamais une orbite montrée qui
 * ne viendra pas.
 * Un modèle qui ne sait faire qu'un mouvement : en commencer un autre remplace le premier.
 */
import { BALL_BOUNDS, angleOfPose, ballOf, ballPlayed, cameraFor, gestureAmount, gesturesOf, speedOfAmount } from '../camera-gesture.mjs';
import { ANGLE_PLACES, CAMERA_MOVES, CAMERA_SPEEDS, angleId, angleMove, cameraHasSpeed, cameraOff, cameraSpeedOver } from '../camera.mjs';
import { orbitBounds, orbitRefusal } from '../camera-orbit.mjs';
import { ease, poseAlong } from '../maquette.mjs';
import { croix, moins, unite } from './vecteurs.mjs';

const borne = (v, a, b) => Math.min(b, Math.max(a, v));

/**
 * Ce que le modèle permet. `cas` : 'video' (le mouvement d'une vidéo), 'image' (l'angle d'une image) ou 'prise'
 * (changer l'angle d'une prise). `camera` : ce que le Studio sait du modèle (camera-gesture.mjs, cameraFor) ; `guide` :
 * la vidéo suivra le relief de son image de début, et les mouvements se combinent. `cote`, `hauteur`, `distance` : s'il tourne,
 * s'il monte ('autour', 'grue' ou ''), s'il avance. `raisons` : pourquoi un sens est fermé, '' quand il ne l'est pas.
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
      cote: true,
      hauteur: 'autour',
      distance: !fixe,
      raisons: { cote: '', hauteur: '', distance: fixe ? bornes.distance.unavailable || 'Ce modèle garde la distance de la prise.' : '' },
      note: '',
    };
  }
  const liste = camera?.moves,
    sait = move => guide || (liste ? liste.includes(move) : !cameraOff(move)),
    // (Ce qui manque, jamais qui le ferait : une fiche ne dit pas si son modèle est libre.)
    manque = (geste, tel) => (pourquoi ? `${tel} demande le relief de l’image. ${pourquoi}` : sansImage ? `Pour ${geste}, donnez une image de début.` : `${modele} ne sait pas ${geste}.`),
    tourne = sait('orbit_right'),
    monte = sait('crane_up'),
    avance = sait('dolly_in');
  return {
    cas,
    camera,
    modele,
    lit: Boolean(liste),
    guide,
    seul: !guide,
    cote: tourne,
    hauteur: guide ? 'autour' : monte ? 'grue' : '',
    distance: avance,
    raisons: {
      cote: tourne ? '' : manque('tourner autour du sujet', 'Tourner autour du sujet'),
      hauteur: monte ? '' : manque('monter ou descendre', 'Monter ou descendre'),
      distance: avance ? '' : `${modele} ne sait pas avancer ni reculer.`,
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
  return ballOf({ ...b, [bout]: neuve, ...(bout === 'start' && lies && { end: { ...neuve } }) });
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

export const FACE = { az: 0, el: 0, pres: 0 };
export const deFace = ({ az, el, pres }) => !az && !el && !pres;
const presDe = distance => Math.log2(1 / distance),
  enPlace = ({ az, el, pres }) => ({ azimuth: az, elevation: el, distance: 2 ** -pres });
/** Ce que la main règle de cette boule, à ce bout : sa place autour du sujet, ou de combien elle est montée. */
export function poseDe(boule, peut, bout = 'end') {
  const b = ballOf(boule),
    { azimuth, elevation, distance } = b[bout];
  return { az: azimuth, el: elevation + (peut.hauteur === 'grue' ? b.shift.y : 0), pres: presDe(distance) };
}
/** La distance (en puissance de deux) à l'instant `t` d'un plan qui va de son début à sa fin. */
export const presA = (boule, t) => {
  const { start, end } = ballOf(boule);
  return presDe(start.distance + (end.distance - start.distance) * ease(t));
};
/**
 * La boule menée à cette pose. Une vidéo à faire : c'est son arrivée. `bout` : celui d'une prise. Un modèle à un seul
 * mouvement ne garde que le sens tenu (`sens` : 'az', 'el' ou 'pres') ; un sens qu'il ne sait pas faire ne change rien.
 */
export function mener(boule, pose, peut, { sens = '', bout = 'start' } = {}) {
  const b = ballOf(boule);
  if (peut.cas === 'image') return ballOf({ start: enPlace(pose), end: enPlace(pose) });
  if (peut.cas === 'prise') return deplacer(b, enPlace(pose), bout);
  // Suivre le sujet : le modèle conduit seul. Un geste reprend la main.
  if (!peut.seul) return ballOf({ ...b, end: enPlace(pose), effect: b.effect === 'follow' ? null : b.effect });
  if (!{ az: peut.cote, el: peut.hauteur, pres: peut.distance }[sens]) return b;
  if (sens === 'el' && peut.hauteur === 'grue') return ballOf({ shift: { x: 0, y: pose.el } });
  return ballOf({ end: enPlace({ ...FACE, [sens]: pose[sens] }) });
}
/**
 * Jusqu'où va la main : `az` (null : tout le tour), `el`, `pres`, du plus petit au plus grand ; `seul` : un sens à la fois.
 * Une image ou une prise a des places que le modèle connaît (`cotes`, `hauteurs`, `plans`), où la caméra se pose une fois
 * lâchée ; `refus(pose)` dit pourquoi l'une d'elles ne se fait pas, '' quand elle se fait ; `bute` : pourquoi elle ne tourne pas plus loin.
 * Une vidéo va où elle veut.
 */
export function limites(peut) {
  if (peut.cas === 'video') {
    const { azimuth, elevation, distance, shift } = BALL_BOUNDS;
    return {
      az: peut.cote ? [azimuth.min, azimuth.max] : [0, 0],
      el: peut.hauteur === 'grue' ? [-shift, shift] : peut.hauteur ? [elevation.min, elevation.max] : [0, 0],
      pres: peut.distance ? [presDe(distance.max), presDe(distance.min)] : [0, 0],
      seul: peut.seul,
      bute: '',
    };
  }
  const l = peut.bornes,
    ici = (az, el = 0, pres = 0) => refus(mener(null, { az, el, pres }, peut), peut),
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
    const joue = ballPlayed(b),
      gestes = gesturesOf(joue);
    if (!peut.seul || !gestes.length) return joue;
    if (joue.effect === 'handheld' || joue.effect === 'follow') return ballOf({ effect: joue.effect });
    return gestes.length > 1 ? principal(joue, gestes[0].kind) : joue;
  }
  const l = peut.bornes,
    pres = pose => {
      const { azimuth, elevation, distance } = angleMove(angleId('angle', angleOfPose(pose)));
      return {
        azimuth: l ? borne(azimuth, l.azimuth.min, l.azimuth.max) : azimuth,
        elevation: l ? borne(elevation, l.elevation.min, l.elevation.max) : elevation,
        distance: l ? borne(distance, l.distance.min, l.distance.max) : distance,
      };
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
const nomDe = ({ kind, move }) =>
  kind === 'arc'
    ? move === 'crane_up'
      ? 'Plongée'
      : 'Contre-plongée'
    : CAMERA_MOVES.find(({ id }) => id === move).name;
/** Les mouvements d'une vidéo, le plus grand d'abord : `[{ nom, vitesse }]` (« Orbite droite », « lente ») ; vide sans mouvement. */
export function mouvements(boule) {
  const b = ballOf(boule),
    dits = gesturesOf(b).map(geste => {
      const elle = geste.kind === 'arc' || CAMERA_MOVES.find(({ id }) => id === geste.move).she,
        vitesse = cameraHasSpeed(geste.move) ? CAMERA_SPEEDS.find(({ id }) => id === speedOfAmount(Math.abs(geste.amount))).said[elle ? 1 : 0] : '';
      return { nom: nomDe(geste), vitesse };
    });
  if (b.effect === 'handheld' || b.effect === 'follow') dits.push({ nom: CAMERA_MOVES.find(({ id }) => id === b.effect).name, vitesse: '' });
  return dits;
}
/** Le nom entier du geste : « Orbite droite, lente », « Orbite droite + Plongée », « 3/4 droit → Profil droit ». */
export function nommer(boule, peut) {
  if (peut.cas !== 'video') {
    const { start, end } = ballOf(boule),
      [debut, fin] = [start, end].map(pose => angleMove(angleId('angle', angleOfPose(pose))).name);
    return debut === fin ? debut : debut + ' → ' + fin;
  }
  const dits = mouvements(boule);
  if (dits.length !== 1) return dits.map(({ nom }) => nom).join(' + ') || 'Plan fixe';
  const [{ nom, vitesse }] = dits;
  return vitesse ? nom + ', ' + vitesse : nom;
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
