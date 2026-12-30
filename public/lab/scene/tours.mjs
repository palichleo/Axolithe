/**
 * Les tours : où est chacune, sa hauteur et sa lumière à chaque instant, et laquelle est sous le doigt. Des nombres seulement : ni toile, ni
 * page. Tout se mesure au nombre de couches : la ville garde sa forme, qu'elle en ait quatre ou quatre-vingts.
 */
import { BLOC } from './nuanceurs.mjs';

const LONG = BLOC.reduce((somme, combien) => somme + combien, 0),
  /** L'original a seize étages, un par bit ; sa hauteur, à côté de la longueur de la ville. */
  ETAGES = 16,
  HAUTE = 0.158,
  /** Entre deux rangées, et ce qui sépare en plus deux groupes. */
  RUE = 0.26,
  AVENUE = 0.9,
  /** Le côté de la partie la plus lourde ; une tour ne devient jamais un trait. */
  LARGE = 0.76,
  FINE = 0.13,
  /** Avant le début des temps : ce qui est déjà arrivé. */
  JADIS = -9;
/** Ce que dure un changement, en secondes. */
export const DUREES = { hauteur: 0.9, lumiere: 0.35 };

const adoucir = x => (x >= 1 ? 1 : x <= 0 ? 0 : 1 - 2 ** (-10 * x)),
  /** Une valeur qui va d'un point à un autre : [avant, après, heure du départ]. */
  valeur = ([avant, apres, depart], ici, duree) => avant + (apres - avant) * adoucir((ici - depart) / duree);

export class Tours {
  liste = [];
  couches = 0;
  etage = 0;
  /** La profondeur de la ville, d'une rangée à l'autre. */
  fond = 0;

  get originale() {
    return ETAGES * this.etage;
  }

  /** `parties` : `{ couche (à partir de 1), rangee, groupe, nombre }`. */
  batir(parties, couches) {
    const lourde = Math.max(...parties.map(une => une.nombre)),
      coteDe = nombre => Math.max(FINE, LARGE * Math.sqrt(nombre / lourde)),
      /** Une rangée prend la place de sa plus large tour : les parties minces d'un modèle à experts se serrent. */
      rangees = new Map(),
      milieux = new Map();
    for (const { rangee, groupe, nombre } of parties) rangees.set(rangee, { groupe, large: Math.max(rangees.get(rangee)?.large ?? 0, coteDe(nombre)) });
    let ici = 0,
      avant;
    for (const [rangee, { groupe, large }] of [...rangees].sort(([a], [b]) => a - b)) {
      if (avant !== undefined && groupe !== avant) ici += AVENUE;
      milieux.set(rangee, ici + (large + RUE) / 2);
      ici += large + RUE;
      avant = groupe;
    }
    Object.assign(this, { couches, etage: (couches * HAUTE) / ETAGES, fond: ici });
    this.liste = parties.map(({ couche, rangee, nombre }) => {
      const cote = coteDe(nombre);
      return { x: couche - 0.5 - cote / 2, z: ici - milieux.get(rangee) - cote / 2, cote, hauteur: [0, 0, JADIS], lumiere: [0, 0, JADIS], teinte: 0 };
    });
    this.nombres = new Float32Array(this.liste.length * LONG);
  }

  /**
   * Ce que devient la tour `k`. `teinte` : ce qui passe d'irisé sur elle, de 0 à 1. `retard` : sa hauteur attend tant de secondes. Rend l'heure
   * où tout sera posé, 0 quand rien ne change. `calme` : sans mouvement, tout est déjà posé.
   */
  regler(k, { bits, lumiere, teinte = 0, retard = 0 }, ici, calme) {
    const tour = this.liste[k],
      irisee = tour.teinte !== teinte,
      aller = (cle, but, depart) => {
        const suite = tour[cle];
        if (suite[1] === but) return 0;
        tour[cle] = calme ? [but, but, JADIS] : [valeur(suite, ici, DUREES[cle]), but, depart];
        return calme ? ici : depart + DUREES[cle];
      };
    tour.teinte = teinte;
    return Math.max(aller('hauteur', bits * this.etage, ici + retard), aller('lumiere', lumiere, ici), irisee ? ici : 0);
  }

  /** Le milieu de son toit, à cette heure. */
  toit(k, ici) {
    const { x, z, cote, hauteur } = this.liste[k];
    return [x + cote / 2, valeur(hauteur, ici, DUREES.hauteur), z + cote / 2];
  }

  /** La première tour que rencontre ce regard : `de`, son départ, `vers`, sa direction. -1 : aucune. */
  toucher({ de, vers }, ici) {
    let pres = Infinity,
      qui = -1;
    this.liste.forEach(({ x, z, cote, hauteur }, k) => {
      const bas = [x, 0, z],
        haut = [x + cote, valeur(hauteur, ici, DUREES.hauteur), z + cote];
      let entre = 0,
        sort = pres;
      for (let i = 0; i < 3; i++) {
        const bords = [(bas[i] - de[i]) / vers[i], (haut[i] - de[i]) / vers[i]];
        entre = Math.max(entre, Math.min(...bords));
        sort = Math.min(sort, Math.max(...bords));
      }
      if (entre < sort) [pres, qui] = [entre, k];
    });
    return qui;
  }

  /** Toutes, telles que la carte les lit (nuanceurs.mjs, `BLOC`). `montree(k)` : la teinte irisée de celle que l'on montre, de 0 à 1. */
  remplir(montree) {
    this.liste.forEach(({ x, z, cote, hauteur, lumiere, teinte }, k) => this.nombres.set([x, z, cote, cote, ...hauteur, 0, ...lumiere, 0, montree(k) || teinte], k * LONG));
    return this.nombres;
  }
}

/** Des grains de lumière tout autour : sans eux, avancer ne se sentirait pas. Toujours les mêmes, d'un tirage fixe. */
export function semer(couches, combien = 900) {
  const nombres = new Float32Array(combien * LONG);
  let graine = 9;
  const tirer = () => (graine = (graine * 16807) % 2147483647) / 2147483647;
  for (let i = 0; i < combien; i++) {
    const n = couches,
      grain =
        i < combien * 0.45
          ? [n * (tirer() * 1.5 - 0.25), n * 0.5 * tirer() ** 2 + 0.2, n * (tirer() * 1.1 - 0.45), 0.7 + tirer() * 0.7, 0.1 + 0.25 * tirer()]
          : [n * (tirer() * 7 - 3), n * (tirer() * 3.2 - 0.9), n * (tirer() * 7 - 3.4), 0.7 + 1.1 * tirer() ** 3, 0.12 + 0.5 * tirer() ** 2];
    nombres.set(grain, i * LONG);
  }
  return nombres;
}
