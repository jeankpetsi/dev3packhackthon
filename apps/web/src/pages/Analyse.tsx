// React. Page de preuves (BF-014). Le verdict affiché est celui déjà produit, il n'est pas recalculé ici.
import { useEffect, useState } from "react";
import { Link, useParams } from "react-router-dom";
import { LoaderCircle } from "lucide-react";
import { Button, Card, Mentions, VerdictMark } from "../components/ui";
import { ApiError, apiDelete, apiPost } from "../lib/api";
import {
  chargerAnalyse,
  confianceLibelle,
  etapes,
  niveaux,
  relations,
  verdicts,
  type Etape,
  type Preuve,
  type Relation,
} from "../lib/preuves";
import { useAuth } from "../lib/auth";

const parcours: Etape[] = ["RECEPTION", "EXTRACTION", "RECHERCHE", "CONFRONTATION", "VERDICT", "ANCRAGE"];

export function Analyse() {
  const { id } = useParams();
  const { session } = useAuth();
  const [lien, setLien] = useState<{ id: string; url: string } | null>(null);
  const [erreurLien, setErreurLien] = useState<string | null>(null);
  const [preuve, setPreuve] = useState<Preuve | null>(null);
  const [suivi, setSuivi] = useState<{ etape: Etape; message: string } | null>(null);
  const [echec, setEchec] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [relecture, setRelecture] = useState(0);

  useEffect(() => {
    if (!id) return;
    let actif = true;
    let minuteur = 0;

    async function lire() {
      const resultat = await chargerAnalyse(id!, session?.access_token);
      if (!actif) return;
      if (resultat.kind === "preuve") {
        setPreuve(resultat.preuve);
        setSuivi(null);
        setEchec(null);
        setMessage(null);
        return;
      }
      setPreuve(null);
      if (resultat.kind === "suivi") {
        setSuivi({ etape: resultat.etape, message: resultat.message });
        setEchec(null);
        setMessage(null);
        minuteur = window.setTimeout(lire, 2000);
        return;
      }
      setSuivi(null);
      if (resultat.kind === "echec") {
        setEchec(resultat.message);
        setMessage(null);
        return;
      }
      setEchec(null);
      setMessage(resultat.kind === "introuvable" ? "Cette analyse est introuvable." : resultat.message);
    }

    void lire();
    return () => {
      actif = false;
      window.clearTimeout(minuteur);
    };
  }, [id, session?.access_token, relecture]);

  if (!id) return <p>Analyse manquante.</p>;
  if (suivi) return <Progression etape={suivi.etape} message={suivi.message} />;
  if (echec) {
    return (
      <div className="mx-auto max-w-3xl space-y-3">
        <h1 className="text-2xl font-semibold">Analyse en échec</h1>
        <p className="text-sm text-red-700 dark:text-red-300">{echec}</p>
        {session ? (
          <Button
            type="button"
            onClick={() => {
              void apiPost(`/api/analyses/${id}/retry`, {}, session.access_token).then(() => {
                setEchec(null);
                setRelecture((valeur) => valeur + 1);
              });
            }}
          >
            Relancer l’analyse
          </Button>
        ) : null}
      </div>
    );
  }
  if (!preuve) {
    return (
      <p className="flex items-center gap-2 text-sm text-slate-600 dark:text-slate-300">
        {message ? null : <LoaderCircle size={16} className="animate-spin text-action" />}
        {message ?? "Chargement du résultat."}
      </p>
    );
  }
  async function partager() {
    if (!session) return;
    setErreurLien(null);
    try {
      const cree = await apiPost<{ id: string; url: string }>(`/api/analyses/${id}/partage`, {}, session.access_token);
      setLien(cree);
    } catch (err) {
      setErreurLien(err instanceof ApiError ? err.message : "Le lien n'a pas pu être créé.");
    }
  }

  return (
    <div className="space-y-4">
      <PagePreuves preuve={preuve} />
      {session ? (
        <div className="mx-auto max-w-3xl space-y-2">
          <Button type="button" onClick={() => void partager()}>
            Créer un lien de lecture
          </Button>
          {lien ? (
            <p className="text-sm">
              {lien.url}{" "}
              <button
                type="button"
                className="font-medium text-action"
                onClick={() => {
                  void apiDelete(`/api/shares/${lien.id}`, session.access_token).then(() => setLien(null));
                }}
              >
                Révoquer
              </button>
            </p>
          ) : null}
          {erreurLien ? <p className="text-sm text-red-700">{erreurLien}</p> : null}
        </div>
      ) : null}
    </div>
  );
}

function Progression({ etape, message }: { etape: Etape; message: string }) {
  const index = parcours.indexOf(etape);
  return (
    <div className="mx-auto max-w-3xl">
      <h1 className="text-2xl font-semibold tracking-tight">Analyse en cours</h1>
      <p className="mt-2 flex items-center gap-2 text-sm text-slate-600 dark:text-slate-300">
        <LoaderCircle size={16} className="animate-spin text-action" />
        {message}
      </p>
      <ol className="mt-6 space-y-2">
        {parcours.map((etapeParcours, position) => {
          const atteinte = index >= position && index !== -1;
          const courante = etapeParcours === etape;
          return (
            <li
              key={etapeParcours}
              className={`rounded-lg border px-3 py-2 text-sm transition-colors duration-200 ${
                courante
                  ? "border-action bg-blue-50 font-medium text-action dark:bg-action/10"
                  : atteinte
                    ? "border-slate-200 text-night dark:border-white/10 dark:text-slate-100"
                    : "border-slate-200 text-slate-400 dark:border-white/10 dark:text-slate-500"
              }`}
            >
              {etapes[etapeParcours]}
            </li>
          );
        })}
      </ol>
    </div>
  );
}

