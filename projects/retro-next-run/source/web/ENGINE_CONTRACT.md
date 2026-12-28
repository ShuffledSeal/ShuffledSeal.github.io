# Browser engine adapter contract — API v3

`web/engine.js` is the only production bootstrap. It dynamically imports exactly
`./assets/engine/retro_engine_v3.js`; there is no JavaScript production fallback.
The JS shim is expected to instantiate the current Rust/WASM module, create one
long-lived `Engine`, and prepare/validate the public catalogue before resolving.
All methods below may return a value or a Promise. Errors reject/throw with a
readable message and must leave prior committed state unchanged.

## Module and host

```js
export const ENGINE_API_VERSION = 3;
export async function createEngine(host) { /* prepare and return Engine */ }
```

The UI freezes and supplies:

```js
host = {
  apiVersion: 1,
  assets: {
    // name is "catalogue", "baseline" or the synthetic evaluation "demo";
    // resolve only those public JSON assets. Return text for Rust serde_json.
    read(name): Promise<string>
  },
  storage: {
    namespace: "retro-next-run.",
    getItem(relativeKey): string | null,
    setItem(relativeKey, value): void,
    removeItem(relativeKey): void,
    keys(): string[] // sorted relative keys, only within retro-next-run.*
  },
  clock: { dayKey(): "YYYY-MM-DD" } // local day, for a stable daily selection
}
```

The engine chooses relative keys such as `recommendations.v1`, `imports.v1` and
`tiers.v1`. It must not read/write any unnamespaced or `roguelite` key. The UI
never accesses localStorage directly. Storage exceptions should surface in
`health()` and action errors rather than pretending a save succeeded.

`assets.read()` is the catalogue-load adapter. `reloadCatalogue()` re-reads and
atomically prepares the two public assets, returning `Health`; a failed reload
keeps the previous prepared catalogue.

## Common views

`Work` is the public catalogue work shape from `data/README.md`. `Platform` is
`{id, name, kind}`. Work state is `"active" | "shortlist" | "completed" |
"dismissed"`; `active` means no saved state. All lists of works are canonical
retro works only, never arbitrary titles supplied by a browser file.

`Health`:

```js
{
  api_version: 3,
  engine_version: string,
  catalogue_revision: string,
  catalogue_ready: true,
  work_count: number,
  synthetic_demo: boolean,
  device_loaded: boolean,
  device_files: number,
  device_resolved: number,
  device_unknown: number,
  device_migration?: {from_revision, to_revision, files, resolved, unknown, added, removed},
  repair_required?: boolean,
  repair_error?: string,
  storage_available: boolean,
  warnings?: string[]
}
```

`Evaluation` may be the core's native synthetic `EvaluationReport`
(`fixture_version`, `variants[]`, metrics and queries), which the UI renders
without computing a verdict, or `{ok, checks: [{name, passed, detail}]}` for
adapter health checks. It must not require private fixture files.

## Play

- `getPlatforms(): Platform[]`
- `getWork(workId): {work: Work, state}`
- `getTasteProfile(): {synthetic, summary, signals: [{label, explanation}],
  anchors: [{label, preference_tags: string[], synthetic_playtime_minutes?:
  number, hours_text?: string}], notice}`
- `getLibrary({query, platform: string|null, collection: "all"|"shortlist"|
  "completed"|"dismissed", page, page_size})` returns
  `{items: [{work, state}], total, page, counts: {all, shortlist, completed,
  dismissed}, has_previous, has_next}`. Search covers canonical titles and the
  catalogue's exact aliases; page is one-based and clamped by the engine.
- `setWorkState(workId, state): {work_id, state, message}` persists an individual
  state. `active` restores only that work.
- `setOwnedElsewhere(workId, boolean): {owned_elsewhere, message}` records only an
  explicit user assertion. Steam app evidence and filename presence must not be
  silently converted into this set. Library items include `owned_elsewhere`.

`getRecommendations(request)` accepts:

