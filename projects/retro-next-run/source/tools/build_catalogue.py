#!/usr/bin/env python3
"""Build deterministic public retro data and optional private personal imports.

The runtime never executes this script. Public outputs contain no device entry
IDs, paths, filenames, ownership claims, Steam app IDs or playtime. With a
device input, private/device-resolution.json is written separately and used to
filter the public discovery pool by canonical work, across every platform.

Examples:
  python3 tools/build_catalogue.py --metadata-dir /path/to/pinned-cache
  python3 tools/build_catalogue.py --metadata-dir .cache/libretro --fetch-metadata
  python3 tools/build_catalogue.py --metadata-dir /path/to/pinned-cache \
    --steam-hours '/path/to/steam-library-Firework64(1).csv' \
    --steam-tags '/path/to/steam-library-Firework64.csv'

Only Python's standard library is required. Network access occurs only when
--fetch-metadata is explicitly supplied, and every downloaded file is pinned by
commit and SHA-256. Once cached, all transforms are offline and deterministic.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
import sys
import unicodedata
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from decimal import Decimal, InvalidOperation, ROUND_HALF_UP
from pathlib import Path, PurePosixPath
from typing import Any, Iterable

from catalogue_curation import CURATED_WORKS

ROOT = Path(__file__).resolve().parents[1]
SCHEMA_VERSION = "1.0"
CURATION_REVISION = "2026-12-28"
METADATA_RETRIEVED_ON = "2026-12-27"
LIBRETRO_COMMIT = "75b018f679a938334ef4e3c4981e53ecfa6341fc"
LIBRETRO_BASE = f"https://raw.githubusercontent.com/libretro/libretro-database/{LIBRETRO_COMMIT}/"
ATTRIBUTION = (
    "Libretro contributors and upstream No-Intro, Redump, GameTDB, MAME and "
    "FBNeo metadata contributors; original editorial curation by this project"
)
LICENSE = "CC-BY-SA-4.0"
LICENSE_URL = "https://creativecommons.org/licenses/by-sa/4.0/"
MAX_ORIGINAL_YEAR = 2011
MIN_ORIGINAL_YEAR = 1975

# file name in the cache, repository path, expected digest
METADATA_SPECS = [
    ("MAME 2003-Plus XML.xml", "metadat/mame/MAME 2003-Plus XML.xml", "b919cab9b231104d483a9e24216029b946200a2544c1f9fd2cb463d294c5e884"),
    ("dat__Nintendo - GameCube.dat", "dat/Nintendo - GameCube.dat", "e76685d053f33b4bd09054f6aec7da37715d7586b59642587ef0201b5debd346"),
    ("metadat__Sony - PlayStation Portable.dat", "metadat/Sony - PlayStation Portable.dat", "ee6b0cb0fd213adfd37ccb0636c3414d7894962582bf19335da6f5bcd41857f2"),
    ("metadat__fbneo-split__FBNeo - Arcade Games.dat", "metadat/fbneo-split/FBNeo - Arcade Games.dat", "77ffdbb8fb7c9750763c0b1dcece718c6a4110a58c0066499598d9df0a770be2"),
    ("metadat__no-intro__Nintendo - Game Boy Advance.dat", "metadat/no-intro/Nintendo - Game Boy Advance.dat", "6b54ff4f66f3ffdca0dd0dd4fc2bb855e016faf2dd58a5017db20c7b30171b06"),
    ("metadat__no-intro__Nintendo - Game Boy Color.dat", "metadat/no-intro/Nintendo - Game Boy Color.dat", "b035e7daa626e392f6147b3765ca748c48ce8b5f32873768a8fdd3d331073b36"),
    ("metadat__no-intro__Nintendo - Super Nintendo Entertainment System.dat", "metadat/no-intro/Nintendo - Super Nintendo Entertainment System.dat", "c46a41df05343c66c0a4d40cb13570ea9806a8539318667656fcbc835ae1c568"),
    ("metadat__no-intro__Sony - PlayStation Portable.dat", "metadat/no-intro/Sony - PlayStation Portable.dat", "e7bde572ccef22b95651d68f309700708b76b2ce57060953c41cced5642db000"),
    ("metadat__releaseyear__Nintendo - Game Boy Advance.dat", "metadat/releaseyear/Nintendo - Game Boy Advance.dat", "cf33d7020d686f002391b157c7fb15bc0bfe12865d490992fe90223d317f6733"),
    ("metadat__releaseyear__Nintendo - Game Boy Color.dat", "metadat/releaseyear/Nintendo - Game Boy Color.dat", "a89f8dedb4d231c473a3189b27a1f0073ec03cb6917842c44772370d66f67e56"),
    ("metadat__releaseyear__Nintendo - Super Nintendo Entertainment System.dat", "metadat/releaseyear/Nintendo - Super Nintendo Entertainment System.dat", "a38acd1af1d9f2aa9ebe9efaa74d2335fdb40aefff8512c9fd1dedf8577d3998"),
    ("metadat__releaseyear__Sony - PlayStation Portable.dat", "metadat/releaseyear/Sony - PlayStation Portable.dat", "7f1b5694f7a8bd1c66282bfc8e7346f46bde3664476bdec3b2359ac36ab4ee02"),
]

DAT_PLATFORMS = {
    "metadat__no-intro__Nintendo - Super Nintendo Entertainment System.dat": "snes",
    "metadat__no-intro__Nintendo - Game Boy Color.dat": "gbc",
    "metadat__no-intro__Nintendo - Game Boy Advance.dat": "gba",
    "metadat__no-intro__Sony - PlayStation Portable.dat": "psp",
    "metadat__Sony - PlayStation Portable.dat": "psp",
    "dat__Nintendo - GameCube.dat": "gc",
}
YEAR_PLATFORMS = {
    "metadat__releaseyear__Nintendo - Super Nintendo Entertainment System.dat": "snes",
    "metadat__releaseyear__Nintendo - Game Boy Color.dat": "gbc",
    "metadat__releaseyear__Nintendo - Game Boy Advance.dat": "gba",
    "metadat__releaseyear__Sony - PlayStation Portable.dat": "psp",
}
SOURCE_IDS = {
    "metadat__no-intro__Nintendo - Super Nintendo Entertainment System.dat": "libretro-no-intro-snes",
    "metadat__no-intro__Nintendo - Game Boy Color.dat": "libretro-no-intro-gbc",
    "metadat__no-intro__Nintendo - Game Boy Advance.dat": "libretro-no-intro-gba",
    "metadat__no-intro__Sony - PlayStation Portable.dat": "libretro-no-intro-psp",
    "metadat__Sony - PlayStation Portable.dat": "libretro-redump-psp",
    "dat__Nintendo - GameCube.dat": "libretro-gametdb-gc",
    "MAME 2003-Plus XML.xml": "libretro-mame-2003-plus",
    "metadat__fbneo-split__FBNeo - Arcade Games.dat": "libretro-fbneo-arcade",
    "metadat__releaseyear__Nintendo - Super Nintendo Entertainment System.dat": "libretro-releaseyear-snes",
    "metadat__releaseyear__Nintendo - Game Boy Color.dat": "libretro-releaseyear-gbc",
    "metadat__releaseyear__Nintendo - Game Boy Advance.dat": "libretro-releaseyear-gba",
    "metadat__releaseyear__Sony - PlayStation Portable.dat": "libretro-releaseyear-psp",
}

PLATFORMS = {
    "arcade": {"name": "Arcade", "kind": "arcade"},
    "dreamcast": {"name": "Sega Dreamcast", "kind": "console"},
    "gb": {"name": "Nintendo Game Boy", "kind": "handheld"},
    "gba": {"name": "Nintendo Game Boy Advance", "kind": "handheld"},
    "gbc": {"name": "Nintendo Game Boy Color", "kind": "handheld"},
    "gc": {"name": "Nintendo GameCube", "kind": "console"},
    "genesis": {"name": "Sega Mega Drive / Genesis", "kind": "console"},
    "jaguar": {"name": "Atari Jaguar", "kind": "console"},
    "ms-dos": {"name": "MS-DOS / early PC", "kind": "computer"},
    "n64": {"name": "Nintendo 64", "kind": "console"},
    "neogeo": {"name": "SNK Neo Geo", "kind": "console"},
    "nes": {"name": "Nintendo Entertainment System", "kind": "console"},
    "ngpc": {"name": "SNK Neo Geo Pocket Color", "kind": "handheld"},
    "pcengine-cd": {"name": "PC Engine CD / TurboGrafx-CD", "kind": "console"},
    "ps2": {"name": "Sony PlayStation 2", "kind": "console"},
    "psp": {"name": "Sony PlayStation Portable", "kind": "handheld"},
    "psx": {"name": "Sony PlayStation", "kind": "console"},
    "saturn": {"name": "Sega Saturn", "kind": "console"},
    "snes": {"name": "Super Nintendo Entertainment System", "kind": "console"},
    "windows": {"name": "Windows PC", "kind": "computer"},
}

MECHANICS = {
    "systemic-interaction": "Multiple game systems combine to create situational solutions.",
    "immersive-sim": "Interlocking simulation, player builds and environmental solutions.",
    "exploration": "Searching environments is a primary source of progress or reward.",
    "nonlinear-exploration": "Abilities, knowledge or route choice enable substantial revisiting and branching.",
    "precision-platforming": "Exact movement, timing and spatial control are central demands.",
    "momentum-platforming": "Speed, inertia and route flow shape platforming execution.",
    "fps": "First-person aiming and movement are central; exploration-only first-person games need not use this.",
    "shmup": "Shoot-em-up stages emphasize projectile patterns, positioning and enemy waves.",
    "bullet-hell": "Dense projectile patterns are a defining shmup challenge.",
    "run-and-gun": "Free character movement combines shooting with direct action-platforming or brawling.",
    "twin-stick-shooter": "Movement and aiming are controlled independently, or closely emulate that scheme.",
    "gallery-shooter": "The player aims at targets from a fixed or constrained firing position; it is not automatically run-and-gun.",
    "rail-shooter": "The game guides movement while the player aims and shoots along a route.",
    "action-rpg": "Real-time combat is paired with meaningful character or equipment progression.",
    "party-rpg": "Building or coordinating a multi-character party is a sustained system.",
    "turn-based-rpg": "Role-playing encounters resolve through discrete turns or menu-led combat rounds.",
    "monster-collection": "Recruiting, raising or breeding collectible creatures drives progression.",
    "dungeon-crawler": "Structured dungeon traversal, mapping or floor-by-floor expeditions are central.",
    "grid-tactics": "Positioning discrete units on a tactical grid drives combat decisions.",
    "turn-based-strategy": "Strategic decisions resolve in discrete turns without requiring an RPG party.",
    "real-time-strategy": "Units, economy or bases are commanded continuously in real time.",
    "tower-defense": "Building or positioning defenses against successive waves is the primary strategic loop.",
    "real-time-tactics": "Continuous-time positioning and orders matter without a conventional base-building focus.",
    "deck-construction": "The player deliberately edits a persistent deck whose contents determine play.",
    "folder-construction": "Mega Man Battle Network-style chip folder editing directly determines combat options.",
    "score-chasing": "Scores, ranks, medals or routing provide an explicit repeatable optimization goal.",
    "time-attack": "Completion time is an explicit competitive or progression objective.",
    "survival-resource-management": "Limited supplies, hunger, health, equipment or carrying capacity drive survival decisions.",
    "survival-horror": "Vulnerability, constrained resources and threatening exploration define the horror play.",
    "psychological-horror": "Perception, mental state, narrative uncertainty or psychological distress drive horror.",
    "action-horror": "Horror settings and threats are paired with comparatively direct action combat.",
    "co-op-campaign": "Multiple players can cooperate through substantial missions or a campaign.",
    "local-co-op": "Cooperative play is available on shared local hardware; exact player limits are not inferred.",
    "online-co-op": "Online cooperative play was an original feature; current service availability is not implied.",
    "arcade-difficulty": "Limited lives, credits, harsh failure or exacting patterns intentionally encourage repeat attempts.",
    "beat-em-up": "Close-range crowd combat against groups drives stage progression.",
    "fighting": "Character-specific duels or arena fights center on moves, spacing and counters.",
    "puzzle": "Deterministic or spatial problem solving is a primary interaction.",
    "racing": "Vehicle or character racing is the primary mode of play.",
    "vehicle-combat": "Weapons and attacks are integrated into vehicle competition or traversal.",
    "sports": "A sport's rules or an arcade adaptation thereof structure play.",
    "stealth": "Avoiding detection and manipulating enemy awareness are central options.",
    "life-simulation": "Everyday schedules, relationships or domestic routines drive progression.",
    "farming": "Crops, livestock or agricultural routines are interactive systems.",
    "management": "Construction, allocation or administration systems are sustained responsibilities.",
    "god-game": "The player shapes a population or settlement from an indirect overseeing role.",
    "rhythm": "Timing to music or repeated beats directly controls or grades play.",
    "procedural-dungeons": "Dungeon layouts or encounters are generated rather than entirely fixed.",
    "permadeath": "Death can permanently end a character or run; ordinary limited lives alone do not qualify.",
    "narrative-choice": "Player choices materially alter routes, relationships, outcomes or story presentation.",
    "party-game": "Short accessible events are designed for social or group play.",
}
SESSION_SHAPES = {
    "campaign": "A persistent save-driven campaign; no fixed minute estimate is implied.",
    "chapters": "A persistent campaign divided into substantial narrative chapters.",
    "courses": "Self-contained score or traversal courses.",
    "days": "In-game days provide natural units of progress.",
    "episodes": "Persistent progress divided into levels and larger episodes.",
    "freeform": "Open-ended play without a required campaign endpoint.",
    "levels": "Self-contained stages or levels provide clear stopping points.",
    "missions": "Brief or medium-length missions surround persistent preparation.",
    "rounds": "Matches, credits or score runs provide immediate repeatable sessions.",
    "runs": "Procedural or high-stakes expeditions form the principal session unit.",
}
INTERRUPTION = {
    "high": "Turn-based, save-driven or very short rounds generally tolerate interruptions.",
    "medium": "Natural breaks exist, but a stage, chase or boss may require sustained attention.",
    "low": "Long or timing-sensitive sequences make interruptions comparatively disruptive.",
}
HANDHELD_FIT = {
    "excellent": "Native handheld design or unusually clear short-session structure.",
    "good": "Practical handheld candidate, subject to ordinary control and display preferences.",
    "conditional": "A control, sensor, display, multiplayer or language constraint deserves explicit attention.",
}
GENRES = {
    "action", "adventure", "card-game", "compilation", "fighting", "party",
    "platformer", "puzzle", "racing", "rhythm", "role-playing", "shooter",
    "simulation", "sports", "strategy", "survival-horror",
}
DEVICE_TO_PLATFORM = {
    "snes": "snes", "gbc": "gbc", "gba": "gba", "psp": "psp",
    "gc": "gc", "doom": "ms-dos", "mame2003plus": "arcade",
}

# Deliberately explicit, not fuzzy. These are modified works, not commercial
# releases and never become catalogue recommendations. A parent is used only
# for work-level exclusion where the base is unambiguous public knowledge.
HACKS = {
    "pokemon unbound": ("pokemon-unbound", "Pokémon Unbound", "pokemon-emerald"),
    "pokemon gaia": ("pokemon-gaia", "Pokémon Gaia", "pokemon-firered-leafgreen"),
    "pokemon outlaw": ("pokemon-outlaw", "Pokémon Outlaw", "pokemon-firered-leafgreen"),
}
DOOM_WORKS = {
    "doom": "doom",
    "doom2": "doom-ii",
    "tnt": "final-doom-tnt-evilution",
    "plutonia": "final-doom-the-plutonia-experiment",
}
# Some compilation filenames name a primary public work but package additional
# works. These member IDs participate in exclusion, not recommendation counts.
COLLECTION_MEMBERS = {
    "final fantasy iv the complete collection": ["final-fantasy-iv", "final-fantasy-iv-the-after-years"],
    "legend of zelda a link to the past and four swords": ["the-legend-of-zelda-a-link-to-the-past", "the-legend-of-zelda-four-swords"],
    "legend of zelda ocarina of time and master quest": ["the-legend-of-zelda-ocarina-of-time"],
}
TITLE_REPLACEMENTS = {
    "pokemon gaia v3 2": "pokemon gaia",
    "pokemon outlaw completed": "pokemon outlaw",
}
# Reviewed display-name equivalents for translated releases and unambiguous
# spelling variants. Values are looked up exactly in the same platform's DAT;
# no similarity score or prefix rule is involved.
# Filename-only evidence cannot distinguish the 2009 PSN release of PixelJunk
# Monsters Deluxe from the 2010 UCUS-98739 UMD edition. Do not attach the UMD
# year merely because it is the only year present in the UMD-oriented table.
AMBIGUOUS_EDITION_YEARS = {
    ("psp", "pixeljunk monsters deluxe"): "2009 PSN and 2010 UMD editions share a plausible filename; use the curated original PSP year, not serial-specific inference.",
}


DAT_TITLE_ALIASES = {
    ("snes", "dragon quest iii and into the legend"): "Dragon Quest III - Soshite Densetsu e...",
    ("snes", "fire emblem mystery of the emblem"): "Fire Emblem - Monshou no Nazo",
    ("snes", "go for it goemon the twinkling journey the reason i became a dancer"): "Ganbare Goemon Kirakira Douchuu - Boku ga Dancer ni Natta Wake",
    ("snes", "go for it goemon 2 the strange general mcguinness"): "Ganbare Goemon 2 - Kiteretsu Shougun McGuiness",
    ("snes", "go for it goemon 3 the mecha leg hold of jurokube shishi"): "Ganbare Goemon 3 - Shishi Juurokubee no Karakuri Manjigatame",
    ("snes", "hammer lock wrestling"): "Hammerlock Wrestling",
    ("snes", "king of demons"): "Majuu Ou",
    ("snes", "mobile suit gundam wing endless duel"): "Shin Kidou Senki Gundam W - Endless Duel",
    ("snes", "violinist of hameln"): "Hameln no Violin Hiki",
    ("snes", "wild snake"): "WildSnake",
    ("gbc", "gen the carpenter"): "Daiku no Gen-san - Kachikachi no Tonkachi ga Kachi",
    ("gba", "fire emblem the binding blade"): "Fire Emblem - Fuuin no Tsurugi",
    ("gba", "motoracer advance"): "Moto Racer Advance",
    ("gba", "ninja five 0"): "Ninja Five-O",
    ("gba", "rhythm heaven silver"): "Rhythm Tengoku",
}


@dataclass
class DatEntry:
    name: str
    platform: str
    source_id: str
    years: tuple[int, ...] = ()
    year_source_ids: tuple[str, ...] = ()
    rom_names: tuple[str, ...] = ()
    regions: tuple[str, ...] = ()

    @property
    def clean_title(self) -> str:
        return clean_dat_title(self.name)


@dataclass
class ArcadeEntry:
    romset: str
    title: str
    year: int | None
    source_id: str
    manufacturer: str | None = None
    cloneof: str | None = None

    @property
    def clean_title(self) -> str:
        return self.title


@dataclass
class MetadataRepository:
    directory: Path
    dat_entries: list[DatEntry] = field(default_factory=list)
    exact: dict[tuple[str, str], list[DatEntry]] = field(default_factory=lambda: defaultdict(list))
    normalized: dict[tuple[str, str], list[DatEntry]] = field(default_factory=lambda: defaultdict(list))
    mame: dict[str, ArcadeEntry] = field(default_factory=dict)
    fbneo: dict[str, ArcadeEntry] = field(default_factory=dict)
    source_hashes: dict[str, str] = field(default_factory=dict)

    @classmethod
    def load(cls, directory: Path) -> "MetadataRepository":
        repo = cls(directory)
        for filename, _, expected in METADATA_SPECS:
            path = directory / filename
            if not path.is_file():
                raise FileNotFoundError(f"Missing pinned metadata input: {path}")
            digest = file_sha256(path)
            if digest != expected:
                raise ValueError(f"SHA-256 mismatch for {path}: expected {expected}, got {digest}")
            repo.source_hashes[SOURCE_IDS.get(filename, filename)] = digest

        crc_years: dict[str, dict[str, set[int]]] = defaultdict(lambda: defaultdict(set))
        serial_years: dict[str, dict[str, set[int]]] = defaultdict(lambda: defaultdict(set))
        name_years: dict[str, dict[str, set[int]]] = defaultdict(lambda: defaultdict(set))
        for filename, platform in YEAR_PLATFORMS.items():
            for comment, crc, serial, year in parse_year_dat(directory / filename):
                if comment and year:
                    name_years[platform][comment.casefold()].add(year)
                if crc and year:
                    crc_years[platform][crc.upper()].add(year)
                if serial and year:
                    serial_years[platform][serial.upper()].add(year)

        for filename, platform in DAT_PLATFORMS.items():
            source_id = SOURCE_IDS[filename]
            for entry in parse_dat(
                directory / filename, platform, source_id,
                crc_years[platform], serial_years[platform], name_years[platform],
            ):
                repo.add_dat(entry)
        repo.load_mame(directory / "MAME 2003-Plus XML.xml")
        repo.load_fbneo(directory / "metadat__fbneo-split__FBNeo - Arcade Games.dat")
        return repo

    def add_dat(self, entry: DatEntry) -> None:
        self.dat_entries.append(entry)
        keys = {entry.name, *entry.rom_names}
        for key in keys:
            key = strip_known_extensions(key).casefold()
            if entry not in self.exact[(entry.platform, key)]:
                self.exact[(entry.platform, key)].append(entry)
        norm = normalise_title(entry.clean_title)
        if norm and entry not in self.normalized[(entry.platform, norm)]:
            self.normalized[(entry.platform, norm)].append(entry)

    def load_mame(self, path: Path) -> None:
        source_id = SOURCE_IDS[path.name]
        for _, element in ET.iterparse(path, events=("end",)):
            if element.tag != "game":
                continue
            romset = element.attrib.get("name", "")
            if romset:
                year = parse_year(element.findtext("year"))
                self.mame[romset] = ArcadeEntry(
                    romset=romset,
                    title=clean_dat_title(element.findtext("description") or romset),
                    year=year,
                    source_id=source_id,
                    manufacturer=element.findtext("manufacturer"),
                    cloneof=element.attrib.get("cloneof"),
                )
            element.clear()

    def load_fbneo(self, path: Path) -> None:
        # FBNeo's DAT uses the archive name inside rom(name ... .zip).
        source_id = SOURCE_IDS[path.name]
        for block in dat_blocks(path):
            name = dat_field(block, "name")
            if not name:
                continue
            year = parse_year(dat_field(block, "releaseyear"))
            for rom_name in re.findall(r'(?i)\brom\s*\([^)]*?\bname\s+"?([^\s")]+)', block):
                romset = re.sub(r"(?i)\.zip$", "", rom_name)
                self.fbneo[romset] = ArcadeEntry(
                    romset=romset,
                    title=clean_dat_title(name),
                    year=year,
                    source_id=source_id,
                    manufacturer=dat_field(block, "publisher"),
                )

    def console_match(self, platform: str, filename: str, regions: Iterable[str] = ()) -> tuple[list[DatEntry], str] | None:
        base = strip_known_extensions(PurePosixPath(filename).name)
        region_set = {region.casefold() for region in regions}

        def prefer_region(candidates: list[DatEntry]) -> list[DatEntry]:
            if not region_set:
                return candidates
            selected = [
                entry for entry in candidates
                if entry.regions and region_set.intersection(region.casefold() for region in entry.regions)
            ]
            return selected or candidates
        # Fan-translation and modification tags are metadata, not work title.
        base_without_brackets = re.sub(r"\s*\[[^\]]*\]", "", base).strip()
        exact = self.exact.get((platform, base_without_brackets.casefold()), [])
        if exact:
            return prefer_region(exact), "dat-exact-filename"
        cleaned = clean_dat_title(base_without_brackets)
        candidates = prefer_region(self.normalized.get((platform, normalise_title(cleaned)), []))
        if candidates:
            titles = {normalise_title(e.clean_title) for e in candidates}
            if len(titles) == 1:
                return candidates, "dat-conservative-normalized-exact"
        reviewed = DAT_TITLE_ALIASES.get((platform, normalise_title(cleaned)))
        if reviewed:
            candidates = prefer_region(self.normalized.get((platform, normalise_title(reviewed)), []))
            if candidates and len({normalise_title(e.clean_title) for e in candidates}) == 1:
                return candidates, "dat-reviewed-alias-exact"
        return None

    def metadata_evidence(self, platform: str, aliases: Iterable[str]) -> list[DatEntry] | list[ArcadeEntry]:
        for alias in aliases:
            norm = normalise_title(alias)
            candidates = self.normalized.get((platform, norm), [])
            if candidates and len({normalise_title(e.clean_title) for e in candidates}) == 1:
                return candidates
            if platform in {"arcade", "neogeo"}:
                arcade = [e for e in self.mame.values() if normalise_title(e.title) == norm]
                arcade.extend(e for e in self.fbneo.values() if normalise_title(e.title) == norm)
                if arcade and len({normalise_title(e.title) for e in arcade}) == 1:
                    return arcade
        return []


class AliasIndex:
    """Conservative alias lookup; ambiguous global aliases never confirm."""

    def __init__(self, works: list[dict[str, Any]]):
        self.global_names: dict[str, set[str]] = defaultdict(set)
        self.scoped: list[tuple[str, str | None, set[str], set[str], str]] = []
        for work in works:
            self.global_names[normalise_title(work["title"])].add(work["id"])
            for alias in work["aliases"]:
                name = alias["name"]
                platforms = set(alias.get("platforms", []))
                regions = {x.casefold() for x in alias.get("regions", [])}
                if platforms:
                    for platform in platforms:
                        self.scoped.append((normalise_title(name), platform, platforms, regions, work["id"]))
                else:
                    self.global_names[normalise_title(name)].add(work["id"])

    def lookup(self, title: str, platform: str, regions: Iterable[str] = ()) -> str | None:
        norm = normalise_title(title)
        region_set = {x.casefold() for x in regions}
        exact_region = {
            work_id for name, p, _, wanted, work_id in self.scoped
            if name == norm and p == platform and wanted and bool(region_set & wanted)
        }
        if len(exact_region) == 1:
            return next(iter(exact_region))
        exact_platform = {
            work_id for name, p, _, wanted, work_id in self.scoped
            if name == norm and p == platform and not wanted
        }
        # A platform+region alias may also be valid if the scan omitted region.
        if not exact_platform and not region_set:
            exact_platform = {
                work_id for name, p, _, _, work_id in self.scoped
                if name == norm and p == platform
            }
        if len(exact_platform) == 1:
            return next(iter(exact_platform))
        if exact_region or exact_platform:
            return None
        global_matches = self.global_names.get(norm, set())
        if len(global_matches) == 1:
            return next(iter(global_matches))
        return None


def file_sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def fetch_metadata(directory: Path) -> None:
    directory.mkdir(parents=True, exist_ok=True)
    for filename, repo_path, expected in METADATA_SPECS:
        destination = directory / filename
        if destination.exists() and file_sha256(destination) == expected:
            continue
        url = LIBRETRO_BASE + "/".join(urllib.parse.quote(part) for part in repo_path.split("/"))
        temporary = destination.with_suffix(destination.suffix + ".tmp")
        try:
            with urllib.request.urlopen(url, timeout=90) as response, temporary.open("wb") as output:
                while block := response.read(1024 * 1024):
                    output.write(block)
            actual = file_sha256(temporary)
            if actual != expected:
                raise ValueError(f"Downloaded SHA-256 mismatch for {repo_path}: {actual}")
            temporary.replace(destination)
        finally:
            if temporary.exists():
                temporary.unlink()


def dat_blocks(path: Path) -> Iterable[str]:
    text = path.read_text(encoding="utf-8-sig", errors="strict")
    yield from re.findall(r"(?ms)^game\s*\(\s*\n(.*?)^\)\s*", text)


def dat_field(block: str, key: str) -> str | None:
    match = re.search(rf'(?m)^\s*{re.escape(key)}\s+(?:"([^"]*)"|([^\s]+))', block)
    if not match:
        return None
    return match.group(1) if match.group(1) is not None else match.group(2)


def parse_year(value: str | None) -> int | None:
    if value and re.fullmatch(r"(?:19|20)\d{2}", value.strip()):
        return int(value.strip())
    return None


def parse_year_dat(path: Path) -> Iterable[tuple[str | None, str | None, str | None, int | None]]:
    for block in dat_blocks(path):
        comment = dat_field(block, "comment")
        year = parse_year(dat_field(block, "releaseyear"))
        crc_match = re.search(r'(?i)\bcrc\s+([0-9A-Fa-f]+)', block)
        serial_match = re.search(r'(?i)\bserial\s+"([^"]+)"', block)
        yield comment, crc_match.group(1) if crc_match else None, serial_match.group(1) if serial_match else None, year


def parse_dat(
    path: Path,
    platform: str,
    source_id: str,
    crc_years: dict[str, set[int]],
    serial_years: dict[str, set[int]],
    name_years: dict[str, set[int]],
) -> Iterable[DatEntry]:
    for block in dat_blocks(path):
        name = dat_field(block, "name")
        if not name:
            continue
        rom_names = tuple(re.findall(r'(?im)^\s*rom\s*\([^)]*?\bname\s+"([^"]+)"', block))
        # A ROM's display name may itself contain parentheses (for example
        # "(USA)"), so do not stop CRC extraction at the first closing brace.
        crcs = re.findall(r'(?i)\bcrc\s+([0-9A-Fa-f]+)', block)
        serials = re.findall(r'(?i)\bserial\s+"([^"]+)"', block)
        linked_years = {year for crc in crcs for year in crc_years.get(crc.upper(), set())}
        linked_years.update(year for serial in serials for year in serial_years.get(serial.upper(), set()))
        linked_years.update(name_years.get(name.casefold(), set()))
        direct_year = parse_year(dat_field(block, "releaseyear"))
        years = sorted({*linked_years, *([direct_year] if direct_year is not None else [])})
        year_sources = tuple([f"libretro-releaseyear-{platform}"] if linked_years else [])
        regions = tuple(filter(None, re.split(r"\s+/\s+", dat_field(block, "region") or "")))
        yield DatEntry(
            name=name, platform=platform, source_id=source_id, years=tuple(years),
            year_source_ids=year_sources, rom_names=rom_names, regions=regions,
        )


def strip_known_extensions(name: str) -> str:
    result = name
    extensions = {".zip", ".7z", ".rar", ".sfc", ".smc", ".gb", ".gbc", ".gba", ".iso", ".cso", ".rvz", ".gcm", ".wad", ".iwad", ".pk3", ".pk4", ".chd", ".cue"}
    while PurePosixPath(result).suffix.lower() in extensions:
        result = result[: -len(PurePosixPath(result).suffix)]
    return result


def clean_dat_title(name: str) -> str:
    """Remove trailing release/set tags, preserving the searchable base title.

    This is intentionally only a title normalizer, never a fuzzy matcher. It is
    used after exact filename lookup or to build exact normalized alias keys.
    """
    title = re.sub(r"\s*\[[^\]]*\]", "", name).strip()
    # No-Intro/MAME suffix tags are release information. Titles with meaningful
    # interior parentheses are untouched; only consecutive trailing tags drop.
    while True:
        updated = re.sub(r"\s*\([^()]*\)\s*$", "", title).strip()
        if updated == title:
            break
        title = updated
    title = re.sub(r"\s+", " ", title).strip()
    title = re.sub(r"^(.+?),\s*(The|An|A)(?=\s+[-:]\s+)", r"\2 \1", title, flags=re.I)
    match = re.match(r"^(.+),\s*(The|An|A)$", title, flags=re.I)
    if match:
        title = f"{match.group(2)} {match.group(1)}"
    return title


def normalise_title(value: str) -> str:
    value = unicodedata.normalize("NFKD", value)
    value = "".join(char for char in value if not unicodedata.combining(char))
    value = value.casefold().replace("&", " and ")
    value = re.sub(r"\bvs\.?\b", "vs", value)
    value = re.sub(r"[^a-z0-9]+", " ", value)
    tokens = value.strip().split()
    if len(tokens) > 1 and tokens[0] in {"the", "a", "an"}:
        tokens = tokens[1:]
    return " ".join(tokens)


def slugify(value: str) -> str:
    return normalise_title(value).replace(" ", "-")


def work_alias_names(work: dict[str, Any]) -> list[str]:
    return list(dict.fromkeys([work["title"], *(a["name"] for a in work["aliases"])]))


def source_registry(metadata: MetadataRepository) -> dict[str, Any]:
    sources: dict[str, Any] = {
        "original-curation-v1": {
            "type": "original-editorial",
            "revision": CURATION_REVISION,
            "url": None,
            "license": LICENSE,
            "notes": "Original concise descriptions, mechanics, genres, aliases, series and session-fit judgments; no scraped prose.",
        }
    }
    for filename, repo_path, _ in METADATA_SPECS:
        source_id = SOURCE_IDS.get(filename)
        if not source_id:
            continue
        sources[source_id] = {
            "type": "offline-build-metadata",
            "repository": "libretro/libretro-database",
            "commit": LIBRETRO_COMMIT,
            "path": repo_path,
            "url": LIBRETRO_BASE + "/".join(urllib.parse.quote(part) for part in repo_path.split("/")),
            "retrieved_on": METADATA_RETRIEVED_ON,
            "sha256": metadata.source_hashes[source_id],
            "license": LICENSE,
            "license_url": LICENSE_URL,
            "notes": "Only identity/release fields and exact lookup keys are transformed; no ROM contents or thumbnails are used.",
        }
    return dict(sorted(sources.items()))


def build_public_catalogue(metadata: MetadataRepository) -> dict[str, Any]:
    works = []
    for seed in sorted(CURATED_WORKS, key=lambda item: item["id"]):
        aliases = sorted(seed["aliases"], key=lambda a: (normalise_title(a["name"]), a["name"], a.get("platforms", []), a.get("regions", [])))
        releases = []
        for release in sorted(seed["releases"], key=lambda r: (r["year"], r["platform"])):
            platform = release["platform"]
            aliases_for_platform = [seed["title"]]
            aliases_for_platform.extend(
                alias["name"] for alias in aliases
                if not alias.get("platforms") or platform in alias["platforms"]
            )
            evidence = metadata.metadata_evidence(platform, aliases_for_platform)
            evidence_sources = sorted({source for e in evidence for source in (e.source_id, *getattr(e, "year_source_ids", ()))})
            if (platform, normalise_title(seed["title"])) in AMBIGUOUS_EDITION_YEARS:
                evidence_sources = [source for source in evidence_sources if source != f"libretro-releaseyear-{platform}"]
            metadata_titles = sorted({e.clean_title for e in evidence})
            releases.append({
                "platform": platform,
                "year": release["year"],
                "title": metadata_titles[0] if len(metadata_titles) == 1 else seed["title"],
                "source_ids": list(dict.fromkeys(["original-curation-v1", *evidence_sources])),
                "confidence": "high" if evidence else "medium",
            })
        work = {
            "id": seed["id"],
            "title": seed["title"],
            "kind": seed["kind"],
            "series": seed["series"],
            "aliases": aliases,
            "releases": releases,
            "genres": sorted(seed["genres"]),
            "mechanics": sorted(seed["mechanics"]),
            "description": seed["description"],
            "session_fit": seed["session_fit"],
            "included_work_ids": sorted(seed["included_work_ids"]),
            "recommendation_eligible": seed["kind"] == "game",
            "confidence": "high",
            "provenance": [{
                "source_id": "original-curation-v1",
                "fields": ["title", "kind", "series", "aliases", "genres", "mechanics", "description", "session_fit", "included_work_ids"],
                "confidence": "high",
            }],
            "artwork": {"kind": "generated-placeholder", "uri": None},
        }
        works.append(work)
    return {
        "schema_version": SCHEMA_VERSION,
        "catalogue_revision": CURATION_REVISION,
        "title": "Generic retro work catalogue",
        "deterministic": True,
        "license": {"spdx": LICENSE, "url": LICENSE_URL, "attribution": ATTRIBUTION},
        "scope": {
            "minimum_original_year": MIN_ORIGINAL_YEAR,
            "maximum_original_year": MAX_ORIGINAL_YEAR,
            "rule": "Original platform releases from 1975 through 2011 on the declared legacy platforms; this is a catalogue boundary, not a claim about emulation support.",
            "recommendation_rule": "Only kind=game and recommendation_eligible=true; compilations and modified works never multiply recommendations.",
            "ownership_rule": "Catalogue membership never asserts ownership. Filename-only device joins are separate private evidence.",
        },
        "sources": source_registry(metadata),
        "platforms": dict(sorted(PLATFORMS.items())),
        "taxonomy": {
            "genres": sorted(GENRES),
            "mechanics": dict(sorted(MECHANICS.items())),
            "session_shapes": SESSION_SHAPES,
            "interruption_tolerance": INTERRUPTION,
            "handheld_fit": HANDHELD_FIT,
        },
        "works": works,
        "discovery_pool": [],
    }


def unresolved_entry(title: dict[str, Any], reason: str) -> dict[str, Any]:
    return {
        "device_entry_id": title["id"],
        "system": title["system"],
        "original_filename": title["original_filename"],
        "relative_path": title["relative_path"],
        "status": "unresolved",
        "canonical_work_id": None,
        "catalogue_work_id": None,
        "resolved_title": None,
        "release": None,
        "match": {"method": None, "confidence": "none", "source_ids": [], "reason": reason},
        "variant": make_variant(title, "standard"),
        "recommendation_eligible": False,
        "content_verified": False,
    }


def make_variant(title: dict[str, Any], kind: str, included: Iterable[str] = (), parent: str | None = None) -> dict[str, Any]:
    metadata = title.get("metadata", {})
    return {
        "kind": kind,
        "regions": metadata.get("regions", []),
        "languages": metadata.get("languages", []),
        "translation_languages": metadata.get("translation_languages", []),
        "fan_translations": metadata.get("fan_translations", []),
        "modifications": metadata.get("modifications", []),
        "rom_flags": metadata.get("rom_flags", []),
        "revision": metadata.get("revision"),
        "disc_number": None,
        "included_work_ids": sorted(set(included)),
        "parent_work_id": parent,
        "mame_romset": metadata.get("mame_romset"),
        "mame_cloneof": None,
    }


def resolve_hack(title: dict[str, Any]) -> dict[str, Any] | None:
    base = strip_known_extensions(title["original_filename"])
    normalized = normalise_title(base.replace("_", " "))
    normalized = TITLE_REPLACEMENTS.get(normalized, normalized)
    # Version suffixes are stripped only after the exact hack name is known.
    for key, (canonical_id, display, parent) in HACKS.items():
        if normalized == key or (normalized.startswith(key + " v") and re.fullmatch(rf"{re.escape(key)} v[0-9 ]+(?:expansion fix patch c)?", normalized)):
            return {
                "device_entry_id": title["id"], "system": title["system"],
                "original_filename": title["original_filename"], "relative_path": title["relative_path"],
                "status": "resolved_modified_work", "canonical_work_id": canonical_id,
                "catalogue_work_id": None, "resolved_title": display, "release": None,
                "match": {"method": "curated-hack-name-exact", "confidence": "high", "source_ids": ["original-curation-v1"], "reason": "Exact known modified-work title; base relationship is curated, not inferred by similarity."},
                "variant": make_variant(title, "hack", parent=parent),
                "recommendation_eligible": False, "content_verified": False,
            }
    return None


def resolve_device(metadata: MetadataRepository, aliases: AliasIndex, device: dict[str, Any], public: dict[str, Any]) -> dict[str, Any]:
    public_by_id = {work["id"]: work for work in public["works"]}
    disc_by_entry: dict[str, int] = {}
    for group in device.get("relationships", {}).get("multidisc", []):
        for disc in group.get("discs", []):
            disc_by_entry[disc["id"]] = disc["disc_number"]
    entries = []
    previous_mame_lookups = 0
    for title in device["titles"]:
        system = title["system"]
        platform = DEVICE_TO_PLATFORM[system]
        hack = resolve_hack(title) if system == "gba" else None
        if hack:
            result = hack
        elif system == "mame2003plus":
            romset = title["metadata"]["mame_romset"]
            arcade = metadata.mame.get(romset) or metadata.fbneo.get(romset)
            if not arcade:
                result = unresolved_entry(title, "ROM-set ID absent from both pinned MAME 2003-Plus and FBNeo metadata.")
            else:
                if title.get("title_source") == "romset_id":
                    previous_mame_lookups += 1
                catalogue_id = aliases.lookup(arcade.title, "arcade")
                canonical_id = catalogue_id or slugify(arcade.title)
                variant = make_variant(title, "standard")
                variant["mame_cloneof"] = arcade.cloneof
                result = {
                    "device_entry_id": title["id"], "system": system,
                    "original_filename": title["original_filename"], "relative_path": title["relative_path"],
                    "status": "resolved_catalogue" if catalogue_id else "resolved_metadata_only",
                    "canonical_work_id": canonical_id, "catalogue_work_id": catalogue_id,
                    "resolved_title": arcade.title,
                    "release": {"platform": "arcade", "year": arcade.year, "source_ids": [arcade.source_id]},
                    "match": {"method": "mame-romset-exact" if romset in metadata.mame else "fbneo-romset-exact", "confidence": "high", "source_ids": [arcade.source_id], "reason": "Exact ROM-set ID; no archive contents or hashes were inspected."},
                    "variant": variant,
                    "recommendation_eligible": bool(catalogue_id and public_by_id[catalogue_id]["recommendation_eligible"]),
                    "content_verified": False,
                }
        elif system == "doom":
            base = strip_known_extensions(title["original_filename"]).casefold()
            work_id = DOOM_WORKS.get(base)
            if not work_id:
                result = unresolved_entry(title, "Unrecognised Doom mod/IWAD filename; no title, base game or genre inferred.")
            else:
                work = public_by_id[work_id]
                result = {
                    "device_entry_id": title["id"], "system": system,
                    "original_filename": title["original_filename"], "relative_path": title["relative_path"],
                    "status": "resolved_catalogue", "canonical_work_id": work_id, "catalogue_work_id": work_id,
                    "resolved_title": work["title"], "release": {"platform": "ms-dos", "year": work["releases"][0]["year"], "source_ids": ["original-curation-v1"], "year_basis": "original-curation-v1-standard-iwad-name"},
                    "match": {"method": "canonical-iwad-filename-exact", "confidence": "medium", "source_ids": ["original-curation-v1"], "reason": "Standard IWAD filename convention; contents could differ and were not inspected."},
                    "variant": make_variant(title, "standard"), "recommendation_eligible": True, "content_verified": False,
                }
        else:
            match = metadata.console_match(platform, title["original_filename"], title.get("metadata", {}).get("regions", []))
            if not match:
                # Exact curated aliases can cover unmodified works absent from a
                # DAT, but never turn a vague prefix into a confirmed match.
                catalogue_id = aliases.lookup(title["title"], platform, title.get("metadata", {}).get("regions", []))
                if catalogue_id:
                    work = public_by_id[catalogue_id]
                    result = {
                        "device_entry_id": title["id"], "system": system,
                        "original_filename": title["original_filename"], "relative_path": title["relative_path"],
                        "status": "resolved_catalogue", "canonical_work_id": catalogue_id, "catalogue_work_id": catalogue_id,
                        "resolved_title": work["title"], "release": {"platform": platform, "year": None, "source_ids": ["original-curation-v1"]},
                        "match": {"method": "curated-alias-exact", "confidence": "high", "source_ids": ["original-curation-v1"], "reason": "Exact scoped alias, with no fuzzy or prefix comparison."},
                        "variant": make_variant(title, "compilation" if work["kind"] == "compilation" else "standard", work["included_work_ids"]),
                        "recommendation_eligible": work["recommendation_eligible"], "content_verified": False,
                    }
                else:
                    result = unresolved_entry(title, "No exact pinned DAT entry or unambiguous curated alias.")
            else:
                dat_entries, method = match
                titles = sorted({e.clean_title for e in dat_entries})
                resolved_title = titles[0] if len(titles) == 1 else title["title"]
                regions = title.get("metadata", {}).get("regions", [])
                catalogue_id = aliases.lookup(resolved_title, platform, regions)
                canonical_id = catalogue_id or slugify(resolved_title)
                years = sorted({year for e in dat_entries for year in e.years})
                source_ids = sorted({source for e in dat_entries for source in (e.source_id, *e.year_source_ids)})
                edition_note = AMBIGUOUS_EDITION_YEARS.get((platform, normalise_title(resolved_title)))
                if edition_note:
                    years = []
                    source_ids = [source for source in source_ids if source != f"libretro-releaseyear-{platform}"]
                included: list[str] = []
                kind = "standard"
                if catalogue_id:
                    work = public_by_id[catalogue_id]
                    kind = "compilation" if work["kind"] == "compilation" else "standard"
                    included.extend(work["included_work_ids"])
                collection_key = normalise_title(resolved_title)
                if collection_key in COLLECTION_MEMBERS:
                    kind = "compilation"
                    included.extend(COLLECTION_MEMBERS[collection_key])
                result = {
                    "device_entry_id": title["id"], "system": system,
                    "original_filename": title["original_filename"], "relative_path": title["relative_path"],
                    "status": "resolved_catalogue" if catalogue_id else "resolved_metadata_only",
                    "canonical_work_id": canonical_id, "catalogue_work_id": catalogue_id,
                    "resolved_title": resolved_title,
                    "release": {"platform": platform, "year": years[0] if len(years) == 1 else None, "source_ids": source_ids},
                    "match": {"method": method, "confidence": "high", "source_ids": source_ids, "reason": "Exact filename or conservative normalized DAT alias; no content verification performed."},
                    "variant": make_variant(title, kind, included),
                    "recommendation_eligible": bool(catalogue_id and public_by_id[catalogue_id]["recommendation_eligible"]),
                    "content_verified": False,
                }
                if edition_note:
                    result["match"]["reason"] += " " + edition_note
        if result["release"] and result["release"]["year"] is None and result["catalogue_work_id"]:
            curated_work = public_by_id[result["catalogue_work_id"]]
            curated_release = next(
                (release for release in curated_work["releases"] if release["platform"] == result["release"]["platform"]),
                None,
            )
            if curated_release:
                result["release"]["year"] = curated_release["year"]
                result["release"]["year_basis"] = "original-curation-v1-after-exact-work-join"
                result["release"]["source_ids"] = sorted(set(result["release"]["source_ids"] + ["original-curation-v1"]))
        if result["release"]:
            result["release"].setdefault(
                "year_basis",
                "offline-metadata-exact-key" if result["release"]["year"] is not None else "unavailable-not-inferred",
            )
        if result["device_entry_id"] in disc_by_entry:
            result["variant"]["disc_number"] = disc_by_entry[result["device_entry_id"]]
            if result["variant"]["kind"] == "standard":
                result["variant"]["kind"] = "multidisc"
        entries.append(result)

    present: set[str] = set()
    for entry in entries:
        if entry["canonical_work_id"]:
            present.add(entry["canonical_work_id"])
        if entry["catalogue_work_id"]:
            present.add(entry["catalogue_work_id"])
        present.update(entry["variant"]["included_work_ids"])
        if entry["variant"]["parent_work_id"]:
            present.add(entry["variant"]["parent_work_id"])
    # Cross-platform collection IDs always propagate even when the collection
    # resolved only to generic DAT metadata rather than a curated public work.
    for work in public["works"]:
        if work["id"] in present:
            present.update(work["included_work_ids"])

    status_counts = Counter(entry["status"] for entry in entries)
    per_system = {}
    for system in sorted(DEVICE_TO_PLATFORM):
        subset = [e for e in entries if e["system"] == system]
        per_system[system] = {
            "total": len(subset),
            **dict(sorted(Counter(e["status"] for e in subset).items())),
            "unresolved": sum(e["status"] == "unresolved" for e in subset),
            "catalogue_enriched": sum(e["status"] == "resolved_catalogue" for e in subset),
            "with_year": sum(bool(e["release"] and e["release"]["year"] is not None) for e in subset),
            "resolved_without_year": sum(bool(e["status"] != "unresolved" and (not e["release"] or e["release"]["year"] is None)) for e in subset),
        }
    return {
        "schema_version": SCHEMA_VERSION,
        "catalogue_revision": CURATION_REVISION,
        "private": True,
        "distribution": "Local personal import. Do not publish or bundle in public distributions.",
        "source_device_sha256": None,
        "limitations": [
            "Resolution is a filename-to-metadata join, not proof of ownership, playability, contents, region, completeness or authenticity.",
            "No ROM/archive/disc contents, hashes or thumbnails were accessed; content_verified is false for every entry.",
            "resolved_metadata_only entries have no curated genres or mechanics and are not recommendation eligible.",
            "unresolved entries retain explicit null identity and cannot inherit public work metadata.",
            "MAME cloneof is retained as a relationship, not blindly collapsed into a parent title.",
            "Fan translations and modifications are preserved; modified works and compilations are not recommendation eligible.",
        ],
        "summary": {
            "device_entries": len(entries),
            **dict(sorted(status_counts.items())),
            "resolved_total": len(entries) - status_counts["unresolved"],
            "unresolved": status_counts["unresolved"],
            "resolved_with_year": sum(bool(e["release"] and e["release"]["year"] is not None) for e in entries),
            "resolved_without_year": sum(bool(e["status"] != "unresolved" and (not e["release"] or e["release"]["year"] is None)) for e in entries),
            "curated_year_fallbacks_after_exact_join": sum(bool(e["release"] and e["release"].get("year_basis") == "original-curation-v1-after-exact-work-join") for e in entries),
            "unique_canonical_works_present": len(present),
            "unique_catalogue_works_joined": len({e["catalogue_work_id"] for e in entries if e["catalogue_work_id"]}),
            "recommendation_eligible_device_entries": sum(e["recommendation_eligible"] for e in entries),
            "unique_recommendation_eligible_works": len({e["canonical_work_id"] for e in entries if e["recommendation_eligible"]}),
            "fan_translation_entries_preserved": sum(bool(e["variant"]["fan_translations"]) for e in entries),
            "modified_work_entries_excluded": sum(e["variant"]["kind"] == "hack" for e in entries),
            "compilation_entries_excluded": sum(e["variant"]["kind"] == "compilation" for e in entries),
            "multidisc_files_grouped": sum(e["variant"]["kind"] == "multidisc" for e in entries),
            "mame_bare_romset_ids_newly_labelled": previous_mame_lookups,
            "per_system": per_system,
        },
        "entries": entries,
        "present_work_ids": sorted(present),
        "unresolved_entry_ids": [e["device_entry_id"] for e in entries if e["status"] == "unresolved"],
    }


def apply_discovery(public: dict[str, Any], resolution: dict[str, Any] | None) -> dict[str, Any]:
    present = set(resolution["present_work_ids"]) if resolution else set()
    pool = []
    excluded = []
    for seed in sorted(CURATED_WORKS, key=lambda w: w["id"]):
        if not seed["discovery"]:
            continue
        if seed["id"] in present:
            excluded.append({"work_id": seed["id"], "basis": "resolved-work-or-compilation-member"})
            continue
        item = {"work_id": seed["id"], "reason": seed["discovery"]["reason"]}
        if seed["discovery"].get("language_note"):
            item["language_note"] = seed["discovery"]["language_note"]
        item["absence_evidence"] = "work-level-exclusion-passed" if resolution else "not-evaluated-no-device-input"
        pool.append(item)
    public["discovery_pool"] = pool
    return {"included": len(pool), "excluded_present": excluded, "evaluated_against_device": resolution is not None}


def build_steam(hours_path: Path, tags_path: Path) -> dict[str, Any]:
    def rows(path: Path) -> tuple[list[str], list[list[str]]]:
        with path.open("r", encoding="utf-8-sig", newline="") as handle:
            reader = csv.reader(handle)
            header = next(reader)
            values = list(reader)
        for line_number, row in enumerate(values, 2):
            if len(row) != len(header):
                raise ValueError(f"{path}: row {line_number} has {len(row)} columns, expected {len(header)}")
        return header, values

    hours_header, hours_rows = rows(hours_path)
    tags_header, tags_rows = rows(tags_path)
    required = ["game", "id", "hours"]
    if hours_header[:3] != required or tags_header[:3] != required:
        raise ValueError("Both Steam exports must begin with game,id,hours")
    if "1980s" not in tags_header:
        raise ValueError("Rich Steam export has no 1980s boundary column")
    preference_start = tags_header.index("1980s")
    # Slice by index, not by unique column name: earlier co-op/early-access/
    # online-co-op columns are capability flags, while later duplicates are tags.
    preference_columns = [(index, name.strip()) for index, name in enumerate(tags_header) if index >= preference_start and name.strip()]

    hours_by_id: dict[str, list[str]] = {}
    for row in hours_rows:
        app_id = row[1].strip()
        if not app_id.isdigit() or app_id in hours_by_id:
            raise ValueError(f"Invalid or duplicate app ID in newer hours export: {app_id!r}")
        hours_by_id[app_id] = row
    tags_by_id: dict[str, list[str]] = {}
    for row in tags_rows:
        app_id = row[1].strip()
        if not app_id.isdigit() or app_id in tags_by_id:
            raise ValueError(f"Invalid or duplicate app ID in rich tags export: {app_id!r}")
        tags_by_id[app_id] = row

    apps = []
    for app_id in sorted(hours_by_id, key=int):
        newer = hours_by_id[app_id]
        rich = tags_by_id.get(app_id)
        raw_hours = newer[2].strip()
        if raw_hours:
            try:
                hours = Decimal(raw_hours)
                if not hours.is_finite() or hours < 0:
                    raise InvalidOperation
                minutes = int((hours * 60).quantize(Decimal("1"), rounding=ROUND_HALF_UP))
            except InvalidOperation as exc:
                raise ValueError(f"Invalid hours for app {app_id}: {raw_hours!r}") from exc
        else:
            minutes = None
        tags = sorted({name for index, name in preference_columns if rich is not None and rich[index].strip().casefold() == "x"})
        apps.append({
            "app_id": int(app_id),
            "name": newer[0].strip(),
            "playtime_minutes": minutes,
            "playtime_status": "reported" if minutes is not None else "not_reported",
            "preference_tags": tags,
            "tag_evidence_status": "available" if rich is not None else "not_in_rich_export",
        })
    return {
        "schema_version": SCHEMA_VERSION,
        "private": True,
        "distribution": "Local personal playtime evidence. Do not publish or use as the synthetic demo.",
        "normalization": {
            "merge_key": "app_id",
            "hours_precedence": "newer hours export wins for every matching app, including an empty hours cell",
            "playtime_unit": "whole minutes, rounded half-up from source decimal hours; null is not zero",
            "preference_tag_rule": "x-valued columns by index beginning at the first 1980s column; earlier controller/family/demo/capability columns excluded",
            "ranking_rule": "Apps are sorted by numeric app ID only; no rankings, scores, retro tiers or taste weights are generated",
        },
        "source_evidence": {
            "hours_rows": len(hours_rows), "rich_tag_rows": len(tags_rows),
            "hours_sha256": file_sha256(hours_path), "rich_tags_sha256": file_sha256(tags_path),
            "rich_tag_column_count": len(preference_columns),
            "preference_start_column_zero_based": preference_start,
        },
        "summary": {
            "apps": len(apps),
            "with_reported_playtime": sum(a["playtime_minutes"] is not None for a in apps),
            "without_reported_playtime": sum(a["playtime_minutes"] is None for a in apps),
            "with_rich_tag_evidence": sum(a["tag_evidence_status"] == "available" for a in apps),
            "without_rich_tag_evidence": sum(a["tag_evidence_status"] != "available" for a in apps),
        },
        "apps": apps,
    }


def build_demo(public: dict[str, Any]) -> dict[str, Any]:
    # Entirely fictional apps and activity. IDs are strings so they cannot be
    # mistaken for Steam app IDs or a transformed personal profile.
    samples = [
        ("synthetic:deck", "Example Deck Expedition", 940, ["deckbuilding", "roguelike", "turn-based"]),
        ("synthetic:tactics", "Example Grid Command", 610, ["tactical rpg", "turn-based strategy", "grid-based movement"]),
        ("synthetic:shmup", "Example Star Barrage", 275, ["shoot 'em up", "score attack", "arcade"]),
        ("synthetic:explore", "Example Underground Map", 1320, ["exploration", "metroidvania", "atmospheric"]),
        ("synthetic:coop", "Example Couch Quest", 480, ["local co-op", "co-op campaign", "action"]),
        ("synthetic:survival", "Example Winter Stores", 350, ["survival", "resource management", "crafting"]),
    ]
    eligible = [w["id"] for w in public["works"] if w["recommendation_eligible"]]
    return {
        "schema_version": SCHEMA_VERSION,
        "synthetic": True,
        "anonymised": True,
        "notice": "Entirely fictional demonstration data. No device inventory, Steam app IDs, personal hours, rankings or imported history.",
        "profile": {"id": "synthetic:player", "display_name": "Demo Player"},
        "taste_anchor_evidence": [
            {"anchor_id": app_id, "label": name, "synthetic_playtime_minutes": minutes, "preference_tags": tags}
            for app_id, name, minutes, tags in samples
        ],
        "example_candidate_work_ids": [
            work_id for work_id in ["mega-man-battle-network", "advance-wars", "ikaruga", "super-metroid", "final-fight", "survival-kids"]
            if work_id in eligible
        ],
    }


CSV_FIELDS = ["title", "platform", "filename", "relative_path", "work_id"]
# Preserve source display names except where a reviewed alias correction needs
# the canonical English title for upload/display fidelity.
CSV_CANONICAL_TITLE_WORKS = {"final-fantasy-type-0"}


def library_csv_rows(device: dict[str, Any], resolution: dict[str, Any], public: dict[str, Any]) -> list[dict[str, str]]:
    by_entry = {entry["device_entry_id"]: entry for entry in resolution["entries"]}
    public_by_id = {work["id"]: work for work in public["works"]}
    rows = []
    for source in device["titles"]:
        resolved = by_entry[source["id"]]
        work_id = resolved["canonical_work_id"] or ""
        title = source["title"]
        if work_id in CSV_CANONICAL_TITLE_WORKS:
            title = public_by_id[work_id]["title"]
        rows.append({
            "title": title,
            "platform": source["system"],
            "filename": source["original_filename"],
            "relative_path": source["relative_path"],
            "work_id": work_id,
        })
    return rows


def write_library_csv(path: Path, rows: list[dict[str, str]]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=CSV_FIELDS, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def validate_public(public: dict[str, Any]) -> dict[str, Any]:
    errors: list[str] = []
    works = public["works"]
    ids = [work["id"] for work in works]
    global_alias_owners: dict[str, set[str]] = defaultdict(set)
    for work in works:
        global_alias_owners[normalise_title(work["title"])].add(work["id"])
        for alias in work["aliases"]:
            if not alias.get("platforms"):
                global_alias_owners[normalise_title(alias["name"])].add(work["id"])
    if len(ids) != len(set(ids)):
        errors.append("Duplicate canonical work IDs")
    for work in works:
        # Keep stable imported slugs, including leading articles such as the-legend-of-zelda.
        if not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", work["id"]):
            errors.append(f"Unstable/non-slug work ID: {work['id']}")
        if not work["description"] or len(work["description"]) > 320:
            errors.append(f"Missing or overlong original description: {work['id']}")
        if not work["genres"] and work["kind"] == "game":
            errors.append(f"Curated game without genre: {work['id']}")
        unknown_mechanics = set(work["mechanics"]) - set(public["taxonomy"]["mechanics"])
        unknown_genres = set(work["genres"]) - GENRES
        if unknown_mechanics or unknown_genres:
            errors.append(f"Unknown taxonomy values on {work['id']}: {unknown_mechanics | unknown_genres}")
        if work["session_fit"]["session"] not in SESSION_SHAPES:
            errors.append(f"Unknown session shape on {work['id']}")
        if work["session_fit"]["interruption_tolerance"] not in INTERRUPTION:
            errors.append(f"Unknown interruption tolerance on {work['id']}")
        if work["session_fit"]["handheld_fit"] not in HANDHELD_FIT:
            errors.append(f"Unknown handheld fit on {work['id']}")
        for release in work["releases"]:
            if release["platform"] not in PLATFORMS:
                errors.append(f"Unknown platform on {work['id']}: {release['platform']}")
            if not MIN_ORIGINAL_YEAR <= release["year"] <= MAX_ORIGINAL_YEAR:
                errors.append(f"Out-of-scope release year on {work['id']}: {release['year']}")
        seen_aliases: set[tuple[str, tuple[str, ...], tuple[str, ...]]] = set()
        for alias in work["aliases"]:
            alias_key = (
                normalise_title(alias["name"]),
                tuple(alias.get("platforms", [])),
                tuple(alias.get("regions", [])),
            )
            if not alias_key[0]:
                errors.append(f"Empty normalized alias on {work['id']}")
            if alias_key in seen_aliases:
                errors.append(f"Duplicate alias scope on {work['id']}: {alias['name']}")
            seen_aliases.add(alias_key)
            if set(alias) - {"name", "kind", "platforms", "regions"}:
                errors.append(f"Unknown alias fields on {work['id']}")
            unknown_platforms = set(alias.get("platforms", [])) - set(PLATFORMS)
            if unknown_platforms:
                errors.append(f"Unknown alias platform on {work['id']}: {sorted(unknown_platforms)}")
    discovery_ids = [item["work_id"] for item in public["discovery_pool"]]
    if len(discovery_ids) != len(set(discovery_ids)):
        errors.append("Duplicate discovery IDs")
    missing_discovery = set(discovery_ids) - set(ids)
    if missing_discovery:
        errors.append(f"Discovery references absent works: {sorted(missing_discovery)}")
    forbidden_keys = {"device_entry_id", "original_filename", "relative_path", "playtime_minutes", "app_id"}
    def walk(value: Any, path: str = "") -> None:
        if isinstance(value, dict):
            for key, child in value.items():
                if key in forbidden_keys:
                    errors.append(f"Personal/inventory field in public catalogue at {path}/{key}")
                walk(child, f"{path}/{key}")
        elif isinstance(value, list):
            for index, child in enumerate(value):
                walk(child, f"{path}/{index}")
    walk(public)
    return {
        "errors": errors,
        "public": {
            "canonical_works": len(works),
            "recommendation_eligible_works": sum(w["recommendation_eligible"] for w in works),
            "compilations": sum(w["kind"] == "compilation" for w in works),
            "works_with_original_description_and_mechanics": sum(bool(w["description"] and w["mechanics"]) for w in works),
            "release_records": sum(len(w["releases"]) for w in works),
            "release_records_with_exact_offline_metadata": sum(any(s != "original-curation-v1" for s in r["source_ids"]) for w in works for r in w["releases"]),
            "release_records_curation_only": sum(not any(s != "original-curation-v1" for s in r["source_ids"]) for w in works for r in w["releases"]),
            "aliases": sum(len(w["aliases"]) for w in works),
            "ambiguous_global_aliases_fail_closed": sorted(name for name, owners in global_alias_owners.items() if len(owners) > 1),
            "works_without_series": sum(w["series"] is None for w in works),
            "discovery_candidates_in_output": len(discovery_ids),
            "mechanics_in_use": len({m for w in works for m in w["mechanics"]}),
            "platforms_in_use": len({r["platform"] for w in works for r in w["releases"]}),
        },
    }


def validate_resolution(public: dict[str, Any], resolution: dict[str, Any], discovery: dict[str, Any]) -> dict[str, Any]:
    errors: list[str] = []
    public_ids = {work["id"] for work in public["works"]}
    entry_ids = [entry["device_entry_id"] for entry in resolution["entries"]]
    if len(entry_ids) != len(set(entry_ids)):
        errors.append("Duplicate device entry IDs in private resolution")
    for entry in resolution["entries"]:
        if entry["catalogue_work_id"] and entry["catalogue_work_id"] not in public_ids:
            errors.append(f"Unknown public join on {entry['device_entry_id']}")
        if entry["status"] == "unresolved" and (entry["resolved_title"] is not None or entry["release"] is not None):
            errors.append(f"Unresolved entry invented metadata: {entry['device_entry_id']}")
        if "genres" in entry or "mechanics" in entry:
            errors.append(f"Private resolution must not invent genres/mechanics: {entry['device_entry_id']}")
    present = set(resolution["present_work_ids"])
    collisions = [item["work_id"] for item in public["discovery_pool"] if item["work_id"] in present]
    if collisions:
        errors.append(f"Discovery/work exclusion collision: {sorted(collisions)}")
    expected = sum(seed["discovery"] is not None for seed in CURATED_WORKS)
    if discovery["included"] + len(discovery["excluded_present"]) != expected:
        errors.append("Discovery candidate accounting mismatch")
    return {
        "errors": errors,
        "device_resolution": resolution["summary"],
        "discovery": discovery,
        "validation_rules": [
            "unique public work IDs and private entry IDs",
            "stable slugs and known platforms/taxonomy/session values",
            "original year within declared retro scope",
            "nonempty normalized aliases and allowed alias fields",
            "missing release metadata counted rather than fabricated",
            "unresolved entries have null title/release and no genres/mechanics",
            "discovery work IDs absent from all resolved works and included compilation members",
            "public catalogue contains no device path, entry ID, Steam app ID or playtime field",
        ],
    }


def write_json(path: Path, value: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--metadata-dir", type=Path, default=ROOT / ".cache" / "libretro-metadata")
    parser.add_argument("--fetch-metadata", action="store_true", help="Fetch only the pinned metadata files, then build offline")
    parser.add_argument("--device", type=Path, default=ROOT / "data" / "device-library.json")
    parser.add_argument("--no-device", action="store_true", help="Build public works without evaluating discovery absence")
    parser.add_argument("--steam-hours", type=Path)
    parser.add_argument("--steam-tags", type=Path)
    # The original DAT importer reconstructs the pre-gallery reference dataset.
    # Its outputs must stay separate from the curated gallery and current demo.
    parser.add_argument("--public-output", type=Path, default=ROOT / ".cache" / "reference" / "retro-catalogue.json")
    parser.add_argument("--demo-output", type=Path, default=ROOT / ".cache" / "reference" / "demo.json")
    parser.add_argument("--steam-output", type=Path, default=ROOT / "data" / "steam-library.json")
    parser.add_argument("--library-csv", type=Path, help="Optional private upload CSV to regenerate from resolved canonical IDs")
    parser.add_argument("--private-dir", type=Path, default=ROOT / "private")
    args = parser.parse_args(argv)
    if bool(args.steam_hours) != bool(args.steam_tags):
        parser.error("--steam-hours and --steam-tags must be supplied together")
    if args.library_csv and args.no_device:
        parser.error("--library-csv requires device resolution; do not invent IDs with --no-device")
    if args.fetch_metadata:
        fetch_metadata(args.metadata_dir)
    metadata = MetadataRepository.load(args.metadata_dir)
    public = build_public_catalogue(metadata)
    aliases = AliasIndex(public["works"])

    device = None
    resolution = None
    if not args.no_device:
        if not args.device.is_file():
            parser.error(f"Device input not found: {args.device}; use --no-device for a public-only build")
        device = json.loads(args.device.read_text(encoding="utf-8"))
        resolution = resolve_device(metadata, aliases, device, public)
        resolution["source_device_sha256"] = file_sha256(args.device)
    discovery = apply_discovery(public, resolution)
    report = validate_public(public)
    if resolution:
        report.update(validate_resolution(public, resolution, discovery))
    else:
        report["discovery"] = discovery
    if report["errors"]:
        for error in report["errors"]:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1

    # Check synthetic output before any writes, then write all deterministic files.
    demo = build_demo(public)
    if not demo["synthetic"] or any(str(a["anchor_id"]).isdigit() for a in demo["taste_anchor_evidence"]):
        raise ValueError("Synthetic demo invariant failed")
    write_json(args.public_output, public)
    write_json(args.demo_output, demo)
    if resolution:
        write_json(args.private_dir / "device-resolution.json", resolution)
    if args.steam_hours and args.steam_tags:
        steam = build_steam(args.steam_hours, args.steam_tags)
        report["steam"] = steam["summary"]
        write_json(args.steam_output, steam)
    if args.library_csv:
        rows = library_csv_rows(device, resolution, public)
        write_library_csv(args.library_csv, rows)
        report["library_csv"] = {
            "rows": len(rows),
            "resolved_work_ids": sum(bool(row["work_id"]) for row in rows),
            "intentional_blank_unresolved_work_ids": sum(not row["work_id"] for row in rows),
            "canonical_title_corrections": sorted(CSV_CANONICAL_TITLE_WORKS),
            "sha256": file_sha256(args.library_csv),
        }
    report["ok"] = True
    write_json(args.private_dir / "validation-report.json", report)

    print(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
