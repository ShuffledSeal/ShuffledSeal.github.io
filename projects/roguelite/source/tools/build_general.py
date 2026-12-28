#!/usr/bin/env python3
"""Build the enriched general Steam library consumed by native Rust and WebAssembly."""
import csv
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
roguelites = {game["id"] for game in json.loads((ROOT / "data" / "catalogue.json").read_text())}
with (ROOT / "data" / "steam-library.csv").open(newline="", encoding="utf-8-sig") as handle:
    rows = list(csv.DictReader(handle))

# Curated app-ID relationships only. Series membership must not merge sequels or editions.
SERIES_GROUPS = {
    "batman-arkham": ["35140", "200260", "208650", "209000"],
    "bioshock": ["7670", "409710", "8850", "409720", "8870"],
    "dishonored": ["205100", "403640", "614570"],
    "elder-scrolls": ["22330", "489830"],
    "far-cry": ["220240", "298110", "552520"],
    "metro": ["43110", "43160", "412020", "1449560"],
    "ori": ["261570", "387290", "1057090"],
    "saints-row": ["9480", "55230"],
}
SERIES = {app_id: series for series, ids in SERIES_GROUPS.items() for app_id in ids}


def number(value):
    return int(value) if value not in (None, "") else None


games = []
for row in rows:
    app_id = row["id"]
    if app_id in roguelites:
        continue
    cache_path = ROOT / "data" / "metadata-cache" / f"{app_id}.json"
    extra = json.loads(cache_path.read_text()) if cache_path.exists() else {}
    genres = [part.strip() for part in extra.get("genre", "").split(",") if part.strip()]
    raw_tags = extra.get("tags", {})
    if not isinstance(raw_tags, dict):
        raw_tags = {}
    tag_votes = sorted(raw_tags.items(), key=lambda item: (-int(item[1]), item[0]))
    community = [tag for tag, _ in tag_votes]
    games.append({
        "id": app_id,
        "name": row["game"],
        "mins": round(float(row["hours"] or 0) * 60),
        "group": "general",
        "why": ", ".join(genres),
        "tags": genres + [tag for tag in community if tag not in genres],
        "score": int(row["wilsonscore"]) if row["wilsonscore"] else None,
        "positive": int(row["userscore"]) if row["userscore"] else None,
        "reviews": int(row["userscore_count"]) if row["userscore_count"] else None,
        "release": row["release_date"] or None,
        "general": {
            "genres": genres,
            "tag_votes": [{"name": tag, "votes": int(votes)} for tag, votes in tag_votes],
            "median_mins": number(extra.get("median_forever")),
            "average_mins": number(extra.get("average_forever")),
            "positive_reviews": number(extra.get("positive")),
            "negative_reviews": number(extra.get("negative")),
            "series": SERIES.get(app_id),
        },
    })
(ROOT / "data" / "general-library.json").write_text(json.dumps(games, ensure_ascii=False, separators=(",", ":")))
print(f"Built {len(games)} enriched general library entries")
