import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { Card, PageTitle } from "../components/ui";
import { ApiError, apiGet } from "../lib/api";
import { useAuth } from "../lib/auth";

type Quotas = { quotas: Array<{ id: string; quota_jour: number; statut: string; role: string; utilise_aujourd_hui: number }> };
type Domaines = { domaines: Array<{ domaine: string; niveau: string }> };
type Couts = { total_analyses: number; total_jetons: number; cout_total_estime: number; taux_echec: string | number };
type Audit = { events?: unknown[]; audit?: unknown[] } | unknown[];

export function Admin() {
  const { session, loading } = useAuth();
  const [quotas, setQuotas] = useState<Quotas["quotas"]>([]);
  const [domaines, setDomaines] = useState<Domaines["domaines"]>([]);
  const [couts, setCouts] = useState<Couts | null>(null);
  const [journal, setJournal] = useState(0);
  const [erreur, setErreur] = useState<string | null>(null);

  useEffect(() => {
    if (!session) return;
    const token = session.access_token;
    let actif = true;
    Promise.all([
      apiGet<Quotas>("/api/admin/quotas", token),
      apiGet<Domaines>("/api/admin/domaines", token),
      apiGet<Couts>("/api/admin/couts", token),
      apiGet<Audit>("/api/admin/audit?limit=20", token),
    ])
      .then(([q, d, c, a]) => {
        if (!actif) return;
        setQuotas(q.quotas);
        setDomaines(d.domaines);
        setCouts(c);
        const events = Array.isArray(a) ? a : (a.events ?? a.audit ?? []);
        setJournal(events.length);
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
      <p className="text-sm">
        <Link to="/login" className="font-medium text-action">Connexion</Link> requise.
      </p>
    );
  }

  return (
    <div className="mx-auto max-w-3xl space-y-6">
      <PageTitle kicker="Administration" titre="Pilotage" texte="Quotas, sources de confiance, coûts et journal." />
      {erreur ? <p className="text-sm text-red-700">{erreur}</p> : null}
      <Card className="p-4 text-sm">
        <h2 className="font-medium">Coûts sur 30 jours</h2>
        {couts ? (
          <p className="mt-2 text-slate-600 dark:text-slate-300">
            {couts.total_analyses} analyses, {couts.total_jetons} jetons, coût estimé {couts.cout_total_estime}, échecs {couts.taux_echec} %.
          </p>
        ) : null}
      </Card>
      <Card className="p-4 text-sm">
        <h2 className="font-medium">Quotas</h2>
        <ul className="mt-2 space-y-1">
          {quotas.map((quota) => (
            <li key={quota.id}>
              {quota.role} · {quota.utilise_aujourd_hui}/{quota.quota_jour} · {quota.statut}
            </li>
          ))}
        </ul>
      </Card>
      <Card className="p-4 text-sm">
        <h2 className="font-medium">Sources de confiance</h2>
        <ul className="mt-2 space-y-1">
          {domaines.map((domaine) => (
            <li key={domaine.domaine}>
              {domaine.domaine} · {domaine.niveau}
            </li>
          ))}
        </ul>
      </Card>
      <Card className="p-4 text-sm">
        <h2 className="font-medium">Journal</h2>
        <p className="mt-2 text-slate-600 dark:text-slate-300">{journal} événements chargés.</p>
      </Card>
    </div>
  );
}
