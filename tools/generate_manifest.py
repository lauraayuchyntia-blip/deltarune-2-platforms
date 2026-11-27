#!/usr/bin/env python3
"""
generate_manifest.py — Deltarune Battle Simulator
Scan folder assets/, hitung SHA256 + byte size setiap file,
lalu generate:
  - assets/manifest.json  : daftar semua aset dengan hash & ukuran
  - assets/version.json   : versi manifest + placeholder APK URL

Jalankan dari root repo:
    python3 tools/generate_manifest.py

Atau dengan opsi:
    python3 tools/generate_manifest.py --assets-dir assets --pretty
    python3 tools/generate_manifest.py --dry-run
"""

import argparse
import hashlib
import json
import os
import sys
import time
from pathlib import Path
from datetime import datetime, timezone


# ─────────────────────────────────────────────────────────────
# Konfigurasi
# ─────────────────────────────────────────────────────────────

ASSETS_DIR        = "assets"
MANIFEST_PATH     = "assets/manifest.json"
VERSION_PATH      = "assets/version.json"
GITHUB_RAW_BASE   = "https://raw.githubusercontent.com/lauraayuchyntia-blip/deltarune-battle-sim/main"

# File / folder yang dikecualikan dari manifest
EXCLUDE_FILENAMES = {
    "manifest.json",
    "version.json",
    ".gitkeep",
    ".gitignore",
    ".DS_Store",
    "Thumbs.db",
}

# Ekstensi yang dimasukkan ke manifest (whitelist)
INCLUDE_EXTENSIONS = {
    ".ogg", ".wav", ".mp3",        # audio
    ".png", ".jpg", ".jpeg",       # gambar
    ".webp", ".gif",               # gambar animasi
    ".json",                       # data
    ".bin",                        # data biner
    ".ttf", ".otf", ".woff2",      # font
}


# ─────────────────────────────────────────────────────────────
# Helper: SHA256 file
# ─────────────────────────────────────────────────────────────

def sha256_file(path: Path, chunk_size: int = 65536) -> str:
    """Hitung SHA256 hash dari sebuah file."""
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while True:
            chunk = f.read(chunk_size)
            if not chunk:
                break
            h.update(chunk)
    return h.hexdigest()


# ─────────────────────────────────────────────────────────────
# Helper: scan folder
# ─────────────────────────────────────────────────────────────

def scan_assets(assets_dir: Path) -> list[dict]:
    """
    Scan assets_dir secara rekursif, kembalikan list dict:
    {
        "path"        : "audio/music/battle.ogg",   # relatif ke assets/
        "url"         : "https://raw.github.../...",
        "sha256"      : "abc123...",
        "size_bytes"  : 1234567,
        "category"    : "audio",                    # subfolder level 1
        "ext"         : ".ogg",
    }
    """
    entries = []
    for filepath in sorted(assets_dir.rglob("*")):
        if not filepath.is_file():
            continue

        # Kecualikan nama file tertentu
        if filepath.name in EXCLUDE_FILENAMES:
            continue

        # Hanya sertakan ekstensi yang diizinkan
        ext = filepath.suffix.lower()
        if ext not in INCLUDE_EXTENSIONS:
            continue

        rel_path = filepath.relative_to(assets_dir)
        rel_path_str = rel_path.as_posix()

        # Kategori = bagian pertama path relatif (audio, sprites, data, dll)
        parts = rel_path.parts
        category = parts[0] if len(parts) > 1 else "root"

        url = f"{GITHUB_RAW_BASE}/{ASSETS_DIR}/{rel_path_str}"

        sha = sha256_file(filepath)
        size = filepath.stat().st_size

        entries.append({
            "path"       : rel_path_str,
            "url"        : url,
            "sha256"     : sha,
            "size_bytes" : size,
            "category"   : category,
            "ext"        : ext,
        })

    return entries


# ─────────────────────────────────────────────────────────────
# Generate manifest.json
# ─────────────────────────────────────────────────────────────

def build_manifest(entries: list[dict], generated_at: str) -> dict:
    """
    Buat struktur manifest.json.
    """
    total_size = sum(e["size_bytes"] for e in entries)

    # Kelompokkan per kategori untuk statistik
    categories: dict[str, list] = {}
    for e in entries:
        cat = e["category"]
        categories.setdefault(cat, []).append(e)

    category_stats = {
        cat: {
            "count"      : len(files),
            "total_bytes": sum(f["size_bytes"] for f in files),
        }
        for cat, files in categories.items()
    }

    return {
        "schema_version"  : "1.0.0",
        "generated_at"    : generated_at,
        "total_files"     : len(entries),
        "total_size_bytes": total_size,
        "categories"      : category_stats,
        "files"           : entries,
    }


# ─────────────────────────────────────────────────────────────
# Generate version.json
# ─────────────────────────────────────────────────────────────