```js
{
  request_kind: "daily" | "another",
  scope: "device" | "owned" | "discover",
  minutes: 0 | 15 | 30 | 60 | 120, // 0 is flexible, not a hard filter
  platform: string | null,
  mood: "any" | "focused" | "relaxed" | "social" | "adventurous",
  avoid_work_ids: string[] // in-memory UI session skips, never dismissals
}
```

It returns `{top, contenders, opposite, scope_notice, empty_message?}`. `top` is
a Recommendation or null; `contenders` is exactly three when enough eligible
works exist; `opposite` is a Recommendation or null. Each Recommendation is:

```js
{
  work: Work,
  state,
  explanation: string, // concise, specific and complete without opening detail
  fit_notes: string[],
  tradeoff?: string
}
```

The opposite's explanation explicitly names the useful contrast. Daily output is
stable for `clock.dayKey()` plus request/state; `another` respects the supplied
session skips without persisting them as dismissals. Device recommendations use
only resolved, eligible canonical works. Generic public discovery and all local
exclusions are resolved in Rust, never JS. Every S–F ranked canonical work is
excluded from top/contenders/contrast until unranked or the rank is undone; its
library, board, ownership and other state remain intact. Imported playtime/tags
are evidence, not ratings.

## Independent Retro Tiers

`getTierBoard()` returns:

```js
{
  tiers: [{id: "S"|"A"|"B"|"C"|"D"|"F", label: string, items: Work[]}],
  can_undo: boolean,
  can_redo: boolean,
  revision: number
}
```

A new profile's board is empty. It is not populated from Steam, discovery or any
other tier namespace. `getTierPool({source: "generic"|"device", query,
platform: string|null, offset, limit})` returns `{items: Work[], total,
next_offset: number|null}` with ranked works omitted. Generic is the public
retro-only catalogue; device is the current resolved device projection.

`tierAction(action)` accepts:

```js
{type:"rank", work_id, tier_id}                  // append / change tier
{type:"move", work_id, direction:"earlier"|"later"}
{type:"unrank", work_id}
{type:"undo"} | {type:"redo"} | {type:"clear"}
```

It returns `{board: TierBoard, message}`. Rank/move/unrank/clear are one undo
step; a new action clears redo. Ordering and history remain in Rust, not JS.

`exportTiers()` returns `{filename, json}`. The JSON includes a versioned
`retro-next-run.retro-tiers` kind, canonical work IDs and exact tier order, not
private file paths. `previewTierImport(json)` parses/validates without mutation
and returns `{preview_id, valid, summary: {ranked, by_tier}, warnings, errors}`.
Unknown/out-of-scope IDs are errors. `commitTierImport(preview_id)` atomically
replaces (not merges) the board and returns `{board, message}`. Preview IDs are
single-use and expire on a later preview or engine restart.

## One-action local handheld import

The normal Play UI exposes only `importDevice({bytes, filename})` from a visible
**Update Library** button. `readLocalFileBytes` enforces the 25 MB transport cap
and passes raw bytes; it does not decode or parse CSV in JavaScript. Rust validates
UTF-8, the RFC4180 headers/rows/paths/IDs and the 50,000-file limit. The shim creates
the existing side-effect-free device preview, throws its readable errors without
committing, or immediately consumes its single-use handle with `commitImport`.
The user never sees a separate preview-confirmation workflow.

Success returns `{message, status, summary}`. Device summaries add `accepted`,
`resolved`, and `unknown` file-row counts to `current`, `incoming`, `added`,
`updated`, `removed`, and `unchanged`; diff counts are unique eligible works.
The main page reports success/error and refreshes recommendations immediately.
On device becomes the default after import unless an explicit scope choice needs
to survive. Previous committed evidence survives read, parse, validation, storage,
or cancelled-selection failure. Raw bytes and pending handles are not persisted.
`repairLibrary()` retries a preserved backup without a new file. If bootstrap
cannot restore the device, it starts with unaffected state, preserves the original
backup verbatim, and sets health `repair_required`/`repair_error`; normal mutations
are blocked while pending. Repair or a valid current CSV writes only after complete
success. Startup itself never fails because of a saved-device migration error.

