#!/usr/bin/env python3
"""Extract reusable catalogue data and artwork from the original offline tier list.

This is a development utility, not part of the Rust application's runtime.
"""
from __future__ import annotations

import argparse
import base64
import csv
import json
import re
from pathlib import Path

MAIN_GROUPS = {"core", "hybrid", "classic"}


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path, help="Roguelite-Tier-List.html")
    parser.add_argument("csv", type=Path, help="Steam library CSV")
    parser.add_argument("output", type=Path, help="roguelite-next-run project directory")
    args = parser.parse_args()

    source = args.source.read_text(encoding="utf-8")
    catalogue_start = source.index("const catalogue = [") + len("const catalogue = ")
    catalogue_end = source.index("\n];", catalogue_start) + 2
    catalogue = json.loads(source[catalogue_start:catalogue_end])
    images_start = source.index("const images=") + len("const images=")
    images_end = source.index(";\n", images_start)
    images = json.loads(source[images_start:images_end])

    with args.csv.open(newline="", encoding="utf-8-sig") as handle:
        library = {row["id"]: row for row in csv.DictReader(handle)}

    existing = {game["id"] for game in catalogue}
    if "3405340" not in existing:
        catalogue.append({
            "id": "3405340",
            "name": "Megabonk",
            "mins": 0,
            "group": "core",
            "why": "Survive enemy hordes, level up and stack weapons and items into a new build on each run.",
            "tags": ["Action Roguelike", "Roguelike", "Roguelite"],
        })

    for game in catalogue:
        row = library.get(game["id"], {})
        game["mins"] = round(float(row.get("hours") or 0) * 60)
        game.pop("recent", None)
        for field, column in (
            ("score", "wilsonscore"),
            ("positive", "userscore"),
            ("reviews", "userscore_count"),
        ):
            value = row.get(column)
            game[field] = int(value) if value else None
        game["release"] = row.get("release_date") or None
        if game["id"] == "2868840":
            game["tags"] = ["Roguelike", "Roguelike Deckbuilder", "Roguelite"]

    data_dir = args.output / "data"
    covers_dir = args.output / "static" / "covers"
    fonts_dir = args.output / "static" / "fonts"
    for directory in (data_dir, covers_dir, fonts_dir):
        directory.mkdir(parents=True, exist_ok=True)

    selected = [game for game in catalogue if game["group"] in MAIN_GROUPS]
    (data_dir / "catalogue.json").write_text(
        json.dumps(selected, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )

    for game in selected:
        game_id = game["id"]
        if game_id in images:
            payload = images[game_id].split(",", 1)[1]
            (covers_dir / f"{game_id}.jpg").write_bytes(base64.b64decode(payload))

    font_lines = source.splitlines()
    for line, filename in ((font_lines[199], "inter.woff2"), (font_lines[200], "jersey.woff2")):
        match = re.search(r"base64,([A-Za-z0-9+/=]+)", line)
        if not match:
            raise RuntimeError(f"Could not extract {filename}")
        (fonts_dir / filename).write_bytes(base64.b64decode(match.group(1)))

    print(f"Prepared {len(selected)} games and {len(list(covers_dir.glob('*.jpg')))} covers")


if __name__ == "__main__":
    main()
