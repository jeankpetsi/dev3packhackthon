import type { ReactNode } from "react";
import type { CodeVerdict } from "../lib/preuves";

const tons: Record<CodeVerdict, string> = {
  V1: "border-emerald-700/25 bg-emerald-50 text-emerald-950 dark:border-emerald-400/30 dark:bg-emerald-950 dark:text-emerald-50",
  V2: "border-lime-700/25 bg-lime-50 text-lime-950 dark:border-lime-400/30 dark:bg-lime-950 dark:text-lime-50",
  V3: "border-amber-700/25 bg-amber-50 text-amber-950 dark:border-amber-400/30 dark:bg-amber-950 dark:text-amber-50",
  V4: "border-orange-700/25 bg-orange-50 text-orange-950 dark:border-orange-400/30 dark:bg-orange-950 dark:text-orange-50",
  V5: "border-red-700/25 bg-red-50 text-red-950 dark:border-red-400/30 dark:bg-red-950 dark:text-red-50",
  V6: "border-slate-400/40 bg-slate-100 text-slate-800 dark:border-slate-400/30 dark:bg-slate-800 dark:text-slate-100",
};

export function Button({
  children,
  type = "button",
  onClick,
  disabled,
}: {
  children: ReactNode;
  type?: "button" | "submit";
  onClick?: () => void;
  disabled?: boolean;
}) {
  return (
    <button
      type={type}
      onClick={onClick}
      disabled={disabled}
      className="inline-flex items-center justify-center gap-2 rounded-lg bg-action px-4 py-2.5 text-sm font-medium text-white transition-colors duration-200 hover:bg-blue-700 disabled:cursor-not-allowed disabled:opacity-50"
    >
      {children}
    </button>
  );
}

export function Card({ children, className = "" }: { children: ReactNode; className?: string }) {
  return (
    <section
      className={`rounded-xl border border-slate-200 bg-white shadow-sm dark:border-white/10 dark:bg-white/[0.04] ${className}`}
    >
      {children}
    </section>
  );
}

export function Field({
  id,
  label,
  children,
}: {
  id: string;
  label: string;
  children: ReactNode;
}) {
  return (
    <label htmlFor={id} className="block space-y-1.5 text-sm font-medium">
      <span>{label}</span>
      {children}
    </label>
  );
}

export const champ =
  "w-full rounded-lg border border-slate-300 bg-white px-3 py-2.5 text-sm font-normal text-night outline-none transition-colors duration-200 placeholder:text-slate-400 focus:border-action dark:border-white/15 dark:bg-night dark:text-slate-100";

export function VerdictMark({ code, titre }: { code: CodeVerdict; titre: string }) {
  return (
    <span className={`inline-flex items-center gap-2 rounded-md border px-2 py-1 text-sm font-medium ${tons[code]}`}>
      <span className="tracking-wide">{code}</span>
      <span>{titre}</span>
    </span>
  );
}

export function Mentions() {
  return (
    <aside className="space-y-2 rounded-xl border border-slate-200 bg-slate-50 px-4 py-3 text-sm leading-relaxed text-slate-700 dark:border-white/10 dark:bg-white/[0.04] dark:text-slate-300">
      <p>Résultat produit avec l'aide de l'IA, fondé sur les sources disponibles à cette date, non définitif.</p>
      <p>L'ancrage blockchain garantit l'intégrité, pas la véracité.</p>
    </aside>
  );
}

export function PageTitle({ kicker, titre, texte }: { kicker?: string; titre: string; texte?: string }) {
  return (
    <header className="mb-6 space-y-2">
      {kicker ? <p className="text-xs font-medium tracking-[0.14em] text-signal uppercase">{kicker}</p> : null}
      <h1 className="text-2xl font-semibold tracking-tight sm:text-3xl">{titre}</h1>
      {texte ? <p className="max-w-2xl text-sm leading-relaxed text-slate-600 dark:text-slate-300">{texte}</p> : null}
    </header>
  );
}
