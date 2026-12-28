#!/usr/bin/env python3
"""Regenerate the entirely synthetic recommender evaluation catalogue."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CATEGORIES = {
    "deck": ("Deckbuilding", ["deckbuilder", "card game", "turn-based", "strategy"], "Build a deck, draft cards, and make turn-based decisions with relic upgrades.", 600, False),
    "bullet": ("Bullet heaven", ["action roguelike", "bullet heaven", "survival", "builds"], "Survivor-like horde survival with enemy hordes, bullet patterns, stacking weapons and a short dungeon.", 300, True),
    "action": ("Action", ["action roguelike", "action", "builds"], "Real-time action combat with weapon synergies, changing rooms and a short dungeon.", 420, True),
    "tactics": ("Tactical cards", ["deckbuilder", "tactical", "turn-based", "grid", "strategy"], "Build a deck for turn-based tactical grid combat with party upgrades, positional cards and a long run structure.", 1200, False),
    "platform": ("Platforming", ["platformer", "2d platformer", "action"], "Platform jumps and aerial attacks with changing upgrades and a short dungeon.", 360, True),
    "story": ("Story RPG", ["story rich", "rpg", "choices"], "A story campaign with narrative decisions, quests, relationships and a long campaign.", 1800, False),
    "puzzle": ("Puzzle", ["puzzle", "logic", "short"], "Short standalone logic puzzles with no campaign, combat or permanent unlocks.", 120, True),
    "cozy": ("Cozy strategy", ["cozy", "farming", "strategy", "simulation"], "A cozy farming settlement with a shop, persistent upgrades and a long campaign.", 1500, False),
}
SUFFIXES = ["a", "b", "c", "d", "e", "f"]
BASE_QUALITY = {"deck": 88, "bullet": 89, "action": 90, "tactics": 87, "platform": 91, "story": 96, "puzzle": 95, "cozy": 94}


def main():
    games = []
    for category, (genre, features, why, median, quick) in CATEGORIES.items():
        for position, suffix in enumerate(SUFFIXES):
            score = BASE_QUALITY[category] - (3 if suffix in {"c", "d"} else 0)
            # High-review story/puzzle/cozy decoys isolate popularity from fit.
            reviews = 100_000 if category in {"story", "puzzle", "cozy"} else 500 + 100 * position
            modifiers = []
            if suffix == "f":
                modifiers.append("A demanding, punishing hard mode with permanent unlocks and persistent upgrades.")
            if suffix == "e":
                modifiers.append("An alternate route with combo scoring and score targets.")
            if quick and "short" not in [feature.lower() for feature in features]:
                features = features + ["short"]
            games.append({
                "id": f"synthetic-{category}-{suffix}",
                "name": f"Synthetic {category} {suffix}",
                "mins": 30 if suffix == "d" else (90 if suffix == "f" else 0),
                "group": "general",
                "why": why + " " + " ".join(modifiers),
                "tags": features,
                "score": score,
                "positive": score,
                "reviews": reviews,
                "release": None,
                "general": {
                    "genres": ["Indie", genre],
                    "tag_votes": [{"name": name, "votes": 1000 // (rank + 1)} for rank, name in enumerate(features)],
                    "median_mins": median,
                    "average_mins": median,
                    "positive_reviews": score * reviews // 100,
                    "negative_reviews": reviews - score * reviews // 100,
                    "series": category,
                },
            })
    output = ROOT / "data/synthetic-catalogue.json"
    output.write_text(json.dumps(games, indent=2, ensure_ascii=False) + "\n")
    print(f"Wrote {len(games)} synthetic games to {output}")


if __name__ == "__main__":
    main()
