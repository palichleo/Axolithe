// La porte (Léo, 29/12/2026) : avant qu'une version parte chez les gens, de vieilles copies publiées la prennent ici, avec son
// manifeste signé servi par cet ordinateur. Une mise à jour simple pour chacune, et trois ratés : GitHub refuse d'abord, un
// antivirus retire le programme neuf, le courant se coupe juste après la bascule. À la fin de chacun, un Axolithe ouvert, avec sa
// conversation. `publier.mjs signer` l'appelle ; une version qui n'y passe pas n'est pas envoyée.
//
// Rien ne sort de cet ordinateur, rien ne touche à l'Axolithe installé : tout est sous une racine d'essai du dossier temporaire,
// son registre et ses raccourcis d'essai compris, effacée à la fin. Aucune fenêtre ne s'ouvre.
import { execFile, execFileSync, spawn } from 'node:child_process';
import { avant } from '../../public/ancien-nom.mjs';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { promisify } from 'node:util';

const AVANT = avant('axolithe').toUpperCase();
/** Les réglages d'Axolithe, sous ses deux noms, et le mandataire de l'ordinateur : une copie d'essai n'en reçoit aucun. */
const A_LUI = new RegExp(`^(AXOLITHE|${AVANT})_(?!CLE_PUBLIQUE_ESSAI$)|_PROXY$`, 'i');

const PHRASE = 'Un phare dans la brume';
/** Le temps d'une mise à jour, sur un ordinateur lent. */
const DELAI = 240_000;
const pause = ms => new Promise(suite => setTimeout(suite, ms));
const lire = fichier => {
  try {
    return JSON.parse(readFileSync(fichier, 'utf8'));
  } catch {
    return null;
  }
};
/** Ce que `condition` rend de vrai ; `sinon` : la phrase dite quand il ne vient pas. */
async function jusqu_a(condition, sinon, delai = DELAI) {
  for (const fin = Date.now() + delai; ; await pause(150)) {
    const vu = await Promise.resolve().then(condition).catch(() => null);
    if (vu) return vu;
    if (Date.now() > fin) throw new Error(sinon);
  }
}

/** Le canal, comme GitHub le servirait. `refus` : le nombre de demandes à refuser d'abord. */
async function servir(canal) {
  const site = {
    refus: 0,
    serveur: createServer((demande, reponse) => {
      const nom = demande.url.split(/[/?]/).at(1);
      if (site.refus > 0) return (site.refus--, reponse.writeHead(503).end());
      if (!['canal.json', 'canal.json.sig'].includes(nom)) return reponse.writeHead(404).end();
      reponse.end(readFileSync(join(canal, nom)));
    }),
  };
  await new Promise(suite => site.serveur.listen(0, '127.0.0.1', suite));
  site.adresse = `http://127.0.0.1:${site.serveur.address().port}/canal.json`;
  return site;
}

