import { useEffect, useState } from "react";
import { Link, useParams } from "react-router-dom";
import { Card, Mentions, PageTitle } from "../components/ui";
import { apiDownload, apiUrl } from "../lib/api";
import { useAuth } from "../lib/auth";

type IntegriteResult = {
  resultat: "INTEGRE" | "ALTEREE" | "NON_ANCREE" | "NON_VERIFIABLE";
  analysisHash: string;
  contentHash: string;
  computedAnalysisHash: string;
  localMatch: boolean;
  contentMatch: boolean;
  txHash: string | null;
  blockNumber: number | null;
  explorerUrl: string | null;
};

type IntegriteState =
  | { kind: "loading" }
  | { kind: "error"; message: string }
  | { kind: "success"; data: IntegriteResult };

const statusLabels: Record<IntegriteResult["resultat"], { label: string; className: string }> = {
  INTEGRE: {
    label: "Intègre",
    className: "border-emerald-700/25 bg-emerald-50 text-emerald-950 dark:bg-emerald-950 dark:text-emerald-50",
  },
  ALTEREE: {
    label: "Altérée",
    className: "border-red-700/25 bg-red-50 text-red-950 dark:bg-red-950 dark:text-red-50",
  },
  NON_ANCREE: {
    label: "Non ancrée",
    className: "border-slate-400/40 bg-slate-100 text-slate-800 dark:bg-slate-800 dark:text-slate-100",
  },
  NON_VERIFIABLE: {
    label: "Non vérifiable",
    className: "border-amber-700/25 bg-amber-50 text-amber-950 dark:bg-amber-950 dark:text-amber-50",
  },
};

export function Integrite() {
  const { id } = useParams();
  const { session } = useAuth();
  const [state, setState] = useState<IntegriteState>({ kind: "loading" });

  useEffect(() => {
    if (!id) {
      setState({ kind: "error", message: "ID d'analyse manquant" });
      return;
    }
    if (!session) {
      setState({ kind: "error", message: "Connectez-vous pour vérifier cette analyse." });
      return;
    }
    let actif = true;

    async function verifier() {
      try {
        const headers = { Authorization: `Bearer ${session!.access_token}` };
        const preuveRes = await fetch(apiUrl(`/api/analyses/${id}/preuve`), { headers });
        if (!preuveRes.ok) throw new Error("Preuve non disponible");
        const preuve = (await preuveRes.json()) as { contentHash?: string };
        const contentHash = preuve.contentHash ?? "";

        const verifyRes = await fetch(apiUrl(`/api/analyses/${id}/verify`), {
          method: "POST",
          headers: { ...headers, "Content-Type": "application/json" },
          body: JSON.stringify({ contentHash }),
        });
        const data = (await verifyRes.json()) as IntegriteResult & { message?: string };
        if (!actif) return;
        if (!verifyRes.ok) {
          setState({ kind: "error", message: data.message ?? "Erreur vérification" });
          return;
        }
        setState({ kind: "success", data });
      } catch (e) {
        if (actif) setState({ kind: "error", message: e instanceof Error ? e.message : "Erreur inconnue" });
      }
    }

    void verifier();
    return () => {
      actif = false;
    };
  }, [id, session]);

  if (!id) return <p>Analyse manquante.</p>;

  return (
    <div className="mx-auto max-w-3xl space-y-6">
      <PageTitle
        kicker="Blockchain"
        titre="Vérification d'intégrité"
        texte="Cette page compare l'analyse conservée avec l'empreinte ancrée. Elle ne juge pas si le verdict est vrai."
      />
      {state.kind === "loading" ? <p className="text-sm">Vérification en cours…</p> : null}
      {state.kind === "error" ? (
        <p role="alert" className="text-sm text-red-700 dark:text-red-300">
          {state.message}
        </p>
      ) : null}
      {state.kind === "success" ? <Resultat data={state.data} id={id} /> : null}
      <Mentions />
      <Link to={`/analyses/${id}`} className="inline-block text-sm font-medium text-action">
        Revenir au résultat
      </Link>
    </div>
  );
}

function Resultat({ data, id }: { data: IntegriteResult; id: string }) {
  const { session } = useAuth();
  const [downloadError, setDownloadError] = useState<string | null>(null);
  const status = statusLabels[data.resultat];

  async function telechargerPreuve() {
    if (!session) {
      setDownloadError("Connectez-vous pour télécharger le fichier de preuve.");
      return;
    }
    try {
      await apiDownload(`/api/analyses/${id}/preuve`, session.access_token, `preuve-${id}.json`);
      setDownloadError(null);
    } catch (error) {
      setDownloadError(error instanceof Error ? error.message : "Téléchargement de la preuve impossible.");
    }
  }

  return (
    <>
      <p className={`inline-flex rounded-md border px-3 py-1.5 text-sm font-medium ${status.className}`}>
        {status.label}
      </p>
      <Card className="space-y-3 p-4 text-sm">
        <h2 className="font-medium">Détails techniques</h2>
        <dl className="space-y-2">
          <Ligne terme="Hash d'analyse (on-chain)" valeur={data.analysisHash} />
          <Ligne terme="Hash d'analyse (recalculé local)" valeur={data.computedAnalysisHash} />
          <Ligne terme="Correspondance hash analyse" valeur={data.localMatch ? "Identique" : "Différent"} />
          <Ligne terme="Hash de contenu (fourni)" valeur={data.contentHash} />
          <Ligne terme="Correspondance hash contenu" valeur={data.contentMatch ? "Identique" : "Différent"} />
          {data.txHash ? <Ligne terme="Transaction d'ancrage" valeur={data.txHash} /> : null}
          {data.blockNumber != null ? <Ligne terme="Bloc" valeur={`#${data.blockNumber}`} /> : null}
        </dl>
      </Card>
      <div className="flex flex-wrap gap-4 text-sm font-medium">
        {data.explorerUrl ? (
          <a href={data.explorerUrl} target="_blank" rel="noreferrer" className="text-action">
            Voir sur l'explorateur
          </a>
        ) : null}
        <button type="button" onClick={() => void telechargerPreuve()} className="text-action">
          Télécharger le fichier de preuve
        </button>
      </div>
      {downloadError ? <p role="alert" className="text-sm text-red-700 dark:text-red-300">{downloadError}</p> : null}
    </>
  );
}

function Ligne({ terme, valeur }: { terme: string; valeur: string }) {
  return (
    <div>
      <dt className="text-slate-500 dark:text-slate-400">{terme}</dt>
      <dd className="break-all font-mono text-xs">{valeur}</dd>
    </div>
  );
}
