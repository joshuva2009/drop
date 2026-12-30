export interface Env {
  DB: D1Database;
  BUCKET: R2Bucket;
  ADMIN_SECRET?: string;
  PUBLIC_MEDIA_BASE_URL?: string;
}

const CORS = {
  'Access-Control-Allow-Origin': '*',
  'Access-Control-Allow-Methods': 'GET, POST, OPTIONS',
  'Access-Control-Allow-Headers': 'Content-Type, Authorization, X-Creator-Token',
};

function json(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(data), {
    status,
    headers: { 'Content-Type': 'application/json', ...CORS },
  });
}

function normalizeRow(row: Record<string, unknown>) {
  return {
    ...row,
    is_official: Boolean(row.is_official),
    rights_confirmed: Boolean(row.rights_confirmed),
    featured: Boolean(row.featured),
    tags: typeof row.tags === 'string' ? JSON.parse(row.tags || '[]') : (row.tags ?? []),
  };
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    if (request.method === 'OPTIONS') {
      return new Response(null, { status: 204, headers: CORS });
    }

    const url = new URL(request.url);
    const path = url.pathname;

    if (path === '/health') {
      return json({ ok: true, backend: 'cloudflare-d1-r2' });
    }

    // Stream media from R2 with Range support for instant video playback
    if (path.startsWith('/media/') && request.method === 'GET') {
      const key = decodeURIComponent(path.slice('/media/'.length));
      if (!key || key.includes('..')) {
        return json({ error: 'Invalid media key' }, 400);
      }
      const rangeHeader = request.headers.get('Range');
      const obj = await env.BUCKET.get(key, rangeHeader ? { range: request.headers } : undefined);
      if (!obj) {
        return new Response('Not Found', { status: 404, headers: CORS });
      }
      const headers = new Headers(CORS);
      obj.writeHttpMetadata(headers);
      headers.set('etag', obj.httpEtag);
      headers.set('Accept-Ranges', 'bytes');
      headers.set('Cache-Control', 'public, max-age=31536000, immutable');
      if (obj.range && 'offset' in obj.range && 'length' in obj.range) {
        const start = obj.range.offset ?? 0;
        const end = start + (obj.range.length ?? obj.size) - 1;
        headers.set('Content-Range', `bytes ${start}-${end}/${obj.size}`);
        return new Response(obj.body, { status: 206, headers });
      }
      return new Response(obj.body, { status: 200, headers });
    }

    // List published wallpapers
    if (path === '/api/wallpapers' && request.method === 'GET') {
      const { results } = await env.DB.prepare(
        `SELECT * FROM wallpapers WHERE status = 'published' ORDER BY featured DESC, created_at DESC LIMIT 120`,
      ).all();
      return json({ wallpapers: (results ?? []).map((r) => normalizeRow(r as Record<string, unknown>)) });
    }

    // Increment download count
    const dlMatch = path.match(/^\/api\/wallpapers\/([^/]+)\/download$/);
    if (dlMatch && request.method === 'POST') {
      const id = decodeURIComponent(dlMatch[1]);
      await env.DB.prepare(`UPDATE wallpapers SET downloads = downloads + 1 WHERE id = ? OR slug = ?`)
        .bind(id, id)
        .run();
      return json({ ok: true });
    }

    // Simple creator application
    if (path === '/api/creator/apply' && request.method === 'POST') {
      const body = (await request.json().catch(() => ({}))) as {
        user_id?: string;
        display_name?: string;
        portfolio_url?: string;
      };
      const displayName = (body.display_name ?? '').trim();
      if (!displayName) {
        return json({ error: 'display_name is required' }, 400);
      }
      const id = crypto.randomUUID();
      await env.DB.prepare(
        `INSERT INTO creator_applications (id, user_id, display_name, portfolio_url, status) VALUES (?, ?, ?, ?, 'pending')`,
      )
        .bind(id, body.user_id ?? id, displayName, body.portfolio_url?.trim() || null)
        .run();
      return json({ ok: true, id, status: 'pending' }, 201);
    }

    // Admin: list pending applications
    if (path === '/api/admin/applications' && request.method === 'GET') {
      const auth = request.headers.get('Authorization')?.replace(/^Bearer\s+/i, '').trim();
      if (!env.ADMIN_SECRET || auth !== env.ADMIN_SECRET) {
        return json({ error: 'Unauthorized' }, 401);
      }
      const { results } = await env.DB.prepare(
        `SELECT * FROM creator_applications ORDER BY created_at DESC LIMIT 100`,
      ).all();
      return json({ applications: results ?? [] });
    }

    // Admin: approve creator & issue upload token
    if (path === '/api/admin/approve' && request.method === 'POST') {
      const auth = request.headers.get('Authorization')?.replace(/^Bearer\s+/i, '').trim();
      if (!env.ADMIN_SECRET || auth !== env.ADMIN_SECRET) {
        return json({ error: 'Unauthorized' }, 401);
      }
      const body = (await request.json().catch(() => ({}))) as {
        application_id?: string;
        username?: string;
      };
      const username = (body.username ?? '').trim().toLowerCase().replace(/[^a-z0-9_-]/g, '');
      if (!username) {
        return json({ error: 'username is required' }, 400);
      }
      const rawToken = `drop_cr_${crypto.randomUUID().replace(/-/g, '')}`;
      const creatorId = crypto.randomUUID();
      await env.DB.prepare(
        `INSERT INTO creator_profiles (id, username, display_name, role, auto_approve, token_hash)
         VALUES (?, ?, ?, 'creator', 1, ?)
         ON CONFLICT(username) DO UPDATE SET role = 'creator', auto_approve = 1, token_hash = excluded.token_hash`,
      )
        .bind(creatorId, username, username, rawToken)
        .run();
      if (body.application_id) {
        await env.DB.prepare(`UPDATE creator_applications SET status = 'approved' WHERE id = ?`)
          .bind(body.application_id)
          .run();
      }
      return json({ ok: true, username, creator_token: rawToken });
    }

    // Approved Creator: upload wallpaper + optional thumbnail to R2 & D1
    if (path === '/api/creator/upload' && request.method === 'POST') {
      const token =
        request.headers.get('X-Creator-Token')?.trim() ||
        request.headers.get('Authorization')?.replace(/^Bearer\s+/i, '').trim() ||
        '';
      if (!token) {
        return json({ error: 'Missing creator token' }, 401);
      }
      const creator = await env.DB.prepare(
        `SELECT id, username, role, auto_approve FROM creator_profiles WHERE token_hash = ? LIMIT 1`,
      )
        .bind(token)
        .first<{ id: string; username: string; role: string; auto_approve: number }>();
      if (!creator || (creator.role !== 'creator' && creator.role !== 'admin' && !creator.auto_approve)) {
        return json({ error: 'Not an approved creator' }, 403);
      }

      const form = await request.formData();
      const file = form.get('file') as File | null;
      const thumb = form.get('thumb') as File | null;
      const title = String(form.get('title') ?? '').trim();
      if (!file || !title) {
        return json({ error: 'file and title are required' }, 400);
      }

      const slugBase = title
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '')
        .slice(0, 40);
      const slug = `${slugBase || 'wallpaper'}-${crypto.randomUUID().slice(0, 6)}`;
      const ext = (file.name.split('.').pop() || 'mp4').toLowerCase();
      const mediaKind = ['mp4', 'webm'].includes(ext) ? 'video' : 'image';
      const objKey = `wallpapers/${slug}.${ext}`;

      await env.BUCKET.put(objKey, await file.arrayBuffer(), {
        httpMetadata: { contentType: file.type || (mediaKind === 'video' ? 'video/mp4' : 'image/jpeg') },
      });

      let thumbKey = '';
      let thumbUrl = '';
      const base = (env.PUBLIC_MEDIA_BASE_URL || `${url.origin}/media`).replace(/\/+$/, '');
      if (thumb) {
        const tExt = (thumb.name.split('.').pop() || 'jpg').toLowerCase();
        thumbKey = `thumbs/${slug}.${tExt}`;
        await env.BUCKET.put(thumbKey, await thumb.arrayBuffer(), {
          httpMetadata: { contentType: thumb.type || 'image/jpeg' },
        });
        thumbUrl = `${base}/${thumbKey}`;
      }

      const fileUrl = `${base}/${objKey}`;
      const id = crypto.randomUUID();
      await env.DB.prepare(
        `INSERT INTO wallpapers
          (id, slug, title, description, creator_id, creator_name, is_official, media_kind, category, tone, tags, size_bytes, thumb_url, preview_url, file_url, r2_object_key, r2_thumb_key, license, rights_confirmed, status)
         VALUES (?, ?, ?, ?, ?, ?, 0, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1, 'published')`,
      )
        .bind(
          id,
          slug,
          title,
          String(form.get('description') ?? ''),
          creator.id,
          creator.username,
          mediaKind,
          String(form.get('category') ?? 'minimal'),
          String(form.get('tone') ?? 'dark') === 'light' ? 'light' : 'dark',
          JSON.stringify(String(form.get('tags') ?? '').split(',').map((s) => s.trim()).filter(Boolean)),
          file.size,
          thumbUrl,
          mediaKind === 'video' ? fileUrl : null,
          fileUrl,
          objKey,
          thumbKey,
          String(form.get('license') ?? 'cc0'),
        )
        .run();

      return json({ ok: true, id, slug, file_url: fileUrl, thumb_url: thumbUrl }, 201);
    }

    return json({ error: 'Not Found' }, 404);
  },
};
