/**
 * La caméra sortie : la boule, ce qu'elle voit à la place de la photo, ses mots, et le temps d'une vidéo. Elle se pose sur
 * l'écran sans rien y déplacer ; sans geste ni lecture, elle ne dessine rien.
 *
 *   const s = cameraSortie({ cas: 'prise', boule, camera, refilm, modele, format, photo, cadre, bouton, change, ranger });
 *   ecran.append(s.element);  barre.append(s.trajet);  s.montrer();  s.mettre({ boule });  s.fermer();
 *
 * `cas` : 'video' (le mouvement d'une vidéo à créer), 'image' (l'angle d'une image), 'prise' (l'angle d'une vidéo déjà faite, du
 * début à la fin). `boule`, `camera`, `guide`, `refilm`… : geste.mjs. `images` : combien le modèle en dessine, `duree` en secondes.
 * `photo` : l'adresse d'une image, ou l'image ou la vidéo de la page ; `dessous` : elle est déjà à l'écran, à cette place.
 * `format` : la forme de ce qui sera fait ; `garde` : elle a celle de la photo. `choisi` : l'angle est réglé, pas laissé au modèle.
 * `etiquette` : ce que l'image montrée est. `apercu` : une petite toile de la page, qui suit la caméra. `avis`, `attente` : ce qu'il faut savoir. `cadre(rapport)` rend la place de l'image dans l'écran ; `bouton()` celle du bouton d'où
 * la boule sort, null sans bouton. `change(boule)` : à chaque geste lâché, la boule telle qu'elle partira ; `ranger()` : on n'en veut plus.
 */
import { ballOf } from '../camera-gesture.mjs';
import { noeud } from '../composants/noeud.mjs';
import { wholeWhenCut } from '../help-tips.mjs';
import { boule as creerBoule } from './boule/boule.mjs';
import { enLigne, motsDeLaPlace, motsDuMouvement, motsDuTrajet } from './boule/mots.mjs';
import { rejoindre, sansTour } from './boule/pose.mjs';
import * as geste from './geste.mjs';
import { lecture } from './lecture.mjs';
import { trajet as creerTrajet } from './trajet.mjs';
import { long, moins } from './vecteurs.mjs';
import { creerDecor } from './vue/decor.mjs';
import { CHAMP, peintre, quitteLaFace } from './vue/vue.mjs';

// La taille d'écran où la boule est en vraie grandeur ; en dessous elle rapetisse avec lui, jamais sous 62 %.
const PLEINE = { l: 720, h: 600, moins: 0.62 };
// Le temps que la boule rentre (sortie.css).
const RENTREE = 240;
// La caméra lâchée glisse vers sa place : de moins en moins vite, jamais moins que cela (degrés, puissances de deux, par seconde).
const GLISSE = { delai: 0.1, az: 9, el: 9, pres: 0.12 };
// Le mannequin prend la place de la photo, en secondes.
const VENUE = 0.34;
// La première fois, un petit aller et retour : on comprend qu'elle se tient.
const INVITE = { apres: 280, dure: 2300, az: 27, el: -7, cle: 'axolithe-camera-vue' };
// Le temps de lire pourquoi elle ne va pas là.
const LECTURE = 3200;
// Au plus tant de points dans la grande image.
const POINTS = 1.7e6;

