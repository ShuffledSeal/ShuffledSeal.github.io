# Roguelite Next Run

Local-first, explainable recommendations for a Steam backlog. A tier-driven roguelite engine and a separate general-library v2 engine share one Rust core across native code and WebAssembly. The project also preserves the standalone offline tier board.

No account, analytics, runtime metadata service, or JavaScript scoring fallback is used. Imports remain on the local machine/browser; the static application needs no Steam client, gaming device, scanner, or native server.

## Features

- **Roguelite picks** use actual S–F tier placements, gentle left-to-right priority, curated mechanics and relationships, quality/discovery signals, negative tiers, and a separately explained opposite-experience pick.
- **General picks** use median-relative engagement, vote/rank/rarity-weighted Steam tags, a broad profile plus non-diluting nearest reference, Bayesian review quality, and bounded MMR diversity. `P1…P99` are within-library percentiles, not probabilities.
- Strict 2/5/10-hour caps, search, mood/progress filters, rating/playtime/name sorts, shortlist, completed and dismissed state with restore controls.
- One shared local CSV for both online engines; tier-backup import; deep-linkable details; responsive 320/390 layouts; accessible native forms that work without JavaScript.
- Standalone drag-and-drop/tap tier board with undo, custom games, JSON backup/restore, image export, filters and persistent seeded shuffle.
- Synthetic reproducible evaluation, exact native/WASM parity fixtures, real Chromium/Firefox release tests, and a clean source-release stager.

## Online application

- Roguelite recommendations: <https://shuffledseal.github.io/projects/roguelite/>
- General recommendations: <https://shuffledseal.github.io/projects/roguelite/general.html>
- Standalone tier list: <https://shuffledseal.github.io/projects/roguelite/tier-list.html>
- Portfolio: <https://shuffledseal.github.io/portfolio.html>
- Public source/README: <https://shuffledseal.github.io/projects/roguelite/source/README.md>
- Algorithm reference: <https://shuffledseal.github.io/projects/roguelite/source/ALGORITHM.md>
- Evaluation: <https://shuffledseal.github.io/projects/roguelite/source/EVALUATION.md>

These are the public application and source/documentation locations.

### Bundled demo versus personal data

The public build intentionally contains the existing `catalogue.json` (170 curated roguelite entries), `general-library.json` (718 general records), and `demo-tiers.json` public demo/default snapshot. They preserve the current first-run experience and are **not** generated from the synthetic evaluation.

Personalization is not removed:

- A saved board in this origin's `roguelite-offline-board-v1` localStorage overrides the bundled tiers.
- An imported CSV replaces the applicable bundled runtime catalogue and is shared by both online recommendation pages.
- Native `data/tiers.json`, `data/steam-library.csv`, and `data/state.json` are local overrides. They are not embedded in the public web build or staged source.

The evaluation is separate and entirely synthetic. Do not describe the public bundled library snapshot as anonymised or as the synthetic fixture.

## Quick start

### Browser only / device-free

The standalone `tier-list.html` can be opened directly and works offline. Recommendation pages use ES modules and WASM fetches, so serve `dist/` over HTTP rather than opening `index.html` through `file://`:

```sh
./tools/build_web.sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory dist
```

Open <http://127.0.0.1:8000/>. No CSV is required for the public demo. Use **Update CSV** only when personal playtime/import data is wanted.

### Native roguelite application

Prerequisite: Rust 1.85 or newer (the edition is Rust 2024).

```sh
source ~/.cargo/env
cargo build --release
./target/release/roguelite-next-run --open
```

Or use `./run.sh`, which builds and opens the release server. Defaults:

- Recommendations: <http://127.0.0.1:8787/>
- Tier list: <http://127.0.0.1:8787/tier-list>
- JSON API: <http://127.0.0.1:8787/api/recommendations>
- Health: <http://127.0.0.1:8787/api/health>

The server binds loopback by default. Do not expose it to a network without adding appropriate authentication and transport protections. Stop with Ctrl-C.