Scanner `titles[]` JSON and validated existing `DeviceResolution` JSON remain
compatibility inputs to `previewDeviceImport`/raw byte methods. A missing scanner
`generated_at` is an empty informational marker, never an invented timestamp.
Catalogue/demo/other JSON receives clear guidance instead of a raw missing-field
error. Valid non-public `work_id` slugs remain metadata-only; malformed slugs fail.
Filename evidence never asserts content verification.

Legacy `previewSteamImport({wide_csv, hours_csv, wide_filename, hours_filename})`
and `commitImport(previewId)` remain core APIs, not retro web UI controls. Steam
files require exact leading `game,id,hours`; 10-column newer-hours and 452-column
rich-wide inputs are detected in either slot order. Two 10-column inputs name both
files and request the missing rich export rather than fabricating tags. Empty newer
hours remains null/not reported. `getImportHistory()` is newest-first local audit
metadata; failed previews need not persist, committed results do.

## Backup, reset and deletion

- `restoreLocalData(json)` automatically migrates an older device catalogue
  revision using all stored filename/stable-ID/variant evidence. It preserves
  every entry and all user/tier/history state or fails atomically without
  overwriting the saved backup. The health report and local import history expose
  exact migration counts; a current-revision reload does not repeat migration.
- `exportLocalData(): {filename, json}` includes private imported evidence and
  recommendation state; the download warning tells the user to protect it.
- `resetRecommendations(): {message}` clears only work states. It does not reset
  tiers or imported evidence.
- `deleteAllLocalData(): {message}` clears every `retro-next-run.*` key and all
  in-memory private state, including tiers and import history. Public assets are
  unaffected. No other origin storage may be touched.

## Implemented raw Rust/WASM surface and production adapter

`src/wasm.rs` exposes wasm-bindgen initialization plus `new Engine(catalogue)`,
`dispatch`, the original native import/state methods, and the complete v1
projection methods. `web/engine-shim.js` is appended to that generated module by
`tools/build_web.sh`; the resulting single current JS/WASM pair implements this
contract without a second JavaScript domain engine.

Implemented integration details:

1. **Storage identity:** serialized state uses `retro-next-run.state.v1`. The
   complete committed backup, including device/history/tier state, is restored
   through Rust validation and persisted atomically in the host's relative
   `recommendations.v1` key. The host adds `retro-next-run.`.
2. **Device input:** `preview_device_import_bytes` accepts direct handheld CSV,
   scanner `DeviceSnapshot` JSON, or an existing validated `DeviceResolution`.
   Rust performs exact scoped title/alias or explicit canonical-ID joins and
   current work-level presence handling. The normal web UI exposes only CSV.
3. **Play and projections:** platform, mood, minute, daily/another, host day key,
   request-local skips, saved state, explicit ownership, paged library and
   generic/device tier pools are implemented by `src/ui.rs`.
4. **Board history:** global undo/redo, clear, backup validation and replacement
   are atomic Rust operations. A new board remains empty and retro-only.
5. **Preview handles/history:** validated Steam/scanner payloads use single-use
   in-memory IDs, normalized diff summaries and persistent local commit history.
6. **Scoped deletion:** recommendations-only reset preserves tiers/imports;
   full deletion clears the complete core snapshot. The adapter removes every
   namespaced host key but no unrelated origin key.
7. **Cross-tab writes:** normal mutations first rehydrate a newer stored backup.
   Because rehydration invalidates pending handles, stale preview commits fail
   with a request to review a new preview rather than replacing newer data.

`SetOwnedElsewhere` maps directly to the explicit ownership toggle. Native
`EvaluationReport` is rendered directly by the health panel. The integration
shim performs only initialization, JSON transport, host assets/storage/local-day
calls and persistence rollback—not JavaScript scoring, CSV parsing, filename
resolution, ranking or tier mutation.

## Real release tests

`web/testing/real_smoke.py` exercises the production Rust/WASM pair without a
mock module or recommendation fallback. Optional environment-supplied local CSV,
scanner JSON and resolution paths are read only by the local test process and
Playwright's temporary browser profile; they are never copied into public output.
