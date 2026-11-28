import type { Request, Response } from "express";
import { z } from "zod";
import { sendError, sendInternalError } from "../../lib/errors.js";
import { getSupabaseAdmin, getSupabaseAnon, isSupabaseAnonConfigured } from "../../lib/supabase.js";

const deleteSchema = z.object({
  password: z.string().min(1),
});

export async function exportAccountHandler(req: Request, res: Response): Promise<void> {
  const user = req.user;
  if (!user) {
    sendError(res, req, 401, "UNAUTHORIZED", "Authentification requise.");
    return;
  }

  const supabase = getSupabaseAdmin();
  const [profile, consents, analyses] = await Promise.all([
    supabase.from("profiles").select("id, role, statut, quota_jour, cree_le").eq("id", user.id).maybeSingle(),
    supabase.from("consents").select("version_notice, accepte_le").eq("user_id", user.id).order("accepte_le", { ascending: false }),
    supabase
      .from("analyses")
      .select("id, statut, etape, langue, score_confiance, libelle_confiance, creee_le, terminee_le, texte_tronque, submissions(type, url_normalisee, texte, contexte, recu_le)")
      .eq("user_id", user.id)
      .order("creee_le", { ascending: false }),
  ]);

  if (profile.error || consents.error || analyses.error) {
    sendInternalError(res, req);
    return;
  }

  res.setHeader("Content-Disposition", 'attachment; filename="preuve-compte.json"');
  res.json({
    exporteLe: new Date().toISOString(),
    email: user.email,
    profil: profile.data,
    consentements: consents.data ?? [],
    analyses: analyses.data ?? [],
  });
}

export async function deleteAccountHandler(req: Request, res: Response): Promise<void> {
  const user = req.user;
  if (!user?.email) {
    sendError(res, req, 401, "UNAUTHORIZED", "Authentification requise.");
    return;
  }
  if (!isSupabaseAnonConfigured()) {
    sendError(res, req, 503, "SERVICE_UNAVAILABLE", "La suppression de compte n’est pas configurée.");
    return;
  }

  const parsed = deleteSchema.safeParse(req.body);
  if (!parsed.success) {
    sendError(res, req, 422, "VALIDATION", "Le mot de passe est requis pour confirmer la suppression.");
    return;
  }

  const { error: passwordError } = await getSupabaseAnon().auth.signInWithPassword({
    email: user.email,
    password: parsed.data.password,
  });
  if (passwordError) {
    sendError(res, req, 401, "UNAUTHORIZED", "Mot de passe incorrect.");
    return;
  }

  const supabase = getSupabaseAdmin();
  const { error: wipeError } = await supabase
    .from("submissions")
    .update({ texte: null, url_normalisee: null, contexte: null, storage_path: null })
    .eq("user_id", user.id);
  if (wipeError) {
    sendInternalError(res, req);
    return;
  }

  await supabase.from("audit_events").insert({
    acteur_id: user.id,
    action: "ACCOUNT_DELETED",
    cible: user.id,
  });

  const { error: deleteError } = await supabase.auth.admin.deleteUser(user.id);
  if (deleteError) {
    sendInternalError(res, req);
    return;
  }

  res.status(204).send();
}
