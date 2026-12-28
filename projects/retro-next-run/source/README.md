# Retro Next Run

A local-first catalogue of retro games with explainable recommendations, a session-only “another pick” lane, and an independent S–F retro tier board. The browser application runs the same deterministic Rust core as native code, compiled to WebAssembly. It has no account, analytics, runtime metadata service, upload endpoint, ROM reader, or external artwork.

The public build contains only:

- `data/retro-catalogue.json`: 303 generic canonical works and their curated metadata;
- `data/demo.json`: six entirely fictional taste anchors;
- the HTML/CSS/JavaScript UI and exactly one current wasm-bindgen JS/WASM pair.

Personal CSVs, scanner inventories, derived device resolutions, backups, tests, and build caches are never production assets.

## Run the production build

Prerequisites:

- Rust 1.85 or newer with `wasm32-unknown-unknown`;
- the `wasm-bindgen` CLI matching `Cargo.lock` (currently 0.2.131);
- Python 3.10+ only for scanners, data tools, and browser tests;
- a browser with ES modules, WebAssembly, dialogs, and local storage.

```sh
source ~/.cargo/env
rustup target add wasm32-unknown-unknown
# If needed: cargo install wasm-bindgen-cli --version 0.2.131 --locked
./tools/build_web.sh
```

This performs a release WASM build, runs wasm-bindgen, appends `web/engine-shim.js`, removes the old output, and writes a clean `dist/`. There is exactly one deployed engine module, `assets/engine/retro_engine_v1.js`, and one binary, `assets/engine/retro_engine_v1_bg.wasm`. There is no JavaScript scoring, parsing, ranking, or mock fallback.

To use an already generated pair, set `RETRO_ENGINE_DIR` to a directory containing those two exact filenames. Do not open the site through `file://`; WASM and module fetches require HTTP. Any ordinary static server is sufficient:

```sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory dist
```

### Native release executable

The native launcher serves that same production UI/WASM over a minimal standard-library HTTP server. It binds **127.0.0.1 only**, supports GET/HEAD, rejects other methods and traversal, and supplies `application/wasm` explicitly.

```sh
source ~/.cargo/env
./tools/build_web.sh
cargo build --release --bin retro-next-run
./target/release/retro-next-run --dist dist --port 8000 --open
```

`--open` uses the operating system’s default browser opener. Omit it for headless use. `--port 0` selects a free port. Stop with Ctrl-C. The executable intentionally does not embed a stale copy of the web assets: run it from a directory containing the generated `dist/` or pass `--dist`. It has no remote-bind option and no private-file HTTP route.

The lower-level native recommendation example is also supported:

```sh
cargo run --example native
cargo run --example native -- --scanner /private/path/device-library.json
cargo run --example native -- --device-resolution /private/path/device-resolution.json
cargo run --example native -- --steam-json /private/path/steam-library.json
cargo run --example native -- --steam-hours /private/hours.csv --steam-rich /private/wide.csv
```

Only the public catalogue/demo are embedded by that example. Named private files are read at runtime.

## Imports

Nothing is imported when a file is selected. The UI reads at most 25 MB with `File.text()` and passes text to Rust. Rust parses and validates a side-effect-free preview; the user must review the diff and explicitly confirm replacement. Preview handles are single-use and disappear after another preview, restart, or restore. If another tab changes committed data, a stale preview must be reviewed again.

### Steam wide + newer-hours CSV

Select both files together on **Your Data**:

1. Both begin with exact columns `game,id,hours` and use positive, unique numeric app IDs.
2. The rich wide file has exactly **452 columns**. Preference tags start at the first `1980s` column (currently zero-based index 62); earlier capability columns are not tags.
3. The newer hours file has exactly **10 columns**. Decimal hours are finite and nonnegative and become whole minutes, rounded half-up.
4. Newer hours always win. An empty newer value is **unreported**, not zero and not an older-hours fallback.

Tags and playtime are evidence, not explicit liking, ratings, purchase proof, or automatic tier placements. Null playtime remains null. See [`data/README.md`](data/README.md) for the exact schemas and [`ALGORITHM.md`](ALGORITHM.md) for bounded evidence weighting.

### Device scanner snapshot

The browser cannot enumerate MTP storage. Run the read-only scanner separately, then choose its scanner JSON—not a ROM, archive, or private derived resolution:

```sh
python3 tools/scan_device.py --output /private/path/device-library.json
# A different explicit MTP root can be supplied with --base-url.
```

The scanner uses only `kioclient ls` and `kioclient stat` on recognized retro roots. It does not open, copy, download, hash, or inspect ROM/archive/disc contents. Rust resolves scanner `titles[]` using exact whole-title and scoped-alias joins; no fuzzy matching occurs in JavaScript. Unknown or metadata-only entries receive no invented genres or recommendations. Filename/title presence does not prove ownership, authenticity, contents, or playability.

