/**
 * Le dessin de la caméra sortie : sa boucle, la vue qui rejoint la main, l'image, la boule et les deux bouts du temps. Au repos, rien ne tourne.
 *
 *   const d = rendu({ page, b, barre, etat, plan, film, calme, lire, montree, but, dire });
 *   d.recevoir(photo);  d.salir();  d.montrer();  d.remesurer();  d.fermer();  d.rendre();
 *
 * `page` : { element, cadre, toile, contour, coin }, `b` la boule, `barre` le temps d'une vidéo ou null, `etat` et `film` : sortie.mjs ; `plan` : lecture.mjs.
 * `lire()` rend ce que la main en fait maintenant : { main, vise, vue, glisse, repos, peut } ; `vue` est la pose montrée, avancée ici.
 * `montree()` : la boule à montrer. `but(heure)` : la pose où elle va, et `encore` tant qu'elle y est menée. `dire()` : ce qui est écrit a pu changer.
 */
import * as geste from './geste.mjs';
import { sentie } from './sentie.mjs';
import { RAD, long, moins } from './vecteurs.mjs';
import { creerDecor } from './vue/decor.mjs';
import { plansDe } from './vue/plans.mjs';
import { sujetDe } from './vue/sujet.mjs';
import { CHAMP, passeSurLeCote, peintre, quitteLaFace } from './vue/vue.mjs';

// La taille d'écran où la boule est en vraie grandeur ; en dessous elle rapetisse avec lui, jamais sous 62 %.
const PLEINE = { l: 720, h: 600, moins: 0.62 };
// La caméra lâchée glisse vers sa place : de moins en moins vite, jamais moins que cela (degrés, puissances de deux, par seconde).
const GLISSE = { delai: 0.1, degres: 9, pres: 0.12 };
// Le mannequin prend la place de la photo, en secondes.
const VENUE = 0.34;
// Au plus tant de points dans la grande image.
const POINTS = 1.7e6;

