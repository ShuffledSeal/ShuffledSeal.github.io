# Core architecture and UI integration

## Modules

- `src/model.rs`: typed catalogue, scanner snapshot, private resolution, Steam,
  demo, user-state, tier, and request schemas.
- `src/validate.rs`: schema/version, evidence, taxonomy, and fail-closed checks.
- `src/import.rs`: neutral baseline/demo anchors and legacy order-independent
  10-column hours + 452-column rich Steam merge/diffs.
- `src/device_import.rs`: raw UTF-8/size checks, strict handheld CSV, scanner and
  existing resolution JSON detection, and scanner-compatible stable IDs.
- `src/scanner.rs`: exact title/alias and explicit canonical-ID resolution in
  Rust. Valid non-public IDs stay metadata-only; there is no fuzzy match.
- `src/features.rs`: reviewed tag-to-canonical-mechanic mappings and vector math.
- `src/recommend.rs`: candidate eligibility, scoring, MMR, contrast, evidence.
- `src/engine.rs`: long-lived prepared catalogue, state transitions, native API,
  and tagged JSON dispatcher.
- `src/ui.rs`: native play/library/tier/health projections, single-use import
  handles, board history, backups, scoped reset and deletion.
- `src/wasm.rs`: wasm-bindgen `Engine` adapter over the same core (WASM only).
- `src/evaluation.rs`, `examples/evaluation.rs`: synthetic metrics, stable JSON/
  Markdown, and native/WASM parity fixture generation.

## Native use

```rust
use retro_next_core::{Engine, RecommendationRequest};

let mut engine = Engine::from_catalogue_json(include_str!(
    "data/retro-catalogue.json"
))?;
engine.load_preference_baseline_json(include_str!("data/preference-baseline.json"))?;
let response = engine.recommend(&RecommendationRequest {
    availability: vec![retro_next_core::AvailabilityScope::Discover],
    ..RecommendationRequest::default()
})?;
```

Only the generic public catalogue, neutral empty-anchor configuration, and synthetic evaluation demo should be embedded in a distributed binary.
Personal CSV, scanner, resolution, and backup data enters at runtime. The native
example accepts explicit runtime paths:

```sh
cargo run --example native
cargo run --example native -- --scanner /private/path/retro-library.csv
# The historical --scanner flag also accepts compatible scanner JSON.
cargo run --example native -- --device-resolution /private/path/device-resolution.json
cargo run --example native -- --steam-json /private/path/steam-library.json
cargo run --example native -- --steam-hours /private/hours.csv --steam-rich /private/wide.csv
```

The production native launcher is `src/main.rs` (binary `retro-next-run`). It
serves the separately built `dist/` UI/WASM on loopback only and does not add a
network stack to the core:

```sh
./tools/build_web.sh
cargo build --release --bin retro-next-run
./target/release/retro-next-run --dist dist --open
```

Use `--port 0` for an ephemeral port. No remote-bind or private-file route is
provided.

## WASM build and raw interface

```sh
source ~/.cargo/env
cargo build --release --target wasm32-unknown-unknown
# Normally use ./tools/build_web.sh: it runs wasm-bindgen, appends the adapter,
# and emits exactly one current JS/WASM pair in dist/assets/engine/.
```

`WasmEngine` is exported as JavaScript class `Engine` and holds one prepared
core. Constructor input is public catalogue JSON text. Methods return JSON
strings or throw readable errors. Important methods include:

- `recommend(requestJson)` for the full structured recommendation contract;
- `get_recommendations(playRequestJson)` for `{top, contenders, opposite, ...}`;
- `get_platforms`, `get_work`, `get_taste_profile`, `get_library`,
  `get_tier_board`, `get_tier_pool`, `tier_action`;
- `load_preference_baseline(baselineJson)` for the neutral cold-start configuration;
- `preview_steam_import(wideCsv, hoursCsv)` plus named-file compatibility,
  `preview_device_import(scannerJson)`, `preview_device_import_bytes(bytes,
  filename)`, `commit_import(previewId)`, `get_import_history`;
- `export_tiers`, `preview_tier_import`, `commit_tier_import`;
- `export_local_data`, `restore_local_data`, `reset_recommendations`,
  `delete_all_local_data`;
