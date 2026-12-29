/**
 * La caméra : d'où l'on regarde la ville, et comment on y va. Des nombres seulement.
 *
 * `voulu` est ce que l'on demande (un tour, une pente, une distance, un point) ; `but`, la caméra qui le donne dans cette fenêtre ; `oeil`,
 * celle qui y va, un peu à chaque image.
 */
const RAD = Math.PI / 180,
  /** L'angle de vue : large sur une partie, plus serré sur la ville entière. */
  FOCALES = [1.25, 0.92],
  /** Sous cette pente on passerait sous le sol ; au-dessus, tout droit d'en haut, elle tournerait sur elle-même. */
  PENTES = [4, 86],
  /** Une différence plus petite ne se voit pas : on y est. */
  POSE = 2e-4;

export const borner = (v, a, b) => Math.min(b, Math.max(a, v));
const melanger = (a, b, part) => a + (b - a) * part;

/** Les trois axes d'un regard : la droite de l'écran, son haut, et ce qui vient vers nous. */
function axesDe({ tour, pente }) {
  const [st, ct, sp, cp] = [Math.sin(tour * RAD), Math.cos(tour * RAD), Math.sin(pente * RAD), Math.cos(pente * RAD)];
  return { droite: [ct, 0, -st], dessus: [-st * sp, cp, -ct * sp], vers: [st * cp, sp, ct * cp] };
}
const fois = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

export class Camera {
  oeil = { tour: -88, pente: 7, x: 0, y: 0, z: 0, cx: 0, cy: 0, dist: 90, focale: 1.3 };
  but = { ...this.oeil };
  /** `x` à null : la ville entière. `pres` : combien de fois plus près que d'où on la voit entière. */
  voulu = { tour: -57, pente: 24, pres: 1, x: null, y: 0, z: 0 };
  /** Vif sous la main, lent en voyage. */
  vif = 2.4;
  axes = axesDe(this.oeil);
  /** La focale, en pixels de la page. */
  focale = 1;
  /** Elle a déjà montré quelque chose : la première image, elle, se pose d'un coup. */
  partie = false;

  /** `ville` : `{ couches, fond, originale }`. `cadre()` : le rectangle libre, en pixels : `{ x, y, large, haut }`. */
  constructor(ville, cadre) {
    Object.assign(this, { ville, cadre });
  }

  /** Où ce point tombe à l'écran, et sa distance. */
  projeter([x, y, z], oeil = this.oeil, axes = this.axes, focale = this.focale) {
    const r = [x - oeil.x, y - oeil.y, z - oeil.z],
      distance = oeil.dist - fois(r, axes.vers);
    return [oeil.cx + (focale * fois(r, axes.droite)) / distance, oeil.cy - (focale * fois(r, axes.dessus)) / distance, distance];
  }

  /** Ce que l'on voit à ce point de l'écran : d'où part le regard, et vers où. */
  regardEn(px, py) {
    const { oeil, axes, focale } = this,
      [u, v] = [(px - oeil.cx) / focale, (oeil.cy - py) / focale];
    return {
      de: [oeil.x, oeil.y, oeil.z].map((c, i) => c + axes.vers[i] * oeil.dist),
      vers: [0, 1, 2].map(i => axes.droite[i] * u + axes.dessus[i] * v - axes.vers[i]),
    };
  }
  /** Le point du sol que l'on montre ; null quand on montre le ciel. */
  auSol(px, py) {
    const { de, vers } = this.regardEn(px, py);
    if (vers[1] > -0.02) return null;
    const loin = -de[1] / vers[1];
    return [de[0] + vers[0] * loin, de[2] + vers[2] * loin];
  }

  /** Le recul et le centre pour que la ville entière tienne dans le cadre, d'où que l'on regarde. */
  tenir(voulu, angle, haut) {
    const { couches, fond, originale } = this.ville,
      cadre = this.cadre(),
      axes = axesDe(voulu),
      focale = haut * angle,
      coins = [-0.6, couches + 0.6].flatMap(x => [0, originale].flatMap(y => [0, fond].map(z => [x, y, z]))),
      oeil = { x: couches / 2, y: 0, z: fond / 2, cx: 0, cy: 0, dist: couches * 2.2 };
    let bords;
    for (let essai = 0; essai < 24; essai++) {
      const vus = coins.map(coin => this.projeter(coin, oeil, axes, focale)),
        [xs, ys] = [vus.map(vu => vu[0]), vus.map(vu => vu[1])];
      bords = { gauche: Math.min(...xs), droite: Math.max(...xs), dessus: Math.min(...ys), dessous: Math.max(...ys) };
      const trop = vus.some(vu => vu[2] < couches * 0.12)
        ? 1.5
        : Math.max((bords.droite - bords.gauche) / cadre.large, (bords.dessous - bords.dessus) / cadre.haut);
      if (Math.abs(trop - 1) < 0.002) break;
      oeil.dist *= trop ** 0.6;
    }
    const [mx, my] = [cadre.x + cadre.large / 2, cadre.y + cadre.haut / 2];
    return { ...oeil, cx: mx - (bords.gauche + bords.droite) / 2, cy: my - (bords.dessus + bords.dessous) / 2, mx, my: cadre.y + cadre.haut * 0.54 };
  }

