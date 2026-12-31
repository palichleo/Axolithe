/**
 * Ce qu'on sent de la main qui tient la caméra d'une vidéo, pendant que le plan se joue : à l'épaule, l'image tremble à peine ; suivi, le sujet marche
 * et le décor file derrière lui. Arrêtée ou tenue par la souris, la caméra est calme.
 */
import { entre, poseA, tenueDe } from './geste.mjs';

// La main se sent, et se perd, en tant de secondes.
const VIENT = 0.35;
const PART = 0.25;
// Suivi, le sujet fait tant de chemin par seconde, et monte un peu à chaque pas.
const MARCHE = { vitesse: 0.62, pas: 0.0065, cadence: 11.5 };

export function sentie() {
  let ampleur = 0;
  return {
    /** `dt` secondes plus tard ; `joue` : le plan se joue, sans la souris. Rend vrai tant que cela change. */
    avancer(dt, boule, joue) {
      const but = joue && tenueDe(boule) ? 1 : 0,
        pas = dt / (but ? VIENT : PART);
      ampleur = Math.abs(but - ampleur) <= pas ? but : ampleur + Math.sign(but - ampleur) * pas;
      return ampleur !== but;
    },
    /** La vue de cette boule à l'instant `t` : `calmee`, sans la main qui la tient, et `P`, avec elle. `options` : geste.mjs, `poseA`. */
    vue(boule, t, options) {
      const calmee = poseA({ ...boule, effect: tenueDe(boule) ? null : boule.effect }, t, options);
      return { calmee, P: ampleur && tenueDe(boule) === 'handheld' ? entre(calmee, poseA(boule, t, options), ampleur) : calmee };
    },
    /** Ce qui entoure le mannequin après `temps` secondes (vue/decor.mjs, `mannequin`). */
    autour(boule, temps) {
      const suit = tenueDe(boule) === 'follow';
      return { monde: 1, defile: suit ? temps * MARCHE.vitesse : 0, pas: suit ? -MARCHE.pas * (1 - Math.cos(temps * MARCHE.cadence)) * ampleur : 0 };
    },
  };
}
