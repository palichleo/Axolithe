/**
 * La forme du logo d'Axolithe (31/12/2026) : une tête à droite, trois branchies rondes à gauche. Le seul endroit où la changer : le
 * logo vivant (axo.mjs), l'ouverture du programme (un script : il pose `AXO`), la mascotte et les icônes (rust/outils/icones.mjs) la
 * lisent ici.
 *
 *   AXO.forme(24)     ses pièces, sur 24 unités de côté : { cote, tete, branchies }
 *   AXO.tracer(piece) son contour, en SVG
 *   AXO.TONS          la tête, les branchies ; `AXO.ESSENCE`, les couleurs du fond d'Axolithe, de haut en bas
 */
globalThis.AXO ??= (() => {
  // Chaque taille est calée sur les pixels ; au-delà de 48, la plus grande s'agrandit. Hauteurs des branchies du haut, du milieu, du bas ;
  // l'écart ; à gauche, la branchie du milieu, les deux autres ; la tête ; le coin de la tête, celui des branchies.
  const TAILLES = {
    12: [3, 3, 3, 1, 0, 1, 6, 0, 0],
    16: [4, 5, 4, 1, 0, 2, 8, 0, 0.6],
    18: [5, 6, 5, 1, 0, 2, 9, 0, 0.8],
    20: [5, 7, 5, 1, 0, 3, 10, 0, 0.9],
    24: [6, 9, 6, 1, 0, 3, 12, 0.7, 1.2],
    32: [8, 11, 8, 2, 0, 4, 16, 1, 1.7],
    36: [10, 11, 10, 2, 0, 5, 18, 1.1, 1.9],
    40: [11, 13, 11, 2, 0, 5, 20, 1.2, 2.1],
    48: [13, 17, 13, 2, 0, 7, 24, 1.5, 2.5],
    96: [23.2, 30, 23.2, 4.8, 2.6, 15.6, 50.4, 3, 5],
    120: [29, 38, 29, 6, 3, 20, 63, 4, 6],
  };
  const TONS = { tete: '#eee8de', branchie: '#b9b3a8' },
    ESSENCE = ['#2fcbb0', '#36a9ee', '#5268f6', '#8a55f5', '#c44fdd'];
  /** Les tailles calées sur les pixels. */
  const CALES = Object.keys(TAILLES).map(Number).filter(px => px <= 48);

  function forme(cote) {
    const juste = cote in TAILLES,
      base = juste ? cote : 96,
      [haut, milieu, bas, ecart, xMilieu, xBord, xTete, coin, coinBranchie] = TAILLES[base].map(v => (v * cote) / base),
      total = haut + milieu + bas + 2 * ecart,
      y = cote <= 48 && juste ? Math.floor((cote - total) / 2) : (cote - total) / 2,
      branchie = (x, y, h) => ({ x, y, l: xTete - ecart - x, h, coin: coinBranchie });
    return {
      cote,
      tete: { x: xTete, y, l: total / 2, h: total, coin, tete: true },
      branchies: [branchie(xBord, y, haut), branchie(xMilieu, y + haut + ecart, milieu), branchie(xBord, y + haut + milieu + 2 * ecart, bas)],
    };
  }

  const net = v => String(Math.round(v * 1e4) / 1e4);
  /** La tête : un demi-disque, ses deux coins gauches adoucis. Une branchie : ronde à gauche, deux coins adoucis à droite. */
  function tracer({ x, y, l, h, coin: c, tete }) {
    const dit = (geste, ...nombres) => geste + nombres.map(net).join(' ');
    if (tete) {
      const q = l - Math.sqrt(l * l - c * c); // ce que l'arc est déjà descendu à `c` du bord
      return [dit('M', x + c, y + q), dit('A', l, l, 0, 0, 1, x + c, y + h - q), dit('Q', x, y + h, x, y + h - c), dit('V', y + c), dit('Q', x, y, x + c, y + q), 'z'].join('');
    }
    const r = h / 2,
      droite = x + l;
    return [
      dit('M', x + r, y), dit('H', droite - c), dit('Q', droite, y, droite, y + c), dit('V', y + h - c),
      dit('Q', droite, y + h, droite - c, y + h), dit('H', x + r), dit('A', r, r, 0, 0, 1, x + r, y), 'z',
    ].join('');
  }
  return { forme, tracer, CALES, TONS, ESSENCE };
})();
