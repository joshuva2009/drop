-- Additive migration for Dual-Tier High-Quality Video Packs (4K60 Ultra + HEVC 10-bit + AV1 10-bit)
-- 003_quality_tiers.sql

alter table public.setup_packs
  add column if not exists pc_video_ultra_url text,
  add column if not exists pc_video_hevc10_url text,
  add column if not exists pc_video_av1_url text;
