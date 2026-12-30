-- Drop for Windows — Cloudflare D1 Schema (SQLite)

CREATE TABLE IF NOT EXISTS creator_profiles (
  id TEXT PRIMARY KEY,
  username TEXT UNIQUE NOT NULL,
  display_name TEXT,
  role TEXT NOT NULL DEFAULT 'user' CHECK (role IN ('admin', 'creator', 'user')),
  auto_approve INTEGER NOT NULL DEFAULT 0,
  token_hash TEXT,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE IF NOT EXISTS creator_applications (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL,
  display_name TEXT NOT NULL,
  portfolio_url TEXT,
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'approved', 'rejected')),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE IF NOT EXISTS wallpapers (
  id TEXT PRIMARY KEY,
  slug TEXT UNIQUE NOT NULL,
  title TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  creator_id TEXT NOT NULL,
  creator_name TEXT NOT NULL,
  is_official INTEGER NOT NULL DEFAULT 0,
  media_kind TEXT NOT NULL CHECK (media_kind IN ('video', 'image')),
  category TEXT NOT NULL DEFAULT 'minimal',
  tone TEXT NOT NULL DEFAULT 'dark' CHECK (tone IN ('dark', 'light')),
  tags TEXT NOT NULL DEFAULT '[]',
  width INTEGER,
  height INTEGER,
  fps INTEGER,
  duration_sec INTEGER,
  size_bytes INTEGER,
  sha256 TEXT NOT NULL DEFAULT '',
  thumb_url TEXT NOT NULL DEFAULT '',
  preview_url TEXT,
  file_url TEXT NOT NULL,
  r2_object_key TEXT NOT NULL DEFAULT '',
  r2_thumb_key TEXT NOT NULL DEFAULT '',
  license TEXT NOT NULL DEFAULT 'cc0',
  rights_confirmed INTEGER NOT NULL DEFAULT 1,
  status TEXT NOT NULL DEFAULT 'published' CHECK (status IN ('pending', 'published', 'rejected')),
  downloads INTEGER NOT NULL DEFAULT 0,
  likes INTEGER NOT NULL DEFAULT 0,
  featured INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX IF NOT EXISTS idx_wallpapers_status_created
  ON wallpapers (status, created_at DESC);
