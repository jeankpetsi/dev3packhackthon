import type { SupabaseClient } from "@supabase/supabase-js";

export {};

declare global {
  namespace Express {
    interface Request {
      requestId: string;
      supabase?: SupabaseClient;
      adminUser?: { id: string; email: string | null };
      verifierUser?: { id: string; email: string | null };
      file?: {
        buffer: Buffer;
        mimetype: string;
        size: number;
        originalname: string;
      };
      user?: {
        id: string;
        email: string | null;
        role: "USER" | "VERIFIER" | "ADMIN";
        statut: "ACTIF" | "SUSPENDU";
        quotaJour: number;
      };
    }
  }
}
