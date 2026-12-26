/** Étape 9, les Paramètres : chaque page, dans la situation de la maquette. */

const ouvrir = async (a, onglet) => {
  await a.clic('#settings-open');
  await a.attendre(`document.getElementById('settings').open`);
  if (onglet) await a.clic(`#settings-tab-${onglet}`);
  await a.pause(900);
};

/** Les LLM de la maquette, trouvés sur cet ordinateur ; `statut` : ce que le serveur dit du premier, celui du chat. */
const LLM = ['Qwen3.5-9B', 'Gemma-4-12B', 'Qwen3.5-4B', 'Qwen4-35B-A3B', 'Mistral-Small-24B', 'GPT-OSS-20B', 'Llama-4-8B', 'Phi-5-mini'];
export async function vosLLM(a, statut = { state: 'ready' }) {
  const models = LLM.map((name, rang) => ({ id: 'llm-' + rang, name, modelPath: `D:\\LLM\\${name}.gguf`, projectorPath: '' })),
    lu = await a.js(`fetch('/api/bootstrap').then(reponse => reponse.json())`),
    config = { ...lu.config, modelPath: models[0].modelPath, projectorPath: '' };
  await a.remplacer('/api/models', { models, detected: [], errors: [] });
  await a.remplacer('/api/bootstrap', { ...lu, config, models, modelName: LLM[0], status: { ...lu.status, ...statut } });
  await a.js(`void setTimeout(() => location.reload(), 0)`);
  await a.pause(1500);
  await a.attendre(`document.body?.dataset.view && document.documentElement.dataset.fond`, 15_000);
  await a.pause(700);
  await ouvrir(a, 'ai');
  await a.attendre(`document.querySelector('#llm-list .is-head .logo')`);
  // Ce que le serveur dit ensuite, comme quand la page revient devant.
  return async suite => {
    await a.remplacer('/api/status', { ...lu.status, ...suite });
    await a.js(`document.dispatchEvent(new Event('visibilitychange'))`);
  };
}

export default {
  'p-axolithe': a => vosLLM(a),
  'p-creation': a => ouvrir(a, 'workflows'),
  'p-cloud': a => ouvrir(a, 'cloud'),
  'p-interface': a => ouvrir(a, 'interface'),
  'p-application': a => ouvrir(a, 'application'),
};
