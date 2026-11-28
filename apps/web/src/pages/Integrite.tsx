import { Link, useParams } from "react-router-dom";
import { Card, Mentions, PageTitle } from "../components/ui";

const issues = [
  { titre: "Intègre", texte: "L'empreinte recalculée correspond à celle enregistrée sur le contrat." },
  { titre: "Altérée", texte: "L'empreinte recalculée diffère de l'enregistrement." },
  { titre: "Non vérifiable", texte: "L'ancrage est absent, en attente, ou le réseau ne répond pas." },
];
// React. Page de vérification d'intégrité (BF-018).
import { useEffect, useState } from "react";
import { useParams, Link } from "react-router-dom";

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

const statusLabels: Record<IntegriteResult["resultat"], { label: string; color: string; icon: string }> = {
  INTEGRE: { label: "Intègre", color: "#16a34a", icon: "✅" },
  ALTEREE: { label: "Altérée", color: "#dc2626", icon: "❌" },
  NON_ANCREE: { label: "Non ancrée", color: "#6b7280", icon: "⏳" },
  NON_VERIFIABLE: { label: "Non vérifiable", color: "#f59e0b", icon: "❓" },
};

export function Integrite() {
  const { id } = useParams();
  const [state, setState] = useState<IntegriteState>({ kind: "loading" });

  useEffect(() => {
    if (!id) {
      setState({ kind: "error", message: "ID d'analyse manquant" });
      return;
    }
    let actif = true;

    async function verifier() {
      try {
        // 1. Récupérer le fichier de preuve pour avoir le contentHash attendu
        const preuveRes = await fetch(`/api/analyses/${id}/preuve`);
        if (!preuveRes.ok) throw new Error("Preuve non disponible");
        const preuve = await preuveRes.json();

        // Extraire le contentHash du document canonique
        // Le contentHash est dans le document (champ contentHash ou calculable)
        const contentHash = preuve.contentHash ?? "";

        // 2. Appeler l'API de vérification
        const verifyRes = await fetch(`/api/analyses/${id}/verify`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ contentHash }),
        });
        const data = await verifyRes.json();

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

    verifier();
    return () => { actif = false; };
  }, [id]);

  if (!id) return <p>Analyse manquante.</p>;

  if (state.kind === "loading") {
    return (
      <section className="integrite">
        <h1>Vérification d'intégrité</h1>
        <p>Vérification en cours...</p>
      </section>
    );
  }

  if (state.kind === "error") {
    return (
      <section className="integrite">
        <h1>Vérification d'intégrité</h1>
        <p className="erreur">Erreur : {state.message}</p>
        <p><Link to={`/analyses/${id}`}>Retour à l'analyse</Link></p>
      </section>
    );
  }

  const { data } = state;
  const status = statusLabels[data.resultat];

  return (
    <div className="mx-auto max-w-3xl space-y-6">
      <PageTitle
        kicker="Blockchain"
        titre="Vérification d'intégrité"
        texte="Cette page compare l'analyse conservée avec l'empreinte ancrée. Elle ne juge pas si le verdict est vrai."
      />
      {id ? (
        <p className="text-sm text-slate-600 dark:text-slate-300">
          Analyse <span className="font-medium text-night dark:text-white">{id}</span>. La lecture du contrat n'est pas
          encore reliée : aucun statut intègre, altéré ou non vérifiable n'est affirmé.
        </p>
      ) : null}
      <div className="grid gap-3 sm:grid-cols-3">
        {issues.map((issue) => (
          <Card key={issue.titre} className="p-4">
            <h2 className="font-medium">{issue.titre}</h2>
            <p className="mt-2 text-sm leading-relaxed text-slate-600 dark:text-slate-300">{issue.texte}</p>
          </Card>
        ))}
      </div>
      <Mentions />
      {id ? (
        <Link to={`/analyses/${id}`} className="inline-block text-sm font-medium text-action">
          Revenir au résultat
        </Link>
      ) : null}
    </div>
    <section className="integrite">
      <h1>Vérification d'intégrité</h1>

      <div className={`statut ${data.resultat.toLowerCase()}`}>
        <span className="icone">{status.icon}</span>
        <span className="label" style={{ color: status.color }}>{status.label}</span>
      </div>

      <div className="details">
        <h2>Détails techniques</h2>
        <dl>
          <dt>Hash d'analyse (on-chain)</dt>
          <dd><code>{data.analysisHash}</code></dd>

          <dt>Hash d'analyse (recalculé local)</dt>
          <dd><code>{data.computedAnalysisHash}</code></dd>

          <dt>Correspondance hash analyse</dt>
          <dd>{data.localMatch ? "✅ Identique" : "❌ Différent"}</dd>

          <dt>Hash de contenu (fourni)</dt>
          <dd><code>{data.contentHash}</code></dd>

          <dt>Correspondance hash contenu</dt>
          <dd>{data.contentMatch ? "✅ Identique" : "❌ Différent"}</dd>

          {data.txHash && (
            <>
              <dt>Transaction d'ancrage</dt>
              <dd><code>{data.txHash}</code></dd>
              <dt>Bloc</dt>
              <dd>#{data.blockNumber}</dd>
            </>
          )}
        </dl>
      </div>

      <div className="actions">
        {data.explorerUrl && (
          <a href={data.explorerUrl} target="_blank" rel="noreferrer" className="btn">
            Voir sur l'explorateur
          </a>
        )}
        <Link to={`/analyses/${id}/preuve`} className="btn secondaire">
          Télécharger le fichier de preuve
        </Link>
        <Link to={`/analyses/${id}`} className="btn secondaire">
          Retour à l'analyse
        </Link>
      </div>

      <aside className="mentions">
        <h3>Ce que cela signifie</h3>
        <ul>
          <li><strong>Intègre :</strong> L'analyse est ancrée sur la blockchain et son contenu n'a pas été modifié depuis.</li>
          <li><strong>Altérée :</strong> L'analyse est ancrée mais le hash de contenu ne correspond pas. L'analyse a pu être modifiée après ancrage.</li>
          <li><strong>Non ancrée :</strong> L'analyse n'a pas encore été ancrée sur la blockchain (ancrage en attente ou échoué).</li>
          <li><strong>Non vérifiable :</strong> Impossible de contacter la blockchain pour vérifier (RPC indisponible).</li>
        </ul>
        <p className="avertissement">
          ⚠️ L'intégrité blockchain garantit que l'analyse n'a pas été altérée <strong>après</strong> son ancrage.
          Elle ne garantit <strong>pas</strong> la véracité du verdict ni la qualité des sources.
        </p>
      </aside>
    </section>
  );
}