import type { Request, Response } from "express";
import { z } from "zod";
import { enqueueAnalysisJob } from "../../jobs/worker.js";
import {
  contentHashBrut,
  contentHashSalted,
  newSalt,
  saltToByteaLiteral,
} from "../../lib/content-hash.js";
import { sendError, sendInternalError } from "../../lib/errors.js";
import { getSupabaseAdmin } from "../../lib/supabase.js";
import { prepareSubmittedText } from "../../lib/text.js";
import { normalizePublicUrl } from "../../lib/url.js";

const NOTICE_VERSION = "mvp-0.1";
const DUPLICATE_WINDOW_HOURS = 24;

const submitSchema = z.object({
  type: z.enum(["LIEN", "TEXTE"]),
  url: z.string().trim().max(2048).optional(),
  texte: z.string().max(20_000).optional(),
  contexte: z.string().max(2_000).optional(),
  consentement: z.literal(true),
  force: z.boolean().optional(),
  tronquer: z.boolean().optional(),
});

function todayUtcDate(): string {
  return new Date().toISOString().slice(0, 10);
}

async function assertQuota(userId: string, quotaJour: number): Promise<void> {
  const supabase = getSupabaseAdmin();
  const jour = todayUtcDate();
  const { data, error } = await supabase
    .from("quota_counters")
    .select("nombre")
    .eq("user_id", userId)
    .eq("jour", jour)
    .maybeSingle();

  if (error) {
    throw error;
  }

  const used = (data as { nombre?: number } | null)?.nombre ?? 0;
  if (used >= quotaJour) {
    throw Object.assign(
      new Error("Quota journalier atteint. Réessayez demain."),
      { status: 429, code: "QUOTA_EXCEEDED" },
    );
  }

  const globalCap = Number(process.env.DAILY_ANALYSIS_CAP ?? 200);
  const { count, error: countError } = await supabase
    .from("analyses")
    .select("id", { count: "exact", head: true })
    .gte("creee_le", `${jour}T00:00:00.000Z`);

  if (countError) {
    throw countError;
  }
  if ((count ?? 0) >= globalCap) {
    throw Object.assign(
      new Error("Plafond journalier de la plateforme atteint."),
      { status: 429, code: "GLOBAL_CAP" },
    );
  }
}

async function incrementQuota(userId: string): Promise<void> {
  const supabase = getSupabaseAdmin();
  const jour = todayUtcDate();
  const { data, error } = await supabase
    .from("quota_counters")
    .select("nombre")
    .eq("user_id", userId)
    .eq("jour", jour)
    .maybeSingle();

  if (error) {
    throw error;
  }

  const used = (data as { nombre?: number } | null)?.nombre ?? 0;
  const { error: upsertError } = await supabase.from("quota_counters").upsert({
    user_id: userId,
    jour,
    nombre: used + 1,
  });
  if (upsertError) {
    throw upsertError;
  }
}

async function findRecentDuplicate(userId: string, contentHashBrutValue: string) {
  const since = new Date(
    Date.now() - DUPLICATE_WINDOW_HOURS * 60 * 60 * 1000,
  ).toISOString();
  const supabase = getSupabaseAdmin();
  const { data: submission, error } = await supabase
    .from("submissions")
    .select("id")
    .eq("user_id", userId)
    .eq("content_hash_brut", contentHashBrutValue)
    .gte("recu_le", since)
    .order("recu_le", { ascending: false })
    .limit(1)
    .maybeSingle();

  if (error) {
    throw error;
  }
  if (!submission) {
    return null;
  }

  const { data: analysis, error: analysisError } = await supabase
    .from("analyses")
    .select("id, statut")
    .eq("submission_id", (submission as { id: string }).id)
    .order("creee_le", { ascending: false })
    .limit(1)
    .maybeSingle();

  if (analysisError) {
    throw analysisError;
  }
  return analysis as { id: string; statut: string } | null;
}

function payloadError(err: unknown, req: Request, res: Response): boolean {
  if (
    err &&
    typeof err === "object" &&
    "status" in err &&
    "code" in err &&
    "message" in err
  ) {
    const typed = err as { status: number; code: string; message: string };
    sendError(res, req, typed.status, typed.code, typed.message);
    return true;
  }
  return false;
}

