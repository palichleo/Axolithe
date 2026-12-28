/**
 * Axolithe ailleurs que dans le Chat : la boule, et le petit chat qu'elle ouvre (la même conversation, posée sur la
 * page). On tire la boule, ou le petit chat par sa barre : l'autre suit (boule.mjs). Les places sont gardées.
 *
 *   const petit = petitChat({ hote, panneau, barre, ouvert, basculer, agrandir, fermer });
 *   petit.dire(pillView(…));  petit.titre('Le phare', 'Le phare, de nuit');  petit.poser();
 *
 * Sa tête, « Projet / Conversation », se lit aussi dans le Chat : là, ni ses deux boutons ni la main qui la tire (petit.css).
 */
import { boutonIcone } from '../composants/bouton.mjs';
import { noeud } from '../composants/noeud.mjs';
import { animer, vif } from '../vivant/vif.mjs';
import * as places from './boule.mjs';

/** Ce que fait le logo de la boule, pour chaque état qu'elle dit (conversation-corner.mjs, `pillView`). */
const GESTES = { rest: 'repos', working: 'travaille', question: 'demande', waiting: 'demande', done: 'fini', failed: 'rate' };

export function petitChat({ hote, panneau, barre, ouvert, basculer, agrandir, fermer }) {
  const boule = noeud(
      'button',
      { classe: 'neuf boule', type: 'button', id: 'agent-open', 'aria-controls': panneau.id },
      noeud('i', { classe: 'boule-point' }),
    ),
    logo = vif('logo', { souris: boule }),
    nom = noeud('span', { classe: 'coupe', id: 'conv-head-title' }),
    tete = noeud(
      'header',
      { classe: 'petit-tete', id: 'conv-head' },
      nom,
      boutonIcone({ icone: 'plein', nom: 'Ouvrir en grand', taille: 'petite', action: agrandir }),
      boutonIcone({ icone: 'chev', nom: 'Refermer', taille: 'petite', action: fermer }),
    );
  tete.children[1].id = 'conv-large';
  tete.children[2].id = 'conv-fold';
  boule.append(logo);
  hote.replaceChildren(boule);
  panneau.prepend(tete);

  // ---------- ce qu'elle dit
  let vue = { state: 'rest', text: '' },
    dite = '';
  function dire(neuve = vue) {
    vue = neuve;
    const nomDit = ouvert() ? 'Refermer le petit chat' : vue.state === 'rest' ? 'Parler à Axolithe' : vue.text,
      cle = JSON.stringify([vue.state, vue.why, nomDit]);
    if (cle === dite) return;
    dite = cle;
    boule.dataset.state = vue.state;
    boule.setAttribute('aria-label', vue.state === 'rest' || ouvert() ? nomDit : `${nomDit} · parler à Axolithe`);
    boule.dataset.tip = vue.why && !ouvert() ? `${vue.text} : ${vue.why}` : nomDit;
    animer(logo, GESTES[vue.state]);
  }
  function titre(projet, conversation) {
    nom.replaceChildren(noeud('span', { classe: 'petit-projet', texte: projet }), noeud('span', { classe: 'petit-trait', texte: '/' }), noeud('span', { classe: 'petit-conversation', texte: conversation }));
    // (Coupé, son nom entier dans sa bulle.)
    nom.title = `${projet} / ${conversation}`;
  }

  // ---------- où elle est
  const page = () => ({ largeur: innerWidth, hauteur: innerHeight, haut: barre.getBoundingClientRect?.().bottom ?? 40 }),
    // Une bande tient le pied de la page : une prise ouverte, plusieurs prises choisies.
    bande = () => Boolean(document.body.dataset.take || document.body.dataset.bande);
  let garde = null;
  try {
    garde = JSON.parse(localStorage.getItem(places.CLE) ?? 'null');
  } catch {
    // (Gardée pour cette page seulement.)
  }
  /** La page du petit chat : sous les barres qu'une vue tient sous les onglets (`data-sous-onglets`), sans les couper.
      La boule, elle, va partout. (Une prise ouverte passe devant cette barre.) */
  function sousLaBarre(p) {
    if (document.body.dataset.take) return p;
    const bas = [...document.querySelectorAll('[data-sous-onglets]')]
      .map(element => element.getBoundingClientRect?.())
      .filter(rect => rect?.height > 0)
      .map(rect => rect.bottom);
    return bas.length ? { ...p, haut: Math.max(p.haut, ...bas) } : p;
  }
  function ici() {
    const p = page(),
      dessous = sousLaBarre(p),
      entiere = places.tailleDuPetit(dessous),
      petit = garde?.petit ? places.placeGardee(garde.petit, entiere, dessous) : null,
      place = petit ? places.bouleDepuis(petit, entiere, p) : places.placeDeLaBoule(p, garde, bande()),
      taille = petit ? entiere : places.serre(place, entiere, dessous);
    return { p, taille, boule: place, petit: petit ?? places.petitDepuis(place, taille, dessous) };
  }
  function poser() {
    const { p, taille, boule: b, petit } = ici(),
      la = places.gardeDeLaBoule(b, p),
      ecrire = (element, valeurs) => {
        for (const [cle, valeur] of Object.entries(valeurs)) element.style.setProperty(cle, valeur + 'px');
      };
    ecrire(hote, { '--droite': la.droite, '--bas': la.bas });
    const elle = places.gardeDe(petit, taille, p);
    ecrire(panneau, {
      '--petit-droite': elle.droite,
      '--petit-bas': elle.bas,
      '--petit-l': taille.largeur,
      '--petit-h': taille.hauteur,
      // Il s'ouvre depuis la boule.
      '--petit-ox': b.x + places.BOULE / 2 - petit.x,
      '--petit-oy': b.y + places.BOULE / 2 - petit.y,
    });
    return { la, p };
  }
  function garder() {
    poser();
    if (!garde) return;
    try {
      localStorage.setItem(places.CLE, JSON.stringify(garde));
    } catch {
      // (Gardée pour cette page seulement.)
    }
  }
  /** On prend `element` et on le pose ; `mettre(place)` garde la sienne, l'autre suit. */
  function saisir(element, de, mettre, tenu) {
    element.addEventListener('pointerdown', prise => {
      if (prise.button || (element === tete && (!ouvert() || prise.target.closest('button')))) return;
      const depart = de(),
        sienne = tenu();
      let bouge = false;
      const suivre = geste => {
          const dx = geste.clientX - prise.clientX,
            dy = geste.clientY - prise.clientY;
          if (!bouge && Math.hypot(dx, dy) < places.SEUIL) return;
          bouge = true;
          sienne.classList.add('tenu');
          mettre({ x: depart.x + dx, y: depart.y + dy }, page());
          poser();
        },
        lacher = () => {
          element.removeEventListener('pointermove', suivre);
          for (const fin of ['pointerup', 'pointercancel']) element.removeEventListener(fin, lacher);
          sienne.classList.remove('tenu');
          if (!bouge) return;
          tiree = element === boule;
          garder();
        };
      element.setPointerCapture?.(prise.pointerId);
      element.addEventListener('pointermove', suivre);
      for (const fin of ['pointerup', 'pointercancel']) element.addEventListener(fin, lacher);
    });
  }
  let tiree = false;
  const mettreLaBoule = (place, p) => {
    garde = { ...places.gardeDeLaBoule(places.tenirLaBoule(place, p), p), petit: null };
  };
  saisir(boule, () => ici().boule, mettreLaBoule, () => hote);
  saisir(
    tete,
    () => ici().petit,
    (place, p) => {
      const dessous = sousLaBarre(p),
        taille = places.tailleDuPetit(dessous),
        petit = places.tenir(place, taille, dessous);
      garde = { ...places.gardeDeLaBoule(places.bouleDepuis(petit, taille, p), p), petit: places.gardeDe(petit, taille, p) };
    },
    () => panneau,
  );
  // (Un glisser n'ouvre pas le petit chat.)
  boule.onclick = () => (tiree ? (tiree = false) : basculer());
  boule.addEventListener('keydown', touche => {
    const p = page(),
      place = places.auClavier(ici().boule, touche.key, p);
    if (!place) return;
    touche.preventDefault();
    mettreLaBoule(place, p);
    garder();
  });
  globalThis.addEventListener?.('resize', poser);
  if (globalThis.MutationObserver) new MutationObserver(poser).observe(document.body, { attributes: true, attributeFilter: ['data-take', 'data-bande', 'data-view'] });
  garder();
  dire();

  return {
    boule,
    dire,
    titre,
    poser,
    /** Le petit chat s'ouvre ou se referme. */
    ouvrir(oui) {
      if (oui) poser();
      dire();
    },
  };
}
