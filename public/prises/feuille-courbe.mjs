/**
 * Une courbe d'une feuille de calcul : ses points viennent du serveur, chacun avec ses deux valeurs déjà écrites. Au repos, son point
 * le plus fort ; sous la souris, celui qu'elle montre.
 */
const SVG = 'http://www.w3.org/2000/svg',
  HAUTEUR = 138,
  HAUT = 24,
  BAS = 110,
  MARGE = 6;

function dessin(nom, traits, texte = '') {
  const element = document.createElementNS(SVG, nom);
  for (const [cle, valeur] of Object.entries(traits)) element.setAttribute(cle, valeur);
  if (texte) element.textContent = texte;
  return element;
}

/** `points` : `[x de 0 à 1, y, son x dit, son y dit]`, ou rien là où la courbe n'existe pas. Rend `{ element, dire(courbe) }`. */
export function courbe() {
  const svg = dessin('svg', { class: 'feuille-courbe', role: 'img' });
  let ici = null,
    large = 0;

  function dessiner() {
    if (!ici || !large) return;
    const { points, bas, haut, repere } = ici,
      // Le zéro est toujours là : une aire se lit depuis lui.
      [min, max] = [Math.min(0, bas), Math.max(0, haut)],
      x = part => MARGE + part * (large - 2 * MARGE),
      y = valeur => BAS - ((valeur - min) / (max - min || 1)) * (BAS - HAUT),
      sol = y(0);
    let ligne = '',
      debut = null,
      fond = '';
    points.forEach((point, rang) => {
      if (!point) return void (debut = null);
      const la = `${x(point[0]).toFixed(1)} ${y(point[1]).toFixed(1)}`;
      if (debut === null) {
        debut = x(point[0]).toFixed(1);
        ligne += `M${la}`;
        fond += `M${debut} ${sol.toFixed(1)}L${la}`;
      } else {
        ligne += `L${la}`;
        fond += `L${la}`;
      }
      if (!points[rang + 1]) fond += `L${x(point[0]).toFixed(1)} ${sol.toFixed(1)}Z`;
    });
    svg.setAttribute('viewBox', `0 0 ${large} ${HAUTEUR}`);
    const [premier, dernier] = [points.find(Boolean), points.findLast(Boolean)],
      place = dessin('g', {});
    function poser(rang) {
      const point = points[rang];
      if (!point) return;
      const [px, py] = [x(point[0]), y(point[1])],
        a_gauche = px > large * 0.62,
        au_bord = point === premier || point === dernier;
      place.replaceChildren(
        dessin('path', { d: `M${px} ${py}V${sol}`, class: 'courbe-chute' }),
        dessin('circle', { cx: px, cy: py, r: 4, class: 'courbe-point' }),
        dessin('text', { x: px + (a_gauche ? -10 : 10), y: Math.max(12, py - 9), 'text-anchor': a_gauche ? 'end' : 'start', class: 'courbe-dit' }, point[3]),
        ...(au_bord ? [] : [dessin('text', { x: Math.max(60, Math.min(large - 60, px)), y: HAUTEUR - 6, 'text-anchor': 'middle' }, point[2])]),
      );
      for (const bout of bouts) bout.style.visibility = !au_bord && Math.abs(Number(bout.dataset.x) - px) < 90 ? 'hidden' : '';
    }
    const bouts = [
      dessin('text', { x: MARGE, y: HAUTEUR - 6, 'data-x': MARGE }, premier?.[2] ?? ''),
      dessin('text', { x: large - MARGE, y: HAUTEUR - 6, 'text-anchor': 'end', 'data-x': large - MARGE }, dernier?.[2] ?? ''),
    ];
    svg.replaceChildren(
      dessin('path', { d: fond, class: 'trait-fond' }),
      dessin('path', { d: `M${MARGE} ${sol}H${large - MARGE}`, class: 'trait-sol' }),
      dessin('path', { d: ligne, class: 'trait-ligne' }),
      ...bouts,
      place,
    );
    poser(repere);
    svg.onpointermove = ({ clientX }) => {
      const part = (clientX - svg.getBoundingClientRect().left - MARGE) / (large - 2 * MARGE);
      let proche = repere;
      points.forEach((point, rang) => {
        if (point && Math.abs(point[0] - part) < Math.abs((points[proche]?.[0] ?? 9) - part)) proche = rang;
      });
      poser(proche);
    };
    svg.onpointerleave = () => poser(repere);
  }
  if (globalThis.ResizeObserver)
    new ResizeObserver(([{ contentRect }]) => {
      if (Math.round(contentRect.width) === large) return;
      large = Math.round(contentRect.width);
      dessiner();
    }).observe(svg);

  return {
    element: svg,
    dire(courbe) {
      ici = courbe;
      const fort = courbe.points[courbe.repere];
      svg.setAttribute('aria-label', fort ? `Courbe : ${fort[3]} à ${fort[2]}` : 'Courbe');
      large ||= Math.round(svg.getBoundingClientRect().width);
      dessiner();
    },
  };
}
