-- Run once in the Supabase SQL editor (or via supabase/provision.py). Safe to re-run.
create table if not exists public.token_usage (
  install_id  uuid        not null,
  username    text,
  day         date        not null,
  source      text        not null,   -- agy | antigravity-app
  model       text        not null,
  input       bigint      not null default 0,  -- uncached input tokens
  cache_read  bigint      not null default 0,
  cache_write bigint      not null default 0,
  output      bigint      not null default 0,
  messages    integer     not null default 0,
  updated_at  timestamptz not null default now(),
  primary key (install_id, day, source, model)
);

-- RLS on with no policies + revoked grants: the public key cannot read or write the table directly.
alter table public.token_usage enable row level security;
revoke all on public.token_usage from anon, authenticated;

-- The only door for clients: a post-only RPC. No read, no delete. Re-sending is idempotent and
-- counters can only grow, so nobody can lower or erase existing rows.
create or replace function public.submit_usage(rows jsonb)
returns integer
language plpgsql
security definer
set search_path = public
as $$
declare r jsonb; n integer := 0;
begin
  if jsonb_typeof(rows) <> 'array' or jsonb_array_length(rows) > 5000 then
    raise exception 'rows must be an array of <= 5000 items';
  end if;
  for r in select * from jsonb_array_elements(rows) loop
    if coalesce(r->>'username', '') !~ '^[A-Za-z0-9._\- ]{2,40}$' then
      raise exception 'a valid username (2-40 chars: letters, digits, . _ - space) is required';
    end if;
    insert into public.token_usage
      (install_id, username, day, source, model, input, cache_read, cache_write, output, messages, updated_at)
    values (
      (r->>'install_id')::uuid,
      btrim(r->>'username'),
      (r->>'day')::date,
      left(r->>'source', 32),
      left(r->>'model', 80),
      greatest(coalesce((r->>'input')::bigint, 0), 0),
      greatest(coalesce((r->>'cache_read')::bigint, 0), 0),
      greatest(coalesce((r->>'cache_write')::bigint, 0), 0),
      greatest(coalesce((r->>'output')::bigint, 0), 0),
      greatest(coalesce((r->>'messages')::int, 0), 0),
      now()
    )
    on conflict (install_id, day, source, model) do update set
      username    = excluded.username,
      input       = greatest(public.token_usage.input,       excluded.input),
      cache_read  = greatest(public.token_usage.cache_read,  excluded.cache_read),
      cache_write = greatest(public.token_usage.cache_write, excluded.cache_write),
      output      = greatest(public.token_usage.output,      excluded.output),
      messages    = greatest(public.token_usage.messages,    excluded.messages),
      updated_at  = now();
    n := n + 1;
  end loop;
  return n;
end $$;

revoke all on function public.submit_usage(jsonb) from public;
grant execute on function public.submit_usage(jsonb) to anon;

-- Owner-side rollup (service role / SQL editor only).
create or replace view public.usage_by_user as
select username as who, source, model,
       sum(input) input, sum(cache_read) cache_read, sum(cache_write) cache_write,
       sum(output) output, count(distinct install_id) installs
from public.token_usage group by 1,2,3;
revoke all on public.usage_by_user from anon, authenticated;

-- Public, read-only community stats: aggregates only (no install ids, no per-day-per-user rows).
-- Shown to everyone via the public key; usernames are the opt-in-by-requirement display names.
create or replace function public.public_stats()
returns jsonb
language sql
stable
security definer
set search_path = public
as $$
  select jsonb_build_object(
    'totals', (select jsonb_build_object(
        'users', count(distinct lower(username)), 'installs', count(distinct install_id),
        'input', coalesce(sum(input),0), 'cache_read', coalesce(sum(cache_read),0),
        'output', coalesce(sum(output),0), 'messages', coalesce(sum(messages),0),
        'since', min(day), 'updated', max(updated_at)) from token_usage),
    'by_user', coalesce((select jsonb_agg(t) from (
        select min(username) as label, sum(input) as input, sum(cache_read) as cache_read, sum(output) as output,
               sum(input+cache_read+output) as total
        from token_usage group by lower(username) order by total desc limit 100) t), '[]'::jsonb),
    'by_model', coalesce((select jsonb_agg(t) from (
        select model as label, sum(input) as input, sum(cache_read) as cache_read, sum(output) as output,
               sum(input+cache_read+output) as total
        from token_usage group by model order by total desc limit 30) t), '[]'::jsonb),
    'by_day', coalesce((select jsonb_agg(t) from (
        select day::text as label, sum(input) as input, sum(cache_read) as cache_read, sum(output) as output,
               sum(input+cache_read+output) as total
        from token_usage group by day order by day desc limit 60) t), '[]'::jsonb)
  );
$$;

revoke all on function public.public_stats() from public;
grant execute on function public.public_stats() to anon;
