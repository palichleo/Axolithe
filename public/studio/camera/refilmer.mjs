/**
 * Une prise vue d'ailleurs : la caméra sortie sur elle, la colonne de gauche montre d'où l'on part et ce qui sera créé. Une image
 * est refaite par le modèle qui la tourne, une vidéo refilmée par le sien. Le formulaire est mis de côté pendant ce temps, et revient
 * tel qu'il était ; l'angle réglé reste à la prise.
 */
import { ballOf } from '../../camera-gesture.mjs';
import { orbitBounds, orbitDraft, orbitRefusal, refilmSaid, refilmSizes, refilmStart } from '../../camera-orbit.mjs';
import { auRepos, bouge, bouleDe, camerasDe, capacites, placer, refus } from '../../camera/geste.mjs';
import { icone } from '../../composants/noeud.mjs';
import { restrictedOf } from '../../model-licenses.mjs';
import { fiche, orList } from '../../fiches.mjs';
import { clipSeconds } from '../../take-length.mjs';
import { NOUVELLE, TOURNEZ } from '../mots.mjs';
import { mediaOf, sizeKey } from '../valeurs.mjs';

// Les prises dont on garde l'angle réglé et pas encore créé.
const GARDEES = 40;
/** Le modèle derrière cette action : celui dont sa fiche emprunte le moteur. */
const modeleDe = workflow => fiche(fiche(workflow.family).module).model?.name ?? workflow.name;

