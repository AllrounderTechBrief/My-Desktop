-- My Desktop Hub: paste this whole file in Supabase > SQL Editor > Run. Safe to run twice.
create table if not exists public.items (
  user_id uuid not null default auth.uid() references auth.users(id) on delete cascade,
  id uuid not null,
  kind text not null check (kind in ('task','note','category','date','bookmark','wallfav')),
  data jsonb not null,
  updated_at timestamptz not null,
  deleted_at timestamptz,
  server_at timestamptz not null default clock_timestamp(),
  primary key (user_id, id)
);
create index if not exists items_pull on public.items (user_id, server_at);

create or replace function public.items_lww() returns trigger language plpgsql set search_path = '' as $$
begin
  if tg_op = 'UPDATE' and new.updated_at < old.updated_at then return null; end if;
  new.server_at := clock_timestamp();
  return new;
end $$;
drop trigger if exists items_lww on public.items;
create trigger items_lww before insert or update on public.items for each row execute function public.items_lww();

alter table public.items enable row level security;
drop policy if exists own_rows on public.items;
create policy own_rows on public.items for all to authenticated
  using (user_id = (select auth.uid())) with check (user_id = (select auth.uid()));
revoke all on public.items from anon;
grant select, insert, update, delete on public.items to authenticated;