  /** Regarder ainsi. Sans `x`, la ville entière ; avec, on va là. */
  regarder(neuf, vif = 3.2) {
    Object.assign(this.voulu, neuf);
    this.voulu.pente = borner(this.voulu.pente, ...PENTES);
    this.vif = vif;
  }
  /** Arriver de loin, au ras du sol, pendant que la ville se dresse. */
  arriver(large, haut) {
    const { couches: n, fond } = this.ville;
    Object.assign(this.oeil, { tour: -89, pente: 5, dist: n * 4.5, x: -n * 0.4, y: n * 0.05, z: fond / 2, cx: large / 2, cy: haut * 0.55, focale: 1 });
    this.partie = true;
  }

  viser(haut) {
    const v = this.voulu,
      part = v.x === null ? 0 : borner((v.pres - 1) / 1.5, 0, 1),
      angle = melanger(...FOCALES, part),
      entiere = this.tenir(v, angle, haut),
      vers = (a, b) => melanger(a, b, part);
    Object.assign(this.but, {
      tour: v.tour,
      pente: v.pente,
      dist: entiere.dist / v.pres,
      focale: angle,
      x: vers(entiere.x, v.x ?? entiere.x),
      y: vers(0, v.y),
      z: vers(entiere.z, v.z),
      cx: vers(entiere.cx, entiere.mx),
      cy: vers(entiere.cy, entiere.my),
    });
  }
  /** Un pas vers ce qui est voulu ; vrai tant qu'elle n'y est pas. `saut` : y être tout de suite. */
  avancer(secondes, haut, saut) {
    this.viser(haut);
    const part = saut || !this.partie ? 1 : 1 - Math.exp(-secondes * this.vif);
    let bouge = false;
    for (const cle in this.but) {
      const reste = this.but[cle] - this.oeil[cle];
      if (part < 1 && Math.abs(reste) > POSE * Math.max(1, Math.abs(this.but[cle]))) {
        this.oeil[cle] += reste * part;
        bouge = true;
      } else this.oeil[cle] = this.but[cle];
    }
    this.partie = true;
    this.axes = axesDe(this.oeil);
    this.focale = haut * this.oeil.focale;
    return bouge;
  }

  // ------------------------------------------------------------------------------------------------ les gestes de la main
  /** Tourner autour, de tant de pixels. */
  tourner(dx, dy) {
    this.regarder({ tour: this.voulu.tour - dx * 0.26, pente: this.voulu.pente + dy * 0.24 }, 12);
  }
  /** Glisser le long du sol, qui reste sous la main. */
  glisser(dx, dy) {
    const { voulu, axes } = this,
      pixel = this.oeil.dist / this.focale,
      pas = pixel / Math.max(0.3, Math.sin(voulu.pente * RAD)),
      tour = voulu.tour * RAD;
    this.aller([-dx * pixel * axes.droite[0] - dy * pas * Math.sin(tour), -dx * pixel * axes.droite[2] - dy * pas * Math.cos(tour)], { pres: Math.max(voulu.pres, 1.02), y: voulu.y }, 14);
  }
  /** Marcher : `devant` et `cote`, de -1 à 1, pendant `secondes`. */
  marcher(devant, cote, secondes) {
    const { voulu, axes, ville } = this,
      long = Math.hypot(axes.vers[0], axes.vers[2]) || 1,
      pas = secondes * ville.couches * 0.42;
    this.aller(
      [0, 2].map(i => pas * ((-axes.vers[i] / long) * devant + axes.droite[i] * cote)),
      { pres: Math.max(voulu.pres, 2.6), y: voulu.x === null ? ville.originale / 4 : voulu.y },
      5,
    );
  }
  /** De là où l'on est, tant de plus en x et en z, sans quitter la ville. */
  aller([dx, dz], neuf, vif) {
    const { voulu, ville } = this,
      [x, z] = voulu.x === null ? [ville.couches / 2, ville.fond / 2] : [voulu.x, voulu.z];
    this.regarder({ ...neuf, x: borner(x + dx, -2, ville.couches + 2), z: borner(z + dz, -2, ville.fond + 2) }, vif);
  }
  /** Avancer vers le point montré ; en arrière, on finit par revoir la ville entière. */
  approcherDe(px, py, cran) {
    const { voulu: v, ville } = this,
      pres = borner(v.pres * Math.exp(-cran * 0.0011), 1, ville.couches / 2.2);
    if (pres <= 1.001) return this.regarder({ pres: 1, x: null }, 6);
    const montre = this.auSol(px, py),
      part = cran < 0 ? 0.28 : 0,
      [x, z] = v.x === null ? [ville.couches / 2, ville.fond / 2] : [v.x, v.z];
    this.regarder(
      {
        pres,
        x: montre ? borner(melanger(x, montre[0], part), 0, ville.couches) : x,
        z: montre ? borner(melanger(z, montre[1], part), 0, ville.fond) : z,
        y: v.y * 0.9 + ville.originale / 64,
      },
      6,
    );
  }
}
