import type { Request, Response, NextFunction } from "express";
import { sendError, sendInternalError } from "../lib/errors.js";
import {
  getSupabaseAdmin,
  isSupabaseConfigured,
  MissingConfigError,
} from "../lib/supabase.js";
import { isEmailLocked, normalizeEmail } from "../modules/auth/login.js";

type ProfileRow = {
  id: string;
  role: "USER" | "VERIFIER" | "ADMIN";
  statut: "ACTIF" | "SUSPENDU";
  quota_jour: number;
};

function bearerToken(req: Request): string | null {
  const header = req.headers.authorization;
  if (!header || !header.startsWith("Bearer ")) {
    return null;
  }
  const token = header.slice("Bearer ".length).trim();
  return token.length > 0 ? token : null;
}

export async function requireAuth(
  req: Request,
  res: Response,
  next: NextFunction,
): Promise<void> {
  const token = bearerToken(req);
  if (!token) {
    sendError(res, req, 401, "UNAUTHORIZED", "Authentification requise.");
    return;
  }

  if (!isSupabaseConfigured()) {
    sendError(
      res,
      req,
      503,
      "SERVICE_UNAVAILABLE",
      "Le service d’authentification n’est pas configuré.",
    );
    return;
  }

  try {
    const supabase = getSupabaseAdmin();
    const { data, error } = await supabase.auth.getUser(token);
    if (error || !data.user) {
      sendError(res, req, 401, "UNAUTHORIZED", "Session invalide ou expirée.");
      return;
    }

    const { data: profile, error: profileError } = await supabase
      .from("profiles")
      .select("id, role, statut, quota_jour")
      .eq("id", data.user.id)
      .maybeSingle();

    const row = profile as ProfileRow | null;

    if (profileError) {
      sendInternalError(res, req);
      return;
    }

    if (!row) {
      sendError(res, req, 403, "FORBIDDEN", "Profil introuvable.");
      return;
    }

    if (row.statut === "SUSPENDU") {
      sendError(res, req, 403, "ACCOUNT_SUSPENDED", "Ce compte est suspendu.");
      return;
    }

    const email = data.user.email ?? null;
    if (email && (await isEmailLocked(normalizeEmail(email)))) {
      sendError(
        res,
        req,
        423,
        "ACCOUNT_LOCKED",
        "Compte temporairement bloqué.",
      );
      return;
    }

    req.user = {
      id: row.id,
      email: data.user.email ?? null,
      role: row.role,
      statut: row.statut,
      quotaJour: row.quota_jour,
    };
    next();
  } catch (err) {
    if (err instanceof MissingConfigError) {
      sendError(
        res,
        req,
        503,
        "SERVICE_UNAVAILABLE",
        "Le service d’authentification n’est pas configuré.",
      );
      return;
    }
    sendInternalError(res, req);
  }
}
