#!/usr/bin/env python3
"""Build a filename-only ROM library from the handheld's MTP share.

This scanner is deliberately read-only: it invokes only ``kioclient ls`` and
``kioclient stat``. It never opens, downloads, hashes, or copies ROM files, and
it never inspects ZIP/CSO/RVZ/WAD contents. Only explicitly recognised retro
roots are traversed; media, Android, firmware, save, and trash locations are
excluded.

Run from any directory:
    python3 tools/scan_device.py --base-url 'mtp:/your-private-device-root'
    python3 tools/scan_device.py --base-url 'mtp:/your-private-device-root' --output data/device-library.json
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from collections import Counter, defaultdict, deque
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path, PurePosixPath
from typing import Iterable

DEFAULT_OUTPUT = Path(__file__).resolve().parents[1] / "data" / "device-library.json"
ARCHIVE_EXTENSIONS = {".zip", ".7z", ".rar"}
SYSTEM_ORDER = ["snes", "gbc", "gba", "psp", "psx", "gc", "doom", "mame2003plus"]


@dataclass(frozen=True)
class RootSpec:
    directory: str
    system: str
    system_name: str
    extensions: frozenset[str]
    requested: bool = False


ROOT_SPECS = (
    RootSpec("Nintendo - SNES", "snes", "Nintendo Super Nintendo Entertainment System", frozenset({".zip", ".7z", ".sfc", ".smc", ".fig", ".swc", ".bs", ".st"}), True),
    RootSpec("Nintendo - Game Boy Color", "gbc", "Nintendo Game Boy Color", frozenset({".zip", ".7z", ".gb", ".gbc"}), True),
    RootSpec("Nintendo - Game Boy Advance", "gba", "Nintendo Game Boy Advance", frozenset({".zip", ".7z", ".gba", ".agb"}), True),
    RootSpec("psp", "psp", "Sony PlayStation Portable", frozenset({".iso", ".cso", ".pbp", ".chd"}), True),
    RootSpec("psx", "psx", "Sony PlayStation", frozenset({".cue", ".chd", ".pbp", ".iso", ".img", ".ecm", ".mds", ".bin"}), True),
    RootSpec("gc", "gc", "Nintendo GameCube", frozenset({".rvz", ".iso", ".gcm", ".ciso", ".wbfs", ".gcz"}), True),
    RootSpec("Doom", "doom", "Doom", frozenset({".wad", ".iwad", ".pk3", ".ipk3", ".pk4"}), True),
    RootSpec("Arcade - Mame 2003 Plus", "mame2003plus", "Arcade - MAME 2003 Plus", frozenset({".zip", ".7z", ".chd"}), True),
    # Conservative root discovery for future scans. These are not fabricated
    # into the current library: a root is scanned only if KIO lists it.
    RootSpec("Nintendo - Game Boy", "gb", "Nintendo Game Boy", frozenset({".zip", ".7z", ".gb"})),
    RootSpec("Nintendo - NES", "nes", "Nintendo Entertainment System", frozenset({".zip", ".7z", ".nes", ".fds"})),
    RootSpec("Nintendo - Nintendo 64", "n64", "Nintendo 64", frozenset({".zip", ".7z", ".n64", ".z64", ".v64"})),
    RootSpec("Nintendo - DS", "nds", "Nintendo DS", frozenset({".zip", ".7z", ".nds"})),
    RootSpec("Sega - Master System", "mastersystem", "Sega Master System", frozenset({".zip", ".7z", ".sms"})),
    RootSpec("Sega - Genesis", "genesis", "Sega Genesis", frozenset({".zip", ".7z", ".md", ".gen", ".smd"})),
    RootSpec("Sega - Mega Drive", "megadrive", "Sega Mega Drive", frozenset({".zip", ".7z", ".md", ".gen", ".smd"})),
    RootSpec("Sega - Game Gear", "gamegear", "Sega Game Gear", frozenset({".zip", ".7z", ".gg"})),
    RootSpec("Sega - Saturn", "saturn", "Sega Saturn", frozenset({".cue", ".chd", ".iso", ".mds"})),
    RootSpec("Sega - Dreamcast", "dreamcast", "Sega Dreamcast", frozenset({".chd", ".gdi", ".cdi", ".cue"})),
    RootSpec("n64", "n64", "Nintendo 64", frozenset({".zip", ".7z", ".n64", ".z64", ".v64"})),
    RootSpec("nes", "nes", "Nintendo Entertainment System", frozenset({".zip", ".7z", ".nes", ".fds"})),
    RootSpec("snes", "snes", "Nintendo Super Nintendo Entertainment System", frozenset({".zip", ".7z", ".sfc", ".smc"})),
    RootSpec("gba", "gba", "Nintendo Game Boy Advance", frozenset({".zip", ".7z", ".gba"})),
    RootSpec("gbc", "gbc", "Nintendo Game Boy Color", frozenset({".zip", ".7z", ".gb", ".gbc"})),
)

# Only unambiguous, commonly encountered MAME names are expanded. Unknown
# names intentionally remain ROM-set IDs instead of receiving guessed titles.
MAME_TITLE_OVERRIDES = {
    "1942": "1942",
    "1943": "1943: The Battle of Midway",
    "1943kai": "1943 Kai: Midway Kaisen",
    "1944": "1944: The Loop Master",
    "19xx": "19XX: The War Against Destiny",
    "aburner": "After Burner",
    "aburner2": "After Burner II",
    "aliensu": "Aliens",
    "altbeast": "Altered Beast",
    "asteroid": "Asteroids",
    "avspu": "Alien vs. Predator",
    "bionicc": "Bionic Commando",
    "btime": "BurgerTime",
    "captcomu": "Captain Commando",
    "centiped": "Centipede",
    "columns": "Columns",
    "commandu": "Commando",
    "contra": "Contra",
    "cybots": "Cyberbots: Fullmetal Madness",
    "ddsomu": "Dungeons & Dragons: Shadow over Mystara",
    "ddtodu": "Dungeons & Dragons: Tower of Doom",
    "defendg": "Defender",
    "digdug": "Dig Dug",
    "digdug2": "Dig Dug II",
    "dinou": "Cadillacs and Dinosaurs",
    "dkong3": "Donkey Kong 3",
    "dkongjr": "Donkey Kong Jr.",
    "dkongo": "Donkey Kong",
    "donpachi": "DonPachi",
    "ffightu": "Final Fight",
    "frogger": "Frogger",
    "galaga": "Galaga",
    "galaga88": "Galaga '88",
    "galaxian": "Galaxian",
    "gaplus": "Gaplus",
    "ghoulsu": "Ghouls'n Ghosts",
    "gigawing": "Giga Wing",
    "gngt": "Ghosts'n Goblins",
    "goldnaxe": "Golden Axe",
    "gradius": "Gradius",
    "gradius2": "Gradius II",
    "grdius3e": "Gradius III",
    "gunbird2": "Gunbird 2",
    "gunsmoku": "Gun.Smoke",
    "guwange": "Guwange",
    "hangon": "Hang-On",
    "invaders": "Space Invaders",
    "joust": "Joust",
    "karnov": "Karnov",
    "knightsu": "Knights of the Round",
    "lifefrce": "Life Force",
    "mappy": "Mappy",
    "mario": "Mario Bros.",
    "mercs": "Mercs",
    "milliped": "Millipede",
    "missile": "Missile Command",
    "mk": "Mortal Kombat",
    "mk2": "Mortal Kombat II",
    "mk3": "Mortal Kombat III",
    "mmatrix": "Mars Matrix",
    "mshvsfj": "Marvel Super Heroes vs. Street Fighter",
    "mspacman": "Ms. Pac-Man",
    "mswordu": "Magic Sword",
    "mvsc": "Marvel vs. Capcom",
    "nbajam": "NBA Jam",
    "nbajamte": "NBA Jam: Tournament Edition",
    "nrallyx": "New Rally-X",
    "outrunb": "OutRun",
    "outzone": "Out Zone",
    "pacman": "Pac-Man",
    "paperboy": "Paperboy",
    "parodius": "Parodius",
    "pengo": "Pengo",
    "polepos": "Pole Position",
    "polepos2": "Pole Position II",
    "popeyef": "Popeye",
    "progear": "Progear",
    "punishru": "The Punisher",
    "qbert": "Q*bert",
    "qix": "Qix",
    "rallyx": "Rally-X",
    "rampage": "Rampage",
    "rastanu": "Rastan",
    "renegade": "Renegade",
    "robotron": "Robotron: 2084",
    "rtype2": "R-Type II",
    "rtypeleo": "R-Type Leo",
    "rtypeu": "R-Type",
    "rthun2": "Rolling Thunder 2",
    "rthunder": "Rolling Thunder",
    "rygar": "Rygar",
    "s1945": "Strikers 1945",
    "s1945ii": "Strikers 1945 II",
    "s1945iii": "Strikers 1945 III",
    "scontra": "Super Contra",
    "sf2": "Street Fighter II: The World Warrior",
    "sf2t": "Street Fighter II Turbo: Hyper Fighting",
    "sfa2": "Street Fighter Alpha 2",
    "sfa3": "Street Fighter Alpha 3",
    "shinobi": "Shinobi",
    "sinistar": "Sinistar",
    "smashtv": "Smash TV",
    "spf2t": "Super Puzzle Fighter II Turbo",
    "ssf2t": "Super Street Fighter II Turbo",
    "starwars": "Star Wars",
    "strider": "Strider",
    "superpac": "Super Pac-Man",
    "tapper": "Tapper",
    "tekken": "Tekken",
    "tekken2": "Tekken 2",
    "tekken3": "Tekken 3",
    "tempest": "Tempest",
    "tmnt22p": "Teenage Mutant Ninja Turtles: Turtles in Time",
    "tmnt2po": "Teenage Mutant Ninja Turtles: Turtles in Time",
    "trojan": "Trojan",
    "umk3": "Ultimate Mortal Kombat 3",
    "vigilntu": "Vigilante",
    "willow": "Willow",
    "wofu": "Warriors of Fate",
    "xmcotau": "X-Men: Children of the Atom",
    "xmen2p": "X-Men",
    "xmvsfur1": "X-Men vs. Street Fighter",
    "xevious": "Xevious",
    "zerowing": "Zero Wing",
}

DOOM_TITLE_OVERRIDES = {
    "DOOM": "Doom",
    "DOOM2": "Doom II",
    "TNT": "TNT",
    "PLUTONIA": "Plutonia",
}

REGIONS = {
    "usa", "us", "japan", "europe", "world", "france", "germany", "spain",
    "italy", "canada", "australia", "korea", "brazil", "netherlands", "sweden",
    "norway", "denmark", "finland", "russia", "asia", "china", "taiwan",
    "hong kong", "united kingdom", "uk", "europe, australia",
}
LANGUAGES = {
    "en", "ja", "fr", "de", "es", "it", "nl", "pt", "sv", "no", "da", "fi",
    "ko", "ru", "pl", "zh", "cs", "el", "hu", "tr",
}
NON_ROM_EXTENSIONS = {
    ".txt", ".md", ".nfo", ".xml", ".dat", ".json", ".ini", ".cfg", ".db",
    ".directory", ".jpg", ".jpeg", ".png", ".gif", ".bmp", ".webp", ".svg",
    ".mp3", ".flac", ".ogg", ".wav", ".mp4", ".avi", ".mkv", ".pdf", ".url",
    ".html", ".htm", ".sav", ".srm", ".state", ".bak", ".tmp", ".log",
}
EXCLUDED_DIRECTORY_NAMES = {
    "android", "bios", "firmware", "system", "media", "movies", "music",
    "pictures", "dcim", "download", "screenshots", "screenshot", "covers",
    "boxart", "videos", "cheats", "save", "saves", "savestates", "states",
}
FIRMWARE_OR_BIOS = re.compile(r"(?:^|[._ -])(?:firmware|bios)(?:[._ -]|$)", re.I)
VERSION_AT_END = re.compile(
    r"\s*[-_ ]v(?:er(?:sion)?)?\s*\d+(?:\.\d+)*(?:[-_][A-Za-z0-9]+)*\s*$",
    re.I,
)


class ScanFailure(RuntimeError):
    pass


def extension_of(name: str) -> str:
    return PurePosixPath(name).suffix.lower()


def remote_url(base_url: str, relative_path: str, directory: bool = False) -> str:
    url = base_url.rstrip("/")
    if relative_path:
        url += "/" + relative_path.strip("/")
    if directory:
        url += "/"
    return url


def run_kio(kioclient: str, command: str, url: str, timeout: float) -> str:
    if command not in {"ls", "stat"}:
        raise ValueError("Only read-only ls/stat commands are permitted")
    try:
        result = subprocess.run(
            [kioclient, "--noninteractive", command, url],
            check=False,
            capture_output=True,
            text=True,
            timeout=timeout,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise ScanFailure(f"{command} failed for {url}: {exc}") from exc
    if result.returncode != 0:
        detail = result.stderr.strip() or result.stdout.strip() or f"exit {result.returncode}"
        raise ScanFailure(f"{command} failed for {url}: {detail}")
    return result.stdout


def list_directory(kioclient: str, base_url: str, relative_path: str, timeout: float) -> list[str]:
    output = run_kio(kioclient, "ls", remote_url(base_url, relative_path, True), timeout)
    names = []
    for raw_line in output.splitlines():
        name = raw_line.strip()
        if name and name not in {".", ".."}:
            names.append(name)
    return names


def is_directory(kioclient: str, base_url: str, relative_path: str, timeout: float) -> bool:
    output = run_kio(kioclient, "stat", remote_url(base_url, relative_path), timeout)
    fields = {}
    for line in output.splitlines():
        if ":" in line:
            # Normally KIO uses whitespace columns; splitting on whitespace is
            # more reliable than assuming a fixed column width.
            continue
        match = re.match(r"^([A-Z_]+)\s+(.*)$", line.strip())
        if match:
            fields[match.group(1)] = match.group(2).strip()
        elif line.strip().startswith("MIME_TYPE"):
            fields["MIME_TYPE"] = line.strip()[len("MIME_TYPE"):].strip()
    return fields.get("MIME_TYPE") == "inode/directory" or fields.get("FILE_TYPE", "").startswith("004")


def stable_id(system: str, relative_path: str) -> str:
    digest = hashlib.sha256(f"{system}\0{relative_path}".encode("utf-8")).hexdigest()[:20]
    return f"{system}-{digest}"


def append_metadata(metadata: dict, key: str, value) -> None:
    if value not in metadata.setdefault(key, []):
        metadata[key].append(value)


def split_rom_stem(filename: str, system_extensions: Iterable[str]) -> tuple[str, str | None]:
    stem = filename
    original_extension = extension_of(stem)
    extension = original_extension
    while extension in ARCHIVE_EXTENSIONS:
        stem = stem[: -len(extension)]
        extension = extension_of(stem)
    archived_rom_extension = None
    if original_extension in ARCHIVE_EXTENSIONS and extension and extension in set(system_extensions) - ARCHIVE_EXTENSIONS:
        archived_rom_extension = extension
        stem = stem[: -len(extension)]
    elif original_extension not in ARCHIVE_EXTENSIONS and original_extension in system_extensions:
        # Remove a direct ROM suffix from the display title, but do not call it
        # an archived inner-ROM extension.
        stem = stem[: -len(original_extension)]
    return stem, archived_rom_extension


def clean_title_and_metadata(root: RootSpec, filename: str, relative_path: str) -> tuple[str, dict, str]:
    stem, archived_rom_extension = split_rom_stem(filename, root.extensions)
    metadata: dict = {}
    if archived_rom_extension:
        metadata["archived_rom_extension"] = archived_rom_extension

    square_tags = re.findall(r"\[([^\]]*)\]", stem)
    working = re.sub(r"\s*\[[^\]]*\]", "", stem)
    for tag in square_tags:
        tag = tag.strip()
        append_metadata(metadata, "original_bracket_tags", tag)
        if re.match(r"T[-+]", tag, re.I):
            append_metadata(metadata, "fan_translations", tag)
            language = re.match(r"T[-+]([A-Za-z]+)", tag, re.I)
            if language:
                append_metadata(metadata, "translation_languages", language.group(1))
        elif re.match(r"(?:Add\s+by|Hack\b)", tag, re.I) or tag in {"Vanilla Unlock", "Legend of the Crystals"}:
            append_metadata(metadata, "modifications", tag)
        else:
            append_metadata(metadata, "rom_flags", tag)

    # Remove only parenthetical groups that are recognisable catalogue metadata;
    # unknown parentheses remain part of the display title.
    def consume_parenthetical(match: re.Match) -> str:
        value = match.group(1).strip()
        lowered = value.casefold()
        tokens = [part.strip() for part in value.split(",")]
        disc = re.fullmatch(r"Disc\s*(\d+)(?:\s*of\s*(\d+))?", value, re.I)
        revision = re.fullmatch(r"Rev(?:ision)?\s*([A-Za-z0-9.-]+)", value, re.I)
        version = re.fullmatch(r"v(?:er(?:sion)?)?\s*([0-9][A-Za-z0-9._-]*)", value, re.I)
        firmware = re.fullmatch(r"FW\s*([0-9.]+)", value, re.I)
        if disc:
            metadata["disc_number"] = int(disc.group(1))
            if disc.group(2):
                metadata["disc_count_declared"] = int(disc.group(2))
        elif revision:
            metadata["revision"] = revision.group(1)
        elif version:
            append_metadata(metadata, "versions", version.group(0))
        elif firmware:
            append_metadata(metadata, "compatibility_tags", value)
        elif all(token.casefold() in REGIONS for token in tokens):
            for token in tokens:
                append_metadata(metadata, "regions", token)
        elif all(token.casefold() in LANGUAGES for token in tokens):
            for token in tokens:
                append_metadata(metadata, "languages", token)
        elif lowered in {"sgb enhanced", "gb compatible", "np", "rumble version"}:
            append_metadata(metadata, "features", value)
        elif lowered in {"collection of mana"}:
            append_metadata(metadata, "source_labels", value)
        else:
            return match.group(0)
        return ""

    working = re.sub(r"\(([^()]*)\)", consume_parenthetical, working)
    working = re.sub(r"\s+", " ", working).strip(" -_")

    trailing_version = VERSION_AT_END.search(working)
    if trailing_version:
        append_metadata(metadata, "versions", trailing_version.group(0).strip(" -_"))
        working = working[: trailing_version.start()].rstrip(" -_")

    if root.system == "mame2003plus":
        romset = stem.casefold()
        title = MAME_TITLE_OVERRIDES.get(romset, stem)
        metadata["mame_romset"] = stem
        if romset not in MAME_TITLE_OVERRIDES:
            metadata["title_needs_external_lookup"] = True
        return title, metadata, "curated_mame_alias" if romset in MAME_TITLE_OVERRIDES else "romset_id"

    if root.system == "doom":
        override = DOOM_TITLE_OVERRIDES.get(working.upper())
        metadata["doom_content_type"] = "mod" if "/mods/" in f"/{relative_path.casefold()}/" else "game_data"
        if override is not None:
            return override, metadata, "filename"
        title = working

    else:
        title = working
        if root.system == "gba" and not metadata.get("regions") and not square_tags:
            metadata["hack_or_homebrew_candidate"] = True
            metadata["provenance_note"] = "Nonstandard filename without a retail region tag; hack/homebrew status is not content-verified."

    if root.system != "doom":
        # Snake-case and lower-case custom filenames are typically hacks,
        # translations, or homebrew distributions. Do not claim a provenance;
        # simply make the filename legible and retain its original verbatim.
        if "_" in title or title.islower():
            title = title.replace("_", " ")
            if re.search(r"\s+completed$", title, re.I):
                metadata["release_status"] = "completed"
                title = re.sub(r"\s+completed$", "", title, flags=re.I)
            title = title.title()
        elif not metadata.get("regions") and not square_tags:
            metadata["catalog_filename_style"] = "custom"
    elif title.isupper() and not any(char.isdigit() for char in title):
        title = title.title()

    title = re.sub(r"\s+-\s+", ": ", title)
    title = re.sub(r"\s*:\s*", ": ", title)
    title = re.sub(r"^(.+?), (The|An|A)(?=:|$)", r"\2 \1", title, flags=re.I)
    title = re.sub(r"\s{2,}", " ", title).strip(" -_")
    if not title:
        title = stem
    return title, metadata, "filename"


def title_key(title: str) -> str:
    key = title.casefold().replace("&", " and ")
    key = re.sub(r"[^a-z0-9]+", " ", key)
    key = re.sub(r"\s+", " ", key).strip()
    return key


def make_entry(root: RootSpec, filename: str, relative_path: str) -> dict:
    title, metadata, title_source = clean_title_and_metadata(root, filename, relative_path)
    metadata["title_key"] = title_key(title)
    return {
        "id": stable_id(root.system, relative_path),
        "title": title,
        "original_filename": filename,
        "system": root.system,
        "extension": extension_of(filename),
        "relative_path": relative_path,
        "title_source": title_source,
        "metadata": metadata,
    }


def should_exclude_directory(name: str) -> bool:
    lowered = name.casefold()
    return lowered.startswith(".trash") or lowered in EXCLUDED_DIRECTORY_NAMES


def scan_library(kioclient: str, base_url: str, timeout: float) -> tuple[list[dict], dict]:
    root_names = list_directory(kioclient, base_url, "", timeout)
    present = set(root_names)
    specs = [spec for spec in ROOT_SPECS if spec.directory in present]
    requested_missing = [spec.directory for spec in ROOT_SPECS if spec.requested and spec.directory not in present]
    extra_roots = [spec.directory for spec in specs if not spec.requested]

    entries: list[dict] = []
    ignored_files: list[dict] = []
    scan_errors: list[dict] = []
    empty_roots: list[str] = []
    scanned_directories: list[str] = []
    seen_directories: set[str] = set()

    for spec in specs:
        if not is_directory(kioclient, base_url, spec.directory, timeout):
            scan_errors.append({"path": spec.directory, "error": "Recognised root is not a directory"})
            continue
        queue = deque([spec.directory])
        root_entry_count = 0
        while queue:
            directory = queue.popleft()
            if directory in seen_directories:
                continue
            seen_directories.add(directory)
            try:
                names = list_directory(kioclient, base_url, directory, timeout)
            except ScanFailure as exc:
                scan_errors.append({"path": directory, "error": str(exc)})
                continue
            scanned_directories.append(directory)
            for name in names:
                relative_path = f"{directory}/{name}"
                if should_exclude_directory(name) or FIRMWARE_OR_BIOS.search(name):
                    ignored_files.append({"path": relative_path, "reason": "excluded system/firmware/media name"})
                    continue
                extension = extension_of(name)
                if extension in spec.extensions:
                    entries.append(make_entry(spec, name, relative_path))
                    root_entry_count += 1
                    continue
                if extension in NON_ROM_EXTENSIONS or name == ".directory":
                    ignored_files.append({"path": relative_path, "reason": "non-ROM metadata/media file"})
                    continue
                try:
                    directory_candidate = is_directory(kioclient, base_url, relative_path, timeout)
                except ScanFailure as exc:
                    scan_errors.append({"path": relative_path, "error": str(exc)})
                    continue
                if directory_candidate:
                    if not should_exclude_directory(name):
                        queue.append(relative_path)
                    else:
                        ignored_files.append({"path": relative_path, "reason": "excluded directory"})
                else:
                    ignored_files.append({"path": relative_path, "reason": "unrecognised non-ROM file"})
        if root_entry_count == 0:
            empty_roots.append(spec.directory)

    order = {system: index for index, system in enumerate(SYSTEM_ORDER)}
    entries.sort(key=lambda item: (order.get(item["system"], 999), item["relative_path"].casefold()))
    scan = {
        "base_url": base_url,
        "device": "User-supplied MTP device",
        "volume": "User-supplied MTP root",
        "method": "kioclient ls/stat only; filenames and directory metadata, no file-content access",
        "requested_roots": [spec.directory for spec in ROOT_SPECS if spec.requested],
        "scanned_roots": [spec.directory for spec in specs],
        "additional_recognised_roots": extra_roots,
        "requested_roots_not_present": requested_missing,
        "empty_roots": empty_roots,
        "scanned_directories": scanned_directories,
        "ignored_non_rom_files": ignored_files,
        "scan_errors": scan_errors,
    }
    return entries, scan


def find_relationships(entries: list[dict]) -> dict:
    by_id = {entry["id"]: entry for entry in entries}
    disc_groups: dict[tuple[str, str], list[dict]] = defaultdict(list)
    for entry in entries:
        if "disc_number" in entry["metadata"]:
            disc_groups[(entry["system"], entry["metadata"]["title_key"])].append(entry)

    multidisc = []
    for (system, _), group in sorted(disc_groups.items()):
        group.sort(key=lambda entry: (entry["metadata"]["disc_number"], entry["relative_path"]))
        numbers = [entry["metadata"]["disc_number"] for entry in group]
        expected = set(range(1, max(numbers) + 1))
        complete = len(set(numbers)) == len(numbers) and set(numbers) == expected and min(numbers) == 1
        multidisc.append({
            "system": system,
            "title": group[0]["title"],
            "complete_numbered_set": complete,
            "discs": [
                {
                    "disc_number": entry["metadata"]["disc_number"],
                    "id": entry["id"],
                    "original_filename": entry["original_filename"],
                }
                for entry in group
            ],
            "confidence": "high",
            "evidence": "Explicit Disc tags in filenames; no content comparison performed",
        })

    # Same-cleaned-title groups are review candidates only. Discs and entries
    # already grouped as a multidisc title are not mislabelled as duplicates.
    title_groups: dict[tuple[str, str], list[dict]] = defaultdict(list)
    for entry in entries:
        title_groups[(entry["system"], entry["metadata"]["title_key"])].append(entry)
    duplicate_candidates = []
    for (system, _), group in sorted(title_groups.items()):
        if len(group) < 2 or any("disc_number" in entry["metadata"] for entry in group):
            continue
        group.sort(key=lambda entry: entry["relative_path"])
        same_filename = len({entry["original_filename"].casefold() for entry in group}) == 1
        duplicate_candidates.append({
            "system": system,
            "title": group[0]["title"],
            "entry_ids": [entry["id"] for entry in group],
            "original_filenames": [entry["original_filename"] for entry in group],
            "basis": "same_filename_in_different_paths" if same_filename else "same_cleaned_title",
            "confidence": "medium" if same_filename else "low",
            "status": "review_required_not_content_verified",
        })

    collection_patterns = [
        (re.compile(r"\bcollection\b", re.I), "Title explicitly contains 'Collection'"),
        (re.compile(r"\bAll-Stars\b", re.I), "Title explicitly contains 'All-Stars'"),
        (re.compile(r"\bI & II\b", re.I), "Title explicitly combines numbered games I & II"),
        (re.compile(r"Tetris & Dr\. Mario", re.I), "Title explicitly names two games"),
        (re.compile(r"A Link to the Past & Four Swords", re.I), "Title explicitly names two games"),
        (re.compile(r"Ocarina of Time & Master Quest", re.I), "Title explicitly names two editions"),
        (re.compile(r"Collector's Edition\b", re.I), "Collector's Edition compilation indicator"),
    ]
    collections = []
    for entry in entries:
        for pattern, evidence in collection_patterns:
            match = pattern.search(entry["title"])
            if match:
                collections.append({
                    "system": entry["system"],
                    "title": entry["title"],
                    "entry_ids": [entry["id"]],
                    "evidence": evidence,
                    "confidence": "high" if "explicitly" in evidence else "medium",
                    "note": "Filename-level compilation hint; packaged contents were not inspected",
                })
                break

    return {
        "duplicates": {
            "confirmed": [],
            "candidates": duplicate_candidates,
            "verification_note": "No hashes or archive-member comparisons were performed; candidates may be distinct regions, revisions, translations, clones, or editions.",
        },
        "multidisc": multidisc,
        "collections": collections,
    }


def build_document(entries: list[dict], scan: dict) -> dict:
    counts = Counter(entry["system"] for entry in entries)
    extension_counts: dict[str, Counter] = defaultdict(Counter)
    for entry in entries:
        extension_counts[entry["system"]][entry["extension"]] += 1
    systems = {}
    for spec in ROOT_SPECS:
        if spec.directory in scan["scanned_roots"] and spec.system not in systems:
            systems[spec.system] = {
                "name": spec.system_name,
                "source_root": spec.directory,
                "files": counts.get(spec.system, 0),
                "extensions": dict(sorted(extension_counts.get(spec.system, {}).items())),
            }
    relationships = find_relationships(entries)
    return {
        "schema_version": "1.0",
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "source": scan,
        "id_scheme": "system + first 20 hex characters of SHA-256(system + NUL + case-sensitive relative_path)",
        "summary": {
            "total_titles": len(entries),
            "total_rom_files": len(entries),
            "counting_rule": "One entry per recognised playable file; each disc and arcade ROM-set file is counted separately.",
            "per_system": {system: details["files"] for system, details in systems.items()},
            "multidisc_title_groups": len(relationships["multidisc"]),
            "duplicate_candidates": len(relationships["duplicates"]["candidates"]),
            "confirmed_duplicates": 0,
            "collection_hints": len(relationships["collections"]),
        },
        "systems": systems,
        "titles": entries,
        "relationships": relationships,
        "limitations": [
            "Filename- and directory-metadata-only inventory: no ROM, archive, or disc contents were opened, copied, downloaded, or hashed.",
            "Duplicate candidates are not confirmed duplicates; content identity, regional equivalence, and clone relationships require separate verification.",
            "MAME names without a conservative built-in alias remain ROM-set IDs and are marked title_needs_external_lookup; no external DAT was used.",
            "Titles, translations, hacks, revisions, regions, and compilation hints are parsed conservatively from filenames and can contain source naming errors.",
            "The psx root was present but empty during this scan." if "psx" in scan["empty_roots"] else "Multi-file disc layouts may require cue-aware grouping beyond this filename inventory.",
            "Only recognised retro roots were traversed; Android, firmware, media, saves, and trash were excluded. Unrecognised or unusually named library roots are outside scope.",
        ],
    }


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base-url", required=True, help="Private local MTP URL for the library root; never committed")
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT, help="Local JSON output path")
    parser.add_argument("--kioclient", default="kioclient", help="kioclient executable name or path")
    parser.add_argument("--timeout", type=float, default=45.0, help="Timeout in seconds for each read-only KIO call")
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    try:
        entries, scan = scan_library(args.kioclient, args.base_url, args.timeout)
    except ScanFailure as exc:
        print(f"Scan failed before output was written: {exc}", file=sys.stderr)
        return 2
    document = build_document(entries, scan)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(document, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"Wrote {len(entries)} entries to {args.output}")
    for system, count in document["summary"]["per_system"].items():
        print(f"  {system}: {count}")
    if scan["scan_errors"]:
        print(f"Completed with {len(scan['scan_errors'])} non-fatal scan errors; see JSON source.scan_errors.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
