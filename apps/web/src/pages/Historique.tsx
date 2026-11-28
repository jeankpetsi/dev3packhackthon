import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { PageTitle } from "../components/ui";
import { ApiError, apiGet } from "../lib/api";
import { useAuth } from "../lib/auth";
import { confianceLibelle, type LibelleConfiance } from "../lib/preuves";

type Ligne = {
  id: string;
  statut: string;
  etape: string;
  creee_le: string;
  terminee_le: string | null;
  score_confiance: number | null;
  libelle_confiance: LibelleConfiance | null;
};

export function Historique() {
  const { session, loading } = useAuth();
  const [lignes, setLignes] = useState<Ligne[]>([]);
  const [erreur, setErreur] = useState<string | null>(null);

  useEffect(() => {
    if (!session) return;
    let actif = true;
    apiGet<{ analyses: Ligne[] }>("/api/analyses", session.access_token)
      .then((data) => {
        if (actif) setLignes(data.analyses);
      })
      .catch((err: unknown) => {
        if (!actif) return;
        setErreur(err instanceof ApiError ? err.message : "Impossible de joindre l’API.");
      });
    return () => {
      actif = false;
    };
  }, [session]);

  if (loading) return <p className="text-sm">Chargement…</p>;
  if (!session) {
    return (
      <div className="mx-auto max-w-3xl">
        <PageTitle kicker="Compte" titre="Historique" />
        <p className="text-sm">
          <Link to="/login" className="font-medium text-action">
            Connectez-vous
          </Link>{" "}
          pour voir vos analyses.
        </p>
      </div>
    );
  }

  return (
    <div className="mx-auto max-w-3xl">
      <PageTitle kicker="Compte" titre="Historique" texte="Les analyses de ce compte." />
      {erreur ? <p className="text-sm text-red-700">{erreur}</p> : null}
      {lignes.length === 0 && !erreur ? (
        <div className="rounded-xl border border-dashed border-slate-300 px-6 py-12 text-center dark:border-white/15">
          <p className="font-medium">Aucune analyse à afficher</p>
          <Link to="/" className="mt-4 inline-block text-sm font-medium text-action">
            Vérifier un contenu
          </Link>
        </div>
      ) : (
        <ul className="divide-y divide-slate-200 dark:divide-white/10">
          {lignes.map((ligne) => (
            <li key={ligne.id} className="flex items-center justify-between gap-4 py-3 text-sm">
              <div>
                <Link to={`/analyses/${ligne.id}`} className="font-medium text-action">
                  {ligne.statut}
                </Link>
                <p className="text-slate-500">
                  {new Intl.DateTimeFormat("fr", { dateStyle: "medium", timeStyle: "short" }).format(new Date(ligne.creee_le))}
                  {" · "}
                  {ligne.etape}
                  {ligne.libelle_confiance ? ` · ${confianceLibelle[ligne.libelle_confiance]}` : ""}
                </p>
              </div>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
