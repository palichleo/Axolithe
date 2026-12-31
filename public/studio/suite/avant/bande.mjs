/**
 * Avant d'interpoler : des images de la vidéo qui se suivent, telles quelles, et la place de celles qui viendront entre elles, vide.
 * La première est celle qu'on voit à l'écran.
 */

/** Ce que porte la bande : vraie image ou place vide. Trois vraies quand il n'en vient qu'une entre deux, sinon deux. */
export const cases = facteur => {
  const vides = Array(Math.max(1, Math.round(facteur) - 1)).fill(false);
  return facteur > 2 ? [true, ...vides, true] : [true, ...vides, true, ...vides, true];
};
/** L'instant de `nombre` images qui se suivent depuis `ici`, au milieu de chacune ; jamais après la fin. */
export function instants(ici, nombre, cadence, duree) {
  const derniere = Math.max(0, Math.floor(duree * cadence) - nombre),
    premiere = Math.min(derniere, Math.max(0, Math.floor(ici * cadence + 0.01)));
  return Array.from({ length: nombre }, (_, rang) => (premiere + rang + 0.5) / cadence);
}

/** `{ element, montrer(video, ici) }` : `video` est à nous seuls, la bande la promène. */
export function bande({ node, facteur, taille, cadence }) {
  const rangs = cases(facteur),
    element = node('div', 'avant-bande' + (taille.width < taille.height ? ' est-debout' : ''));
  element.style.setProperty?.('--rapport', String(taille.width / taille.height));
  element.style.setProperty?.('--cases', String(rangs.length));
  element.append(...rangs.map(vraie => node(vraie ? 'canvas' : 'i', vraie ? 'avant-present' : 'avant-futur')));
  const vraies = [...element.children].filter((_, rang) => rangs[rang]);
  let tour = 0;
  async function montrer(video, ici = 0) {
    const mien = ++tour;
    for (const [rang, instant] of instants(ici, vraies.length, cadence, video.duration).entries()) {
      const la = new Promise(suite => video.addEventListener('seeked', suite, { once: true }));
      video.currentTime = instant;
      await la;
      if (mien !== tour) return;
      const image = vraies[rang];
      image.width = 2 * 148;
      image.height = Math.round((image.width * taille.height) / taille.width);
      image.getContext('2d').drawImage(video, 0, 0, image.width, image.height);
    }
    element.classList.add('est-pret');
  }
  return { element, montrer };
}
