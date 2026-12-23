-- Drop for Windows v1.7.0
-- Wallpapers Explore Catalog + Invite-Only Friends Creator System
-- Safe to run on a fresh or existing Supabase project.

create extension if not exists pgcrypto;

-- 1. Profiles (linked to auth.users)
create table if not exists public.profiles (
  id uuid primary key references auth.users(id) on delete cascade,
  username text unique not null,
  display_name text,
  avatar_url text,
  role text not null default 'user' check (role in ('admin', 'creator', 'user')),
  auto_approve boolean not null default false,
  invited_by uuid references public.profiles(id) on delete set null,
  created_at timestamptz not null default now()
);

-- Trigger to auto-create profile on signup
create or replace function public.handle_new_user_profile()
returns trigger
language plpgsql
security definer
set search_path = public
as $$
declare
  base_name text;
  final_name text;
begin
  base_name := lower(regexp_replace(split_part(coalesce(new.email, 'user'), '@', 1), '[^a-z0-9_]', '', 'g'));
  if length(base_name) < 3 then
    base_name := 'drop_' || substr(replace(new.id::text, '-', ''), 1, 6);
  end if;
  final_name := base_name;
  if exists (select 1 from public.profiles where username = final_name) then
    final_name := base_name || '_' || substr(replace(new.id::text, '-', ''), 1, 4);
  end if;

  insert into public.profiles (id, username, display_name)
  values (
    new.id,
    final_name,
    coalesce(new.raw_user_meta_data ->> 'display_name', split_part(coalesce(new.email, 'Creator'), '@', 1))
  )
  on conflict (id) do nothing;
  return new;
end;
$$;

drop trigger if exists on_auth_user_created_profile on auth.users;
create trigger on_auth_user_created_profile
  after insert on auth.users
  for each row execute function public.handle_new_user_profile();

-- 2. Creator Invites (Invite-Only Friends System)
create table if not exists public.creator_invites (
  code text primary key,
  created_by uuid references public.profiles(id) on delete set null,
  label text,
  grant_auto_approve boolean not null default true,
  max_uses int not null default 1 check (max_uses >= 1),
  uses_count int not null default 0 check (uses_count >= 0),
  expires_at timestamptz,
  created_at timestamptz not null default now()
);

-- Atomic RPC: redeem friend invite code and upgrade caller to creator
create or replace function public.redeem_creator_invite(invite_code text)
returns jsonb
language plpgsql
security definer
set search_path = public
as $$
declare
  uid uuid := auth.uid();
  inv public.creator_invites%rowtype;
begin
  if uid is null then
    raise exception 'Authentication required';
  end if;

  select * into inv
  from public.creator_invites
  where upper(code) = upper(trim(invite_code))
  for update;

  if not found then
    return jsonb_build_object('ok', false, 'error', 'Invalid invite code');
  end if;

  if inv.expires_at is not null and inv.expires_at < now() then
    return jsonb_build_object('ok', false, 'error', 'Invite code has expired');
  end if;

  if inv.uses_count >= inv.max_uses then
    return jsonb_build_object('ok', false, 'error', 'Invite code has already been used');
  end if;

  update public.creator_invites
  set uses_count = uses_count + 1
  where code = inv.code;

  update public.profiles
  set
    role = case when role = 'admin' then 'admin' else 'creator' end,
    auto_approve = case when role = 'admin' then true else inv.grant_auto_approve end,
    invited_by = coalesce(invited_by, inv.created_by)
  where id = uid;

  return jsonb_build_object(
    'ok', true,
    'role', (select role from public.profiles where id = uid),
    'auto_approve', (select auto_approve from public.profiles where id = uid)
  );
end;
$$;

-- 3. Wallpapers Catalog
create table if not exists public.wallpapers (
  id uuid primary key default gen_random_uuid(),
  slug text unique not null,
  title text not null,
  description text not null default '',
  creator_id uuid not null references public.profiles(id) on delete cascade,
  creator_name text not null,
  is_official boolean not null default false,
  media_kind text not null check (media_kind in ('video', 'image')),
  category text not null check (category in ('minimal', 'anime', 'nature', 'abstract', 'cyber', 'monochrome', 'scifi')),
  tone text not null default 'dark' check (tone in ('dark', 'light')),
  tags text[] not null default '{}',
  width int,
  height int,
  fps int,
  duration_sec numeric,
  size_bytes bigint,
  sha256 text not null,
  thumb_url text not null,
  preview_url text,
  file_url text not null,
  r2_object_key text not null,
  r2_thumb_key text not null,
  license text not null check (license in ('cc0', 'drop_original', 'ai_original')),
  rights_confirmed boolean not null check (rights_confirmed = true),
  status text not null default 'published' check (status in ('pending', 'published', 'rejected')),
  downloads bigint not null default 0,
  likes bigint not null default 0,
  featured boolean not null default false,
  created_at timestamptz not null default now()
);

