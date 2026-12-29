/**
 * Les gestes de la souris sur la toile : tirer tourne, tirer du bouton droit (ou avec Maj) glisse, la molette avance vers ce que l'on
 * montre, un clic choisit. Au doigt, tirer tourne aussi.
 *
 * `faire` : `{ survoler(x, y), quitter(), tourner(dx, dy), glisser(dx, dy), avancer(x, y, cran), cliquer(x, y), prise() }`.
 */
/** En deçà, la main a tremblé : c'est un clic. */
const TREMBLE = 4;

export function ecouterLesGestes(toile, faire) {
  /** Une place dans la toile, en pixels de la page, même si la page est agrandie. */
  const place = evenement => {
    const cadre = toile.getBoundingClientRect(),
      taille = cadre.width / toile.offsetWidth || 1;
    return [(evenement.clientX - cadre.left) / taille, (evenement.clientY - cadre.top) / taille];
  };
  let pris = null;
  toile.addEventListener('pointerdown', evenement => {
    const [x, y] = place(evenement);
    pris = { x, y, depart: [x, y], glisse: evenement.button === 2 || evenement.shiftKey, tire: false };
    toile.setPointerCapture(evenement.pointerId);
  });
  toile.addEventListener('pointermove', evenement => {
    const [x, y] = place(evenement);
    if (!pris) return faire.survoler(x, y);
    const [dx, dy] = [x - pris.x, y - pris.y];
    Object.assign(pris, { x, y });
    pris.tire ||= Math.hypot(x - pris.depart[0], y - pris.depart[1]) > TREMBLE;
    if (!pris.tire) return;
    faire.prise();
    if (pris.glisse) faire.glisser(dx, dy);
    else faire.tourner(dx, dy);
  });
  toile.addEventListener('pointerup', () => {
    const fini = pris;
    pris = null;
    if (fini && !fini.tire && !fini.glisse) faire.cliquer(fini.x, fini.y);
  });
  toile.addEventListener('pointercancel', () => (pris = null));
  toile.addEventListener('pointerleave', () => !pris && faire.quitter());
  toile.addEventListener('contextmenu', evenement => evenement.preventDefault());
  toile.addEventListener(
    'wheel',
    evenement => {
      evenement.preventDefault();
      faire.prise();
      // (Une souris qui compte en lignes, ou en pages : les mêmes crans.)
      faire.avancer(...place(evenement), evenement.deltaY * ([1, 40, 700][evenement.deltaMode] ?? 1));
    },
    { passive: false },
  );
}
