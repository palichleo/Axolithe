// La croix (`essai-installeur.mjs reprise`) : pendant une première installation, « Tout retirer » est là. Coupée net après le
// programme puis rouverte, elle ne le propose plus (Axolithe est déjà installé : il n'aurait rien retiré) ; « Reprendre plus
// tard » referme sans rien enlever, et la rouvrir reprend ce qui restait. La fenêtre est voilée ; le modèle « se télécharge »
// auprès d'un faux service de cette machine qui ne répond jamais : rien ne sort.
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { PRETE, lancer } from './essai-installeur.mjs';

const attendre = ms => new Promise(suite => setTimeout(suite, ms));

export async function reprise(programme, paquet, captures) {
  if (!paquet) throw new Error('--paquet <axolithe-<version>-windows-x86_64.zip>');
  if (captures) mkdirSync(captures, { recursive: true });
  const demandes = [],
    muet = createServer(demande => demandes.push(demande.url));
  await new Promise(suite => muet.listen(0, '127.0.0.1', suite));
  const bac = mkdtempSync(join(tmpdir(), 'installeur-reprise-')),
    racine = join(bac, 'Chez Zoé'),
    maison = join(racine, 'Programmes', 'Axolithe'),
    env = { AXOLITHE_FOURNISSEURS: `http://127.0.0.1:${muet.address().port}` };
  let vue = null;
  const ouvrir = async () => {
    vue = await lancer(programme, { racine, env, arguments: ['--sans-moteurs', '--paquet', paquet] });
    await vue.jusqu_a(PRETE);
    await vue.jusqu_a('Boolean(installeur.etat.depart && installeur.etat.lieux)');
    return vue;
  };
  const telecharge = async deja => {
    for (let i = 0; demandes.length <= deja; i++) {
      assert.ok(i < 300, 'le modèle se demande au faux service');
      await attendre(100);
    }
  };
  /** La croix : l'écran de la question, ses boutons et sa phrase. */
  const croix = async nom => {
    await vue.evaluer(`document.querySelector('[aria-label="Fermer"]').click()`);
    await vue.jusqu_a(`installeur.etat.ecran === 'quitter'`);
    await attendre(700);
    if (captures) await vue.capturer(join(captures, `reprise-${nom}.png`));
    return vue.evaluer(`({ titre: document.querySelector('#colonne > h1').textContent, phrase: document.querySelector('#colonne .phrase')?.textContent ?? '',
      boutons: [...document.querySelectorAll('#colonne .gestes button')].map(b => b.textContent.trim()) })`);
  };
  const reste = ['installation.json', 'installation-suite.json', 'Axolithe.exe', 'actuelle.json'];
  try {
    await ouvrir();
    await vue.jusqu_a(`installeur.etat.ecran === 'accueil' && installeur.etat.conseils.length > 0`);
    await vue.presser('Installer');
    // Choisi pendant que le programme se pose : il se télécharge ensuite, et la croix tombe pendant l'installation.
    await vue.jusqu_a('Boolean(installeur.etat.parcours)');
    await vue.evaluer(`window.ipc.postMessage(JSON.stringify({ type: 'modele', modele: { genre: 'conseille', id: installeur.etat.conseils.at(-1).id } }))`);
    await telecharge(0);
    await vue.jusqu_a('Boolean(installeur.etat.parcours?.programme)', 60_000);
    const premiere = await croix('1-premiere-installation');
    assert.deepEqual(premiere.boutons, ['Continuer', 'Reprendre plus tard', 'Tout retirer']);
    console.log('✓ première installation :', premiere.boutons.join(', '));
    await vue.presser('Continuer');
    // Le courant coupé, le programme posé.
    vue.processus.kill();
    await attendre(800);
    for (const nom of reste) assert.ok(existsSync(join(maison, nom)), nom);
    await ouvrir();
    await vue.jusqu_a(`installeur.etat.ecran === 'deja'`);
    assert.equal(await vue.evaluer(`document.querySelector('#colonne > h1').textContent`), 'L’installation n’est pas finie');
    let deja = demandes.length;
    await vue.presser('Terminer');
    await telecharge(deja);
    const rouverte = await croix('2-installation-reprise');
    assert.deepEqual(rouverte.boutons, ['Continuer', 'Reprendre plus tard']);
    console.log('✓ reprise :', rouverte.titre, '·', rouverte.phrase, '·', rouverte.boutons.join(', '));
    await vue.presser('Reprendre plus tard');
    for (let i = 0; vue.processus.exitCode === null; i++) {
      assert.ok(i < 300, 'la fenêtre se ferme');
      await attendre(100);
    }
    for (const nom of reste) assert.ok(existsSync(join(maison, nom)), `${nom} reste`);
    console.log('✓ « Reprendre plus tard » : fermée, rien d’enlevé');
    await ouvrir();
    await vue.jusqu_a(`installeur.etat.ecran === 'deja'`);
    deja = demandes.length;
    await vue.presser('Terminer');
    await telecharge(deja);
    console.log('✓ rouverte : le modèle qui restait se télécharge de nouveau');
    assert.deepEqual(vue.erreurs, []);
  } finally {
    await vue?.fermer();
    await attendre(800);
    muet.closeAllConnections();
    muet.close();
    rmSync(bac, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  }
}
