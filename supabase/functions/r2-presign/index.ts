// Supabase Edge Function: r2-presign
// Generates AWS SigV4 presigned PUT/DELETE URLs for Cloudflare R2.
// Zero R2 secrets ever leave this Edge Function.
//
// Required secrets:
//   R2_ACCOUNT_ID
//   R2_ACCESS_KEY_ID
//   R2_SECRET_ACCESS_KEY
//   R2_BUCKET_NAME
//   R2_PUBLIC_BASE_URL
//   SUPABASE_URL
//   SUPABASE_ANON_KEY

import { serve } from "https://deno.land/std@0.224.0/http/server.ts";
import { createClient } from "https://esm.sh/@supabase/supabase-js@2.49.1";

const CORS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Headers": "authorization, x-client-info, apikey, content-type",
  "Access-Control-Allow-Methods": "POST, OPTIONS",
};

const ALLOWED_VIDEO_EXT = new Set(["mp4", "webm"]);
const ALLOWED_IMAGE_EXT = new Set(["png", "jpg", "jpeg", "webp"]);
const MAX_VIDEO_BYTES = 150 * 1024 * 1024;
const MAX_IMAGE_BYTES = 20 * 1024 * 1024;
const MAX_THUMB_BYTES = 2 * 1024 * 1024;

function json(status: number, body: Record<string, unknown>) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { ...CORS, "Content-Type": "application/json" },
  });
}

