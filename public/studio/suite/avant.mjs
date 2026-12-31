/**
 * « Upscale » et « Interpoler », avant de cliquer : ce qui va se passer, avec la vraie prise, à la place du prompt dont ils n'ont pas
 * besoin (avant/cadres.mjs, avant/bande.mjs). Ce qui est à venir est en creux ; dessous, ce que cela donne, en chiffres.
 */
import { mediaOf } from '../valeurs.mjs';
import { bande } from './avant/bande.mjs';
import { cadres } from './avant/cadres.mjs';

export function avant(studio) {
  const { etat, $, node, finishWill } = studio;
  let tenu = null; // le dessin en main : { cle, element, lacher }

  /** La prise, lue pour nous seuls : l'image, ou la vidéo muette. Rien si elle ne se lit pas : le cadre reste, vide. */
  function lire(record, suite) {
    const url = record.outputs?.[0]?.originalUrl;
    if (!url || typeof Image !== 'function') return () => {};
    if (mediaOf(record) === 'image') {
      const image = Object.assign(new Image(), { decoding: 'async', src: url });
      image.decode().then(() => suite(image), () => {});
      return () => (suite = () => {});
    }
    const video = Object.assign(document.createElement('video'), { muted: true, preload: 'auto', src: url });
    video.addEventListener('loadeddata', () => suite(video), { once: true });
    return () => {
      suite = () => {};
      video.removeAttribute('src');
      video.load();
    };
  }
  /** Les gestes faits sur l'écran, un par nom. Rend de quoi ne plus les écouter. */
  function ecouter(gestes) {
    const vue = $('studio-view');
    if (!vue?.addEventListener) return () => {};
    for (const [nom, geste] of Object.entries(gestes)) vue.addEventListener(nom, geste, true);
    return () => {
      for (const [nom, geste] of Object.entries(gestes)) vue.removeEventListener(nom, geste, true);
    };
  }
  /** L'image où la lecture s'arrête, sur l'écran : `suite(instant)`. */
  function suivreLaLecture(suite) {
    const lecteur = () => etat.shownMedia?.element?.querySelector?.('video'),
      relire = evenement => {
        if (evenement.target === lecteur() && evenement.target.paused) suite(evenement.target.currentTime);
      };
    if (lecteur()) suite(lecteur().currentTime);
    return { pause: relire, seeked: relire };
  }
  /** La loupe suit la souris sur l'image de l'écran. */
  const promener = dessin => ({
    pointermove: evenement => {
      const cadre = evenement.target.closest?.('.studio-frame')?.getBoundingClientRect();
      if (!cadre?.width || evenement.pointerType === 'touch') return;
      dessin.viser((evenement.clientX - cadre.left) / cadre.width, (evenement.clientY - cadre.top) / cadre.height);
    },
  });

  function dessiner(finish, sera) {
    const element = node('div', 'studio-avant'),
      dit = node('p', 'avant-dit', sera.dit);
    dit.hidden = !sera.dit;
    let taire = () => {};
    const dessin = sera.vers
      ? cadres({ node, de: sera.de, vers: sera.vers })
      : sera.cadence && sera.de
        ? bande({ node, facteur: sera.facteur, taille: sera.de, cadence: sera.cadence })
        : null;
    if (!dessin) {
      element.append(dit);
      return { element, lacher() {} };
    }
    dessin.element.setAttribute('aria-hidden', 'true');
    element.append(dessin.element, dit);
    const lacher = lire(finish.record, source => {
      const gestes = {},
        film = mediaOf(finish.record) === 'video';
      if (sera.vers) {
        dessin.montrer(source);
        Object.assign(gestes, promener(dessin));
        if (film) source.addEventListener('seeked', () => dessin.montrer(source));
        if (film) Object.assign(gestes, suivreLaLecture(instant => (source.currentTime = instant)));
      } else Object.assign(gestes, suivreLaLecture(instant => void dessin.montrer(source, instant)));
      taire = ecouter(gestes);
    });
    return { element, lacher: () => (lacher(), taire()) };
  }
  /** Le bloc de la page « Upscale » ou « Interpoler », le même d'un dessin du Studio à l'autre ; null ailleurs. */
  function avantDeFinir(workflow, finish) {
    const sera = finish ? finishWill(workflow, finish) : null,
      cle = sera && [finish.record.id, finish.verb, sera.dit].join('|');
    if (tenu?.cle !== cle) {
      tenu?.lacher();
      tenu = sera ? { cle, ...dessiner(finish, sera) } : null;
    }
    return tenu?.element ?? null;
  }
  return { avantDeFinir };
}