/** Une copie de `version`, posée par son propre installeur, comme chez quelqu'un. */
class Copie {
  constructor({ version, installeur }, neuve, paquet, canal) {
    Object.assign(this, { version, installeur, neuve, paquet, nom: `une copie de la ${version}` });
    this.bac = mkdtempSync(join(tmpdir(), 'axolithe-porte-'));
    this.racine = join(this.bac, 'Chez Zoé');
    this.donnees = join(this.racine, 'Donnees');
    // Rien de l'Axolithe de cet ordinateur, et rien vers l'extérieur. (Une version d'avant lit ses réglages sous l'ancien nom.)
    this.env = Object.fromEntries(Object.entries(process.env).filter(([nom]) => !A_LUI.test(nom)));
    const dites = { COFFRE: 'memoire', CONFIGURATION: join(this.racine, 'Configuration'), FOURNISSEURS: 'http://127.0.0.1:9', CHECK_NO_GPU: '1', CANAL_ADRESSE: canal };
    for (const [nom, valeur] of Object.entries(dites)) this.env[`AXOLITHE_${nom}`] = this.env[`${AVANT}_${nom}`] = valeur;
    Object.assign(this.env, { HTTPS_PROXY: 'http://127.0.0.1:9', NO_PROXY: '127.0.0.1,localhost' });
  }
  async poser() {
    mkdirSync(this.racine, { recursive: true });
    await promisify(execFile)(this.installeur, ['--sans-fenetre', '--sans-moteurs', '--racine-essai', this.racine], { env: this.env, windowsHide: true }).catch(erreur => {
      // (Sa dernière phrase : un dossier d’essai trop profond passait pour un installeur cassé.)
      const dit = `${erreur.stdout ?? ''}${erreur.stderr ?? ''}`.trim().split('\n').at(-1);
      throw new Error(`l’installeur de la ${this.version} ne marche plus sur cet ordinateur${dit ? ` (${dit.trim()})` : ''}`);
    });
    const programmes = join(this.racine, 'Programmes');
    this.maison = join(programmes, readdirSync(programmes)[0]);
    this.lanceur = join(this.maison, readdirSync(this.maison).find(nom => ['axolithe.exe', avant('axolithe.exe')].includes(nom.toLowerCase())));
    await this.ouvrir();
    this.conversation = crypto.randomUUID();
    const messages = [{ role: 'user', content: PHRASE }, { role: 'assistant', content: 'D’accord.' }];
    await this.demander('history/save', { id: this.conversation, messages });
    await this.verifier(this.version, 'à peine installée');
  }
  instance() {
    return lire(join(this.donnees, 'axolithe.instance')) ?? lire(join(this.donnees, avant('axolithe.instance')));
  }
  async ouvrir(quand = 'à peine installée') {
    spawn(this.lanceur, ['serve', '--port', '0', '--data-dir', this.donnees], { env: this.env, detached: true, windowsHide: true, stdio: 'ignore' }).unref();
    await jusqu_a(async () => (this.port = this.instance()?.port) && (await this.bref()), `${this.nom} ne s’ouvre pas, ${quand}`);
  }
  adresse(route) {
    return `http://127.0.0.1:${this.port}/api/${route}`;
  }
  /** Le serveur prêt, ou rien. */
  async bref() {
    const lu = await (await fetch(this.adresse('bootstrap?brief=1'), { signal: AbortSignal.timeout(3000) })).json();
    return lu.token && !lu.updating && lu;
  }
  async demander(route, corps) {
    const { token } = await this.bref();
    const reponse = await fetch(this.adresse(route), { method: corps ? 'POST' : 'GET', headers: { authorization: `Bearer ${token}`, 'content-type': 'application/json' }, body: corps && JSON.stringify(corps) });
    return { statut: reponse.status, ...(await reponse.json()) };
  }
  /** « Rechercher », autant de fois qu'il faut, comme quelqu'un qui insiste. */
  chercher() {
    return jusqu_a(async () => (await this.demander('updates?refresh=1')).version === this.neuve, `${this.nom} ne voit pas la ${this.neuve}`, 60_000);
  }
  /** « Mettre à jour », jusqu'à ce qu'elle soit posée à côté ; le paquet est déjà là : rien à demander à GitHub. */
  async preparer() {
    const ou = join(this.maison, 'versions', '.telechargements'),
      sous = basename(this.maison).toLowerCase().includes(avant('axolithe')) ? avant('axolithe') : 'axolithe';
    mkdirSync(ou, { recursive: true });
    copyFileSync(this.paquet, join(ou, `${sous}-${this.neuve}-windows-x86_64.zip`));
    this.session = { messages: [], images: [], conversationId: null, title: '', prompt: 'mon brouillon' };
    await this.demander('updates/install', { session: this.session });
    await jusqu_a(async () => (await this.demander('updates/install')).state === 'ready', `la ${this.neuve} ne se pose pas dans ${this.nom}`);
  }
  /** Axolithe redémarre ; rien n'est attendu. */
  async redemarrer() {
    this.jeton = (await this.bref()).token;
    const { statut, error } = await this.demander('updates/restart', { session: this.session });
    if (statut >= 400) throw new Error(`${this.nom} refuse de redémarrer (${error})`);
  }
  /** Le serveur suivant est là, dans cette version, avec la conversation. */
  async verifier(version, quand) {
    const vu = await jusqu_a(async () => { const b = await this.bref(); return b && b.token !== this.jeton && b; }, `${this.nom} reste fermée ${quand}`);
    if (vu.version !== version) throw new Error(`${this.nom} est à la ${vu.version}, pas à la ${version}, ${quand}`);
    const relue = await this.demander(`history/${this.conversation}`);
    if (!JSON.stringify(relue.messages ?? '').includes(PHRASE)) throw new Error(`la conversation d’${this.nom} n’est plus là ${quand}`);
  }
  /** Le courant coupé : tout ce qui tourne sous sa racine s'arrête net. */
  couper() {
    const ici = this.racine.replaceAll("'", "''");
    execFileSync('powershell.exe', ['-NoProfile', '-Command', `Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith('${ici}', 'OrdinalIgnoreCase') } | Stop-Process -Force`], { windowsHide: true, stdio: 'ignore' });
  }
  /** Ce qui aide à comprendre un raté. */
  traces() {
    const journaux = join(this.donnees, 'journaux'),
      noms = ['update-status.json', 'mises-a-jour/relance.log', ...(existsSync(journaux) ? readdirSync(journaux).map(nom => `journaux/${nom}`) : [])];
    return noms.filter(nom => existsSync(join(this.donnees, nom))).map(nom => `--- ${nom}\n${readFileSync(join(this.donnees, nom), 'utf8').slice(-4000)}`).join('\n');
  }
  async retirer() {
    this.couper();
    await promisify(execFile)(this.installeur, ['--sans-fenetre', '--racine-essai', this.racine, '--desinstaller', '--avec-donnees', '--avec-modeles'], { env: this.env, windowsHide: true }).catch(() => {});
    rmSync(this.bac, { recursive: true, force: true, maxRetries: 30, retryDelay: 300 });
  }
}

