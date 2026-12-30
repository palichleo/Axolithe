/** Les fiches livrées (runner/families), données à la page comme le serveur les lui donne à l'ouverture. */
import { readdir, readFile } from 'node:fs/promises';
import { poserLesFiches } from '../../public/fiches.mjs';

const DOSSIER = new URL('../../runner/families/', import.meta.url);

export const lesFiches = async () =>
  Promise.all(
    (await readdir(DOSSIER))
      .filter(nom => nom.endsWith('.json'))
      .map(async nom => {
        const { template: _template, ...fiche } = JSON.parse(await readFile(new URL(nom, DOSSIER), 'utf8'));
        return fiche;
      }),
  );

export const poserLesFichesLivrees = async () => poserLesFiches(await lesFiches());
