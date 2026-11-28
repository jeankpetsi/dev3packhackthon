import { Link } from "react-router-dom";
import { Card, PageTitle } from "../components/ui";

const actions = [
  { to: "/", titre: "Nouvelle vérification", texte: "Soumettre un texte, un lien, une image ou une vidéo." },
  { to: "/historique", titre: "Historique", texte: "Retrouver les analyses de ce compte." },
  { to: "/login", titre: "Connexion", texte: "Le compte et les consentements passent par l'authentification." },
];
import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { apiGet, ApiError, type MeResponse } from "../lib/api";
import { useAuth } from "../lib/auth";

export function Compte() {
  const { session, loading, configured, signOut } = useAuth();
  const [me, setMe] = useState<MeResponse | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!session) {
      setMe(null);
      return;
    }

    let cancelled = false;
    apiGet<MeResponse>("/api/me", session.access_token)
      .then((data) => {
        if (!cancelled) {
          setMe(data);
          setError(null);
        }
      })
      .catch((err: unknown) => {
        if (cancelled) {
          return;
        }
        if (err instanceof ApiError) {
          setError(err.message);
          return;
        }
        setError("Impossible de joindre l’API.");
      });

    return () => {
      cancelled = true;
    };
  }, [session]);

  if (loading) {
    return (
      <section>
        <h1>Compte</h1>
        <p>Chargement de la session…</p>
      </section>
    );
  }

  if (!configured) {
    return (
      <section>
        <h1>Compte</h1>
        <p>Variables VITE_SUPABASE_URL et VITE_SUPABASE_ANON_KEY manquantes.</p>
      </section>
    );
  }

  if (!session) {
    return (
      <section>
        <h1>Compte</h1>
        <p>
          Vous n’êtes pas connecté. <Link to="/login">Connexion</Link>
        </p>
      </section>
    );
  }

  return (
    <div className="mx-auto max-w-3xl">
      <PageTitle
        kicker="Compte"
        titre="Tableau de bord"
        texte="Les actions disponibles pour un compte. Les quotas et le journal restent du côté de l'administration."
      />
      <div className="grid gap-3 sm:grid-cols-3">
        {actions.map((action) => (
          <Link key={action.to} to={action.to} className="block transition-transform duration-200 hover:-translate-y-0.5">
            <Card className="h-full p-4">
              <h2 className="font-medium">{action.titre}</h2>
              <p className="mt-2 text-sm leading-relaxed text-slate-600 dark:text-slate-300">{action.texte}</p>
            </Card>
          </Link>
        ))}
      </div>
    </div>
    <section>
      <h1>Compte</h1>
      <p>E-mail : {session.user.email}</p>
      {me ? (
        <ul>
          <li>Identifiant : {me.id}</li>
          <li>Rôle : {me.role}</li>
          <li>Statut : {me.statut}</li>
        </ul>
      ) : null}
      {error ? <p role="alert">{error}</p> : null}
      <button type="button" onClick={() => void signOut()}>
        Se déconnecter
      </button>
    </section>
  );
}
