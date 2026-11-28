import { useEffect, useState } from "react";
import { useParams } from "react-router-dom";
import { Mentions, PageTitle, VerdictMark } from "../components/ui";
import { confianceLibelle, verdicts, type CodeVerdict, type LibelleConfiance } from "../lib/preuves";

type PartageResultat = {
  statut: string;
  terminee_le: string | null;
  score_confiance: number | null;
  libelle_confiance: LibelleConfiance | null;
  verdict: { code: CodeVerdict; explication: string; limites: string | null };
};

export function Partage() {
  const { token } = useParams();
  const [resultat, setResultat] = useState<PartageResultat | null>(null);
  const [message, setMessage] = useState("Chargement du lien…");

  useEffect(() => {
    if (!token) return;
    let actif = true;
    fetch(`/api/p/${token}`)
      .then(async (reponse) => {
        const corps = (await reponse.json()) as PartageResultat & { message?: string };
        if (!actif) return;
        if (!reponse.ok) {
          setMessage(corps.message ?? "Lien introuvable.");
          return;
        }
        setResultat(corps);
      })
      .catch(() => {
        if (actif) setMessage("Impossible de joindre l’API.");
      });
    return () => {
      actif = false;
    };
  }, [token]);

  if (!resultat) {
    return (
      <div className="mx-auto max-w-3xl">
        <PageTitle kicker="Lecture seule" titre="Résultat partagé" texte={message} />
      </div>
    );
  }

  const code = resultat.verdict.code;
  const confiance = resultat.libelle_confiance ? confianceLibelle[resultat.libelle_confiance] : null;
  return (
    <div className="mx-auto max-w-3xl space-y-4">
      <PageTitle
        kicker="Lecture seule"
        titre="Résultat partagé"
        texte="Ce lien montre le verdict, sans ouvrir le compte de l'auteur."
      />
      <VerdictMark code={code} titre={verdicts[code].titre} />
      <p className="text-sm">{verdicts[code].sens}</p>
      <p className="text-sm">{resultat.verdict.explication}</p>
      {resultat.verdict.limites ? <p className="text-sm text-slate-600">{resultat.verdict.limites}</p> : null}
      {confiance ? (
        <p className="text-sm">
          Confiance : {confiance}
          {resultat.score_confiance == null ? "" : ` (${resultat.score_confiance}/100)`}. Indicateur heuristique, pas une
          probabilité.
        </p>
      ) : null}
      <Mentions />
    </div>
  );
}
