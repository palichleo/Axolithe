/**
 * Les feuilles de calcul (public/chat/feuille/, public/prises/feuille*.mjs) : leur carte dans le fil, et ouvertes dans la vue des
 * prises. L'outil, le moteur et le serveur sont les vrais (`POST /api/essai/feuille`) ; seuls les mots de la conversation sont écrits.
 */
import { enCours, finie, ouvrir, ouvrirLaTrace, passage } from './fil.mjs';

export const POUTRE = {
  demande: 'Ma poutre de garage est un IPE 300 de 6 m, avec 12 kN par mètre dessus. Est-ce que ça passe ?',
  reponse: 'Oui. Elle plie de 11,5 mm, et la limite est de 20 mm. L’acier (210 GPa) et le profil sont de mémoire : vérifiez-les.',
  lignes: `title: Poutre sur deux appuis
q [kN/m] = 12 | Charge
L [m] = 6 | Longueur
E [GPa] = 210 | Acier
I [cm4] = 8356 | Profil | IPE 300
M [kN.m] = q*L^2/8 | Moment
check M = max(q*x*(L - x)/2, x = 0..L)
f [mm] = 5*q*L^4/(384*E*I) | Flèche
limit f <= L/300 | Limite
curve q*x*(L - x)/2, x = 0..L | Moment le long de la poutre
answer: La poutre passe : elle plie de {f}, sous la limite de {limit f}.
answer if broken: La poutre ne passe pas : elle plie de {f}, pour {limit f} au plus.
not checked: le flambement et l’effort tranchant`,
};
export const PRET = {
  demande: '220 000 € sur 20 ans à 3,4 %, ça fait combien par mois ?',
  reponse: '1 264,64 € par mois. Les intérêts coûtent 83 512,52 € en tout.',
  lignes: `title: Prêt de la maison
C [€] = 220000 | Capital
r [%/an] = 3.4 | Taux
D [ans] = 20 | Durée
n [mois] = 12*D | Mensualités
M [€] = C*(r/12)/(1 - (1 + r/12)^-n) | Mensualité
table T: k = 1..n | Échéances
T.i [€] = prev(T.R, C)*r/12 | Intérêts
T.c [€] = M - T.i | Rendu
T.R [€] = prev(T.R) - T.c | Reste
group T by 12: sum T.i, T.c | Année
check M = (sum(T.c) + sum(T.i))/n
I [€] = sum(T.i) | Coût du crédit
curve T.R | Reste à rendre
answer: {M} par mois, dont {I} d’intérêts en tout.`,
};
export const BUDGET = {
  demande: 'Je gagne 2 150 € par mois. Loyer 820, courses 380, essence 140, abonnements 65. Il me reste combien ?',
  reponse: 'Il vous reste 745 € par mois, soit 34,7 % de ce que vous gagnez.',
  lignes: `title: Budget du mois
G [€] = 2150 | Revenus
table B: Loyer, Courses, Essence, Abonnements | Dépenses
B.x [€] = 820, 380, 140, 65 | Montant
B.p [%] = B.x/G | Part des revenus
R [€] = G - sum(B.x) | Reste
s [%] = R/G | Part qui reste
answer: Il reste {R} par mois, soit {s} des revenus.`,
};

/** La conversation, chaque feuille faite par le vrai outil. Rend son identifiant. */
export async function avecFeuilles(a, feuilles, { changer = null } = {}) {
  await a.poster('/api/preferences', { saveHistory: true });
  await a.poster('/api/history/clear', { confirm: true });
  const demandes = feuilles.map(({ demande }) => ({ role: 'user', content: demande })),
    id = crypto.randomUUID(),
    messages = [];
  for (const [rang, { demande, reponse, lignes }] of feuilles.entries()) {
    messages.push(demandes[rang]);
    const appel = { lines: lignes },
      { texte, feuille } = await a.poster('/api/essai/feuille', { conversationId: id, messages: demandes.slice(0, rang + 1), appel });
    if (!feuille) throw new Error(`${demande}\n${texte}`);
    const cle = `calcul-${rang}`;
    messages.push(
      ...passage('', [
        {
          appel: { id: cle, type: 'function', function: { name: 'worksheet', arguments: JSON.stringify(appel) } },
          resultat: { role: 'tool', tool_call_id: cle, content: texte },
          etape: { genre: 'calcule', resume: feuille.titre, ms: 12, appel: cle, feuille: { numero: feuille.numero, version: feuille.version } },
        },
      ]),
      ...passage(reponse, [], { bilan: { ms: 21_000, lus: 905, ecrits: 62 } }),
    );
  }
  await a.poster('/api/history/save', { id, messages, incomplete: false, projectId: 'inbox' });
  await a.poster('/api/history/rename', { id, title: 'Des comptes' });
  if (changer) await a.poster(`/api/feuilles/${id}/1/changer`, changer);
  await ouvrir(a, 2);
  await a.attendre(`document.querySelectorAll('.carte-dit').length === ${feuilles.length}`, 8000);
  return id;
}
export async function ouvrirLaFeuille(a) {
  await a.clic('.carte-feuille .creation-image');
  await a.attendre(`document.querySelector('.feuille:not([hidden]) .rang-etape .katex')`, 8000);
  await a.souris(8, 400);
  await a.pause(900);
}
const taper = (nom, texte) => `(() => {
  const champ = document.querySelector('[data-nom="${nom}"] input');
  champ.focus(); champ.value = ${JSON.stringify(texte)}; champ.dispatchEvent(new Event('input', { bubbles: true }));
})()`;

