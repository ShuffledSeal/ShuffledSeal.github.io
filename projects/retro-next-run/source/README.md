# Retro Next Run

A local-first retro recommendation page with a top pick, three contenders, a deliberate contrast, searchable/filterable library, saved shortlist/completed/dismissed states, and an independent S–F Retro Tiers board. The deterministic Rust core runs natively and as WebAssembly. There is no account, analytics, runtime metadata service, upload endpoint, ROM reader, external artwork, or roguelite-tier reader.

## Use the app

1. Open **Picks**.
2. Choose **Import CSV** or **Update CSV** and select **`retro-library.csv`** directly.
3. Wait for the local success count. Recommendations refresh immediately and **On device** becomes the default after the first import. Choose **PSP** or another platform to filter the hand immediately.
4. Use **View on-device picks** at any time. If you explicitly selected **Discover** or **Owned elsewhere**, a later import preserves that choice instead of switching it behind your back.

That is the entire normal import flow: **one CSV, one file choice, no JSON conversion, no Steam upload, and no preview-confirmation maze**. A malformed, oversized, failed, or cancelled selection leaves the previous valid library and recommendations intact. The legacy `data.html` URL redirects to this control.

Catalogue upgrades are also automatic. When a saved device join has an older revision, Rust re-resolves its stored filenames, stable work IDs and variant metadata against the current catalogue. Current stable IDs join directly; missing IDs receive one conservative exact-title/alias retry; unmatched files remain metadata-only rather than disappearing. The migration reports preserved files, resolved/unknown rows and added/removed eligible works, records local import history, and preserves shortlist/completed/dismissed state, Retro Tiers and tier history. Validation or persistence failure leaves the prior state and saved backup untouched.

A saved-device restore problem never blocks application startup. `createEngine` catches it, restores valid unaffected preferences/work states/tiers/history, and preserves the original backup bytes without an automatic write. The main page exposes **Repair Library** to retry migration; choosing the current CSV is another explicit repair path. Normal mutations remain blocked during unresolved recovery rather than falsely claiming to persist. A successful repair preserves completed/shortlist/dismissed state and Retro Tiers; failed repair leaves the original storage byte-for-byte intact.

The public site never includes a personal CSV, scanner inventory, private resolution, backup, personal filename, or personal path. Browser imports are parsed by Rust and persisted only in the current browser profile under `retro-next-run.*`.

## Public data and neutral cold start

The production build contains only:

- `data/retro-catalogue.json`: 1,197 games and 12 playable collections, with 1,186 independently curated Discover works and source-backed public metadata,
- `../art/` with local gameplay, cover and title images, studio credits, community scores and per-image sources,
- `data/preference-baseline.json`: an explicitly neutral empty-anchor configuration, not derived from any person’s Steam history, device, ownership or playtime;
- `data/demo.json`: fictional anchors used only by the reproducible synthetic evaluation;
- the HTML/CSS/JavaScript UI and exactly one current wasm-bindgen JS/WASM pair.

New and fully deleted profiles have no built-in preference anchors. Initial picks use the existing cold-start formula with public game metadata and selected session filters; explicit Retro tiers can personalise later picks. Existing valid saved anchors and other state are preserved on upgrade rather than silently erased. Roguelite tier rankings are never read or reused as Retro Tiers.

Generic Discover is editorially curated and has no ownership, presence or absence evidence. Device filenames/paths, compilation membership and explicit owned-elsewhere exclusions are evaluated locally by Rust for each request. A user-imported known work remains fully functional on device even when it is not independently selected for Discover.

New uninstalled GBA ROM-hack Discover additions require stable meaningful releases, reliable provenance, substantial polished content or an exceptionally regarded focused improvement, and specific reception/review/reputation/award evidence. Demos, abandoned/WIP, broken, joke/filler and mixed-evidence candidates are excluded conservatively. This editorial gate never removes or hides user-provided library works.

The **Lightweight / modest hardware** facet accepts only source-backed expected-lightweight requirements and excludes unknown/demanding work. It supplies no FPS claim, benchmark, device certification or guarantee; performance is untested and source-port/emulator/map choices still matter. See [PRIVACY.md](PRIVACY.md) for the storage inventory and network boundary.

