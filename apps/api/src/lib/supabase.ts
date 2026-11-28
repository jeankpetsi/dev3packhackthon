import { createClient, type SupabaseClient } from "@supabase/supabase-js";

export class MissingConfigError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "MissingConfigError";
  }
}

let cachedAdmin: SupabaseClient | null = null;
let cachedAnon: SupabaseClient | null = null;

export function isSupabaseConfigured(): boolean {
  return Boolean(process.env.SUPABASE_URL && process.env.SUPABASE_SERVICE_ROLE);
}

export function isSupabaseAnonConfigured(): boolean {
  return Boolean(process.env.SUPABASE_URL && process.env.SUPABASE_ANON_KEY);
}

/** Client serveur. Contourne RLS. Ne jamais exposer cette clé au navigateur. */
export function getSupabaseAdmin(): SupabaseClient {
  if (cachedAdmin) {
    return cachedAdmin;
  }

  const url = process.env.SUPABASE_URL;
  const serviceRole = process.env.SUPABASE_SERVICE_ROLE;
  if (!url || !serviceRole) {
    throw new MissingConfigError(
      "SUPABASE_URL et SUPABASE_SERVICE_ROLE sont requis.",
    );
  }

  cachedAdmin = createClient(url, serviceRole, {
    auth: {
      autoRefreshToken: false,
      persistSession: false,
    },
  });
  return cachedAdmin;
}

/** Client anon : uniquement pour vérifier e-mail/mot de passe (blocage 5 échecs). */
export function getSupabaseAnon(): SupabaseClient {
  if (cachedAnon) {
    return cachedAnon;
  }

  const url = process.env.SUPABASE_URL;
  const anonKey = process.env.SUPABASE_ANON_KEY;
  if (!url || !anonKey) {
    throw new MissingConfigError(
      "SUPABASE_URL et SUPABASE_ANON_KEY sont requis pour la connexion.",
    );
  }

  cachedAnon = createClient(url, anonKey, {
    auth: {
      autoRefreshToken: false,
      persistSession: false,
    },
  });
  return cachedAnon;
}
