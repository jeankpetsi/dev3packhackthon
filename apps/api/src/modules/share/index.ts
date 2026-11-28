// Node.js. Création et lecture du lien de partage. Aucun traitement Rust.
import { createHash, randomBytes } from "node:crypto";
import { Router } from "express";
import { requireAuth } from "../../auth/middleware.js";
import { asyncHandler } from "../../lib/async-handler.js";
import { sendError } from "../../lib/errors.js";
import { getSupabaseAdmin } from "../../lib/supabase.js";

export const shareRouter = Router();

shareRouter.post(
  "/analyses/:id/partage",
  requireAuth,
  asyncHandler(async (req, res) => {
    const supabase = getSupabaseAdmin();
    const { data: analysis } = await supabase
      .from("analyses")
      .select("id")
      .eq("id", String(req.params.id))
      .eq("user_id", req.user!.id)
      .maybeSingle();
    if (!analysis) {
      sendError(res, req, 404, "NOT_FOUND", "Analyse introuvable.");
      return;
    }
    const token = randomBytes(24).toString("hex");
    const { error } = await supabase.from("share_links").insert({
      analysis_id: analysis.id,
      jeton_hache: createHash("sha256").update(token).digest("hex"),
    });
    if (error) {
      sendError(res, req, 500, "INTERNAL", "Le lien n'a pas pu être créé.");
      return;
    }
    res.status(201).json({ token, url: `/p/${token}` });
  }),
);

shareRouter.get(
  "/p/:token",
  asyncHandler(async (req, res) => {
    const supabase = getSupabaseAdmin();
    const jeton = createHash("sha256").update(String(req.params.token)).digest("hex");
    const { data: link } = await supabase
      .from("share_links")
      .select("analysis_id, revoque_le")
      .eq("jeton_hache", jeton)
      .maybeSingle();
    if (!link || link.revoque_le) {
      sendError(res, req, 404, "NOT_FOUND", "Lien introuvable ou révoqué.");
      return;
    }
    const { data: analysis } = await supabase
      .from("analyses")
      .select("id, statut, terminee_le, score_confiance, libelle_confiance")
      .eq("id", link.analysis_id)
      .maybeSingle();
    const { data: verdict } = await supabase
      .from("verdicts")
      .select("code, explication, limites")
      .eq("analysis_id", link.analysis_id)
      .is("claim_id", null)
      .maybeSingle();
    if (!analysis || !verdict) {
      sendError(res, req, 404, "NOT_FOUND", "Résultat introuvable.");
      return;
    }
    res.json({ ...analysis, verdict });
  }),
);
