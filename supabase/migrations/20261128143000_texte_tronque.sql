-- M2 / M3 : mémoriser qu'un texte a été coupé au seuil de 10 000 caractères (RG-004).

alter table public.analyses
  add column if not exists texte_tronque boolean not null default false;
