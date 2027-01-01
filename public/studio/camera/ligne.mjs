/**
 * La caméra : sa ligne sous les images, « Changer d'angle » parmi les gestes d'une prise, et la boule qui la règle sur l’écran
 * (public/camera/). Avant de créer, c'est un réglage du formulaire ; sur une prise, c'est la nouvelle prise (refilmer.mjs).
 */
import { ballAs, ballFor, ballMove, ballOf, ballPlayed, ballTaken, cameraFor, gestureAmount } from '../../camera-gesture.mjs';
import { angleMove, cameraHasSpeed, cameraSpeedOver } from '../../camera.mjs';
import { auRepos, bouge, bouleDe, camerasDe, capacites, gestesDits, placer, poser } from '../../camera/geste.mjs';
import { enLigne, motsDeLaPlace, motsDuMouvement, motsDuTrajet } from '../../camera/boule/mots.mjs';
import { icone } from '../../composants/noeud.mjs';
import { fiche } from '../../fiches.mjs';
import { wholeWhenCut } from '../../help-tips.mjs';
import { createMaquette, MAQUETTE_SAID } from '../../maquette.mjs';
import { PIECE_WORDS as WORDS } from '../../pieces.mjs';
import { clipSeconds } from '../../take-length.mjs';
import { playerRoom } from '../../take-player.mjs';
import { BUSY_HERE, NOUVELLE } from '../mots.mjs';
import { greyable, mediaOf, setClass } from '../valeurs.mjs';

// « Changer d'angle » : tiré d'autant de points, ce n'est plus un clic.
const TIRER = 3;
// Redessiné si vite après avoir été pressé, il est encore sous la souris.
const DESSOUS = 380;
const GESTE = '.geste-camera';

