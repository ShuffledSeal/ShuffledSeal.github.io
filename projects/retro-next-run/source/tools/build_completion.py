#!/usr/bin/env python3
"""Merge source-reviewed public works and optionally fetch their credited artwork.

This pipeline has no private-input option. It is deliberately explicit:
    python3 tools/build_completion.py --fetch-art

Without --fetch-art it verifies existing packed additions. New artwork is decoded,
bounded, converted to WebP locally, and appended to the existing pack format.
"""
from __future__ import annotations

import argparse
import hashlib
import io
import json
import re
import urllib.request
from collections import Counter
from pathlib import Path

from completion_curation import ART_UPDATES, COMPLETION_WORKS

ROOT = Path(__file__).resolve().parents[1]
ART = ROOT.parent / "art"
CATALOGUE = ROOT / "data/retro-catalogue.json"
HASHES = ROOT / "tools/completion_art_hashes.json"
MAX_PACK_BYTES = 1_600_000
MAX_DOWNLOAD_BYTES = 20 * 1024 * 1024
FIELDS = ["title", "kind", "series", "aliases", "genres", "mechanics", "description", "session_fit", "included_work_ids", "requirements"]


def dump(path: Path, value) -> None:
    path.write_text(json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=True) + "\n", encoding="utf-8")


def source_id(work_id: str) -> str:
    return "completion-" + work_id


def public_work(spec: dict) -> dict:
    source = source_id(spec["id"])
    requirements = spec.get("requirements")
    return {
        "id": spec["id"],
        "title": spec["title"],
        "kind": "game",
        "series": spec.get("series"),
        "aliases": spec.get("aliases", []),
        "releases": [{
            "platform": spec["platform"],
            "year": spec["year"],
            "title": spec.get("release_title", spec["title"]),
            "source_ids": [source, *spec.get("release_sources", [])],
            "confidence": spec.get("release_confidence", "medium"),
        }],
        "genres": sorted(spec["genres"]),
        "mechanics": sorted(spec["mechanics"]),
        "description": spec["description"],
        "session_fit": {
            "session": spec["session"],
            "interruption_tolerance": spec["interruption"],
            "handheld_fit": spec["handheld"],
            "note": spec["fit_note"],
        },
        "included_work_ids": [],
        "recommendation_eligible": True,
        "confidence": spec.get("confidence", "medium"),
        "provenance": [{
            "source_id": source,
            "fields": [field for field in FIELDS if field != "requirements" or requirements],
            "confidence": spec.get("confidence", "medium"),
        }],
        "artwork": {"kind": "local-gallery", "uri": "./art/index.json#" + spec["id"]},
        **({"requirements": requirements} if requirements else {}),
    }


def gallery_entry(spec: dict) -> dict:
    entry = {
        "limited": True,
        "wiki": spec["project"],
        "wiki_label": spec.get("link_label", "Project & release notes"),
    }
    for source, target in [("creator", "studio"), ("publisher", "publisher"), ("players", "players"), ("coop", "coop"), ("about", "about"), ("tip", "tip"), ("note", "note"), ("video", "video")]:
        if spec.get(source) is not None:
            entry[target] = spec[source]
    return entry


def source_record(spec: dict) -> dict:
    return {
        "type": "original-editorial",
        "revision": "2026-12-28.complete.1",
        "url": spec["project"],
        "license": "CC-BY-SA-4.0 for original editorial text only; factual metadata and artwork remain with their respective owners",
        "notes": "Source-reviewed public project metadata. Additional references: " + " | ".join(spec.get("references", [])),
    }


def download(url: str) -> bytes:
    cache = ROOT / ".cache" / "completion-art"
    cached = cache / (hashlib.sha256(url.encode()).hexdigest() + ".image")
    if cached.is_file():
        return cached.read_bytes()
    request = urllib.request.Request(url, headers={"User-Agent": "RetroNextRun public-metadata artwork build"})
    with urllib.request.urlopen(request, timeout=60) as response:
        data = response.read(MAX_DOWNLOAD_BYTES + 1)
    if len(data) > MAX_DOWNLOAD_BYTES:
        raise ValueError("Artwork exceeds the build-time size limit")
    cache.mkdir(parents=True, exist_ok=True)
    cached.write_bytes(data)
    return data


