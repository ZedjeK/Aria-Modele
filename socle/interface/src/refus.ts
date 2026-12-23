// Ce que la politique de sécurité de la fenêtre (CSP) refuse ne lève aucune erreur : un style écrit en dur, une image ou
// une police venue d'Internet manque à l'écran, sans un mot. Le navigateur ne le dit que par un événement ; Fenetre
// l'écoute et l'écrit au journal.

/** Ce que l'événement « securitypolicyviolation » dit d'utile. */
export type Refus = Pick<
  SecurityPolicyViolationEvent,
  'effectiveDirective' | 'blockedURI' | 'sourceFile' | 'lineNumber'
>;

/** Au plus tant de refus par lancement : le cœur ne garde que cinq lignes, et une vraie erreur doit y avoir sa place. */
export const REFUS_MAX = 2;

/**
 * D'où venait le contenu : « inline », « eval », ou l'hôte seul. Jamais l'adresse entière, qui peut dire quelque chose de
 * l'utilisateur (un titre, un jeton).
 */
function origine(adresse: string): string {
  if (!URL.canParse(adresse)) return adresse || 'origine inconnue';
  const lue = new URL(adresse);
  return lue.host || lue.protocol.replace(':', '');
}

/** Un refus sur une ligne, avec le fichier de l'appli qui l'a causé quand le navigateur le connaît. */
export function ligneDeRefus(refus: Refus): string {
  const fichier = refus.sourceFile.split(/[?#]/)[0]?.split('/').pop() ?? '';
  const ou = fichier === '' ? '' : ` (${fichier}:${refus.lineNumber})`;
  return `contenu refusé par la politique de sécurité : ${refus.effectiveDirective}, ${origine(refus.blockedURI)}${ou}`;
}

/** Donne à `noter` chaque refus nouveau, REFUS_MAX au plus ; renvoie de quoi cesser l'écoute. */
export function suivreLesRefus(noter: (ligne: string) => void, cible: EventTarget = window): () => void {
  const dits = new Set<string>();
  const surRefus = (e: Event) => {
    const ligne = ligneDeRefus(e as SecurityPolicyViolationEvent);
    if (dits.size >= REFUS_MAX || dits.has(ligne)) return;
    dits.add(ligne);
    noter(ligne);
  };
  cible.addEventListener('securitypolicyviolation', surRefus);
  return () => cible.removeEventListener('securitypolicyviolation', surRefus);
}