create index if not exists idx_wallpapers_status_created on public.wallpapers(status, created_at desc);
create index if not exists idx_wallpapers_category on public.wallpapers(category);
create index if not exists idx_wallpapers_tone on public.wallpapers(tone);
create index if not exists idx_wallpapers_creator on public.wallpapers(creator_id);

-- 4. Likes table
create table if not exists public.wallpaper_likes (
  user_id uuid not null references auth.users(id) on delete cascade,
  wallpaper_id uuid not null references public.wallpapers(id) on delete cascade,
  created_at timestamptz not null default now(),
  primary key (user_id, wallpaper_id)
);

-- Atomic download counter RPC
create or replace function public.increment_wallpaper_download(wp_id uuid)
returns void
language sql
security definer
set search_path = public
as $$
  update public.wallpapers
  set downloads = downloads + 1
  where id = wp_id and status = 'published';
$$;

-- Helper: check if caller is admin
create or replace function public.is_drop_admin()
returns boolean
language sql
stable
security definer
set search_path = public
as $$
  select exists (
    select 1 from public.profiles
    where id = auth.uid() and role = 'admin'
  );
$$;

-- 5. Row-Level Security (RLS)
alter table public.profiles enable row level security;
alter table public.creator_invites enable row level security;
alter table public.wallpapers enable row level security;
alter table public.wallpaper_likes enable row level security;

-- Profiles policies
drop policy if exists profiles_public_read on public.profiles;
create policy profiles_public_read on public.profiles
  for select using (true);

drop policy if exists profiles_self_update on public.profiles;
create policy profiles_self_update on public.profiles
  for update using (auth.uid() = id or public.is_drop_admin())
  with check (
    public.is_drop_admin()
    or (
      auth.uid() = id
      and role = (select p.role from public.profiles p where p.id = auth.uid())
      and auto_approve = (select p.auto_approve from public.profiles p where p.id = auth.uid())
    )
  );

-- Creator invites policies (admin only)
drop policy if exists invites_admin_all on public.creator_invites;
create policy invites_admin_all on public.creator_invites
  for all using (public.is_drop_admin())
  with check (public.is_drop_admin());

-- Wallpapers policies
drop policy if exists wallpapers_select_published on public.wallpapers;
create policy wallpapers_select_published on public.wallpapers
  for select using (
    status = 'published'
    or creator_id = auth.uid()
    or public.is_drop_admin()
  );

drop policy if exists wallpapers_insert_creator on public.wallpapers;
create policy wallpapers_insert_creator on public.wallpapers
  for insert with check (
    creator_id = auth.uid()
    and rights_confirmed = true
    and exists (
      select 1 from public.profiles p
      where p.id = auth.uid()
        and p.role in ('admin', 'creator')
        and (
          p.role = 'admin'
          or p.auto_approve = true
          or status = 'pending'
        )
    )
  );

drop policy if exists wallpapers_update_own_or_admin on public.wallpapers;
create policy wallpapers_update_own_or_admin on public.wallpapers
  for update using (creator_id = auth.uid() or public.is_drop_admin())
  with check (creator_id = auth.uid() or public.is_drop_admin());

drop policy if exists wallpapers_delete_own_or_admin on public.wallpapers;
create policy wallpapers_delete_own_or_admin on public.wallpapers
  for delete using (creator_id = auth.uid() or public.is_drop_admin());

-- Likes policies
drop policy if exists likes_read_all on public.wallpaper_likes;
create policy likes_read_all on public.wallpaper_likes
  for select using (true);

drop policy if exists likes_insert_own on public.wallpaper_likes;
create policy likes_insert_own on public.wallpaper_likes
  for insert with check (auth.uid() = user_id);

drop policy if exists likes_delete_own on public.wallpaper_likes;
create policy likes_delete_own on public.wallpaper_likes
  for delete using (auth.uid() = user_id);

grant execute on function public.redeem_creator_invite(text) to authenticated;
grant execute on function public.increment_wallpaper_download(uuid) to anon, authenticated;
