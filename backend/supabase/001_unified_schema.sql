-- Drop Unified Cloud Schema (Windows, macOS, Android, iOS)
-- 001_unified_schema.sql

create extension if not exists pgcrypto;

-- Shared updated_at trigger function
create or replace function public.set_updated_at()
returns trigger
language plpgsql
as $$
begin
  new.updated_at = now();
  return new;
end;
$$;

-- 1. Profiles
create table if not exists public.profiles (
  id uuid primary key references auth.users (id) on delete cascade,
  display_name text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

drop trigger if exists trg_profiles_updated_at on public.profiles;
create trigger trg_profiles_updated_at
  before update on public.profiles
  for each row execute function public.set_updated_at();

-- 2. Setup Packs (Unified PC 16:9 + Mobile 9:16)
create table if not exists public.setup_packs (
  id uuid primary key default gen_random_uuid(),
  slug text unique not null,
  edition_code text not null,
  title text not null,
  subtitle text,
  skin text not null check (skin in ('mono', 'play')),
  tags text[] not null default '{}',
  pc_video_url text,
  pc_video_ultra_url text,
  pc_video_hevc10_url text,
  pc_video_av1_url text,
  pc_preview_url text,
  pc_poster_url text,
  pc_resolution text not null default '1080p',
  pc_fps int not null default 60,
  pc_file_size_mb numeric(6, 2),
  mobile_lock_url text,
  mobile_home_url text,
  mobile_live_url text,
  accent_hex text not null default '#FFFFFF',
  quotes jsonb not null default '[]'::jsonb,
  default_widget_theme jsonb not null default '{}'::jsonb,
  creator_label text not null default 'Official Team',
  is_featured boolean not null default false,
  sort_order int not null default 0,
  status text not null default 'published' check (status in ('draft', 'published', 'archived')),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create index if not exists idx_setup_packs_status_skin_order
  on public.setup_packs (status, skin, sort_order);

create index if not exists idx_setup_packs_tags_gin
  on public.setup_packs using gin (tags);

drop trigger if exists trg_setup_packs_updated_at on public.setup_packs;
create trigger trg_setup_packs_updated_at
  before update on public.setup_packs
  for each row execute function public.set_updated_at();

-- 3. Cloud Widgets Catalog
create table if not exists public.widgets (
  id uuid primary key default gen_random_uuid(),
  slug text unique not null,
  name text not null,
  description text,
  skin text not null check (skin in ('mono', 'play', 'both')),
  category text not null,
  preview_url text,
  latest_version text not null,
  min_engine_version text not null default '1.0.0',
  required_providers text[] not null default '{}',
  install_count int not null default 0,
  status text not null default 'published' check (status in ('draft', 'published', 'archived')),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create index if not exists idx_widgets_status_slug
  on public.widgets (status, slug);

drop trigger if exists trg_widgets_updated_at on public.widgets;
create trigger trg_widgets_updated_at
  before update on public.widgets
  for each row execute function public.set_updated_at();

-- 4. Widget Versions (OTA + SHA-256 Bundles)
create table if not exists public.widget_versions (
  id uuid primary key default gen_random_uuid(),
  widget_id uuid not null references public.widgets (id) on delete cascade,
  version text not null,
  min_engine_version text not null default '1.0.0',
  bundle_url text not null,
  sha256 text not null,
  bundle_size_kb int not null,
  changelog text,
  created_at timestamptz not null default now(),
  unique (widget_id, version)
);

create index if not exists idx_widget_versions_widget_created
  on public.widget_versions (widget_id, created_at desc);

-- 5. Saved / Bookmarked Packs
create table if not exists public.saved_packs (
  user_id uuid not null references auth.users (id) on delete cascade,
  pack_id uuid not null references public.setup_packs (id) on delete cascade,
  created_at timestamptz not null default now(),
  primary key (user_id, pack_id)
);

-- 6. Custom Shared Widgets
create table if not exists public.custom_widgets (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references auth.users (id) on delete cascade,
  share_code text unique,
  name text not null,
  config jsonb not null,
  is_public boolean not null default false,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

drop trigger if exists trg_custom_widgets_updated_at on public.custom_widgets;
create trigger trg_custom_widgets_updated_at
  before update on public.custom_widgets
  for each row execute function public.set_updated_at();

-- 7. DMCA / Copyright Reports
create table if not exists public.dmca_reports (
  id uuid primary key default gen_random_uuid(),
  pack_id uuid references public.setup_packs (id) on delete set null,
  reporter_email text not null,
  reason text not null,
  evidence_url text,
  status text not null default 'open',
  created_at timestamptz not null default now()
);

-- ============================================================================
-- Strict Row Level Security (RLS)
-- ============================================================================

alter table public.profiles enable row level security;
alter table public.setup_packs enable row level security;
alter table public.widgets enable row level security;
alter table public.widget_versions enable row level security;
alter table public.saved_packs enable row level security;
alter table public.custom_widgets enable row level security;
alter table public.dmca_reports enable row level security;

-- Public catalog read policies
drop policy if exists "setup_packs_public_read" on public.setup_packs;
create policy "setup_packs_public_read"
  on public.setup_packs
  for select
  to anon, authenticated
  using (status = 'published');

drop policy if exists "widgets_public_read" on public.widgets;
create policy "widgets_public_read"
  on public.widgets
  for select
  to anon, authenticated
  using (status = 'published');

drop policy if exists "widget_versions_public_read" on public.widget_versions;
create policy "widget_versions_public_read"
  on public.widget_versions
  for select
  to anon, authenticated
  using (
    exists (
      select 1
      from public.widgets w
      where w.id = widget_versions.widget_id
        and w.status = 'published'
    )
  );

-- User-owned tables
drop policy if exists "profiles_owner_all" on public.profiles;
create policy "profiles_owner_all"
  on public.profiles
  for all
  to authenticated
  using (auth.uid() = id)
  with check (auth.uid() = id);

drop policy if exists "saved_packs_owner_all" on public.saved_packs;
create policy "saved_packs_owner_all"
  on public.saved_packs
  for all
  to authenticated
  using (auth.uid() = user_id)
  with check (auth.uid() = user_id);

drop policy if exists "custom_widgets_owner_all" on public.custom_widgets;
create policy "custom_widgets_owner_all"
  on public.custom_widgets
  for all
  to authenticated
  using (auth.uid() = user_id)
  with check (auth.uid() = user_id);

drop policy if exists "custom_widgets_public_read" on public.custom_widgets;
create policy "custom_widgets_public_read"
  on public.custom_widgets
  for select
  to anon, authenticated
  using (is_public = true);

-- DMCA reports: anyone may submit, no public read
drop policy if exists "dmca_reports_submit" on public.dmca_reports;
create policy "dmca_reports_submit"
  on public.dmca_reports
  for insert
  to anon, authenticated
  with check (
    length(trim(reporter_email)) > 3
    and length(trim(reason)) > 3
  );

-- Self-service account deletion RPC
create or replace function public.delete_own_account()
returns void
language plpgsql
security definer
set search_path = public, auth
as $$
declare
  v_uid uuid := auth.uid();
begin
  if v_uid is null then
    raise exception 'Authentication required';
  end if;

  delete from auth.users where id = v_uid;
end;
$$;

revoke all on function public.delete_own_account() from public;
grant execute on function public.delete_own_account() to authenticated;
