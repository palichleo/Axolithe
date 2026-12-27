/**
 * Paramètres › Lab, dans chacun de ses états (maquette du 27/12, notes/deuxieme-front/maquettes/lab/vues). Le serveur d'essai n'a pas de
 * modèle : ses réponses sont celles de routes/lab.rs pour LTX 2.5, 48 couches, 39,1 Go.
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
async function ouvrir(a, { reponse = prevue(), travail = { state: 'idle', written: 0, total: 0, error: '' }, prendre = ORIGINAL } = {}) {
  await a.remplacer('/api/lab/preview', reponse);
  await a.remplacer('/api/generation/conversion', travail);
  await a.remplacer('/api/lab', { card: 24 * GO, files: [fichier, image, convertie] });
  await a.clic('#settings-open');
  await a.clic('#settings-tab-lab');
  await a.pause(300);
  if (!prendre || travail.state === 'running') return;
  await a.clic('.lab-depot .bouton');
  await a.clic('.menu-lignes [role^="menuitem"]');
  await a.attendre(`document.querySelector('.lab-depot').hidden`, 3000);
}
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
