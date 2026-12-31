/**
 * La première fois, et une seule, la caméra fait un petit aller et retour : on comprend ce qui se tient. Pour une vidéo, le décor, puis le
 * sujet ; pour une image, la boule. Rien ici ne dessine.
 */
const INVITES = {
  image: { cle: 'axolithe-camera-vue', pas: [{ dure: 2300, vers: { az: 27, el: -7 } }] },
  video: { cle: 'axolithe-camera-attrape', pas: [{ quoi: 'decor', dure: 1500, vers: { px: 11 } }, { quoi: 'sujet', dure: 1500, vers: { sx: -11 } }] },
};
// Le temps que la boule soit sortie.
const APRES = 280;

/** `cas` : geste.mjs, `capacites`. */
export function invitation(cas) {
  const { cle, pas } = INVITES[cas] ?? INVITES.image,
    longue = pas.reduce((somme, { dure }) => somme + dure, 0);
  let debut = 0,
    passee = false;
  return {
    get encours() {
      return Boolean(debut);
    },
    /** `peut(sens)` : ce que le modèle sait faire ; il n'est jamais montré ce qu'il ne fera pas. */
    commencer(heure, peut) {
      if (localStorage.getItem(cle) || !pas.every(({ vers }) => Object.keys(vers).every(peut))) return;
      debut = heure + APRES;
      localStorage.setItem(cle, '1');
    },
    /** Où elle en est : ce qu'elle montre (`quoi` : 'decor', 'sujet' ou '') et la pose ; null quand il n'y en a pas. */
    a(heure) {
      if (!debut) return null;
      let x = heure - debut;
      if (x >= longue) {
        debut = 0;
        passee = true;
        return null;
      }
      const la = pas.find(({ dure }) => x < dure || ((x -= dure), false)),
        part = Math.sin((Math.PI * Math.max(0, x)) / la.dure) ** 2;
      return { quoi: x > 0 ? (la.quoi ?? '') : '', pose: Object.fromEntries(Object.entries(la.vers).map(([sens, v]) => [sens, v * part])) };
    },
    /** Vient-elle de finir seule ? Une fois. */
    finie: () => passee && !(passee = false),
    arreter: () => (debut = 0),
  };
}
