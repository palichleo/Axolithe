/**
 * Les copies des conversations, dans Paramètres › Application › Conversations : une par jour, faites par le serveur au calme, trois au
 * plus. Deux lignes : revenir à l'une d'elles, et le dossier où elles vont.
 *
 * Revenir : ce qui a été écrit depuis devient une copie, elle aussi dans la liste. Une image ou une vidéo n'est jamais copiée, et c'est
 * dit sur la ligne, puis dans la question.
 */
import { bouton } from '../composants/bouton.mjs';
import { ouvrirMenu } from '../composants/menu.mjs';
import { demander } from '../composants/question.mjs';

const JOUR = 86400000;
const poids = octets =>
  octets >= 1024 ** 3
    ? (octets / 1024 ** 3).toLocaleString('fr-FR', { maximumFractionDigits: 1 }) + ' Go'
    : Math.max(1, Math.round(octets / 1024 ** 2)).toLocaleString('fr-FR') + ' Mo';
const minuit = jour => new Date(`${jour}T00:00:00`);

/** « mardi 30 décembre », avec l'année quand ce n'est plus la même. */
export function leJour(jour, maintenant = new Date()) {
  const date = minuit(jour),
    annee = date.getFullYear() === maintenant.getFullYear() ? {} : { year: 'numeric' };
  return date.toLocaleDateString('fr-FR', { weekday: 'long', day: 'numeric', month: 'long', ...annee });
}

/** « aujourd’hui », « hier », « il y a 6 jours ». */
export function ilYA(jour, maintenant = new Date()) {
  const jours = Math.round((new Date(maintenant).setHours(0, 0, 0, 0) - minuit(jour)) / JOUR);
  return jours <= 0 ? 'aujourd’hui' : jours === 1 ? 'hier' : `il y a ${jours} jours`;
}

const majuscule = texte => texte[0].toLocaleUpperCase('fr') + texte.slice(1);

export function copiesDesConversations({ $, api, notice, relancer, maintenant = () => new Date() }) {
  let vue = null,
    travail = false;

  async function revenir(copie) {
    const oui = await demander(copie.return ? 'Revenir à avant votre retour ?' : `Revenir au ${leJour(copie.day, maintenant())} ?`, {
      mots: 'Ce que vous avez écrit depuis est gardé : vous pourrez y revenir d’ici. Vos images et vos vidéos ne sont pas copiées : une image effacée ne revient pas. Axolithe redémarre.',
      oui: 'Revenir',
    });
    if (oui) await relancer(copie.name);
  }

  const ligne = copie =>
    copie.return
      ? { mot: 'Avant votre retour', note: ilYA(copie.day, maintenant()), action: () => void revenir(copie) }
      : { mot: majuscule(leJour(copie.day, maintenant())), note: ilYA(copie.day, maintenant()), action: () => void revenir(copie) };

  async function ranger(folder) {
    travail = true;
    dessiner();
    try {
      vue = await (await api('copies/dossier', { folder })).json();
    } catch (erreur) {
      notice(erreur.message);
    } finally {
      travail = false;
      dessiner();
    }
  }

  async function choisir() {
    try {
      const { path } = await (await api('files/choose', { kind: 'directory', initialPath: vue?.folder ?? '' })).json();
      if (path) await ranger(path);
    } catch (erreur) {
      notice(erreur.message);
    }
  }

  function dessiner() {
    const copies = vue?.copies ?? [];
    $('copies-dit').textContent = [
      vue?.failed ? 'La dernière n’a pas pu se faire.' : copies.length ? `Trois au plus · ${poids(vue.bytes)}.` : 'Une par jour, trois au plus.',
      'Vos images et vos vidéos n’y sont pas.',
    ].join(' ');
    const retour = bouton({ mot: 'Revenir', eteint: copies.length ? '' : 'Pas encore de copie.', action: () => ouvrirMenu(retour, copies.map(ligne), { nom: 'Revenir à une copie' }) });
    retour.setAttribute('aria-haspopup', 'menu');
    $('copies-gestes').replaceChildren(retour);
    const ou = $('copies-dossier');
    ou.textContent = vue?.absent ? 'Disque débranché : elles se font ici en attendant' : (vue?.folder ?? 'Avec vos conversations');
    ou.dataset.tip = vue?.folder ?? '';
    if (!vue?.folder) delete ou.dataset.tip;
    const changer = bouton({
      mot: 'Changer',
      sorte: 'creux',
      eteint: travail ? 'Un instant…' : '',
      action: () =>
        vue?.folder
          ? ouvrirMenu(changer, [{ mot: 'Choisir un dossier', icone: 'dossierp', action: () => void choisir() }, { mot: 'Avec vos conversations', action: () => void ranger(null) }], { nom: 'Dossier des copies' })
          : void choisir(),
    });
    $('copies-dossier-gestes').replaceChildren(changer);
  }

  async function montrer() {
    try {
      vue = await (await api('copies')).json();
    } catch {
      vue = null;
    }
    dessiner();
  }

  /** Le serveur dit, une fois, que le disque des copies est débranché. */
  function dites(dit) {
    if (dit?.absent) notice('Le disque de vos copies est débranché. Elles se font sur cet ordinateur en attendant.');
  }

  return { montrer, dites };
}
