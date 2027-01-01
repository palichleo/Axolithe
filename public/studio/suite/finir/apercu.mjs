/**
 * Ce qu'« Upscale » ou « Interpoler » donnera, dans un coin de la prise, tant que la souris ou le clavier est sur le bouton : la prise
 * telle qu'on la voit, une flèche, la même plus grande ; ou ses images, et celles qui viennent se glisser entre elles. Ce qui sera
 * fait est cerné d'ivoire, comme la nouvelle prise de « Changer d'angle » (finir.css).
 */
import { icone, noeud } from '../../../composants/noeud.mjs';
import { sizeLabel } from '../../../formats.mjs';
import { cases, instants } from './bande.mjs';

/** Une prise moins large que cela, en points de l'écran : l'aperçu se resserre (finir.css). */
const ETROITE = 250;

/** Une vidéo lue ou avancée : elle a une image à elle ; avant, c'est son affiche qui se voit. */
const avancee = media => media.currentTime > 0 || media.played?.length > 0;
/** Ce qui montre la prise à l'écran : sa vidéo, son image ou son affiche ; null quand rien ne la montre. */
function montree(hote) {
  const vues = [...(hote.closest('.studio-stage') ?? hote).querySelectorAll('video, img')].filter(un => un.getClientRects().length);
  return vues.find(avancee) ?? vues.find(un => un.naturalWidth) ?? vues[0] ?? null;
}
/** La même, prête à dessiner. */
async function prete(source) {
  if (!source.poster || avancee(source)) return source;
  const affiche = noeud('img', { src: source.poster });
  await affiche.decode();
  return affiche;
}

/** `source` sur `toile`, aux points d'un écran où elle fait `largeur`. */
function peindre(toile, source, largeur = toile.clientWidth) {
  const large = source.videoWidth || source.naturalWidth,
    haut = source.videoHeight || source.naturalHeight;
  if (!large || !haut) return;
  toile.width = Math.min(large, Math.ceil(largeur * (globalThis.devicePixelRatio || 1)));
  toile.height = Math.round((toile.width * haut) / large);
  const dessin = toile.getContext('2d');
  dessin.imageSmoothingQuality = 'high';
  dessin.drawImage(source, 0, 0, toile.width, toile.height);
}
/**
 * Où la prise se voit dans `hote`, sans les bandes autour d'elle. Ouverte en grand, la carte d'une prise est rapprochée ou éloignée :
 * l'aperçu est remis à l'échelle de l'écran, pour que ses mots s'y lisent à leur taille.
 */
function place(source, hote, rapport) {
  const cadre = source.getBoundingClientRect(),
    ici = hote.getBoundingClientRect(),
    echelle = hote.offsetWidth / ici.width,
    large = Math.min(cadre.width, cadre.height * rapport),
    haut = large / rapport;
  return {
    left: (cadre.left - ici.left + (cadre.width - large) / 2) * echelle + 'px',
    top: (cadre.top - ici.top + (cadre.height - haut) / 2) * echelle + 'px',
    width: large + 'px',
    height: haut + 'px',
    scale: echelle,
  };
}
const vignette = neuve => noeud('canvas', { classe: neuve ? 'est-a-venir' : '' });

function plusGrande({ de, vers, facteur }) {
  const figure = (taille, neuve) => noeud('figure', {}, vignette(neuve), taille && noeud('figcaption', { texte: sizeLabel(taille) })),
    element = noeud('div', { classe: 'finir-tailles' }, figure(de, false), icone('vers'), figure(vers, true));
  element.style.setProperty('--facteur', String(vers && de ? vers.width / de.width : facteur));
  if (!vers) element.append(noeud('p', { texte: `${facteur} fois plus grande` }));
  async function remplir(source) {
    const image = await prete(source).catch(() => null);
    if (image) for (const toile of element.querySelectorAll('canvas')) peindre(toile, image);
  }
  return { element, remplir };
}

function plusDImages({ cadence, facteur }, adresse) {
  const bande = noeud('div', { classe: 'finir-images' }, ...cases(facteur).map(vraie => vignette(!vraie))),
    dit = cadence
      ? noeud('p', {}, String(Math.round(cadence)), icone('vers', 'petite'), `${Math.round(cadence * facteur)} images par seconde`)
      : noeud('p', { texte: `${facteur} fois plus d’images` }),
    element = noeud('div', {}, bande, dit);
  /** La vidéo, lue pour nous seuls : promenée d'une image à l'autre, celle de l'écran ne bouge pas. */
  async function remplir(source) {
    const video = Object.assign(noeud('video', { src: adresse }), { muted: true, preload: 'auto' }),
      vient = quoi => new Promise((suite, non) => (video.addEventListener(quoi, suite, { once: true }), video.addEventListener('error', non, { once: true })));
    try {
      await vient('loadeddata');
      const toiles = [...bande.children];
      for (const [rang, instant] of instants(source.currentTime ?? 0, toiles.length, video.duration).entries()) {
        const la = vient('seeked');
        video.currentTime = instant;
        await la;
        if (!element.isConnected) break;
        // (Les nouvelles s'ouvrent encore : la largeur est celle d'une image déjà là.)
        peindre(toiles[rang], video, bande.firstElementChild.clientWidth);
      }
    } catch {
      // Elle ne se lit pas : ses cases restent vides, les nombres disent le reste.
    }
    video.removeAttribute('src');
    video.load();
  }
  return { element, remplir };
}

/**
 * Pose l'aperçu sur `hote` (le cadre de la prise, ou ce qui le couvre) ; rend de quoi l'enlever. `sera` : `{ de, vers, facteur, cadence,
 * adresse }` (finir.mjs).
 */
export function poserLApercu(hote, sera) {
  const source = montree(hote);
  if (!source) return () => {};
  const taille = sera.de ?? { width: source.videoWidth || source.naturalWidth || 16, height: source.videoHeight || source.naturalHeight || 9 },
    rapport = taille.width / taille.height,
    { element, remplir } = sera.adresse ? plusDImages(sera, sera.adresse) : plusGrande(sera),
    carte = noeud('div', { classe: 'finir-carte' }, element),
    couvre = noeud('div', { classe: 'finir-apercu', 'aria-hidden': 'true' }, carte);
  couvre.style.setProperty('--rapport', String(rapport));
  Object.assign(couvre.style, place(source, hote, rapport));
  hote.classList.toggle('est-etroite', Number.parseFloat(couvre.style.width) < ETROITE);
  hote.append(couvre);
  void remplir(source);
  // (Ce qui sera fait arrive après ce qui est là : une image plus tard, pour que le passage se voie.)
  requestAnimationFrame(() => requestAnimationFrame(() => carte.classList.add('est-la')));
  return () => {
    couvre.remove();
    hote.classList.remove('est-etroite');
  };
}