export async function createAnalysisHandler(
  req: Request,
  res: Response,
): Promise<void> {
  const user = req.user;
  if (!user) {
    sendError(res, req, 401, "UNAUTHORIZED", "Authentification requise.");
    return;
  }

  const parsed = submitSchema.safeParse(req.body);
  if (!parsed.success) {
    sendError(res, req, 422, "VALIDATION", "Soumission invalide.", {
      fields: parsed.error.flatten().fieldErrors,
    });
    return;
  }

  const body = parsed.data;
  let canonicalPayload: string;

  try {
    if (body.type === "LIEN") {
      if (!body.url) {
        sendError(res, req, 422, "VALIDATION", "Une URL est requise.");
        return;
      }
      canonicalPayload = normalizePublicUrl(body.url);
    } else {
      if (!body.texte) {
        sendError(res, req, 422, "VALIDATION", "Un texte est requis.");
        return;
      }
      canonicalPayload = prepareSubmittedText(
        body.texte,
        body.tronquer === true,
      ).texte;
    }

    await assertQuota(user.id, user.quotaJour);

    const brut = contentHashBrut(canonicalPayload);
    if (!body.force) {
      const existing = await findRecentDuplicate(user.id, brut);
      if (existing) {
        res.status(200).json({
          duplicate: true,
          analysisId: existing.id,
          statut: existing.statut,
          message:
            "Un contenu identique a déjà été analysé récemment. Consultez-le ou renvoyez avec force: true.",
        });
        return;
      }
    }

    const sel = newSalt();
    const salted = contentHashSalted(sel, canonicalPayload);
    const supabase = getSupabaseAdmin();

    const { data: submission, error: submissionError } = await supabase
      .from("submissions")
      .insert({
        user_id: user.id,
        type: body.type,
        url_normalisee: body.type === "LIEN" ? canonicalPayload : null,
        texte: body.type === "TEXTE" ? canonicalPayload : null,
        contexte: body.contexte?.trim() || null,
        content_hash: salted,
        content_hash_brut: brut,
        sel: saltToByteaLiteral(sel),
      })
      .select("id")
      .single();

    if (submissionError || !submission) {
      sendInternalError(res, req);
      return;
    }

    const { data: analysis, error: analysisError } = await supabase
      .from("analyses")
      .insert({
        submission_id: (submission as { id: string }).id,
        user_id: user.id,
        statut: "EN_ATTENTE",
        etape: "RECEPTION",
      })
      .select("id")
      .single();

    if (analysisError || !analysis) {
      sendInternalError(res, req);
      return;
    }

    const analysisId = (analysis as { id: string }).id;
    await enqueueAnalysisJob(analysisId);
    await incrementQuota(user.id);

    await supabase.from("consents").insert({
      user_id: user.id,
      version_notice: NOTICE_VERSION,
    });

    await supabase.from("audit_events").insert({
      acteur_id: user.id,
      action: "ANALYSIS_SUBMITTED",
      cible: analysisId,
    });

    res.status(202).json({ analysisId });
  } catch (err) {
    if (payloadError(err, req, res)) {
      return;
    }
    sendInternalError(res, req);
  }
}

export async function getAnalysisStatusHandler(
  req: Request,
  res: Response,
): Promise<void> {
  const user = req.user;
  if (!user) {
    sendError(res, req, 401, "UNAUTHORIZED", "Authentification requise.");
    return;
  }

  const id = req.params.id;
  if (!id) {
    sendError(res, req, 422, "VALIDATION", "Identifiant manquant.");
    return;
  }

  const { data, error } = await getSupabaseAdmin()
    .from("analyses")
    .select(
      "id, user_id, statut, etape, cause_echec, langue, signaux_alerte, domaine_source, niveau_domaine",
    )
    .eq("id", id)
    .maybeSingle();

  if (error) {
    sendInternalError(res, req);
    return;
  }
  if (!data) {
    sendError(res, req, 404, "NOT_FOUND", "Analyse introuvable.");
    return;
  }

  const row = data as {
    user_id: string | null;
    statut: string;
    etape: string;
    cause_echec: string | null;
    langue: string | null;
    signaux_alerte: string[] | null;
    domaine_source: string | null;
    niveau_domaine: string | null;
  };

  if (row.user_id !== user.id && user.role !== "ADMIN") {
    sendError(res, req, 403, "FORBIDDEN", "Accès non autorisé.");
    return;
  }

  res.json({
    statut: row.statut,
    etape: row.etape,
    cause: row.cause_echec,
    langue: row.langue,
    signauxAlerte: row.signaux_alerte ?? [],
    domaineSource: row.domaine_source,
    niveauDomaine: row.niveau_domaine,
  });
}
