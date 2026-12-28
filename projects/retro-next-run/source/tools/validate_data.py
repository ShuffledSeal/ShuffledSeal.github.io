#!/usr/bin/env python3
"""Reopen and validate generated public/private data without rebuilding it.

  python3 tools/validate_data.py
  python3 tools/validate_data.py --report private/validation-standalone.json

No network, third-party packages, ROM access or personal-data transformation is
performed. Personal inputs are read only to verify counts and stable entry IDs.
"""
from __future__ import annotations

import argparse
import csv
import json
import sys
from collections import Counter
from pathlib import Path
from typing import Any

from build_catalogue import (
    CURATED_WORKS,
    ROOT,
    library_csv_rows,
    normalise_title,
    validate_public,
    validate_resolution,
    write_json,
)


def load(path: Path) -> Any:
    return json.loads(path.read_text(encoding="utf-8"))


def validate_steam(steam: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    apps = steam.get("apps", [])
    ids = [app.get("app_id") for app in apps]
    if len(ids) != len(set(ids)):
        errors.append("Steam app IDs are not unique")
    if ids != sorted(ids):
        errors.append("Steam apps must be sorted by numeric app ID, never ranked")
    if steam.get("private") is not True:
        errors.append("Steam output is not marked private")
    capability_columns = {
        "controller support any", "family sharing", "full controller support",
        "game demo", "has demo", "partial controller support", "remote play on phone",
    }
    reported = 0
    rich = 0
    for app in apps:
        app_id = app.get("app_id")
        minutes = app.get("playtime_minutes")
        tags = app.get("preference_tags")
        if not isinstance(app_id, int) or app_id <= 0:
            errors.append(f"Invalid Steam app ID: {app_id!r}")
        if minutes is not None and (not isinstance(minutes, int) or isinstance(minutes, bool) or minutes < 0):
            errors.append(f"Invalid playtime minutes on {app_id}: {minutes!r}")
        if (minutes is None) != (app.get("playtime_status") == "not_reported"):
            errors.append(f"Playtime status/minutes mismatch on {app_id}")
        if not isinstance(tags, list) or tags != sorted(set(tags)):
            errors.append(f"Tags are not sorted and unique on {app_id}")
            continue
        leaked = capability_columns.intersection(tags)
        if leaked:
            errors.append(f"Pre-1980s capability columns leaked into tags on {app_id}: {sorted(leaked)}")
        if app.get("tag_evidence_status") == "available":
            rich += 1
        elif tags:
            errors.append(f"Unavailable rich row unexpectedly has tags on {app_id}")
        if minutes is not None:
            reported += 1
        if set(app) != {"app_id", "name", "playtime_minutes", "playtime_status", "preference_tags", "tag_evidence_status"}:
            errors.append(f"Unexpected Steam app schema on {app_id}: {sorted(app)}")
    summary = steam.get("summary", {})
    expected = {
        "apps": len(apps),
        "with_reported_playtime": reported,
        "without_reported_playtime": len(apps) - reported,
        "with_rich_tag_evidence": rich,
        "without_rich_tag_evidence": len(apps) - rich,
    }
    if summary != expected:
        errors.append(f"Steam summary mismatch: expected {expected}, got {summary}")
    return errors


def validate_demo(demo: dict[str, Any], public: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    if demo.get("synthetic") is not True or demo.get("anonymised") is not True:
        errors.append("Demo must be explicitly synthetic and anonymised")
    if demo.get("private") is not None:
        errors.append("Synthetic demo must not be marked as a private import")
    anchors = demo.get("taste_anchor_evidence", [])
    anchor_ids = [anchor.get("anchor_id") for anchor in anchors]
    if len(anchor_ids) != len(set(anchor_ids)):
        errors.append("Demo anchor IDs are not unique")
    for anchor in anchors:
        if not isinstance(anchor.get("anchor_id"), str) or not anchor["anchor_id"].startswith("synthetic:"):
            errors.append(f"Demo anchor is not namespaced synthetic data: {anchor.get('anchor_id')!r}")
        if not isinstance(anchor.get("synthetic_playtime_minutes"), int) or anchor["synthetic_playtime_minutes"] < 0:
            errors.append(f"Invalid synthetic demo time: {anchor.get('anchor_id')}")
        if set(anchor) != {"anchor_id", "label", "synthetic_playtime_minutes", "preference_tags"}:
            errors.append(f"Unexpected demo anchor schema: {anchor.get('anchor_id')}")
    work_ids = {work["id"] for work in public["works"]}
    candidates = demo.get("example_candidate_work_ids", [])
    if len(candidates) != len(set(candidates)) or not set(candidates) <= work_ids:
        errors.append("Demo candidate IDs are duplicated or absent from public works")
    forbidden = {"app_id", "playtime_minutes", "device_entry_id", "relative_path", "original_filename"}
    def walk(value: Any) -> None:
        if isinstance(value, dict):
            for key, child in value.items():
                if key in forbidden:
                    errors.append(f"Private-shaped field in demo: {key}")
                walk(child)
        elif isinstance(value, list):
            for child in value:
                walk(child)
    walk(demo)
    return errors


def validate_against_device(device: dict[str, Any], resolution: dict[str, Any], public: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    source_titles = device.get("titles", [])
    source_ids = {title["id"] for title in source_titles}
    resolved_ids = {entry["device_entry_id"] for entry in resolution["entries"]}
    if source_ids != resolved_ids or len(source_titles) != len(resolution["entries"]):
        errors.append("Private resolution does not cover exactly the source device entry IDs")
    for title in source_titles:
        entry = next(e for e in resolution["entries"] if e["device_entry_id"] == title["id"])
        if entry["original_filename"] != title["original_filename"] or entry["relative_path"] != title["relative_path"]:
            errors.append(f"Resolution changed source path identity: {title['id']}")
        if entry["content_verified"] is not False:
            errors.append(f"Filename-only entry claims content verification: {title['id']}")
        if title["system"] == "mame2003plus" and entry["status"] == "unresolved":
            errors.append(f"Pinned MAME ROM-set unexpectedly unresolved: {title['id']}")
    expected_bare = sum(
        title["system"] == "mame2003plus" and title.get("title_source") == "romset_id"
        for title in source_titles
    )
    if resolution["summary"]["mame_bare_romset_ids_newly_labelled"] != expected_bare:
        errors.append("MAME newly-labelled count does not match source bare ROM-set count")
    by_system = Counter(title["system"] for title in source_titles)
    for system, count in by_system.items():
        if resolution["summary"]["per_system"][system]["total"] != count:
            errors.append(f"Per-system resolution count mismatch: {system}")

    # An additional title-level check catches a missing public alias even when
    # the canonical-ID exclusion set was built incorrectly.
    present = set(resolution["present_work_ids"])
    resolved_titles = {
        normalise_title(entry["resolved_title"])
        for entry in resolution["entries"] if entry["resolved_title"]
    }
    for item in public["discovery_pool"]:
        work = next(w for w in public["works"] if w["id"] == item["work_id"])
        names = {normalise_title(work["title"]), *(normalise_title(a["name"]) for a in work["aliases"])}
        if item["work_id"] in present or names & resolved_titles:
            errors.append(f"Discovery title collides with resolved device work: {item['work_id']}")
    public_by_id = {work["id"]: work for work in public["works"]}
    for entry in resolution["entries"]:
        work = public_by_id.get(entry["catalogue_work_id"])
        if work and work["kind"] == "compilation":
            if not set(work["included_work_ids"]) <= present:
                errors.append(f"Compilation members missing from work exclusion: {work['id']}")
        if not set(entry["variant"]["included_work_ids"]) <= present:
            errors.append(f"Variant members missing from work exclusion: {entry['device_entry_id']}")
    return errors


def validate_psp_corrections(public: dict[str, Any], resolution: dict[str, Any]) -> list[str]:
    """Regression checks for the 2026-12-28 PSP corrective audit."""
    errors: list[str] = []
    works = {work["id"]: work for work in public["works"]}
    entries = {entry["original_filename"]: entry for entry in resolution["entries"] if entry["system"] == "psp"}
    if len(entries) != 114:
        errors.append(f"PSP regression expected 114 unique filenames, got {len(entries)}")
    for filename, entry in entries.items():
        if entry["status"] == "unresolved" or not entry["canonical_work_id"]:
            errors.append(f"PSP entry unexpectedly unresolved: {filename}")
        if entry["release"] and entry["release"]["platform"] != "psp":
            errors.append(f"PSP entry has wrong release platform: {filename}")
        if entry["catalogue_work_id"] and entry["catalogue_work_id"] not in works:
            errors.append(f"PSP public join missing: {filename}")

    type0_name = "Final Fantasy Reishiki (Japan) [T-En by SkyBladeCloud v2].cso"
    type0_entry = entries.get(type0_name)
    type0_work = works.get("final-fantasy-type-0")
    if not type0_entry or not type0_work:
        errors.append("Final Fantasy Type-0 regression record missing")
    else:
        if (type0_entry["canonical_work_id"], type0_entry["catalogue_work_id"], type0_entry["status"]) != (
            "final-fantasy-type-0", "final-fantasy-type-0", "resolved_catalogue"
        ):
            errors.append("Final Fantasy Reishiki no longer joins Final Fantasy Type-0")
        if type0_entry["variant"]["fan_translations"] != ["T-En by SkyBladeCloud v2"]:
            errors.append("Type-0 fan-translation evidence was lost")
        if type0_entry["release"]["year"] != 2011 or type0_entry["release"]["platform"] != "psp":
            errors.append("Type-0 release must remain PSP 2011")
        if {a["name"] for a in type0_work["aliases"]} != {"Final Fantasy Reishiki", "Final Fantasy Agito XIII"}:
            errors.append("Type-0 aliases are incomplete or ambiguous")
        if set(type0_work["genres"]) != {"action", "role-playing"}:
            errors.append("Type-0 genres changed from action RPG")
        if not {"action-rpg", "party-rpg", "real-time-strategy", "co-op-campaign"} <= set(type0_work["mechanics"]):
            errors.append("Type-0 mechanics are incomplete")
        if type0_work["session_fit"] != {
            "session": "missions", "interruption_tolerance": "medium", "handheld_fit": "excellent",
            "note": "Mission boundaries suit portable play; real-time battles need attention and original ad-hoc co-op requires compatible players.",
        }:
            errors.append("Type-0 session fit changed unexpectedly")

    gurumin = works.get("gurumin-a-monstrous-adventure")
    if not gurumin or next(r for r in gurumin["releases"] if r["platform"] == "psp")["year"] != 2006:
        errors.append("Gurumin original PSP release year must be 2006")
    pixeljunk = works.get("pixeljunk-monsters-deluxe")
    pixeljunk_entry = entries.get("PixelJunk Monsters - Deluxe (USA).cso")
    if not pixeljunk or not pixeljunk_entry:
        errors.append("PixelJunk regression record missing")
    else:
        if not {"co-op-campaign", "online-co-op", "tower-defense"} <= set(pixeljunk["mechanics"]):
            errors.append("PixelJunk Deluxe online/campaign co-op or tower-defense tags missing")
        if "local-co-op" in pixeljunk["mechanics"]:
            errors.append("PixelJunk Deluxe has unverified local-co-op tag")
        if pixeljunk_entry["release"]["year"] != 2009 or pixeljunk_entry["release"]["year_basis"] != "original-curation-v1-after-exact-work-join":
            errors.append("PixelJunk filename ambiguity must use labelled 2009 original-year fallback")
        if "2009 PSN and 2010 UMD" not in pixeljunk_entry["match"]["reason"]:
            errors.append("PixelJunk PSN/UMD ambiguity note missing")
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--catalogue", type=Path, default=ROOT / "data" / "retro-catalogue.json")
    parser.add_argument("--resolution", type=Path, default=ROOT / "private" / "device-resolution.json")
    parser.add_argument("--device", type=Path, default=ROOT / "data" / "device-library.json")
    parser.add_argument("--steam", type=Path, default=ROOT / "data" / "steam-library.json")
    parser.add_argument("--demo", type=Path, default=ROOT / "data" / "demo.json")
    parser.add_argument("--library-csv", type=Path, help="Optional private upload CSV to compare exactly with resolved IDs")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args(argv)

    public = load(args.catalogue)
    resolution = load(args.resolution)
    device = load(args.device)
    demo = load(args.demo)
    report = validate_public(public)
    excluded = [
        {"work_id": seed["id"], "basis": "resolved-work-or-compilation-member"}
        for seed in sorted(CURATED_WORKS, key=lambda w: w["id"])
        if seed["discovery"] and seed["id"] in set(resolution["present_work_ids"])
    ]
    discovery = {
        "included": len(public["discovery_pool"]),
        "excluded_present": excluded,
        "evaluated_against_device": True,
    }
    report.update(validate_resolution(public, resolution, discovery))
    device_errors = validate_against_device(device, resolution, public)
    psp_errors = validate_psp_corrections(public, resolution)
    demo_errors = validate_demo(demo, public)
    report["errors"].extend(device_errors)
    report["errors"].extend(psp_errors)
    report["errors"].extend(demo_errors)
    if args.steam.is_file():
        steam = load(args.steam)
        steam_errors = validate_steam(steam)
        report["errors"].extend(steam_errors)
        report["steam"] = steam["summary"]
    else:
        steam_errors = [f"Expected private Steam output missing: {args.steam}"]
        report["errors"].extend(steam_errors)
    csv_errors: list[str] = []
    if args.library_csv:
        with args.library_csv.open("r", encoding="utf-8-sig", newline="") as handle:
            reader = csv.DictReader(handle)
            actual_csv = list(reader)
            fieldnames = reader.fieldnames
        expected_csv = library_csv_rows(device, resolution, public)
        if fieldnames != ["title", "platform", "filename", "relative_path", "work_id"]:
            csv_errors.append(f"Unexpected library CSV header: {fieldnames}")
        if actual_csv != expected_csv:
            csv_errors.append("Library CSV rows differ from deterministic resolved-ID export")
        report["library_csv"] = {
            "rows": len(actual_csv),
            "resolved_work_ids": sum(bool(row["work_id"]) for row in actual_csv),
            "intentional_blank_unresolved_work_ids": sum(not row["work_id"] for row in actual_csv),
        }
    report["errors"].extend(csv_errors)
    report["standalone_checks"] = {
        "source_entry_ids_and_content_flags": not device_errors,
        "demo_namespaces_and_schema": not demo_errors,
        "steam_merge_shape_and_summary": not steam_errors,
        "discovery_title_alias_collision_check": not any("Discovery title collides" in error for error in device_errors),
        "psp_corrective_regressions": not psp_errors,
        "library_csv_fidelity": not csv_errors,
    }
    report["ok"] = not report["errors"]
    if args.report:
        write_json(args.report, report)
    print(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True))
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