export function cameraSortie(depart) {
  const calme = matchMedia('(prefers-reduced-motion: reduce)'),
    etat = { cas: 'video', boule: null, duree: 5, images: 81, format: { width: 16, height: 9 }, photo: null, dessous: false, garde: false, choisi: false, etiquette: '', apercu: null, avis: '', attente: '', ...depart },
    // Une prise filmée a un début et une fin, que la main règle l'un ou l'autre. Une vidéo à faire part de son image.
    deuxBouts = etat.cas === 'prise',
    film = deuxBouts || etat.cas === 'video',
    plan = lecture();
  let peut = geste.capacites(etat),
    boule = geste.poser(etat.cas === 'image' ? geste.placer(etat.boule) : etat.boule, peut),
    bout = deuxBouts ? 'start' : 'end',
    limites = geste.limites(peut),
    decor = null,
    pertes = 0,
    photo = null,
    lue = null,
    main = null, // la pose tenue, tant que la main tient : { pose, sens, bute }
    vue = poseDuBout(), // ce que montre l'image, qui suit
    invite = 0,
    venue = 0,
    vive = 0.3,
    tour = 0,
    dernier = 0,
    sale = true,
    mesure = true,
    vignettes = '',
    mots = '',
    raison = '',
    oubli = 0,
    ferme = false;

  // ---------- la page
  const toile = noeud('canvas', { role: 'img', 'aria-label': 'Ce que la caméra voit' }),
    cadre = noeud('div', { classe: 'camera-vue' }, toile, noeud('span', { classe: 'camera-etiquette', texte: etat.etiquette })),
    dits = noeud('div', { classe: 'camera-mots', 'aria-live': 'polite' }),
    note = noeud('p', { classe: 'camera-note', role: 'status', tabindex: -1 }),
    b = creerBoule({ debut, tient, lache, refuse, recentrer, sortir: () => etat.ranger(), change: () => salir() }),
    coin = noeud('div', { classe: 'camera-coin' }, noeud('div', { classe: 'camera-dit' }, dits, note), b.element),
    element = noeud('section', { classe: 'neuf camera-sortie arrive', 'aria-label': etat.cas === 'image' ? 'L’angle' : 'La caméra', data: { cas: etat.cas } }, cadre, coin),
    barre = film
      ? creerTrajet({
          reglable: deuxBouts,
          jouer: () => (plan.joue ? plan.arreter() : lancer(), dire()),
          bout: allerAuBout,
          aller: t => (plan.aller(t), dire()),
        })
      : null;

  wholeWhenCut(note);

  function poseDuBout() {
    return geste.poseDe(boule, peut, bout);
  }
  const arrivee = () => (deuxBouts && bout === 'start' ? 0 : 1),
    immobile = () => (deuxBouts ? !geste.bouge(boule) : geste.auRepos(boule) || perdue()),
    /** La boule telle que la main ou le glissement la montre. */
    montree = () => (main || glisse() ? geste.mener(boule, vue, peut, { sens: main?.sens || sensDuGeste, bout }) : perdue() ? geste.poser(null, peut) : boule),
    // (Un mouvement gardé d'un autre modèle, que celui-ci ne fera pas : il est nommé, éteint, jamais montré.)
    perdue = () => etat.cas === 'video' && Boolean(geste.refus(boule, peut)),
    glisse = () => ['az', 'el', 'pres'].some(sens => vue[sens] !== poseDuBout()[sens]);
  let sensDuGeste = ['az', 'el', 'pres'].find(sens => vue[sens]) ?? 'az';

  // ---------- la main
  function debut() {
    plan.aller(arrivee());
    invite = 0;
    main = { pose: poseDuBout(), sens: '' };
    // (L'image en était à un autre moment : la main part de ce qui est réglé.)
    vue = { ...main.pose };
    element.classList.add('tenue');
    return main.pose;
  }
  function tient(pose, sens, bute = false) {
    main = { pose, sens, bute };
    raison = '';
    sensDuGeste = sens || sensDuGeste;
    dire();
  }
  function lache() {
    const { pose, sens } = main ?? {};
    main = null;
    element.classList.remove('tenue');
    if (!pose) return;
    const la = rejoindre(pose, b.places()),
      avant = JSON.stringify(boule),
      tours = la.az - sansTour(la.az);
    boule = geste.poser(geste.mener(boule, { ...la, az: sansTour(la.az) }, peut, { sens, bout }), peut);
    // (Un tour complet ne se défait pas : la vue repart du même côté, sans les tours en trop.)
    vue = { ...vue, az: vue.az - tours };
    if (Math.abs(vue.az - poseDuBout().az) > 180) vue.az = sansTour(vue.az);
    if (film && !immobile()) lancer({ apres: 0.3 });
    dire();
    if (JSON.stringify(boule) !== avant) etat.change(boule);
  }
  /** Une raison se lit un moment à côté des mots, puis la note d'ordinaire revient. */
  function refuse(texte) {
    clearTimeout(oubli);
    raison = texte;
    oubli = setTimeout(() => ((raison = ''), dire()), LECTURE);
    dire();
  }
  function recentrer() {
    if (geste.auRepos(boule) && !geste.bouge(boule)) return;
    main = null;
    vue.az = sansTour(vue.az);
    boule = geste.poser(null, peut);
    plan.aller(0);
    dire();
    etat.change(boule);
  }
  function lancer(options) {
    if (!immobile() && !calme.matches) plan.lancer(options);
    salir();
  }
  function allerAuBout(lequel) {
    if (deuxBouts) {
      bout = lequel;
      vue = poseDuBout();
    }
    plan.aller(lequel === 'start' ? 0 : 1);
    dire();
  }
  // La photo se tient aussi dès que la caméra a bougé, et toujours quand on crée. Au repos, une prise reste une prise.
  const photoSeTient = () => !etat.dessous || Boolean(main) || !geste.auRepos(boule) || geste.bouge(boule);
  cadre.onpointerdown = evenement => photoSeTient() && b.tirerLaPhoto(evenement);
  cadre.addEventListener('wheel', evenement => photoSeTient() && b.molette(evenement), { passive: false });
  // Un clic dans le vide de l'écran la range, comme tout ce qui s'ouvre ici.
  element.onpointerdown = evenement => {
    if (evenement.target !== element || evenement.button) return;
    const { clientX: x, clientY: y } = evenement;
    addEventListener('pointerup', fin => Math.hypot(fin.clientX - x, fin.clientY - y) < 5 && !ferme && etat.ranger(), { once: true });
  };

  // ---------- ce qui est dit
  function lesMots(ici) {
    if (etat.cas === 'video') return motsDuMouvement(geste.mouvements(geste.poser(ici, peut)));
    const { start, end } = ballOf(ici);
    const liste = deuxBouts ? motsDuTrajet(start, end) : motsDeLaPlace(end);
    return peut.distance ? liste : [...liste.slice(0, 2), { texte: 'Même distance', dit: false }];
  }
  function dire() {
    const ici = main ? geste.mener(boule, main.pose, peut, { sens: main.sens, bout }) : boule,
      repos = geste.auRepos(ici) && !geste.bouge(ici),
      liste = lesMots(ici),
      cle = JSON.stringify(liste),
      non = repos ? '' : geste.refus(ici, peut);
    if (cle !== mots) {
      const anciens = [...dits.children].map(mot => mot.textContent);
      mots = cle;
      dits.replaceChildren(...liste.map(({ texte, dit }, i) => noeud('span', { classe: ['camera-mot', dit && 'dit', anciens.length && anciens[i] !== texte && 'tourne'].filter(Boolean).join(' '), texte })));
    }
    // (Une vidéo dit toujours ce qu'elle fait : « Plan fixe » aussi est demandé au modèle.)
    element.classList.toggle('au-repos', repos && etat.cas !== 'video' && !raison);
    element.classList.toggle('refuse', Boolean(non));
    element.classList.toggle('libre', etat.cas === 'image' && !etat.choisi && repos);
    element.classList.toggle('se-tient', photoSeTient());
    note.textContent =
      etat.attente || raison || (main?.bute && limites.bute) || non || (repos ? '' : etat.cas === 'video' ? geste.noteDe(peut, geste.allure(ici, peut, etat.images)) : '') || etat.avis;
    b.mettre({
      limites,
      raisons: { az: peut.raisons.cote, el: peut.raisons.hauteur, pres: peut.raisons.distance },
      resume: enLigne(liste, etat.cas === 'video' ? ' + ' : ', '),
      centre: { eteint: repos, nom: etat.cas === 'video' ? (repos ? 'La caméra ne bouge pas' : 'Ne plus bouger') : repos ? 'Déjà de face' : 'Remettre de face' },
    });
    barre?.mettre({ joue: plan.joue, immobile: immobile() ? 'La caméra ne bouge pas : déplacez-la d’abord.' : '', bout: deuxBouts ? bout : '', duree: etat.duree });
    salir();
  }

  // ---------- le dessin
  const visible = () => !ferme && element.isConnected && !document.hidden && element.clientWidth > 1;
  function salir() {
    sale = true;
    if (tour || !visible()) return;
    dernier = 0;
    tour = requestAnimationFrame(battre);
  }
  /** La vue rejoint la pose voulue. Rend vrai tant qu'elle n'y est pas. */
  function suivre(but, dt) {
    const part = calme.matches ? 1 : 1 - Math.exp(-dt / (main ? GLISSE.delai / 2 : GLISSE.delai));
    let encore = false;
    for (const sens of ['az', 'el', 'pres']) {
      const e = but[sens] - vue[sens],
        pas = Math.abs(e) * part + dt * GLISSE[sens];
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
    // (La première est dessinée tout de suite : l'heure de la suivante peut être un rien plus tôt.)
    const dt = dernier ? Math.min(0.05, Math.max(0, heure - dernier) / 1000) : 0.016;
    dernier = heure;
    let encore = false,
      but = main?.pose ?? poseDuBout();
    if (invite) {
      const x = (heure - invite) / INVITE.dure;
      if (x >= 1) invite = 0;
      else if (x > 0) but = { az: INVITE.az * Math.sin(Math.PI * x) ** 2, el: INVITE.el * Math.sin(Math.PI * x) ** 2, pres: 0 };
      encore = Boolean(invite);
    }
    const jouait = plan.joue;
    if (jouait && plan.avancer(dt, etat.duree)) encore = true;
    if (jouait && !plan.joue) dire();
    if (suivre(but, dt)) encore = true;
    const P = geste.poseA(montree(), film ? plan.t : 1, { fov: CHAMP, duree: etat.duree, allure: geste.allure(boule, peut, etat.images) }),
      parti = quitteLaFace(P) ? 1 : 0,
      eclat = main || b.survolee ? 1 : geste.auRepos(boule) && !invite ? 0.3 : 0.7;
    venue = !photo || calme.matches ? parti : vers(venue, parti, dt / VENUE);
    vive = vers(vive, eclat, dt * 8);
    if (venue !== parti || vive !== eclat) encore = true;
    peindre(P);
    sale = false;
    if (encore) tour = requestAnimationFrame(battre);
  }
  let voir = null;
  function peindre(P) {
    // (La prise est dessous, à sa place : de face, c'est elle qu'on voit.)
    const nue = etat.dessous && !venue && long(P.o) < 1e-3 && P.fov === CHAMP;
    cadre.classList.toggle('nue', nue);
    if (!nue) voir(toile, { P, photo, venue });
    b.dessiner({ camera: { o: moins(P.o, geste.SUJET), d: P.d }, pres: film && !main && !glisse() ? geste.presA(montree(), plan.t) : vue.pres, vive, chemin: chemin() });
    if (etat.apercu?.isConnected && tailler(etat.apercu)) voir(etat.apercu, { P, photo, venue });
    if (!barre) return;
    barre.marquer(plan.t);
    const cle = JSON.stringify([montree(), Boolean(photo), Boolean(decor), barre.vues.debut.clientWidth]);
    if (main || cle === vignettes) return;
    vignettes = cle;
    for (const [petite, t] of [[barre.vues.debut, 0], [barre.vues.fin, 1]]) {
      if (!tailler(petite)) continue;
      const V = geste.poseA(montree(), t, { fov: CHAMP });
      voir(petite, { P: V, photo, venue: quitteLaFace(V) ? 1 : 0 });
    }
  }
  /** Les places du mouvement, de son début à sa fin ; null quand elle ne bouge pas. */
  function chemin() {
    const ici = montree();
    if (!film || (deuxBouts ? !geste.bouge(ici) : geste.auRepos(ici))) return null;
    const { part } = geste.allure(ici, peut, etat.images),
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
    Object.assign(toile, { width: Math.max(2, Math.round(width * k)), height: Math.max(2, Math.round(height * k)) });
    coin.style.setProperty('--b', taille.toFixed(3));
    b.tailler(taille, px());
    // La boule sort du bouton pressé, et y rentre.
    const de = etat.bouton(), ici = coin.getBoundingClientRect(), { offsetLeft: x, offsetTop: y } = b.element;
    b.element.style.transformOrigin = de && `${de.left + de.width / 2 - ici.left - x}px ${de.top + de.height / 2 - ici.top - y}px`;
    vignettes = '';
  }

  // ---------- sa vie
  function equiper() {
    decor = creerDecor({
      perdu: () => {
        decor = null;
        b.equiper(null);
        voir = peintre(null);
        if (++pertes < 3) setTimeout(() => !ferme && (equiper(), salir()), 400);
      },
    });
    b.equiper(decor);
    voir = peintre(decor);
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
      // (Déjà loin de la face : le mannequin y est, il n'arrive pas.)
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
  const arrive = setTimeout(() => element.classList.remove('arrive'), RENTREE + 60);

  equiper();
  recevoir(etat.photo);
  venue = etat.photo ? 0 : 1;
  if (film) plan.aller(0);
  dire();
  // (Sur ce qui vient d'être réglé, le mouvement se joue ; sinon, la première fois et une seule, la caméra se montre.)
  if (film) lancer();
  if (geste.auRepos(boule) && !film && !calme.matches && !localStorage.getItem(INVITE.cle)) {
    invite = performance.now() + INVITE.apres;
    localStorage.setItem(INVITE.cle, '1');
  }

  return {
    element,
    trajet: barre?.element ?? null,
    boule: () => boule,
    viser: b.viser,
    /**
     * Son écran vient d'entrer dans la page : à sa place et dessinée dans le même instant. Attendre l'image suivante laissait voir une
     * toile vide dans un coin, le temps d'une image, ou plus sur un ordinateur lent.
     */
    montrer() {
      cancelAnimationFrame(tour);
      battre(performance.now());
    },
    /** Le bouton tenu et tiré : la boule sort et tourne d'un seul geste. */
    tirer: b.tirerLeBouton,
    /** Ce qui change autour d'elle : le modèle, la durée, une boule venue d'ailleurs. */
    mettre(neuf) {
      const { photo: neuve, boule: autre, ...reste } = neuf;
      Object.assign(etat, reste);
      if ('modele' in neuf && neuf.modele !== peut.modele) raison = '';
      peut = geste.capacites(etat);
      const l = geste.limites(peut);
      if (JSON.stringify(l) !== JSON.stringify(limites)) limites = l;
      if ('photo' in neuf) recevoir(neuve);
      // (Pendant qu'on tire, c'est la main qui décide.)
      if (!main) boule = geste.poser('boule' in neuf ? (etat.cas === 'image' ? geste.placer(autre) : autre) : boule, peut);
      mesure = true;
      dire();
    },
    /** Elle rentre, puis s'en va. */
    fermer() {
      if (ferme) return;
      ferme = true;
      cancelAnimationFrame(tour);
      clearTimeout(arrive);
      clearTimeout(oubli);
      b.fermer();
      taille.disconnect();
      document.removeEventListener('visibilitychange', reveil);
      barre?.element.remove();
      element.classList.remove('arrive');
      element.classList.add('part');
      element.inert = true;
      setTimeout(
        () => {
          element.remove();
          decor?.fermer();
        },
        calme.matches ? 0 : RENTREE,
      );
    },
  };
}
