/**
 * Le modèle de chaque prise à créer : le sien, celui qu'elle a par défaut, ce qu'il sait faire (images, sujets, suites), ce
 * qu'il refuse et pourquoi, et s'il est sur cet ordinateur. `b` : la bobine (montage.mjs).
 */
import { creationOf, isTodo, orList, partsOf, subjectsTaken, takesPhoto, withItemChanged } from '../montage-model.mjs';

// What a take to create says once the model chosen for it is gone (the server's words, `plan-modele-disparu`).
export const MODEL_GONE = 'Son modèle n’est plus là : choisissez-en un autre pour cette prise.';
/** The models of the server for a use, in the order of its rule (`places`) : the one the user chose, then those here, then the best. */
export const enOrdre = (listed, usage) => [...(listed ?? [])].sort((a, b) => (a.places?.[usage] ?? Number.MAX_VALUE) - (b.places?.[usage] ?? Number.MAX_VALUE));
/** The first of them for a new take made from its text alone; '' without a list. */
export const usualFamily = listed => enOrdre(listed, 'video')[0]?.family ?? '';

export function setupModeles(b) {
  // (0.6.148) The model of each kind of take to create, as the server would choose it: { name, missing }.
  const models = new Map();
  // (0.6.346) The models said missing, asked again the next time they are looked at (doubt).
  const doubted = new Set();
  // (0.6.152) What the model of the takes makes at once: what a take to create is cut by.
  // (0.6.461, Bobine Pro, B04) Its own model's: `extend_video` false for one that makes no suite (pi H3, Wan 2.2).
  const limits = plan => {
    const family = familyOf(plan),
      model = videoOf(family);
    return { create_video: b.longestFor('create_video', family), extend_video: model && !model.extend_video ? false : b.longestFor('extend_video', family) };
  };
  /**
   * (0.6.461, Bobine Pro, B04) The family of the model a take to create is made with: its own, else the one a take has by
   * default (defaultFamily). Its own even once the server no longer lists it: a choice is never changed unsaid (gone).
   */
  const familyOf = (plan, within = b.montage) => (isTodo(plan) && plan.todo.model) || defaultFamily(plan, within);
  /** Whether the model chosen for a take to create is gone: the list is read, and it is not in it. */
  const gone = plan => Boolean(isTodo(plan) && plan.todo.model && (b.videoModels() ?? []).length && !videoOf(plan.todo.model));
  // (0.6.464) The model each take to create has by default, by take, as last read (defaultFamily).
  const defaults = new WeakMap();
  /** That model as the server lists it (videoModels); null when it is not listed. */
  const videoOf = family => (b.videoModels() ?? []).find(model => model.family === family) ?? null;
  /** (0.6.461) The models that make suites, by their names (« LTX 2.5 », « MiniMax H3 »): those a suite is offered. */
  const extenders = () => (b.videoModels() ?? []).filter(model => model.extend_video && !model.extend_video.unavailable).map(model => model.name);
  /**
   * (0.6.461) What the model of a take to create can do (montage-model.mjs creationOf): its name, the reason this computer
   * cannot run it, what it takes for a new clip and for a suite (how many of each role; null: it does not make it), and
   * the models that make suites. Null when the server does not list it: nothing is refused nor left out then.
   */
  const abilities = plan => {
    if (gone(plan)) return { name: 'Son modèle', gone: MODEL_GONE, takes: {}, extenders: extenders() };
    const model = videoOf(familyOf(plan));
    return model
      ? {
          name: model.name,
          unavailable: model.create_video?.unavailable ?? '',
          takes: { create_video: model.create_video?.roles ?? null, extend_video: model.extend_video?.roles ?? null },
          extenders: extenders(),
        }
      : null;
  };
  /** (0.6.461) The name of the model of a take to create, as its card says it: its family's (« MiniMax H3 »), else the server's answer. */
  const modelName = plan => (gone(plan) ? 'Son modèle' : (videoOf(familyOf(plan))?.name ?? modelOf(plan.id)?.name ?? ''));
  /**
   * The model of a take to create that has none of its own: the first, in the order of the rule, that makes it as it is; else the
   * first that makes it. One to download only when its licence is free (`rule.open`). As the server takes it (film/plans.rs): its subjects do not count, a film keeps one model. Kept by take and by bobine
   * (familyOf is asked at every turn).
   */
  function defaultFamily(plan, within = b.montage) {
    const listed = b.videoModels() ?? [];
    if (!isTodo(plan) || !listed.length) return usualFamily(listed);
    const known = defaults.get(plan);
    if (known?.within === within && known.listed === listed) return known.family;
    const verb = verbOf(plan),
      start = Boolean(plan.photos?.start),
      end = Boolean(plan.photos?.end),
      long = plan.to - (plan.from ?? 0),
      ordered = enOrdre(listed, verb === 'extend_video' ? 'extend' : end ? 'between' : start ? 'animate' : 'video'),
      places = (model, role) => model[verb].roles?.[role],
      makes = model => Boolean(model[verb]) && !model[verb].unavailable && (start || !places(model, 'start_image')?.required),
      images = model => makes(model) && (!start || places(model, 'start_image')?.count > 0) && (!end || places(model, 'end_image')?.count > 0),
      // (Longer than it makes at once: in several parts, when it continues a video.)
      whole = model => images(model) && (Boolean(model.extend_video) || !(model[verb].longest < long - 0.001)),
      may = model => !model[verb]?.missing || model.rule?.open,
      one = fait => ordered.find(model => fait(model) && may(model)),
      family = (one(whole) ?? one(images) ?? one(makes) ?? ordered.find(makes) ?? ordered[0]).family;
    defaults.set(plan, { within, listed, family });
    return family;
  }
  /**
   * (0.6.148) The model a take to create would be made with: asked to the server once for each kind of
   * take (its verb and its inputs, never its text), kept, and said in its line. Null while it is asked.
   */
  function modelOf(id) {
    const plan = b.itemOf(id);
    // (0.6.347) Not for a take made meanwhile (its line still drawn, sayModels): read as one to create, it
    // threw, and the answer of the server just come for its kind was thrown away with it, asked again later.
    if (!plan || !isTodo(plan) || !b.estimate) return null;
    const probe = plan.todo.prompt.trim() ? b.montage : withItemChanged(b.montage, id, { prompt: 'Prise.' }),
      wanted = creationOf(probe, id, b.lengthOf, { limits, abilities });
    if (wanted.reason) return null;
    let args;
    try {
      args = b.argsOf(wanted, familyOf(plan));
    } catch {
      return null;
    }
    const { prompt: _prompt, intention: _intention, duration: _duration, ...inputs } = args,
      key = JSON.stringify([wanted.verb, inputs, b.filmSize()]),
      known = models.get(key),
      // (0.6.346) Said missing before (doubt): asked again, and said as it was until the server answers.
      again = doubted.delete(key);
    if (known && !again) return known === 'asking' ? null : known;
    if (!known) models.set(key, 'asking');
    void Promise.resolve(b.estimate({ verb: wanted.verb, args: { ...args, prompt: 'Prise.' }, size: b.filmSize() }))
      .then(seen => {
        // (0.6.153) A model this computer lacks: what its download is (files, size), from the server.
        models.set(key, { name: seen?.workflowName ?? '', missing: Boolean(seen?.missing), offer: seen?.missing && typeof seen.missing === 'object' ? seen.missing : null });
        // (0.6.600) No « À créer » any more: the names on the bobine, and the panel told of its take (its family).
        sayModels();
        b.tellElement();
      })
      // (Not known now, the chat model answering say: asked again the next time.)
      .catch(() => models.delete(key));
    return known && known !== 'asking' ? known : null;
  }
  function sayModels() {
    for (const [id, span] of b.live.pieceModels ?? []) {
      const plan = b.itemOf(id),
        name = plan && isTodo(plan) ? modelName(plan) : '';
      if (name && span.textContent !== name) span.textContent = name;
    }
  }
  /** (0.6.210) A take to create that goes on from the video before it: it has no start of its own. */
  const isSuite = plan => Boolean(plan.todo.suite) && !plan.photos?.start;
  /**
   * (0.6.461, Bobine Pro, B04) Why the model of a take to create does not take its image of `side` ('start', 'end'): it
   * stays in its card, greyed with this reason, and is not sent ('' when it takes it, or when its model is not known).
   */
  function notTaken(plan, side) {
    const able = abilities(plan);
    if (!able || able.gone || takesPhoto(plan, side, able, partsOf(plan, limits(plan)).count)) return '';
    return `${able.name} ne prend pas d’${side === 'start' ? 'image de début' : 'image de fin'} : elle reste là, mais n’est pas envoyée.`;
  }
  /**
   * (0.6.461, Bobine Pro, B04) Why an image of `side` ('start', 'end') is not laid in a take to create, its model not
   * taking it, with the models that do: « MiniMax H3 ne prend pas d’image de début : choisissez LTX 2.5, pi H3 ou
   * Wan 2.2. » ('' when it takes it, or when its model is not known). What « + » of its card says; (0.6.475) its place
   * on the track Images too, greyed with these words, and an image dropped there is refused with them.
   */
  function untaken(plan, side) {
    // (Sans modèle à elle, une image de plus amène celui qui la prend.)
    if (isTodo(plan) && !plan.todo.model && !plan.photos?.[side]) plan = { ...plan, photos: { ...plan.photos, [side]: {} } };
    const able = abilities(plan),
      count = partsOf(plan, limits(plan)).count;
    if (!able || able.gone || takesPhoto(plan, side, able, count)) return '';
    const role = side + '_image',
      verb = side === 'start' || !(isSuite(plan) || count > 1) ? 'create_video' : 'extend_video',
      takers = (b.videoModels() ?? []).filter(item => (item[verb]?.roles?.[role]?.count ?? 0) > 0),
      others = orList(takers.map(item => item.name)),
      what = side === 'start' ? 'image de début' : 'image de fin';
    return `${able.name} ne prend pas d’${what}${others ? ' : choisissez ' + others : ''}.`;
  }
  /**
   * (0.6.475) Why the image `laid` puts in a take to create already in the bobine (withPhoto: `{ montage, chosen }`)
   * would not be sent: the model that take has now does not take it there (untaken). '' otherwise, and for a take laid
   * with it, whose model is one that takes it (stamped). Dropped on the track beside its places, it went there anyway.
   */
  function unsentPhoto(laid) {
    const before = b.itemOf(laid.chosen),
      after = laid.montage.plans.find(plan => plan.id === laid.chosen);
    if (!isTodo(before) || !isTodo(after)) return '';
    const key = source => JSON.stringify(source ?? null),
      changed = which => Boolean(after.photos?.[which]) && key(after.photos[which]) !== key(before.photos?.[which]),
      side = ['start', 'end'].find(changed);
    return side ? untaken(before.todo.model ? { ...after, todo: { ...after.todo, model: before.todo.model } } : after, side) : '';
  }
  /** (0.6.462, Bobine Pro, B05) The verb the first part of a take to create is asked with: a suite continues its video. */
  const verbOf = plan => (isSuite(plan) ? 'extend_video' : 'create_video');
  /** (0.6.462) How many subjects a model of the list takes with `verb` (subjectsTaken); none for one this computer cannot run. */
  const subjectsOf = (model, verb) => (model?.[verb] && !model[verb].unavailable ? subjectsTaken({ takes: { [verb]: model[verb].roles } }, verb) : 0);
  /**
   * (0.6.462, Bobine Pro, B05) Why the model of a take to create takes no subject ('' when it takes some, or when it is not
   * known): without their LoRA (a workflow of LTX 2.5 that lacks it), in a suite beside the video it continues (LTX 2.5:
   * its engine does not put them together), or never (pi H3, Wan 2.2). The models that take some are named.
   */
  function noSubject(plan) {
    const able = abilities(plan),
      verb = verbOf(plan);
    if (!able || able.gone || subjectsTaken(able, verb) > 0) return '';
    const others = orList((b.videoModels() ?? []).filter(item => item.family !== familyOf(plan) && subjectsOf(item, verb) > 0).map(item => item.name));
    if (able.takes?.[verb]?.reference?.lora === false) return `${able.name} : un sujet demande son LoRA, que son workflow n’a pas.${others ? ' Pour des sujets : ' + others + '.' : ''}`;
    if (verb === 'extend_video' && subjectsTaken(able, 'create_video') > 0)
      return `${able.name} ne prend pas de sujet dans une suite.${others ? ' Pour une suite avec des sujets : ' + others + '.' : ''}`;
    return `${able.name} ne prend pas de sujet${others ? ' : choisissez ' + others : ''}.`;
  }
  /**
   * (0.6.462, Bobine Pro, B05) Why the subject `at` of a take to create is not sent ('' when it is): its model takes none, or
   * fewer. It stays in its card, greyed with this reason, as an image its model does not take (notTaken).
   */
  function subjectLeft(plan, at) {
    const none = noSubject(plan);
    if (none) return none + ' Il reste là, mais n’est pas envoyé.';
    const able = abilities(plan),
      taken = subjectsTaken(able, verbOf(plan));
    return able?.gone || at < taken ? '' : `${able.name} prend ${taken} sujet${taken > 1 ? 's' : ''} au plus : celui-ci reste là, mais n’est pas envoyé.`;
  }
  const modelMissing = id => Boolean(modelOf(id)?.missing);
  /**
   * (0.6.346) A model said missing may be there now, downloaded in Paramètres › Modèles or from a card of the
   * chat: what the server said of it was kept until the page was loaded again (« LTX 2.5 n’est pas sur cet
   * ordinateur », « Télécharger · 20,0 Go »). Asked again the next time it is looked at (modelOf). A
   * model said there is not asked again.
   */
  function doubt() {
    for (const [key, known] of models) if (known?.missing) doubted.add(key);
  }
  /**
   * (0.6.464, relecture des lots 5 et 6, n° 9) The models that make videos read again (relist), then shown as they are now.
   */
  function relisted() {
    void Promise.resolve()
      .then(() => b.relist())
      .then(() => {
        if (b.root && b.montage) sayModels();
      })
      .catch(() => {});
  }
  /** Ce qu'une image vient de changer (« Avec cette image : Wan 2.2. »), pour une prise sans modèle à elle ; '' sinon. */
  function amene(avant, apres) {
    const prise = apres.plans.find(plan => isTodo(plan) && !plan.todo.model && avant.plans.some(old => old.id === plan.id && isTodo(old) && old.photos !== plan.photos && familyOf(old, avant) !== familyOf(plan, apres)));
    return prise && (prise.photos?.start || prise.photos?.end) ? `Avec cette image : ${videoOf(familyOf(prise, apres))?.name}.` : '';
  }
  /** Le modèle pris à la main pour cette prise : les suivantes du même genre l'ont aussi (choix-du-modele.mjs). */
  function retenir(family, plan) {
    const verbe = verbOf(plan),
      modele = videoOf(family)?.[verbe]?.id,
      roles = ['start', 'end'].filter(side => plan.photos?.[side]).map(side => side + '_image');
    if (modele) void b.retenirLeChoix?.({ verbe, roles, modele }, () => b.relist()).catch(() => {});
  }
  return { limits, familyOf, abilities, modelName, modelOf, modelMissing, sayModels, notTaken, untaken, unsentPhoto, verbOf, subjectLeft, doubt, relisted, retenir, amene };
}
