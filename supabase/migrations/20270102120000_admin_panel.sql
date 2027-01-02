-- Recorded checks and page visits, and what the admin panel reads from them.
-- Design: docs/design-admin-panel.md. Tests: supabase/tests/.
--
-- Who may do what:
--   backend (service_role)  writes checks, check_requests and visits
--   signed-in user          reads how many checks are linked to them, deletes those links
--   admin with two-step verification (aal2)  reads everything through the admin_* functions
--   everybody else          nothing

-- --- Tables --------------------------------------------------------------------

-- Who is an admin. Only the SQL editor (or the service key) can change it.
create table public.admins (
  user_id uuid primary key references auth.users (id) on delete cascade,
  added_at timestamptz not null default now()
);

-- One row per run. `outcome` is null while it runs.
create table public.checks (
  id uuid primary key,
  network text not null check (network in ('testnet', 'mainnet')),
  vault text not null check (vault ~ '^C[A-Z2-7]{55}$'),
  requested_at timestamptz not null default now(),
  started_at timestamptz,
  finished_at timestamptz,
  duration_ms integer check (duration_ms >= 0),
  tool_version text,
  tool_commit text,
  outcome text check (outcome in ('completed', 'not_supported', 'failed', 'timeout')),
  error_kind text,
  statuses jsonb,
  report jsonb
);
create index checks_requested_at on public.checks (requested_at desc);

-- One row per request for a run: the first one starts it, the others join it.
-- A request the server turned away has no run.
create table public.check_requests (
  id uuid primary key default gen_random_uuid(),
  check_id uuid references public.checks (id) on delete cascade,
  requested_at timestamptz not null default now(),
  network text not null check (network in ('testnet', 'mainnet')),
  joined boolean not null default false,
  refused text check (refused in ('queue_full', 'already_running', 'mainnet_unavailable')),
  user_id uuid references auth.users (id) on delete cascade,
  session_id uuid,
  check ((check_id is null) = (refused is not null))
);
create index check_requests_check_id on public.check_requests (check_id);
create index check_requests_user_id on public.check_requests (user_id) where user_id is not null;
create index check_requests_requested_at on public.check_requests (requested_at desc);

-- One row per page view. No address, no user agent, no query string, no user.
create table public.visits (
  id uuid primary key,
  session_id uuid not null,
  started_at timestamptz not null default now(),
  path text not null check (length(path) <= 100 and path !~ '[?#]'),
  active_ms integer not null default 0 check (active_ms between 0 and 86400000),
  device text not null check (device in ('phone', 'tablet', 'desktop')),
  country text check (country ~ '^[A-Z]{2}$'),
  referrer text check (length(referrer) <= 253 and referrer !~ '[/?#]')
);
create index visits_started_at on public.visits (started_at desc);

-- Totals per day, written just before the rows of that day are deleted. They
-- name nobody and are kept.
create table public.daily_totals (
  day date primary key,
  checks integer not null,
  mainnet_checks integer not null,
  problems integer not null,
  sessions integer not null,
  page_views integer not null
);

-- What an admin opened or exported.
create table public.admin_log (
  id bigint generated always as identity primary key,
  at timestamptz not null default now(),
  admin_id uuid not null,
  action text not null check (action in ('open_report', 'export_checks')),
  check_id uuid
);

-- --- Who is asking --------------------------------------------------------------

-- 'none', 'needs_aal2' (an admin who has not passed the second step in this
-- session) or 'ok'. Tells the caller about their own account only.
create function public.admin_state() returns text
language sql stable security definer set search_path = '' as $$
  select case
    when not exists (select 1 from public.admins where user_id = (select auth.uid())) then 'none'
    when coalesce((select auth.jwt()) ->> 'aal', '') <> 'aal2' then 'needs_aal2'
    else 'ok'
  end
$$;

create function public.is_admin() returns boolean
language sql stable security definer set search_path = '' as $$
  select public.admin_state() = 'ok'
$$;

create function public.require_admin() returns void
language plpgsql stable set search_path = '' as $$
begin
  if not public.is_admin() then
    raise exception 'not allowed' using errcode = '42501';
  end if;
end
$$;

-- --- Row Level Security ---------------------------------------------------------

