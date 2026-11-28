import { useEffect, useState } from "react";
import { Link, useParams } from "react-router-dom";
import { apiGet, ApiError, type StatusResponse } from "../lib/api";
import { useAuth } from "../lib/auth";

const STEP_LABELS: Record<string, string> = {
  RECEPTION: "Réception",
  EXTRACTION: "Extraction des affirmations",
  RECHERCHE: "Recherche de sources",
  CONFRONTATION: "Confrontation",
  VERDICT: "Verdict",
  ANCRAGE: "Ancrage blockchain",
  TERMINE: "Terminé",
  ECHEC: "Échec",
};

const TERMINAL = new Set(["ANCREE", "ECHEC"]);

export function Analyse() {
  const { id } = useParams();
  const { session, loading } = useAuth();
  const [status, setStatus] = useState<StatusResponse | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!id || !session) {
      return;
    }

    let cancelled = false;
    let timer: number | undefined;

    async function tick() {
      try {
        const data = await apiGet<StatusResponse>(
          `/api/analyses/${id}/status`,
          session!.access_token,
        );
        if (cancelled) {
          return;
        }
        setStatus(data);
        setError(null);
        if (!TERMINAL.has(data.statut)) {
          timer = window.setTimeout(() => {
            void tick();
          }, 2000);
        }
      } catch (err) {
        if (cancelled) {
          return;
        }
        if (err instanceof ApiError) {
          setError(err.message);
          return;
        }
        setError("Impossible de joindre l’API.");
      }
    }

    void tick();
    return () => {
      cancelled = true;
      if (timer !== undefined) {
        window.clearTimeout(timer);
      }
    };
  }, [id, session]);

  if (loading) {
    return (
      <section>
        <h1>Analyse</h1>
        <p>Chargement…</p>
      </section>
    );
  }

  if (!session) {
    return (
      <section>
        <h1>Analyse</h1>
        <p>
          <Link to="/login">Connectez-vous</Link> pour suivre cette analyse.
        </p>
      </section>
    );
  }

  return (
    <section>
      <h1>Analyse</h1>
      <p>Identifiant : {id}</p>
      {status ? (
        <>
          <p>
            Statut : {status.statut}
            <br />
            Étape : {STEP_LABELS[status.etape] ?? status.etape}
          </p>
          {status.langue ? <p>Langue détectée : {status.langue}</p> : null}
          {status.domaineSource ? (
            <p>
              Domaine : {status.domaineSource} (
              {status.niveauDomaine ?? "N4"})
            </p>
          ) : null}
          {status.signauxAlerte.length > 0 ? (
            <p>Signaux d’alerte (indicatifs) : {status.signauxAlerte.join(", ")}</p>
          ) : null}
          {status.cause ? <p role="alert">Cause : {status.cause}</p> : null}
          {!TERMINAL.has(status.statut) ? (
            <p>Traitement en cours. Cette page se met à jour toutes les 2 secondes.</p>
          ) : null}
          {status.etape === "EXTRACTION" && status.statut === "EN_COURS" ? (
            <p>
              Normalisation terminée. L’extraction des affirmations (module
              suivant) n’est pas encore branchée.
            </p>
          ) : null}
        </>
      ) : null}
      {error ? <p role="alert">{error}</p> : null}
      <p>
        <Link to="/">Nouvelle soumission</Link>
      </p>
    </section>
  );
}
