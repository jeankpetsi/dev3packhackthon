import { useState, type FormEvent } from "react";
import { Link } from "react-router-dom";
import { Button, Card, Field, PageTitle, champ } from "../components/ui";

export function Inscription() {
  const [message, setMessage] = useState<string | null>(null);

  function soumettre(event: FormEvent) {
    event.preventDefault();
    setMessage("La création de compte n'est pas encore reliée. Aucun compte n'a été créé.");
  }

  return (
    <div className="mx-auto max-w-md">
      <PageTitle
        kicker="Compte"
        titre="Inscription"
        texte="Le compte sert à retrouver ses analyses et à porter les consentements."
      />
      <Card className="p-5">
        <form className="space-y-4" onSubmit={soumettre}>
          <Field id="email" label="Adresse e-mail">
            <input id="email" type="email" required autoComplete="email" className={champ} />
          </Field>
          <Field id="mot-de-passe" label="Mot de passe">
            <input id="mot-de-passe" type="password" required autoComplete="new-password" minLength={8} className={champ} />
          </Field>
          <label className="flex items-start gap-2 text-sm leading-relaxed">
            <input type="checkbox" required className="mt-1" />
            <span>J'accepte que le contenu soumis soit traité pour produire un verdict assisté.</span>
          </label>
          <Button type="submit">Créer le compte</Button>
          {message ? <p className="text-sm text-slate-600 dark:text-slate-300">{message}</p> : null}
        </form>
      </Card>
      <p className="mt-4 text-sm">
        <Link to="/login" className="font-medium text-action">
          Déjà un compte
        </Link>
      </p>
    </div>
  );
}
