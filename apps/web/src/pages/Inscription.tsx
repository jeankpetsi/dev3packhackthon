import { useState, type FormEvent } from "react";
import { Link, Navigate, useNavigate } from "react-router-dom";
import { Button, Card, Field, PageTitle, champ } from "../components/ui";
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
      setError(`Mot de passe trop court. Minimum ${MIN_PASSWORD_LENGTH} caractères.`);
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
        setError(`Mot de passe refusé. Utilisez au moins ${MIN_PASSWORD_LENGTH} caractères.`);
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
    <div className="mx-auto max-w-md">
      <PageTitle
        kicker="Compte"
        titre="Inscription"
        texte="Le compte sert à retrouver ses analyses et à porter les consentements."
      />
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
              autoComplete="new-password"
              required
              minLength={MIN_PASSWORD_LENGTH}
              value={password}
              onChange={(event) => setPassword(event.target.value)}
              className={champ}
            />
          </Field>
          <p className="text-sm text-slate-600 dark:text-slate-300">
            Au moins {MIN_PASSWORD_LENGTH} caractères. Le mot de passe n’est jamais stocké par ProofNews : Supabase
            Auth le hache.
          </p>
          <label className="flex items-start gap-2 text-sm leading-relaxed">
            <input
              type="checkbox"
              className="mt-1"
              checked={accepted}
              onChange={(event) => setAccepted(event.target.checked)}
            />
            <span>J’accepte les conditions d’usage.</span>
          </label>
          {error ? (
            <p role="alert" className="text-sm text-red-700 dark:text-red-300">
              {error}
            </p>
          ) : null}
          {info ? <p className="text-sm text-slate-600 dark:text-slate-300">{info}</p> : null}
          <Button type="submit" disabled={pending}>
            {pending ? "Création…" : "Créer le compte"}
          </Button>
        </form>
      </Card>
      <p className="mt-4 text-sm">
        <Link to="/login" className="font-medium text-action">
          Déjà un compte
        </Link>
      </p>
    </div>
  );
}