def convert_art(data: bytes, kind: str) -> tuple[bytes, int, int]:
    from PIL import Image

    with Image.open(io.BytesIO(data)) as image:
        image.load()
        if not image.width or not image.height:
            raise ValueError("Artwork has empty dimensions")
        if image.mode not in {"RGB", "RGBA"}:
            image = image.convert("RGBA" if "transparency" in image.info else "RGB")
        bounds = (700, 900) if kind.endswith("cover") else (960, 720)
        image.thumbnail(bounds, Image.Resampling.LANCZOS)
        output = io.BytesIO()
        # Small pixel images remain lossless; larger source images are bounded WebP.
        lossless = image.width <= 400 and image.height <= 400
        image.save(output, format="WEBP", lossless=lossless, quality=88, method=6)
        return output.getvalue(), image.width, image.height


def pack_name(kind: str, part: int) -> str:
    return f"{kind}{part}.bin"


def next_pack(packs: dict[str, bytearray], kind: str, size: int) -> tuple[str, int]:
    numbers = sorted(int(re.search(r"(\d+)", name).group(1)) for name in packs if name.startswith(kind))
    candidates = [pack_name(kind, number) for number in numbers]
    if candidates and len(packs[candidates[-1]]) + size <= MAX_PACK_BYTES:
        name = candidates[-1]
        return name, len(packs[name])
    name = pack_name(kind, (numbers[-1] + 1) if numbers else 0)
    packs[name] = bytearray()
    return name, 0


def markdown(specs: list[dict], catalogue: dict) -> str:
    counts = Counter(spec.get("requirements", {}).get("project_type", "game") for spec in specs)
    lines = [
        "# Completion and Discover collection sources",
        "",
        "This generated public register contains generally relevant game/mod metadata only. It has no inventory, ownership, absence, personal path or preference evidence. Artwork URLs and packed locations are in `art/credits.json` and `art/index.json`. No ROM, mod binary, prepatched image or automatic download is bundled.",
        "",
        f"Works: **{len(specs)}** ({counts.get('mod', 0)} Doom mods; {counts.get('rom-hack', 0)} GBA ROM hacks; {counts.get('game', 0)} other games). Editorial Discover selections: **{sum(bool(spec.get('discover')) for spec in specs)}**.",
        "",
        "New uninstalled GBA editorial additions require stable meaningful releases, reliable provenance and specific quality/reception evidence. Catalogue support for a user-supplied work is independent of that editorial gate and never publishes its presence or absence.",
        "",
        "`Expected lightweight` is a conservative requirements-based assessment, never a benchmark or device certification. Performance remains untested; source-port and map choices still matter. Unknown or demanding entries are excluded from that filter.",
        "",
    ]
    for spec in sorted(specs, key=lambda item: item["id"]):
        req = spec.get("requirements")
        lines.append(f"## {spec['title']}")
        lines.append("")
        lines.append(f"- Canonical ID: `{spec['id']}`; platform/year: {spec['platform']} / {spec['year']}.")
        if spec.get("creator"):
            lines.append(f"- Creator/developer: {spec['creator']}.")
        if spec.get("quality_evidence"):
            lines.append("- Editorial selection evidence: " + "; ".join(spec["quality_evidence"]) + ".")
        if spec.get("content_warning"):
            lines.append("- Content/compatibility warning: " + spec["content_warning"])
        if req:
            lines.append(f"- Requirements: {req['base']}; {req.get('engine', 'engine requirement not listed')}. {req['setup']}")
            lines.append(f"- Status/language/content: {req.get('status', 'Not listed')} / {req.get('language', 'Not listed')} / {req.get('maps', 'Not listed')}.")
            if req.get("content_notes"):
                lines.append("- Content/compatibility notes: " + req["content_notes"])
            lines.append(f"- Performance: {req['performance_note']}")
        lines.append("- References: " + "; ".join(f"[{index + 1}]({url})" for index, url in enumerate([spec["project"], *spec.get("references", [])])) + ".")
        lines.append("")
    lines.append("The checked catalogue revision is `" + catalogue["catalogue_revision"] + "`.")
    lines.append("")
    return "\n".join(lines)


