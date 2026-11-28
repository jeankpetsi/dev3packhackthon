// Node.js. Schémas Zod pour valider le JSON déjà produit avant de le renvoyer au client.
// Le calcul des règles RG-011 à RG-014 et du score RG-013 est dans crates/verdict. Ne pas le recopier ici.
import { z } from "zod";

export const verdictCodes = ["V1", "V2", "V3", "V4", "V5", "V6"] as const;

export const verdictCodeSchema = z.enum(verdictCodes);

export const relationSchema = z.enum([
  "SOUTIENT",
  "CONTREDIT",
  "NUANCE",
  "CONTEXTE_ALTERE",
  "SANS_RAPPORT",
  "NON_EVALUEE",
]);

export const niveauFiabiliteSchema = z.enum(["N1", "N2", "N3", "N4"]);

export const extractionSchema = z.object({
  affirmations: z
    .array(
      z.object({
        texte: z.string().min(1),
        verifiable: z.boolean(),
        rang: z.number().int().positive(),
        centrale: z.boolean(),
        requetes: z.array(z.string()).max(4),
      }),
    )
    .max(5),
});

export const confrontationSchema = z.object({
  relations: z.array(
    z.object({
      sourceIndex: z.number().int().nonnegative(),
      relation: relationSchema,
      extrait: z.string(),
    }),
  ),
});

// Forme du résultat calculé par crates/verdict. Node valide ce JSON, il ne recalcule pas le verdict.
export const confidenceLabelSchema = z.enum(["FAIBLE", "MOYEN", "ELEVE", "SANS_OBJET"]);

export const sourcePreuveSchema = z.object({
  id: z.string(),
  url: z.string().nullable(),
  domaine: z.string(),
  niveau: niveauFiabiliteSchema,
  titre: z.string(),
  datePublication: z.string().nullable(),
  consulteeLe: z.string(),
  disponible: z.boolean(),
  relation: relationSchema,
  extrait: z.string(),
});

export const affirmationPreuveSchema = z.object({
  id: z.string(),
  texte: z.string(),
  verifiable: z.boolean(),
  centrale: z.boolean(),
  rang: z.number().int().positive(),
  code: verdictCodeSchema,
  explication: z.string(),
  limites: z.string(),
  sources: z.array(sourcePreuveSchema),
});

/** BF-014. Le calcul du verdict reste dans crates/verdict. */
export const preuveSchema = z.object({
  id: z.string(),
  statut: z.enum(["VERDICT_PRODUIT", "ANCRAGE_EN_ATTENTE", "ANCREE"]),
  termineeLe: z.string(),
  verdict: verdictCodeSchema,
  explication: z.string(),
  limites: z.string(),
  confiance: z.object({
    score: z.number().int().min(0).max(100).nullable(),
    libelle: confidenceLabelSchema,
  }),
  manques: z.array(z.string()),
  affirmations: z.array(affirmationPreuveSchema),
});

export const verdictResultSchema = z.object({
  global: verdictCodeSchema,
  confiance: z.object({
    score: z.number().int().min(0).max(100),
    libelle: confidenceLabelSchema,
  }),
  manques: z.array(z.string()),
  affirmations: z.array(
    z.object({
      id: z.string(),
      centrale: z.boolean(),
      code: verdictCodeSchema,
      divergenceLlm: z.boolean(),
      manques: z.array(z.string()),
    }),
  ),
});
