import { Link } from "react-router-dom";
import { PageTitle } from "../components/ui";

export function Historique() {
  return (
    <div className="mx-auto max-w-3xl">
      <PageTitle
        kicker="Compte"
        titre="Historique"
        texte="Les analyses de ce compte, avec filtre et suppression, s'afficheront ici."
      />
      <div className="rounded-xl border border-dashed border-slate-300 px-6 py-12 text-center dark:border-white/15">
        <p className="font-medium">Aucune analyse à afficher</p>
        <p className="mx-auto mt-2 max-w-md text-sm text-slate-600 dark:text-slate-300">
          La liste est vide tant que les analyses du compte ne sont pas lues depuis la base.
        </p>
        <Link to="/" className="mt-4 inline-block text-sm font-medium text-action">
          Vérifier un contenu
        </Link>
      </div>
    </div>
  );
}
