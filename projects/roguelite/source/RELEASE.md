# Source-release package

`tools/stage_release.py` creates a clean, inspectable source tree at `release-staging/` by default. `MANIFEST.sha256` is the authoritative list of every staged public file (other than the manifest itself), with a SHA-256 for each. `tools/validate_release.py release-staging` checks exact manifest coverage and hashes.

## Included

- `Cargo.toml`, `Cargo.lock`, `run.sh`, `.gitignore` and all Rust `src/`, `examples/`, and native/parity `tests/`;
- `README.md`, `ALGORITHM.md`, `RESEARCH.md`, `EVALUATION.md`, `CHANGELOG.md`, `RELEASE.md`, `LICENSE`, and `SOURCES.md`;
- deterministic `evaluation/results.json`, raw/centred/synthetic semantic-neighbour audits, `evaluation/browser-results.json`, and `tests/fixtures/native-wasm-parity.json`;
- generic `web/`, `tools/`, and the verified validation template `ci/source-release.yml` (deliberately not a hosted `.github/workflows` path);
- public `data/catalogue.json`, `data/general-library.json`, and `data/demo-tiers.json`; entirely synthetic `data/synthetic-catalogue.json`; model-revision-pinned public/synthetic derived vector JSON;
- source CSS/JavaScript/favicon, OFL font notices/font binaries, existing Steam cover assets, and `standalone/Roguelite-Tier-List.html`.

The two catalogue JSON files and demo tiers are intentionally the existing public bundled-demo/library snapshots. They preserve current online first-run behavior; they are not the synthetic evaluation and are not labelled anonymised. Browser saved tiers/CSV/preferences override them at runtime. Synthetic evaluation and browser import inputs contain invented IDs/data only.

The standalone file is copied byte-for-byte from the explicit `--standalone` path, the included standalone source, or the maintainer's adjacent `../Roguelite-Tier-List.html`. The source file itself is not edited. The web build changes only its local Next-run link in generated `dist/tier-list.html`.

## Excluded

No `target/`, `dist/`, generated `static/wasm/`, release-validation copies, nested staging directories, Python caches, logs, metadata caches, native state, local `data/tiers.json`, private CSV files, browser storage/backups, downloaded images, personal local overrides, or files from the Pages/retro repositories are included. The local `RELEASE-READINESS.md` report is also excluded because it records absolute local validation paths.

Generated WASM is reproducibly created by `tools/build_web.sh`; only the current v6 module/binary is deployed to `dist/wasm/`. The validated v6 binary is **1,905,603 bytes** (742,038 for the previous v5 binary), or **426,344 bytes** with the validation environment's gzip. The increase is principally embedded public, private-data-independent item vectors and shared Rust code; no model weights or runtime inference engine are included. Artwork remains third-party material with unclear redistribution rights, not open-licensed project content; read `SOURCES.md` before redistribution.

## Reproduce from the clean tree

```sh
source ~/.cargo/env
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
cargo test --all-targets
cargo run --example evaluation -- --check
./tools/build_web.sh
python3 tools/check_rebuild.py
```

Use a separate throwaway copy for build/browser validation so this source tree stays free of `target/`, `dist/`, generated WASM and temporary native state.
