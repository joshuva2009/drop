# Drop — Cloudflare D1 + R2 Backend

Zero-egress wallpaper hosting and creator database using **Cloudflare Workers**, **D1 (SQLite)**, and **R2**.

## Quick Deploy

```bash
cd q:\drop\backend\cloudflare

# 1. Create D1 database & R2 bucket
npx wrangler d1 create drop-wallpapers
npx wrangler r2 bucket create drop-wallpapers-media

# 2. Paste your database_id into wrangler.toml, then apply schema:
npx wrangler d1 execute drop-wallpapers --remote --file=./schema.sql

# 3. Set your admin secret (used to approve friends as creators):
npx wrangler secret put ADMIN_SECRET

# 4. Deploy Worker:
npx wrangler deploy
```

## Connect Drop Studio

Add your deployed Worker URL to `q:\drop\studio\.env`:

```env
VITE_CLOUDFLARE_API_URL=https://drop-api.<your-subdomain>.workers.dev
```

## Approve a Friend as Creator

```bash
curl -X POST https://drop-api.<your-subdomain>.workers.dev/api/admin/approve \
  -H "Authorization: Bearer YOUR_ADMIN_SECRET" \
  -H "Content-Type: application/json" \
  -d '{"username":"friend1"}'
```

This returns a `creator_token` your friend can use to upload live MP4 and static wallpapers directly to R2 + D1.