export function rendu({ page: { element, cadre, toile, contour, coin }, b, barre, etat, plan, film, calme, lire, montree, but, dire }) {
  const tremble = sentie();
  let decor = null,
    pertes = 0,
    voir = null,
    sujet = null,
    photo = null,
    lue = null,
    plans = null, // la photo en deux plans, dès que son relief est là
    faits = [], // de quoi ils ont été faits
    venue = etat.photo ? 0 : 1, // la part du mannequin : déjà loin de la face, il y est, il n'arrive pas
    vive = 0.3,
    tour = 0,
    dernier = 0,
    mesure = true,
    vignettes = '',
    ferme = false;

  // ---------- la boucle
  const visible = () => !ferme && element.isConnected && !document.hidden && element.clientWidth > 1;
  function salir() {
    if (tour || !visible()) return;
    dernier = 0;
    tour = requestAnimationFrame(battre);
  }
  /** La vue rejoint la pose voulue. Rend vrai tant qu'elle n'y est pas. */
  function suivre(but, dt) {
    const { main, vue } = lire(),
      part = calme.matches ? 1 : 1 - Math.exp(-dt / (main ? GLISSE.delai / 2 : GLISSE.delai));
    let encore = false;
    for (const sens of Object.keys(but)) {
      const e = but[sens] - vue[sens],
        pas = Math.abs(e) * part + dt * (sens === 'pres' ? GLISSE.pres : GLISSE.degres);
      vue[sens] = pas >= Math.abs(e) ? but[sens] : vue[sens] + Math.sign(e) * pas;
      encore ||= vue[sens] !== but[sens];
    }
    return encore;
  }
  const vers = (v, but, pas) => (Math.abs(but - v) <= pas ? but : v + Math.sign(but - v) * pas);
  function battre(heure) {
    tour = 0;
    if (!visible()) return;
    if (mesure) mesurer();
    preparer();
    // (La première est dessinée tout de suite : l'heure de la suivante peut être un rien plus tôt.)
    const dt = dernier ? Math.min(0.05, Math.max(0, heure - dernier) / 1000) : 0.016,
      la = but(heure),
      jouait = plan.joue;
    dernier = heure;
    let encore = la.encore;
    if (jouait && plan.avancer(dt, etat.duree)) encore = true;
    if (jouait && !plan.joue) dire();
    if (suivre(la.pose, dt)) encore = true;
    const { main, repos } = lire(),
      ici = montree();
    if (tremble.avancer(dt, ici, plan.joue && !main)) encore = true;
    const { P, calmee } = vueDe(ici, film ? plan.t : 1),
      autour = etat.cas === 'video' ? tremble.autour(ici, plan.t * etat.duree) : {},
      parti = quitte(calmee) || geste.tenueDe(ici) === 'follow' ? 1 : 0,
      eclat = main || b.survolee ? 1 : repos ? 0.3 : 0.7;
    venue = !photo || calme.matches ? parti : vers(venue, parti, dt / VENUE);
    vive = vers(vive, eclat, dt * 8);
    if (venue !== parti || vive !== eclat) encore = true;
    peindre(P, autour);
    if (encore) tour ||= requestAnimationFrame(battre);
  }

  // ---------- ce qui se dessine
  /** Les deux plans suivent la photo, son relief et la forme de la vidéo. */
  function preparer() {
    const { relief, format } = etat,
      de = relief && photo?.naturalWidth ? [photo, relief, format.width / format.height] : [];
    if (de.length === faits.length && de.every((v, i) => v === faits[i])) return;
    faits = de;
    plans = de.length ? plansDe(...de) : null;
    vignettes = '';
  }
  const champ = () => plans?.fov ?? CHAMP,
    /** Le mannequin prend-il la place de la photo ? */
    quitte = P => (plans ? passeSurLeCote(P) : quitteLaFace(P));
  const vueDe = (ici, t) => tremble.vue(ici, t, { fov: champ(), duree: etat.duree, allure: geste.allure(ici, lire().peut, etat.images) });
  function peindre(P, autour) {
    const { main, vise, vue, glisse } = lire(),
      ici = montree();
    // (La prise est dessous, à sa place : de face, c'est elle qu'on voit.)
    const nue = etat.dessous && !venue && long(P.o) < 1e-3 && P.fov === CHAMP;
    cadre.classList.toggle('nue', nue);
    if (!nue) voir(toile, { P, photo, plans, venue, autour });
    sujet.mettre(venue > 0.5 ? null : plans);
    // (Sur une photo sans relief, le contour du mannequin ne serait celui de rien : le mot suffit jusqu'à ce qu'il vienne.)
    const eclaire = vise === 'sujet' && (venue > 0.5 || !photo || plans);
    contour?.classList.toggle('mis', Boolean(eclaire));
    if (eclaire) sujet.contour(contour, P, autour.pas);
    b.dessiner({ camera: { o: moins(P.o, geste.SUJET), d: P.d }, pres: film && !main && !glisse ? geste.presA(ici, plan.t) : vue.pres, vive, chemin: chemin(ici) });
    if (etat.apercu?.isConnected && tailler(etat.apercu)) voir(etat.apercu, { P, photo, plans, venue, autour });
    if (!barre) return;
    barre.marquer(plan.t);
    const cle = JSON.stringify([ici, Boolean(photo), Boolean(decor), barre.vues.debut.clientWidth]);
    if (main || cle === vignettes) return;
    vignettes = cle;
    for (const [petite, t] of [[barre.vues.debut, 0], [barre.vues.fin, 1]]) {
      if (!tailler(petite)) continue;
      const V = geste.poseA(ici, t, { fov: champ() });
      voir(petite, { P: V, photo, plans, venue: quitte(V) ? 1 : 0, autour: { ...autour, defile: 0, pas: 0 } });
    }
  }
  /** Les places du mouvement de cette boule, de son début à sa fin ; null quand elle ne bouge pas. */
  function chemin(ici) {
    if (!film || (etat.cas === 'prise' ? !geste.bouge(ici) : geste.auRepos(ici))) return null;
    const { part } = geste.allure(ici, lire().peut, etat.images),
      pas = 48,
      lieux = Array.from({ length: pas + 1 }, (_, i) => moins(geste.poseA(ici, i / pas, { fov: CHAMP, allure: { part, doux: false } }).o, geste.SUJET));
    return long(moins(lieux.at(-1), lieux[0])) > 0.02 ? lieux : null;
  }
  const px = () => Math.min(2, devicePixelRatio || 1);
  function tailler(petite) {
    const l = Math.round(petite.clientWidth * px()), h = Math.round(petite.clientHeight * px());
    if (l < 2 || h < 2) return false;
    if (petite.width !== l || petite.height !== h) Object.assign(petite, { width: l, height: h });
    return true;
  }
  function mesurer() {
    mesure = false;
    const { naturalWidth: il, naturalHeight: ih } = photo ?? {},
      rapport = etat.garde && il > 0 && ih > 0 ? il / ih : etat.format.width / etat.format.height,
      { left, top, width, height } = etat.cadre(rapport),
      taille = Math.max(PLEINE.moins, Math.min(1, element.clientHeight / PLEINE.h, element.clientWidth / PLEINE.l)),
      k = Math.min(px(), Math.sqrt(POINTS / Math.max(1, width * height)));
    Object.assign(cadre.style, { left: left + 'px', top: top + 'px', width: width + 'px', height: height + 'px' });
    for (const une of [toile, contour]) if (une) Object.assign(une, { width: Math.max(2, Math.round(width * k)), height: Math.max(2, Math.round(height * k)) });
    coin.style.setProperty('--b', taille.toFixed(3));
    b.tailler(taille, px());
    // La boule sort du bouton pressé, et y rentre.
    const de = etat.bouton(), ici = coin.getBoundingClientRect(), { offsetLeft: x, offsetTop: y } = b.element;
    b.element.style.transformOrigin = de && `${de.left + de.width / 2 - ici.left - x}px ${de.top + de.height / 2 - ici.top - y}px`;
    vignettes = '';
  }

  // ---------- la carte graphique et la photo
  function equiper() {
    decor = creerDecor({
      perdu: () => {
        decor = null;
        b.equiper(null);
        voir = peintre(null);
        sujet = sujetDe(null);
        if (++pertes < 3) setTimeout(() => !ferme && (equiper(), salir()), 400);
      },
    });
    b.equiper(decor);
    voir = peintre(decor);
    sujet = sujetDe(decor);
    vignettes = '';
  }
  /** La photo à montrer ; lue d'abord quand ce n'est qu'une adresse, et ce qui était montré reste jusque-là. */
  function recevoir(neuve) {
    if (neuve === lue) return;
    lue = neuve;
    const mettre = image => {
      if (ferme || neuve !== lue) return;
      photo = image;
      mesure = true;
      vignettes = '';
      dire();
    };
    if (typeof neuve !== 'string') return mettre(neuve);
    const image = new Image();
    image.onload = () => mettre(image);
    image.onerror = () => mettre(null);
    image.src = neuve;
  }
  const taille = new ResizeObserver(() => {
    mesure = true;
    salir();
  });
  taille.observe(element);
  const reveil = () => salir();
  document.addEventListener('visibilitychange', reveil);
  equiper();

  return {
    salir,
    recevoir,
    /**
     * Son écran vient d'entrer dans la page : à sa place et dessinée dans le même instant. Attendre l'image suivante laissait voir une
     * toile vide dans un coin, le temps d'une image, ou plus sur un ordinateur lent.
     */
    montrer() {
      cancelAnimationFrame(tour);
      battre(performance.now());
    },
    /** Sa forme ou sa place a pu changer : mesurée à la prochaine image. */
    remesurer: () => (mesure = true),
    /** Ce qu'il y a là dans l'image : le sujet, ou le décor. */
    sousLaMain({ clientX, clientY }) {
      const { left, top, width, height } = cadre.getBoundingClientRect();
      return sujet.ici(vueDe(montree(), plan.t).P, width / height, (clientX - left) / width, (clientY - top) / height) ? 'sujet' : 'decor';
    },
    /** Ce que vaut un point tiré, en degrés, pour que ce qu'on tient reste sous la main ; le sujet s'approche avec `pres`, le décor non. */
    degresParPoint: pres => (((2 * Math.tan((champ() * RAD) / 2)) / cadre.clientHeight / RAD) * (lire().vise === 'sujet' ? 2 ** -pres : 1)),
    /** Plus rien ne bouge ; ce qui est dessiné reste, le temps que la caméra rentre. */
    fermer() {
      ferme = true;
      cancelAnimationFrame(tour);
      taille.disconnect();
      document.removeEventListener('visibilitychange', reveil);
    },
    /** La carte graphique est rendue. */
    rendre: () => decor?.fermer(),
  };
}
