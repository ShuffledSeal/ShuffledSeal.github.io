#!/usr/bin/env python3
"""Offline public-data/privacy regression checks; never print private input values.

Run from source/:
    python3 tools/audit_privacy.py [dist ...]
    RETRO_TEST_DEVICE_CSV=/private/input.csv python3 tools/audit_privacy.py dist

The source tree and packed artwork are always audited. Optional arguments add
built/live project directories. Private inputs are read only from explicit paths.
"""
from __future__ import annotations

import argparse
import csv
import io
import json
import os
import re
import sys
from pathlib import Path

SOURCE = Path(__file__).resolve().parents[1]
PROJECT = SOURCE.parent
ART = PROJECT / "art"
EXCLUDED = {".git", ".cache", "private", "target", "dist", "__pycache__"}
TEXT_SUFFIXES = {".html", ".css", ".js", ".json", ".md", ".rs", ".py", ".sh", ".toml", ".lock", ".txt", ".svg", ".gitignore"}
PRIVATE_ABSOLUTE = re.compile("/(?:" + "|".join(["home", "Users", "mnt", "media", "Volumes"]) + ")/")
PRIVATE_JSON_KEYS = {
    "absence_evidence", "present_work_ids", "device_entry_id", "original_filename",
    "relative_path", "owned_elsewhere", "work_states", "taste_anchors", "app_id",
    "playtime_minutes", "source_device_sha256",
}


def files_under(path: Path):
    if path.is_file():
        yield path
        return
    for file in path.rglob("*"):
        if not file.is_file() or EXCLUDED.intersection(file.relative_to(path).parts):
            continue
        yield file


def walk_keys(value):
    if isinstance(value, dict):
        for key, child in value.items():
            yield key
            yield from walk_keys(child)
    elif isinstance(value, list):
        for child in value:
            yield from walk_keys(child)


def private_pattern(csv_path: Path | None):
    if not csv_path:
        return None, None
    raw = csv_path.read_bytes()
    rows = list(csv.DictReader(io.StringIO(raw.decode("utf-8-sig"))))
    terms = set()
    for row in rows:
        for field in ("relative_path", "filename"):
            value = row.get(field, "")
            if len(value) >= 6:
                terms.add(value.encode("utf-8"))
    # One combined regex avoids printing or repeatedly hashing private values.
    pattern = re.compile(b"|".join(sorted((re.escape(term) for term in terms), key=len, reverse=True))) if terms else None
    return raw, pattern


def check_public_json(path: Path, errors: list[str]):
    data = json.loads(path.read_text(encoding="utf-8"))
    if path.name == "retro-catalogue.json":
        works = data["works"]
        discovery = data["discovery_pool"]
        eligible = sorted(work["id"] for work in works if work["recommendation_eligible"] and work["kind"] == "game")
        discovery_ids = [item["work_id"] for item in discovery]
        if not set(discovery_ids) <= set(eligible) or len(discovery_ids) != len(set(discovery_ids)):
            errors.append(f"{path}: Discover must be a unique generic eligible-game subset")
        if PRIVATE_JSON_KEYS.intersection(set(walk_keys(data))):
            errors.append(f"{path}: private/personal field entered public catalogue")
    elif path.name == "preference-baseline.json":
        if data.get("anchors") != []:
            errors.append(f"{path}: public baseline must use neutral empty anchors")
    elif path.name == "demo.json":
        if data.get("synthetic") is not True or data.get("anonymised") is not True:
            errors.append(f"{path}: demo must remain explicitly synthetic")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="*", type=Path)
    args = parser.parse_args()
    roots = [path.resolve() for path in [SOURCE, ART, *args.paths]]
    files = list(dict.fromkeys(file for root in roots for file in files_under(root)))
    errors: list[str] = []
    csv_path = Path(os.environ["RETRO_TEST_DEVICE_CSV"]) if os.environ.get("RETRO_TEST_DEVICE_CSV") else None
    raw_private, pattern = private_pattern(csv_path)

    for file in files:
        rel = file.relative_to(PROJECT) if file.is_relative_to(PROJECT) else file
        if file.suffix.lower() == ".csv" and not file.is_relative_to(SOURCE / "tests" / "fixtures"):
            errors.append(f"{rel}: unexpected public CSV")
            continue
        if file.name in {"device-library.json", "steam-library.json", "device-resolution.json"}:
            errors.append(f"{rel}: private inventory-shaped file entered public tree")
            continue
        data = file.read_bytes()
        if file.suffix.lower() in TEXT_SUFFIXES or file.name == ".gitignore":
            text = data.decode("utf-8")
            # Public HTTPS media URLs legitimately use similar path segments;
            # evaluate non-URL text for filesystem paths separately.
            non_urls = re.sub(r"https?://[^\s\"'<>]+", "", text)
            if PRIVATE_ABSOLUTE.search(non_urls):
                errors.append(f"{rel}: private absolute path pattern")
            for match in re.finditer(re.escape("mtp:" + "/") + r"[^\s'\"]+", text):
                if match.group(0) != "mtp:/your-private-device-root":
                    errors.append(f"{rel}: non-generic MTP device location")
            if ("Steam-" + "derived") in text or ("Steam-backed " + "roguelite") in text:
                errors.append(f"{rel}: person-derived baseline language remains")
        if file.name in {"retro-catalogue.json", "preference-baseline.json", "demo.json"}:
            check_public_json(file, errors)
        if raw_private and raw_private in data:
            errors.append(f"{rel}: complete private CSV entered public file")
        if pattern and pattern.search(data):
            errors.append(f"{rel}: supplied local filename/path entered public file")
        if file.suffix == ".html":
            text = data.decode("utf-8")
            if "http-equiv=\"Content-Security-Policy\"" not in text or "connect-src 'self'" not in text:
                errors.append(f"{rel}: missing restrictive CSP")
            if re.search(r"<(?:script|img|iframe|source|link)\b[^>]+(?:src|href)=[\"']https?://", text, re.I):
                errors.append(f"{rel}: automatic external resource")

    if errors:
        print("Privacy audit failed (private values suppressed):", file=sys.stderr)
        for error in errors:
            print(f"- {error}", file=sys.stderr)
        return 1
    print(f"PASS privacy audit: {len(files)} public files; neutral data, generic discovery, CSP and no private-path patterns")
    if csv_path:
        print("PASS privacy audit: explicit local CSV comparisons passed without logging imported values")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
