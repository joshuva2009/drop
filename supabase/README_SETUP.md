# Drop Cloud Wallpapers & Friends Portal — 5-Minute Setup

## 1. Create Environment Variables
Copy `studio/.env.example` to `studio/.env` and fill in your values:
```env
VITE_SUPABASE_URL=https://YOUR_PROJECT.supabase.co
VITE_SUPABASE_ANON_KEY=YOUR_ANON_KEY
VITE_R2_PUBLIC_BASE_URL=https://pub-YOUR_ID.r2.dev
```

## 2. Push the Database Schema & RLS
Run in your terminal (with Supabase CLI linked):
```powershell
supabase db push
```
Or paste `supabase/migrations/001_wallpapers_and_creators.sql` directly into **Supabase Dashboard → SQL Editor → Run**.

Promote your own account to `admin` once after signing up:
```sql
update public.profiles set role = 'admin', auto_approve = true where username = 'your_username';
```

## 3. Deploy the Cloudflare R2 Presign Edge Function
Set your R2 secrets once (never stored in `drop_studio.exe`):
```powershell
supabase secrets set `
  R2_ACCOUNT_ID=... `
  R2_ACCESS_KEY_ID=... `
  R2_SECRET_ACCESS_KEY=... `
  R2_BUCKET_NAME=drop-wallpapers `
  R2_PUBLIC_BASE_URL=https://pub-YOUR_ID.r2.dev

supabase functions deploy r2-presign
```

## 4. Invite Friends
Open **Drop Studio → Wallpapers → Friends & Admin**, enter your friend's name, click **Generate Invite Code**, and share `DROP-XXXX-XXXX`. Once they redeem it under **Wallpapers → Upload**, they can upload non-copyright wallpapers directly to R2!
