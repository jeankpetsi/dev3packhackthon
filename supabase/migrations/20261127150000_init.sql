-- Schéma ProofNews pour Supabase. La clé service_role contourne RLS :
-- les écritures du worker passent par elle. Le client n'écrit pas ces tables.

create type public.user_role as enum ('USER', 'VERIFIER', 'ADMIN');
create type public.account_status as enum ('ACTIF', 'SUSPENDU');
create type public.content_type as enum ('LIEN', 'TEXTE', 'IMAGE', 'VIDEO');
create type public.analysis_status as enum (
  'EN_ATTENTE',
  'EN_COURS',
  'VERDICT_PRODUIT',
  'ANCRAGE_EN_ATTENTE',
  'ANCREE',
  'ECHEC'
);
create type public.analysis_step as enum (
  'RECEPTION',
  'EXTRACTION',
  'RECHERCHE',
  'CONFRONTATION',
  'VERDICT',
  'ANCRAGE',
  'TERMINE',
  'ECHEC'
);
create type public.reliability as enum ('N1', 'N2', 'N3', 'N4');
create type public.evidence_relation as enum (
  'SOUTIENT',
  'CONTREDIT',
  'NUANCE',
  'SANS_RAPPORT',
  'NON_EVALUEE'
);
create type public.verdict_code as enum ('V1', 'V2', 'V3', 'V4', 'V5', 'V6');
create type public.confidence_label as enum ('FAIBLE', 'MOYEN', 'ELEVE', 'SANS_OBJET');

create table public.profiles (
  id uuid primary key references auth.users (id) on delete cascade,
  role public.user_role not null default 'USER',
  statut public.account_status not null default 'ACTIF',
  quota_jour integer not null default 20,
  cree_le timestamptz not null default now()
);

create table public.consents (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references public.profiles (id) on delete cascade,
  version_notice text not null,
  accepte_le timestamptz not null default now()
);

create table public.trusted_domains (
  domaine text primary key,
  niveau public.reliability not null
);

create table public.submissions (
  id uuid primary key default gen_random_uuid(),
  user_id uuid references public.profiles (id) on delete set null,
  type public.content_type not null,
  url_normalisee text,
  texte text,
  storage_path text,
  contexte text,
  content_hash text not null,
  content_hash_brut text not null,
  sel bytea not null,
  recu_le timestamptz not null default now(),
  purge_le timestamptz
);

create table public.analyses (
  id uuid primary key default gen_random_uuid(),
  submission_id uuid not null references public.submissions (id) on delete cascade,
  user_id uuid references public.profiles (id) on delete set null,
  statut public.analysis_status not null default 'EN_ATTENTE',
  etape public.analysis_step not null default 'RECEPTION',
  langue text,
  modele text,
  version_invite text,
  score_confiance integer,
  libelle_confiance public.confidence_label,
  remplace_id uuid references public.analyses (id),
  cause_echec text,
  jetons_consommes integer not null default 0,
  appels_externes integer not null default 0,
  creee_le timestamptz not null default now(),
  terminee_le timestamptz
);

create table public.analysis_jobs (
  id uuid primary key default gen_random_uuid(),
  analysis_id uuid not null references public.analyses (id) on delete cascade,
  disponible_le timestamptz not null default now(),
  tentatives integer not null default 0,
  verrou_jusqu_a timestamptz
);

create table public.claims (
  id uuid primary key default gen_random_uuid(),
  analysis_id uuid not null references public.analyses (id) on delete cascade,
  texte text not null,
  verifiable boolean not null,
  rang integer not null,
  centrale boolean not null default false
);

create table public.sources (
  id uuid primary key default gen_random_uuid(),
  analysis_id uuid not null references public.analyses (id) on delete cascade,
  url text not null,
  domaine text not null,
  niveau public.reliability not null default 'N4',
  titre text,
  date_publication timestamptz,
  extrait_conserve text,
  empreinte_texte text,
  consultee_le timestamptz not null default now()
);

create table public.evidences (
  id uuid primary key default gen_random_uuid(),
  claim_id uuid not null references public.claims (id) on delete cascade,
  source_id uuid not null references public.sources (id) on delete cascade,
  relation public.evidence_relation not null,
  extrait text not null
);

create table public.verdicts (
  id uuid primary key default gen_random_uuid(),
  analysis_id uuid not null references public.analyses (id) on delete cascade,
  claim_id uuid references public.claims (id) on delete cascade,
  code public.verdict_code not null,
  explication text not null,
  limites text
);