alter table public.admins enable row level security;
alter table public.checks enable row level security;
alter table public.check_requests enable row level security;
alter table public.visits enable row level security;
alter table public.daily_totals enable row level security;
alter table public.admin_log enable row level security;

-- Supabase grants new tables to these roles by default.
revoke all on public.admins, public.checks, public.check_requests, public.visits, public.daily_totals, public.admin_log
  from public, anon, authenticated;

-- `report` is left out: it is only given out by admin_open_report, which logs it.
grant select (id, network, vault, requested_at, started_at, finished_at, duration_ms, tool_version, tool_commit, outcome, error_kind, statuses)
  on public.checks to authenticated;
grant select on public.check_requests, public.visits, public.admin_log to authenticated;

create policy "admins read checks" on public.checks for select to authenticated using ((select public.is_admin()));
create policy "admins read requests" on public.check_requests for select to authenticated using ((select public.is_admin()));
create policy "users read their own requests" on public.check_requests for select to authenticated using (user_id = (select auth.uid()));
create policy "admins read visits" on public.visits for select to authenticated using ((select public.is_admin()));
create policy "admins read the log" on public.admin_log for select to authenticated using ((select public.is_admin()));

-- The backend. It never reads reports back and never touches admins or the log.
-- Updating a page view in place needs the right to read `visits`.
revoke all on public.admins, public.checks, public.check_requests, public.visits, public.daily_totals, public.admin_log from service_role;
grant insert, update on public.checks, public.visits to service_role;
grant select (id) on public.checks to service_role;
grant select on public.visits to service_role;
grant insert on public.check_requests to service_role;

-- --- A user's own history --------------------------------------------------------

-- A run nobody is linked to any more is deleted with its report. Runs as its
-- owner, because the person who deletes may not delete from `checks`.
create function public.delete_check_without_requests() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  delete from public.checks c
  where c.id = old.check_id
    and not exists (select 1 from public.check_requests r where r.check_id = c.id);
  return null;
end
$$;
create trigger delete_check_without_requests after delete on public.check_requests
  for each row when (old.check_id is not null) execute function public.delete_check_without_requests();

create function public.my_history() returns jsonb
language sql stable set search_path = '' as $$
  select jsonb_build_object('checks', count(*), 'oldest', min(requested_at))
  from public.check_requests where user_id = (select auth.uid())
$$;

create function public.delete_my_history() returns integer
language plpgsql security definer set search_path = '' as $$
declare
  deleted integer;
begin
  if (select auth.uid()) is null then
    raise exception 'not allowed' using errcode = '42501';
  end if;
  -- The page views of the same browser tabs: the tab id is what links them.
  delete from public.visits where session_id in (
    select session_id from public.check_requests where user_id = (select auth.uid()) and session_id is not null);
  delete from public.check_requests where user_id = (select auth.uid());
  get diagnostics deleted = row_count;
  return deleted;
end
$$;

-- --- Admin panel ----------------------------------------------------------------
-- These run with the caller's rights, so the policies above apply to them too.
-- `require_admin` only turns an empty answer into a clear refusal. Days are UTC.

create function public.period_start(days integer) returns timestamptz
language sql stable set search_path = '' as $$
  select (date_trunc('day', now() at time zone 'utc') - make_interval(days => least(greatest(days, 1), 366) - 1)) at time zone 'utc'
$$;

create function public.admin_overview(days integer) returns jsonb
language plpgsql stable set search_path = '' as $$
declare
  since timestamptz := public.period_start(days);
  answer jsonb;