/** Le piège des tours par minute, refusé par le vrai outil : aucune carte, la réponse vient sans feuille, et l'étape dit pourquoi. */
const MOTEUR = {
  demande: 'Un moteur donne 100 N·m à 1500 tr/min. Ça fait quelle puissance en kW ?',
  reponse: '15,7 kW : le couple multiplié par la vitesse en radians par seconde (1500 tr/min font 157 rad/s).',
  lignes: 'title: Puissance du moteur\nC [N.m] = 100 | Couple\nn [tr/min] = 1500 | Vitesse\nP [kW] = C*n | Puissance\nanswer: {P}.',
};

const scenes = {
  'feuille-fil': a => avecFeuilles(a, [BUDGET, POUTRE]),
  'feuille-prepare': a =>
    enCours(a, [{ role: 'user', content: POUTRE.demande }], { ms: 6000, etat: 'outil', etape: { genre: 'calcule', resume: 'Poutre sur deux appuis', appel: 'calcul-0', ms: 3000 } }, { titre: 'Des comptes' }),
  'feuille-refusee': async a => {
    await a.poster('/api/preferences', { saveHistory: true });
    await a.poster('/api/history/clear', { confirm: true });
    const id = crypto.randomUUID(),
      demande = { role: 'user', content: MOTEUR.demande },
      appel = { lines: MOTEUR.lignes },
      { texte, feuille } = await a.poster('/api/essai/feuille', { conversationId: id, messages: [demande], appel });
    if (feuille) throw new Error(`acceptée :\n${texte}`);
    const messages = [
      demande,
      ...passage('', [
        {
          appel: { id: 'calcul-0', type: 'function', function: { name: 'worksheet', arguments: JSON.stringify(appel) } },
          resultat: { role: 'tool', tool_call_id: 'calcul-0', content: texte },
          etape: { genre: 'calcule', resume: 'Puissance du moteur', ms: 12, appel: 'calcul-0', issue: 'echec' },
        },
      ]),
      ...passage(MOTEUR.reponse, [], { bilan: { ms: 14_000, lus: 905, ecrits: 210 } }),
    ];
    await finie(a, messages, 'Des comptes');
    await ouvrirLaTrace(a);
    await a.js(`[...document.querySelectorAll('.message.assistant .ligne')].find(ligne => /Calcul/.test(ligne.textContent)).click()`);
    await a.attendre(`/2\\*pi/.test(document.getElementById('messages').textContent)`, 4000);
    await a.pause(900);
  },
  'feuille-question': async a => {
    await avecFeuilles(a, [POUTRE]);
    await ouvrirLaFeuille(a);
    await a.clic('[data-cle="M"] .rang-signe');
    await a.js(`[...document.querySelectorAll('.rang-gestes .bouton')].at(-1).click()`);
    await a.attendre(`/pourquoi « Moment » vaut/.test(document.getElementById('prompt').value)`, 4000);
    await a.pause(900);
  },
  'feuille-ouverte': async a => {
    await avecFeuilles(a, [POUTRE]);
    await ouvrirLaFeuille(a);
  },
  'feuille-pret': async a => {
    await avecFeuilles(a, [PRET]);
    await ouvrirLaFeuille(a);
  },
  'feuille-budget': async a => {
    await avecFeuilles(a, [BUDGET]);
    await ouvrirLaFeuille(a);
  },
  'feuille-depassee': async a => {
    await avecFeuilles(a, [POUTRE]);
    await ouvrirLaFeuille(a);
    await a.js(taper('L', '8'));
    await a.attendre(`/ne passe pas/.test(document.querySelector('.feuille-pied').textContent)`, 4000);
  },
  'feuille-impossible': async a => {
    await avecFeuilles(a, [POUTRE]);
    await ouvrirLaFeuille(a);
    await a.js(taper('L', '-6'));
    await a.attendre(`document.querySelector('.feuille.en-panne')`, 4000);
  },
  'feuille-petit-chat': async a => {
    await avecFeuilles(a, [POUTRE]);
    await ouvrirLaFeuille(a);
    await a.clic('#agent-open');
    await a.attendre(`document.body.dataset.chat === 'open'`, 4000);
    await a.souris(8, 400);
    await a.pause(900);
  },
  'feuille-comparee': async a => {
    await avecFeuilles(a, [POUTRE], { changer: { nom: 'q', texte: '15' } });
    await a.clic('.carte-feuille .creation-image');
    await a.attendre(`document.querySelector('.feuille:not([hidden]) .rang-etape .katex')`, 8000);
    await a.js(`document.querySelectorAll('.media-fil-take')[0].click()`);
    await a.attendre(`document.querySelector('.feuille-version')?.textContent === 'v2'`, 4000);
    await a.clic('[data-action="comparer"]');
    await a.js(`document.querySelector('[data-cle="f"] .rang-signe').click()`);
    await a.pause(600);
  },
};
for (const scene of Object.values(scenes)) scene.seule = true;
export default scenes;
