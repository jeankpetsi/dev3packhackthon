import type { SupabaseClient } from "@supabase/supabase-js";

export {};

declare global {
  namespace Express {
    interface Request {
      requestId: string;
      supabase?: SupabaseClient;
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
