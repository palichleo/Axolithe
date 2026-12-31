/** La carte rendue à un jeu : la ligne du réglage, ce que la page en dit, et le modèle qui revient dès qu'on écrit. */
const seule = situation => Object.assign(situation, { seule: true });

const dire = async (a, suite) => {
  const lu = await a.js(`fetch('/api/bootstrap').then(reponse => reponse.json())`);
  await a.remplacer('/api/status', { ...lu.status, ...suite });
  await a.js(`document.dispatchEvent(new Event('visibilitychange'))`);
  await a.pause(700);
};
const rendue = a => dire(a, { state: 'stopped', cardGiven: 'La carte est rendue au programme qui en a besoin. Écrivez, et le modèle revient.' });

export default {
  reglage: seule(async a => {
    await a.clic('#settings-open');
    await a.attendre(`document.getElementById('settings').open`);
    await a.clic('#settings-tab-application');
    await a.pause(900);
    await a.js(`document.getElementById('yield-card').scrollIntoView({ block: 'center' })`);
    await a.pause(400);
  }),
  rendue: seule(rendue),
  ecrit: seule(async a => {
    await rendue(a);
    await a.remplacer('/api/start', { state: 'loading' });
    await a.js(`(() => { const champ = document.getElementById('prompt'); champ.focus(); champ.value = 'Et ensuite ?'; champ.dispatchEvent(new Event('input', { bubbles: true })); })()`);
    await dire(a, { state: 'loading', cardGiven: null });
  }),
};