```text
--csv PATH         Read a specific Steam export for this launch
--data-dir PATH    Store/read CSV, tiers and preferences in another directory
--host 127.0.0.1   Change the bind interface (not recommended publicly)
--port 8787        Change the local port
--open             Open the default browser after binding
```

With no saved CSV, native code loads the public curated catalogue directly; no private CSV is required at compile time. `ROGUELITE_TIER_LIST=/path/to/Roguelite-Tier-List.html` selects a specific board source. Otherwise the native server prefers an adjacent standalone file and then the included `standalone/Roguelite-Tier-List.html`.

The Axum UI is currently the roguelite application. General v2 is available through the same native library/tests/example and the browser WASM page; there is no separate native general HTML route. Inspect both with:

```sh
cargo run --example rankings
```

## Steam CSV workflows

Required headers are exact lowercase `game,id`. Optional recognized columns are `hours`, `wilsonscore`, `userscore`, `userscore_count`, and `release_date`; other export columns are ignored. Hours are decimal, nonnegative values and become whole minutes. Empty hours are treated as zero by the current importer. Invalid/missing required fields produce an error rather than a mock result.

### Online

1. Choose **Update CSV** or **Refresh CSV** on either recommendation page.
2. Rust/WASM parses the file locally. No upload request is made.
3. The raw CSV is stored under `roguelite-next-run-steam-csv-v1` and reused by the other page on the same origin.
4. Roguelite import keeps curated entries represented in the CSV. General import replaces its catalogue with non-roguelite rows, admits previously unknown games with honest sparse-metadata cold-start text, and excludes known curated roguelites.

This is replacement behavior, not a merge with a prior imported CSV. Export a fresh complete CSV for a complete library.

### Native

Use **Refresh CSV**, `--csv PATH`, or place the import at the selected data directory's `steam-library.csv`. The native roguelite loader updates matching rows while retaining the curated catalogue. The uploaded/saved file is stored on disk, not in browser localStorage. Native and online replacement details above are intentionally documented rather than silently unified in this release.

## Tier-list workflows

- Use the standalone board normally; online recommendations read the same origin's board key on load/focus/storage events.
- **Import tier backup** on the roguelite recommendation page accepts the board's downloaded JSON. Only version/tier names/colors/ordered game IDs drive scoring; other board settings are ignored by the engine.
- A complete board backup is saved back to the board key. A minimal tier-only JSON affects the current recommendation tab but is not written as a partial board.
- The standalone file retains its original local backup and image export. When opened through the native server (or through `file://` with the local server running), its existing tier-sync hook posts the tier snapshot to loopback. Hosted static boards do not post tier data to the native API.

## Privacy, storage and deletion

### Online storage

| Key | Contents |
|---|---|
| `roguelite-offline-board-v1` | Tier order, board filters, shuffle seed, custom games and optional custom artwork |
| `roguelite-next-run-online-v1` | Shortlist, dismissed and completed IDs shared by both recommendation pages |
| `roguelite-next-run-steam-csv-v1` | Raw selected Steam CSV shared by both recommendation pages |

**Reset saved data** removes the recommendation preference and CSV keys on both pages. It deliberately preserves the tier board and unrelated origin data. Standalone **Reset board** restores board defaults; it is not an origin-wide deletion. To delete all browser data including tiers/custom artwork, use the browser's site-data controls for this origin. Downloaded backups/images are separate files and must be deleted separately.

Local storage is not encrypted. Browser profile access, extensions, or other scripts on the same origin may be able to inspect it; a key namespace is not a security boundary. Storage quota/private-mode failures produce a notice rather than claiming persistence.

### Native storage

In the selected data directory (default `data/`):

- `state.json`: shortlist/dismissed/completed preferences;
- `steam-library.csv`: last uploaded/saved import;
- `tiers.json`: local board override.

Stop the server and delete the specific files to remove that data. Use a separate `--data-dir` for isolation. Source-release staging excludes all three. There is no native remote deletion endpoint.

### Network behavior

The static app fetches its own UI, public JSON, fonts, artwork and WASM. Private file contents are passed to local Rust/WASM, not external services. A static host still sees ordinary asset requests. The native server handles loopback API/import requests only as configured; development metadata utilities are explicit offline maintenance commands, not recommendation runtime dependencies.

