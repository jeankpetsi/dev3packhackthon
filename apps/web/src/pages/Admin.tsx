import { Card, PageTitle } from "../components/ui";

const sections = [
  { titre: "Quotas", texte: "Plafond d'analyses par compte." },
  { titre: "Comptes", texte: "Consultation des comptes utilisateurs." },
  { titre: "Sources de confiance", texte: "Liste des domaines utilisés pour le classement N1 à N4." },
  { titre: "Journal d'audit", texte: "Trace des actions d'administration." },
];

export function Admin() {
  return (
    <div className="mx-auto max-w-3xl space-y-6">
      <PageTitle
        kicker="Administration"
        titre="Pilotage"
        texte="Quotas, comptes, sources de confiance et journal. Les chiffres ne s'affichent pas tant que ces données ne sont pas lues."
      />
      <div className="grid gap-3 sm:grid-cols-2">
        {sections.map((section) => (
          <Card key={section.titre} className="p-4">
            <h2 className="font-medium">{section.titre}</h2>
            <p className="mt-2 text-sm leading-relaxed text-slate-600 dark:text-slate-300">{section.texte}</p>
          </Card>
        ))}
      </div>
      <Card className="p-4">
        <h2 className="font-medium">Contestation</h2>
        <p className="mt-2 text-sm leading-relaxed text-slate-600 dark:text-slate-300">
          Un signalement ajoute une annotation et une nouvelle version. L'analyse d'origine reste inchangée.
        </p>
      </Card>
    </div>
  );
}
