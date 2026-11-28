import type { SupabaseClient } from "@supabase/supabase-js";

export {};

declare global {
  namespace Express {
    interface Request {
      requestId: string;
      supabase?: SupabaseClient;
      adminUser?: { id: string; email: string | null };
      verifierUser?: { id: string; email: string | null };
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
