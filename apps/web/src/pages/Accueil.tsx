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
