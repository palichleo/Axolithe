/** Les copies des conversations, dans Paramètres › Application : la ligne, les trois dates, la question, et le disque débranché. */
const seule = situation => Object.assign(situation, { seule: true });
const il_y_a = jours => new Date(Date.now() - jours * 86400000).toLocaleDateString('sv');

const lignes = async (a, suite = {}) => {
  await a.remplacer('/api/copies', {
    copies: [
      { name: 'a', day: il_y_a(1), return: false },
      { name: 'b', day: il_y_a(6), return: false },
      { name: 'c', day: il_y_a(23), return: false },
    ],
    bytes: 9.4 * 1024 ** 2, folder: null, absent: false, failed: false, ...suite,
  });
  await a.clic('#settings-open');
  await a.attendre(`document.getElementById('settings').open`);
  await a.clic('#settings-tab-application');
  await a.pause(900);
  await a.js(`document.getElementById('copies-dit').scrollIntoView({ block: 'center' })`);
  await a.pause(400);
};
const ouvert = async a => {
  await lignes(a);
  await a.clic('#copies-gestes .bouton');
  await a.pause(400);
};

export default {
  lignes: seule(a => lignes(a)),
  dates: seule(ouvert),
  question: seule(async a => {
    await ouvert(a);
    await a.clic('.menu-lignes button');
    await a.pause(400);
  }),
  debranche: seule(a => lignes(a, { folder: 'E:\\Copies de mes conversations\\Axolithe', absent: true })),
};
