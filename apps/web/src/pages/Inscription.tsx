import { useState, type FormEvent } from "react";
import { Link } from "react-router-dom";
import { Button, Card, Field, PageTitle, champ } from "../components/ui";

export function Inscription() {
  const [message, setMessage] = useState<string | null>(null);

  function soumettre(event: FormEvent) {
    event.preventDefault();
    setMessage("La création de compte n'est pas encore reliée. Aucun compte n'a été créé.");
  }

  return (
    <div className="mx-auto max-w-md">
      <PageTitle
        kicker="Compte"
        titre="Inscription"
        texte="Le compte sert à retrouver ses analyses et à porter les consentements."
      />
      <Card className="p-5">
        <form className="space-y-4" onSubmit={soumettre}>
          <Field id="email" label="Adresse e-mail">
            <input id="email" type="email" required autoComplete="email" className={champ} />
          </Field>
          <Field id="mot-de-passe" label="Mot de passe">
            <input id="mot-de-passe" type="password" required autoComplete="new-password" minLength={8} className={champ} />
          </Field>
          <label className="flex items-start gap-2 text-sm leading-relaxed">
            <input type="checkbox" required className="mt-1" />
            <span>J'accepte que le contenu soumis soit traité pour produire un verdict assisté.</span>
          </label>
          <Button type="submit">Créer le compte</Button>
          {message ? <p className="text-sm text-slate-600 dark:text-slate-300">{message}</p> : null}
        </form>
      </Card>
      <p className="mt-4 text-sm">
        <Link to="/login" className="font-medium text-action">
          Déjà un compte
        </Link>
      </p>
    </div>
import { FormEvent, useState } from "react";
import { Link, Navigate, useNavigate } from "react-router-dom";
import { useAuth } from "../lib/auth";
import { supabase } from "../lib/supabase";

const MIN_PASSWORD_LENGTH = 10;

function isWeakPassword(password: string): boolean {
  return password.length < MIN_PASSWORD_LENGTH;
}

function isAlreadyRegistered(message: string): boolean {
  const normalized = message.toLowerCase();
  return (
    normalized.includes("already registered") ||
    normalized.includes("already been registered") ||
    normalized.includes("user already exists")
  );
}

export function Inscription() {
  const { session, configured } = useAuth();
  const navigate = useNavigate();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [accepted, setAccepted] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);
  const [pending, setPending] = useState(false);

  if (session) {
    return <Navigate to="/" replace />;
  }

  async function onSubmit(event: FormEvent) {
    event.preventDefault();
    setError(null);
    setInfo(null);

    if (!configured || !supabase) {
      setError("Supabase n’est pas configuré (variables VITE_SUPABASE_*).");
      return;
    }
    if (!accepted) {
      setError("Vous devez accepter les conditions d’usage.");
      return;
    }
    if (isWeakPassword(password)) {
      setError(
        `Mot de passe trop court. Minimum ${MIN_PASSWORD_LENGTH} caractères.`,
      );
      return;
    }

    setPending(true);
    const { data, error: signUpError } = await supabase.auth.signUp({
      email: email.trim(),
      password,
    });
    setPending(false);

    if (signUpError) {
      if (isAlreadyRegistered(signUpError.message)) {
        setError("Impossible de créer le compte avec ces informations.");
        return;
      }
      if (signUpError.message.toLowerCase().includes("password")) {
        setError(
          `Mot de passe refusé. Utilisez au moins ${MIN_PASSWORD_LENGTH} caractères.`,
        );
        return;
      }
      setError("Impossible de créer le compte avec ces informations.");
      return;
    }

    if (data.session) {
      navigate("/", { replace: true });
      return;
    }

    setInfo(
      "Compte créé. Si la confirmation e-mail est activée, ouvrez le lien reçu avant de vous connecter.",
    );
  }

  return (
    <section>
      <h1>Inscription</h1>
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
            autoComplete="new-password"
            required
            minLength={MIN_PASSWORD_LENGTH}
            value={password}
            onChange={(event) => setPassword(event.target.value)}
          />
        </p>
        <p>
          Au moins {MIN_PASSWORD_LENGTH} caractères. Le mot de passe n’est
          jamais stocké par ProofNews : Supabase Auth le hache.
        </p>
        <p>
          <label>
            <input
              type="checkbox"
              checked={accepted}
              onChange={(event) => setAccepted(event.target.checked)}
            />{" "}
            J’accepte les conditions d’usage.
          </label>
        </p>
        {error ? <p role="alert">{error}</p> : null}
        {info ? <p>{info}</p> : null}
        <button type="submit" disabled={pending}>
          {pending ? "Création…" : "Créer le compte"}
        </button>
      </form>
      <p>
        Déjà un compte ? <Link to="/login">Connexion</Link>
      </p>
    </section>
  );
}