create table public.fingerprints (
  id uuid primary key default gen_random_uuid(),
  analysis_id uuid not null unique references public.analyses (id) on delete cascade,
  algorithme text not null default 'keccak256',
  analysis_hash text not null,
  content_hash text not null,
  document jsonb not null,
  calculee_le timestamptz not null default now()
);

create table public.chain_txs (
  id uuid primary key default gen_random_uuid(),
  fingerprint_id uuid not null references public.fingerprints (id) on delete cascade,
  reseau text not null,
  chain_id integer not null,
  contrat text not null,
  tx_hash text,
  bloc bigint,
  horodate_bloc timestamptz,
  statut text not null
);

create table public.share_links (
  id uuid primary key default gen_random_uuid(),
  analysis_id uuid not null references public.analyses (id) on delete cascade,
  jeton_hache text not null unique,
  cree_le timestamptz not null default now(),
  revoque_le timestamptz
);

create table public.audit_events (
  id uuid primary key default gen_random_uuid(),
  acteur_id uuid references public.profiles (id) on delete set null,
  action text not null,
  cible text,
  horodate timestamptz not null default now()
);

create table public.quota_counters (
  user_id uuid not null references public.profiles (id) on delete cascade,
  jour date not null,
  nombre integer not null default 0,
  primary key (user_id, jour)
);

create index analyses_user_idx on public.analyses (user_id, creee_le desc);
create index submissions_hash_brut_idx on public.submissions (content_hash_brut, recu_le desc);
create index jobs_disponibles_idx on public.analysis_jobs (disponible_le) where verrou_jusqu_a is null;

alter table public.profiles enable row level security;
alter table public.consents enable row level security;
alter table public.trusted_domains enable row level security;
alter table public.submissions enable row level security;
alter table public.analyses enable row level security;
alter table public.analysis_jobs enable row level security;
alter table public.claims enable row level security;
alter table public.sources enable row level security;
alter table public.evidences enable row level security;
alter table public.verdicts enable row level security;
alter table public.fingerprints enable row level security;
alter table public.chain_txs enable row level security;
alter table public.share_links enable row level security;
alter table public.audit_events enable row level security;
alter table public.quota_counters enable row level security;

create policy profiles_select_own on public.profiles
  for select to authenticated
  using (id = auth.uid());

create policy consents_select_own on public.consents
  for select to authenticated
  using (user_id = auth.uid());

create policy submissions_select_own on public.submissions
  for select to authenticated
  using (user_id = auth.uid());

create policy analyses_select_own on public.analyses
  for select to authenticated
  using (user_id = auth.uid());

create policy claims_select_own on public.claims
  for select to authenticated
  using (
    exists (
      select 1 from public.analyses a
      where a.id = claims.analysis_id and a.user_id = auth.uid()
    )
  );

create policy sources_select_own on public.sources
  for select to authenticated
  using (
    exists (
      select 1 from public.analyses a
      where a.id = sources.analysis_id and a.user_id = auth.uid()
    )
  );

create policy evidences_select_own on public.evidences
  for select to authenticated
  using (
    exists (
      select 1
      from public.claims c
      join public.analyses a on a.id = c.analysis_id
      where c.id = evidences.claim_id and a.user_id = auth.uid()
    )
  );

create policy verdicts_select_own on public.verdicts
  for select to authenticated
  using (
    exists (
      select 1 from public.analyses a
      where a.id = verdicts.analysis_id and a.user_id = auth.uid()
    )
  );

create policy fingerprints_select_own on public.fingerprints
  for select to authenticated
  using (
    exists (
      select 1 from public.analyses a
      where a.id = fingerprints.analysis_id and a.user_id = auth.uid()
    )
  );

create policy chain_txs_select_own on public.chain_txs
  for select to authenticated
  using (
    exists (
      select 1
      from public.fingerprints f
      join public.analyses a on a.id = f.analysis_id
      where f.id = chain_txs.fingerprint_id and a.user_id = auth.uid()
    )
  );

create policy share_links_select_own on public.share_links
  for select to authenticated
  using (
    exists (
      select 1 from public.analyses a
      where a.id = share_links.analysis_id and a.user_id = auth.uid()
    )
  );

create or replace function public.handle_new_user()
returns trigger
language plpgsql
security definer
set search_path = public
as $$
begin
  insert into public.profiles (id) values (new.id);
  return new;
end;
$$;

create trigger on_auth_user_created
  after insert on auth.users
  for each row execute function public.handle_new_user();

insert into storage.buckets (id, name, public)
values ('submissions', 'submissions', false)
on conflict (id) do nothing;