begin
  perform public.require_admin();
  with
    c as (select id, network, requested_at, statuses from public.checks where requested_at >= since),
    r as (select * from public.check_requests where requested_at >= since),
    v as (select * from public.visits where started_at >= since),
    s as (select session_id, sum(active_ms) as active from v group by session_id),
    d as (select generate_series(since, now(), interval '1 day') as day)
  select jsonb_build_object(
    'checks', (select count(*) from c),
    'joined', (select count(*) from r where joined),
    'testnet', (select count(*) from c where network = 'testnet'),
    'mainnet', (select count(*) from c where network = 'mainnet'),
    'sessions', (select count(*) from s),
    'active_users', (select count(distinct user_id) from r),
    'median_active_ms', (select round(percentile_cont(0.5) within group (order by active)) from s),
    'sessions_with_check', (select count(*) from s where exists (select 1 from r where r.session_id = s.session_id and r.check_id is not null)),
    'oldest', least((select min(requested_at) from public.checks), (select min(started_at) from public.visits)),
    'daily', (
      select jsonb_agg(jsonb_build_object(
        'day', to_char(d.day at time zone 'utc', 'YYYY-MM-DD'),
        'checks', (select count(*) from c where c.requested_at >= d.day and c.requested_at < d.day + interval '1 day'),
        'sessions', (select count(distinct v.session_id) from v where v.started_at >= d.day and v.started_at < d.day + interval '1 day')
      ) order by d.day) from d),
    'failing', coalesce((
      select jsonb_agg(jsonb_build_object('check', f.name, 'count', f.n) order by f.n desc, f.name) from (
        select e.key as name, count(*) as n from c, jsonb_each_text(c.statuses) e
        where e.value = 'FAIL' group by e.key) f), '[]'::jsonb)
  ) into answer;
  return answer;
end
$$;

-- `outcome_filter`: an outcome, 'running' or null. `vault_filter` matches the
-- start of the address.
create function public.admin_checks(
  days integer, network_filter text default null, outcome_filter text default null, vault_filter text default null,
  page integer default 1, page_size integer default 25
) returns jsonb
language plpgsql stable set search_path = '' as $$
declare
  since timestamptz := public.period_start(days);
  size integer := least(greatest(page_size, 1), 1000);
  answer jsonb;
begin
  perform public.require_admin();
  with
    m as (
      select * from (
        select id, network, vault, requested_at, duration_ms, tool_version, tool_commit, outcome, error_kind, statuses from public.checks
      ) c
      where requested_at >= since
        and (network_filter is null or network = network_filter)
        and (outcome_filter is null or coalesce(outcome, 'running') = outcome_filter)
        and (vault_filter is null or starts_with(vault, upper(vault_filter)))),
    p as (select * from m order by requested_at desc, id limit size offset (greatest(page, 1) - 1) * size)
  select jsonb_build_object(
    'total', (select count(*) from m),
    'rows', coalesce((
      select jsonb_agg(to_jsonb(p) || jsonb_build_object(
        'requests', (select count(*) from public.check_requests r where r.check_id = p.id),
        'signed_in', exists (select 1 from public.check_requests r where r.check_id = p.id and r.user_id is not null)
      ) order by p.requested_at desc, p.id) from p), '[]'::jsonb)
  ) into answer;
  return answer;
end
$$;

-- Runs that gave no answer about the vault, runs that never reported back, and
-- requests the server turned away.
create function public.admin_problems(days integer, page integer default 1, page_size integer default 25) returns jsonb
language plpgsql stable set search_path = '' as $$
declare
  since timestamptz := public.period_start(days);
  size integer := least(greatest(page_size, 1), 100);
  answer jsonb;
begin
  perform public.require_admin();
  with
    m as (
      select id, requested_at as at, network, vault, coalesce(outcome, 'lost') as kind, error_kind as cause, id as check_id
      from public.checks
      where requested_at >= since
        and (outcome in ('failed', 'timeout') or (outcome is null and requested_at < now() - interval '1 hour'))
      union all
      select id, requested_at, network, null, 'refused', refused, null
      from public.check_requests where requested_at >= since and refused is not null),
    p as (select * from m order by at desc, id limit size offset (greatest(page, 1) - 1) * size)
  select jsonb_build_object(
    'total', (select count(*) from m),
    'counts', coalesce((select jsonb_object_agg(k.kind, k.n) from (select kind, count(*) as n from m group by kind) k), '{}'::jsonb),
    'rows', coalesce((select jsonb_agg(to_jsonb(p) order by p.at desc, p.id) from p), '[]'::jsonb)
  ) into answer;
  return answer;
end
$$;

-- Runs as its owner: it reads auth.users, which no API role may. No name or
-- email address is given out.
create function public.admin_users(page integer default 1, page_size integer default 25) returns jsonb
language plpgsql stable security definer set search_path = '' as $$
declare
  size integer := least(greatest(page_size, 1), 100);
  answer jsonb;