## Handheld CSV contract

Use UTF-8 RFC4180 CSV, up to 25 MB and 50,000 file rows. Required headers are:

```text
title,platform,filename,relative_path
```

An optional fifth header is `work_id`. Header order is flexible; missing, duplicate, and unknown headers are rejected. One record represents one supplied game file. Quoted commas, doubled quotes, CRLF/LF, Unicode, and a leading UTF-8 BOM are supported. Empty records/fields, malformed quoting, inconsistent column counts, duplicate case-sensitive paths, invalid UTF-8, and file-limit excess produce readable local errors.

`relative_path` must be a nonempty forward-slash relative path. Absolute paths, drive paths, backslashes, empty components, `.` and `..` are rejected. Stable entry IDs use the scanner contract: `system + first 20 hex characters of SHA-256(system + NUL + case-sensitive relative_path)`.

When present, `work_id` is a lowercase canonical slug:

- an exact public ID joins the existing curated `Work`;
- a valid ID absent from the public catalogue remains a **metadata-only identity**, with no invented genre, release, mechanic, or recommendation eligibility;
- a malformed ID is rejected;
- an omitted/empty ID falls back to the scanner's conservative exact whole-title/scoped-alias resolution.

Unknown, metadata-only, modified, and unresolved files stay in local evidence but cannot become personalised candidates. Device scope notices distinguish file rows, public catalogue joins, feature-free identities, unknown rows, and unique eligible works. Filename evidence is not proof of ownership, authenticity, content, or playability.

## Recommendations and saved state

- **On device** uses only resolved, eligible, curated canonical works. It is the default when device evidence exists and after a successful import unless the user explicitly chose another scope.
- **Owned elsewhere** contains only explicit user assertions.
- **Discover** starts from the full generic public pool and applies local device, compilation and owned-elsewhere exclusions on every request.
- Assigning any Retro Tier S–F immediately excludes that canonical work from the top pick, contenders and contrast in every Picks scope. It stays on the tier board and in the normal library/device inventory. Changing tiers keeps it excluded; unranking or undoing the rank restores eligibility subject to existing completed/dismissed/availability rules. Other work states, ownership and history are unchanged.
- Platform, session, and mood changes refresh the hand immediately. Daily selection is stable for the local day; **Shuffle** uses request-local skips and never saves a dismissal.
- Shortlist, completed, and dismissed states are individually restorable through the library filters. They do not erase independent tier judgments.

Removing the person-derived baseline changes only the initial evidence: new users now receive neutral cold-start picks. The existing cold-start scoring formula is unchanged. Ranked-work exclusion is a shared Rust eligibility rule in native and WASM, not a JavaScript display filter. See [`ALGORITHM.md`](ALGORITHM.md) and [`EVALUATION.md`](EVALUATION.md). No game-specific runtime network metadata was added.

## Retro Tiers

The board follows the simple standalone roguelite tier-list interaction model without sharing its storage:

1. Find a retro work in the generic or on-device pool.
2. Choose **Rank**, then tap/keyboard-select S, A, B, C, D, or F.
3. Use **Earlier**, **Later**, **Change tier**, or **Unrank**. No dragging is required.
4. Undo/redo, export a path-free JSON board, clear, or restore a validated board backup.

Retro Tiers start empty and use only `retro-next-run.*`. They never read roguelite keys and are never auto-populated from Steam or device presence. The on-device pool is selected automatically when a handheld library exists.

## Gallery and catalogue maintenance

The checked-in `data/retro-catalogue.json` is the source of truth for the current catalogue. Each stable ID maps to one entry in `../art/index.json`. Keep the existing IDs when adding aliases so personal tiers and device imports continue to work. The additional text, player counts and links are display data. Scoring still uses the Rust engine.

Each image reference is a triple of pack number, byte offset and length. For example, a gameplay triple starting with 2 points into `../art/play2.bin`. Packs concatenate independent WebP and PNG images without a container header. To add an image, append its bytes to the corresponding pack, record the triple under its game ID, and add its original URL in `../art/credits.json`. Run `python3 tools/verify_gallery.py` before building. The web build copies this folder and the checked-in catalogue into the release. The old DAT importer reconstructs the reference set in `.cache/reference/` for historical comparisons.