const SCENES = {
  async 'GitHub refuse deux fois, puis répond'(copie, site) {
    site.refus = 2;
    await copie.chercher();
    await copie.preparer();
    await copie.redemarrer();
    await copie.verifier(copie.neuve, 'après la mise à jour');
  },
  async 'un antivirus retire le programme neuf, puis le rend'(copie) {
    await copie.chercher();
    await copie.preparer();
    rmSync(join(copie.maison, 'versions', copie.neuve, 'axolithe.exe'));
    await copie.redemarrer();
    await copie.verifier(copie.version, 'quand un antivirus retire la version neuve');
    await jusqu_a(() => ['rolled-back', 'error'].includes(lire(join(copie.donnees, 'update-status.json'))?.state), `${copie.nom} ne finit pas son retour`);
    // « Réessayer ». (Les versions d'avant n'avaient pas ce bouton.)
    rmSync(join(copie.donnees, 'mises-a-jour', 'version-refusee.json'), { force: true });
    await copie.chercher();
    await copie.preparer();
    await copie.redemarrer();
    await copie.verifier(copie.neuve, 'après la mise à jour');
  },
  async 'le courant se coupe juste après la bascule'(copie) {
    await copie.chercher();
    await copie.preparer();
    await copie.redemarrer();
    await jusqu_a(() => lire(join(copie.maison, 'actuelle.json'))?.version === copie.neuve, `${copie.nom} ne passe pas à la ${copie.neuve}`);
    copie.couper();
    await copie.ouvrir('après une coupure de courant');
    await copie.verifier(copie.neuve, 'après une coupure de courant');
  },
};

/**
 * Lève la phrase de ce qui ne va pas. `paquet` : celui de `version`, tel que tout le monde le télécharge ; `canal` : le dossier de
 * son manifeste signé ; `anciennes` : { version, installeur }, de la plus vieille à la plus récente.
 */
export async function porte({ version, paquet, canal, anciennes, dire = console.log }) {
  if (!anciennes.length) return dire('Aucune version publiée avant celle-ci : rien à essayer.');
  const site = await servir(canal),
    debut = Date.now(),
    [github, antivirus, courant] = Object.keys(SCENES),
    // La plus vieille par le chemin simple ; la plus récente, que presque tous ont, par tous les autres.
    jeu = [[anciennes[0], github], [anciennes.at(-1), antivirus], [anciennes.at(-1), courant]];
  try {
    for (const [ancienne, scene] of jeu) {
      const copie = new Copie(ancienne, version, paquet, site.adresse);
      try {
        await copie.poser();
        await SCENES[scene](copie, site);
        dire(`✓ de la ${ancienne.version} à la ${version}, ${scene} (${Math.round((Date.now() - debut) / 1000)} s)`);
      } catch (erreur) {
        throw Object.assign(erreur, { traces: copie.traces() });
      } finally {
        await copie.retirer();
      }
    }
  } finally {
    site.serveur.closeAllConnections();
    site.serveur.close();
  }
}