function PagePreuves({ preuve }: { preuve: Preuve }) {
  const verdict = verdicts[preuve.verdict];
  const confiance = confianceLibelle[preuve.confiance.libelle];
  const score =
    preuve.confiance.libelle === "SANS_OBJET" || preuve.confiance.score === null ? null : preuve.confiance.score;

  return (
    <article className="mx-auto max-w-3xl space-y-6">
      <p className="text-sm text-slate-500 dark:text-slate-400">
        Analyse du {formaterDate(preuve.termineeLe)} — {libelleStatut(preuve.statut)}
        {preuve.langue ? ` — langue ${preuve.langue}` : ""}
      </p>
      {preuve.texteTronque ? (
        <p className="text-sm text-slate-600 dark:text-slate-300">Le texte soumis a été tronqué à 10 000 caractères.</p>
      ) : null}
      {preuve.domaineSource ? (
        <p className="text-sm text-slate-600 dark:text-slate-300">
          Domaine {preuve.domaineSource}
          {preuve.niveauDomaine ? ` — ${niveaux[preuve.niveauDomaine]}` : ""}.
        </p>
      ) : null}
      {preuve.signauxAlerte && preuve.signauxAlerte.length > 0 ? (
        <p className="text-sm text-slate-600 dark:text-slate-300">
          Signaux indicatifs, sans valeur de preuve : {preuve.signauxAlerte.join(", ")}.
        </p>
      ) : null}
      <header className="space-y-3">
        <VerdictMark code={preuve.verdict} titre={verdict.titre} />
        <h1 className="text-2xl font-semibold tracking-tight">{verdict.titre}</h1>
        <p className="text-sm leading-relaxed text-slate-600 dark:text-slate-300">{verdict.sens}</p>
      </header>
      <Card className="p-4">
        <p className="text-sm">
          Confiance : <strong>{confiance}</strong>
          {score === null ? "" : ` (${score}/100)`}. Indicateur heuristique, pas une probabilité.
        </p>
        {score !== null ? (
          <div className="mt-3 h-1.5 max-w-xs overflow-hidden rounded-full bg-slate-200 dark:bg-white/10" aria-hidden>
            <div className="h-full rounded-full bg-action" style={{ width: `${score}%` }} />
          </div>
        ) : null}
      </Card>
      {preuve.manques.length > 0 ? (
        <ul className="list-disc space-y-1 pl-5 text-sm text-slate-700 dark:text-slate-300">
          {preuve.manques.map((manque) => (
            <li key={manque}>{manque}</li>
          ))}
        </ul>
      ) : null}
      <p className="text-sm leading-relaxed">{preuve.explication}</p>
      <p className="text-sm leading-relaxed text-slate-600 dark:text-slate-300">{preuve.limites}</p>
      <Mentions />
      <h2 className="text-lg font-semibold">Affirmations et sources</h2>
      <div className="space-y-3">
        {preuve.affirmations
          .slice()
          .sort((a, b) => a.rang - b.rang)
          .map((affirmation) => (
            <details
              key={affirmation.id}
              open={affirmation.centrale}
              className="rounded-xl border border-slate-200 bg-white p-4 open:shadow-sm dark:border-white/10 dark:bg-white/[0.04]"
            >
              <summary className="cursor-pointer list-none">
                <span className="flex flex-wrap items-center gap-2">
                  <VerdictMark code={affirmation.code} titre={verdicts[affirmation.code].titre} />
                </span>
                <span className="mt-2 block text-sm">{affirmation.texte}</span>
              </summary>
              <p className="mt-3 text-sm leading-relaxed text-slate-700 dark:text-slate-300">{affirmation.explication}</p>
              <ul className="mt-4 space-y-3">
                {affirmation.sources.map((source) => (
                  <li key={source.id} className="rounded-lg border border-slate-200 p-3 dark:border-white/10">
                    <p className="text-sm font-medium">
                      {relations[source.relation as Relation]} — {niveaux[source.niveau]} — {source.domaine}
                    </p>
                    <p className="mt-1 text-sm text-slate-600 dark:text-slate-300">{source.titre}</p>
                    <blockquote className="mt-2 border-l-2 border-signal pl-3 text-sm leading-relaxed">
                      {source.extrait}
                    </blockquote>
                    <p className="mt-2 text-xs text-slate-500">Consultée le {formaterDate(source.consulteeLe)}.</p>
                    {source.disponible && source.url ? (
                      <a href={source.url} target="_blank" rel="noreferrer" className="mt-2 inline-block text-sm font-medium text-action">
                        Ouvrir la source
                      </a>
                    ) : (
                      <p className="mt-2 text-sm text-slate-600 dark:text-slate-300">
                        Source devenue indisponible. L'extrait et la date de consultation sont conservés.
                      </p>
                    )}
                  </li>
                ))}
              </ul>
            </details>
          ))}
      </div>
      <Link to={`/analyses/${preuve.id}/integrite`} className="inline-block text-sm font-medium text-action">
        Vérifier l'intégrité
      </Link>
    </article>
  );
}

function libelleStatut(statut: Preuve["statut"]): string {
  if (statut === "ANCREE") return "ancrée";
  if (statut === "ANCRAGE_EN_ATTENTE") return "non encore ancrée";
  return "verdict produit";
}

function formaterDate(iso: string): string {
  return new Intl.DateTimeFormat("fr", { dateStyle: "long", timeStyle: "short" }).format(new Date(iso));
}
