-- M1 : compteur d'échecs de connexion (service_role uniquement).
-- M3 : prise de job avec verrou SQL (FOR UPDATE SKIP LOCKED).

create table public.auth_lockouts (
  email_norm text primary key,
  echecs integer not null default 0,
  verrou_jusqu_a timestamptz
);

alter table public.auth_lockouts enable row level security;

alter table public.analyses
  add column if not exists domaine_source text,
  add column if not exists niveau_domaine public.reliability,
  add column if not exists signaux_alerte text[] not null default '{}';

create or replace function public.claim_next_analysis_job(p_lease_seconds integer default 120)
returns jsonb
language plpgsql
security definer
set search_path = public
as $$
declare
  v_job_id uuid;
  v_analysis_id uuid;
  result jsonb;
begin
  select aj.id, aj.analysis_id
    into v_job_id, v_analysis_id
  from public.analysis_jobs aj
  inner join public.analyses a on a.id = aj.analysis_id
  where aj.disponible_le <= now()
    and (aj.verrou_jusqu_a is null or aj.verrou_jusqu_a < now())
    and a.statut in ('EN_ATTENTE', 'EN_COURS')
    and a.etape = 'RECEPTION'
  order by aj.disponible_le
  for update of aj skip locked
  limit 1;

  if v_job_id is null then
    return null;
  end if;

  update public.analysis_jobs
  set
    verrou_jusqu_a = now() + make_interval(secs => p_lease_seconds),
    tentatives = tentatives + 1
  where id = v_job_id;

  update public.analyses
  set statut = 'EN_COURS'
  where id = v_analysis_id
    and statut = 'EN_ATTENTE';

  select jsonb_build_object(
    'job_id', aj.id,
    'analysis_id', a.id,
    'submission_id', s.id,
    'type', s.type,
    'url_normalisee', s.url_normalisee,
    'texte', s.texte,
    'contexte', s.contexte
  )
  into result
  from public.analysis_jobs aj
  join public.analyses a on a.id = aj.analysis_id
  join public.submissions s on s.id = a.submission_id
  where aj.id = v_job_id;

  return result;
end;
$$;

revoke all on function public.claim_next_analysis_job(integer) from public, anon, authenticated;
grant execute on function public.claim_next_analysis_job(integer) to service_role;