### Backups

- **Export local backup** includes private Steam evidence, resolved device paths, work state, import history, tiers, and tier history. Protect the downloaded JSON like the original imports. The browser currently exposes local-backup export, not a full-backup restore form; validated restore is available through the core API.
- **Export board JSON** contains only schema/kind, canonical retro work IDs, tier membership, and exact order. Tier restore validates everything, previews the replacement, and replaces rather than merges.

## Exact privacy, storage, reset, and deletion behavior

- The only application storage family is **`retro-next-run.*`**. The adapter never calls origin-wide `localStorage.clear()` and never reads or writes roguelite-tier keys.
- The current adapter stores one atomic JSON snapshot under **`retro-next-run.recommendations.v1`**. Despite that historical relative key name, it contains the complete committed backup: recommendation state/history, explicit owned-elsewhere assertions, Steam taste anchors, the resolved device snapshot (including relative paths), import history, tiers, and tier undo/redo. Pending raw CSV/scanner previews are not persisted.
- Before a normal mutation, a tab rehydrates a newer validated snapshot if another app tab changed it. This prevents a stale Play or Your Data page from overwriting newer imports or tiers. Preview commits instead reject stale state for another review.
- A failed storage write surfaces an action error and rolls back the in-memory mutation. Browsing can continue without storage, and **Engine health** reports that changes cannot persist. Browser quota/private-mode restrictions still apply.
- Local storage is not encrypted. Anyone or any script with access to this browser profile/origin may be able to inspect it. Namespace isolation is not a security boundary between applications hosted on the same origin.
- **Reset recommendations** clears shortlist/completed/dismissed states and recommendation history only. It preserves explicit ownership, Steam/device evidence, import history, tiers, and tier undo/redo.
- **Delete all local data** clears the in-memory private state and removes every `retro-next-run.*` key, including tiers and import history. Other origin keys are untouched. The public catalogue/demo assets are not deleted; the synthetic demo becomes active again in memory and on reload.
- A local-backup download or tier download is a separate user-created file and is **not** erased by browser deletion. Delete exported files separately if desired.

The application fetches only its own static catalogue, demo, UI, and engine files. Private file contents are not sent in those requests. GitHub Pages or the native static server can still see ordinary asset requests; neither receives an import payload because no such endpoint exists.

## Architecture and technical decisions

- `src/model.rs`: public, scanner, private evidence, state, tier, and request types.
- `src/validate.rs`: fail-closed schema, taxonomy, evidence, and namespace checks.
- `src/import.rs`: strict Steam CSV merge and normalized diffs.
- `src/scanner.rs`: exact scanner title/alias resolution in Rust.
- `src/features.rs`: reviewed Steam-tag-to-mechanic mappings; unmapped tags contribute zero.
- `src/recommend.rs`: eligibility, deterministic scoring, blending, MMR, contrast, and explanations.
- `src/engine.rs`: prepared catalogue and tagged native JSON dispatcher.
- `src/ui.rs`: play/library/tier projections, preview handles, backups, reset, and deletion.
- `src/wasm.rs`: raw wasm-bindgen `Engine`, using the same core rather than a browser algorithm.
- `web/engine-shim.js`: initialization and JSON/asset/storage/local-day transport only.
- `web/engine.js`: the UI’s sole API-v1 bootstrap and the only browser localStorage adapter.
- `src/main.rs`: loopback native static launcher.

Candidates must be canonical, eligible, curated retro works. Compilations, arbitrary imported names, modified works, and metadata-only entries cannot become candidates. Regions/discs collapse to canonical works. Owned-elsewhere requires an explicit user assertion. Retro tiers start empty and never reuse roguelite tiers. Shortlists are queues, not positive ratings. Completed/dismissed works are individually restorable.

Daily selection is stable for the host’s **local calendar day** plus request/state. “Another pick” passes exact request-local skips and never persists them as dismissals. Floating-point ordering keys are rounded for native/WASM parity; ordered maps/sets and fixed hashing avoid platform RNG and hash-order differences. See [`CORE_INTEGRATION.md`](CORE_INTEGRATION.md) for the API and [`web/ENGINE_CONTRACT.md`](web/ENGINE_CONTRACT.md) for the browser contract.

## Evaluation

The checked-in evaluation uses **27 synthetic works and three fictional profiles**, never private imports. It compares the full algorithm against editorial, seeded-random, unweighted-cosine, Steam-only, tier-only, no-nearest, and no-MMR variants.