def build_version(manifest: dict, generated_at: str, apk_url: str = "") -> dict:
    """
    Buat struktur version.json.
    APK URL diisi oleh job CI/CD setelah release.
    """
    # Hitung hash dari seluruh manifest sebagai "manifest version"
    manifest_bytes = json.dumps(manifest, sort_keys=True).encode("utf-8")
    manifest_hash  = hashlib.sha256(manifest_bytes).hexdigest()[:16]

    return {
        "schema_version"  : "1.0.0",
        "generated_at"    : generated_at,
        "manifest_hash"   : manifest_hash,
        "manifest_url"    : f"{GITHUB_RAW_BASE}/{ASSETS_DIR}/manifest.json",
        "apk_url"         : apk_url,  # diisi oleh CI job 3
        "apk_version"     : "",       # diisi oleh CI job 3
        "web_url"         : "https://lauraayuchyntia-blip.github.io/deltarune-battle-sim/",
        "changelog"       : [],       # opsional, diisi manual
    }


# ─────────────────────────────────────────────────────────────
# Main
# ─────────────────────────────────────────────────────────────

def main():
    parser = argparse.ArgumentParser(
        description="Generate manifest.json + version.json dari folder assets/"
    )
    parser.add_argument(
        "--assets-dir",
        default=ASSETS_DIR,
        help=f"Path folder aset (default: {ASSETS_DIR})",
    )
    parser.add_argument(
        "--manifest-out",
        default=MANIFEST_PATH,
        help=f"Output manifest (default: {MANIFEST_PATH})",
    )
    parser.add_argument(
        "--version-out",
        default=VERSION_PATH,
        help=f"Output version (default: {VERSION_PATH})",
    )
    parser.add_argument(
        "--apk-url",
        default="",
        help="URL download APK (opsional, biasanya diisi oleh CI)",
    )
    parser.add_argument(
        "--apk-version",
        default="",
        help="Versi APK (opsional, biasanya diisi oleh CI)",
    )
    parser.add_argument(
        "--pretty",
        action="store_true",
        default=True,
        help="Output JSON dengan indentasi (default: true)",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Print ke stdout, jangan tulis file",
    )
    parser.add_argument(
        "--ci",
        action="store_true",
        help="Mode CI: sedikit lebih verbose, error jadi exit code 1",
    )

    args = parser.parse_args()

    # Resolve path
    repo_root  = Path(__file__).parent.parent.resolve()
    assets_dir = (repo_root / args.assets_dir).resolve()

    if not assets_dir.is_dir():
        print(f"[ERROR] Assets dir tidak ditemukan: {assets_dir}", file=sys.stderr)
        sys.exit(1)

    generated_at = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

    # ── Scan ──
    print(f"[INFO] Scan: {assets_dir}")
    t0      = time.monotonic()
    entries = scan_assets(assets_dir)
    elapsed = time.monotonic() - t0

    if not entries:
        print("[WARN] Tidak ada file aset ditemukan!", file=sys.stderr)
        if args.ci:
            sys.exit(1)

    total_mb = sum(e["size_bytes"] for e in entries) / (1024 * 1024)
    print(
        f"[INFO] Ditemukan {len(entries)} file "
        f"({total_mb:.2f} MB) dalam {elapsed:.2f}s"
    )

    # Tampilkan ringkasan per kategori
    cats: dict[str, int] = {}
    for e in entries:
        cats[e["category"]] = cats.get(e["category"], 0) + 1
    for cat, count in sorted(cats.items()):
        print(f"       • {cat}: {count} file")

    # ── Build manifest ──
    manifest = build_manifest(entries, generated_at)

    # ── Build version ──
    version = build_version(manifest, generated_at, args.apk_url)
    if args.apk_version:
        version["apk_version"] = args.apk_version

    indent = 2 if args.pretty else None

    if args.dry_run:
        print("\n─── manifest.json ───")
        print(json.dumps(manifest, indent=indent))
        print("\n─── version.json ───")
        print(json.dumps(version, indent=indent))
        return

    # ── Tulis file ──
    manifest_out = (repo_root / args.manifest_out).resolve()
    version_out  = (repo_root / args.version_out).resolve()

    manifest_out.parent.mkdir(parents=True, exist_ok=True)
    version_out.parent.mkdir(parents=True, exist_ok=True)

    with open(manifest_out, "w", encoding="utf-8") as f:
        json.dump(manifest, f, indent=indent, ensure_ascii=False)
        f.write("\n")

    with open(version_out, "w", encoding="utf-8") as f:
        json.dump(version, f, indent=indent, ensure_ascii=False)
        f.write("\n")

    print(f"[OK]   Manifest → {manifest_out.relative_to(repo_root)}")
    print(f"[OK]   Version  → {version_out.relative_to(repo_root)}")
    print("[DONE] Selesai.")


if __name__ == "__main__":
    main()
