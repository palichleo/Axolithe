/**
 * Ce qu'une réponse montre dans le fil (ses maquettes, ses feuilles de calcul) : un bloc par sujet, là où Axolithe l'a montré la
 * dernière fois, pendant qu'il se prépare puis avec sa dernière version.
 */
import { icone, noeud } from '../composants/noeud.mjs';
import { ajouter, placeVide } from './creations/cadres.mjs';

/** Prêt avant ce délai (ms), il ne dit pas qu'il se prépare : un appel qui rate ne fait pas clignoter un cadre. */
const ATTENTE = 150;

/**
 * `meme(a, b)` : deux étapes parlent du même sujet ; `versionDe(etape)` : ce qu'elle montre, ou rien ; `bloc()` : un bloc neuf,
 * `{ element, dire(version, enCours) }` ; `erreur(etape)` : pourquoi il n'y a rien à voir, ou '' ; `retenir(etape, version)`.
 * `poser(element)` : au bout de la réponse, là où elle en est ; `quandBouge()` : le fil a grandi.
 */
export function blocsDeReponse({ meme, versionDe, bloc, erreur = () => '', retenir = () => {}, poser, quandBouge = () => {}, plusTard = globalThis.setTimeout }) {
  /** Un par sujet : `{ sujet, bloc, ligne, appel }` ; `appel` : celui qui l'a mis là où il est. */
  const sujets = [],
    /** Les appels qui se préparent depuis assez longtemps pour le dire. */
    longs = new Set(),
    attendus = new Set();
  let derniere = null;

  const leSien = sujet => {
    let sien = sujets.find(autre => meme(autre.sujet, sujet));
    if (!sien) sujets.push((sien = { sujet, bloc: null, ligne: null, appel: '' }));
    return sien;
  };
  /** Se prépare-t-il depuis assez longtemps pour le dire ? Sinon, on y revient. */
  function longue({ appel }) {
    if (!attendus.has(appel)) {
      attendus.add(appel);
      plusTard(() => (longs.add(appel), dessiner()), ATTENTE);
    }
    return longs.has(appel);
  }
  const oter = (sien, quoi) => {
    sien[quoi]?.element.remove();
    sien[quoi] = null;
  };
  /** Mis (ou remis) au bout de la réponse quand c'est un nouvel appel qui le montre. */
  function mettre(sien, element, appel) {
    if (element.parentNode && sien.appel === appel) return false;
    sien.appel = appel;
    poser(element);
    return true;
  }

  function dessiner() {
    const { etapes, vivante } = derniere,
      siennes = new Map(),
      derniereMontree = etapes.findLastIndex(versionDe);
    for (const etape of etapes) {
      const sien = leSien(etape.resume),
        version = versionDe(etape);
      siennes.set(sien, [...(siennes.get(sien) ?? []), etape]);
      if (version) retenir(etape, version);
    }
    let bouge = false;
    for (const sien of sujets) {
      const fin = siennes.get(sien)?.at(-1),
        gardee = siennes.get(sien)?.findLast(versionDe),
        // (Un nouvel essai après un raté : son cadre est déjà là, il reste.)
        prepare = Boolean(fin?.vivante) && (longue(fin) || Boolean(sien.bloc && !gardee));
      if (prepare || gardee) {
        oter(sien, 'ligne');
        sien.bloc ??= bloc();
        const mis = mettre(sien, sien.bloc.element, (prepare ? fin : gardee).appel),
          dit = sien.bloc.dire(gardee && versionDe(gardee), prepare ? fin.resume : '');
        bouge ||= mis || dit;
        continue;
      }
      oter(sien, 'bloc');
      // (Une demande arrêtée se dit déjà.)
      const dite = fin?.issue && fin.issue !== 'arrete' ? erreur(fin) : '';
      if (!dite) {
        oter(sien, 'ligne');
        continue;
      }
      sien.ligne ??= { element: noeud('p', { classe: 'message-note' }) };
      sien.ligne.element.textContent = dite;
      mettre(sien, sien.ligne.element, fin.appel);
      // À sa place dès maintenant, vue à la fin seulement : ce qu'Axolithe corrige ensuite ne reste que dans sa trace.
      sien.ligne.element.hidden = vivante || etapes.indexOf(fin) < derniereMontree;
    }
    if (bouge && vivante) quandBouge();
  }

  return {
    /** Les étapes de la réponse qui en montrent, celle qui se fait en dernier ; `vivante` : la réponse se fait encore. */
    dire(etapes, vivante) {
      if (!etapes.length && !sujets.length) return;
      derniere = { etapes, vivante };
      dessiner();
    },
    /**
     * Une conversation relue : ce que cet appel a montré va ici, au bout de ce qui est déjà dessiné. Sans appel : ce qu'Axolithe a
     * montré de lui-même, à la fin de la réponse.
     */
    placer(appel = '') {
      for (const { bloc: sien, ligne, appel: autre = '' } of sujets) if (autre === appel && (sien ?? ligne)) poser((sien ?? ligne).element);
    },
  };
}

/**
 * Un bloc sans rien encore : sa place, son cadre (creations/cadre.mjs), et sous lui la ligne de son nom. `sorte` : la classe de sa
 * place ; `forme` : celle du cadre.
 */
export function blocVide(sorte, forme) {
  const place = placeVide(),
    cadre = ajouter(place, forme),
    nom = noeud('p', { classe: 'bloc-nom' });
  place.classList.add('montrees', sorte);
  // Le signe qu'il s'agrandit : au survol et au clavier seulement.
  cadre.cadre.append(noeud('span', { classe: 'bloc-plein' }, icone('plein', 'petite')));
  cadre.dire('');
  place.append(nom);
  // Coupé, son nom est entier dans sa bulle.
  nom.addEventListener('pointerover', () => {
    const coupe = nom.querySelector('.coupe');
    if (coupe?.scrollWidth > coupe?.clientWidth + 1) nom.dataset.tip = coupe.textContent;
    else delete nom.dataset.tip;
  });
  return { place, cadre, nom };
}
