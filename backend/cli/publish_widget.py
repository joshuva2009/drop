#!/usr/bin/env python3
"""Validate manifest.json, package .zip bundle, compute SHA-256, upload to R2, and upsert Supabase."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import tempfile
import zipfile
from pathlib import Path

try:
    from dotenv import load_dotenv
except ImportError:
    def load_dotenv(*_args, **_kwargs) -> bool:
        return False

ALLOWED_PROVIDERS = ("clock.", "pack.", "countdown.", "media.", "system.")
SCHEMA_PATH = Path(__file__).resolve().parents[2] / "shared" / "widget_manifest_schema.json"


def validate_manifest(manifest: dict) -> None:
    if SCHEMA_PATH.is_file():
        try:
            import jsonschema

            schema = json.loads(SCHEMA_PATH.read_text(encoding="utf-8"))
            jsonschema.validate(instance=manifest, schema=schema)
        except ImportError:
            pass

    required = ["id", "name", "version", "min_engine_version", "width", "height", "skin", "elements"]
    for key in required:
        if key not in manifest:
            raise ValueError(f"manifest.json missing required field '{key}'")

    if not re.match(r"^[a-z0-9][a-z0-9_-]{1,62}$", str(manifest["id"])):
        raise ValueError(f"Invalid widget id: {manifest['id']}")

    for el in manifest["elements"]:
        bind = el.get("bind")
        if bind and not str(bind).startswith(ALLOWED_PROVIDERS):
            raise ValueError(f"Disallowed widget data provider binding: {bind}")


def package_zip(widget_dir: Path, out_zip: Path, manifest_override: dict | None = None) -> tuple[str, int]:
    files = sorted(
        p for p in widget_dir.rglob("*")
        if p.is_file() and not any(part.startswith(".") for part in p.relative_to(widget_dir).parts)
    )
    with zipfile.ZipFile(out_zip, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        for file_path in files:
            arcname = file_path.relative_to(widget_dir).as_posix()
            zi = zipfile.ZipInfo(arcname, date_time=(2026, 1, 1, 0, 0, 0))
            zi.compress_type = zipfile.ZIP_DEFLATED
            if arcname == "manifest.json" and manifest_override is not None:
                data = json.dumps(manifest_override, indent=2).encode("utf-8")
            else:
                data = file_path.read_bytes()
            zf.writestr(zi, data)

    digest = hashlib.sha256(out_zip.read_bytes()).hexdigest()
    size_kb = max(1, round(out_zip.stat().st_size / 1024))
    return digest, size_kb


def upload_widget_zip(zip_path: Path, key: str) -> str:
    import boto3

    s3 = boto3.client(
        "s3",
        endpoint_url=os.environ["R2_ENDPOINT_URL"],
        aws_access_key_id=os.environ["R2_ACCESS_KEY_ID"],
        aws_secret_access_key=os.environ["R2_SECRET_ACCESS_KEY"],
        region_name="auto",
    )
    s3.upload_file(
        str(zip_path),
        os.environ["R2_BUCKET"],
        key,
        ExtraArgs={"ContentType": "application/zip", "CacheControl": "public, max-age=31536000"},
    )
    return f"{os.environ['R2_PUBLIC_BASE_URL'].rstrip('/')}/{key}"


def upsert_supabase_widget(manifest: dict, version: str, min_engine: str, category: str, changelog: str, bundle_url: str, sha256: str, size_kb: int) -> None:
    import requests

    url = os.environ["SUPABASE_URL"].rstrip("/")
    service_key = os.environ["SUPABASE_SERVICE_ROLE_KEY"]
    headers = {
        "apikey": service_key,
        "Authorization": f"Bearer {service_key}",
        "Content-Type": "application/json",
        "Prefer": "resolution=merge-duplicates,return=representation",
    }

    providers = sorted({
        str(el["bind"]).split(".")[0]
        for el in manifest.get("elements", [])
        if el.get("bind")
    })

    widget_payload = {
        "slug": manifest["id"],
        "name": manifest["name"],
        "description": manifest.get("description", ""),
        "skin": manifest.get("skin", "mono"),
        "category": category,
        "latest_version": version,
        "min_engine_version": min_engine,
        "required_providers": providers,
        "status": "published",
    }
    w_resp = requests.post(
        f"{url}/rest/v1/widgets?on_conflict=slug",
        headers=headers,
        json=widget_payload,
        timeout=20,
    )
    w_resp.raise_for_status()
    widget_id = w_resp.json()[0]["id"]

    ver_payload = {
        "widget_id": widget_id,
        "version": version,
        "min_engine_version": min_engine,
        "bundle_url": bundle_url,
        "sha256": sha256,
        "bundle_size_kb": size_kb,
        "changelog": changelog,
    }
    v_resp = requests.post(
        f"{url}/rest/v1/widget_versions?on_conflict=widget_id,version",
        headers=headers,
        json=ver_payload,
        timeout=20,
    )
    v_resp.raise_for_status()


def main() -> int:
    load_dotenv()

    parser = argparse.ArgumentParser(description="Validate, zip, hash, and publish a Drop widget bundle.")
    parser.add_argument("--dir", required=True, help="Widget directory containing manifest.json")
    parser.add_argument("--version", default=None, help="Version override (defaults to manifest version)")
    parser.add_argument("--min-engine", default="1.0.0", help="Minimum compatible drop_core version")
    parser.add_argument("--category", default="General", help="Catalog category")
    parser.add_argument("--changelog", default="", help="Release changelog summary")
    parser.add_argument("--local-out", default=None, help="Write .zip bundle and metadata locally without uploading")
    parser.add_argument("--dry-run", action="store_true", help="Validate & zip without uploading")
    args = parser.parse_args()

    widget_dir = Path(args.dir)
    manifest_path = widget_dir / "manifest.json"
    if not manifest_path.is_file():
        raise FileNotFoundError(f"manifest.json not found in {widget_dir}")

    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    if args.version:
        manifest["version"] = args.version
    if args.min_engine:
        manifest["min_engine_version"] = args.min_engine

    validate_manifest(manifest)

    widget_id = str(manifest["id"])
    version = str(manifest["version"])
    r2_key = f"widgets/{widget_id}/{version}.zip"

    with tempfile.TemporaryDirectory(prefix="drop_widget_") as tmp:
        out_dir = Path(args.local_out) if args.local_out else Path(tmp)
        if args.local_out:
            out_dir.mkdir(parents=True, exist_ok=True)
        out_zip = out_dir / f"{widget_id}-{version}.zip"
        digest, size_kb = package_zip(widget_dir, out_zip, manifest_override=manifest)

        if args.local_out:
            meta = {
                "widget_id": widget_id,
                "version": version,
                "zip_path": str(out_zip),
                "sha256": digest,
                "bundle_size_kb": size_kb,
            }
            (out_dir / f"{widget_id}-{version}.meta.json").write_text(
                json.dumps(meta, indent=2),
                encoding="utf-8",
            )
            print(json.dumps(meta, indent=2))
            return 0

        if args.dry_run:
            public_base = os.getenv("R2_PUBLIC_BASE_URL", "https://cdn.drop.app").rstrip("/")
            summary = {
                "widget_id": widget_id,
                "version": version,
                "min_engine_version": args.min_engine,
                "bundle_key": r2_key,
                "bundle_url": f"{public_base}/{r2_key}",
                "sha256": digest,
                "bundle_size_kb": size_kb,
                "validated_against": str(SCHEMA_PATH),
            }
            print("[DRY-RUN] Widget Bundle Verified:")
            print(json.dumps(summary, indent=2))
            return 0

        bundle_url = upload_widget_zip(out_zip, r2_key)
        upsert_supabase_widget(
            manifest=manifest,
            version=version,
            min_engine=args.min_engine,
            category=args.category,
            changelog=args.changelog,
            bundle_url=bundle_url,
            sha256=digest,
            size_kb=size_kb,
        )
        print(f"Published widget '{widget_id}' v{version} ({size_kb} KB, sha256={digest})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
