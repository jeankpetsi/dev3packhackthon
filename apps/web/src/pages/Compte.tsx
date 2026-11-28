import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { Button, Card, Field, PageTitle, champ } from "../components/ui";
import { ApiError, apiDelete, apiGet, apiUrl, type MeResponse } from "../lib/api";
import { useAuth } from "../lib/auth";

const actions = [
  { to: "/", titre: "Nouvelle vérification", texte: "Soumettre un texte ou un lien public." },
  { to: "/historique", titre: "Historique", texte: "Retrouver les analyses de ce compte." },
];

export function Compte() {
  const { session, loading, configured, signOut } = useAuth();
  const [me, setMe] = useState<MeResponse | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [password, setPassword] = useState("");
  const [pending, setPending] = useState(false);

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
            {me.quotaJour ? <li>Quota journalier : {me.quotaJour} analyses</li> : null}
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
      <Card className="space-y-3 p-4 text-sm">
        <h2 className="font-medium">Données du compte</h2>
        <a className="font-medium text-action" href={apiUrl("/api/me/export")} onClick={(event) => {
          event.preventDefault();
          void fetch(apiUrl("/api/me/export"), {
            headers: { Authorization: `Bearer ${session.access_token}` },
          }).then(async (response) => {
            if (!response.ok) {
              setError("L’export n’a pas pu être téléchargé.");
              return;
            }
            const blob = await response.blob();
            const url = URL.createObjectURL(blob);
            const lien = document.createElement("a");
            lien.href = url;
            lien.download = "preuve-compte.json";
            lien.click();
            URL.revokeObjectURL(url);
          });
        }}>
          Télécharger l’export
        </a>
        <form
          className="space-y-3"
          onSubmit={(event) => {
            event.preventDefault();
            setPending(true);
            setError(null);
            void apiDelete("/api/me", session.access_token, { password })
              .then(async () => {
                await signOut();
              })
              .catch((err: unknown) => {
                setError(err instanceof ApiError ? err.message : "Suppression impossible.");
              })
              .finally(() => setPending(false));
          }}
        >
          <Field id="suppression" label="Supprimer le compte (mot de passe)">
            <input
              id="suppression"
              type="password"
              autoComplete="current-password"
              required
              className={champ}
              value={password}
              onChange={(event) => setPassword(event.target.value)}
            />
          </Field>
          <p className="text-slate-600 dark:text-slate-300">
            Les textes soumis sont effacés. Les empreintes déjà ancrées restent sur la chaîne, sans donnée personnelle.
          </p>
          <Button type="submit" disabled={pending}>
            {pending ? "Suppression…" : "Supprimer mon compte"}
          </Button>
        </form>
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
