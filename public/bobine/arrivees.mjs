/**
 * Ce qui arrive sur la bobine en le lâchant dessus : une prise qu'on porte, un fichier de l'ordinateur. N'importe où sur
 * sa bande, c'est posé ou dit pourquoi, jamais rien ; repliée, elle s'ouvre le temps du passage. `b` : la bobine
 * (montage.mjs).
 */
import { MONTAGE_LIMITS } from '../montage-model.mjs';

// Ce que les lecteurs de la page lisent, et ce dont le serveur sait tirer un son (axolithe-media/sons.rs).
const IMAGES = /\.(png|jpe?g|webp)$/i,
  VIDEOS = /\.(mp4|webm)$/i,
  SONS = /\.(wav|mp3|flac|ogg|oga|opus|m4a|aac|mp4|webm|mov|mkv)$/i;
const POSABLES = 'une image (PNG, JPEG, WebP), une vidéo (MP4, WebM) ou un son (MP3, WAV, FLAC, OGG, M4A…)';

export function setupArrivees(b) {
  // Le fichier de l'ordinateur en cours d'import : son nom.
  let enImport = null,
    // Un glissé au-dessus de la bobine : la bobine d'avant lui, et son ouverture (studio/bords.mjs), à replier s'il repart sans rien poser.
    passage = null;

  const bande = element => element?.closest?.('.montage-timeline') ?? null;
  const deLOrdinateur = event => [...(event.dataTransfer?.types ?? [])].includes('Files');
  const porte = event => Boolean(b.carried || b.porteRefusee) || deLOrdinateur(event);

  /** Le passage fini : ce qui a été posé (ou s'importe) la laisse ouverte, sinon elle se replie. */
  function finirLePassage() {
    passage?.ouverture?.finir(b.montage !== passage.avant || Boolean(enImport));
    passage = null;
  }

  /** Les gestes de la page de la bobine `root` : ce que ni une piste ni un plan ne prennent de sa bande. */
  function brancher(root) {
    root.ondragenter = root.ondragover = event => {
      if (!bande(event.target) || !porte(event)) return;
      passage ??= { avant: b.montage, ouverture: b.entrouvrir() };
      if (event.defaultPrevented) return;
      event.preventDefault?.();
      if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy';
    };
    root.ondragleave = event => {
      if (!passage) return;
      // (Sans élément d'arrivée, ce qui est sous le pointeur le dit.)
      const vers = event.relatedTarget ?? b.page?.document?.elementFromPoint?.(event.clientX, event.clientY);
      if (!bande(vers)) finirLePassage();
    };
    root.ondrop = event => {
      if (!bande(event.target) || !porte(event)) return;
      if (!event.defaultPrevented) lacher(event);
      finirLePassage();
    };
    // (Avant ses pistes : pendant qu'elle s'ouvre, elles passent sous la main sans qu'aucune soit visée. Au bout de la bobine.)
    root.addEventListener?.(
      'drop',
      event => {
        if (!b.carried || !passage?.ouverture?.enRoute()) return;
        event.preventDefault();
        event.stopPropagation();
        poserLaPrise();
        finirLePassage();
      },
      true,
    );
  }

  /** La prise qu'on porte est posée : à `at` secondes, sinon au bout de la bobine. */
  function poserLaPrise(at) {
    const record = b.carried;
    b.carried = null;
    b.uncarry();
    b.lay(record, at === undefined ? {} : { at });
  }

  /** Lâché sur la règle, la barre de titre, ou une piste d'un autre genre : posé à son heure, sinon à la fin. */
  function lacher(event) {
    event.preventDefault?.();
    const repere = event.target.closest?.('.montage-lane, .montage-ruler'),
      at = repere ? Math.round(b.timeAt(event, repere) * 100) / 100 : undefined;
    if (!b.carried) {
      if (b.porteRefusee) return void b.notice(b.porteRefusee);
      return void recevoir([...(event.dataTransfer?.files ?? [])], at, event.target.closest?.('.montage-track')?.dataset.track);
    }
    poserLaPrise(at);
  }

  /**
   * Un fichier de l'ordinateur lâché à `at` secondes (sans heure : à la fin) sur la piste `piste`. Une image, une vidéo :
   * une prise du projet, puis posée. Un son, ou une vidéo sur la piste Audio : son son, copié à côté des bobines
   * (0.6.517), sans prise. Tout autre fichier est refusé avec sa raison. Repliée et ouverte par ce glissé même, la
   * piste sous le pointeur n'a pas été visée : repliée, sa ligne de titre est là où l'Audio apparaît.
   */
  async function recevoir(files, at, piste = 'plans') {
    const why = enImport ? `« ${enImport} » est en cours d’import : attendez sa fin.` : b.refusal();
    if (why) return void b.notice(why);
    if (files.length !== 1) return void b.notice('Déposez un seul fichier à la fois sur la bobine.');
    const [file] = files,
      nom = file.name ?? '',
      type = file.type ?? '',
      audio = piste.startsWith('audio') && !passage?.ouverture,
      son = type.startsWith('audio/') || (!type && SONS.test(nom)),
      video = type.startsWith('video/') || (!type && VIDEOS.test(nom));
    if (son || (audio && video)) {
      if (!SONS.test(nom)) return void b.notice(`« ${nom} » n’est pas posé : la bobine prend ${POSABLES}.`);
      return importer(file, () => importerLeSon(file, at ?? 0));
    }
    if (audio) return void b.notice('Déposez un son (MP3, WAV, FLAC, OGG, M4A…) ou une vidéo dont le son sera gardé.');
    const image = type.startsWith('image/') ? /^image\/(png|jpeg|webp)$/.test(type) : !type && IMAGES.test(nom);
    if (!image && !(video && VIDEOS.test(nom))) return void b.notice(`« ${nom} » n’est pas posé : la bobine prend ${POSABLES}.`);
    return importer(file, async () => ({ record: await b.importFile(video ? file : await enPng(file)), at }));
  }

  /** Une image WebP redite en PNG : le serveur garde une image en PNG ou en JPEG. */
  async function enPng(file) {
    if (file.type !== 'image/webp') return file;
    const image = await createImageBitmap(file),
      toile = new OffscreenCanvas(image.width, image.height);
    toile.getContext('2d').drawImage(image, 0, 0);
    return new File([await toile.convertToBlob({ type: 'image/png' })], file.name.replace(/\.webp$/i, '.png'), { type: 'image/png' });
  }

  async function importerLeSon(file, at) {
    if (b.montage.sounds.length >= MONTAGE_LIMITS.sounds) return void b.notice('Cette bobine est pleine.');
    const sound = await (
      await b.api('montages/import-sound', file, {
        raw: true,
        headers: { 'Content-Type': file.type || 'application/octet-stream', 'X-Sound-Name': encodeURIComponent(file.name) },
      })
    ).json();
    return { record: b.knowSound(sound), at: Math.round(at * 10) / 10, seul: sound.name };
  }

  /**
   * `lire` rend ce qui se pose ({ record, at }), dit dans le fil tant qu'il se lit. Il va dans la bobine où il a été
   * lâché : une autre ouverte entre-temps n'en reçoit rien, c'est dit.
   */
  async function importer(file, lire) {
    const into = b.montage.id,
      effacer = b.annoncer(`Import de « ${file.name} »…`);
    enImport = file.name;
    try {
      const lu = await lire();
      effacer();
      if (!lu) return;
      if (b.montage.id !== into)
        return void b.notice(
          `« ${lu.seul ?? file.name} » n’est posé dans aucune bobine : une autre a été ouverte entre-temps.`,
        );
      b.lay(lu.record, lu.at === undefined ? {} : { at: lu.at });
    } catch (error) {
      effacer();
      b.notice(`« ${file.name} » n’a pas pu être importé : ${error.message}`);
    } finally {
      enImport = null;
    }
  }

  return { brancher, recevoir, finirLePassage };
}
