/**
 * Paramètres › Lab, dans chacun de ses états (maquette du 27/12, notes/deuxieme-front/maquettes/lab/vues). Le serveur d'essai n'a pas de
 * modèle : ses réponses sont celles de routes/lab.rs pour LTX 2.5, 48 couches, 39,1 Go, et de routes/lab_chat.rs pour un modèle de chat.
 *   node scripts/cote-a-cote.mjs lab --taille 1280x720 --sans-maquette
 */
const GO = 2 ** 30,
  ORIGINAL = 'F:\\Modeles\\ltx-2.5-22b-distilled-transformer-bf16.safetensors',
  FAITE = ORIGINAL.replace('.safetensors', '-int8.safetensors'),
  COUCHES = 48,
  /** Ce qu'une vidéo prend à côté du modèle, la plus grande et la plus petite (runner/families/ltx25.json). */
  [GRAND, PETIT] = [5.3, 2.7],
  [AVANT, APRES] = [39.1, 20],
  /** L'ordre de `spread` (runner/models/pool.py) : la place lue à l'envers en binaire. */
  ordre = Array.from({ length: COUCHES }, (_, i) => i).sort((a, b) => envers(a) - envers(b)),
  PARTIES = ['attn1.to_k', 'attn1.to_out.0', 'attn1.to_q', 'attn1.to_v', 'attn2.to_k', 'attn2.to_out.0', 'attn2.to_q', 'attn2.to_v', 'ff.net.0.proj', 'ff.net.2'];
function envers(place) {
  return parseInt([...place.toString(2).padStart(6, '0')].reverse().join(''), 2);
}
function place(go, faite) {
  const libre = go - Math.max(0.5, go / 20),
    entier = APRES + GRAND <= libre,
    fits = entier || PETIT <= libre,
    ram = fits && !entier ? Math.min(APRES, APRES + GRAND - libre) : 0;
  return { fits, ram: ram * GO, already: AVANT + GRAND <= libre, layers: !fits ? null : ram ? Math.max(0, Math.floor(((APRES - ram - 1) / (APRES - 1)) * COUCHES)) : COUCHES, quality: fits ? 3 : 0, made: faite ? FAITE : null };
}
const fichier = { path: ORIGINAL, file: 'ltx-2.5-22b-distilled-transformer-bf16.safetensors', name: 'LTX 2.5', version: 'Distillé', kind: 'video', precision: '16\u00a0bits', bytes: AVANT * GO, size: AVANT * GO, method: 'int8', runs: true, why: null, used: false },
  image = { ...fichier, path: 'F:\\Modeles\\krea2_turbo_bf16.safetensors', file: 'krea2_turbo_bf16.safetensors', name: 'Krea 2', version: 'Turbo', kind: 'image', bytes: 25.2 * GO, size: 25.2 * GO },
  convertie = { path: FAITE, file: 'ltx-2.5-22b-distilled-transformer-bf16-int8.safetensors', name: 'LTX 2.5', version: 'Distillé', kind: 'video', precision: '8\u00a0bits', bytes: 19.8 * GO, size: 19.8 * GO, method: null, used: false };