export function ligneDeCamera(studio) {
  const {
    etat, $, api, node, notice, makeCamera, gpuBlocked, drafts, current, refilming, answering, conversation,
    locked, whyNot, button, aiTarget, render, shapeOf, sizeOfRecord,
  } = studio;
  // (22/12, étape 8) Une ligne sous les images dit ce qui est réglé, son interrupteur l'active ou l'oublie. Pressée, elle
  // sort la caméra sur l'écran, et la range. La même boule pour une vidéo, pour l'angle d'une image et pour une
  // prise vue d'ailleurs. Ce qu'un modèle ne sait pas faire est fermé sur la boule, avec sa raison.
  /** Ce que la ligne a de dessiné, remis à jour sur place après un geste (paintCamera). */
  let cameraLine = null;
  // Quand « Changer d'angle » a été pressé pour la dernière fois.
  let presse = -Infinity;
  // (0.6.548) The relief of the image of start of a video of LTX 2.5 (public/maquette.mjs): the guide of the take.
  const maquette = createMaquette({
    api,
    context: maquetteContext,
    onChange: () => {
      paintCamera();
      // (Whether its video follows the relief is known now: a take of the bobine keeps it.)
      if (etat.bound) studio.syncSoon();
    },
  });
  function maquetteContext() {
    const draft = drafts.video,
      workflow = etat.mode === 'video' ? current() : null,
      start = studio.sentImage('start_image'),
      [width, height] = /^\d+x\d+$/.test(draft.size ?? '') ? draft.size.split('x').map(Number) : [];
    return {
      mode: etat.mode,
      workflow: workflow ? { name: workflow.name, family: workflow.family } : null,
      other: Boolean(etat.extending || refilming()),
      // (0.6.558, relecture B6) A proposal of Axolithe on the screen: its video is made without a guide.
      proposed: answering(),
      start: start?.source ? { source: start.source } : null,
      subjects: Boolean(draft.inputs.reference?.some(item => item?.source)),
      ball: workflow?.camera && draft.camera ? ballPlayed(ballAs(ballIn(draft.camera), true)) : null,
      size: width && height ? { width, height } : null,
      seconds: draft.length,
      busy: Boolean(etat.working),
      conversationId: conversation() ?? '',
    };
  }
  /** (0.6.521) The ball of a camera kept in a draft: its own, or the gesture of the movement an older one names. */
  const ballIn = camera => (camera?.ball ? ballOf(camera.ball) : ballFor(camera));
  /**
   * The camera of the block set: on with that ball, or off (null): the model chooses, nothing is added; the ball is
   * kept for its way back. (0.6.521) The movement it makes is kept beside it (`move`, `speed`), as a choice of the
   * list was: what the page of a take, the queue and the kept pieces read.
   */
  function setCamera(value, kind = true) {
    const draft = drafts[etat.mode];
    if (!value) {
      if (draft.camera) draft.cameraLast = draft.camera;
      draft.camera = null;
      return;
    }
    const ball = ballIn(value),
      // (For an image, its angle: a block kept for another model still knows it is one.)
      { move, speed } = ballMove(kind, ball);
    draft.camera = draft.cameraLast = { move, speed, ball };
  }
  /** How far a model that reads the camera itself is asked to go: the gesture, whole at the end of the take. */
  const ownSpeed = (workflow, draft) =>
    cameraSpeedOver(
      gestureAmount(ballTaken(workflow.camera, ballIn(draft.camera))),
      Number(draft.length) > 0 ? Math.round(draft.length * 4) * 4 + 1 : 0,
    );
  /** The camera chosen, as this model is asked for it: two of its settings when it reads the camera itself, words otherwise. */
  function sayCamera(workflow, draft, camera, { args, edits }) {
    if (workflow.camera.moves) {
      edits.camera = camera.move;
      if (workflow.camera.speed && cameraHasSpeed(camera.move)) edits.camera_speed = ownSpeed(workflow, draft);
    } else {
      args.camera = camera.move;
      if (cameraHasSpeed(camera.move)) args.camera_speed = camera.speed;
    }
  }
  /** (0.6.521) What the model in hand takes of the camera: a movement (true, or its own list), or an image angle. */
  const cameraKind = workflow => (workflow?.camera ? workflow.camera : etat.mode === 'image' ? 'angle' : true);
  /** Ce que le modèle en main permet, tel que la boule le lit (public/camera/geste.mjs). */
  function cameraMeans(workflow, relief = etat.mode === 'video' ? maquette.relief() : null) {
    const kind = cameraLine?.kind ?? cameraKind(workflow);
    return {
      cas: kind === 'angle' || kind === 'turn' ? 'image' : 'video',
      camera: kind,
      guide: Boolean(relief?.guide),
      pourquoi:
        etat.mode === 'video' && drafts.video.inputs.start_image?.[0]?.source && !studio.sentImage('start_image')
          ? 'Un plan de film part d’une image du projet : ce fichier ne part pas avec lui.'
          : (relief?.lacking ?? ''),
      // (Il suivrait le relief d'une image de début, et n'en a pas.)
      sansImage: etat.mode === 'video' && Boolean(fiche(workflow.family).mockup) && !drafts.video.inputs.start_image?.[0]?.source,
      modele: workflow.name,
      imageDeFin: etat.mode === 'video' && Boolean(studio.sentImage('end_image')),
    };
  }
  /**
   * (0.6.257 ; 22/12) La ligne « Caméra », sous les images, d'un modèle qui prend la caméra (workflow.camera : true pour
   * des mots du prompt, sa propre liste pour Wan 2.2 Caméra, « angle » ou « turn » pour une image : la ligne s'appelle
   * alors « Angle »). Éteinte, le modèle choisit. `kept` : réglée pour un modèle qui la prend, sous un qui ne la prend
   * pas : grisée, pourquoi, son × pour l'enlever. Rien dans une suite, ni sous une proposition d'Axolithe.
   */
  function cameraBlock(workflow, { kept = false } = {}) {
    cameraLine = null;
    if ((etat.mode === 'video' && etat.extending) || (!workflow.camera && !kept)) return null;
    const draft = drafts[etat.mode],
      // (Gardée : telle qu'elle a été réglée, un mouvement ou l'angle d'une image.)
      kind = kept ? (angleMove(draft.camera?.move)?.kind ?? true) : cameraKind(workflow),
      word = kind === 'angle' || kind === 'turn' ? 'Angle' : WORDS.camera,
      off = kept ? `${word === 'Angle' ? 'Angle gardé' : 'Caméra gardée'} : ${workflow.name} ne ${word === 'Angle' ? 'le' : 'la'} prend pas.` : '',
      held = off ? '' : locked() ? whyNot() || BUSY_HERE : '',
      block = node('section', 'neuf studio-camera-block camera-ligne' + (off ? ' is-off' : '')),
      open = greyable(button('camera-block-open', '', () => (off || held ? notice(off || held) : etat.cameraOpen ? closeCamera() : openCamera()))),
      name = node('span', 'camera-block-name');
    block.setAttribute('aria-label', word);
    name.setAttribute('aria-live', 'polite');
    // Coupé, son nom entier dans sa bulle.
    wholeWhenCut(name);
    open.append(icone(word === 'Angle' ? 'angle' : 'cam'), node('span', 'camera-block-title', word), name);
    open.disabled = Boolean(off || held);
    aiTarget(open, 'camera-move');
    let toggle = null;
    if (off) {
      toggle = button(
        'camera-block-remove',
        '',
        () => {
          setCamera(null);
          // Retirée au clavier : le focus va au réglage le plus proche au-dessus, sinon à « Créer ».
          if (toggle.matches?.(':focus-visible')) etat.refocusTo = '.studio-go, .studio-inputs button';
          render();
        },
        'x',
      );
      toggle.setAttribute('aria-label', 'Retirer');
      toggle.title = 'Retirer';
    } else {
      toggle = greyable(
        button('camera-block-switch interrupteur', '', () => {
          if (held) return notice(held);
          const draft = drafts[etat.mode],
            on = !draft.camera;
          // (Une image de face ne demande rien au modèle : la ligne ne s'allume que tournée. « Plan fixe », pour une vidéo, est demandé.)
          setCamera(on ? (draft.cameraLast ?? (kind === true || kind.moves ? { ball: ballOf(null) } : null)) : null, kind);
          if (on) return openCamera();
          // (Oubliée : rien à régler sur la boule.)
          if (!on && etat.cameraOpen) return closeCamera();
          paintCamera();
        }),
      );
      toggle.setAttribute('role', 'switch');
      toggle.setAttribute('aria-label', word === 'Angle' ? 'Angle choisi' : 'Caméra choisie');
      toggle.disabled = Boolean(held);
    }
    block.append(open, toggle);
    cameraLine = { workflow, kind, block, open, toggle, name, off, held };
    paintCamera();
    return block;
  }
  /** Ce que cette boule fait, en une ligne : les mots de la boule elle-même. */
  const dite = (boule, means) => (means.cas === 'video' ? enLigne(motsDuMouvement(gestesDits(boule)), ' + ') : enLigne(means.cas === 'prise' ? motsDuTrajet(boule.start, boule.end) : motsDeLaPlace(placer(boule).start)));
  /** Ce que dit la ligne, remis à jour sur place après un geste, et ce que la caméra sortie sait du Studio. */
  function paintCamera() {
    if (etat.table && !etat.vue) {
      const { boule: _boule, ...now } = tableNow(current()) ?? {};
      if (now.cas) etat.table.camera.mettre(now);
    }
    const line = cameraLine;
    if (!line) return;
    const draft = drafts[etat.mode],
      on = Boolean(draft.camera),
      ball = ballAs(ballIn(draft.camera ?? draft.cameraLast), line.kind),
      means = capacites(cameraMeans(line.workflow)),
      // (Avec le relief de son image, LTX 2.5 fait tous les mouvements ensemble ; en ambre quand le trajet entre dans le
      // décor ou frôle ce qu'il filme. Jamais refusé.)
      said = line.off ? { name: cameraFor(line.kind, ball, line.workflow.name).name, state: 'off', why: line.off } : maquette.camera(cameraFor(line.kind, ball, line.workflow.name), on),
      name = !on ? 'Au choix du modèle' : dite(poser(ball, means), means),
      why = line.held || line.off || (on ? said.why : '');
    setClass(line.block, 'is-on', on);
    line.name.textContent = name;
    line.name.dataset.state = on ? said.state : 'model';
    // Pourquoi, quand il y a quelque chose à savoir.
    if (why) line.open.dataset.tip = why;
    else delete line.open.dataset.tip;
    line.open.setAttribute('aria-expanded', String(etat.cameraOpen));
    if (!line.off) {
      line.toggle.setAttribute('aria-checked', String(on));
      line.toggle.title = line.held || (on ? 'Désactiver : le modèle choisit' : 'Activer');
    }
  }
  /** La caméra sort sur ce qui est à créer. */
  function openCamera() {
    etat.cameraOpen = etat.tableFocus = true;
    etat.advanced = false;
    etat.pieceOpen = null;
    render();
  }
  /** Elle rentre ; sur une prise, le formulaire revient tel qu'il était. */
  function closeCamera() {
    etat.refocusTo = etat.vue ? GESTE : '.camera-block-open';
    studio.rangerLaCamera();
    render();
  }
  /** Ce que l'écran montre : une prise cliquée, la bobine, un autre mode rangent la caméra. */
  const screenSeen = () => JSON.stringify([etat.mode, etat.screenOn, etat.watched?.id ?? '', etat.bound?.id ?? '', etat.pinned ?? '', Boolean(etat.proposal)]);
  /** L'image ou la vidéo que l'écran montre déjà pour cette prise, telle que la page l'a ; null quand il montre autre chose. */
  function mediaDessous(record) {
    const element = etat.shownMedia?.element;
    if (studio.onStage()?.id !== record.id || !element) return null;
    return element.matches?.('img') ? element : (element.querySelector?.('video') ?? null);
  }
  /** Ce qui s'en dessine : l'instant qu'on voit, ou sa vignette tant que la vidéo n'a rien lu. */
  const photoDe = (record, dessous) => {
    // (Au début sans avoir joué, la page montre sa vignette : rien d'autre n'est encore dessinable.)
    const lue = dessous && (dessous.naturalWidth > 0 || (dessous.currentTime > 0 && dessous.readyState >= dessous.HAVE_CURRENT_DATA));
    return lue ? dessous : record.outputs?.[0]?.thumbUrl || null;
  };
  const apercuDe = media => 'Aperçu de la ' + NOUVELLE[media].vers.toLowerCase();
  /** Ce que la caméra sortie doit savoir du Studio maintenant ; null : elle est rangée. */
  function tableNow(workflow) {
    if (!workflow || gpuBlocked() || !etat.cameraOpen) return null;
    const ratio = shapeOf().ratio || 16 / 9,
      format = { width: ratio, height: 1 };
    if (etat.vue) {
      if (etat.working) return null;
      const { record } = etat.vue,
        size = sizeOfRecord(record),
        dessous = mediaDessous(record);
      return {
        ...(refilming() ? { cas: 'prise', refilm: workflow.refilm } : { cas: 'image', camera: workflow.camera, modele: workflow.name }),
        key: 'prise ' + record.id,
        boule: refilming() ? bouleDe(studio.orbitState(workflow).state) : ballAs(ballIn(drafts.image.camera), workflow.camera),
        photo: photoDe(record, dessous),
        dessous: Boolean(dessous),
        format: size?.width > 0 && size?.height > 0 ? { width: size.width, height: size.height } : format,
        choisi: true,
        etiquette: apercuDe(mediaOf(record)),
        duree: clipSeconds(record.parameters ?? {}) || 5,
        apercu: studio.vignetteDeLaVue(),
      };
    }
    if (!cameraLine || cameraLine.off || cameraLine.held) return null;
    const draft = drafts[etat.mode],
      video = etat.mode === 'video',
      relief = video ? maquette.relief() : null,
      image = video ? studio.sentImage('start_image') : draft.inputs.source?.[0],
      seconds = Number(draft.length) || 5;
    return {
      ...cameraMeans(workflow, relief),
      key: etat.mode,
      boule: ballAs(ballIn(draft.camera), cameraLine.kind),
      photo: image?.preview ?? null,
      relief: relief?.data?.info ?? null,
      dessous: false,
      choisi: Boolean(draft.camera),
      etiquette: apercuDe(etat.mode),
      attente: relief?.preparing ? MAQUETTE_SAID.preparing : '',
      // (Suivre le sujet n'a pas de trajet : même avec le relief de son image, la vidéo se fait alors par les mots.)
      avis: !video || !draft.camera ? '' : relief.guide && ballIn(draft.camera).effect === 'follow' ? MAQUETTE_SAID.follow : maquette.cameraWarning(),
      format,
      // (Une image à modifier garde sa forme tant qu'aucune taille n'est choisie.)
      garde: cameraLine.kind === 'turn' && !(workflow.limits && draft.size),
      duree: seconds,
      images: Math.round(seconds * 4) * 4 + 1,
    };
  }
  /** Où l'écran met une image de cette forme : là même où il montre ses prises. */
  function placeSurLEcran(rapport) {
    const { clientWidth: width = 0, clientHeight: height = 0 } = etat.table?.camera.element ?? {},
      la = playerRoom({ width, height }, rapport);
    return { left: Math.round((width - la.width) / 2), top: Math.round((height - la.height) / 2), width: la.width, height: la.height };
  }
  /** Une autre prise à l'écran, une création qui commence : la caméra rentre avant que la colonne ne se dessine. */
  function suivreLEcran() {
    if ((etat.table && etat.table.seen !== screenSeen()) || (etat.vue && etat.working)) studio.rangerLaCamera();
  }
  /** La caméra posée sur l'écran (`ecran`) et son temps dans la barre (`barre`) quand elle est sortie, rentrée sinon. */
  function showTable({ preview, ecran, barre }, workflow) {
    const now = tableNow(workflow),
      partante = etat.table && etat.table.key !== now?.key ? etat.table.camera : null;
    if (partante) {
      // (Elle finit de rentrer sur l'écran redessiné.)
      ecran.append(partante.element);
      partante.fermer();
      etat.table = null;
    }
    setClass(preview, 'camera-est-sortie', Boolean(now));
    if (!now) {
      if (!etat.vue) etat.cameraOpen = false;
      if (cameraLine) paintCamera();
      return;
    }
    if (etat.table) etat.table.camera.mettre(now);
    else etat.table = { key: now.key, seen: screenSeen(), camera: makeCamera({ ...now, cadre: placeSurLEcran, bouton: () => $('studio-body')?.querySelector?.(GESTE)?.getBoundingClientRect() ?? null, change: tableMoved, ranger: closeCamera }) };
    // Ce qui est à créer se montre seul ; une prise reste dessous, à sa place.
    setClass(preview, 'camera-couvre', !etat.vue);
    ecran.append(etat.table.camera.element);
    if (etat.table.camera.trajet) barre.prepend(etat.table.camera.trajet);
    if (etat.vue) mediaDessous(etat.vue.record)?.pause?.();
  }
  /** Un geste sur la boule : gardé tel qu'il partira. */
  function tableMoved(boule) {
    if (refilming()) Object.assign(studio.orbitState(current()).state, camerasDe(boule));
    else if (etat.vue) setCamera({ ball: boule }, 'turn');
    else if (etat.mode === 'image' && auRepos(boule)) {
      // De face, rien n'est dit au modèle : c'est lui qui choisit.
      drafts.image.camera = drafts.image.cameraLast = null;
    } else setCamera({ ball: boule }, cameraLine?.kind);
    if (!etat.vue) paintCamera();
    studio.goable();
    if (etat.bound) studio.syncSoon();
  }

  // ---------- « Changer d'angle », parmi les gestes d'une prise
  /**
   * Son bouton, à sa place parmi les autres (`action` : output-actions.mjs) : il sort la boule, reste ivoire tant qu'elle est là, et
   * la range. Éteint avec sa raison. Un angle réglé et pas encore créé se dit dans son nom.
   */
  function gesteDeLaCamera(action, record) {
    const sortie = Boolean(etat.vue),
      garde = studio.angleGarde(record),
      pourquoi = sortie ? '' : studio.empeche(action.id),
      mot = sortie ? 'Ranger la caméra' : garde ? `${action.label} : ${dite(garde, { cas: action.id === 'refilm' ? 'prise' : 'image' })}` : action.label,
      element = greyable(node('button', `output-action output-action-${action.id} geste-camera` + (sortie ? ' is-on' : '')));
    element.type = 'button';
    element.append(icone(action.icon), node('span', '', mot));
    element.setAttribute('aria-label', mot);
    element.setAttribute('aria-pressed', String(sortie));
    element.disabled = Boolean(pourquoi);
    // (Sa raison tient en plusieurs lignes : à gauche de lui, au-dessus elle couvrait ses voisins.)
    element.dataset.tipSide = 'left';
    if (!sortie) element.title = pourquoi || action.tip;
    // (Pressé à l'instant, il est encore sous la souris : son nom ne se déplie que quand elle revient.)
    if (performance.now() - presse < DESSOUS) {
      queueMicrotask(() => element.parentNode?.classList.add('neuf-venu'));
      const partie = evenement => {
        if (element.isConnected && element.contains(evenement.target)) return;
        removeEventListener('pointermove', partie);
        element.parentNode?.classList.remove('neuf-venu');
      };
      addEventListener('pointermove', partie);
    }
    element.onclick = evenement => {
      if (element.disabled) return notice(pourquoi);
      // (Un double clic la sort, et ne la range pas aussitôt.)
      if (sortie && evenement?.detail > 1) return;
      if (evenement?.detail) presse = performance.now();
      if (sortie) closeCamera();
      else studio.takeAction(record, action.id);
    };
    // Le tenir et le tirer : la boule sort et tourne d'un seul geste.
    element.onpointerdown = evenement => {
      if (evenement.button || sortie || element.disabled) return;
      const { clientX: x, clientY: y, pointerId } = evenement,
        fini = () => {
          removeEventListener('pointermove', bouger);
          removeEventListener('pointerup', fini);
          removeEventListener('pointercancel', fini);
        },
        bouger = e => {
          if (e.pointerId !== pointerId || Math.hypot(e.clientX - x, e.clientY - y) < TIRER) return;
          fini();
          element.onclick(e);
          etat.table?.camera.tirer(evenement);
        };
      addEventListener('pointermove', bouger);
      addEventListener('pointerup', fini);
      addEventListener('pointercancel', fini);
    };
    return element;
  }
  /**
   * (22/12) An image given to Qwen-Image-Edit and an angle it makes: nothing to write, the image says what is shown.
   * Back at the front, or behind the subject, there is nothing to ask: the words are needed again.
   */
  const turnable = () =>
    etat.mode === 'image' && cameraKind(current()) === 'turn' && Boolean(drafts.image.camera && drafts.image.inputs.source?.some(item => item?.source));
  const turned = () => (turnable() ? cameraFor('turn', ballIn(drafts.image.camera), current().name).choice : null);
  return { maquette, ballIn, setCamera, sayCamera, cameraKind, cameraBlock, closeCamera, suivreLEcran, showTable, gesteDeLaCamera, turnable, turned };
}
