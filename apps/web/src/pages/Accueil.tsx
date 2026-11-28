import { useState, type FormEvent } from "react";
import { Clapperboard, FileText, ImageIcon, Link2 } from "lucide-react";
import { Button, Card, Field, Mentions, VerdictMark, champ } from "../components/ui";
import { verdicts, type CodeVerdict } from "../lib/preuves";

const modes = [
  { id: "texte", label: "Texte", icone: FileText },
  { id: "lien", label: "Lien", icone: Link2 },
  { id: "image", label: "Image", icone: ImageIcon },
  { id: "video", label: "Vidéo", icone: Clapperboard },
] as const;

type Mode = (typeof modes)[number]["id"];

const ordre: CodeVerdict[] = ["V1", "V2", "V3", "V4", "V5", "V6"];

export function Accueil() {
  const [mode, setMode] = useState<Mode>("texte");
  const [attente, setAttente] = useState(false);

  function soumettre(event: FormEvent) {
    event.preventDefault();
    setAttente(true);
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
        <h2 className="text-lg font-semibold">Soumettre un contenu</h2>
        <p className="mt-1 text-sm text-slate-600 dark:text-slate-300">
          Le texte et le lien sont le parcours principal. L'image reste un traitement limité. La vidéo est un
          complément.
        </p>
        <form className="mt-5 space-y-4" onSubmit={soumettre}>
          <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
            {modes.map((entree) => {
              const Icone = entree.icone;
              const actif = mode === entree.id;
              return (
                <button
                  key={entree.id}
                  type="button"
                  onClick={() => {
                    setMode(entree.id);
                    setAttente(false);
                  }}
                  className={`flex items-center justify-center gap-2 rounded-lg border px-3 py-2.5 text-sm transition-colors duration-200 ${
                    actif
                      ? "border-action bg-blue-50 text-action dark:bg-action/15"
                      : "border-slate-200 text-slate-600 hover:bg-slate-50 dark:border-white/10 dark:text-slate-300 dark:hover:bg-white/5"
                  }`}
                >
                  <Icone size={16} />
                  {entree.label}
                </button>
              );
            })}
          </div>
          {mode === "texte" ? (
            <Field id="texte" label="Texte à vérifier">
              <textarea id="texte" required rows={6} className={champ} placeholder="Collez le passage à examiner" />
            </Field>
          ) : null}
          {mode === "lien" ? (
            <Field id="lien" label="Adresse du contenu">
              <input id="lien" required type="url" className={champ} placeholder="https://" />
            </Field>
          ) : null}
          {mode === "image" ? (
            <Field id="image" label="Image">
              <input id="image" required type="file" accept="image/*" className={champ} />
            </Field>
          ) : null}
          {mode === "video" ? (
            <Field id="video" label="Vidéo">
              <input id="video" required type="file" accept="video/*" className={champ} />
            </Field>
          ) : null}
          <Button type="submit">Lancer la vérification</Button>
          {attente ? (
            <p className="text-sm text-slate-600 dark:text-slate-300">
              Le formulaire est prêt. L'envoi vers le service de soumission n'est pas encore relié : aucune analyse
              n'a été créée.
            </p>
          ) : null}
        </form>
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
import { FormEvent, useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { apiPost, ApiError, type SubmitResponse } from "../lib/api";
import { useAuth } from "../lib/auth";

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
    if (!session) {
      return;
    }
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

  if (loading) {
    return (
      <section>
        <h1>Vérifier un contenu</h1>
        <p>Chargement…</p>
      </section>
    );
  }

  if (!session) {
    return (
      <section>
        <h1>Vérifier un contenu</h1>
        <p>
          Connectez-vous pour soumettre un texte ou un lien.{" "}
          <Link to="/login">Connexion</Link>
        </p>
      </section>
    );
  }

  return (
    <section>
      <h1>Vérifier un contenu</h1>
      <form onSubmit={onSubmit}>
        <p>
          <label htmlFor="type">Type</label>
          <br />
          <select
            id="type"
            value={type}
            onChange={(event) =>
              setType(event.target.value === "LIEN" ? "LIEN" : "TEXTE")
            }
          >
            <option value="TEXTE">Texte / message</option>
            <option value="LIEN">Lien public</option>
          </select>
        </p>
        {type === "TEXTE" ? (
          <p>
            <label htmlFor="texte">Texte</label>
            <br />
            <textarea
              id="texte"
              name="texte"
              required
              rows={8}
              value={texte}
              onChange={(event) => setTexte(event.target.value)}
            />
          </p>
        ) : (
          <p>
            <label htmlFor="url">Lien</label>
            <br />
            <input
              id="url"
              name="url"
              type="url"
              required
              value={url}
              onChange={(event) => setUrl(event.target.value)}
            />
          </p>
        )}
        <p>
          <label htmlFor="contexte">Contexte (facultatif)</label>
          <br />
          <input
            id="contexte"
            name="contexte"
            value={contexte}
            onChange={(event) => setContexte(event.target.value)}
          />
        </p>
        <p>
          <label>
            <input
              type="checkbox"
              checked={consentement}
              onChange={(event) => setConsentement(event.target.checked)}
            />{" "}
            J’accepte que ce contenu soit analysé (notice mvp-0.1).
          </label>
        </p>
        {error ? <p role="alert">{error}</p> : null}
        {duplicate && duplicate.duplicate ? (
          <p>
            {duplicate.message}{" "}
            <Link to={`/analyses/${duplicate.analysisId}`}>
              Voir l’analyse existante
            </Link>
            <br />
            <button
              type="button"
              disabled={pending}
              onClick={() => void submit(true)}
            >
              Relancer une nouvelle analyse
            </button>
          </p>
        ) : null}
        <button type="submit" disabled={pending}>
          {pending ? "Envoi…" : "Vérifier"}
        </button>
      </form>
    </section>
  );
}