def validate_editorial(spec: dict) -> None:
    if not spec.get("discover"):
        return
    if spec.get("requirements", {}).get("project_type") != "rom-hack":
        return
    status = spec["requirements"].get("status", "").lower()
    if not spec.get("quality_evidence"):
        raise ValueError(f"ROM hack {spec['id']} lacks specific editorial quality evidence")
    if not spec.get("stable_release") and any(marker in status for marker in ("unfinished", "discontinued", "abandoned", "wip", "demo", "beta")):
        raise ValueError(f"ROM hack {spec['id']} has an unstable/incomplete editorial status")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fetch-art", action="store_true", help="Explicitly fetch only listed public HTTPS artwork")
    args = parser.parse_args()
    catalogue = json.loads(CATALOGUE.read_text(encoding="utf-8"))
    index = json.loads((ART / "index.json").read_text(encoding="utf-8"))
    credits = json.loads((ART / "credits.json").read_text(encoding="utf-8"))
    hashes = json.loads(HASHES.read_text(encoding="utf-8")) if HASHES.is_file() else {}
    packs = {path.name: bytearray(path.read_bytes()) for path in ART.glob("*.bin")}
    changed_packs = set()

    if len({spec["id"] for spec in COMPLETION_WORKS}) != len(COMPLETION_WORKS):
        raise ValueError("Duplicate completion IDs")
    existing = {work["id"]: work for work in catalogue["works"]}
    for spec in COMPLETION_WORKS:
        work_id = spec["id"]
        previous = existing.get(work_id)
        if previous and not any(p.get("source_id") == source_id(work_id) for p in previous.get("provenance", [])):
            raise ValueError("Refusing to replace a work outside the completion source namespace")
        catalogue["sources"][source_id(work_id)] = source_record(spec)
        catalogue["works"] = [work for work in catalogue["works"] if work["id"] != work_id]
        catalogue["works"].append(public_work(spec))
        catalogue["discovery_pool"] = [item for item in catalogue["discovery_pool"] if item["work_id"] != work_id]
        validate_editorial(spec)
        if spec.get("discover"):
            discovery = {"work_id": work_id, "reason": spec["description"]}
            if spec.get("language_note"):
                discovery["language_note"] = spec["language_note"]
            catalogue["discovery_pool"].append(discovery)
        gallery = gallery_entry(spec)
        for kind in ("play", "cover", "title"):
            if previous and kind in index.get(work_id, {}):
                gallery[kind] = index[work_id][kind]
        index[work_id] = gallery
        credits[work_id] = {}
        hashes.setdefault(work_id, {})
        for kind, url in sorted(spec.get("art", {}).items()):
            if not url.startswith("https://"):
                raise ValueError("Artwork credits require exact HTTPS URLs")
            if kind not in {"play", "cover", "title"}:
                raise ValueError("Unknown artwork kind")
            if kind in index[work_id]:
                coords = index[work_id][kind]
                packed = bytes(packs[pack_name(kind, coords[0])][coords[1]:coords[1] + coords[2]])
                if hashlib.sha256(packed).hexdigest() != hashes[work_id][kind]["packed_sha256"]:
                    raise ValueError("Packed artwork hash mismatch")
                credits[work_id][kind] = url
                continue
            if not args.fetch_art:
                raise ValueError("New artwork requires an explicit --fetch-art build")
            try:
                original = download(url)
            except Exception as error:
                raise ValueError(f"Artwork download failed for {work_id} ({kind}): {error}") from error
            source_hash = hashlib.sha256(original).hexdigest()
            expected = hashes[work_id].get(kind, {}).get("source_sha256")
            if expected and source_hash != expected:
                raise ValueError("Source artwork hash mismatch")
            packed, width, height = convert_art(original, kind)
            name, offset = next_pack(packs, kind, len(packed))
            packs[name].extend(packed)
            changed_packs.add(name)
            part = int(re.search(r"(\d+)", name).group(1))
            index[work_id][kind] = [part, offset, len(packed)]
            credits[work_id][kind] = url
            hashes[work_id][kind] = {"source_sha256": source_hash, "packed_sha256": hashlib.sha256(packed).hexdigest(), "width": width, "height": height, "format": "WebP"}

    for work_id, additions in ART_UPDATES.items():
        for kind, url in sorted(additions.items()):
            if not url.startswith("https://") or kind not in {"gba_play", "gba_cover", "gba_title"}:
                raise ValueError("Artwork updates require supported HTTPS GBA image sources")
            hashes.setdefault(work_id, {})
            credits.setdefault(work_id, {})
            if kind in index[work_id]:
                coords = index[work_id][kind]
                packed = bytes(packs[pack_name(kind, coords[0])][coords[1]:coords[1] + coords[2]])
                if hashlib.sha256(packed).hexdigest() != hashes[work_id][kind]["packed_sha256"]:
                    raise ValueError("Packed artwork hash mismatch")
                credits[work_id][kind] = url
                continue
            if not args.fetch_art:
                raise ValueError("New artwork requires an explicit --fetch-art build")
            original = download(url)
            source_hash = hashlib.sha256(original).hexdigest()
            expected = hashes[work_id].get(kind, {}).get("source_sha256")
            if expected and source_hash != expected:
                raise ValueError("Source artwork hash mismatch")
            packed, width, height = convert_art(original, kind)
            name, offset = next_pack(packs, kind, len(packed))
            packs[name].extend(packed)
            changed_packs.add(name)
            part = int(re.search(r"(\d+)", name).group(1))
            index[work_id][kind] = [part, offset, len(packed)]
            credits[work_id][kind] = url
            hashes[work_id][kind] = {"source_sha256": source_hash, "packed_sha256": hashlib.sha256(packed).hexdigest(), "width": width, "height": height, "format": "WebP"}

    catalogue["works"].sort(key=lambda work: work["id"])
    catalogue["discovery_pool"].sort(key=lambda item: item["work_id"])
    catalogue["sources"] = dict(sorted(catalogue["sources"].items()))
    for work in catalogue["works"]:
        if work["kind"] == "compilation":
            work["recommendation_eligible"] = True
    catalogue["catalogue_revision"] = "2026-12-28.complete.1"
    catalogue["scope"]["maximum_original_year"] = 2026
    catalogue["scope"]["rule"] = "Original classic releases from 1975 onward on declared legacy platforms, plus documented later mods and homebrew for those platforms; this is not a claim about emulation support."
    catalogue["scope"]["recommendation_rule"] = "Known-feature works are eligible from explicit local device/owned evidence; generic Discover contains ordinary games only so compilations and components do not multiply recommendations."

    # All network/conversion/validation work completes before public files change.
    dump(CATALOGUE, catalogue)
    dump(ART / "index.json", dict(sorted(index.items())))
    dump(ART / "credits.json", dict(sorted(credits.items())))
    dump(HASHES, hashes)
    for name in sorted(changed_packs):
        temporary = ART / (name + ".tmp")
        temporary.write_bytes(packs[name])
        temporary.replace(ART / name)
    (ROOT / "COMPLETION_SOURCES.md").write_text(markdown(COMPLETION_WORKS, catalogue), encoding="utf-8")
    print(f"Integrated {len(COMPLETION_WORKS)} public works; {sum(len(spec.get('art', {})) for spec in COMPLETION_WORKS)} credited image slots; {len(changed_packs)} packs changed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