- `health`, `reload_catalogue`, `evaluate`, `set_storage_available`,
  `storage_keys`;
- `dispatch(callJson)` for every native `EngineCall` operation.

The tagged dispatcher uses snake-case operation names, for example:

```json
{"operation":"get_recommendations","request":{"request_kind":"another","scope":"device","minutes":30,"platform":null,"mood":"any","avoid_work_ids":[]}}
```

```json
{"operation":"tier_action","action":{"type":"rank","work_id":"ikaruga","tier_id":"S"}}
```

```json
{"operation":"commit_import","preview_id":"device-preview-00000001"}
```

## Production web API v3 shim

`web/engine-shim.js` implements `web/ENGINE_CONTRACT.md`. The production build
appends it to wasm-bindgen's module so `assets/engine/retro_engine_v3.js`
exports both `ENGINE_API_VERSION=1` and `createEngine(host)` alongside the raw
WASM exports. The UI mock is not copied or used by production.

The shim remains thin:

1. Validate `host.apiVersion === 3` and read only `catalogue`, `baseline`, and
   the synthetic evaluation `demo` through `host.assets.read()`.
2. Instantiate one raw WASM `Engine`, load the neutral baseline, restore a
   validated local backup if present, migrate only an old synthetic-demo snapshot,
   and retain the instance for the session. Old device catalogue revisions are
   re-resolved atomically from every stored filename/stable ID; entry-set checks,
   current catalogue validation and a structured added/removed/unknown report are
   required before replacement. User state, tiers and import history survive. If
   migration still fails, bootstrap catches it and restores unaffected state with
   `restore_unaffected_local_data`; original storage is retained verbatim and Repair
   Library/current CSV recovery is exposed instead of a fatal engine start.
3. Probe host storage and call `setStorageAvailable`; surface storage failures
   in health/actions instead of claiming a successful save.
4. Adapt host method arguments/results to the JSON-string methods above. Device
   imports pass raw bytes and the filename extension to Rust. `importDevice`
   validates a preview and immediately consumes its handle in one user action;
   errors never commit. Inject `host.clock.dayKey()` as `day_key` for daily
   requests. Do not score, rank, resolve filenames, parse CSV, or mutate tiers in
   JavaScript.
5. Persist after mutations using `exportLocalData()`. Pending preview handles
   are intentionally not persisted and expire on restart/restore. A failed
   catalogue reload is atomic and keeps the previous prepared catalogue.
6. Use only relative host-storage keys returned by
   `Engine::storage_relative_keys()`. The current adapter deliberately stores
   one complete atomic backup in `recommendations.v1`; the host adds the
   `retro-next-run.` namespace. Never read or write a roguelite key. Before
   ordinary mutations, refresh a snapshot changed by another app tab. A pending
   preview cannot survive rehydration, so its commit is rejected as stale for
   renewed review rather than overwriting newer data.

For deletion, call `deleteAllLocalData()` and remove every key exposed by the
already namespaced `host.storage.keys()`. Do not call origin-wide
`localStorage.clear()` and do not touch keys outside `retro-next-run.*`. The web
footer action also removes only matching session-storage scope keys.
`resetRecommendations()` is different: it clears work states/history only and
preserves tiers, committed scanner evidence, Steam evidence, and import history.

Backups and Steam/device preview responses may contain personal evidence. Keep
them in local runtime/storage only; never include them in evaluation, logs,
static assets, or published output. Tier-only exports contain canonical public
work IDs and order, not device paths.

## Scanner fidelity boundary

The scanner path performs exact whole-title/public-alias joins with scoped
aliases and canonical region/disc grouping. Unmatched titles remain
metadata-only and feature-free. It is not a replacement for the offline pinned
DAT/XML resolver: title-only scanner input cannot recreate exact DAT years or
private compilation memberships that are absent from the public catalogue.
Direct CSV can carry an audited non-public canonical ID, but that ID remains
metadata-only and receives no invented features or eligibility. Current local discovery presence tokens are rechecked on every request. Public
discovery is always the full generic eligible pool and is never filtered by a
private build. Use the offline builder for full private metadata fidelity, not
for encoding ownership or absence into public JSON.
