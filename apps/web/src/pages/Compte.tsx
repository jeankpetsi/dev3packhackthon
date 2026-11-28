import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { Card, PageTitle } from "../components/ui";
import { ApiError, apiGet, type MeResponse } from "../lib/api";
import { useAuth } from "../lib/auth";

const actions = [
  { to: "/", titre: "Nouvelle vérification", texte: "Soumettre un texte ou un lien public." },
  { to: "/historique", titre: "Historique", texte: "Retrouver les analyses de ce compte." },
];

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
        if (cancelled) return;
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
      <div className="mx-auto max-w-3xl">
        <PageTitle kicker="Compte" titre="Tableau de bord" texte="Chargement de la session…" />
      </div>
    );
  }

  if (!configured) {
    return (
      <div className="mx-auto max-w-3xl">
        <PageTitle
          kicker="Compte"
          titre="Tableau de bord"
          texte="Variables VITE_SUPABASE_URL et VITE_SUPABASE_ANON_KEY manquantes."
        />
      </div>
    );
  }

  if (!session) {
    return (
      <div className="mx-auto max-w-3xl">
        <PageTitle kicker="Compte" titre="Tableau de bord" />
        <p className="text-sm text-slate-600 dark:text-slate-300">
          Vous n’êtes pas connecté.{" "}
          <Link to="/login" className="font-medium text-action">
            Connexion
          </Link>
        </p>
      </div>
    );
  }

  return (
    <div className="mx-auto max-w-3xl space-y-6">
      <PageTitle
        kicker="Compte"
        titre="Tableau de bord"
        texte="Les actions disponibles pour un compte. Les quotas et le journal restent du côté de l'administration."
      />
      <Card className="space-y-2 p-4 text-sm">
        <p>
          E-mail : <span className="font-medium">{session.user.email}</span>
        </p>
        {me ? (
          <ul className="space-y-1 text-slate-600 dark:text-slate-300">
            <li>Identifiant : {me.id}</li>
            <li>Rôle : {me.role}</li>
            <li>Statut : {me.statut}</li>
          </ul>
        ) : null}
        {error ? (
          <p role="alert" className="text-red-700 dark:text-red-300">
            {error}
          </p>
        ) : null}
        <button
          type="button"
          onClick={() => void signOut()}
          className="text-sm font-medium text-action"
        >
          Se déconnecter
        </button>
      </Card>
      {me?.role === "ADMIN" ? (
        <p className="text-sm">
          <Link to="/admin" className="font-medium text-action">
            Administration
          </Link>
        </p>
      ) : null}
      <div className="grid gap-3 sm:grid-cols-2">
        {actions.map((action) => (
          <Link key={action.to} to={action.to} className="block">
            <Card className="h-full p-4">
              <h2 className="font-medium">{action.titre}</h2>
              <p className="mt-2 text-sm leading-relaxed text-slate-600 dark:text-slate-300">{action.texte}</p>
            </Card>
          </Link>
        ))}
      </div>
    </div>
  );
}
