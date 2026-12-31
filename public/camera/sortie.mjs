/**
 * La caméra sortie : la boule, ce qu'elle voit à la place de la photo, ses mots, et le temps d'une vidéo. Elle se pose sur
 * l'écran sans rien y déplacer. Ici, la page, la main et les mots ; ce qui se dessine : rendu.mjs.
 *
 * On attrape ce qu'on veut bouger : la boule, la caméra va autour du sujet. Pour une vidéo à créer, le décor de la grande image se tire aussi
 * (elle tourne sur place), et le sujet (elle glisse de côté) ; un mot sous les autres dit comment elle est tenue, et s'ouvre.
 *
 *   const s = cameraSortie({ cas: 'prise', boule, camera, refilm, modele, format, photo, cadre, bouton, change, ranger });
 *   ecran.append(s.element);  barre.append(s.trajet);  s.montrer();  s.mettre({ boule });  s.fermer();
 *
 * `cas` : 'video' (le mouvement d'une vidéo à créer), 'image' (l'angle d'une image), 'prise' (l'angle d'une vidéo déjà faite, du
 * début à la fin). `boule`, `camera`, `guide`, `refilm`… : geste.mjs. `images` : combien le modèle en dessine, `duree` en secondes.
 * `photo` : l'adresse d'une image, ou l'image ou la vidéo de la page ; `dessous` : elle est déjà à l'écran, à cette place.
 * `relief` : ce que le moteur sait de cette photo (runner/scene.py, `info`), null tant qu'il ne l'a pas lue ; il dit où est le sujet.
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
import { invitation } from './invitation.mjs';
import { lecture } from './lecture.mjs';
import { rendu } from './rendu.mjs';
import { tenues } from './tenues.mjs';
import { trajet as creerTrajet } from './trajet.mjs';

// Le temps que la boule rentre (sortie.css).
const RENTREE = 240;
// Ce qu'on va attraper dans l'image dit son mouvement avant qu'on le tire.
const SURVOL = { decor: 'Panoramique', sujet: 'Travelling de côté' };
// Le temps de lire pourquoi elle ne va pas là.
const LECTURE = 3200;

export function cameraSortie(depart) {
  const calme = matchMedia('(prefers-reduced-motion: reduce)'),
    etat = { cas: 'video', boule: null, duree: 5, images: 81, format: { width: 16, height: 9 }, photo: null, relief: null, dessous: false, garde: false, choisi: false, etiquette: '', apercu: null, avis: '', attente: '', ...depart },
    // Une prise filmée a un début et une fin, que la main règle l'un ou l'autre. Une vidéo à faire part de son image.
    deuxBouts = etat.cas === 'prise',
    film = deuxBouts || etat.cas === 'video',
    plan = lecture(),
    invite = invitation(etat.cas);
  let brute = etat.boule, // telle qu'elle a été donnée ou réglée, avec ce que ce modèle ne fera pas
    peut = geste.capacites(etat),
    boule = geste.poser(etat.cas === 'image' ? geste.placer(etat.boule) : etat.boule, peut),
    bout = deuxBouts ? 'start' : 'end',
    limites = geste.limites(peut),
    main = null, // la pose tenue, tant que la main tient : { pose, sens, bute }
    vue = poseDuBout(), // ce que montre l'image, qui suit
    vise = '', // ce qu'il y a sous la main dans l'image : 'decor', 'sujet' ou ''
    essai = null, // la façon de tenir la caméra qu'on regarde avant de la choisir
    mots = '',
    raison = '',
    oubli = 0,
    ferme = false;

  // ---------- la page
  const toile = noeud('canvas', { role: 'img', 'aria-label': 'Ce que la caméra voit' }),
    contour = etat.cas === 'video' ? noeud('canvas', { classe: 'camera-contour', 'aria-hidden': 'true' }) : null,
    cadre = noeud('div', { classe: 'camera-vue' }, toile, contour, noeud('span', { classe: 'camera-etiquette', texte: etat.etiquette })),
    dits = noeud('div', { classe: 'camera-mots', 'aria-live': 'polite' }),
    indice = noeud('span', { classe: 'camera-indice', 'aria-hidden': 'true' }),
    tenue = etat.cas === 'video' ? tenues({ dans: () => element, ouvre: () => (invite.arreter(), viser('')), essayer, prendre: prendreTenue }) : null,
    note = noeud('p', { classe: 'camera-note', role: 'status', tabindex: -1 }),
    b = creerBoule({ debut, tient, lache, refuse, recentrer, sortir: () => etat.ranger(), change: () => dessin.salir() }),
    coin = noeud('div', { classe: 'camera-coin' }, noeud('div', { classe: 'camera-dit' }, indice, dits, tenue?.element, note), b.element),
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
    return geste.poseDe(boule, bout);
  }
  const arrivee = () => (deuxBouts && bout === 'start' ? 0 : 1),
    immobile = () => (deuxBouts ? !geste.bouge(boule) : essai ? false : geste.auRepos(boule) || perdue()),
    /** La boule telle que la main, le glissement ou le menu la montre. */
    montree = () =>
      main || glisse() ? geste.mener(boule, vue, peut, { sens: main?.sens || sensDuGeste, bout, fine: true }) : essai !== null ? geste.tenir(boule, essai, peut) : perdue() ? geste.poser(null, peut) : boule,
    // (Un mouvement gardé d'un autre modèle, que celui-ci ne fera pas : il est nommé, éteint, jamais montré.)
    perdue = () => etat.cas === 'video' && Boolean(geste.refus(boule, peut)),
    glisse = () => Object.entries(poseDuBout()).some(([sens, v]) => vue[sens] !== v);
  let sensDuGeste = Object.keys(vue).find(sens => vue[sens]) ?? 'az';

  // ---------- la main
  function debut(quoi) {
    tenue?.fermer();
    plan.aller(arrivee());
    invite.arreter();
    vise = SURVOL[quoi] ? quoi : '';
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
    vise = '';
    element.classList.remove('tenue');
    if (!pose) return;
    const la = rejoindre(pose, b.places()),
      avant = JSON.stringify(boule),
      tours = la.az - sansTour(la.az);
    brute = boule = geste.poser(geste.mener(boule, { ...la, az: sansTour(la.az) }, peut, { sens, bout }), peut);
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
    brute = boule = geste.poser(null, peut);
    plan.aller(0);
    dire();
    etat.change(boule);
  }
  function lancer(options) {
    if (!immobile() && !calme.matches) plan.lancer(options);
    dessin.salir();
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
  cadre.onpointerdown = evenement => {
    if (!photoSeTient()) return;
    if (etat.cas === 'video') b.tirerLImage(evenement, dessin.sousLaMain(evenement), dessin.degresParPoint);
    else b.tirerLImage(evenement);
  };
  function viser(quoi) {
    if (vise === quoi) return;
    vise = quoi;
    dire();
  }
  if (contour) {
    cadre.onpointermove = evenement => {
      if (!main && !invite.encours && !evenement.buttons) viser(dessin.sousLaMain(evenement));
    };
    cadre.onpointerleave = () => {
      if (!main && !invite.encours) viser('');
    };
  }

  /** La façon de la tenir qu'on regarde avant de la choisir ; null : celle qui est choisie. */
  function essayer(id) {
    if (essai === id || ferme) return;
    essai = id;
    plan.aller(0);
    lancer();
    dire();
  }
  function prendreTenue(id) {
    brute = boule = geste.tenir(boule, id, peut);
    vue = poseDuBout();
    raison = '';
    etat.choisi = true;
    plan.aller(0);
    lancer();
    dire();
    etat.change(boule);
  }
  // Un clic dans le vide de l'écran la range, comme tout ce qui s'ouvre ici.
  element.onpointerdown = evenement => {
    // (Un menu ouvert se ferme d'abord, lui seul.)
    if (evenement.target !== element || evenement.button || tenue?.ouvert) return;
    const { clientX: x, clientY: y } = evenement;
    addEventListener('pointerup', fin => Math.hypot(fin.clientX - x, fin.clientY - y) < 5 && !ferme && etat.ranger(), { once: true });
  };

  // ---------- ce qui est dit
  function lesMots(ici) {
    if (etat.cas === 'video') {
      if (!etat.choisi && !main) return [];
      const boule = geste.poser(ici, peut),
        dits = geste.mouvements(boule);
      return dits.length || !geste.tenueDe(boule) ? motsDuMouvement(geste.tenueDe(boule) === 'follow' ? [] : dits) : [];
    }
    const { start, end } = ballOf(ici);
    const liste = deuxBouts ? motsDuTrajet(start, end) : motsDeLaPlace(end);
    return !peut.raisons.pres ? liste : [...liste.slice(0, 2), { texte: 'Même distance', dit: false }];
  }
  function dire() {
    const ici = main ? geste.mener(boule, main.pose, peut, { sens: main.sens, bout }) : boule,
      repos = geste.auRepos(ici) && !geste.bouge(ici),
      tenueIci = geste.tenueDe(ici),
      // (Survolé, ce qu'on va attraper écrit son mouvement là où il se lira : un « Plan fixe » lui laisse sa place.)
      survole = vise && !main && etat.cas === 'video' ? SURVOL[vise] : '',
      liste = lesMots(ici).filter(({ dit }) => dit || !survole),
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
    indice.textContent = survole;
    tenue?.mettre({ choisie: etat.choisi || main ? tenueIci : null, refus: peut.tenues });
    note.textContent =
      etat.attente || raison || (main?.bute && limites.bute) || non || geste.tenuePerdue(brute, peut) || (repos ? '' : etat.cas === 'video' ? geste.noteDe(peut, geste.allure(ici, peut, etat.images)) : '') || etat.avis;
    b.mettre({
      limites,
      raisons: peut.raisons,
      resume: etat.cas === 'video' ? enLigne([...liste, ...(tenueIci || !liste.length ? [{ texte: tenue.dite, dit: true }] : [])], ' + ') : enLigne(liste),
      centre: { eteint: repos, nom: etat.cas === 'video' ? (repos ? 'La caméra ne bouge pas' : 'Ne plus bouger') : repos ? 'Déjà de face' : 'Remettre de face' },
    });
    barre?.mettre({ joue: plan.joue, immobile: immobile() ? 'La caméra ne bouge pas : déplacez-la d’abord.' : '', bout: deuxBouts ? bout : '', duree: etat.duree });
    dessin.salir();
  }

  // ---------- sa vie
  /** Où la caméra va à cette heure : sous la main, à la place réglée, ou là où l'invitation la mène. */
  function but(heure) {
    const la = invite.a(heure);
    if (la) {
      [sensDuGeste] = Object.keys(la.pose);
      viser(la.quoi);
      return { pose: { ...geste.FACE, ...la.pose }, encore: true };
    }
    if (invite.finie()) viser('');
    return { pose: main?.pose ?? poseDuBout(), encore: false };
  }
  const dessin = rendu({
    ...{ b, barre, etat, plan, film, calme, montree, but, dire },
    page: { element, cadre, toile, contour, coin },
    lire: () => ({ main, vise, vue, peut, glisse: glisse(), repos: geste.auRepos(boule) && !invite.encours }),
  });
  const arrive = setTimeout(() => element.classList.remove('arrive'), RENTREE + 60);

  dessin.recevoir(etat.photo);
  if (film) plan.aller(0);
  dire();
  // (Sur ce qui vient d'être réglé, le mouvement se joue ; sinon, la première fois et une seule, la caméra se montre.)
  if (film) lancer();
  if (geste.auRepos(boule) && !deuxBouts && !calme.matches) invite.commencer(performance.now(), sens => !peut.raisons[sens]);

  return {
    element,
    trajet: barre?.element ?? null,
    boule: () => boule,
    viser: b.viser,
    /** Son écran vient d'entrer dans la page. */
    montrer: dessin.montrer,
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
      if ('photo' in neuf) dessin.recevoir(neuve);
      // (Pendant qu'on tire, c'est la main qui décide.)
      if (!main) {
        if ('boule' in neuf) brute = etat.cas === 'image' ? geste.placer(autre) : autre;
        boule = geste.poser(brute, peut);
      }
      dessin.remesurer();
      dire();
    },
    /** Elle rentre, puis s'en va. */
    fermer() {
      if (ferme) return;
      tenue?.fermer();
      ferme = true;
      dessin.fermer();
      clearTimeout(arrive);
      clearTimeout(oubli);
      b.fermer();
      barre?.element.remove();
      element.classList.remove('arrive');
      element.classList.add('part');
      element.inert = true;
      setTimeout(
        () => {
          element.remove();
          dessin.rendre();
        },
        calme.matches ? 0 : RENTREE,
      );
    },
  };
}
