/** Le petit monde des scènes, le même partout : la mer et la lune, un bateau, un chemin, un promeneur, un chat. On compare les gestes, pas les images. */
import { EAU, GRIS, I, LUNE, MAUVE, R, alea, ciel, fois, plus } from './grille.mjs';

const BATEAU = [
  '.....m.....',
  '.....mi....',
  '....imii...',
  '...iimiii..',
  '..iiimiiii.',
  '.....m.....',
  'cccccccccc.',
  '.cccccccc..',
];
export const COTE = [
  // le promeneur, de côté : le grand pas, puis le passage
  [
    '..hhh..',
    '..hff..',
    '..hff..',
    '...f...',
    '..ccc..',
    '.ccccc.',
    '.ccc.a.',
    '..ccc..',
    '..ccc..',
    '..jjj..',
    '.jj.jj.',
    'jj...jj',
    'b.....b',
  ],
  [
    '..hhh..',
    '..hff..',
    '..hff..',
    '...f...',
    '..ccc..',
    '..ccc..',
    '..cca..',
    '..ccc..',
    '..ccc..',
    '..jjj..',
    '..jj...',
    '..jjj..',
    '..b.b..',
  ],
];
export const FACE = [
  [
    '..hhh..',
    '..fff..',
    '..fff..',
    '...f...',
    '.ccccc.',
    'ccccccc',
    'c.ccc.c',
    'a.ccc.a',
    '..ccc..',
    '..jjj..',
    '..j.j..',
    '..j.b..',
    '..b....',
  ],
  [
    '..hhh..',
    '..fff..',
    '..fff..',
    '...f...',
    '.ccccc.',
    'ccccccc',
    'c.ccc.c',
    'a.ccc.a',
    '..ccc..',
    '..jjj..',
    '..j.j..',
    '..b.j..',
    '....b..',
  ],
];
export const ROBOT = [
  [
    '...o...',
    '.ttttt.',
    '.tttet.',
    '.ttttt.',
    '...g...',
    '.iiiii.',
    '.iiiii.',
    '.iiiig.',
    '.iiiii.',
    '..ggg..',
    '.gg.gg.',
    'gg...gg',
    't.....t',
  ],
  [
    '...o...',
    '.ttttt.',
    '.tttet.',
    '.ttttt.',
    '...g...',
    '.iiiii.',
    '.iiiii.',
    '.iigii.',
    '.iiiii.',
    '..ggg..',
    '..gg...',
    '..ggg..',
    '..t.t..',
  ],
];
export const CHAT = [
  [
    '........k.k.',
    '........kkkk',
    'k.......kokk',
    'k.......kkkk',
    'kkkkkkkkkkk.',
    '.kkkkkkkkk..',
    '.k..k..k.k..',
    'k..k...k..k.',
  ],
  [
    '........k.k.',
    'k.......kkkk',
    'k.......kokk',
    '.k......kkkk',
    '.kkkkkkkkkk.',
    '.kkkkkkkkk..',
    '..kk....kk..',
    '..k.k..k.k..',
  ],
];
const MINET = [
  '..k..........k..',
  '..kk........kk..',
  '..kpk......kpk..',
  '..kkkkkkkkkkkk..',
  '.kkkkkkkkkkkkkk.',
  '.kkkkkkkkkkkkkk.',
  '.kkyykkkkkkyykk.',
  '.kkyokkkkkkyokk.',
  '.kkkkkknnkkkkkk.',
  '.kkkkkokkokkkkk.',
  '..kkkkkookkkkk..',
  '...kkkkkkkkkk...',
  '....kkkkkkkk....',
  '..iiiiiiiiiiii..',
  '.iiiiiiiiiiiiii.',
  '.iiiiiiiiiiiiii.',
];
export const FRIMOUSSE = ['k.......k', 'kk.....kk', 'kkkkkkkkk', 'kykkkkkyk', 'kkkknkkkk', '.kkkkkkk.', '..kkkkk..'];
const BONNET = ['.......ii.......', '.....mmmmmm.....', '....mqmqmqmm....', '....mqmqmqmm....', '...iiiiiiiiii...'];
export const PELAGE = {
  k: I,
  p: [226, 140, 168],
  n: [226, 140, 168],
  y: EAU,
  o: [40, 24, 60],
  m: MAUVE,
  q: fois(MAUVE, 0.8),
  i: [206, 184, 200],
};
export const HABITS = {
  h: [58, 32, 74],
  f: [238, 206, 200],
  c: MAUVE,
  a: [238, 206, 200],
  j: [70, 74, 150],
  b: I,
  m: GRIS,
  i: I,
  k: I,
  o: [40, 24, 60],
  t: EAU,
  e: I,
  g: GRIS,
};
const COQUE = { ...HABITS, c: EAU };

