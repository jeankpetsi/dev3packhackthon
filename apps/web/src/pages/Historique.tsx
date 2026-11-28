import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { PageTitle, champ } from "../components/ui";
import { ApiError, apiDelete, apiGet } from "../lib/api";
import { useAuth } from "../lib/auth";
import { confianceLibelle, verdicts, type CodeVerdict, type LibelleConfiance } from "../lib/preuves";

type Ligne = {
  id: string;
  statut: string;
  etape: string;
  creee_le: string;
  terminee_le: string | null;
  score_confiance: number | null;
  libelle_confiance: LibelleConfiance | null;
  type: string | null;
  apercu: string;
  verdict: CodeVerdict | null;
};

export function Historique() {
  const { session, loading } = useAuth();
  const [lignes, setLignes] = useState<Ligne[]>([]);
  const [erreur, setErreur] = useState<string | null>(null);
  const [q, setQ] = useState("");
  const [type, setType] = useState("");
  const [verdict, setVerdict] = useState("");
  const [depuis, setDepuis] = useState("");

  useEffect(() => {
    if (!session) return;
    let actif = true;
    const params = new URLSearchParams();
    if (q.trim()) params.set("q", q.trim());
    if (type) params.set("type", type);
    if (verdict) params.set("verdict", verdict);
    if (depuis) params.set("depuis", depuis);
    const query = params.toString();
    apiGet<{ analyses: Ligne[] }>(`/api/analyses${query ? `?${query}` : ""}`, session.access_token)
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
  }, [session, q, type, verdict, depuis]);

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
      <div className="mb-4 grid gap-3 sm:grid-cols-2">
        <input className={champ} placeholder="Rechercher" value={q} onChange={(event) => setQ(event.target.value)} />
        <input className={champ} type="date" value={depuis} onChange={(event) => setDepuis(event.target.value)} aria-label="Depuis" />
        <select className={champ} value={type} onChange={(event) => setType(event.target.value)} aria-label="Type">
          <option value="">Tous les types</option>
          <option value="TEXTE">Texte</option>
          <option value="LIEN">Lien</option>
          <option value="IMAGE">Image</option>
          <option value="VIDEO">Vidéo</option>
        </select>
        <select className={champ} value={verdict} onChange={(event) => setVerdict(event.target.value)} aria-label="Verdict">
          <option value="">Tous les verdicts</option>
          {(["V1", "V2", "V3", "V4", "V5", "V6"] as CodeVerdict[]).map((code) => (
            <option key={code} value={code}>
              {code} — {verdicts[code].titre}
            </option>
          ))}
        </select>
      </div>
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
                  {ligne.verdict ? `${ligne.verdict} — ${verdicts[ligne.verdict].titre}` : ligne.statut}
                </Link>
                {ligne.apercu ? <p className="text-slate-600 dark:text-slate-300">{ligne.apercu}</p> : null}
                <p className="text-slate-500">
                  {new Intl.DateTimeFormat("fr", { dateStyle: "medium", timeStyle: "short" }).format(new Date(ligne.creee_le))}
                  {" · "}
                  {ligne.etape}
                  {ligne.type ? ` · ${ligne.type}` : ""}
                  {ligne.libelle_confiance ? ` · ${confianceLibelle[ligne.libelle_confiance]}` : ""}
                </p>
              </div>
              <button
                type="button"
                className="text-sm font-medium text-red-700"
                onClick={() => {
                  if (!session) return;
                  void apiDelete(`/api/analyses/${ligne.id}`, session.access_token).then(() => {
                    setLignes((courantes) => courantes.filter((item) => item.id !== ligne.id));
                  });
                }}
              >
                Supprimer
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
