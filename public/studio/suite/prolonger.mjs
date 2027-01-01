/**
 * Ce qui part d’une prise : une suite, une vidéo, un objet, une image à modifier.
 */
import { FORMATS, formatsFor, nearestFormat } from '../../formats.mjs';
import { layoutCaption } from '../../layout-boxes.mjs';
import { PIECE_WORDS as WORDS } from '../../pieces.mjs';
import { flightStart, fly } from '../glisser.mjs';
import { BUSY_HERE, PROPOSE, ROLES } from '../mots.mjs';
import { mediaOf } from '../valeurs.mjs';
import { dureeDite } from '../../durees.mjs';
import { fiche } from '../../fiches.mjs';

export function prolonger(studio) {
  const {
    etat, $, node, icon, notice, onAnimate, lengthOfRecord, numberOf, button, toggleWindow, locked,
    pieceWindow, openPiece, modeleQui, takesImages, setMode, current, choose, leaveLook, whyNot, fill,
    drafts, creationInput, followFormat, render, exclusiveWith, answering,
  } = studio;
  /** « 5 » ; « 5 (Le renard) » pour une prise d'un autre projet. */
  const numeroDe = (record, take) => take + (studio.montage.projetDe(record) ? ' (' + studio.montage.projetDe(record) + ')' : '');
  /** (0.6.207) What a creation is, in a few signs: a take by its number and its length, a file by its name. */
  function saidOfRecord(record) {
    const take = record.outputs?.[0]?.take,
      media = mediaOf(record),
      length = media === 'video' ? lengthOfRecord(record, false) : null;
    if (!Number.isInteger(take) && !etat.runs.some(item => item.id === record.id)) return record.name || { video: 'Vidéo', image: 'Image' }[media] || 'Son';
    return 'PRISE ' + (Number.isInteger(take) ? numeroDe(record, take) : numberOf(record)) + ' · ' + (length ? dureeDite(length) : { video: 'VIDÉO', image: 'IMAGE' }[media] ?? 'SON');
  }
  /**
   * (0.6.207, captures 98 and 98b; his answers 3 and 4 of 21/11) The clip a continuation goes on from, the first
   * piece of its plateau, « À prolonger », in the place of the start of a new video: its picture, its word; a
   * click opens its window (what it continues, what is read with it, « Retirer »), × leaves the continuation.
   * A banner above the prompt before (« Suite de la prise 5 : … », « Annuler »). It is the `source` of its
   * model: nothing is dropped on it, and no file is chosen for it (a continuation begins on a take).
   */
  function prolongPiece(workflow, record) {
    const output = record.outputs?.[0] ?? {},
      said = WORDS.prolong + ' · ' + saidOfRecord(record),
      opened = etat.pieceOpen?.role === 'source' && etat.pieceOpen.index === 0,
      tile = node('div', 'studio-slot is-filled'),
      pick = button('studio-slot-pick', '', () => toggleWindow('source', 0)),
      preview = node('img'),
      mark = node('span', 'studio-slot-badge'),
      piece = node('div', 'studio-piece cadre-entree studio-prolong' + (opened ? ' is-open' : '')),
      word = node('span', 'studio-piece-word', WORDS.prolong);
    tile.dataset.slot = 'source-0';
    pick.title = said;
    pick.setAttribute('aria-label', said);
    pick.setAttribute('aria-haspopup', 'dialog');
    pick.setAttribute('aria-expanded', String(opened));
    pick.disabled = locked();
    // (0.6.261) Tested before it is given: an empty `src` reads as the address of the page.
    const seen = output.thumbUrl || output.originalUrl || '';
    if (seen) preview.src = seen;
    preview.alt = '';
    preview.draggable = false;
    mark.setAttribute('aria-hidden', 'true');
    mark.append(icon('avance'));
    pick.append(seen ? preview : icon('anime'), mark);
    tile.append(pick);
    const remove = button('studio-slot-remove', '', leaveProlong, 'x');
    remove.setAttribute('aria-label', 'Retirer la vidéo à prolonger');
    remove.title = 'Retirer';
    tile.append(remove);
    word.setAttribute('aria-hidden', 'true');
    piece.append(tile, word);
    if (opened) {
      // (0.6.198) The clip by the number of its take, as the Bobine says it; a clip of the disk, « la vidéo ».
      const take = output.take,
        what = (layoutCaption(record.prompt) || record.name || '').slice(0, 90),
        pane = pieceWindow(workflow, {
          role: 'source',
          index: 0,
          label: 'À prolonger',
          media: 'video',
          said: saidOfRecord(record),
          about: 'Suite de ' + (Number.isInteger(take) ? 'la prise ' + numeroDe(record, take) : 'la vidéo') + (what ? ' : ' + what : ''),
          change: false,
          foot: { text: 'Retirer', run: leaveProlong },
        }),
        focus = etat.pieceFocus;
      etat.pieceFocus = false;
      piece.append(pane);
      globalThis.queueMicrotask?.(() => {
        if (!pane.isConnected || !etat.pieceOpen) return;
        openPiece(pane, pick);
        if (focus) (pane.querySelector?.('input, select, textarea') ?? pane.querySelector?.('button:enabled'))?.focus?.();
      });
    }
    return piece;
  }
  /** Une suite a son texte, vide d'abord : celui de la page, d'une autre prise, est mis de côté avec elle. */
  function entrerDansLaSuite(record) {
    const draft = drafts.video,
      tenu = draft.avantLaSuite,
      garde = tenu && tenu.de === etat.extending?.id ? tenu : { prompt: draft.prompt, before: draft.before };
    Object.assign(draft, { prompt: '', before: null, avantLaSuite: { ...garde, de: record.id } });
    etat.extending = record;
  }
  /** Quittée sans être faite : ce qu'on y a écrit (`suite`) reste, et « Revenir à mon texte » rend celui de la `page` ; rien d'écrit, il revient. */
  const sansElle = (suite, page) =>
    suite.prompt.trim() ? { prompt: suite.prompt, before: suite.before ?? (page.prompt.trim() ? page.prompt : null) } : { prompt: page.prompt, before: page.before };
  /** La suite est quittée. `faite` : elle est créée, la page retrouve son texte. Rien n'est dessiné. */
  function quitterLaSuite({ faite = false } = {}) {
    const suite = etat.extending,
      draft = drafts.video,
      tenu = draft.avantLaSuite;
    etat.extending = null;
    if (!suite || tenu?.de !== suite.id) return;
    Object.assign(draft, sansElle(faite ? { prompt: '' } : draft, tenu), { avantLaSuite: null });
  }
  /** Des brouillons gardés pour un redémarrage (studio.mjs, `garder`) : une suite ouverte n'y revient pas, ses deux textes si. */
  const gardesSansSuite = siens => {
    const { video } = siens;
    return video.avantLaSuite ? { ...siens, video: { ...video, ...sansElle(video, video.avantLaSuite), avantLaSuite: null } } : siens;
  };
  /** A continuation left, by its × and by « Retirer »: a new video. */
  function leaveProlong() {
    quitterLaSuite();
    etat.pieceOpen = null;
    render();
  }
  /** Celui avec lequel « Modifier » part d'une image. */
  const editor = () => modeleQui('image', item => takesImages(item, 'source'));
  // Agrandie (Real-ESRGAN) or interpolée (RIFE): made from a clip too (its « source_video »), but the
  // whole clip again, not its continuation (17/11: they were said « ↳ SUITE », their length « + »).
  // (0.6.256) An image agrandie too (SeedVR2, Real-ESRGAN): made from its « source_image ».
  const TRANSFORMED = { upscale: 'AGRANDIE', interpolate: 'INTERPOLÉE' };
  const transformOf = record => fiche(record.parameters?.pipeline).tasks?.map(task => TRANSFORMED[task]).find(Boolean) ?? null;
  /** The clip a continuation goes on from; none for anything else. */
  const sourceOf = record =>
    transformOf(record) ? undefined : record.parameters?.references?.find(ref => ref.role === 'source_video')?.output_id;
  /**
   * « Modifier »: the image is the one to modify of the next image. The model in hand may take none
   * (MOSS Image) while another does (Krea 2): that one is then chosen, as « Animer » chooses its
   * video model; left in hand, the image went into a slot no one saw and nothing happened.
   */
  function editImage(record) {
    const model = editor();
    setMode('image');
    if (current()?.id !== model.id) choose(model.id);
    putCreation(record, 'source', 0);
    $('studio-view')?.scrollTo?.({ top: 0, behavior: 'smooth' });
  }
  /**
   * (0.6.555, capture 1f) « En objet 3D »: the image in the case of the page Objet 3D, which opens; « Générer » there
   * makes the object. Its model is the first of that page (TRELLIS), greyed with why when it cannot run here.
   */
  function objectFrom(record) {
    leaveLook();
    setMode('object');
    putCreation(record, 'source', 0);
    $('studio-view')?.scrollTo?.({ top: 0, behavior: 'smooth' });
  }
  /** (0.6.566) The image of the object, dropped on the screen of the page Objet 3D: a take of the Sortie or a file. */
  function objectImage({ record = null, file = null }) {
    if (etat.working) return notice(whyNot() || BUSY_HERE);
    if (etat.proposal) return notice(PROPOSE);
    if (record) return putCreation(record, 'source', 0);
    void fill('source', 0, file);
  }
  /** A creation of the Sortie (of any conversation of the project) in a slot of the mode shown. */
  function putCreation(record, role, index = 0) {
    studio.avecLImage(() => ((drafts[etat.mode].inputs[role] ??= [])[index] = creationInput(record)));
    etat.failure = '';
    followFormat(role);
    render();
  }
  /**
   * The video model « Animer » starts from a picture with. (0.6.256, lot 4, captures A07 and A08) Always as its start image
   * (« Début »): among its references before (Sujet), the video did not start from it.
   */
  const animator = () => modeleQui('video', item => takesImages(item, 'start_image'));
  /**
   * « Animer » (7 bis 11): the picture goes to a video model that starts from an image, as its start image,
   * in place of the one there. (0.6.256) The page Vidéo opens with it: on its screen at half its light, « DÉBUT » at
   * its top left (animatedStart), the format its own (greyed meanwhile, why said), « × 1 » again, the cursor in the
   * prompt, « Décrivez le mouvement… » when it is empty; the picture flies from the screen to its case. Not while a
   * proposal of Axolithe waits.
   */
  function animateImage(record, frame = null) {
    const video = animator();
    // Les fichiers déposés et les modèles de chat sans vision gardent le départ manuel.
    if (!frame && onAnimate(record)) return;
    const draft = drafts.video;
    // Where it flies from: the picture of the screen (the take of Image), before Vidéo is drawn.
    const from = flightStart();
    setMode('video');
    quitterLaSuite();
    etat.tries = 1;
    if (current()?.id !== video.id) choose(video.id);
    // (Read in Vidéo: the inputs of its draft.)
    const clash = exclusiveWith(video, 'start_image');
    if (clash.length) return notice(`Ne se combine pas avec : ${clash.map(other => ROLES[other]).join(', ')}`);
    etat.animated = record.id;
    // (0.6.261) Its format, or the nearest one the model makes (1280 × 800: 3:2), never the one of before: kept, a
    // picture in landscape was animated in 9:16, its format greyed « Le format suit l’image de début. ».
    const input = creationInput(record),
      made = formatsFor(video.limits ?? {}, video.family),
      format = input.width && input.height ? nearestFormat(input.width, input.height, made.length ? made : FORMATS) : null;
    // Its format, whatever was chosen before: the video starts from the picture.
    if (format) Object.assign(draft, { format: format.id, size: null, formatChosen: false });
    (draft.inputs.start_image ??= [])[0] = frame ? { ...input, source: { ...input.source, frame } } : input;
    etat.failure = '';
    render();
    $('studio-view')?.scrollTo?.({ top: 0, behavior: 'smooth' });
    fly(from, input.preview);
    globalThis.queueMicrotask?.(() => globalThis.document?.querySelector?.('#studio-prompt')?.focus?.({ preventScroll: true }));
  }
  /**
   * (0.6.256) The start image « Animer » put, while it is still the one of Vidéo: shown on its screen. (0.6.261) A
   * file of the computer put on the screen too (kept as a reference: its source is the reference, resourceRecord).
   */
  function animatedStart() {
    if (!etat.animated || etat.mode !== 'video' || etat.working || etat.extending || answering()) return null;
    const start = drafts.video.inputs.start_image?.[0],
      from = start?.source,
      same = from?.resource !== undefined ? 'file:' + from.resource === etat.animated : from?.output === etat.animated;
    return same && start.preview ? start : null;
  }
  /** Un modèle de cet ordinateur prolonge une vidéo. */
  const prolonge = () => (etat.info?.tools?.extend_video ?? []).some(item => !item.unavailable && !item.missing);
  /** « Prolonger » : la suite d'une vidéo, dans Vidéo d'où qu'on la demande. */
  function extendTake(record) {
    // Aucun modèle d'ici ne prolonge : celui qui anime une image repart de la dernière.
    if (!prolonge()) return animateImage(record, 'last');
    if (etat.mode !== 'video') setMode('video');
    // (La même, reprise : ce qu'on y écrivait reste.)
    if (etat.extending?.id !== record.id) entrerDansLaSuite(record);
    etat.failure = '';
    render();
    $('studio-view')?.scrollTo?.({ top: 0, behavior: 'smooth' });
  }
  return {
    saidOfRecord, prolongPiece, editor, transformOf, sourceOf, editImage, objectFrom, objectImage, putCreation,
    animator, animateImage, animatedStart, extendTake, quitterLaSuite, gardesSansSuite, prolonge,
  };
}
