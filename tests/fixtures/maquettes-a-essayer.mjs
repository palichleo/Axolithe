/**
 * Des maquettes que l'agent essaie (`preview`, `try`), et ce qu'il doit lire de chaque geste : le contrôle d'interface les ouvre dans
 * un vrai navigateur (scripts/check-ui.mjs). `lit` : ses lignes, dans l'ordre, sans le début (« accueil.html (version 1…) »).
 */
const page = (corps, style = '') => `<!doctype html>
<html lang="fr">
<style>
  body { margin: 0; padding: 20px; font: 16px system-ui; background: #fff; color: #111; }
  button { padding: 8px 16px; }
${style}
</style>
<body>
${corps}
</body>
</html>`;

export const MAQUETTES_A_ESSAYER = [
  {
    nom: 'bouton-mort',
    html: page(`<h1>Accueil</h1>
<button id="b">Commander</button>
<button class="menu">Menu</button>
<script>
  document.querySelector('.menu').onclick = () => document.querySelector('.menu').classList.toggle('ouvert');
</script>`),
    try: ['click Commander', 'click Menu'],
    lit: ['1. click Commander: nothing changed', '2. click Menu: nothing visible changed, only the code of <button.menu> (line 11)'],
  },
  {
    nom: 'formulaire',
    html: page(`<form id="f">
  <label>Nom <input name="nom" required></label>
  <label for="m">E-mail :</label> <input id="m" type="email" required>
  <button>Envoyer</button>
</form>
<p id="r"></p>
<script>
  f.addEventListener('submit', evenement => {
    evenement.preventDefault();
    setTimeout(() => (r.textContent = 'Merci ' + f.nom.value), 1500);
  });
</script>`),
    try: ['click Envoyer', 'type Ana in Nom', 'type ana@exemple.fr in E-mail', 'click Envoyer'],
    lit: [
      '1. click Envoyer: not sent, "Nom" (line 10) is required, "E-mail" (line 11) is required',
      '2. type Ana in Nom: the field says "Ana"',
      '3. type ana@exemple.fr in E-mail: the field says "ana@exemple.fr"',
      '4. click Envoyer: "Merci Ana" appears (line 14)',
    ],
  },
  {
    nom: 'sans-reponse',
    html: page(`<form><input placeholder="Votre recherche"><button>Chercher</button></form>`),
    try: ['type vélo in Votre recherche', 'press Enter'],
    lit: ['1. type vélo in Votre recherche: the field says "vélo"', '2. press Enter: nothing changed: the form was sent, but no script answers it'],
  },
  {
    nom: 'onglets',
    html: page(`<div role="tablist"><button role="tab" data-t="a">Résumé</button><button role="tab" data-t="b">Prix</button></div>
<section id="a">Un vélo léger</section>
<section id="b" hidden>À partir de 900 €</section>
<script>
  document.querySelectorAll('[role=tab]').forEach(tab => tab.addEventListener('click', () => {
    a.hidden = tab.dataset.t !== 'a';
    b.hidden = tab.dataset.t !== 'b';
  }));
</script>`),
    try: ['click Prix', 'click prix'],
    lit: ['1. click Prix: "À partir de 900 €" appears (line 11); "Un vélo léger" goes away', '2. click prix: nothing changed'],
  },
  {
    nom: 'menu-large',
    html: page(
      `<button id="m">Menu</button>
<nav id="n">Accueil Boutique Contact</nav>
<script>m.onclick = () => n.classList.toggle('ouvert');</script>`,
      '  #n { display: none; position: absolute; left: 600px; width: 400px; background: #eee; }\n  #n.ouvert { display: block; }',
    ),
    try: ['click Menu'],
    lit: ['1. click Menu: "Accueil Boutique Contact" appears (line 11)', 'After that, 1 new problem:', '- line 11: <nav.ouvert> goes 200 px past the right edge of the screen'],
  },
  {
    nom: 'fenetre',
    html: page(`<button id="o">Aide</button>
<dialog id="d"><p>Appelez-nous</p><form method="dialog"><button>Fermer</button></form></dialog>
<script>o.onclick = () => d.showModal();</script>`),
    try: ['click Aide', 'press Escape', 'click Aide', 'click Fermer'],
    lit: [
      '1. click Aide: "Appelez-nous" appears (line 10), "Fermer" appears (line 10)',
      '2. press Escape: "Appelez-nous" goes away, "Fermer" goes away',
      '3. click Aide: "Appelez-nous" appears (line 10), "Fermer" appears (line 10)',
      '4. click Fermer: "Appelez-nous" goes away, "Fermer" goes away',
    ],
  },
  {
    nom: 'question',
    html: page(`<ul id="l"><li>Pain <button>Supprimer</button></li><li>Lait <button>Supprimer</button></li></ul>
<button id="v">Vider</button>
<script>
  l.addEventListener('click', e => e.target.matches('button') && confirm('Supprimer cette ligne ?') && e.target.closest('li').remove());
  v.onclick = () => alert('Déjà vide');
</script>`),
    try: ['click Supprimer', 'click Annuler', 'click Supprimer', 'click OK', 'click Vider'],
    lit: [
      '1. click Supprimer (first of 2): it asks "Supprimer cette ligne ?" (answer with "click OK" or "click Annuler")',
      '2. click Annuler: nothing changed',
      '3. click Supprimer (first of 2): it asks "Supprimer cette ligne ?" (answer with "click OK" or "click Annuler")',
      '4. click OK: "Pain" goes away, "Supprimer" goes away',
      '5. click Vider: an alert says "Déjà vide"',
    ],
  },
  {
    nom: 'reglages',
    html: page(`<label>Ville <select id="v"><option>Lyon</option><option>Paris</option></select></label>
<label><input type="checkbox" id="c"> J’accepte</label>
<label>Volume <input type="range" id="r" max="100" value="20"></label> <output id="s">20 %</output>
<script>r.oninput = () => (s.textContent = r.value + ' %');</script>`),
    try: ['choose Paris in Ville', 'click J’accepte', 'type 75 in Volume', 'choose Nice in Ville'],
    lit: [
      '1. choose Paris in Ville: it is now "Paris"',
      '2. click J’accepte: it is now checked',
      '3. type 75 in Volume: the field says "75"; "20 %" becomes "75 %" (line 11)',
      '4. choose Nice in Ville: no "Nice" there. It has: "Lyon", "Paris"',
    ],
  },
  {
    nom: 'taches',
    html: page(`<input id="t" placeholder="Nouvelle tâche"><button id="a">Ajouter</button>
<ul id="l"></ul><p id="n">0 tâche</p>
<script>
  let taches = [];
  const dessiner = () => {
    l.innerHTML = taches.map((une, i) => '<li>' + une + ' <button data-i="' + i + '" aria-label="Supprimer ' + une + '">×</button></li>').join('');
    n.textContent = taches.length + ' tâche' + (taches.length > 1 ? 's' : '');
  };
  a.onclick = () => { taches.push(t.value); t.value = ''; dessiner(); };
  l.onclick = e => { if (e.target.dataset.i) { taches.splice(e.target.dataset.i, 1); dessiner(); } };
</script>`),
    try: ['type Pain in Nouvelle tâche', 'click Ajouter', 'type Lait in Nouvelle tâche', 'click Ajouter', 'click Supprimer Pain'],
    lit: [
      '1. type Pain in Nouvelle tâche: the field says "Pain"',
      '2. click Ajouter: "Nouvelle tâche" is now empty; "0 tâche" becomes "1 tâche" (line 10); "Pain" appears (line 10), "×" appears (line 10)',
      '3. type Lait in Nouvelle tâche: the field says "Lait"',
      '4. click Ajouter: "Nouvelle tâche" is now empty; "1 tâche" becomes "2 tâches" (line 10); "Lait" appears (line 10), "×" appears (line 10)',
      '5. click Supprimer Pain: "2 tâches" becomes "1 tâche" (line 10); "Pain" goes away, "×" goes away',
    ],
  },
  {
    nom: 'jeu',
    html: page(`<canvas id="c" width="200" height="100"></canvas><button id="b">Jouer</button><canvas id="fond" width="60" height="60"></canvas>
<script>
  const p = c.getContext('2d'), f = fond.getContext('2d');
  let x = 0, joue = false, tour = 0;
  (function boucle() {
    if (joue) x += 5;
    p.clearRect(0, 0, 200, 100);
    p.fillRect(x, 20, 10, 10);
    f.fillStyle = 'hsl(' + tour++ + ' 80% 50%)';
    f.fillRect(0, 0, 60, 60);
    requestAnimationFrame(boucle);
  })();
  b.onclick = () => (joue = true);
</script>`),
    try: ['click Jouer'],
    lit: ['1. click Jouer: <canvas#c> (line 9) is redrawn'],
  },
  {
    nom: 'dessin',
    html: page(`<canvas id="c" width="200" height="100"></canvas>
<script>c.onclick = e => c.getContext('2d').fillRect(e.offsetX, e.offsetY, 5, 5);</script>`),
    try: ['click #c'],
    lit: ['1. click #c: <canvas#c> (line 9) is redrawn'],
  },
  {
    nom: 'horloge',
    html: page(`<p id="h"></p><p id="d">Diapo 1</p><button>Commander</button>
<script>
  let n = 1;
  const dire = () => (h.textContent = new Date().toLocaleTimeString('fr') + ' ' + performance.now().toFixed(0));
  dire();
  setInterval(dire, 200);
  setInterval(() => (d.textContent = 'Diapo ' + ++n), 6000);
</script>`),
    try: ['click Commander', 'click Commander', 'click Commander', 'wait 7'],
    lit: [
      /^1\. click Commander: nothing changed( right away\. Later, probably by itself: "Diapo \d" becomes "Diapo \d" \(line 9\))?$/,
      /^2\. click Commander: nothing changed( right away\. Later, probably by itself: "Diapo \d" becomes "Diapo \d" \(line 9\))?$/,
      /^3\. click Commander: nothing changed( right away\. Later, probably by itself: "Diapo \d" becomes "Diapo \d" \(line 9\))?$/,
      /^4\. wait 7: .*becomes "Diapo \d"/,
    ],
  },
  {
    // Des flocons posés et ôtés sans arrêt : le bouton mort ne se cache pas derrière eux, et rien n'est affirmé d'eux.
    nom: 'neige',
    html: page(`<button>Commander</button><button id="b">Ajouter</button><p id="n">0</p><div id="ciel"></div>
<script>
  setInterval(() => {
    const flocon = document.createElement('i');
    flocon.style.cssText = 'position:absolute;width:6px;height:6px;background:#9cf;top:200px;left:' + Math.random() * 600 + 'px';
    ciel.append(flocon);
    setTimeout(() => flocon.remove(), 1500);
  }, 100);
  b.onclick = () => n.textContent++;
</script>`),
    try: ['click Commander', 'click Ajouter'],
    lit: ['1. click Commander: cannot be told, <div#ciel> (line 9) moves by itself; elsewhere, nothing changed', '2. click Ajouter: "0" becomes "1" (line 9)'],
  },
  {
    nom: 'boucle',
    html: page(`<button id="a">Un</button><p id="p"></p><button id="b">Deux</button>
<script>
  a.onclick = () => (p.textContent = 'Bien');
  b.onclick = () => { for (;;); };
</script>`),
    try: ['click Un', 'click Deux', 'click Un'],
    lit: [
      '1. click Un: "Bien" appears (line 9)',
      '2. click Deux: its script never ends (an infinite loop), so the page was stopped. Fix it, then call preview again.',
      'Not tried: 1 more.',
    ],
  },
  {
    nom: 'introuvable',
    html: page(`<nav><a href="#a">Accueil</a></nav><button>Envoyer</button><button hidden>Payer</button><input placeholder="Prénom">`),
    try: ['click Valider', 'click Envoyer'],
    lit: ['1. click Valider: no "Valider" there. It has: "Accueil", "Envoyer", "Prénom"', 'Not tried: 1 more.'],
  },
  {
    nom: 'cache',
    html: page(`<button hidden>Payer</button><button>Panier</button>`),
    try: ['click Payer'],
    lit: ['1. click Payer: "Payer" (line 9) is hidden: do first what shows it'],
  },
  {
    nom: 'erreur',
    html: page(`<button id="b">Calculer</button>
<script>
  b.onclick = () => {
    absente();
  };
</script>`),
    try: ['click Calculer'],
    lit: ['1. click Calculer: script error: Uncaught ReferenceError: absente is not defined (line 12)'],
  },
  {
    nom: 'composant',
    html: page(`<mon-compteur></mon-compteur>
<script>
  customElements.define('mon-compteur', class extends HTMLElement {
    connectedCallback() {
      const ombre = this.attachShadow({ mode: 'closed' });
      ombre.innerHTML = '<b>0</b> <button>Plus</button>';
      ombre.querySelector('button').onclick = () => ombre.querySelector('b').textContent++;
    }
  });
</script>`),
    try: ['click Plus'],
    lit: ['1. click Plus: "0" becomes "1" (line 9)'],
  },
  {
    nom: 'passages',
    html: page(
      `<button id="c">Copier</button>
<details><summary>Livraison</summary>Sous trois jours</details>
<button id="n">Nuit</button>
<button id="g" disabled>Payer</button>
<button id="s">Sonner</button>
<script>
  s.onclick = () => { s.classList.add('rouge'); setTimeout(() => s.classList.remove('rouge'), 300); };
  c.onclick = () => { c.textContent = 'Copié !'; setTimeout(() => (c.textContent = 'Copier'), 1200); };
  n.onclick = () => document.body.classList.toggle('nuit');
</script>`,
      '  .nuit { background: #111; color: #eee; }\n  .rouge { background: #c00; }',
    ),
    try: ['click Copier', 'click Livraison', 'click Nuit', 'click Payer', 'click Sonner'],
    lit: [
      '1. click Copier: "Copié !" shows for a moment, then goes (line 10)',
      '2. click Livraison: "Sous trois jours" appears (line 11)',
      '3. click Nuit: <body.nuit> looks different (class "nuit")',
      '4. click Payer: nothing changed: it is disabled',
      '5. click Sonner: <button#s> (line 14) looks different for a moment',
    ],
  },
  {
    nom: 'couvert',
    html: page(`<button>Payer</button><div class="voile"></div>`, '  .voile { position: fixed; inset: 0; background: #0008; }'),
    try: ['click Payer'],
    lit: ['1. click Payer: <div.voile> (line 9) covers it, so nobody can click it'],
  },
  {
    nom: 'repart',
    html: page(`<button onclick="location.reload()">Recommencer</button>`),
    try: ['click Recommencer', 'click Recommencer'],
    lit: ['1. click Recommencer: the page starts again from scratch (a reload)', 'Not tried: 1 more.'],
  },
  {
    nom: 'liens',
    html: page(`<a href="contact.html">Contact</a> <a href="https://exemple.fr/prix">Prix</a> <a href="#bas">Plus bas</a> <a href="#rien">Rien</a> <a href="mailto:a@b.fr">Écrire</a>
<div style="height: 3000px"></div><p id="bas">En bas</p>`),
    try: ['click Contact', 'click Prix', 'click Plus bas', 'click Rien', 'click Écrire'],
    lit: [
      '1. click Contact: it leads to contact.html',
      '2. click Prix: it leads to https://exemple.fr/prix',
      '3. click Plus bas: the page scrolls',
      '4. click Rien: nothing changed',
      '5. click Écrire: it leads to mailto:a@b.fr',
    ],
  },
];
