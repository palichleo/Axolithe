/**
 * Un plan qui se joue seul : il va du début à la fin, s'arrête, revient vite, recommence ; trois fois, puis il attend. `t` va de
 * 0 (le début) à 1 (la fin). Rien ici ne sait ce qui bouge.
 */
const TOURS = 3;
// Le temps de regarder l'arrivée, puis le départ, et celui du retour, en secondes.
const ARRIVEE = 0.7;
const DEPART = 0.35;
const RETOUR = 0.55;
// Un plan très long ne se joue pas plus de huit secondes.
const LONGUEUR = 8;

export function lecture() {
  let phase = '',
    patience = 0,
    tours = 0;
  const l = {
    t: 0,
    get joue() {
      return Boolean(phase);
    },
    /** `apres` : une pause avant de partir, quand on vient de lâcher la caméra à l'arrivée. */
    lancer({ apres = 0 } = {}) {
      if (l.t >= 1 && !apres) l.t = 0;
      phase = l.t >= 1 ? 'arrivee' : 'avant';
      patience = apres;
      tours = TOURS + (phase === 'arrivee');
    },
    arreter: () => (phase = ''),
    aller(t) {
      phase = '';
      l.t = Math.min(1, Math.max(0, t));
    },
    /** `dt` secondes plus tard, pour un plan de `duree` secondes. Rend vrai tant qu'il joue. */
    avancer(dt, duree) {
      if (phase === 'avant') {
        l.t = Math.min(1, l.t + dt / Math.min(LONGUEUR, duree));
        if (l.t === 1) [phase, patience] = ['arrivee', ARRIVEE];
      } else if (phase === 'retour') {
        l.t = Math.max(0, l.t - dt / RETOUR);
        if (l.t === 0) [phase, patience] = ['depart', DEPART];
      } else if (phase) {
        patience -= dt;
        if (patience <= 0 && phase === 'depart') phase = 'avant';
        else if (patience <= 0) phase = --tours > 0 ? 'retour' : '';
      }
      return Boolean(phase);
    },
  };
  return l;
}
