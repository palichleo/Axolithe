/*
 * La couleur d'un élément, et l'endroit qui la donne vraiment : la cascade ne se recalcule pas, elle se constate, en changeant
 * un instant une valeur et en regardant ce que l'élément en montre. Une pièce de retouche.js.
 */
({ couleur }) => {
  const PROPRIETES = { texte: 'color', fond: 'background-color' },
    CALCULEES = { color: 'color', 'background-color': 'backgroundColor' },
    // Une couleur que personne n'écrit : vue sur l'élément, c'est qu'il la tient de là.
    REPERE = 'rgb(1, 2, 3)',
    // Sans transitions le temps de l'essai, la nouvelle valeur se voit tout de suite.
    sansDouceur = new CSSStyleSheet();
  sansDouceur.replaceSync('*{transition:none!important}');

  const hexa = ([r, v, b]) => `#${[r, v, b].map(n => Math.round(n).toString(16).padStart(2, '0')).join('')}`;
  const ecrite = (valeur, alpha) =>
    alpha < 1 ? `rgba(${[1, 3, 5].map(rang => parseInt(valeur.slice(rang, rang + 2), 16)).join(', ')}, ${alpha})` : valeur;

  /** Les règles de style de la page, celles des `@media` et `@supports` comprises. */
  function* regles(liste) {
    for (const regle of liste) {
      if (regle instanceof CSSStyleRule) yield regle;
      const dedans = regle.styleSheet ? lues(regle.styleSheet) : regle.cssRules;
      if (dedans) yield* regles(dedans);
    }
  }
  function lues(feuille) {
    try {
      return feuille.cssRules;
    } catch {
      return [];
    }
  }
  const toutes = () => [...document.styleSheets].flatMap(feuille => [...regles(lues(feuille))]);
  /** La place de la règle dans son fichier (copie.rs la marque) ; rien : un script l'a faite. */
  function marque(regle) {
    const dite = /^"?(.*?)@(\d+)"?$/.exec(regle.style.getPropertyValue('--axolithe-regle').trim());
    return dite && { fichier: decodeURIComponent(dite[1]), regle: Number(dite[2]) };
  }
  function vise(regle, element) {
    try {
      return element.matches(regle.selectorText);
    } catch {
      return false;
    }
  }
  /** La précision d'une règle pour `element`, comme la cascade la compte (identifiants, classes, balises). */
  function precision(regle, element) {
    const nue = regle.selectorText.replace(/"[^"]*"|'[^']*'/g, '""');
    const poids = un => {
      const compte = forme => un.match(forme)?.length ?? 0;
      return compte(/#[\w-]+/g) * 10000 + compte(/\.[\w-]+|\[[^\]]*\]|(?<!:):(?!:|where\b|not\b|is\b|has\b)[\w-]+/g) * 100 + compte(/(^|[\s>+~(,])[a-z][\w-]*|::[\w-]+/gi);
    };
    return Math.max(0, ...nue.split(/,(?![^(]*\))/).filter(un => vise({ selectorText: un }, element)).map(poids));
  }
  const declare = (style, propriete) =>
    style.getPropertyValue(propriete) !== '' || (propriete === 'background-color' && style.getPropertyValue('background') !== '');
  function poser(style, propriete, valeur) {
    const priorite = style.getPropertyPriority(propriete) || (propriete === 'background-color' ? style.getPropertyPriority('background') : '');
    style.setProperty(propriete, valeur, priorite);
  }
  /** Mise là un instant, la couleur repère se voit-elle sur `element` ? */
  function se_voit(element, style, propriete) {
    const avant = style.cssText;
    poser(style, propriete, REPERE);
    const vu = getComputedStyle(element)[CALCULEES[propriete]] === REPERE;
    style.cssText = avant;
    return vu;
  }

  /**
   * Où s'écrit la couleur de `element` : son attribut `style` s'il la donne ; la règle qui la donne, sans viser aussi la page
   * entière ; sinon la règle la plus précise qui le vise ; sinon son attribut `style`. Rien : un script l'a fait.
   */
  function source(element, propriete) {
    const balise = element.getAttribute('data-axolithe-place'),
      attribut = balise !== null && { cible: { balise: Number(balise) }, style: element.style, nom: element.localName };
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sansDouceur];
    try {
      if (attribut && declare(element.style, propriete) && se_voit(element, element.style, propriete)) return attribut;
      const page = element === document.body || element === document.documentElement,
        candidates = toutes().filter(
          regle => marque(regle) && vise(regle, element) && (page || !(vise(regle, document.documentElement) || vise(regle, document.body))),
        ),
        donne =
          candidates.find(regle => declare(regle.style, propriete) && se_voit(element, regle.style, propriete)) ??
          candidates
            .map((regle, rang) => [precision(regle, element), rang, regle])
            .sort(([a, i], [b, j]) => b - a || j - i)
            .map(([, , regle]) => regle)
            .find(regle => se_voit(element, regle.style, propriete));
      if (donne) return { cible: marque(donne), style: donne.style, nom: donne.selectorText };
      return attribut && se_voit(element, element.style, propriete) ? attribut : null;
    } finally {
      document.adoptedStyleSheets = document.adoptedStyleSheets.filter(feuille => feuille !== sansDouceur);
    }
  }

  function lue(ecriture) {
    const [r, v, b, a] = couleur(ecriture);
    return { valeur: hexa([r, v, b]), alpha: a };
  }
  /** Pourquoi une pastille est impossible, en un mot que la page redit en phrase ; '' : elle ne l'est pas. */
  function raison(element, propriete) {
    const s = getComputedStyle(element);
    if (/gradient\(/.test(s.backgroundImage) && (propriete === 'background-color' || s.backgroundClip === 'text')) return 'degrade';
    if (propriete === 'background-color' && /url\(/.test(s.backgroundImage)) return 'image';
    return source(element, propriete) ? '' : 'script';
  }

  return {
    /** Ses deux couleurs d'aujourd'hui, pour la barre. */
    de: element =>
      Object.fromEntries(
        Object.entries(PROPRIETES).map(([nom, propriete]) => [
          nom,
          { ...lue(getComputedStyle(element)[CALCULEES[propriete]]), raison: raison(element, propriete) },
        ]),
      ),
    /** De quoi l'essayer puis la rendre ; rien quand elle ne s'écrit nulle part. */
    prendre(element, nom) {
      const propriete = PROPRIETES[nom],
        ou = propriete && source(element, propriete);
      if (!ou) return null;
      const { valeur: avant, alpha: ancienne } = lue(getComputedStyle(element)[CALCULEES[propriete]]),
        // Une transparence est gardée ; un fond absent devient plein, sans quoi la couleur choisie ne se verrait pas.
        alpha = ancienne > 0 && ancienne < 1 ? ancienne : 1,
        tout = ou.style.cssText;
      return {
        element,
        propriete: nom,
        cible: ou.cible,
        nom: ou.nom,
        avant,
        alpha,
        poser: valeur => poser(ou.style, propriete, ecrite(valeur, alpha)),
        rendre: () => (ou.style.cssText = tout),
      };
    },
  };
}
