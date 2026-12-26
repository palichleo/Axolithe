/**
 * Les formes de ce qui vit, dessinées dans leur petite toile à partir de la matière commune (vif.mjs). Chacune reçoit
 * `m` : c (le contexte), l et h (en pixels), t (le temps), graine (la sienne), px (pixels par point), p (son avancée,
 * de 0 à 1, adoucie), calme (rien ne bouge) et peint(x, y, l, h, sx, sy, sl, sh) : un morceau de la matière, pris dans
 * une nappe de 640 × 400. Une forme de plus s'ajoute à la liste `formes` de vif.mjs.
 */

/** Le trait en cours d'une frise, une barre d'avancée : contenu, sans couleur, seule la lumière y bouge. */
export function filet({ c, l, h, graine, px, peint }) {
  peint(0, 0, l, h, 20, 120 + ((graine * 31) % 90), Math.min(600, Math.max(150, (l / px) * 1.2)), 30);
  const pose = (melange, couleur) => {
    c.globalCompositeOperation = melange;
    c.fillStyle = couleur;
    c.fillRect(0, 0, l, h);
  };
  pose('color', '#eee8de');
  pose('color-dodge', 'rgba(238,232,222,.42)');
  pose('lighten', '#6f6b64');
  c.globalCompositeOperation = 'source-over';
}

/** La voix : des traits qui répondent sur place à ce qu'on dit (`p`), plus hauts au centre. Rien ne défile. */
export function voix({ c, l, h, t, p, px }) {
  const pas = 5 * px,
    n = Math.max(2, Math.floor(l / pas)),
    debut = (l - n * pas) / 2 + pas / 2;
  c.lineCap = 'round';
  c.lineWidth = 1.8 * px;
  for (let i = 0; i < n; i++) {
    const u = (i / (n - 1) - 0.5) * 2,
      centre = Math.exp(-u * u * 2.6),
      battement = 0.5 + 0.5 * Math.sin(i * 1.9 + t * 9.3 + 2 * Math.sin(i * 0.37 + t * 2.1)) * Math.cos(i * 0.61 - t * 5.7),
      force = Math.min(1, p * centre * (0.3 + 1.1 * battement)),
      demi = Math.max(0.6 * px, force * (h / 2 - 2 * px));
    c.strokeStyle = `rgba(238,232,222,${(0.24 + 0.7 * force + 0.12 * centre).toFixed(3)})`;
    c.beginPath();
    c.moveTo(debut + i * pas, h / 2 - demi);
    c.lineTo(debut + i * pas, h / 2 + demi);
    c.stroke();
  }
}

const CIEL = [
    [11, 13, 34],
    [44, 40, 118],
    [112, 58, 150],
    [196, 112, 172],
  ],
  LUNE = [246, 228, 232],
  // Quand chaque nuit s'est mise à bouger.
  levees = new WeakMap();
const cielA = v => {
  const a = Math.min(2.999, Math.max(0, v * 3)),
    i = Math.floor(a);
  return CIEL[i].map((z, j) => z + (CIEL[i + 1][j] - z) * (a - i));
};
/**
 * Une nuit en carrés (Paramètres › Autorisations) : le ciel, la lune sur l'horizon, son reflet. `p` à 1 : les carrés
 * restent, s'effacent, reviennent, en douze secondes, à partir de l'image entière. `p` à 0, ou au calme : l'image entière.
 */
export function lune({ c, l, h, t, p, calme, toile, peint, brouillon }) {
  const X = 44,
    Y = Math.max(8, Math.round((X * h) / l)),
    { toile: carres, d } = brouillon(X, Y),
    horizon = Math.round(Y * 0.62),
    centre = X * 0.64,
    bouge = !calme && p > 0.5;
  if (!bouge) levees.delete(toile);
  else if (!levees.has(toile)) levees.set(toile, t - 6);
  const tour = bouge ? ((t - levees.get(toile)) % 12) / 12 : 0.7,
    venu = tour < 0.5 ? tour / 0.5 : tour < 0.84 ? 1 : 1 - (tour - 0.84) / 0.16,
    reflet = bouge ? t : 0;
  d.clearRect(0, 0, X, Y);
  peint(0, 0, X, Y, 90, 90, 440, (440 * Y) / X, d);
  d.fillStyle = 'rgba(7,7,10,.45)';
  d.fillRect(0, 0, X, Y);
  for (let y = 0; y < Y; y++)
    for (let x = 0; x < X; x++) {
      const vague = 0.5 + 0.5 * Math.sin(x * 0.33 + 1.4 * Math.sin(y * 0.55 + 2)) * Math.cos(y * 0.7 + x * 0.13);
      if ((0.5 * Math.hypot(x - centre, (y - horizon) * 1.5)) / X + 0.42 * vague > venu * 1.12 - 0.06) continue;
      let couleur;
      if (y < horizon) couleur = Math.hypot(x + 0.5 - centre, y + 0.5 - horizon) < Y * 0.36 ? LUNE : cielA(y / horizon);
      else {
        const v = (y - horizon) / (Y - horizon);
        couleur = cielA(1 - v * 0.8).map(z => z * 0.34);
        if (Math.abs(x + 0.5 - centre) < Y * 0.3 * (1 - v * 0.5) && Math.sin(y * 2.1 + x * 0.9 + reflet * 2.6) > -0.1)
          couleur = couleur.map(z => z + 92 * (1 - v * 0.6));
      }
      d.fillStyle = `rgb(${couleur.map(Math.round).join(',')})`;
      d.fillRect(x, y, 1, 1);
    }
  c.imageSmoothingEnabled = false;
  c.drawImage(carres, 0, 0, l, h);
}
