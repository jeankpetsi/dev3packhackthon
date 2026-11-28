// React. Page de preuves (BF-014). Le verdict affiché est celui déjà produit, il n'est pas recalculé ici.
import { useEffect, useState } from "react";
import { Link, useParams } from "react-router-dom";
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

const mentions = {
  ia: "Résultat produit avec l'aide de l'IA, fondé sur les sources disponibles à cette date, non définitif.",
  blockchain: "L'ancrage blockchain garantit l'intégrité, pas la véracité.",
};

export function Analyse() {
  const { id } = useParams();
  const { session } = useAuth();
  const [preuve, setPreuve] = useState<Preuve | null>(null);
  const [suivi, setSuivi] = useState<{ etape: Etape; message: string } | null>(null);
  const [message, setMessage] = useState<string | null>(null);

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
        setMessage(null);
        return;
      }
      setPreuve(null);
      if (resultat.kind === "suivi") {
        setSuivi({ etape: resultat.etape, message: resultat.message });
        setMessage(null);
        minuteur = window.setTimeout(lire, 2000);
        return;
      }
      setSuivi(null);
      setMessage(
        resultat.kind === "introuvable"
          ? "Cette analyse est introuvable."
          : resultat.message,
      );
    }

    void lire();
    return () => {
      actif = false;
      window.clearTimeout(minuteur);
    };
  }, [id, session?.access_token]);

  if (!id) return <p>Analyse manquante.</p>;
  if (suivi) {
    return (
      <section>
        <h1>Analyse en cours</h1>
        <p>{suivi.message}</p>
        <p>
          Étape : <strong>{etapes[suivi.etape] ?? suivi.etape}</strong>
        </p>
      </section>
    );
  }
  if (!preuve) return <p>{message ?? "Chargement du résultat."}</p>;
  return <PagePreuves preuve={preuve} />;
}

function PagePreuves({ preuve }: { preuve: Preuve }) {
  const verdict = verdicts[preuve.verdict];
  const confiance = confianceLibelle[preuve.confiance.libelle];
  return (
    <article className="preuves">
      <p className="meta">
        Analyse du {formaterDate(preuve.termineeLe)} — statut {libelleStatut(preuve.statut)}
      </p>
      <h1>
        <span className={`pastille verdict-${preuve.verdict}`}>{preuve.verdict}</span> {verdict.titre}
      </h1>
      <p>{verdict.sens}</p>
      <p className="confiance">
        Confiance : <strong>{confiance}</strong>
        {preuve.confiance.libelle === "SANS_OBJET" || preuve.confiance.score === null
          ? null
          : ` (${preuve.confiance.score}/100)`}
        . Indicateur heuristique, pas une probabilité.
      </p>
      {preuve.manques.length > 0 && (
        <ul>
          {preuve.manques.map((manque) => (
            <li key={manque}>{manque}</li>
          ))}
        </ul>
      )}
      <p>{preuve.explication}</p>
      <p>{preuve.limites}</p>
      <aside className="mentions">
        <p>{mentions.ia}</p>
        <p>{mentions.blockchain}</p>
      </aside>
      <h2>Affirmations et sources</h2>
      {preuve.affirmations
        .slice()
        .sort((a, b) => a.rang - b.rang)
        .map((affirmation) => (
          <details key={affirmation.id} open={affirmation.centrale}>
            <summary>
              <span className={`pastille verdict-${affirmation.code}`}>{affirmation.code}</span>{" "}
              {verdicts[affirmation.code].titre} — {affirmation.texte}
            </summary>
            <p>{affirmation.explication}</p>
            <ul className="sources">
              {affirmation.sources.map((source) => (
                <li key={source.id}>
                  <p>
                    <strong>{relations[source.relation as Relation]}</strong> — {niveaux[source.niveau]} — {source.domaine}
                  </p>
                  <p>{source.titre}</p>
                  <blockquote>{source.extrait}</blockquote>
                  <p>Consultée le {formaterDate(source.consulteeLe)}.</p>
                  {source.disponible && source.url ? (
                    <a href={source.url} target="_blank" rel="noreferrer">
                      Ouvrir la source
                    </a>
                  ) : (
                    <p>Source devenue indisponible. L'extrait et la date de consultation sont conservés.</p>
                  )}
                </li>
              ))}
            </ul>
          </details>
        ))}
      <p>
        <Link to={`/analyses/${preuve.id}/integrite`}>Vérifier l'intégrité</Link>
      </p>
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
