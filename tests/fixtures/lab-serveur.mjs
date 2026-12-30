/**
 * Le faux serveur du Lab : les réponses de `POST /api/lab/preview` (routes/lab.rs, routes/lab_chat.rs), dans leurs vraies formes, pour un
 * modèle inventé. Les essais (tests/lab*.mjs) et la scène de contrôle (scripts/scenes/lab.mjs) s'en servent tous les deux.
 */
export const GO = 2 ** 30,
  K = 1024,
  REPOS = { state: 'idle', written: 0, total: 0, error: '' },
  CHAT = 'D:\\LLMs\\Essai-16B-BF16.gguf',
  VIDEO = 'F:\\Modeles\\ltx-2.5-bf16.safetensors';
const CONTEXTES = [32, 64, 128, 256, 512, 1024].map(k => k * K),
  TAILLES = Array.from({ length: 43 }, (_, i) => i + 6),
  /** Ses types, du plus fidèle au plus léger, et les octets d'un poids. */
  TYPES = [['bf16', 16, 2], ['q8_0', 8, 1.0625], ['q6_K', 6, 0.8203], ['q5_K', 5, 0.6875], ['q4_K', 4, 0.5625], ['q3_K', 3, 0.4297]].map(([name, bits, weighs]) => ({ name, bits, weighs })),
  /** Les parties d'une couche, dans l'ordre du fichier, et leur part de son poids. */
  PARTIES = { attn_k: 1, attn_output: 5, attn_q: 12, attn_v: 1, ffn_down: 11, ffn_gate: 11, ffn_up: 11 },
  NOMS = Object.keys(PARTIES),
  CONNUES = [['Q8_0', 8.5], ['Q6_K', 6.6], ['Q5_K_M', 5.7], ['Q4_K_M', 4.9], ['Q3_K_M', 4]];
const somme = liste => liste.reduce((total, un) => total + un, 0),
  octets = (weights, types) => somme(weights.flatMap((ligne, c) => ligne.map((poids, p) => poids * TYPES[types[c * NOMS.length + p]].weighs)));

/**
 * Un modèle de chat de `poids` Go. `mesure` : ses réponses ont été comparées. `faites` : ses versions déjà là, « 12/128 ». `taille` : ce
 * qui change dans chaque taille. `devineur` : ce qui devine ses mots, « mtp » ou « dflash », et `devine` : sa place se garde. `ensemble` : la
 * taille de ses deux cartes, en Go ; `garde` : ce que l'analyse garde pour ses prochaines versions, en octets. Le nom des
 * versions ne ressemble exprès à aucun vrai : la page montre celui que le serveur donne.
 */
