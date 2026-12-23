# Drop Cloud Launch Guide (Supabase + Cloudflare R2)

## 1. Supabase SQL Execution Order
Run these files sequentially in the Supabase SQL Editor:
1. [001_unified_schema.sql](file:///q:/drop/backend/supabase/001_unified_schema.sql) — Core tables (`profiles`, `setup_packs`, `widgets`, `widget_versions`, `saved_packs`, `custom_widgets`, `dmca_reports`), indexes, strict RLS policies, and `delete_own_account()` RPC.
2. [002_rpc_functions.sql](file:///q:/drop/backend/supabase/002_rpc_functions.sql) — Semver OTA diffing (`check_widget_updates`), atomic install counter (`increment_install_count`), and custom share resolver (`resolve_widget_share`).
3. [003_quality_tiers.sql](file:///q:/drop/backend/supabase/003_quality_tiers.sql) — Additive quality-tier columns (`pc_video_ultra_url`, `pc_video_hevc10_url`, `pc_video_av1_url`) on `setup_packs`.

---

## 2. Environment Variables
### Desktop Studio (`studio/.env`, copied from [studio/.env.example](file:///q:/drop/studio/.env.example))
- `VITE_SUPABASE_URL` — Supabase project URL
- `VITE_SUPABASE_ANON_KEY` — Supabase public anon key (safe for client RLS queries)

### Publishing CLIs (`backend/cli/.env`)
- `R2_ENDPOINT_URL` — Cloudflare R2 S3-compatible endpoint (`https://<account-id>.r2.cloudflarestorage.com`)
- `R2_ACCESS_KEY_ID` — R2 API token access key ID
- `R2_SECRET_ACCESS_KEY` — R2 API token secret key
- `R2_BUCKET` — Target R2 bucket name
- `R2_PUBLIC_BASE_URL` — Public custom domain mapped to the R2 bucket (e.g. `https://cdn.drop.app`)
- `SUPABASE_URL` — Supabase project URL
- `SUPABASE_SERVICE_ROLE_KEY` — Supabase service role key (server-side CLI upserts only; never ship in `studio/`)

---

## 3. Cloudflare R2 Bucket Layout, Custom Domain & CORS
### Object Key Layout
- Setup Packs:
  - `/packs/{slug}/{slug}_1080p.mp4`
  - `/packs/{slug}/{slug}_ultra_{1440p|4k}60.mp4`
  - `/packs/{slug}/{slug}_av1_10bit.mp4` (optional `--av1` / `--av1-hw`)
  - `/packs/{slug}/{slug}_hevc10.mp4` (optional `--hevc10`)
  - `/packs/{slug}/{slug}_preview.mp4`
  - `/packs/{slug}/{slug}_poster.webp`
- Cloud Widgets:
  - `/widgets/{id}/{version}.zip`

### Public Custom Domain & CORS Policy
Attach a custom domain (`R2_PUBLIC_BASE_URL`) to the R2 bucket with zero-egress public read access, and configure bucket CORS so `drop_studio.exe` (`<video>` hover/hero previews & `reqwest` downloads) can stream assets cleanly:
```json
[
  {
    "AllowedOrigins": ["*"],
    "AllowedMethods": ["GET", "HEAD"],
    "AllowedHeaders": ["Range", "Content-Type"],
    "ExposeHeaders": ["Content-Length", "Content-Range", "Accept-Ranges"],
    "MaxAgeSeconds": 86400
  }
]
```

---

## 4. Publishing Commands (Pack #1 & Widget #1)
Install CLI dependencies:
```powershell
pip install -r q:\drop\backend\cli\requirements.txt
```

Publish Setup Pack #1 (Balanced 1080p + Ultra 4K60 + Hardware 10-bit AV1):
```powershell
python q:\drop\backend\cli\publish_pack.py `
  --video q:\drop\test_loop_ultra.mp4 `
  --slug solitude `
  --edition "EDITION 01" `
  --title "Solitude" `
  --subtitle "Architectural obsidian horizon with quiet midnight atmospheric drift." `
  --skin mono `
  --tags "Focus,Minimal" `
  --quotes "Clarity comes from removing everything unnecessary." `
  --ultra-res 4k `
  --av1-hw `
  --featured
```

Publish Widget #1 (`drop-clock` from local widgets directory):
```powershell
python q:\drop\backend\cli\publish_widget.py `
  --dir "$env:LOCALAPPDATA\Drop\widgets\drop-clock" `
  --version 1.0.0 `
  --min-engine 1.0.0 `
  --category Time `
  --changelog "Initial release with native OS clock and day progress ring."
```
