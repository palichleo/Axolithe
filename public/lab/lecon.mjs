/**
 * La leçon : ce qu'une version, une fois écrite, apprend de son original (axolithe_models::conversion::Apprentissage). Le serveur compte en
 * pas, et la page dit des minutes : un pas dure `allure` secondes.
 */
export class Lecon {
  constructor({ step, most, pace, gains, coming, ends, until = null }) {
    Object.assign(this, { pas: step, bout: most, allure: pace, vus: gains, prevus: coming, seule: ends, voulu: until });
  }
  /** Le pas où elle s'arrête : celui que l'utilisateur veut, sinon là où elle n'a presque plus rien à gagner. */
  get arret() {
    return Math.min(this.voulu ?? this.seule, this.bout);
  }
  /** Elle n'apprend plus : elle garde le meilleur de ce qu'elle a été. */
  get finie() {
    return this.pas >= this.arret;
  }
  /** Ce qu'il lui reste à apprendre, de 1 à 0. */
  get reste() {
    return this.finie ? 0 : 1 - this.pas / this.arret;
  }
  /** Ce qui reste à attendre, en secondes. */
  get secondes() {
    return Math.max(0, this.arret - this.pas) * this.allure;
  }
  /** De combien elle s'est rapprochée de son original, de 0 à 1, à la dernière mesure. */
  get proche() {
    return this.vus.at(-1)[1];
  }
  /** Le même, à ce pas : mesuré, ou prévu ; null quand rien ne le dit encore. */
  a(pas) {
    const points = [...this.vus, ...this.prevus],
      apres = points.findIndex(([un]) => un >= pas);
    if (apres < 0) return null;
    const [loin, gagne] = points[apres],
      [pres, avant] = points[Math.max(0, apres - 1)];
    return loin > pres ? avant + ((gagne - avant) * (pas - pres)) / (loin - pres) : gagne;
  }
}
