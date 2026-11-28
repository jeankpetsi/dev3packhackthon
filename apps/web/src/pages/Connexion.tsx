import { useState, type FormEvent } from "react";
import { Link } from "react-router-dom";
import { Button, Card, Field, PageTitle, champ } from "../components/ui";

export function Connexion() {
  const [message, setMessage] = useState<string | null>(null);

  function soumettre(event: FormEvent) {
    event.preventDefault();
    setMessage("L'authentification n'est pas encore reliée. Aucune session n'a été ouverte.");
  }

  return (
    <div className="mx-auto max-w-md">
      <PageTitle kicker="Compte" titre="Connexion" />
      <Card className="p-5">
        <form className="space-y-4" onSubmit={soumettre}>
          <Field id="email" label="Adresse e-mail">
            <input id="email" type="email" required autoComplete="email" className={champ} />
          </Field>
          <Field id="mot-de-passe" label="Mot de passe">
            <input id="mot-de-passe" type="password" required autoComplete="current-password" className={champ} />
          </Field>
          <Button type="submit">Se connecter</Button>
          {message ? <p className="text-sm text-slate-600 dark:text-slate-300">{message}</p> : null}
        </form>
      </Card>
      <p className="mt-4 text-sm text-slate-600 dark:text-slate-300">
        Pas de compte ?{" "}
        <Link to="/register" className="font-medium text-action">
          Créer un compte
        </Link>
      </p>
    </div>
import { FormEvent, useState } from "react";
import { Link, Navigate, useNavigate } from "react-router-dom";
import { apiPost, ApiError, type LoginResponse } from "../lib/api";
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
      setError("Impossible de joindre l’API.");
    } finally {
      setPending(false);
    }
  }

  return (
    <section>
      <h1>Connexion</h1>
      <form onSubmit={onSubmit}>
        <p>
          <label htmlFor="email">E-mail</label>
          <br />
          <input
            id="email"
            name="email"
            type="email"
            autoComplete="email"
            required
            value={email}
            onChange={(event) => setEmail(event.target.value)}
          />
        </p>
        <p>
          <label htmlFor="password">Mot de passe</label>
          <br />
          <input
            id="password"
            name="password"
            type="password"
            autoComplete="current-password"
            required
            value={password}
            onChange={(event) => setPassword(event.target.value)}
          />
        </p>
        {error ? <p role="alert">{error}</p> : null}
        <button type="submit" disabled={pending}>
          {pending ? "Connexion…" : "Se connecter"}
        </button>
      </form>
      <p>
        Pas encore de compte ? <Link to="/register">Inscription</Link>
      </p>
    </section>
  );
}
