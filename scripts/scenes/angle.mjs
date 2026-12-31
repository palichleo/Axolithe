/** Un autre angle demandé au Chat : la carte d'une vidéo, d'une image, une caméra qui tourne ; puis le Studio ouvert depuis elle. */
import { copyFile, readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { auPetitChat, enCours } from './fil.mjs';
import { poser } from './prises.mjs';

const RACINE = fileURLToPath(new URL('../..', import.meta.url)),
  fiche = async nom => JSON.parse(await readFile(join(RACINE, 'runner/families', nom + '.json'), 'utf8')),
  ici = (azimuth, elevation = 0) => ({ azimuth, elevation, distance: 1 });

/** Le peintre des images du dépôt à la place de la vidéo de la maquette : quelqu'un, dont l'angle se lit. */
async function propose(a, question, mots, sienne, numero = 5) {
  let ids = {};
  const image = `data:image/webp;base64,${(await readFile(join(RACINE, 'docs/images/peintre.webp'))).toString('base64')}`,
    appel = { id: 'appel-angle', type: 'function', function: { name: 'change_angle', arguments: '{}' } };
  let demande = null;
  const { vue, dire } = await enCours(a, [{ role: 'user', content: question }], { ms: 5000, texte: mots, etapes: [{ genre: 'pense', ms: 4000, resume: '' }] }, {
    titre: 'Le peintre',
    async pendant(id) {
      ids = (await poser(a)).ids;
      await copyFile(join(RACINE, 'docs/videos/peintre.mp4'), join(a.donnees, 'output/video/p-video.webm'));
      const { conversation } = await a.js(`(async () => { const { token } = await (await fetch('/api/bootstrap?brief=1')).json();
        const { conversations = [] } = await (await fetch('/api/history', { headers: { Authorization: 'Bearer ' + token } })).json();
        return { conversation: conversations.find(une => une.id !== ${JSON.stringify(id)})?.id }; })()`);
      const lu = await a.js(`(async () => { const { token } = await (await fetch('/api/bootstrap?brief=1')).json();
          return (await fetch('/api/studio', { headers: { Authorization: 'Bearer ' + token } })).json(); })()`),
        catalogue = await a.poster('/api/essai/studio', {});
      const { refilm } = await fiche('ltx25_refilm');
      catalogue.tools.refilm_video = [{ id: 'refilm', name: 'Changer d’angle (LTX 2.5)', media: 'video', verb: 'refilm_video', family: 'ltx25_refilm', roles: { source: { count: 1, media: ['video'], required: true } }, settings: [], loras: [], refilm: { ...refilm, multipleOf: 32 } }];
      await a.remplacer('/api/studio', { ...lu, ...catalogue, enabled: true });
      demande = {
        requestId: 'demande-1', approvalToken: 'jeton-1', call: appel, workflowName: 'LTX 2.5', autoAllow: false, choix: [], ...sienne,
        plan: { prompt: '', references: [{ output_id: ids[numero], output_index: 0, output_conversation: conversation }] },
      };
      demande.cadre = { ...sienne.cadre, image };
      // (La même conversation, de nouveau la plus récente : celle qui s'ouvre.)
      await a.poster('/api/history/save', { id, messages: [{ role: 'user', content: question }], incomplete: true, projectId: 'inbox' });
    },
  });
  await dire({ quoi: 'proposition', demande });
  await dire({ quoi: 'etat', etat: 'attente', tour: { ...vue, etat: 'attente', attente: demande, etape: { genre: 'attend', pour: 'cree', resume: 'LTX 2.5', reponse: true, ms: 1000 } } });
  await a.pause(1100);
}
const VIDEO = { tool: 'refilm_video', mediaType: 'video', resolution: { width: 1024, height: 576 }, cadre: { media: 'video', largeur: 1024, hauteur: 576, secondes: 5.04 }, expected: 190 },
  profil = a => propose(a, 'refilme la vidéo 5 de profil gauche vue un peu d’en haut', 'La même vidéo, de profil gauche, la caméra un peu plus haut.', { ...VIDEO, refilm: { camera: ici(-76, 24) } });

const scenes = {
  'angle-video': profil,
  'angle-tourne': a => propose(a, 'tourne autour de lui, de face à profil', 'La caméra tourne autour de lui, de face à son profil droit.', { ...VIDEO, expected: undefined, refilm: { camera: ici(90), camera_start: ici(0) } }),
  'angle-impossible': a => propose(a, 'et de dos ?', 'De dos, ce modèle ne sait pas : voici ce qu’il fait de plus proche.', { ...VIDEO, notes: ['Cet angle (dos) ne se fait pas : voici le plus proche.'], refilm: { camera: ici(90) } }),
  'angle-image': a =>
    propose(a, 'montre-moi l’image 4 de trois quarts, d’en bas', 'La même image, de trois quarts gauche, vue d’en bas.', {
      tool: 'create_image', resolution: { width: 1344, height: 768 }, cadre: { media: 'image', largeur: 1344, hauteur: 768 }, camera: { move: 'turn:front_left:low:medium', speed: 'normal' },
    }, 4),
  'angle-petit-chat': async a => {
    await profil(a);
    await auPetitChat(a);
  },
  'angle-studio': async a => {
    await profil(a);
    await a.js(`[...document.querySelectorAll('.demande button')].find(un => un.textContent.trim() === 'Ouvrir dans le Studio').click()`);
    await a.attendre(`document.querySelector('#studio-view .camera-sortie')`, 12_000);
    await a.pause(1500);
  },
};
for (const scene of Object.values(scenes)) scene.seule = true;
export default scenes;
