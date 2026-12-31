/*
 * Les notes posées sur la maquette : la page d'Axolithe les tient et les dessine, ce cadre ne fait que dire où sont les éléments.
 * Une pièce de `sonde.js`, dans le cadre retouché et dans celui d'une version annotée. Tout passe par le port (port.js).
 *   reçoit { quoi: 'suivre', liste: [{ id, place, texte }] }, { quoi: 'ou' }
 *   envoie { quoi: 'endroits', liste: [{ id, rect }] }, { quoi: 'ici', endroit: { place, balise, texte, x, y } | null, rect }
 */
({ port }) => {
  /** Une image, un dessin : le point cliqué compte, dit en part de sa taille. */
  const DESSINS = 'img, svg, canvas, video, picture';
  let suivis = [],
    prevu = 0;
  const serre = texte => String(texte ?? '').replace(/\s+/g, ' ').trim().slice(0, 200);
  const dit = element => serre(element.getAttribute('alt') || element.innerText || element.textContent);
  const rect = element => {
    const { left: x, top: y, width: l, height: h } = element.getBoundingClientRect();
    return { x, y, l, h };
  };
  /** L'élément d'une note : celui de sa place ; fait par un script, le même texte dans celui de sa place. */
  function trouver({ place, texte }) {
    const ou = document.querySelector(`[data-axolithe-place="${place}"]`);
    if (!ou || !texte || dit(ou) === texte) return ou;
    return [...ou.querySelectorAll('*')].find(un => dit(un) === texte) ?? ou;
  }
  function direLesEndroits() {
    prevu = 0;
    port.dire({ quoi: 'endroits', liste: suivis.map(note => ({ id: note.id, rect: rectDe(trouver(note)) })) });
  }
  const rectDe = element => (element?.checkVisibility?.() === false || !element ? null : rect(element));
  const bientot = () => {
    if (suivis.length) prevu ||= requestAnimationFrame(direLesEndroits);
  };
  port.sur('suivre', ({ liste }) => {
    suivis = Array.isArray(liste) ? liste : [];
    direLesEndroits();
  });
  port.sur('ou', () => {
    const element = port.choix.element,
      porteur = element?.closest('[data-axolithe-place]');
    if (!porteur) return port.dire({ quoi: 'ici', endroit: null });
    const dessin = element.closest(DESSINS),
      point = dessin ? { x: port.choix.x, y: port.choix.y } : {};
    port.dire({
      quoi: 'ici',
      endroit: { place: Number(porteur.dataset.axolithePlace), balise: element.localName, texte: dit(element), ...point },
      rect: rect(element),
    });
  });
  for (const type of ['scroll', 'resize', 'load', 'transitionend', 'animationend']) window.addEventListener(type, bientot, { capture: true, passive: true });
  new MutationObserver(bientot).observe(document, { subtree: true, childList: true, attributes: true, characterData: true });
}
