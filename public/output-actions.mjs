/**
 * The actions under the screen of the Studio, on the take it shows (a creation of the Chat has its own:
 * chat/creations/gestes.mjs; the window of a take too: media-window.mjs):
 * - image: Modifier · Changer d’angle · Upscale · Animer · Objet 3D;
 * - video: Prolonger · Changer d’angle (0.6.240) · Upscale · Interpoler.
 * Icons (claude_design/icones-actions: their drawing and the words under the pointer, which are
 * their name for screen readers too). One that no active workflow can do is greyed, with the reason
 * under its words.
 * (0.6.198) The reason says « modèle » and « agrandir », as the rest of the application (« Aucun
 * workflow d’upscale image actif » before).
 */
export const ACTIONS = [
  {
    id: 'extend',
    verb: 'extend_video',
    label: 'Prolonger',
    // (0.6.612) The phrases of the window of a take (planche Vidéo), the same everywhere.
    tip: 'Prolonger : créer la suite de cette vidéo',
    icon: 'prol',
    media: ['video'],
    missing: () => 'Aucun modèle ne sait prolonger une vidéo.',
  },
  {
    id: 'refilm',
    verb: 'refilm_video',
    label: 'Changer d’angle',
    tip: 'Changer d’angle : la même scène, vue d’un autre angle',
    icon: 'cam',
    media: ['video'],
    missing: () => 'Aucun modèle ne sait changer l’angle d’une vidéo.',
  },
  {
    // (22/12/2026) Repartir de cette image, avec un modèle qui retouche.
    id: 'edit',
    label: 'Modifier',
    tip: 'Modifier : repartir de cette image',
    icon: 'ecrit',
    media: ['image'],
  },
  {
    // (0.6.600, his choice 13 of 04/12) An image seen from elsewhere: the page Image with Qwen Image Edit, the image to
    // modify and the camera open. Greyed with why when no model turns the view here (`refuse` of the Studio).
    id: 'reangle',
    label: 'Changer d’angle',
    tip: 'Changer d’angle : la même image, vue d’un autre angle',
    icon: 'cam',
    media: ['image'],
  },
  {
    id: 'upscale',
    verb: 'upscale',
    // (0.6.612) « Agrandir et affiner » is « Upscale » everywhere (his word of 05/12).
    label: 'Upscale',
    // (0.6.868, maquette « lecteur V7 ») « Upscale » in the column of the player too (« Agrandir » before).
    tip: 'Upscale : agrandir et affiner les détails',
    icon: 'upsc',
    media: ['image', 'video'],
    // (Fait dès le clic : le Studio montre avant ce que cela donnera.)
    direct: true,
    missing: media => `Aucun modèle ne sait agrandir ${media === 'video' ? 'une vidéo' : 'une image'}.`,
  },
  {
    id: 'interpolate',
    verb: 'interpolate',
    label: 'Interpoler',
    tip: 'Interpoler : un mouvement plus fluide, avec plus d’images',
    icon: 'fluid',
    media: ['video'],
    direct: true,
    missing: () => 'Aucun modèle d’interpolation actif.',
  },
  {
    id: 'animate',
    verb: 'animate',
    label: 'Animer',
    tip: 'Animer : une vidéo qui part de cette prise',
    icon: 'animer',
    media: ['image'],
    missing: () => 'Aucun modèle vidéo ne part d’une image.',
  },
  {
    // (0.6.555, capture 1f) An object in 3D made of this image: the page Objet 3D opened with it in its case.
    id: 'object',
    verb: 'create_object',
    label: 'Objet 3D',
    tip: 'En objet 3D : un objet à tourner, fait de cette image',
    icon: 'objet',
    media: ['image'],
    missing: () => 'Aucun modèle ne fait d’objet 3D ici.',
  },
];
/** (0.6.198) The words of each action under the pointer, by its id: the menus of the Studio say them too, and « Ouvrir ». */
export const ACTION_TIPS = {
  details: 'Ouvrir : l’original, ses paramètres, Télécharger',
  ...Object.fromEntries(ACTIONS.map(action => [action.id, action.tip])),
};
const CACHE_MS = 5000;
/** Entrer sur un bouton et en sortir, à la souris comme au clavier. */
export const SURVOLS = [['pointerenter', true], ['pointerleave', false], ['focus', true], ['blur', false]];
/** The words of an action under the pointer; greyed, why under them. */
const tipOf = (action, reason = '') => (reason ? `${action.tip}\n${reason}` : action.tip);
/**
 * (0.6.506) Its model there, waiting only for the engine of a new installation (`engine` of GET /api/tools/actions):
 * the button is lit, its page of the Studio offers « Télécharger » for the engine. Said as that page says it. (Faite dès le clic,
 * `direct`, elle n'a pas de page : grisée, avec cette raison.)
 */
export const lacksEngine = name => `Les fichiers de ${name} sont là : il manque le moteur de création.`;

/**
 * `actions(record, index)` builds the row of one take. `onAction(record, index, id)` receives the one pressed;
 * `icon(name)` draws one.
 * (0.6.466) `held()`: why what makes a take of this one waits now ('' when nothing holds it): greyed, with that reason.
 */