const prevue = ({ carte = 24, faite = false, libre = 4000, secondes = 350, plus = {}, file = {} } = {}) => ({
  file: { ...fichier, ...file },
  layers: {
    count: COUCHES,
    parts: PARTIES.map(name => ({ name, bits: 8 })),
    cells: Array(COUCHES).fill(PARTIES.map(() => 67108864)),
    bits: Array(COUCHES).fill(8),
    written: Array.from({ length: COUCHES }, (_, i) => ((i + 1) / COUCHES) * (APRES - 0.5) * GO),
    order: ordre,
    rest: { bytes: GO, converted: GO },
  },
  forecast: {
    method: 'int8', bytes: APRES * GO, card: carte * GO, advised: null, seconds: secondes, ...place(carte, faite),
    disk: { needed: (APRES + 2) * GO, free: libre * GO, enough: libre >= APRES + 2 },
    sizes: Array.from({ length: 43 }, (_, i) => ({ go: i + 6, ...place(i + 6, faite), ...plus })),
    ...plus,
  },
});
/** Les Paramètres sur le Lab, le serveur répondant ainsi. */
async function ouvrir(a, { reponse = prevue(), travail = { state: 'idle', written: 0, total: 0, error: '' }, prendre = ORIGINAL, fichiers = [fichier, image, convertie] } = {}) {
  await a.remplacer('/api/lab/preview', reponse);
  await a.remplacer('/api/generation/conversion', travail);
  await a.remplacer('/api/lab', { card: 24 * GO, files: fichiers });
  await a.clic('#settings-open');
  await a.clic('#settings-tab-lab');
  await a.pause(300);
  if (!prendre || travail.state === 'running') return;
  await a.clic('.lab-depot .bouton');
  await a.clic('.menu-lignes [role^="menuitem"]');
  await a.attendre(`document.querySelector('.lab-depot').hidden`, 3000);
}
/** Un modèle de chat de 30 Go, 32 couches : ce que donnent une taille et un contexte, à la même précision partout. */
const CHAT = 'D:\\LLMs\\Qwen3.5-16B-BF16.gguf',
  K = 1024,
  CONTEXTES = [32, 64, 128, 256, 512, 1024].map(k => k * K),
  prend = contexte => (contexte / (128 * K)) * 2.4,
  [CHAT_AVANT, HORS] = [30, 1.2],
  PARTAGES = [[8.5, 0.952], [6.6, 0.93], [5.5, 0.87], [4.5, 0.78], [3.4, 0.55]],
  pese = bits => (CHAT_AVANT * bits) / 16;
function donne(go, contexte, faite) {
  const libre = go - Math.max(0.5, go / 20) - prend(contexte) - 0.7,
    [bits, height] = PARTAGES.find(([bits]) => pese(bits) <= libre) ?? PARTAGES.at(-1),
    version = CHAT.replace('-BF16.gguf', `-${go}Go-${contexte / K}K-estimation.gguf`);
  return { fits: pese(bits) <= libre, already: CHAT_AVANT <= libre, ram: Math.max(0, pese(bits) - libre) * GO, bytes: pese(bits) * GO, basis: 'estimate', same: null, height, bits: Array(32).fill(bits), made: faite ? version : null };
}
const discussion = ({ go = 24, contexte = 128 * K, faite = false, max = 256 * K } = {}) => {
  const choisi = donne(go, contexte, faite),
    bits = Math.floor(choisi.bits[0]),
    parts = ['attn_k', 'attn_output', 'attn_q', 'attn_v', 'ffn_down', 'ffn_gate', 'ffn_up'];
  return {
    file: { path: CHAT, file: 'Qwen3.5-16B-BF16.gguf', name: 'Qwen3.5-16B', version: null, kind: 'llm', precision: '16\u00a0bits', bytes: CHAT_AVANT * GO, size: CHAT_AVANT * GO, method: 'gguf', runs: true, why: null, used: false, vision: null, analysis: null, contextMax: max },
    layers: { count: 32, parts: parts.map(name => ({ name })), cells: Array(32).fill(parts.map(() => 1e8)), rest: { bytes: HORS * GO } },
    contexts: CONTEXTES.map(tokens => (tokens <= max ? { tokens, bytes: prend(tokens) * GO, available: true } : { tokens, bytes: null, available: false, why: 'Ce modèle s’arrête à 256\u00a0K.' })),
    grid: CONTEXTES.filter(tokens => tokens <= max).map(context => ({ context, sizes: Array.from({ length: 43 }, (_, i) => ({ go: i + 6, ...donne(i + 6, context, faite && i + 6 === go && context === contexte) })) })),
    forecast: {
      ...choisi, method: 'gguf', card: go * GO, go, context: contexte, contextBytes: prend(contexte) * GO, keep: 1.2 * GO, quality: null, seconds: 240,
      cells: Array(32).fill(parts.map(() => bits)),
      written: Array.from({ length: 32 }, (_, i) => choisi.bytes * (0.05 + (0.95 * (i + 1)) / 32)),
      advised: choisi.fits ? null : { go: 10 },
      disk: { needed: choisi.bytes + 2 * GO, free: 400 * GO, enough: true },
    },
  };
};
/** Le même, choisi dans la liste ; le détail d'un autre choix est demandé au serveur, qui répond `reponse`. */
const parler = (a, reponse = discussion(), plus = {}) => ouvrir(a, { reponse, fichiers: [reponse.file, { path: reponse.forecast.made, name: 'Qwen3.5-16B', bytes: reponse.forecast.bytes, method: null, used: false }], ...plus });
const marque = (a, go) => a.js(`[...document.querySelectorAll('.lab-marque')].find(un => un.textContent === '${go}').click()`);