export function refilmer(studio) {
  const {
    etat, $, node, drafts, barLine, render, current, choose, textarea, aiTarget, modeleQui, takesImages, load, refilming, creationInput,
  } = studio;
  /** L'angle de chaque prise, par son identifiant : `{ boule, taille, demande }`. */
  const angles = new Map();
  // La vignette de la nouvelle prise, que la caméra dessine en même temps que l'écran.
  let apercu = null;

  /** Ce que tient l'outil du modèle en main, et son réglage, `{ mode, fixed, start, end, size }`, toujours dans ses bornes. */
  function orbitState(workflow) {
    const bounds = orbitBounds(workflow?.refilm),
      draft = drafts.video;
    draft.orbit = Object.assign(draft.orbit ?? {}, orbitDraft(draft.orbit ?? camerasDe(null), bounds));
    return { bounds, state: draft.orbit };
  }
  /** La boule de la prise en main. */
  const bouleDeLaPrise = () => (refilming() ? bouleDe(orbitState(current()).state) : placer(drafts.image.camera?.ball));
  /** Pourquoi la nouvelle prise ne part pas : la caméra n'a pas bougé, ou le modèle ne fait pas cet angle ; '' quand elle part. */
  function vueRefusee(workflow = current()) {
    const boule = bouleDeLaPrise();
    if (auRepos(boule) && !bouge(boule)) return TOURNEZ;
    if (!refilming()) return refus(boule, capacites({ cas: 'image', camera: workflow.camera, modele: workflow.name }));
    const { bounds, state } = orbitState(workflow);
    return orbitRefusal(state, bounds);
  }
  /**
   * La taille à laquelle le clip est refilmé : celles de son format jusqu'à la sienne, et celle qui est choisie, gardée avec
   * l'angle. Un autre clip part de la plus grande que cet ordinateur refait sans être long (refilmStart).
   */
  function refilmChoice(workflow) {
    const { bounds, state } = orbitState(workflow),
      output = etat.extending?.outputs?.[0] ?? {},
      made = etat.extending?.parameters ?? {},
      seconds = clipSeconds(made),
      sizes = refilmSizes({ width: output.width ?? made.width, height: output.height ?? made.height }, bounds);
    if (!sizes.some(size => sizeKey(size) === state.size)) {
      const start = refilmStart(sizes, seconds, bounds);
      state.size = start ? sizeKey(start) : '';
    }
    return { bounds, state, sizes, seconds, size: sizes.find(size => sizeKey(size) === state.size) ?? null };
  }
  /** Sa barre « Résolution », et le temps que cet ordinateur y mettra. Un avis seulement : toute taille se fait. */
  function resolution(workflow) {
    const choice = refilmChoice(workflow),
      { sizes, state } = choice;
    if (!sizes.length) return [];
    const said = node('p', 'studio-refilm-said'),
      tell = () => {
        const now = refilmSaid(sizes.find(size => sizeKey(size) === state.size), sizes, choice.seconds, choice.bounds);
        said.textContent = now.text;
        said.hidden = !now.text;
        said.dataset.warn = String(now.warn);
      },
      line = barLine('Résolution', {
        key: 'refilm-size',
        count: sizes.length,
        index: Math.max(
          0,
          sizes.findIndex(size => sizeKey(size) === state.size),
        ),
        share: place => (sizes.length > 1 ? place / (sizes.length - 1) : 1),
        text: place => `${sizes[place].width} × ${sizes[place].height}`,
        onInput: place => {
          state.size = sizeKey(sizes[place]);
          tell();
        },
        notches: true,
      });
    line.className += ' studio-refilm-size';
    line.title = 'La vidéo est ramenée à cette taille avant d’être refilmée. Plus grand : plus long.';
    said.setAttribute('role', 'status');
    tell();
    return [line, said];
  }

  // ---------- la colonne
  /** « Prise 4 », ou « La prise » pour un fichier qui n'a pas de numéro. */
  const nomDe = record => {
    const take = record.outputs?.[0]?.take;
    return Number.isInteger(take) ? 'Prise ' + take : 'La prise';
  };
  /**
   * La colonne d'une prise vue d'ailleurs, à la place du formulaire : le modèle, ce qui change dans une image (facultatif), puis la
   * prise, une flèche et la nouvelle ; `dessous` : ce qui se règle sous « Créer », la taille d'une vidéo et son temps.
   */
  function colonneDeLaVue(workflow) {
    const { record } = etat.vue,
      media = mediaOf(record),
      output = record.outputs?.[0] ?? {},
      adresse = output.thumbUrl || (media === 'image' ? output.originalUrl : ''),
      // (Une vidéo que rien n'a encore montrée n'a pas sa petite image : la première de son film.)
      photo = adresse || media === 'image' ? Object.assign(node('img'), { alt: nomDe(record), draggable: false }) : Object.assign(node('video'), { muted: true, preload: 'metadata', src: output.originalUrl ?? '' }),
      titre = node('div', 'studio-create-line vue-titre'),
      passage = node('div', 'vue-passage');
    apercu = node('canvas');
    apercu.setAttribute('role', 'img');
    apercu.setAttribute('aria-label', NOUVELLE[media].vers);
    if (adresse) photo.src = adresse;
    titre.append(node('b', '', 'Changer d’angle'), node('span', '', modeleDe(workflow)));
    passage.append(photo, icone('vers'), apercu);
    return { dessus: [titre, ...(media === 'image' ? ceQuiChange() : []), passage], dessous: media === 'video' ? resolution(workflow) : [] };
  }
  /** Facultatif : la caméra seule suffit (demande.mjs, `turned`). */
  function ceQuiChange() {
    const nomme = node('label', 'sr-only', 'Ce qui change'),
      demande = textarea(drafts.image.prompt, 3, 'Ce qui change (facultatif)…', value => (drafts.image.prompt = value));
    nomme.htmlFor = demande.id = 'studio-prompt';
    demande.className = 'vue-demande';
    demande.maxLength = 4000;
    return [nomme, aiTarget(demande, 'prompt')];
  }
  const vignetteDeLaVue = () => (etat.vue ? apercu : null);

  // ---------- y entrer, en sortir
  /** Celui qui montre une image d'un autre côté, quand il y en a un ici. */
  const turner = () => modeleQui('image', item => item.camera === 'turn' && takesImages(item, 'source'));
  /** Pourquoi aucune vidéo ne se refilme ici, '' quand l'une le peut. */
  function sansRefilmeur() {
    const liste = etat.info?.tools?.refilm_video ?? [];
    if (liste.some(item => !item.unavailable && !item.missing)) return '';
    const absents = liste.filter(item => item.missing);
    if (!absents.length) return liste[0]?.unavailable || 'Aucun modèle ne sait changer l’angle d’une vidéo.';
    const noms = orList([...new Set(absents.map(modeleDe))]);
    // (Dit tel quel, sans pousser à le prendre : notes/juridique/RAPPORT.md, partie 7.)
    return absents.every(item => restrictedOf(item.missing.files).length)
      ? `Aucun des modèles libres d’Axolithe ne refilme une vidéo. ${noms} le fait, avec une licence à conditions. Il est dans Paramètres › Création.`
      : `Aucun modèle de cet ordinateur ne refilme une vidéo. ${noms} le fait.`;
  }
  /** L'angle gardé d'une prise, en boule ; null si elle n'en a pas. */
  const angleGarde = record => {
    const boule = angles.get(record?.id)?.boule;
    return boule && !(auRepos(boule) && !bouge(boule)) ? boule : null;
  };
  /** Ce que la prise en main garde : son angle, et sa taille ou ce qui change. */
  const angleDeLaVue = () => (refilming() ? { boule: bouleDeLaPrise(), taille: drafts.video.orbit.size } : { boule: bouleDeLaPrise(), demande: drafts.image.prompt });
  function garderLAngle({ id }, garde) {
    angles.delete(id);
    angles.set(id, garde);
    if (angles.size > GARDEES) angles.delete(angles.keys().next().value);
  }
  /** Le formulaire revient tel qu'il était, l'angle reste à la prise. Rien n'est dessiné. */
  function rangerLaCamera() {
    etat.cameraOpen = false;
    const { vue } = etat;
    if (!vue) return;
    garderLAngle(vue.record, angleDeLaVue());
    etat.vue = apercu = null;
    studio.asItWas(vue.avant);
  }
  /**
   * La caméra sort sur cette prise (« Changer d'angle », d'où qu'il vienne) : elle reste à l'écran, la colonne passe
   * à la nouvelle. `pied` : où était « Créer », pour qu'il ne bouge pas. `demande` : celle du Chat qui l'ouvre, `{ boule, taille, signal,
   * creer(args) }` ; son angle est déjà réglé, et « Créer » lui répond tant qu'elle attend.
   */
  function voirDAilleurs(record, demande = null) {
    const garde = demande ?? angles.get(record.id),
      avant = studio.asItIs(),
      media = mediaOf(record);
    Object.assign(etat, { mode: media, extending: null, finishing: null, animated: null, pieceOpen: null, advanced: false, failure: '' });
    if (media === 'video') {
      etat.extending = record;
      drafts.video.orbit = { ...camerasDe(garde?.boule ?? null), size: garde?.taille ?? '' };
    } else {
      const model = turner();
      if (current()?.id !== model.id) choose(model.id);
      const boule = ballOf(garde?.boule ?? null);
      Object.assign(drafts.image, {
        prompt: garde?.demande ?? '',
        inputs: { source: [creationInput(record)] },
        // (Sa taille : celle de l'image. Aucune case de l'autre demande.)
        size: null,
        boxes: [],
        layout: false,
        seed: '',
      });
      studio.setCamera({ ball: boule }, 'turn');
    }
    etat.vue = { record, avant, pied: piedDuBouton(), demande };
    // (Répondue ailleurs, le Studio reste sur la prise : son bouton crée alors comme d'habitude.)
    demande?.signal.addEventListener('abort', () => etat.vue?.demande === demande && !etat.working && render(), { once: true });
    etat.watched = record;
    etat.cameraOpen = etat.tableFocus = true;
    render();
    // Après une prise refilmée ici, ses outils se relisent : le temps qu'elle a pris se dit sous la taille.
    if (etat.toolsStale && media === 'video')
      void load()
        .then(() => etat.vue?.record === record && !etat.working && render())
        .catch(() => {});
  }
  /** Du bas de « Créer » au bas de la colonne, tel que c'est dessiné. */
  function piedDuBouton() {
    const go = $('studio-body')?.querySelector?.('.studio-go'),
      colonne = go?.closest?.('.colonne');
    if (!go?.getBoundingClientRect || !colonne) return 0;
    return Math.max(0, Math.round(colonne.getBoundingClientRect().bottom - go.getBoundingClientRect().bottom));
  }
  /** La demande du Chat à laquelle « Créer » répond, tant qu'elle attend. */
  const demandeDeLaVue = () => (etat.vue?.demande && !etat.vue.demande.signal.aborted ? etat.vue.demande : null);
  /** Le mot du bouton, et sa bulle quand il est allumé. */
  const motDeLaVue = () => {
    const nom = nomDe(etat.vue.record).toLowerCase();
    return { mot: NOUVELLE[mediaOf(etat.vue.record)].mot, bulle: `Une nouvelle prise, à côté de ${nom === 'la prise' ? nom : 'la ' + nom}` };
  };
  return {
    orbitState, refilmChoice, vueRefusee, colonneDeLaVue, vignetteDeLaVue, turner, sansRefilmeur, angleGarde, angleDeLaVue, garderLAngle, rangerLaCamera,
    voirDAilleurs, demandeDeLaVue, motDeLaVue,
  };
}
