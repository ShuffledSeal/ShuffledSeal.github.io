#!/usr/bin/env python3
"""Development-only downloader for Steam's official general-library cover art."""
import json
import urllib.request
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "static" / "general-covers"
OUT.mkdir(parents=True, exist_ok=True)


def fetch(game_id: str) -> bool:
    path = OUT / f"{game_id}.jpg"
    if path.exists():
        return True
    for size in ("library_600x900_2x.jpg", "header.jpg"):
        url = f"https://cdn.cloudflare.steamstatic.com/steam/apps/{game_id}/{size}"
        try:
            request = urllib.request.Request(url, headers={"User-Agent": "RogueliteNextRun/1.0 artwork importer"})
            with urllib.request.urlopen(request, timeout=20) as response:
                data = response.read()
            if data.startswith(b"\xff\xd8"):
                path.write_bytes(data)
                return True
        except Exception:
            pass
    return False


def main() -> None:
    games = json.loads((ROOT / "data" / "general-library.json").read_text())
    with ThreadPoolExecutor(max_workers=8) as pool:
        tasks = [pool.submit(fetch, game["id"]) for game in games]
        for index, task in enumerate(as_completed(tasks), 1):
            task.result()
            if index % 100 == 0:
                print(f"Covers: {index}/{len(games)}", flush=True)
    print(f"Stored {len(list(OUT.glob('*.jpg')))} general covers")


if __name__ == "__main__":
    main()