For the source-reviewed completion/Discover pipeline, edit `tools/completion_curation.py` and run `python3 tools/build_completion.py --fetch-art`. The tool accepts no private input; artwork downloads occur only through that explicit flag and are cached under ignored `.cache/`. Source/packed hashes, gallery joins, editorial quality evidence, requirements and generated `COMPLETION_SOURCES.md` are checked before release. Existing SNES artwork for Super Mario World is preserved, with separate `gba_play`, `gba_cover` and `gba_title` records for Super Mario Advance 2.

## Run the production build

Prerequisites: Rust 1.85+, `wasm32-unknown-unknown`, the matching `wasm-bindgen` CLI (currently 0.2.131), and Python 3.10+ only for optional scanner/data/browser tools.

```sh
source ~/.cargo/env
rustup target add wasm32-unknown-unknown
./tools/build_web.sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory dist
```

Do not open through `file://`; modules and WASM require HTTP. `RETRO_ENGINE_DIR` can name a directory containing the exact prebuilt `retro_engine_v3.js` and `retro_engine_v3_bg.wasm` pair. Engine API v3 and versioned v3 filenames are checked together, and the clean build ships exactly one pair so cached v1/v2 HTML/JS/WASM cannot be mixed into the recovery release. There is no JavaScript scoring, CSV parsing, resolution, ranking, or production mock fallback.

### Native executable

```sh
source ~/.cargo/env
./tools/build_web.sh
cargo build --release --bin retro-next-run
./target/release/retro-next-run --dist dist --port 8000 --open
```

The launcher binds 127.0.0.1, serves only the generated static build, supplies the WASM MIME type, and has no private-file HTTP route. The lower-level native example accepts the same CSV directly:

```sh
cargo run --example native -- --scanner /private/path/retro-library.csv
```

The historical flag name is retained for CLI compatibility. Existing scanner JSON and validated device-resolution JSON remain supported core/native compatibility inputs, but they are not part of the normal web journey. Named private files are read only at runtime and are never embedded.

## Storage and privacy

Read the user-facing [PRIVACY.md](PRIVACY.md), also linked in both app footers.

- A neutral first run creates no storage key. Once you save a change, committed state is one atomic JSON snapshot under `retro-next-run.recommendations.v1`.
- It contains recommendation state/history, explicit owned-elsewhere marks, preference anchors, resolved device evidence (including filenames/relative paths needed for stable migration), import history, Retro Tiers, and tier undo/redo.
- Raw selected CSV bytes, pending internal previews and computed recommendation results are not persisted. Picks are recomputed locally. The selected On device/Owned/Discover tab is only a tab-local `retro-next-run.scope` session preference.
- Cross-tab reads/writes rehydrate current state or reject stale mutations rather than overwriting newer data. Storage failures roll back the mutation and surface an error.
- **Delete local Retro data** requires confirmation, removes all and only `retro-next-run.*` local/session keys in current app tabs, preserves unrelated/Roguelite storage, and restores a working neutral state without creating a fresh snapshot.
- Local storage is not encrypted. Anyone with access to this browser profile/origin may inspect it. Namespace isolation is not a security boundary between apps on one origin.
- Tier export is an explicit download containing only canonical retro work IDs and exact order, never paths. Full local-backup/reset APIs remain available to native/core integrations; the old competing Data workflow is not exposed in the web UI.

The app fetches only same-origin static catalogue, neutral configuration, synthetic evaluation demo, UI, fonts, packed art, and engine files. It has no analytics, telemetry, cookies, service worker, remote media or upload endpoint. File contents and preference/usage state are never sent by the app to GitHub Pages or a metadata service. GitHub still receives ordinary static-site request metadata such as IP address and user agent; external links are user-initiated and leave the local-only boundary.

## Architecture

