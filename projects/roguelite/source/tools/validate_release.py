#!/usr/bin/env python3
"""Inspect a staged source release and verify its complete public manifest."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re

REQUIRED = [
    "Cargo.toml",
    "Cargo.lock",
    "README.md",
    "ALGORITHM.md",
    "EVALUATION.md",
    "RESEARCH.md",
    "CHANGELOG.md",
    "RELEASE.md",
    "LICENSE",
    "SOURCES.md",
    "data/catalogue.json",
    "data/general-library.json",
    "data/demo-tiers.json",
    "data/synthetic-catalogue.json",
    "data/semantic-embeddings.json",
    "data/evaluation-semantic-embeddings.json",
    "standalone/Roguelite-Tier-List.html",
    "tests/fixtures/native-wasm-parity.json",
    "evaluation/results.json",
    "evaluation/browser-results.json",
    "ci/source-release.yml",
]
FORBIDDEN_PARTS = {"target", "dist", "private", "__pycache__", "metadata-cache", ".git"}


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    root = args.directory.resolve()
    if not root.is_dir():
        raise SystemExit(f"Not a staged directory: {root}")
    for relative in REQUIRED:
        if not (root / relative).is_file():
            raise SystemExit(f"Missing required public file: {relative}")
    for path in root.rglob("*"):
        if path.is_symlink():
            raise SystemExit(f"Symlinks are not allowed in the source snapshot: {path}")
        relative = path.relative_to(root)
        if ".github" in relative.parts:
            raise SystemExit(f"Hosted workflow/configuration path found: {relative}")
        if any(part in FORBIDDEN_PARTS for part in relative.parts):
            raise SystemExit(f"Excluded cache/private/build path found: {relative}")
        if "wasm" in relative.parts and relative.parts[0] == "static":
            raise SystemExit(f"Generated WASM should not be staged: {relative}")
        if path.is_file() and path.suffix.lower() in {".csv", ".wasm", ".pyc", ".log"}:
            raise SystemExit(f"Private/generated file type found: {relative}")
        if relative.as_posix() in {"data/tiers.json", "data/state.json", "data/general-metadata.json"}:
            raise SystemExit(f"Local override/cache found: {relative}")

    manifest_path = root / "MANIFEST.sha256"
    expected: dict[str, str] = {}
    for line in manifest_path.read_text().splitlines():
        match = re.fullmatch(r"([0-9a-f]{64})  (.+)", line)
        if not match:
            raise SystemExit(f"Malformed manifest line: {line!r}")
        digest, relative = match.groups()
        if relative in expected or Path(relative).is_absolute() or ".." in Path(relative).parts:
            raise SystemExit(f"Unsafe/duplicate manifest path: {relative}")
        expected[relative] = digest
    actual = {
        path.relative_to(root).as_posix(): path
        for path in root.rglob("*")
        if path.is_file() and path.name != "MANIFEST.sha256"
    }
    if set(actual) != set(expected):
        raise SystemExit(
            f"Manifest mismatch: missing={sorted(set(expected)-set(actual))}, "
            f"unlisted={sorted(set(actual)-set(expected))}"
        )
    for relative, path in actual.items():
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        if digest != expected[relative]:
            raise SystemExit(f"Hash mismatch: {relative}")
        if path.suffix in {".rs", ".py", ".sh", ".md", ".json", ".yml", ".toml", ".html"}:
            text = path.read_text(encoding="utf-8")
            personal_path = "/home/" + "abdoodly"
            personal_csv = "steam-library-" + "Firework64"
            if personal_path in text or personal_csv in text:
                raise SystemExit(f"Personal local path/name found: {relative}")

    evaluation = json.loads((root / "evaluation/results.json").read_text())
    if evaluation["synthetic_works"] != 48 or evaluation["profiles"] != 13 or not all(evaluation["checks"].values()):
        raise SystemExit("Synthetic evaluation checks are not green")
    browsers = json.loads((root / "evaluation/browser-results.json").read_text())["browsers"]
    for name in ("chromium", "firefox"):
        result = browsers.get(name)
        if not result or not result["native_wasm_parity"] or result["console_or_page_errors"] != 0 or result.get("cross_origin_requests") != 0:
            raise SystemExit(f"Missing real {name} validation result")
    standalone = root / "standalone/Roguelite-Tier-List.html"
    print(
        f"PASS {len(actual)} public files; manifest hashes exact; no private/caches/build output; "
        f"standalone SHA-256 {hashlib.sha256(standalone.read_bytes()).hexdigest()}"
    )


if __name__ == "__main__":
    main()