/** La mer, le soir. lune : [x, y, rayon] ; coin : la colonne où la vue commence (elle se déplace sans que le monde bouge). */
export function mer(g, t, { lune = [g.L * 0.64, 12, 5], jour = 0, horizon = 12, coin = 0, bateau = null } = {}) {
  const lx = Math.round(lune[0]),
    ly = Math.round(lune[1]),
    lr = lune[2];
  g.tout((X, y) => {
    const x = X - coin;
    if (y < horizon)
      return Math.hypot(x + 0.5 - lx, y + 0.5 - ly) < lr
        ? LUNE
        : jour < 0.4 && alea(x, y, 5) > 0.975 && y < 8
          ? fois(I, 0.55 + 0.35 * Math.sin(t * 2 + x))
          : ciel(y / horizon, jour);
    const v = (y - horizon) / (R - horizon),
      c = fois(ciel(1 - v * 0.8, jour), 0.36 + 0.2 * jour);
    if (Math.abs(x + 0.5 - lx) < lr * 0.95 * (1 - v * 0.4) && Math.sin(y * 2.1 + x * 0.9 + t * 2.6) > -0.1)
      return plus(c, 92 * (1 - v * 0.6));
    return Math.sin(x * 0.45 + y * 2.3 + t * 1.6) > 0.94 ? plus(c, 34) : c;
  });
  if (bateau !== null)
    g.dessin(BATEAU, Math.round(bateau + coin), horizon - 6 + (Math.sin(t * 2.2) > 0.3 ? 1 : 0), COQUE);
}
/** Une promenade : le ciel, des collines, un chemin qui passe sous les pieds. */
export function chemin(g, t, x0, l, { marche = 1 } = {}) {
  const pas = t * 7 * marche;
  g.dans(x0, 0, l, R, () => {
    g.tout((X, y) => {
      const x = X - x0,
        loin = 9 + 2.2 * Math.sin((x + pas * 0.12) * 0.21) + 1.1 * Math.sin((x + pas * 0.12) * 0.47 + 2),
        pres = 13 + 1.6 * Math.sin((x + pas * 0.4) * 0.26 + 4);
      if (y >= 17)
        return y === 17 ? [92, 66, 128] : Math.floor(x + pas) % 9 < 2 && y === 18 ? [92, 66, 128] : [30, 26, 66];
      if (y > pres) return [34, 30, 78];
      if (y > loin) return [58, 44, 116];
      return Math.hypot(x - Math.floor(l * 0.76), y - 5) < 2.9 ? LUNE : ciel(y / 14);
    });
  });
}
export const allure = t => Math.floor(t * 4.5) % 2;
export const marcheur = (g, poses, t, x, couleurs = HABITS) => g.dessin(poses[allure(t)], x, 4 + allure(t), couleurs);

/** Le petit chat dans son cadre : 16 carrés de large, posé en bas ; bonnet : ce qu'une retouche lui ajoute. */
export const minet = (g, x, y, l, h, { bonnet = 0, jour = 0 } = {}) =>
  g.dans(x, y, l, h, () => {
    g.tout((X, Y) => ciel(0.12 + ((Y - y) / h) * 0.7, jour));
    const a = x + Math.floor((l - 16) / 2),
      b = y + h - 16;
    g.dessin(MINET, a, b + 1, PELAGE);
    if (bonnet) g.dessin(BONNET, a, b, PELAGE);
  });
