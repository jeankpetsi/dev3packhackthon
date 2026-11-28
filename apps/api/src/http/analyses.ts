// Node.js. Exposition du résultat déjà produit (BF-014). Pas d'appel au LLM ni à la blockchain.
import { Router } from "express";
import { randomUUID } from "node:crypto";
import { lireAnalyse } from "../modules/preuves/lecture.js";

export const analysesRouter = Router();

const terminauxAvecPreuve = new Set(["VERDICT_PRODUIT", "ANCRAGE_EN_ATTENTE", "ANCREE"]);

analysesRouter.get("/analyses/:id/status", (req, res) => {
  const etat = lireAnalyse(String(req.params.id));
  if (!etat) {
    return erreur(res, 404, "INTROUVABLE", "Analyse introuvable.");
  }
  res.json({ statut: etat.statut, etape: etat.etape, cause: etat.cause });
});

analysesRouter.get("/analyses/:id", (req, res) => {
  const etat = lireAnalyse(String(req.params.id));
  if (!etat) {
    return erreur(res, 404, "INTROUVABLE", "Analyse introuvable.");
  }
  if (etat.statut === "ECHEC") {
    return erreur(res, 200, "ECHEC", etat.cause ?? "L'analyse a échoué.", {
      statut: etat.statut,
      etape: etat.etape,
    });
  }
  if (!terminauxAvecPreuve.has(etat.statut) || !etat.preuve) {
    return erreur(res, 409, "ANALYSE_EN_COURS", "L'analyse n'est pas terminée.", {
      statut: etat.statut,
      etape: etat.etape,
    });
  }
  res.json(etat.preuve);
});

function erreur(
  res: { status: (code: number) => { json: (body: unknown) => void } },
  status: number,
  code: string,
  message: string,
  details: Record<string, string> = {},
) {
  res.status(status).json({ code, message, details, requestId: randomUUID() });
}
