/**
 * Une création qui se fait, la même partout : des carrés prennent sa place et deviennent des fenêtres sur l'image qui vient
 * (carres.mjs, attente.mjs) ; où elle en est, dans un petit carré noir : en bas au centre, dans le coin en petit. Jamais le nom
 * du modèle.
 *
 *   const suite = avancee(cadre, { image, sorte, graine });   // `cadre` : l'élément positionné ; `image` : son <img>, dessous
 *   suite.dire({ mot: 'Chargement' });            // tant qu'elle ne compte pas encore
 *   suite.dire({ fraction: 0.43, apercu });       // `apercu` : l'adresse de l'image qu'elle a jusque-là
 *   await suite.finir(adresse);                   // la grille s'efface sur l'image finie ; sans elle, tout s'efface sur place
 *   suite.arreter();                              // ratée ou arrêtée : tout s'efface sur place
 */
import { noeud } from '../composants/noeud.mjs';
import { animer, vif } from './vif.mjs';

/** Au plus, en millisecondes : la lecture de l'image finie ; la fin à l'écran (une toile hors de l'écran n'est pas dessinée). */
const LECTURE = 1500,
  FIN = 2000;
/** Le temps que le pourcentage met à s'effacer (signe.css). */
const EFFACE = 450;
/** Ces sortes n'ont pas d'aperçu : leurs carrés restent ivoire. */
const SANS_APERCU = ['audio', 'object'];

/**
 * Le nombre d'une création, le même partout où elle se montre (le fil, le Studio, sa prise en grand) : celui du plan qu'elle
 * remplit, sinon celui de sa demande et de son rang dans sa série.
 */
export function graineDe({ plan, call, requestId, series } = {}) {
  let h = 2166136261;
  for (const lettre of String(plan || `${call?.id ?? requestId ?? ''}#${series?.index ?? 1}`)) h = Math.imul(h ^ lettre.charCodeAt(0), 16777619);
  return 1 + ((h >>> 0) % 1023);
}

/** L'image de cette adresse, prête à se peindre ; null quand elle ne se lit pas (ou, `delai` donné, pas à temps). */
async function lire(adresse, delai) {
  if (!adresse || typeof Image !== 'function') return null;
  const image = new Image();
  image.src = adresse;
  const lue = image.decode().then(
    () => image,
    () => null,
  );
  return delai ? Promise.race([lue, new Promise(suite => setTimeout(suite, delai, null))]) : lue;
}

/** `sorte` : 'image', 'video', 'audio' ou 'object' ; `graine` : graineDe ; `petit` : dans une vignette ou un plan de film. */
export function avancee(cadre, { image = null, sorte = 'image', graine, petit = false, mot = 'Chargement' } = {}) {
  const calme = matchMedia('(prefers-reduced-motion: reduce)'),
    compteur = noeud('span', {
      classe: 'pourcentage',
      role: 'progressbar',
      'aria-label': 'Avancée de la création',
      'aria-valuemin': '0',
      'aria-valuemax': '100',
    }),
    // (La toile dit si sa place est petite : sa mesure, au premier dessin.)
    toile = vif('attente', { graine, ajuster: etroite => ranger(petit || etroite) });
  let but = 0,
    compte = false,
    reduit = petit,
    finie = false,
    partie = false,
    demande = '',
    demandes = 0,
    lus = 0,
    suite = null;
  cadre.append(toile, compteur);
  /** Ce qui se joue se voit : ni fenêtre cachée, ni vue fermée, ni « moins d'animations ». */
  const seVoit = () => !calme.matches && !document.hidden && toile.isConnected && toile.checkVisibility?.() !== false;
  // L'<img> reste dessous, sans se voir : la toile la montre elle-même, ou pas encore.
  if (image) image.style.visibility = 'hidden';
  ranger(petit);
  ecrire(mot);
  if (sorte === 'video') void lire(image?.getAttribute('src')).then(depart => depart && !finie && animer(toile, 'depart', { image: depart }));

  /** En petit : pas de mot, seulement le pourcentage. */
  function ranger(etroite) {
    reduit = etroite;
    compteur.classList.toggle('petit', reduit);
    compteur.classList.toggle('muet', reduit && !compte);
  }
  function ecrire(texte) {
    compteur.textContent = texte;
    compteur.setAttribute('aria-valuetext', texte);
    if (compte) compteur.setAttribute('aria-valuenow', String(Math.round(but * 100)));
    ranger(reduit);
  }
  /** Un aperçu : lu, puis fondu dans le précédent ; arrivé après un plus neuf, ou après la fin, il ne revient pas. */
  function montrer(adresse) {
    if (adresse === demande || SANS_APERCU.includes(sorte)) return;
    demande = adresse;
    const rang = ++demandes;
    toile.setAttribute('data-apercu', adresse);
    void lire(adresse).then(lue => {
      if (!lue || finie || rang < lus) return;
      lus = rang;
      animer(toile, 'apercu', { image: lue });
    });
  }
  function partir() {
    partie = finie = true;
    toile.remove();
  }

  return {
    /** `fraction` de 0 à 1 ; sans elle, `mot` dit pourquoi. Un nouvel essai peut la faire reculer. */
    dire({ fraction = null, mot = '', apercu = '', graine } = {}) {
      if (finie) return;
      if (apercu) montrer(apercu);
      compte = Number.isFinite(fraction);
      if (compte) but = Math.min(1, Math.max(0, fraction));
      // Le chiffre saute ; les carrés le rejoignent en douceur.
      if (compte) ecrire(`${Math.round(but * 100)}\u00a0%`);
      else if (mot) ecrire(mot);
      animer(toile, 'avance', { fraction: compte ? but : null, graine });
    },
    /** Faite : `adresse`, son image ('' pour un son). Rend la main quand la toile n'est plus là. */
    async finir(adresse = '') {
      if (finie) return;
      finie = true;
      const lue = await lire(adresse, LECTURE);
      if (partie) return;
      if (image) {
        // Dessous avant que la toile s'en aille : rien ne saute.
        if (adresse) {
          image.hidden = false;
          if (image.getAttribute('src') !== adresse) image.src = adresse;
        }
        image.style.visibility = '';
      }
      compte = true;
      but = 1;
      ecrire('100\u00a0%');
      compteur.classList.add('part');
      // (Personne ne la voit : rien à jouer.)
      if (seVoit())
        await new Promise(fin => {
          suite = fin;
          setTimeout(fin, FIN);
          animer(toile, 'finit', { image: lue, fini: fin });
        });
      if (partie) return;
      partir();
      setTimeout(() => compteur.remove(), EFFACE);
    },
    /** Ratée ou arrêtée : plus rien d'elle sur son cadre, ses carrés le temps de s'effacer (rend alors la main à la fin). */
    arreter() {
      if (partie) return;
      const efface = !finie && seVoit();
      partie = finie = true;
      suite?.();
      compteur.remove();
      if (image) {
        image.hidden = true;
        image.removeAttribute('src');
        image.style.visibility = '';
      }
      if (!efface) return toile.remove();
      return new Promise(fin => {
        const otee = () => (toile.remove(), fin());
        setTimeout(otee, FIN);
        animer(toile, 'rate', { fini: otee });
      });
    },
    /** Où elle en est, de 0 à 1. */
    ou: () => but,
  };
}
