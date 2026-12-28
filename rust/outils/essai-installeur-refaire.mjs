// Ce qui se refait (`essai-installeur.mjs refaire`) : une installation ratée puis « Réessayer », ratée encore puis réussie, et
// un modèle à soi choisi une fois tout fini. À chaque fois, l'écran finit : la raison et ses boutons, ou « Ouvrir Axolithe ».
// La fenêtre est voilée, tout s'écrit sous une racine d'essai, rien ne se télécharge.
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { PRETE, lancer } from './essai-installeur.mjs';

const attendre = ms => new Promise(suite => setTimeout(suite, ms));

export async function refaire(programme, paquet, captures) {
  if (!paquet) throw new Error('--paquet <axolithe-<version>-windows-x86_64.zip>');
  if (captures) mkdirSync(captures, { recursive: true });
  const bac = mkdtempSync(join(tmpdir(), 'installeur-refaire-')),
    racine = join(bac, 'Chez Zoé'),
    versions = join(racine, 'Programmes', 'Axolithe', 'versions'),
    choix = join(bac, 'choix.txt');
  let vue = null;
  const photo = async nom => {
    await attendre(1000);
    if (captures) await vue.capturer(join(captures, `refaire-${nom}.png`));
  };
  const boutons = () => vue.evaluer(`[...document.querySelectorAll('#colonne button')].filter(b => !b.closest('.part')).map(b => b.textContent.trim())`);
  /** L'écran a fini : plus rien n'avance, et il propose `bouton`. */
  const propose = async (bouton, quand) => {
    await vue.jusqu_a(`[...document.querySelectorAll('#colonne button')].some(b => !b.closest('.part') && b.textContent.trim() === '${bouton}')`, 25_000).catch(async () => {
      await photo('bloquee');
      throw new Error(`${quand} : l'écran attend toujours, sans « ${bouton} » (${await vue.evaluer(`document.querySelector('#colonne').textContent`)})`);
    });
    console.log('✓', quand, ':', (await boutons()).join(', '));
  };
  try {
    // Un fichier à la place du dossier des versions : le programme ne peut pas se poser.
    mkdirSync(join(versions, '..'), { recursive: true });
    writeFileSync(versions, 'à quelqu’un d’autre');
    vue = await lancer(programme, { racine, env: { AXOLITHE_INSTALLEUR_CHOIX: choix }, arguments: ['--sans-moteurs', '--paquet', paquet] });
    await vue.jusqu_a(PRETE);
    await vue.jusqu_a(`installeur.etat.ecran === 'accueil' && Boolean(installeur.etat.lieux)`);
    await vue.presser('Installer');
    await propose('Réessayer', 'ratée');
    await photo('1-ratee');
    await vue.presser('Réessayer');
    await attendre(1500);
    await propose('Réessayer', 'ratée encore');
    await photo('2-ratee-encore');
    rmSync(versions);
    await vue.presser('Réessayer');
    await propose('Ouvrir Axolithe', 'réussie');
    await photo('3-reussie');
    // Un modèle à soi, choisi après la fin.
    const modele = join(bac, 'Mon modèle Q4_K_M.gguf');
    writeFileSync(modele, Buffer.concat([Buffer.from('GGUF'), Buffer.from([3, 0, 0, 0]), Buffer.alloc(16)]));
    writeFileSync(choix, modele);
    await vue.presser('Sur cet ordinateur');
    await vue.presser('Localiser');
    await vue.jusqu_a(`Boolean(installeur.etat.local.fichier)`);
    await attendre(300);
    await vue.presser('Choisir ce modèle');
    await attendre(2000);
    await propose('Ouvrir Axolithe', 'un modèle choisi après la fin');
    assert.match(await vue.evaluer(`document.getElementById('bas').textContent`), /Mon modèle Q4_K_M\.gguf/);
    await photo('4-modele-apres-la-fin');
    assert.ok(existsSync(versions));
    assert.deepEqual(vue.erreurs, []);
  } finally {
    await vue?.fermer();
    await attendre(800);
    rmSync(bac, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  }
}