```sh
source ~/.cargo/env
cargo run --example evaluation -- --check
```

`--check` verifies byte-stable [`evaluation/results.json`](evaluation/results.json), [`EVALUATION.md`](EVALUATION.md), and the native/WASM parity fixture. Use `--write` only after an intentional algorithm/fixture change.

The trade-offs are intentionally not hidden: on this fixture, `no_mmr` has higher nDCG@10 (**0.935538 vs 0.878744**) and lower relevance loss (**0.156353 vs 0.240769**) than the full variant. Full MMR instead lowers intra-list similarity (**0.060120 vs 0.104564**) and increases mean distinct series (**9.00 vs 7.00**). MMR therefore sacrifices some measured relevance for diversity; it is not claimed to be universally superior. These are small synthetic heuristic metrics, not user satisfaction, probabilities, or evidence that playtime means liking. Full definitions and every ranked list are linked above.

## Testing

```sh
source ~/.cargo/env
cargo fmt --all -- --check
cargo test --all-targets
cargo clippy --all-targets --all-features -- -D warnings
cargo build --release --target wasm32-unknown-unknown
cargo build --release --bin retro-next-run
cargo run --example evaluation -- --check
./tools/build_web.sh
```

The Rust suite includes 43 tests covering availability, imports, scanner resolution, state/tier behavior, deterministic parity, UI projections, deletion scopes, and native server containment.

For browser tests, install Playwright and both browsers. The original `smoke.py` is an isolated mock-based UI test only:

```sh
./tools/build_web.sh --ui-test /tmp/opencode/retro-next-run-ui
python3 -m playwright install chromium firefox
RETRO_TEST_BROWSER=chromium python3 web/testing/smoke.py
RETRO_TEST_BROWSER=firefox python3 web/testing/smoke.py
```

Real release tests use the unmodified production engine and no mock route:

```sh
./tools/build_web.sh
RETRO_TEST_BROWSER=chromium python3 web/testing/real_smoke.py
RETRO_TEST_BROWSER=firefox python3 web/testing/real_smoke.py
```

They generate synthetic import fixtures by default. For a local private-input run, set `RETRO_TEST_PRIVATE=1` and the three paths `RETRO_TEST_STEAM_WIDE`, `RETRO_TEST_STEAM_HOURS`, and `RETRO_TEST_SCANNER`. Inputs remain in place; downloads and screenshots stay in temporary storage. Never copy private screenshots, backups, scanner output, or import output into `dist/`.

The real matrix covers first-run demo, Steam and scanner previews/commits, persistence, on-device/owned/discovery recommendations, explanations, daily/another, all saved-state filters and individual restores, tier ordering/history/backups, deep links/popstate/new tabs, pagination, 320/390 layouts, keyboard operation, native evaluation, failed-WASM retry, reset versus delete, and unrelated-key preservation.

## Deployment

Deploy the **contents** of `dist/` to `projects/retro-next-run/` in the static site repository. Preserve relative paths and `.nojekyll`. Do not copy the Cargo `target/`, source `private/`, personal `data/*-library.json`, CSVs, test doubles, caches, or native build artifacts into the public app directory.

The public source snapshot lives separately under `projects/retro-next-run/source/` so the Rust project and reproducible evaluation remain inspectable without becoming executable app assets. Run the formatting, Rust test, clippy, WASM build, and `evaluation --check` commands above from that copy. No additional Actions workflow is required; GitHub Pages continues to deploy the static repository normally.

Public application: `https://shuffledseal.github.io/projects/retro-next-run/`.

## Known limitations

- The curated catalogue is fixed at 303 works and is not a complete retro database. There are no runtime metadata, rating, community, or emulator-compatibility APIs.
- Scanner-only joins cannot recreate exact DAT/XML years, unknown canonical IDs, or private compilation membership absent from public data. Current presence tokens are rechecked, but a work omitted from an earlier `discovery_pool` cannot be invented back into it; rebuild offline for a newly evaluated discovery pool or full metadata fidelity.
- Discovery absence is filename/work evidence, not ownership or content verification. Scanner parsing can inherit source naming errors.
- Recommendations and session/minute labels are editorial heuristics, not completion-time promises, compatibility benchmarks, or probabilities. Explicit tiers can lead recommendations, but no tiers are auto-populated.
- The native launcher requires the separately built `dist/`; it is not a single-file portable binary and does not launch games.
- There is no cloud synchronization, cross-device migration UI, or full local-backup restore form. Tier-only restore is available. Local storage is subject to browser quota and profile deletion.
- Evaluation is synthetic and small; real-world personalization quality, catalogue coverage, and the relevance/diversity balance require separate review. The no-MMR results above are retained rather than tuned away.
