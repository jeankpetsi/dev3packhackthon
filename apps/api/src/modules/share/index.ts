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
    const token = randomBytes(16).toString("hex");
    const { data: created, error } = await supabase
      .from("share_links")
      .insert({
        analysis_id: analysis.id,
        jeton_hache: createHash("sha256").update(token).digest("hex"),
      })
      .select("id")
      .single();
    if (error || !created) {
      sendError(res, req, 500, "INTERNAL", "Le lien n'a pas pu être créé.");
      return;
    }
    res.status(201).json({
      id: (created as { id: string }).id,
      token,
      url: `/p/${token}`,
    });
  }),
);

shareRouter.delete(
  "/shares/:id",
  requireAuth,
  asyncHandler(async (req, res) => {
    const supabase = getSupabaseAdmin();
    const { data: link } = await supabase
      .from("share_links")
      .select("id, analysis_id, revoque_le")
      .eq("id", String(req.params.id))
      .maybeSingle();
    if (!link) {
      sendError(res, req, 404, "NOT_FOUND", "Lien introuvable.");
      return;
    }
    const { data: analysis } = await supabase
      .from("analyses")
      .select("id")
      .eq("id", link.analysis_id)
      .eq("user_id", req.user!.id)
      .maybeSingle();
    if (!analysis) {
      sendError(res, req, 403, "FORBIDDEN", "Accès non autorisé.");
      return;
    }
    const { error } = await supabase
      .from("share_links")
      .update({ revoque_le: new Date().toISOString() })
      .eq("id", link.id);
    if (error) {
      sendError(res, req, 500, "INTERNAL", "Le lien n'a pas pu être révoqué.");
      return;
    }
    res.status(204).send();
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
    if (!link) {
      sendError(res, req, 404, "NOT_FOUND", "Lien introuvable.");
      return;
    }
    if (link.revoque_le) {
      sendError(res, req, 410, "SHARE_REVOKED", "Ce lien de partage a été révoqué.");
      return;
    }
    const { data: analysis } = await supabase
      .from("analyses")
      .select("id, statut, terminee_le, score_confiance, libelle_confiance")
      .eq("id", link.analysis_id)
      .maybeSingle();
    const { data: verdicts } = await supabase
      .from("verdicts")
      .select("claim_id, code, explication, limites")
      .eq("analysis_id", link.analysis_id);
    const { data: claims } = await supabase
      .from("claims")
      .select("id, texte, rang, verifiable, centrale")
      .eq("analysis_id", link.analysis_id)
      .order("rang", { ascending: true });
    const { data: sources } = await supabase
      .from("sources")
      .select("id, url, domaine, niveau, titre, consultee_le")
      .eq("analysis_id", link.analysis_id);
    const claimIds = (claims ?? []).map((claim) => claim.id);
    const { data: evidences } = claimIds.length
      ? await supabase.from("evidences").select("claim_id, source_id, relation, extrait").in("claim_id", claimIds)
      : { data: [] };
    const global = (verdicts ?? []).find((item) => item.claim_id == null);
    if (!analysis || !global) {
      sendError(res, req, 404, "NOT_FOUND", "Résultat introuvable.");
      return;
    }
    const sourcesById = new Map((sources ?? []).map((source) => [source.id, source]));
    const affirmations = (claims ?? []).map((claim) => {
      const verdict = (verdicts ?? []).find((item) => item.claim_id === claim.id);
      return {
        id: claim.id,
        texte: claim.texte,
        rang: claim.rang,
        verifiable: claim.verifiable,
        centrale: claim.centrale,
        code: verdict?.code ?? "V6",
        explication: verdict?.explication ?? "",
        sources: (evidences ?? [])
          .filter((evidence) => evidence.claim_id === claim.id)
          .map((evidence) => {
            const source = sourcesById.get(evidence.source_id);
            return {
              domaine: source?.domaine ?? "",
              niveau: source?.niveau ?? "N4",
              titre: source?.titre ?? "",
              url: source?.url ?? null,
              consulteeLe: source?.consultee_le ?? null,
              relation: evidence.relation,
              extrait: evidence.extrait,
            };
          }),
      };
    });
    res.json({
      statut: analysis.statut,
      terminee_le: analysis.terminee_le,
      score_confiance: analysis.score_confiance,
      libelle_confiance: analysis.libelle_confiance,
      verdict: { code: global.code, explication: global.explication, limites: global.limites },
      affirmations,
    });
  }),
);
