#!/usr/bin/env python3
"""Check the release catalogue, gallery joins, credits and image pack boundaries offline."""
import json
from collections import defaultdict
from pathlib import Path
from urllib.parse import urlsplit

from build_catalogue import validate_public

ROOT = Path(__file__).resolve().parents[1]
ART = ROOT.parent / "art"


def load(file):
    return json.loads(file.read_text(encoding="utf-8"))


def verify():
    catalogue = load(ROOT / "data/retro-catalogue.json")
    report = validate_public(catalogue)
    if report["errors"]:
        raise ValueError("\n".join(report["errors"]))
    works = {w["id"]: w for w in catalogue["works"]}
    index = load(ART / "index.json")
    credits = load(ART / "credits.json")
    assert works.keys() == index.keys() == credits.keys(), "Missing gallery or source records"
    discovery_ids = {w["work_id"] for w in catalogue["discovery_pool"]}
    assert len(discovery_ids) == len(catalogue["discovery_pool"])
    assert all(works[work_id]["recommendation_eligible"] and works[work_id]["kind"] == "game" for work_id in discovery_ids)
    packs = defaultdict(list)
    for key, entry in index.items():
        for field in ("studio", "publisher"):
            assert field not in entry or entry[field], (key, field)
        if "rating" in entry or "votes" in entry:
            assert 0 < entry["rating"] <= 5 and entry["votes"] > 0, key
        assert works[key]["artwork"]["uri"] == "./art/index.json#" + key, key
        if not entry.get("limited"):
            assert {"play", "cover"}.issubset(entry), key
        media = set(entry).intersection({"play", "cover", "title", "gba_play", "gba_cover", "gba_title"})
        assert media == set(credits[key]), key
        for kind in media:
            url = urlsplit(credits[key][kind])
            assert url.scheme == "https" and url.hostname, key
            part, start, length = entry[kind]
            packs[f"{kind}{part}.bin"].append((start, length, key))
    assert set(packs) == {f.name for f in ART.glob("*.bin")}
    for name, ranges in packs.items():
        data = (ART / name).read_bytes()
        end = 0
        for start, length, key in sorted(ranges):
            assert start == end and length > 12, (key, name)
            header = data[start:start + 12]
            assert header.startswith(b"\x89PNG\r\n\x1a\n") or (
                header[:4] == b"RIFF" and header[8:] == b"WEBP"
                and int.from_bytes(header[4:8], "little") + 8 == length
            ), (key, name)
            end += length
        assert end == len(data), name
    print(f"Verified {len(works)} titles, {sum(map(len, packs.values()))} images and {len(packs)} packs")


if __name__ == "__main__":
    verify()
