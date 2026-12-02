import type { Request, Response } from "express";
import { z } from "zod";
import { sendError, sendInternalError } from "../../lib/errors.js";
import {
  getSupabaseAdmin,
  getSupabaseAnon,
  isSupabaseAnonConfigured,
  isSupabaseConfigured,
} from "../../lib/supabase.js";

export const MAX_LOGIN_FAILURES = 5;
export const LOCK_MINUTES = 15;

const loginSchema = z.object({
  email: z.string().trim().email(),
  password: z.string().min(1),
});

export function normalizeEmail(email: string): string {
  return email.trim().toLowerCase();
}

type LockoutRow = {
  email_norm: string;
  echecs: number;
  verrou_jusqu_a: string | null;
};

export async function isEmailLocked(emailNorm: string): Promise<boolean> {
  const supabase = getSupabaseAdmin();
  const { data, error } = await supabase
    .from("auth_lockouts")
    .select("email_norm, echecs, verrou_jusqu_a")
    .eq("email_norm", emailNorm)
    .maybeSingle();

  // If table doesn't exist (PGRST116), treat as no lockout
  if (error) {
    if (error.code === "PGRST116" || error.message?.includes("relation") && error.message?.includes("does not exist")) {
      return false;
    }
    throw error;
  }
  const row = data as LockoutRow | null;
  if (!row?.verrou_jusqu_a) {
    return false;
  }
  return new Date(row.verrou_jusqu_a).getTime() > Date.now();
}

async function loadLockout(emailNorm: string): Promise<LockoutRow | null> {
  const supabase = getSupabaseAdmin();
  const { data, error } = await supabase
    .from("auth_lockouts")
    .select("email_norm, echecs, verrou_jusqu_a")
    .eq("email_norm", emailNorm)
    .maybeSingle();
  // If table doesn't exist, return null (no lockout)
  if (error) {
    if (error.code === "PGRST116" || error.message?.includes("relation") && error.message?.includes("does not exist")) {
      return null;
    }
    throw error;
  }
  return data as LockoutRow | null;
}

async function recordFailure(emailNorm: string): Promise<{ locked: boolean }> {
  const current = await loadLockout(emailNorm);
  const echecs = (current?.echecs ?? 0) + 1;
  const locked = echecs >= MAX_LOGIN_FAILURES;
  const verrou_jusqu_a = locked
    ? new Date(Date.now() + LOCK_MINUTES * 60_000).toISOString()
    : null;

  const { error } = await getSupabaseAdmin().from("auth_lockouts").upsert({
    email_norm: emailNorm,
    echecs,
    verrou_jusqu_a,
  });
  // If table doesn't exist, skip recording (no lockout tracking)
  if (error) {
    if (error.code === "PGRST116" || error.message?.includes("relation") && error.message?.includes("does not exist")) {
      return { locked: false };
    }
    throw error;
  }
  return { locked };
}

async function clearFailures(emailNorm: string): Promise<void> {
  const { error } = await getSupabaseAdmin()
    .from("auth_lockouts")
    .delete()
    .eq("email_norm", emailNorm);
  // If table doesn't exist, skip clearing
  if (error) {
    if (error.code === "PGRST116" || error.message?.includes("relation") && error.message?.includes("does not exist")) {
      return;
    }
    throw error;
  }
}

export async function loginHandler(req: Request, res: Response): Promise<void> {
  if (!isSupabaseConfigured() || !isSupabaseAnonConfigured()) {
    sendError(
      res,
      req,
      503,
      "SERVICE_UNAVAILABLE",
      "Le service d’authentification n’est pas configuré.",
    );
    return;
  }

  const parsed = loginSchema.safeParse(req.body);
  if (!parsed.success) {
    sendError(res, req, 422, "VALIDATION", "E-mail ou mot de passe manquant.", {
      fields: parsed.error.flatten().fieldErrors,
    });
    return;
  }

  const emailNorm = normalizeEmail(parsed.data.email);

  try {
    if (await isEmailLocked(emailNorm)) {
      sendError(
        res,
        req,
        423,
        "ACCOUNT_LOCKED",
        `Compte temporairement bloqué. Réessayez dans ${LOCK_MINUTES} minutes.`,
      );
      return;
    }

    const { data, error } = await getSupabaseAnon().auth.signInWithPassword({
      email: emailNorm,
      password: parsed.data.password,
    });

    if (error || !data.session) {
      const { locked } = await recordFailure(emailNorm);
      if (locked) {
        sendError(
          res,
          req,
          423,
          "ACCOUNT_LOCKED",
          `Compte temporairement bloqué après ${MAX_LOGIN_FAILURES} échecs. Réessayez dans ${LOCK_MINUTES} minutes.`,
        );
        return;
      }
      sendError(res, req, 401, "UNAUTHORIZED", "Identifiants incorrects.");
      return;
    }

    await clearFailures(emailNorm);

    const { data: profile } = await getSupabaseAdmin()
      .from("profiles")
      .select("statut")
      .eq("id", data.user.id)
      .maybeSingle();

    const statut = (profile as { statut?: string } | null)?.statut;
    if (statut === "SUSPENDU") {
      sendError(res, req, 403, "ACCOUNT_SUSPENDED", "Ce compte est suspendu.");
      return;
    }

    res.json({
      access_token: data.session.access_token,
      refresh_token: data.session.refresh_token,
      expires_in: data.session.expires_in,
      token_type: data.session.token_type,
    });
  } catch {
    sendInternalError(res, req);
  }
}