export function chat({ poids = 30, couches = 32, carte = 24, max = 256, mesure = true, analysis = 'done', faites = [], vision = null, table = 0, devineur = null, devine = true, ensemble = 0, garde = null, taille = {} } = {}) {
  const parCouche = (poids * GO) / 2 / couches,
    weights = Array.from({ length: couches }, () => NOMS.map(nom => Math.round((parCouche * PARTIES[nom]) / somme(Object.values(PARTIES))))),
    /** Ce que la réponse perd sans elle : plus aux deux bouts, et jamais deux fois pareil. */
    changed = weights.map((ligne, c) => ligne.map((_, p) => +(0.4 + 4 * Math.abs(Math.sin(c * 1.7 + p * 2.9)) * (c < 3 || c > couches - 3 ? 2 : 1)).toFixed(2))),
    rangs = changed.flat().map(un => changed.flat().filter(autre => autre < un).length / (couches * NOMS.length)),
    /** Du plus léger au plus fidèle : ce qui compte le plus monte d'abord. */
    partages = Array.from({ length: 61 }, (_, cran) => rangs.map(rang => Math.min(5, Math.max(1, Math.round(5.4 - cran / 12 - rang * 1.6)))));
  /** Ses poids, et sa mémoire de chaque token. */
  const aDeviner = contexte => GO + contexte * 4 * K;
  const place = (go, contexte) => {
    const libre = (go - Math.max(0.5, go / 20) - contexte / (40 * K)) * GO - (devineur && devine ? aDeviner(contexte) : 0),
      entier = poids * GO <= libre,
      types = (entier ? partages : partages.filter(un => octets(weights, un) <= libre)).at(-1) ?? partages[0],
      bytes = Math.round(octets(weights, types)),
      bits = (bytes / (poids * GO)) * 16,
      perdus = 8 * 2 ** (2 * (4.2 - bits));
    return {
      go,
      fits: entier || bytes <= libre,
      already: entier,
      // (`table` : les Go que le moteur lit sur le disque au fil des mots.)
      bytes: bytes + table * GO,
      card: bytes,
      table: table * GO,
      height: +Math.max(0, 1 - perdus / 40).toFixed(3),
      made: faites.includes(`${go}/${contexte / K}`) ? CHAT.replace('-BF16', `-${go}Go-${contexte / K}K`) : null,
      types: types.map(un => un.toString(36)).join(''),
      seconds: 240,
      short: 0,
      ...(mesure && {
        safe: perdus < 0.5 ? { over: 999 } : perdus > 20 ? { under: 980 } : { about: Math.floor(1000 - perdus) },
        rank: CONNUES.filter(([, autre]) => autre > bits + 0.6).length,
        name: `NOM D’ESSAI ${go}/${contexte / K}`,
        said: `Bulle d’essai, ${go} Go.`,
      }),
      ...taille,
    };
  };
  const permis = CONTEXTES.filter(tokens => tokens <= max * K);
  return {
    file: { path: CHAT, file: 'Essai-16B-BF16.gguf', name: 'Essai 16B', version: null, kind: 'llm', precision: '16\u00a0bits', bytes: poids * GO, size: poids * GO, method: 'gguf', runs: true, why: null, used: false, vision, analysis, contextMax: max * K, kept: garde },
    ...(carte && { cards: [{ go: carte, count: 1 }, ...(ensemble ? [{ go: ensemble, count: 2 }] : [])] }),
    layers: {
      count: couches,
      parts: NOMS.map(name => ({ name })),
      cells: weights.map(ligne => ligne.map(un => un * 2)),
      weights,
      ...(mesure && { changed, serves: changed.map((ligne, c) => ligne.map((un, p) => ((c + p) % 4 ? { kind: ['code', 'donnees', 'langues'][(c + p) % 3], changed: un * 1.4 } : { kind: null, changed: un }))) }),
      rest: { bytes: GO },
    },
    kinds: { code: 'au code', donnees: 'au JSON', langues: 'aux langues' },
    types: TYPES,
    ...(devineur && { guess: { kind: devineur, on: devine } }),
    ...(mesure && { known: { versions: CONNUES.map(([name, bits]) => [name, Math.round((poids * GO * bits) / 16)]).map(([name, card]) => ({ name, bytes: card + table * GO, card })) } }),
    contexts: CONTEXTES.map(tokens => ({ tokens, bytes: tokens * 26_000, ...(devineur && { guess: aDeviner(tokens) }), available: permis.includes(tokens), ...(!permis.includes(tokens) && { why: `Ce modèle s’arrête à ${max}\u00a0K.` }) })),
    grid: permis.map(context => ({ context, sizes: TAILLES.map(go => place(go, context)) })),
    forecast: carte ? { go: carte, context: Math.min(128, max) * K } : null,
  };
}
/** Ses `combien` premières parties, couche par couche : essayées par l'étude, ou écrites par la réduction. */
export const parties = (combien, une = {}) =>
  Array.from({ length: combien }, (_, i) => ({ layer: Math.floor(i / NOMS.length), part: NOMS[i % NOMS.length], changed: +(0.5 + (i % 9) / 2).toFixed(1), type: 'q4_K', ...une }));
/** Où en est l'étude de ce modèle, telle que le fil la dit. */
export const etude = (plus = {}) => ({ state: 'running', path: CHAT, step: 'parts', n: 0, of: 224, done: 0.5, remaining: 300, why: null, error: '', parts: [], ...plus });

/** Une vidéo de 39,1 Go, en 8 bits partout, qui en pèse 20 ; sous 28 Go de carte, une part attend en mémoire vive. */
export function video({ couches = 48, carte = 24, faite = null, forecast = {}, file = {}, taille = {} } = {}) {
  const noms = ['attn1.to_out.0', 'attn1.to_q', 'attn2.to_out.0', 'attn2.to_q', 'ff.net.0.proj', 'ff.net.2'],
    poids = noms.map(nom => (nom.startsWith('ff') ? 134_217_728 : 67_108_864)),
    envers = rang => Number.parseInt([...rang.toString(2).padStart(6, '0')].reverse().join(''), 2),
    place = go => {
      const attend = Math.max(0, Math.min(20, 27 - go));
      return { fits: go >= 8, ram: attend * GO, already: go >= 46, layers: go < 8 ? null : Math.round((couches * (20 - attend)) / 20), quality: go < 8 ? 0 : 3, made: faite, ...taille };
    };
  return {
    file: { path: VIDEO, file: 'ltx-2.5-bf16.safetensors', name: 'LTX 2.5', version: 'BF16', kind: 'video', precision: '16\u00a0bits', bytes: 39.1 * GO, size: 39.1 * GO, method: 'int8', runs: true, why: null, used: false, ...file },
    layers: {
      count: couches,
      parts: noms.map(name => ({ name, bits: 8 })),
      cells: Array.from({ length: couches }, () => poids),
      weights: Array.from({ length: couches }, () => poids.map(un => un / 2)),
      written: Array.from({ length: couches }, (_, i) => ((i + 1) / couches) * 19 * GO),
      order: Array.from({ length: couches }, (_, i) => i).sort((a, b) => envers(a) - envers(b)),
      rest: { bytes: GO, converted: GO },
    },
    forecast: { method: 'int8', bytes: 20 * GO, card: carte && carte * GO, seconds: null, disk: { needed: 22 * GO, free: 100 * GO, enough: true }, sizes: TAILLES.map(go => ({ go, ...place(go) })), ...forecast },
  };
}