## Architecture and technical decisions

| Path | Responsibility |
|---|---|
| `src/model.rs` | Shared serializable games, metadata, filters, preferences and tier types |
| `src/library.rs` | Native public fallback and CSV playtime/rating loading |
| `src/import.rs` | Shared native/WASM replacement importer and validation |
| `src/recommender.rs` | Tier-driven traits, scoring, left order, negative signals, contrast and explanations |
| `src/general.rs` | General v2 vectors, engagement, quality, nearest/profile affinity, MMR and explanations |
| `src/view.rs` | Accessible server-rendered Maud pages and no-JS forms |
| `src/main.rs` | Loopback Axum routes, persistence, validation and static assets |
| `src/wasm.rs` | Thin wasm-bindgen adapter over the same engines/importer |
| `src/evaluation.rs` | Synthetic fixtures, baselines, metrics and native parity contract |
| `web/` | Online rendering, localStorage adapter and responsive dialog UX; no scoring implementation |
| `standalone/` | Inspectable standalone board source for a self-contained source release |
| `tools/` | Web build, deterministic rebuild, browser matrix and source staging |
| `evaluation/` | Generated deterministic metrics and actual browser outcomes |

Ordered collections and explicit tie-breaks avoid hash-order differences. Output profile weights are rounded only after scoring. General MMR is limited to the first 40 candidates/25-item head to avoid burying strong matches. Unknown games do not receive invented metadata or cover requests. See [`ALGORITHM.md`](ALGORITHM.md) for exact formulas and versioning.

## Build WebAssembly and the static package

Prerequisites:

```sh
source ~/.cargo/env
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
python3 -m pip install Pillow
./tools/build_web.sh
```

The wasm-bindgen CLI must match `Cargo.lock` (currently **0.2.131**). The script performs a release `wasm32-unknown-unknown` build, writes only the current `roguelite_engine_v5` pair to `dist/wasm/`, copies the public demo/default data and license/source notices, transforms the general page and standalone link, resizes general artwork with Pillow when present, and creates `.nojekyll`.

Set `ROGUELITE_TIER_LIST` to force a standalone HTML source. Otherwise the build uses an adjacent `../Roguelite-Tier-List.html` when available, then `standalone/Roguelite-Tier-List.html`. It never copies local `data/tiers.json`, CSVs or state into `dist/`.

## Tests and evaluation

```sh
source ~/.cargo/env
cargo fmt --all -- --check
cargo test --all-targets
cargo clippy --all-targets --all-features -- -D warnings
cargo build --release --bin roguelite-next-run
cargo build --release --lib --target wasm32-unknown-unknown
cargo run --example evaluation -- --check
./tools/build_web.sh
python3 tools/check_rebuild.py
```

The suite has **48 tests**: the original 45 native/library tests plus synthetic evaluation invariants and checked native-parity coverage. `evaluation --check` requires byte-stable results, documentation and native/WASM expected JSON. Use `cargo run --example evaluation -- --write` only for an intentional algorithm or fixture change.

The report compares full engines with quality and deterministic seeded-random baselines and practical ablations. It reports nDCG, recall, MRR, diversity, candidate coverage, explanations and roguelite contrast. On the synthetic general fixture, full MMR has nDCG@10 **0.821238** and pairwise Jaccard **0.174912**; no-MMR has **0.913402** and **0.199647**. Thus no-MMR has higher measured relevance here, while full MMR lowers redundancy. Neither result is a personal-satisfaction claim. See [`EVALUATION.md`](EVALUATION.md) and [`evaluation/results.json`](evaluation/results.json).

### Real browser validation

```sh
python3 -m pip install playwright Pillow
python3 -m playwright install chromium firefox
python3 tools/browser_smoke.py --browser chromium
python3 tools/browser_smoke.py --browser firefox
```