begin
  perform public.require_admin();
  with
    u as (
      select a.id, a.created_at,
        greatest(a.last_sign_in_at, (select max(r.requested_at) from public.check_requests r where r.user_id = a.id)) as last_active,
        (select count(*) from public.check_requests r where r.user_id = a.id and r.check_id is not null) as checks
      from auth.users a),
    p as (select * from u order by last_active desc nulls last, id limit size offset (greatest(page, 1) - 1) * size)
  select jsonb_build_object(
    'total', (select count(*) from u),
    'rows', coalesce((select jsonb_agg(to_jsonb(p) order by p.last_active desc nulls last, p.id) from p), '[]'::jsonb)
  ) into answer;
  return answer;
end
$$;

-- The only way to a stored report. Runs as its owner, to read the report and to
-- write the log; both or neither.
create function public.admin_open_report(wanted uuid) returns jsonb
language plpgsql security definer set search_path = '' as $$
declare
  answer jsonb;
begin
  perform public.require_admin();
  select to_jsonb(c) || jsonb_build_object('requests', (select count(*) from public.check_requests r where r.check_id = c.id))
    into answer from public.checks c where c.id = wanted;
  if answer is not null then
    insert into public.admin_log (admin_id, action, check_id) values ((select auth.uid()), 'open_report', wanted);
  end if;
  return answer;
end
$$;

create function public.admin_log_export() returns void
language plpgsql security definer set search_path = '' as $$
begin
  perform public.require_admin();
  insert into public.admin_log (admin_id, action) values ((select auth.uid()), 'export_checks');
end
$$;

-- --- Twelve months --------------------------------------------------------------

-- Deletes whole days that are older than 12 months, after adding up what they
-- held. Returns the number of days it closed. Safe to repeat.
create function public.purge_expired() returns integer
language plpgsql security definer set search_path = '' as $$
declare
  cutoff timestamptz := date_trunc('day', (now() at time zone 'utc') - interval '12 months') at time zone 'utc';
  closed integer;
begin
  insert into public.daily_totals (day, checks, mainnet_checks, problems, sessions, page_views)
  select day, sum(checks), sum(mainnet), sum(problems), sum(sessions), sum(views) from (
    select (requested_at at time zone 'utc')::date as day, count(*) as checks, count(*) filter (where network = 'mainnet') as mainnet,
      count(*) filter (where outcome is null or outcome in ('failed', 'timeout')) as problems, 0 as sessions, 0 as views
    from public.checks where requested_at < cutoff group by 1
    union all
    select (started_at at time zone 'utc')::date, 0, 0, 0, count(distinct session_id), count(*)
    from public.visits where started_at < cutoff group by 1
  ) t group by day
  on conflict (day) do nothing;
  get diagnostics closed = row_count;

  delete from public.checks where requested_at < cutoff;
  delete from public.check_requests where requested_at < cutoff;
  delete from public.visits where started_at < cutoff;
  delete from public.admin_log where at < cutoff;
  return closed;
end
$$;

-- --- Who may call what -----------------------------------------------------------

revoke execute on function
  public.admin_state(), public.is_admin(), public.require_admin(), public.delete_check_without_requests(), public.my_history(),
  public.delete_my_history(), public.period_start(integer), public.admin_overview(integer),
  public.admin_checks(integer, text, text, text, integer, integer), public.admin_problems(integer, integer, integer),
  public.admin_users(integer, integer), public.admin_open_report(uuid), public.admin_log_export(), public.purge_expired()
  from public, anon, authenticated, service_role;
grant execute on function
  public.admin_state(), public.is_admin(), public.require_admin(), public.my_history(), public.delete_my_history(),
  public.period_start(integer), public.admin_overview(integer),
  public.admin_checks(integer, text, text, text, integer, integer), public.admin_problems(integer, integer, integer),
  public.admin_users(integer, integer), public.admin_open_report(uuid), public.admin_log_export()
  to authenticated;

-- Every night at 03:17 UTC, inside the database, so it also runs while recording
-- is off or the backend is down.
do $$
begin
  if exists (select 1 from pg_available_extensions where name = 'pg_cron') then
    create extension if not exists pg_cron;
    perform cron.schedule('aegis-purge-expired', '17 3 * * *', 'select public.purge_expired()');
  else
    raise warning 'pg_cron is not available: run public.purge_expired() every day some other way';
  end if;
end
$$;
