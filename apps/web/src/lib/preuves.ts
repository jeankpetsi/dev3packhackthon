import { apiUrl } from "./api";

export type CodeVerdict = "V1" | "V2" | "V3" | "V4" | "V5" | "V6";
export type Relation =
  | "SOUTIENT"
  | "CONTREDIT"
  | "NUANCE"
  | "CONTEXTE_ALTERE"
  | "SANS_RAPPORT"
  | "NON_EVALUEE";
export type Niveau = "N1" | "N2" | "N3" | "N4";
export type LibelleConfiance = "FAIBLE" | "MOYEN" | "ELEVE" | "SANS_OBJET";

export type SourcePreuve = {
  id: string;
  url: string | null;
  domaine: string;
  niveau: Niveau;
  titre: string;
  datePublication: string | null;
  consulteeLe: string;
  disponible: boolean;
  relation: Relation;
  extrait: string;
};

export type AffirmationPreuve = {
  id: string;
  texte: string;
  verifiable: boolean;
  centrale: boolean;
  rang: number;
  code: CodeVerdict;
  explication: string;
  limites: string;
  sources: SourcePreuve[];
};

export type Preuve = {
  id: string;
  statut: "VERDICT_PRODUIT" | "ANCRAGE_EN_ATTENTE" | "ANCREE";
  termineeLe: string;
  verdict: CodeVerdict;
  explication: string;
  limites: string;
  confiance: { score: number | null; libelle: LibelleConfiance };
  manques: string[];
  affirmations: AffirmationPreuve[];
  langue?: string | null;
  signauxAlerte?: string[];
  domaineSource?: string | null;
  niveauDomaine?: Niveau | null;
  texteTronque?: boolean;
};

export type Etape =
  | "RECEPTION"
  | "EXTRACTION"
  | "RECHERCHE"
  | "CONFRONTATION"
  | "VERDICT"
  | "ANCRAGE"
  | "TERMINE"
  | "ECHEC";

export type ReponseAnalyse =
  | { kind: "preuve"; preuve: Preuve }
  | { kind: "suivi"; etape: Etape; message: string }
  | { kind: "echec"; message: string }
  | { kind: "introuvable" }
  | { kind: "erreur"; message: string };

export const verdicts: Record<CodeVerdict, { titre: string; sens: string }> = {
  V1: { titre: "Vrai", sens: "Les sources fiables disponibles concordent avec l'affirmation." },
  V2: { titre: "Plutôt vrai", sens: "L'affirmation est globalement exacte, avec une réserve." },
  V3: { titre: "Trompeur ou sorti de son contexte", sens: "Des éléments réels sont présentés de façon trompeuse." },
  V4: { titre: "Plutôt faux", sens: "L'affirmation est majoritairement contredite." },
  V5: { titre: "Faux", sens: "Les sources fiables contredisent clairement l'affirmation." },
  V6: { titre: "Non vérifiable", sens: "Les preuves disponibles ne permettent pas de trancher." },
};

export const relations: Record<Relation, string> = {
  SOUTIENT: "Soutient",
  CONTREDIT: "Contredit",
  NUANCE: "Nuance",
  CONTEXTE_ALTERE: "Contexte altéré",
  SANS_RAPPORT: "Sans rapport",
  NON_EVALUEE: "Non évaluée",
};

export const niveaux: Record<Niveau, string> = {
  N1: "N1 — source de référence",
  N2: "N2 — média ou agence établie",
  N3: "N3 — site identifié",
  N4: "N4 — source inconnue",
};

export const etapes: Record<Etape, string> = {
  RECEPTION: "Réception",
  EXTRACTION: "Extraction des affirmations",
  RECHERCHE: "Recherche de sources",
  CONFRONTATION: "Confrontation",
  VERDICT: "Verdict",
  ANCRAGE: "Ancrage",
  TERMINE: "Terminé",
  ECHEC: "Échec",
};

export const confianceLibelle: Record<LibelleConfiance, string> = {
  FAIBLE: "Faible",
  MOYEN: "Moyen",
  ELEVE: "Élevé",
  SANS_OBJET: "Sans objet",
};

export async function chargerAnalyse(id: string, accessToken?: string): Promise<ReponseAnalyse> {
  const headers: Record<string, string> = { Accept: "application/json" };
  if (accessToken) {
    headers.Authorization = `Bearer ${accessToken}`;
  }
  const reponse = await fetch(apiUrl(`/api/analyses/${id}`), { headers });
  const corps: unknown = await reponse.json().catch(() => null);
  if (reponse.status === 404) return { kind: "introuvable" };
  if (reponse.status === 409 && estObjet(corps)) {
    const details = estObjet(corps.details) ? corps.details : {};
    const etape = typeof details.etape === "string" ? details.etape : "RECEPTION";
    return {
      kind: "suivi",
      etape: etape as Etape,
      message: typeof corps.message === "string" ? corps.message : "Analyse en cours.",
    };
  }
  if (estObjet(corps) && corps.code === "ECHEC") {
    return { kind: "echec", message: typeof corps.message === "string" ? corps.message : "Échec de l'analyse." };
  }
  if (reponse.ok && estPreuve(corps)) return { kind: "preuve", preuve: corps };
  return { kind: "erreur", message: "Le résultat n'a pas pu être lu." };
}

function estObjet(valeur: unknown): valeur is Record<string, unknown> {
  return typeof valeur === "object" && valeur !== null;
}

function estPreuve(valeur: unknown): valeur is Preuve {
  return estObjet(valeur) && typeof valeur.verdict === "string" && Array.isArray(valeur.affirmations);
}
