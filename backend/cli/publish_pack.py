#!/usr/bin/env python3
"""Transcode dual-tier 1080p + 1440p/4K60 Ultra (+ optional AV1 / HW AV1 / HEVC 10-bit) loops via FFmpeg, upload to R2 or stage locally, and upsert Supabase setup_packs."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

try:
    from dotenv import load_dotenv
except ImportError:
    def load_dotenv(*_args, **_kwargs) -> bool:
        return False


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def ffmpeg_has_encoder(encoder: str) -> bool:
    try:
        res = subprocess.run(
            ["ffmpeg", "-hide_banner", "-encoders"],
            capture_output=True,
            text=True,
            check=True,
        )
        return encoder in res.stdout
    except Exception:
        return False


def ultra_scale_filter(ultra_res: str) -> str:
    max_w, max_h = (3840, 2160) if ultra_res == "4k" else (2560, 1440)
    return (
        f"scale='min({max_w},iw)':'min({max_h},ih)':force_original_aspect_ratio=decrease,"
        "scale=trunc(iw/2)*2:trunc(ih/2)*2,fps=60"
    )


def run_ffmpeg_transcode(
    src: Path,
    out_dir: Path,
    slug: str,
    ultra_res: str,
    encode_hevc10: bool,
    encode_av1: bool,
    encode_av1_hw: bool,
    film_grain: int,
) -> dict[str, Path]:
    if encode_av1 and not ffmpeg_has_encoder("libsvtav1"):
        raise RuntimeError(
            "Encoder 'libsvtav1' is not compiled into your local ffmpeg binary. "
            "Install a full FFmpeg build with SVT-AV1 or use --av1-hw."
        )
    if encode_av1_hw and not ffmpeg_has_encoder("av1_nvenc"):
        raise RuntimeError(
            "Encoder 'av1_nvenc' is not available in your local ffmpeg binary."
        )

    out_balanced = out_dir / f"{slug}_1080p.mp4"
    out_ultra = out_dir / f"{slug}_ultra_{ultra_res}60.mp4"
    out_poster = out_dir / f"{slug}_poster.webp"
    out_preview = out_dir / f"{slug}_preview.mp4"
    u_scale = ultra_scale_filter(ultra_res)

    # Balanced 1080p 60fps H.264 High (CRF 18, slow, -g 60)
    subprocess.run(
        [
            "ffmpeg", "-y", "-i", str(src),
            "-vf", "scale=1920:1080:force_original_aspect_ratio=increase,crop=1920:1080,fps=60,format=yuv420p",
            "-c:v", "libx264", "-profile:v", "high", "-crf", "18", "-preset", "slow",
            "-pix_fmt", "yuv420p", "-g", "60", "-an", "-movflags", "+faststart",
            str(out_balanced),
        ],
        check=True,
    )

    # Ultra (1440p or 4K, 60fps) H.264 High@L5.1 (CRF 16, tune film)
    subprocess.run(
        [
            "ffmpeg", "-y", "-i", str(src),
            "-vf", f"{u_scale},format=yuv420p",
            "-c:v", "libx264", "-profile:v", "high", "-level:v", "5.1",
            "-crf", "16", "-preset", "slow", "-tune", "film",
            "-pix_fmt", "yuv420p", "-g", "60", "-an", "-movflags", "+faststart",
            str(out_ultra),
        ],
        check=True,
    )

    # Crisp WebP poster (-q:v 88)
    subprocess.run(
        [
            "ffmpeg", "-y", "-i", str(out_ultra),
            "-vframes", "1", "-q:v", "88",
            str(out_poster),
        ],
        check=True,
    )

    # Lightweight silent hover preview clip
    subprocess.run(
        [
            "ffmpeg", "-y", "-i", str(out_balanced),
            "-t", "4", "-vf", "scale=640:360",
            "-c:v", "libx264", "-profile:v", "high", "-crf", "26",
            "-pix_fmt", "yuv420p", "-an", "-movflags", "+faststart",
            str(out_preview),
        ],
        check=True,
    )

    outputs: dict[str, Path] = {
        "balanced": out_balanced,
        "ultra": out_ultra,
        "poster": out_poster,
        "preview": out_preview,
    }

    if encode_hevc10:
        out_hevc = out_dir / f"{slug}_hevc10.mp4"
        subprocess.run(
            [
                "ffmpeg", "-y", "-i", str(src),
                "-vf", u_scale,
                "-c:v", "libx265", "-crf", "18", "-preset", "slow",
                "-pix_fmt", "yuv420p10le", "-tag:v", "hvc1",
                "-an", "-movflags", "+faststart",
                str(out_hevc),
            ],
            check=True,
        )
        outputs["hevc10"] = out_hevc

    if encode_av1_hw:
        out_av1 = out_dir / f"{slug}_av1_10bit.mp4"
        base_nvenc = [
            "ffmpeg", "-y", "-i", str(src),
            "-vf", f"{u_scale},format=p010le",
            "-c:v", "av1_nvenc", "-pix_fmt", "p010le", "-preset", "p7",
        ]
        tail_nvenc = [
            "-rc", "vbr", "-cq", "28", "-b:v", "0",
            "-spatial-aq", "1", "-aq-strength", "2",
            "-extra_sei", "0", "-g", "60", "-an", "-movflags", "+faststart",
            str(out_av1),
        ]
        try:
            subprocess.run(base_nvenc + ["-tune", "uhq"] + tail_nvenc, check=True)
        except subprocess.CalledProcessError:
            subprocess.run(base_nvenc + tail_nvenc, check=True)
        outputs["av1"] = out_av1
    elif encode_av1:
        out_av1 = out_dir / f"{slug}_av1_10bit.mp4"
        subprocess.run(
            [
                "ffmpeg", "-y", "-i", str(src),
                "-vf", u_scale,
                "-c:v", "libsvtav1", "-preset", "5", "-crf", "28",
                "-pix_fmt", "yuv420p10le", "-g", "60",
                "-svtav1-params", f"tune=0:film-grain={film_grain}",
                "-an", "-movflags", "+faststart",
                str(out_av1),
            ],
            check=True,
        )
        outputs["av1"] = out_av1

    return outputs


def upload_to_r2(files: list[tuple[Path, str, str]]) -> dict[str, str]:
    import boto3

    endpoint = os.environ["R2_ENDPOINT_URL"]
    bucket = os.environ["R2_BUCKET"]
    public_base = os.environ["R2_PUBLIC_BASE_URL"].rstrip("/")

    s3 = boto3.client(
        "s3",
        endpoint_url=endpoint,
        aws_access_key_id=os.environ["R2_ACCESS_KEY_ID"],
        aws_secret_access_key=os.environ["R2_SECRET_ACCESS_KEY"],
        region_name="auto",
    )

    urls: dict[str, str] = {}
    for local_path, key, content_type in files:
        s3.upload_file(
            str(local_path),
            bucket,
            key,
            ExtraArgs={"ContentType": content_type, "CacheControl": "public, max-age=31536000"},
        )
        urls[key] = f"{public_base}/{key}"
    return urls


def upsert_supabase_pack(record: dict) -> None:
    import requests

    url = os.environ["SUPABASE_URL"].rstrip("/")
    service_key = os.environ["SUPABASE_SERVICE_ROLE_KEY"]
    resp = requests.post(
        f"{url}/rest/v1/setup_packs?on_conflict=slug",
        headers={
            "apikey": service_key,
            "Authorization": f"Bearer {service_key}",
            "Content-Type": "application/json",
            "Prefer": "resolution=merge-duplicates,return=representation",
        },
        json=record,
        timeout=20,
    )
    resp.raise_for_status()


def main() -> int:
    load_dotenv()

    parser = argparse.ArgumentParser(
        description="Publish dual-tier Drop Setup Packs (1080p Balanced + 1440p/4K60 Ultra + optional AV1/HEVC 10-bit) to R2 + Supabase."
    )
    parser.add_argument("--video", required=True, help="Source 16:9 video file path")
    parser.add_argument("--slug", required=True, help="Unique pack slug (e.g. solitude)")
    parser.add_argument("--edition", required=True, help="Edition label (e.g. 'EDITION 07')")
    parser.add_argument("--title", required=True, help="Display title")
    parser.add_argument("--subtitle", default="", help="Optional pack subtitle")
    parser.add_argument("--skin", required=True, choices=["mono", "play"], help="Primary widget skin")
    parser.add_argument("--tags", default="", help="Comma-separated tags (e.g. Focus,Minimal)")
    parser.add_argument("--quotes", action="append", default=[], help="Motivational quote (repeatable)")
    parser.add_argument("--accent", default="#FFFFFF", help="Hex accent color (e.g. #D2F345)")
    parser.add_argument("--featured", action="store_true", help="Mark as featured hero pack")
    parser.add_argument("--ultra-res", choices=["1440p", "4k"], default="1440p", help="Ultra tier max resolution (default: 1440p)")
    parser.add_argument("--hevc10", action="store_true", help="Also encode optional 10-bit HEVC (hvc1) tier")
    parser.add_argument("--av1", action="store_true", help="Also encode optional 10-bit AV1 tier via libsvtav1")
    parser.add_argument("--av1-hw", action="store_true", help="Also encode optional 10-bit AV1 tier via av1_nvenc hardware")
    parser.add_argument("--film-grain", type=int, default=4, help="SVT-AV1 film-grain synthesis level (default: 4)")
    parser.add_argument("--local-out", default=None, help="Write encoded outputs + manifest JSON locally without uploading")
    parser.add_argument("--dry-run", action="store_true", help="Validate & print payload without uploading")
    args = parser.parse_args()

    src_video = Path(args.video)
    if not src_video.is_file():
        raise FileNotFoundError(f"Source video not found: {src_video}")

    tags = [t.strip() for t in args.tags.split(",") if t.strip()]
    want_av1 = args.av1 or args.av1_hw

    with tempfile.TemporaryDirectory(prefix="drop_pack_") as tmp:
        tmp_dir = Path(args.local_out) if args.local_out else Path(tmp)
        if args.local_out:
            tmp_dir.mkdir(parents=True, exist_ok=True)

        if shutil.which("ffmpeg") and (not args.dry_run or args.local_out):
            outputs = run_ffmpeg_transcode(
                src_video,
                tmp_dir,
                args.slug,
                args.ultra_res,
                args.hevc10,
                args.av1,
                args.av1_hw,
                args.film_grain,
            )
            size_mb = round(outputs["balanced"].stat().st_size / (1024 * 1024), 2)
            ultra_mb = round(outputs["ultra"].stat().st_size / (1024 * 1024), 2)
            video_sha = sha256_file(outputs["balanced"])
            ultra_sha = sha256_file(outputs["ultra"])
        elif args.dry_run:
            if args.av1 and not ffmpeg_has_encoder("libsvtav1"):
                print("[DRY-RUN WARN] libsvtav1 is not compiled in local ffmpeg; AV1 payload simulated only.")
            if args.av1_hw and not ffmpeg_has_encoder("av1_nvenc"):
                print("[DRY-RUN WARN] av1_nvenc is not available in local ffmpeg; AV1 HW payload simulated only.")
            outputs = {
                "balanced": src_video,
                "ultra": src_video,
                "poster": tmp_dir / f"{args.slug}_poster.webp",
                "preview": tmp_dir / f"{args.slug}_preview.mp4",
            }
            if args.hevc10:
                outputs["hevc10"] = src_video
            if want_av1:
                outputs["av1"] = src_video
            size_mb = round(src_video.stat().st_size / (1024 * 1024), 2)
            ultra_mb = size_mb
            video_sha = sha256_file(src_video)
            ultra_sha = video_sha
        else:
            raise RuntimeError("ffmpeg is required on PATH to encode setup packs.")

        balanced_key = f"packs/{args.slug}/{args.slug}_1080p.mp4"
        ultra_key = f"packs/{args.slug}/{args.slug}_ultra_{args.ultra_res}60.mp4"
        poster_key = f"packs/{args.slug}/{args.slug}_poster.webp"
        preview_key = f"packs/{args.slug}/{args.slug}_preview.mp4"
        hevc_key = f"packs/{args.slug}/{args.slug}_hevc10.mp4"
        av1_key = f"packs/{args.slug}/{args.slug}_av1_10bit.mp4"

        if args.dry_run or args.local_out:
            public_base = os.getenv("R2_PUBLIC_BASE_URL", "https://cdn.drop.app").rstrip("/")
            urls = {
                balanced_key: f"{public_base}/{balanced_key}",
                ultra_key: f"{public_base}/{ultra_key}",
                poster_key: f"{public_base}/{poster_key}",
                preview_key: f"{public_base}/{preview_key}",
            }
            if args.hevc10:
                urls[hevc_key] = f"{public_base}/{hevc_key}"
            if want_av1:
                urls[av1_key] = f"{public_base}/{av1_key}"
        else:
            upload_items = [
                (outputs["balanced"], balanced_key, "video/mp4"),
                (outputs["ultra"], ultra_key, "video/mp4"),
                (outputs["poster"], poster_key, "image/webp"),
                (outputs["preview"], preview_key, "video/mp4"),
            ]
            if args.hevc10 and "hevc10" in outputs:
                upload_items.append((outputs["hevc10"], hevc_key, "video/mp4"))
            if want_av1 and "av1" in outputs:
                upload_items.append((outputs["av1"], av1_key, "video/mp4"))
            urls = upload_to_r2(upload_items)

        record = {
            "slug": args.slug,
            "edition_code": args.edition,
            "title": args.title,
            "subtitle": args.subtitle,
            "skin": args.skin,
            "tags": tags,
            "pc_video_url": urls[balanced_key],
            "pc_video_ultra_url": urls[ultra_key],
            "pc_video_hevc10_url": urls.get(hevc_key),
            "pc_video_av1_url": urls.get(av1_key),
            "pc_preview_url": urls[preview_key],
            "pc_poster_url": urls[poster_key],
            "pc_resolution": args.ultra_res.upper(),
            "pc_fps": 60,
            "pc_file_size_mb": size_mb,
            "accent_hex": args.accent,
            "quotes": args.quotes,
            "is_featured": args.featured,
            "status": "published",
        }

        if args.local_out:
            meta_file = tmp_dir / f"{args.slug}_pack.json"
            meta_file.write_text(
                json.dumps(
                    {
                        "balanced_sha256": video_sha,
                        "ultra_sha256": ultra_sha,
                        "ultra_size_mb": ultra_mb,
                        "record": record,
                    },
                    indent=2,
                ),
                encoding="utf-8",
            )
            print(f"[LOCAL-OUT] Staged pack files & metadata in {tmp_dir}")
            return 0

        if args.dry_run:
            print("[DRY-RUN] Dual-Tier Setup Pack Record:")
            print(
                json.dumps(
                    {
                        "balanced_sha256": video_sha,
                        "ultra_sha256": ultra_sha,
                        "ultra_size_mb": ultra_mb,
                        "record": record,
                    },
                    indent=2,
                )
            )
            return 0

        upsert_supabase_pack(record)
        print(
            f"Published dual-tier pack '{args.slug}' (1080p={size_mb} MB, {args.ultra_res}={ultra_mb} MB)"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
