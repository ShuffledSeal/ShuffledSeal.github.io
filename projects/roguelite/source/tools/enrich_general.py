#!/usr/bin/env python3
"""Development-only SteamSpy metadata cache for the general Rust recommender."""
from __future__ import annotations
import csv
import json
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CACHE = ROOT / "data" / "metadata-cache"
CACHE.mkdir(parents=True, exist_ok=True)


def fetch(app_id: str) -> tuple[str, dict | None]:
    target = CACHE / f"{app_id}.json"
    if target.exists():
        return app_id, json.loads(target.read_text())
    url = f"https://steamspy.com/api.php?request=appdetails&appid={app_id}"
    for attempt in range(3):
        try:
            request = urllib.request.Request(url, headers={"User-Agent": "RogueliteNextRun/1.0 metadata importer"})
            with urllib.request.urlopen(request, timeout=30) as response:
                data = json.load(response)
            if data.get("name"):
                target.write_text(json.dumps(data))
                return app_id, data
        except Exception:
            if attempt == 2:
                return app_id, None
            time.sleep(1.5 * (attempt + 1))
    return app_id, None


def main() -> None:
    with (ROOT / "data" / "steam-library.csv").open(newline="", encoding="utf-8-sig") as handle:
        rows = list(csv.DictReader(handle))
    ids = [row["id"] for row in rows]
    metadata = {}
    with ThreadPoolExecutor(max_workers=5) as pool:
        tasks = [pool.submit(fetch, app_id) for app_id in ids]
        for index, task in enumerate(as_completed(tasks), 1):
            app_id, data = task.result()
            if data:
                raw_tags = data.get("tags", {})
                if not isinstance(raw_tags, dict):
                    raw_tags = {}
                tags = sorted(raw_tags.items(), key=lambda item: item[1], reverse=True)[:24]
                metadata[app_id] = {
                    "genres": [part.strip() for part in data.get("genre", "").split(",") if part.strip()],
                    "tags": tags,
                }
            if index % 50 == 0:
                print(f"Metadata: {index}/{len(ids)}", flush=True)
    (ROOT / "data" / "general-metadata.json").write_text(json.dumps(metadata, ensure_ascii=False, separators=(",", ":")))
    print(f"Saved metadata for {len(metadata)} of {len(ids)} games")


if __name__ == "__main__":
    main()
