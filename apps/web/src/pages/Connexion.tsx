import { useState, type FormEvent } from "react";
import { Link, Navigate, useNavigate } from "react-router-dom";
import { Button, Card, Field, PageTitle, champ } from "../components/ui";
import { ApiConnectionError, ApiError, apiPost, apiUrl, type LoginResponse } from "../lib/api";
import { useAuth } from "../lib/auth";
import { supabase } from "../lib/supabase";

export function Connexion() {
  const { session, configured } = useAuth();
  const navigate = useNavigate();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState(false);

  if (session) {
    return <Navigate to="/" replace />;
  }

  async function onSubmit(event: FormEvent) {
    event.preventDefault();
    setError(null);

    if (!configured || !supabase) {
      setError("Supabase n’est pas configuré (variables VITE_SUPABASE_*).");
      return;
    }

    setPending(true);
    try {
      const tokens = await apiPost<LoginResponse>("/api/auth/login", {
        email: email.trim(),
        password,
      });
      const { error: sessionError } = await supabase.auth.setSession({
        access_token: tokens.access_token,
        refresh_token: tokens.refresh_token,
      });
      if (sessionError) {
        setError("Session impossible à enregistrer.");
        return;
      }
      navigate("/", { replace: true });
    } catch (err) {
      if (err instanceof ApiError) {
        setError(err.message);
        return;
      }
      if (err instanceof ApiConnectionError) {
        setError(err.message);
        return;
      }
      if (err instanceof Error) {
        setError(err.message);
        return;
      }
      setError(`Erreur inattendue pendant l’appel à ${apiUrl("/api/auth/login")}.`);
    } finally {
      setPending(false);
    }
  }

  return (
    <div className="mx-auto max-w-md">
      <PageTitle kicker="Compte" titre="Connexion" />
      <Card className="p-5">
        <form className="space-y-4" onSubmit={onSubmit}>
          <Field id="email" label="E-mail">
            <input
              id="email"
              name="email"
              type="email"
              autoComplete="email"
              required
              value={email}
              onChange={(event) => setEmail(event.target.value)}
              className={champ}
            />
          </Field>
          <Field id="password" label="Mot de passe">
            <input
              id="password"
              name="password"
              type="password"
              autoComplete="current-password"
              required
              value={password}
              onChange={(event) => setPassword(event.target.value)}
              className={champ}
            />
          </Field>
          {error ? (
            <p role="alert" className="text-sm text-red-700 dark:text-red-300">
              {error}
            </p>
          ) : null}
          <Button type="submit" disabled={pending}>
            {pending ? "Connexion…" : "Se connecter"}
          </Button>
        </form>
      </Card>
      <p className="mt-4 text-sm text-slate-600 dark:text-slate-300">
        Pas encore de compte ?{" "}
        <Link to="/register" className="font-medium text-action">
          Inscription
        </Link>
      </p>
    </div>
  );
}
