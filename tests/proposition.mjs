import assert from 'node:assert/strict';
import test from 'node:test';
import { setupProposition } from '../public/chat/saisie/proposition.mjs';
import { HINT } from '../public/prompt-examples.mjs';

/** La saisie et son calque, autant qu'on s'en sert ; `etat` se change à la main entre deux gestes. */
function page() {
  const etat = { permise: true, pret: null, marque: 'c:2', demandes: [], reponse: { proposition: 'Ouvre le dossier' }, envoyes: 0 };
  const ecoutes = {},
    observes = [];
  const element = () => ({ hidden: true, textContent: '' });
  const classes = new Set();
  const prompt = {
    value: '',
    placeholder: HINT,
    classList: { toggle: (nom, oui) => (oui ? classes.add(nom) : classes.delete(nom)), contains: nom => classes.has(nom) },
    addEventListener: (type, ecoute) => (ecoutes[type] ??= []).push(ecoute),
    dispatchEvent: event => ecoutes[event.type]?.forEach(ecoute => ecoute(event)),
    setSelectionRange: (de, a) => (etat.curseur = [de, a]),
    ownerDocument: { hidden: false, addEventListener: () => {} },
  };
  const view = {
    Event: class {
      constructor(type) {
        this.type = type;
      }
    },
  };
  const api = async (route, corps, { signal }) => {
    etat.demandes.push({ route, corps, signal });
    await etat.attente;
    return { json: async () => etat.reponse };
  };
  const [calque, texte, dit] = [element(), element(), element()];
  const suite = setupProposition({ prompt, calque, texte, dit, api, motsPrets: () => etat.pret, permise: () => etat.permise, marque: () => etat.marque, view });
  const touche = (key, autre = {}) => {
    const event = { type: 'keydown', key, prevented: false, stopped: false, ...autre, preventDefault: () => (event.prevented = true), stopPropagation: () => (event.stopped = true) };
    prompt.dispatchEvent(event);
    return event;
  };
  const ecrire = valeur => {
    prompt.value = valeur;
    prompt.dispatchEvent({ type: 'input' });
  };
  const demander = () => suite.demander('Range.', 'C’est rangé.');
  return { etat, prompt, calque, texte, dit, suite, touche, ecrire, demander, observes };
}

test('la proposition s’affiche, Tab la met dans la saisie, curseur à la fin', async () => {
  const p = page();
  await p.demander();
  assert.equal(p.etat.demandes[0].route, 'chat/proposition');
  assert.deepEqual(p.etat.demandes[0].corps, { message: 'Range.', reponse: 'C’est rangé.' });
  assert.equal(p.calque.hidden, false);
  assert.equal(p.texte.textContent, 'Ouvre le dossier');
  assert.match(p.dit.textContent, /Tab/);
  assert.equal(p.prompt.classList.contains('a-une-suite'), true);
  const tab = p.touche('Tab');
  assert.equal(tab.prevented, true);
  assert.equal(p.prompt.value, 'Ouvre le dossier');
  assert.deepEqual(p.etat.curseur, [16, 16]);
  assert.equal(p.calque.hidden, true);
});

test('Tab garde son rôle partout ailleurs', async () => {
  const p = page();
  assert.equal(p.touche('Tab').prevented, false, 'rien de proposé');
  await p.demander();
  assert.equal(p.touche('Tab', { shiftKey: true }).prevented, false, 'Maj+Tab sort');
  assert.equal(p.touche('Tab', { ctrlKey: true }).prevented, false);
  assert.equal(p.touche('Tab', { defaultPrevented: true }).prevented, false, 'le menu des références est passé');
  p.ecrire('a');
  assert.equal(p.touche('Tab').prevented, false, 'zone non vide');
  p.ecrire('');
  p.etat.permise = false; // la dictée
  p.suite.rafraichir();
  assert.equal(p.touche('Tab').prevented, false);
});

test('une lettre la cache, tout effacer la rend, Échap la retire pour de bon', async () => {
  const p = page();
  await p.demander();
  p.ecrire('x');
  assert.equal(p.calque.hidden, true);
  p.ecrire('');
  assert.equal(p.calque.hidden, false);
  const echap = p.touche('Escape');
  assert.equal(echap.prevented && echap.stopped, true);
  assert.equal(p.calque.hidden, true);
  p.suite.rafraichir();
  assert.equal(p.calque.hidden, true);
});

test('la première lettre lâche la demande en route', async () => {
  const p = page();
  let finir;
  p.etat.attente = new Promise(resolve => (finir = resolve));
  const demande = p.demander();
  p.ecrire('o');
  assert.equal(p.etat.demandes[0].signal.aborted, true);
  finir();
  await demande;
  p.ecrire('');
  assert.equal(p.calque.hidden, true);
});

test('les mots prêts passent devant, font oublier la proposition et ne demandent rien', async () => {
  const p = page();
  await p.demander();
  p.etat.pret = 'Et l’image 26 ?';
  p.suite.rafraichir();
  assert.equal(p.texte.textContent, 'Et l’image 26 ?');
  p.touche('Tab');
  assert.equal(p.prompt.value, 'Et l’image 26 ?');
  p.ecrire('');
  p.etat.pret = null;
  p.suite.rafraichir();
  assert.equal(p.calque.hidden, true, 'la proposition d’avant est oubliée');
  p.etat.pret = 'Et l’image 27 ?';
  await p.demander();
  assert.equal(p.etat.demandes.length, 1);
});

test('rien de demandé quand rien n’est permis, rien d’affiché ailleurs ni pour une question', async () => {
  const p = page();
  p.etat.permise = false;
  await p.demander();
  p.etat.permise = true;
  await p.suite.demander('', 'réponse');
  p.prompt.value = 'déjà';
  await p.demander();
  assert.equal(p.etat.demandes.length, 0);
  p.prompt.value = '';
  await p.demander();
  p.etat.marque = 'autre:4';
  p.suite.rafraichir();
  assert.equal(p.calque.hidden, true, 'une autre conversation');
  p.etat.marque = 'c:2';
  p.prompt.placeholder = 'Ou répondez avec vos mots…';
  p.suite.rafraichir();
  assert.equal(p.calque.hidden, true, 'les mots d’une question');
});

test('une réponse sans proposition ne montre rien, et une création la lâche', async () => {
  const p = page();
  p.etat.reponse = { proposition: null };
  await p.demander();
  assert.equal(p.calque.hidden, true);
  p.etat.attente = new Promise(() => {});
  void p.demander();
  p.etat.permise = false;
  p.suite.rafraichir();
  assert.equal(p.etat.demandes.at(-1).signal.aborted, true);
});
