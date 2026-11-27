// Node.js. Valide le type, la taille et le quota, calcule le refus SSRF de forme (schéma d'URL),
// enregistre la soumission et crée l'analyse EN_ATTENTE.
// La récupération de page et la normalisation du texte sont faites ensuite par Rust.
export const submissionModule = "submission";