- `src/device_import.rs`: byte-level UTF-8/size checks, strict CSV/JSON transport detection, stable scanner-compatible snapshots, and existing resolution-input compatibility.
- `src/scanner.rs`: exact title/scoped-alias and explicit canonical-ID resolution in Rust.
- `src/import.rs`: normalized preference anchors and legacy Steam merge helpers. Steam format auto-detection remains covered by core tests but is not a retro web upload flow.
- `src/features.rs`: reviewed Steam-tag-to-mechanic mappings; unmapped tags contribute zero.
- `src/recommend.rs`: unchanged eligibility, scoring, blending, MMR, contrast, and explanations.
- `src/engine.rs`, `src/ui.rs`: prepared catalogue, atomic state/import operations, projections, and native dispatcher.
- `src/wasm.rs`: the same core compiled for the browser.
- `web/engine-shim.js`: JSON/byte transport, host assets/storage/local day, immediate import commit, and persistence rollback only.
- `web/play.js`, `web/tiers.js`: DOM and interaction only.
- `src/main.rs`: loopback native static launcher.

## Verification

```sh
source ~/.cargo/env
cargo fmt --all -- --check
cargo test --all-targets
cargo clippy --all-targets --all-features -- -D warnings
cargo build --release --target wasm32-unknown-unknown
cargo build --release --bin retro-next-run
cargo run --example evaluation -- --check
python3 tools/verify_gallery.py
python3 tools/audit_privacy.py
python3 tools/test_completion.py
./tools/build_web.sh
RETRO_TEST_BROWSER=chromium python3 web/testing/real_smoke.py
RETRO_TEST_BROWSER=firefox python3 web/testing/real_smoke.py
```

The Rust suite covers availability, imports, exact resolution, CSV/JSON parity, malformed inputs, state/tier behavior, deterministic native/WASM parity fixtures, deletion scopes, and native server containment. Browser tests always use the real production Rust/WASM engine, never a mock.

For the audited local device files, supply paths only through the environment:

```sh
RETRO_TEST_DEVICE_CSV=/private/retro-library.csv \
RETRO_TEST_DEVICE_JSON=/private/device-library.json \
RETRO_TEST_DEVICE_RESOLUTION=/private/device-resolution.json \
cargo test --test device_csv_import

RETRO_TEST_DEVICE_CSV=/private/retro-library.csv \
RETRO_TEST_DEVICE_JSON=/private/device-library.json \
RETRO_TEST_BROWSER=chromium python3 web/testing/real_smoke.py
# Repeat with RETRO_TEST_BROWSER=firefox.
```

The real browser matrix checks JSON compatibility and direct CSV commit, privately derived success counts, immediate On device/PSP cards, explicit-scope preservation, shortlist/completed/dismissed/restore, failed-import and cancelled-selection atomicity, reload, search/filter/pagination/details, independent tier ranking/reorder/undo/export/persistence, ranked-pick exclusion/refill and cross-tab restore, 320/390 layouts, legacy Data redirect, failed-WASM retry, CSP compatibility, and selective local-data deletion. Every off-origin HTTP request is blocked; fetch/XHR/beacon/socket/service-worker APIs are instrumented and imported paths/raw CSV are checked without printing private rows. Set `RETRO_TEST_BASE_URL` to repeat it against the deployed Pages URL.

Inputs stay in place. Test output reports only aggregate results. Never copy private CSVs, screenshots of private paths, backups, scanner output, or resolution output into `dist/`.

## Deployment

Deploy the **contents** of `dist/` to `projects/retro-next-run/` in the static site repository, preserving relative paths and `.nojekyll`. Keep the generic inspectable source under `projects/retro-next-run/source/`. Do not copy Cargo `target/`, `private/`, personal library files, raw CSVs, caches, or browser test doubles into public assets.

Public application: <https://shuffledseal.github.io/projects/retro-next-run/>.

## Known limitations

- The curated catalogue has 1,209 titles and is not a complete retro database. Valid metadata-only IDs cannot become recommendations until curated; locally supplied known works are not subject to the uninstalled editorial quality gate.
- Filename joins do not verify content or ownership. Public discovery contains no ownership/absence signal; all exclusions are local runtime state.
- Session/minute labels are editorial heuristics, not completion promises, compatibility benchmarks, ratings, or probabilities.
- The native launcher requires the separately built static `dist/` and does not launch games.
- Evaluation is synthetic and small; real-world relevance and diversity remain heuristic rather than measured user satisfaction.
