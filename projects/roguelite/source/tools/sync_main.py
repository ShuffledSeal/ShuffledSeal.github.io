#!/usr/bin/env python3
"""Synchronise the standalone HTML tier list with a Steam CSV and link the Rust sister site."""
from __future__ import annotations

import argparse
import base64
import csv
import json
from pathlib import Path


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("main", type=Path)
    parser.add_argument("csv", type=Path)
    parser.add_argument("--megabonk-cover", type=Path)
    parser.add_argument("--url", default="http://127.0.0.1:8787/")
    args = parser.parse_args()

    document = args.main.read_text(encoding="utf-8")
    cat_start = document.index("const catalogue = [") + len("const catalogue = ")
    cat_end = document.index("\n];", cat_start) + 2
    catalogue = json.loads(document[cat_start:cat_end])
    with args.csv.open(newline="", encoding="utf-8-sig") as handle:
        rows = list(csv.DictReader(handle))
    library = {row["id"]: row for row in rows}

    if not any(game["id"] == "3405340" for game in catalogue):
        warm_snow = next(index for index, game in enumerate(catalogue) if game["id"] == "1296830")
        catalogue.insert(warm_snow, {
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
        if game["id"] == "2868840":
            game["tags"] = ["Roguelike", "Roguelike Deckbuilder", "Roguelite"]

    replacement = json.dumps(catalogue, ensure_ascii=False, indent=1)
    document = document[:cat_start] + replacement + document[cat_end:]

    if args.megabonk_cover and '"3405340":' not in document[document.index("const images="):document.index("const catalogue = [")]:
        encoded = base64.b64encode(args.megabonk_cover.read_bytes()).decode("ascii")
        image_start = document.index("const images={") + len("const images={")
        document = document[:image_start] + f'"3405340":"data:image/jpeg;base64,{encoded}",' + document[image_start:]

    if 'class="subtle sister-site"' not in document:
        document = document.replace(
            '      <button type="button" class="icon tool" id="settings"',
            f'      <a class="subtle sister-site" href="{args.url}" title="Open the Rust-powered recommendation site">Next run</a>\n'
            '      <button type="button" class="icon tool" id="settings"',
            1,
        )
    if "a.sister-site{" not in document:
        css = """
a.sister-site{display:inline-flex;align-items:center;justify-content:center;min-height:44px;padding:0 15px;border-radius:10px;color:#e9dcff;text-decoration:none;font-size:.89rem;font-weight:650;box-shadow:0 2px 4px #0001}
a.sister-site:hover{background:#332b46;border-color:#706083;color:#fff}
@media(max-width:760px){a.sister-site{min-height:34px;padding:0 10px;border-radius:8px;font-size:.79rem}}
@media(max-width:390px){a.sister-site{font-size:.73rem;padding:0 8px}}
"""
        document = document.replace("</style>", css + "</style>", 1)

    if "function syncTierSnapshot()" not in document:
        document = document.replace(
            "function save(){\n  try{localStorage.setItem(key,JSON.stringify(state));saved=true}\n  catch{saved=false;notify('Storage unavailable. Download a backup in board settings.')}\n}",
            """let tierSyncTimer;
function syncTierSnapshot(){
  clearTimeout(tierSyncTimer);
  tierSyncTimer=setTimeout(()=>{
    if(!(location.protocol==='file:'||document.querySelector('meta[name="roguelite-local"]')))return;
    const endpoint=location.protocol==='file:'?'http://127.0.0.1:8787/api/tiers':'/api/tiers';
    fetch(endpoint,{method:'POST',mode:location.protocol==='file:'?'no-cors':'same-origin',headers:{'Content-Type':'text/plain'},body:JSON.stringify(state),keepalive:true}).catch(()=>{});
  },120);
}
function save(){
  try{localStorage.setItem(key,JSON.stringify(state));saved=true}
  catch{saved=false;notify('Storage unavailable. Download a backup in board settings.')}
  syncTierSnapshot();
}
syncTierSnapshot();""",
            1,
        )

    document = document.replace(
        "Based on 883 Steam entries exported on 8 December 2026, plus Slay the Spire 2, added later. The default pool includes 144 modern roguelites and roguelikes, 23 hybrids and 2 traditional roguelikes.",
        f"Based on {len(rows)} Steam entries exported on 27 December 2026. The default pool includes 145 modern roguelites and roguelikes, 23 hybrids and 2 traditional roguelikes. Next Run uses this updated library for personalised recommendations.",
        1,
    )
    document = document.replace('aria-valuemax="169"', 'aria-valuemax="170"', 1)
    document = document.replace('<span id="num" class="count">169</span>', '<span id="num" class="count">170</span>', 1)
    args.main.write_text(document, encoding="utf-8")
    print(f"Updated {len(catalogue)} catalogue entries from {len(rows)} Steam rows")


if __name__ == "__main__":
    main()