async function sha256Hex(data: string | Uint8Array): Promise<string> {
  const bytes = typeof data === "string" ? new TextEncoder().encode(data) : data;
  const hash = await crypto.subtle.digest("SHA-256", bytes);
  return [...new Uint8Array(hash)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

async function hmacSha256(key: ArrayBuffer | Uint8Array, msg: string): Promise<ArrayBuffer> {
  const k = await crypto.subtle.importKey(
    "raw",
    key instanceof Uint8Array ? key : new Uint8Array(key),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"],
  );
  return crypto.subtle.sign("HMAC", k, new TextEncoder().encode(msg));
}

async function presignR2Url(
  method: "PUT" | "DELETE",
  accountId: string,
  accessKey: string,
  secretKey: string,
  bucket: string,
  objectKey: string,
  expiresSec = 600,
): Promise<string> {
  const region = "auto";
  const service = "s3";
  const host = `${accountId}.r2.cloudflarestorage.com`;
  const now = new Date();
  const amzDate = now.toISOString().replace(/[:-]|\.\d{3}/g, "");
  const dateStamp = amzDate.slice(0, 8);
  const credentialScope = `${dateStamp}/${region}/${service}/aws4_request`;
  const encodedKey = objectKey.split("/").map(encodeURIComponent).join("/");
  const canonicalUri = `/${bucket}/${encodedKey}`;

  const params = new URLSearchParams({
    "X-Amz-Algorithm": "AWS4-HMAC-SHA256",
    "X-Amz-Credential": `${accessKey}/${credentialScope}`,
    "X-Amz-Date": amzDate,
    "X-Amz-Expires": String(expiresSec),
    "X-Amz-SignedHeaders": "host",
  });
  params.sort();
  const canonicalQuery = params.toString().replace(/\+/g, "%20");
  const canonicalHeaders = `host:${host}\n`;
  const canonicalRequest = [
    method,
    canonicalUri,
    canonicalQuery,
    canonicalHeaders,
    "host",
    "UNSIGNED-PAYLOAD",
  ].join("\n");

  const stringToSign = [
    "AWS4-HMAC-SHA256",
    amzDate,
    credentialScope,
    await sha256Hex(canonicalRequest),
  ].join("\n");

  const kDate = await hmacSha256(new TextEncoder().encode(`AWS4${secretKey}`), dateStamp);
  const kRegion = await hmacSha256(kDate, region);
  const kService = await hmacSha256(kRegion, service);
  const kSigning = await hmacSha256(kService, "aws4_request");
  const sigBuf = await hmacSha256(kSigning, stringToSign);
  const signature = [...new Uint8Array(sigBuf)].map((b) => b.toString(16).padStart(2, "0")).join("");

  return `https://${host}${canonicalUri}?${canonicalQuery}&X-Amz-Signature=${signature}`;
}

serve(async (req) => {
  if (req.method === "OPTIONS") return new Response("ok", { headers: CORS });
  if (req.method !== "POST") return json(405, { error: "Method not allowed" });

  const authHeader = req.headers.get("Authorization") ?? "";
  const supabaseUrl = Deno.env.get("SUPABASE_URL") ?? "";
  const supabaseAnon = Deno.env.get("SUPABASE_ANON_KEY") ?? "";
  const accountId = Deno.env.get("R2_ACCOUNT_ID") ?? "";
  const accessKey = Deno.env.get("R2_ACCESS_KEY_ID") ?? "";
  const secretKey = Deno.env.get("R2_SECRET_ACCESS_KEY") ?? "";
  const bucket = Deno.env.get("R2_BUCKET_NAME") ?? "";
  const publicBase = (Deno.env.get("R2_PUBLIC_BASE_URL") ?? "").replace(/\/+$/, "");

  if (!accountId || !accessKey || !secretKey || !bucket || !publicBase) {
    return json(500, { error: "R2 secrets not configured on Edge Function" });
  }

  const supabase = createClient(supabaseUrl, supabaseAnon, {
    global: { headers: { Authorization: authHeader } },
  });

  const { data: userData, error: userErr } = await supabase.auth.getUser();
  if (userErr || !userData?.user) {
    return json(401, { error: "Authentication required" });
  }
  const uid = userData.user.id;

  const { data: profile, error: profErr } = await supabase
    .from("profiles")
    .select("role, auto_approve")
    .eq("id", uid)
    .single();

  if (profErr || !profile || !["admin", "creator"].includes(profile.role)) {
    return json(403, { error: "Creator invite required to upload wallpapers" });
  }

  const body = await req.json().catch(() => ({}));
  const action = String(body.action ?? "put");

  if (action === "delete") {
    const keys: string[] = Array.isArray(body.keys) ? body.keys.map(String) : [];
    const allowedPrefix = `wallpapers/${uid}/`;
    const results: Record<string, boolean> = {};
    for (const key of keys) {
      if (profile.role !== "admin" && !key.startsWith(allowedPrefix)) {
        return json(403, { error: "Cannot delete another creator's object" });
      }
      const delUrl = await presignR2Url("DELETE", accountId, accessKey, secretKey, bucket, key, 120);
      const r = await fetch(delUrl, { method: "DELETE" });
      results[key] = r.ok || r.status === 404;
    }
    return json(200, { ok: true, results });
  }

  const slug = String(body.slug ?? "")
    .toLowerCase()
    .replace(/[^a-z0-9-]/g, "")
    .slice(0, 64);
  const ext = String(body.ext ?? "").toLowerCase().replace(/^\./, "");
  const sizeBytes = Number(body.size_bytes ?? 0);
  const thumbBytes = Number(body.thumb_bytes ?? 0);

  if (!slug || !ext) return json(400, { error: "Missing slug or ext" });

  const isVideo = ALLOWED_VIDEO_EXT.has(ext);
  const isImage = ALLOWED_IMAGE_EXT.has(ext);
  if (!isVideo && !isImage) {
    return json(400, { error: `Unsupported extension '.${ext}'` });
  }
  if (isVideo && (sizeBytes <= 0 || sizeBytes > MAX_VIDEO_BYTES)) {
    return json(400, { error: "Video file must be between 1 byte and 150 MB" });
  }
  if (isImage && (sizeBytes <= 0 || sizeBytes > MAX_IMAGE_BYTES)) {
    return json(400, { error: "Image file must be between 1 byte and 20 MB" });
  }
  if (thumbBytes > MAX_THUMB_BYTES) {
    return json(400, { error: "Thumbnail exceeds 2 MB limit" });
  }

  const fileKey = `wallpapers/${uid}/${slug}/file.${ext}`;
  const thumbKey = `wallpapers/${uid}/${slug}/thumb.webp`;

  const fileUploadUrl = await presignR2Url("PUT", accountId, accessKey, secretKey, bucket, fileKey, 900);
  const thumbUploadUrl = await presignR2Url("PUT", accountId, accessKey, secretKey, bucket, thumbKey, 900);

  return json(200, {
    ok: true,
    file_key: fileKey,
    thumb_key: thumbKey,
    file_upload_url: fileUploadUrl,
    thumb_upload_url: thumbUploadUrl,
    file_url: `${publicBase}/${fileKey}`,
    thumb_url: `${publicBase}/${thumbKey}`,
    auto_approve: profile.role === "admin" || Boolean(profile.auto_approve),
  });
});
