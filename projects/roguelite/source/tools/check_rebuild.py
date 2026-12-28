#!/usr/bin/env python3
"""Require two complete static-web builds to produce byte-identical dist trees."""
from __future__ import annotations

import hashlib
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / "dist"


def snapshot() -> dict[str, str]:
    return {
        path.relative_to(DIST).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
        for path in sorted(DIST.rglob("*"))
        if path.is_file()
    }


def main() -> None:
    if not DIST.is_dir():
        raise SystemExit("Run ./tools/build_web.sh first")
    before = snapshot()
    subprocess.run([str(ROOT / "tools" / "build_web.sh")], cwd=ROOT, check=True)
    after = snapshot()
    if before != after:
        removed = sorted(before.keys() - after.keys())
        added = sorted(after.keys() - before.keys())
        changed = sorted(path for path in before.keys() & after.keys() if before[path] != after[path])
        raise SystemExit(f"Nondeterministic rebuild: removed={removed}, added={added}, changed={changed}")
    forbidden = [
        path
        for path in after
        if path.endswith(".csv")
        or "state.json" in path
        or path.startswith(("target/", "private/", "release-staging/"))
    ]
    if forbidden:
        raise SystemExit(f"Private/build files leaked into dist: {forbidden}")
    wasm = sorted(path for path in after if path.startswith("wasm/") and path.endswith(".wasm"))
    if wasm != ["wasm/roguelite_engine_v5_bg.wasm"]:
        raise SystemExit(f"Unexpected deployed WASM binaries: {wasm}")
    digest = hashlib.sha256()
    for path, file_hash in after.items():
        digest.update(f"{path}\0{file_hash}\n".encode())
    print(f"PASS deterministic rebuild: {len(after)} files; tree SHA-256 {digest.hexdigest()}")


if __name__ == "__main__":
    main()