export function outputActions({
  api,
  node,
  icon,
  onAction,
  greyable = null,
  onGreyed = null,
  held = () => '',
  // (0.6.600) Why an action without a verb of the server cannot be pressed now ('' when it can): its reason in its
  // bubble.
  refuse = () => '',
  // Ce qu'une action faite dès le clic donnera, montré par qui l'emploie : `survol(record, id, rang)`, et `null` en en
  // partant. Sa bulle se tait alors.
  survol = null,
  // Le bouton que cet écran fait lui-même pour une action (`propre(action, record)`), ou null : celui d'ici.
  propre = () => null,
}) {
  let available = null,
    loaded = 0,
    // (0.6.261) What the server said last: a row drawn again (the Studio draws itself again at each change) starts
    // from it, not greyed until its answer comes back (a click in between was lost, a focus given back fell on grey).
    known = null;
  function load() {
    if (!available || Date.now() - loaded > CACHE_MS) {
      loaded = Date.now();
      available = Promise.resolve()
        .then(() => api('tools/actions'))
        .then(response => response.json())
        .catch(() => ({}))
        .then(verbs => (known = verbs));
    }
    return available;
  }
  /** Pourquoi une action ne se fait pas maintenant sur ce média, pour qui la montre ailleurs (le menu d'une prise). */
  actions.why = (id, media) => {
    const action = ACTIONS.find(item => item.id === id);
    void load();
    return held() || (known && !(known[action.verb] || []).includes(media) && !known.engine?.[action.verb]?.[media] ? action.missing(media) : '');
  };
  /** Sa bulle : ses mots, et pourquoi elle est grisée ; rien quand ce qu'elle donnera se montre (`survol`). */
  function say(button, action, reason = '') {
    const montree = survol && action.direct && !reason;
    button.title = montree ? '' : tipOf(action, reason);
    if (montree) button.removeAttribute?.('data-tip');
  }
  return actions;
  function actions(record, index) {
    const media = ['video', 'audio', 'object'].includes(record.mediaType) ? record.mediaType : 'image',
      row = node('div', 'output-actions');
    row.setAttribute('role', 'group');
    row.setAttribute('aria-label', 'Actions sur cette prise');
    const buttons = [];
    for (const action of ACTIONS.filter(item => item.media.includes(media))) {
      const sien = propre(action, record);
      if (sien) {
        row.append(sien);
        continue;
      }
      const button = node('button', 'output-action output-action-' + action.id);
      // (0.6.261) In the column of the Studio, a greyed one still answers (`greyable`: its `disabled` said by
      // aria-disabled), as « Générer »: the keys reach it, its reason is shown at its focus and said (`onGreyed`) at
      // its click. Disabled, Tab passed it by and a screen reader heard its name alone.
      greyable?.(button);
      button.type = 'button';
      button.setAttribute('aria-label', action.tip);
      // (0.6.820, Léo le 05/12 : « on n'a aucune indication sur ce qu'ils font ») Under the screen since 0.6.600, the
      // column shows icons alone: each has its bubble there too, as everywhere; greyed, why under its words. (À côté d'elle : au-dessus,
      // elle couvrait le bouton voisin.)
      button.setAttribute('data-tip-side', 'left');
      say(button, action);
      button.append(icon(action.icon), node('span', '', action.label));
      const refused = action.verb && !action.direct ? '' : refuse(action.id, record);
      if (refused) {
        button.disabled = true;
        say(button, action, refused);
      }
      if (survol && action.direct) for (const [geste, dessus] of SURVOLS) button.addEventListener?.(geste, () => survol(record, action.id, dessus && !button.disabled ? row : null));
      button.onclick = () => {
        if (button.disabled) return void onGreyed?.(button);
        onAction(record, index, action.id);
      };
      if (action.verb) {
        // Disabled until the server says an active workflow can do it (what it said last, when it did).
        // (0.6.506) Or that its model waits only for the engine (`engine`): lit, its page brings the engine.
        light(button, action, refused, known);
        buttons.push([button, action, refused]);
      }
      row.append(button);
    }
    /** Lit when the server says an active workflow can do it; else greyed, why in its bubble (`verbs` : null, pas encore lu). */
    function light(button, action, refused, verbs) {
      const waits = held() || refused,
        engine = verbs?.engine?.[action.verb]?.[media],
        able = (verbs?.[action.verb] || []).includes(media);
      button.disabled = Boolean(waits) || !(able || (engine && !action.direct));
      say(button, action, waits || (engine ? lacksEngine(engine) : able || !verbs ? '' : action.missing(media)));
    }
    function refresh() {
      return load().then(verbs => buttons.forEach(([button, action, refused]) => light(button, action, refused, verbs)));
    }
    // Workflows can become ready after the row was drawn (relaunch, model added):
    // the row checks again when the pointer reaches it. A disabled button gets no
    // pointer events, so the listener sits on the row.
    if (buttons.length) row.addEventListener?.('pointerenter', refresh);
    refresh();
    return row;
  }
}