The script starts an isolated static server and native server with temporary state. It uses the production WASM, no route mocks, and synthetic import/backup data. Each browser covers 19 workflow groups: exact recommendation/CSV/tier parity; completed, dismissed and shortlist behavior; shared CSV; detail deep links and reloads; data-reset scope; tier-backup persistence; standalone ranking/backup/restore/shuffle; native forms and imports; and 320/390 layouts. Console/page errors fail the run. Actual browser versions and outcomes are in [`evaluation/browser-results.json`](evaluation/browser-results.json).

On CI, `python3 -m playwright install --with-deps chromium firefox` installs system dependencies as well.

## Source-release staging

```sh
python3 tools/stage_release.py
python3 tools/validate_release.py release-staging
```

The exact default output is `release-staging/` inside this project. The stager uses an allowlist for source, documentation, public data/assets, tests, CI and the standalone HTML; it deletes/replaces only that generated staging directory. `MANIFEST.sha256` records every public file. `RELEASE.md` documents intentional bundled-demo/library behavior and exclusions.

Excluded: `target/`, `dist/`, generated WASM, Python/metadata caches, logs, state, local `data/tiers.json`, every private CSV, browser storage/backups, personal overrides, and other repositories. Staging does not modify the online app or the Pages checkout.

## Deployment

Deploy only the **contents** of `dist/` to `projects/roguelite/` in the static site repository, preserving relative paths and `.nojekyll`. Do not copy `target/`, local data/state, test imports, source caches or native binaries into the executable web directory.

`ci/source-release.yml` is the verified validation template for formatting, tests, clippy, native/WASM builds, deterministic evaluation/rebuilds and browser smoke. It is deliberately published outside `.github/workflows` so workflow-less tokens can publish the source. To enable hosted CI later, a maintainer with workflow scope can copy it to `.github/workflows/ci.yml`. It has no deployment credentials, Pages action, publish step, or push to another repository. The public source snapshot lives under `projects/roguelite/source/`; static assets remain directly under `projects/roguelite/`.

## Maintenance utilities

```sh
# Explicitly rebuild extracted catalogue/assets from maintainer-supplied inputs.
python3 tools/prepare_assets.py /path/to/Roguelite-Tier-List.html /path/to/private-library.csv .

# Explicitly sync a maintainer-supplied standalone board and private CSV.
python3 tools/sync_main.py /path/to/Roguelite-Tier-List.html /path/to/private-library.csv

# Development-only metadata/artwork refresh; expects local data/steam-library.csv.
python3 tools/enrich_general.py
python3 tools/build_general.py
python3 tools/fetch_general_covers.py
```

These commands can modify source data/standalone files and may access SteamSpy/Steam artwork services. They are not run by normal setup, tests, CI or deployment. Never point them at the public Pages repository during release validation.

## Limitations

- Curated roguelite mechanics/relationships and general community metadata are incomplete point-in-time evidence. Unknown imports remain sparse until explicitly rebuilt.
- Playtime is not liking; community quality is not personal quality; match/contrast scores and library percentiles are not calibrated probabilities.
- Synthetic relevance labels and diversity diagnostics are small release fixtures, not real-user evaluation. Full real-world ranking quality and metadata drift remain unmeasured.
- Native and online CSV replacement scope differs as documented above; this release preserves it rather than silently changing personalization.
- Browser storage is origin/profile-specific, unencrypted and subject to quota or site-data deletion. There is no cloud sync.
- Native requires the source static assets and included/external standalone HTML; it is not a single portable binary containing all artwork.
- Artwork is not declared open licensed. See [`SOURCES.md`](SOURCES.md) before redistributing it.

## Documentation and license

- [`ALGORITHM.md`](ALGORITHM.md): both engines, exact constants, state, contrast, parity and limitations.
- [`EVALUATION.md`](EVALUATION.md): commands, metric definitions, actual results and tradeoffs.
- [`CHANGELOG.md`](CHANGELOG.md): release changes and algorithm-version policy.
- [`SOURCES.md`](SOURCES.md): Steam/SteamSpy metadata, artwork, fonts and rights.
- [`LICENSE`](LICENSE): MIT for original source/docs only; third-party material retains its own terms.
