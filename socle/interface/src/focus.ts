// Le focus qui revient d'où il venait, quand se ferme ce qui couvrait la page (un dialogue, l'écran « en cours »).
//
// À cet instant, la page est encore cachée pour l'accessibilité de Windows. Un focus rendu tout de suite n'y est jamais
// annoncé : le Narrateur reste sur le dialogue disparu, et Entrée n'agit plus. Il revient donc une image plus tard.

/** L'élément à qui le focus revient dans un instant. */
let attendu: HTMLElement | null = null;

/** Ce qui a le focus, ou va le reprendre, au moment où quelque chose s'ouvre par-dessus et le prend. */
export function prendreLeFocus(): Element | null {
  const origine = attendu && libre() ? attendu : document.activeElement;
  attendu = null;
  return origine;
}

/** Rend le focus à ce qui l'avait, sauf s'il est allé ailleurs entre-temps. */
export function rendreLeFocus(origine: Element | null): void {
  if (!(origine instanceof HTMLElement) || !origine.isConnected) return;
  // Le navigateur vient peut-être de le lui rendre, trop tôt : sans ce retrait, le second passerait inaperçu.
  origine.blur();
  attendu = origine;
  // Une image, puis la suite : l'accessibilité a vu la page redevenir active.
  requestAnimationFrame(() =>
    setTimeout(() => {
      if (attendu !== origine) return;
      attendu = null;
      reprendre(origine);
    }),
  );
}

/** Rien n'a le focus : ni l'utilisateur ni un dialogue ne l'a pris. */
const libre = () => document.activeElement === null || document.activeElement === document.body;

function reprendre(origine: HTMLElement): void {
  if (!libre()) return;
  origine.focus();
  if (!origine.matches(':disabled')) return;
  // Le bouton qui a lancé une opération reste grisé, donc sans focus, jusqu'à la réponse de sa commande : il le reprend
  // alors, si l'utilisateur n'est pas allé ailleurs.
  const veille = new MutationObserver(() => {
    if (origine.matches(':disabled')) return;
    veille.disconnect();
    if (libre()) origine.focus();
  });
  veille.observe(origine, { attributes: true, attributeFilter: ['disabled'] });
}