const scenes = {
  'lab-1-vide': a => ouvrir(a, { prendre: '' }),
  'lab-2-pour-ma-carte': a => ouvrir(a),
  'lab-2-choisir-un-modele': async a => {
    await ouvrir(a);
    await a.clic('.lab-modele .bouton');
  },
  'lab-2-choisir-la-taille': async a => {
    await ouvrir(a);
    await a.clic('.lab-nombre');
  },
  'lab-2-jamais-vu': a => ouvrir(a, { reponse: prevue({ file: { name: 'modele-tout-neuf-14b', kind: null, runs: false }, plus: { fits: null, ram: 0, layers: null, already: false } }) }),
  'lab-chat-1-choisi': a => parler(a),
  'lab-chat-2-tailles': async a => {
    await parler(a);
    await a.clic('.lab-nombre');
  },
  'lab-chat-2-contextes': async a => {
    await parler(a);
    await a.js(`document.querySelectorAll('.lab-nombre')[1].click()`);
  },
  'lab-chat-3-petit': async a => {
    await parler(a);
    await a.remplacer('/api/lab/preview', discussion({ go: 8 }));
    await marque(a, 8);
    await a.pause(500);
  },
  'lab-chat-4-en-cours': a =>
    parler(a, discussion(), { travail: { state: 'running', path: CHAT, target: CHAT.replace('-BF16.gguf', '-24Go-128K-estimation.gguf'), written: 0.44 * 16 * GO, total: 16 * GO, remaining: 130, error: '' } }),
  'lab-chat-5-pret': a => parler(a, discussion({ faite: true })),
  'lab-3-taille-choisie': async a => {
    await ouvrir(a);
    await marque(a, 12);
    await a.survol('.lab-couche:nth-of-type(9)');
  },
  'lab-3-il-tient-deja': async a => {
    await ouvrir(a);
    await marque(a, 48);
  },
  'lab-4-trop-petit': a => ouvrir(a, { reponse: prevue({ plus: { fits: false, ram: 0, quality: 0, layers: null, already: false, advised: 26 } }) }),
  'lab-5-en-cours': a => ouvrir(a, { travail: { state: 'running', path: ORIGINAL, written: 0.44 * APRES * GO, total: APRES * GO, remaining: 190, error: '' } }),
  'lab-6-fini': a => ouvrir(a, { reponse: prevue({ faite: true }) }),
  'lab-6-supprimer': async a => {
    await ouvrir(a, { reponse: prevue({ faite: true }) });
    await a.clic('.lab-modele .bouton.doux');
  },
  'lab-7-disque-plein': a => ouvrir(a, { reponse: prevue({ libre: 16.4 }) }),
  'lab-8-refuse': a => ouvrir(a, { reponse: { file: { ...fichier, method: null, why: { title: 'Krea 2 est déjà en 8\u00a0bits', said: 'Il n’y a rien à convertir. Il faut l’original, en 16 bits.' } }, forecast: null, layers: null }, prendre: '' }).then(async () => {
    await a.clic('.lab-depot .bouton');
    await a.clic('.menu-lignes [role^="menuitem"]');
  }),
};
for (const scene of Object.values(scenes)) scene.seule = true;
export default scenes;
