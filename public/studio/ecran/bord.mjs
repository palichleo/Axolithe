/**
 * Le format et la taille de ce qui sera créé, sur le bord bas du cadre, au milieu (scene.css, `.studio-next`) : le cadre change
 * quand on les règle. Le même bouton va sur l'écran montré, celui du Studio ou celui de la bobine ; sur une prise, il dit « À créer ».
 */
export function bordDuCadre(studio) {
  const { etat, node, $, aiTarget, shapePicker, shapeModel } = studio;
  const porte = node('div', 'studio-next');
  porte.append(shapePicker.element);
  let scene = null, // l'écran du Studio, au dernier dessin
    prise = false; // une prise y est montrée

  /** À chaque dessin du Studio. `rien` : pas de taille à régler ici (un son, un objet, « Upscale », une prise vue d'ailleurs). */
  function tailleAuBord(workflow, { box, record }, rien) {
    const modele = rien ? null : shapeModel(workflow);
    [scene, prise] = [modele ? box : null, Boolean(record)];
    if (!modele) {
      shapePicker.close();
      return void porte.remove();
    }
    shapePicker.update(modele);
    aiTarget(shapePicker.face, 'ratio');
    etat.aimed.push([shapePicker.face, 'size']);
    poserAuBord();
  }
  /** Sur l'écran montré : la bobine y vient et s'en va sans que le Studio se redessine. */
  function poserAuBord() {
    if (!scene) return;
    const bobine = etat.screenOn === 'reel' ? $('bobine-view')?.querySelector?.('.montage-stage') : null,
      ici = bobine ?? scene;
    if (porte.parentElement !== ici) ici.append(porte);
    shapePicker.face.dataset.mot = (bobine || prise) && !etat.bound ? 'À créer' : '';
  }
  /** Son panneau ouvert, il ne suit plus le bord : rien ne bouge sous la main. Fermé, il le rejoint. */
  function tenirAuBord() {
    const hauteur = shapePicker.open ? porte.style.top || globalThis.getComputedStyle?.(porte)?.top || '' : '';
    if (porte.style.top !== hauteur) porte.style.top = hauteur;
  }
  return { tailleAuBord, poserAuBord, tenirAuBord };
}
