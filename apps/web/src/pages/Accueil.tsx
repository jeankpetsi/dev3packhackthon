import { useState, type FormEvent } from "react";
import { Link, useNavigate } from "react-router-dom";
import { ApiError, apiPost, type SubmitResponse } from "../lib/api";
import { useAuth } from "../lib/auth";
import { verdicts, type CodeVerdict } from "../lib/preuves";
import { Button, Card, Field, Mentions, VerdictMark, champ } from "../components/ui";

const ordre: CodeVerdict[] = ["V1", "V2", "V3", "V4", "V5", "V6"];

export function Accueil() {
  const { session, loading } = useAuth();
  const navigate = useNavigate();
  const [type, setType] = useState<"TEXTE" | "LIEN">("TEXTE");
  const [texte, setTexte] = useState("");
  const [url, setUrl] = useState("");
  const [contexte, setContexte] = useState("");
  const [consentement, setConsentement] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [duplicate, setDuplicate] = useState<SubmitResponse | null>(null);
  const [pending, setPending] = useState(false);

  async function submit(force: boolean) {
    if (!session) return;
    setError(null);
    setDuplicate(null);
    setPending(true);
    try {
      const result = await apiPost<SubmitResponse>(
        "/api/analyses",
        {
          type,
          texte: type === "TEXTE" ? texte : undefined,
          url: type === "LIEN" ? url : undefined,
          contexte: contexte.trim() || undefined,
          consentement: true,
          force,
        },
        session.access_token,
      );
      if ("duplicate" in result && result.duplicate) {
        setDuplicate(result);
        return;
      }
      navigate(`/analyses/${result.analysisId}`);
    } catch (err) {
      if (err instanceof ApiError) {
        setError(err.message);
        return;
      }
      setError("Impossible de joindre l’API.");
    } finally {
      setPending(false);
    }
  }

  function onSubmit(event: FormEvent) {
    event.preventDefault();
    if (!consentement) {
      setError("Vous devez accepter l’analyse de ce contenu.");
      return;
    }
    void submit(false);
  }

  return (
    <div className="space-y-8">
      <section className="rounded-2xl bg-night px-6 py-10 text-white sm:px-10">
        <p className="text-xs font-medium tracking-[0.16em] text-signal uppercase">Vérification assistée</p>
        <h1 className="mt-3 max-w-xl text-3xl font-semibold tracking-tight sm:text-4xl">
          Un verdict lisible, appuyé sur des sources.
        </h1>
        <p className="mt-4 max-w-2xl text-sm leading-relaxed text-slate-300">
          ProofNews examine un texte ou un lien. L'intelligence artificielle propose une lecture. Des règles fixes
          tranchent le verdict. L'ancrage blockchain conserve l'empreinte du résultat : il prouve qu'il n'a pas été
          modifié, pas qu'il est vrai.
        </p>
      </section>

      <Card className="p-5 sm:p-6">
        {loading ? (
          <p className="text-sm text-slate-600 dark:text-slate-300">Chargement de la session…</p>
        ) : !session ? (
          <div className="space-y-3">
            <h2 className="text-lg font-semibold">Soumettre un contenu</h2>
            <p className="text-sm text-slate-600 dark:text-slate-300">
              Connectez-vous pour soumettre un texte ou un lien.{" "}
              <Link to="/login" className="font-medium text-action">
                Connexion
              </Link>
            </p>
          </div>
        ) : (
          <form className="space-y-4" onSubmit={onSubmit}>
            <h2 className="text-lg font-semibold">Soumettre un contenu</h2>
            <Field id="type" label="Type">
              <select
                id="type"
                className={champ}
                value={type}
                onChange={(event) => setType(event.target.value === "LIEN" ? "LIEN" : "TEXTE")}
              >
                <option value="TEXTE">Texte / message</option>
                <option value="LIEN">Lien public</option>
              </select>
            </Field>
            {type === "TEXTE" ? (
              <Field id="texte" label="Texte">
                <textarea
                  id="texte"
                  required
                  rows={8}
                  className={champ}
                  value={texte}
                  onChange={(event) => setTexte(event.target.value)}
                />
              </Field>
            ) : (
              <Field id="url" label="Lien">
                <input
                  id="url"
                  type="url"
                  required
                  className={champ}
                  value={url}
                  onChange={(event) => setUrl(event.target.value)}
                />
              </Field>
            )}
            <Field id="contexte" label="Contexte (facultatif)">
              <input
                id="contexte"
                className={champ}
                value={contexte}
                onChange={(event) => setContexte(event.target.value)}
              />
            </Field>
            <label className="flex items-start gap-2 text-sm leading-relaxed">
              <input
                type="checkbox"
                className="mt-1"
                checked={consentement}
                onChange={(event) => setConsentement(event.target.checked)}
              />
              <span>J’accepte que ce contenu soit analysé (notice mvp-0.1).</span>
            </label>
            {error ? (
              <p role="alert" className="text-sm text-red-700 dark:text-red-300">
                {error}
              </p>
            ) : null}
            {duplicate && duplicate.duplicate ? (
              <div className="space-y-2 text-sm">
                <p>{duplicate.message}</p>
                <Link to={`/analyses/${duplicate.analysisId}`} className="font-medium text-action">
                  Voir l’analyse existante
                </Link>
                <div>
                  <Button type="button" disabled={pending} onClick={() => void submit(true)}>
                    Relancer une nouvelle analyse
                  </Button>
                </div>
              </div>
            ) : null}
            <Button type="submit" disabled={pending}>
              {pending ? "Envoi…" : "Vérifier"}
            </Button>
          </form>
        )}
      </Card>

      <section>
        <h2 className="text-sm font-medium text-slate-500 dark:text-slate-400">Les six verdicts possibles</h2>
        <ul className="mt-3 flex flex-wrap gap-2">
          {ordre.map((code) => (
            <li key={code}>
              <VerdictMark code={code} titre={verdicts[code].titre} />
            </li>
          ))}
        </ul>
      </section>
      <Mentions />
    </div>
  );
}
