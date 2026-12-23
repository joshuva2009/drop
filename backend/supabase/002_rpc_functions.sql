-- Drop RPC Functions (OTA Widget Updates, Install Telemetry, Share Resolution)
-- 002_rpc_functions.sql

create or replace function public.semver_to_array(v text)
returns int[]
language plpgsql
immutable
as $$
declare
  parts text[];
begin
  parts := string_to_array(split_part(coalesce(v, '0.0.0'), '-', 1), '.');
  return array[
    coalesce(nullif(parts[1], '')::int, 0),
    coalesce(nullif(parts[2], '')::int, 0),
    coalesce(nullif(parts[3], '')::int, 0)
  ];
exception when others then
  return array[0, 0, 0];
end;
$$;

-- 1. Check OTA widget updates against installed { "slug": "version" } map
create or replace function public.check_widget_updates(
  installed jsonb,
  engine_version text default '1.0.0'
)
returns table (
  slug text,
  latest_version text,
  bundle_url text,
  sha256 text,
  bundle_size_kb int,
  changelog text
)
language sql
stable
security definer
set search_path = public
as $$
  with client_installed as (
    select key as widget_slug, value as installed_version
    from jsonb_each_text(coalesce(installed, '{}'::jsonb))
  ),
  compatible_versions as (
    select distinct on (w.id)
      w.slug,
      wv.version as latest_version,
      wv.bundle_url,
      wv.sha256,
      wv.bundle_size_kb,
      wv.changelog,
      ci.installed_version
    from client_installed ci
    join public.widgets w
      on w.slug = ci.widget_slug
     and w.status = 'published'
    join public.widget_versions wv
      on wv.widget_id = w.id
    where public.semver_to_array(engine_version) >= public.semver_to_array(wv.min_engine_version)
    order by w.id, public.semver_to_array(wv.version) desc, wv.created_at desc
  )
  select
    cv.slug,
    cv.latest_version,
    cv.bundle_url,
    cv.sha256,
    cv.bundle_size_kb,
    cv.changelog
  from compatible_versions cv
  where public.semver_to_array(cv.latest_version) > public.semver_to_array(cv.installed_version);
$$;

grant execute on function public.check_widget_updates(jsonb, text) to anon, authenticated;

-- 2. Increment widget install counter atomically
create or replace function public.increment_install_count(p_widget_slug text)
returns void
language plpgsql
security definer
set search_path = public
as $$
begin
  update public.widgets
     set install_count = install_count + 1
   where slug = p_widget_slug
     and status = 'published';
end;
$$;

grant execute on function public.increment_install_count(text) to anon, authenticated;

-- 3. Resolve public custom widget share code
create or replace function public.resolve_widget_share(p_share_code text)
returns table (
  id uuid,
  share_code text,
  name text,
  config jsonb,
  created_at timestamptz,
  updated_at timestamptz
)
language sql
stable
security definer
set search_path = public
as $$
  select
    cw.id,
    cw.share_code,
    cw.name,
    cw.config,
    cw.created_at,
    cw.updated_at
  from public.custom_widgets cw
  where cw.share_code = p_share_code
    and cw.is_public = true
  limit 1;
$$;

grant execute on function public.resolve_widget_share(text) to anon, authenticated;
