-- Contributors opt in using their private, unguessable installation UUID.
create table if not exists public.leaderboard_preferences (
  install_id uuid primary key,
  username text not null,
  opted_in boolean not null default false
);
alter table public.leaderboard_preferences enable row level security;
revoke all on public.leaderboard_preferences from public, anon, authenticated;

create or replace function public.set_leaderboard_preference(installation uuid, display_name text, enabled boolean)
returns void language plpgsql security definer set search_path = public as $$
begin
  if installation is null or enabled is null or coalesce(btrim(display_name), '') !~ '^[A-Za-z0-9._\- ]{2,40}$' then
    raise exception 'installation, valid display name and enabled flag required';
  end if;
  insert into leaderboard_preferences (install_id, username, opted_in)
  values (installation, btrim(display_name), enabled)
  on conflict (install_id) do update set username = excluded.username, opted_in = excluded.opted_in;
end $$;
revoke all on function public.set_leaderboard_preference(uuid,text,boolean) from public;
grant execute on function public.set_leaderboard_preference(uuid,text,boolean) to anon;

create or replace function public.public_leaderboard()
returns jsonb language sql stable security definer set search_path = public as $$
  select coalesce(jsonb_agg(t order by t.total desc, lower(t.username)), '[]'::jsonb)
  from (
    select min(p.username) as username,
           sum(u.input + u.cache_read + u.output) as total,
           sum(u.messages) as messages
    from leaderboard_preferences p join token_usage u on u.install_id = p.install_id
    where p.opted_in
    group by lower(p.username)
    order by total desc, lower(p.username)
    limit 20
  ) t;
$$;
revoke all on function public.public_leaderboard() from public;
grant execute on function public.public_leaderboard() to anon;
