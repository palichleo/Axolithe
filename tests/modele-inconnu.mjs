/**
 * Un modèle de création que la page ne connaît pas : sa fiche seule dit ce qu'elle décide pour lui (les réglages qu'une
 * prise montre, les mots de ses pièces, son étiquette, ce que la caméra dit à d'autres), comme pour les modèles livrés.
 */
import test from 'node:test';
import assert from 'node:assert/strict';
import { poserLesFiches } from '../public/fiches.mjs';
import { details, hasPrompt } from '../public/media-details.mjs';
import { givenWord, roleWord } from '../public/media-window.mjs';
import { ballFor, cameraFor } from '../public/camera-gesture.mjs';

const FICHES = [
  {
    family: 'neuve',
    model: { name: 'Neuve 3', order: 1 },
    tasks: ['create_image'],
    parameters: { prompt: {}, camera: { choices: ['orbit_left', 'orbit_right'] } },
    shown: ['shift'],
    camera: { create_image: 'angle' },
    roles: { reference_image: { word: 'Invité', given: 'Convive' } },
  },
  { family: 'loupe', model: { name: 'Loupe', order: 2 }, tasks: ['upscale'], parameters: {}, roles: {} },
  { family: 'releve', model: { name: 'Relevé', order: 3 }, tasks: ['create_video'], parameters: {}, roles: {}, mockup: { lora: 'Gris' } },
];

test('les réglages montrés d’une prise, les mots de ses pièces : ceux que la fiche dit', () => {
  poserLesFiches(FICHES);
  const take = pipeline => ({ prompt: 'Une barque', parameters: { pipeline, steps: 8, shift: 3 } }),
    said = pipeline => details(take(pipeline), 'image').map(line => line.key).filter(key => ['steps', 'shift'].includes(key));
  assert.deepEqual(said('neuve'), ['shift']);
  // Sans fiche (un modèle retiré) : tout ce que la fenêtre sait dire.
  assert.deepEqual(said('partie'), ['steps', 'shift']);
  assert.equal(hasPrompt(take('neuve'), 'image'), true);
  assert.equal(hasPrompt(take('loupe'), 'image'), false);
  assert.deepEqual([roleWord('reference_image', 'image', 'neuve'), givenWord('reference_image', take('neuve'))], ['Invité', 'Convive']);
  assert.equal(roleWord('source_video', 'video', 'loupe'), 'Vidéo de départ');
  assert.equal(givenWord('source_video', { mediaType: 'video', parameters: { pipeline: 'loupe' } }), 'Upscale');
});

test('ce que la caméra ne fait pas : dit, sans nommer qui le ferait (sa licence peut avoir des conditions)', () => {
  poserLesFiches(FICHES);
  const dits = [cameraFor('turn', { end: { azimuth: 180, elevation: 0, distance: 1 } }, 'Loupe').why, cameraFor(true, ballFor({ move: 'orbit_left', speed: 'normal' }), 'Loupe').why];
  for (const why of dits) {
    assert.match(why, /^Loupe /);
    assert.doesNotMatch(why, /Neuve 3|Relevé/);
  }
  poserLesFiches([]);
});
