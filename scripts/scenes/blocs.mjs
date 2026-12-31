/** Les blocs (public/blocs/) : Axolithe sans le Studio, le « + » et sa carte, la demande au fil, les Paramètres, le Lab. */
import { GO, chat } from '../../tests/fixtures/lab-serveur.mjs';

const sans = faire => Object.assign(faire, { seule: true, sansBlocs: true });
const ouvrirLePlus = async ({ clic, attendre }) => {
  await clic('#blocs-open');
  await attendre(`document.querySelector('.blocs-panneau:popover-open')`);
};
/** La part que le serveur dit, telle que la page la reçoit. */
const arriverA = ({ attendre }, part) => attendre(`parseInt(document.querySelector('.bloc-part')?.textContent) >= ${part}`, 15_000);
const reglages = async ({ clic, attendre }, onglet) => {
  await clic('#settings-open');
  await clic('#settings-tab-' + onglet);
  await attendre(`!document.getElementById('settings-panel-${onglet}').hidden`);
};
/** Un modèle choisi dans le Lab, auquel Python manque. */
const unModeleAuLab = async a => {
  await a.remplacer('/api/lab/preview', { error: 'Le Lab télécharge d’abord Python.', code: 'lab-a-preparer' }, 409);
  await a.remplacer('/api/preferences', { preferences: {} });
  await a.remplacer('/api/lab/analysis', { state: 'idle', path: null, parts: [] });
  await a.remplacer('/api/lab', { card: 24 * GO, files: [chat().file] });
  await reglages(a, 'lab');
  await a.clic('.lab-depot .bouton');
  await a.attendre(`document.querySelector('.lab .menu-lignes button')`);
  await a.clic('.lab .menu-lignes button');
  await a.attendre(`document.querySelector('.lab-preparer .bouton')`);
};
export default {
  'b-accueil-sans': sans(async () => {}),
  'b-plus': sans(ouvrirLePlus),
  'b-plus-avance': sans(async a => {
    await ouvrirLePlus(a);
    await a.clic('.bloc-carte .bouton.oui');
    await arriverA(a, 42);
  }),
  'b-plus-fini': sans(async a => {
    await a.poster('/api/essai/piece', { nom: 'python', octets: 2_300_000_000, secondes: 1 });
    await ouvrirLePlus(a);
    // (Celui de la situation d'avant s'ajoute peut-être encore.)
    await a.js(`document.querySelector('.bloc-carte .bouton.oui:not([hidden])')?.click()`);
    await a.attendre(`document.getElementById('blocs-open').hidden`, 15_000);
  }),
  'b-accueil-avec': Object.assign(async () => {}, { seule: true }),
  'b-reglages-avec': Object.assign(async a => reglages(a, 'application'), { seule: true }),
  'b-reglages-retirer': Object.assign(
    async a => {
      await reglages(a, 'application');
      await a.clic('#blocs-lignes button');
    },
    { seule: true },
  ),
  'b-reglages-sans': sans(a => reglages(a, 'application')),
  'b-autorisations-sans': sans(a => reglages(a, 'ai')),
  'b-cloud-sans': sans(a => reglages(a, 'cloud')),
  'b-lab-sans': sans(a => reglages(a, 'lab')),
  'b-lab-python': sans(unModeleAuLab),
  'b-lab-se-prepare': sans(async a => {
    await a.poster('/api/essai/piece', { nom: 'python', octets: 2_300_000_000, secondes: 12 });
    await unModeleAuLab(a);
    await a.clic('.lab-preparer .bouton');
    await a.attendre(`/[2-9]\\d %/.test(document.querySelector('.lab-depot').textContent.replaceAll('\\u00a0', ' '))`, 15_000);
  }),
};
