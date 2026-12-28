# Retro data contract and Rust integration

## Distribution boundary

| File | Status | Purpose |
|---|---|---|
| `data/retro-catalogue.json` | **Public** | Generic canonical works, releases, original editorial mechanics/descriptions, taxonomy and filtered discovery references. No device entries or Steam hours. |
| `data/demo.json` | **Public** | Entirely fictional taste anchors for the reproducible synthetic evaluation, not the normal first-run baseline. |
| `data/preference-baseline.json` | **Public** | Neutral empty-anchor cold-start configuration. Not derived from any personal history, ownership or device. |
| `data/device-library.json` | **Private input** | Existing filename-only scan. Never publish. |
| `data/steam-library.json` | **Private output** | Per-app playtime and rich Steam tag evidence. Never publish. |
| `private/device-resolution.json` | **Private output** | Exact filename/DAT joins, variant information and work-level exclusion tokens. Never publish. |
| `private/validation-report.json` | **Private output** | Inventory-derived counts and discovery exclusions. |
| `private/validation-standalone.json` | **Private output** | Reopened-file validation result. |
| External `retro-library.csv` | **Private upload/export** | Optional deterministic path-preserving export with reliable canonical work IDs. Never publish. |
| `private/psp-set-audit.json`, `private/psp-metadata-audit.json`, `private/psp-corrective-diff.json` | **Private audit outputs** | Fresh membership proof, all-row PSP metadata review and exact corrective diffs. |

The repository `.gitignore` excludes personal imports, private outputs, CSVs and metadata caches; explicitly synthetic `tests/fixtures/device/*.csv` files are the only CSV exception. A filename match is not proof of ownership, authenticity, contents or playability; every resolved entry has `content_verified: false`.

## Current gallery

Use the checked-in catalogue for web builds and run `python3 tools/verify_gallery.py` from the source directory. See [gallery maintenance](../README.md#gallery-and-catalogue-maintenance) for image and index changes. The historical importer below writes the pre-gallery reference files to `.cache/reference/` by default.

## Rebuild and validate the historical reference

Python 3.10+ and only the standard library are needed **at build time**:

```sh
# First build: fetch only commit-pinned, SHA-256-checked metadata.
python3 tools/build_catalogue.py \
  --metadata-dir .cache/libretro-metadata \
  --fetch-metadata \
  --steam-hours /private/path/to/newer-hours.csv \
  --steam-tags /private/path/to/rich-tags.csv

# Later builds are fully offline when the same cache is present.
python3 tools/build_catalogue.py \
  --metadata-dir .cache/libretro-metadata \
  --steam-hours /private/path/to/newer-hours.csv \
  --steam-tags /private/path/to/rich-tags.csv

python3 tools/validate_data.py
```

To regenerate a private upload CSV, add `--library-csv /private/path/to/retro-library.csv` to the builder and validator. Its exact columns are `title,platform,filename,relative_path,work_id`. Every source path is preserved. Resolved entries receive `canonical_work_id`; unresolved entries retain an intentionally blank ID. The Type-0 review is the sole source-title canonicalization override.

The optional private device input creates only private runtime evidence. `--no-device` skips that private resolution. In either mode, public discovery is the same generic full pool and contains no ownership, presence or absence signal. Device exclusions are applied locally at runtime. There are no wall-clock timestamps in generated JSON. Identical inputs produce byte-identical, sorted, indented UTF-8 JSON.

The Rust runtime needs neither Python nor network access. Only the public JSON files should be embedded in a public binary.

## Direct `retro-library.csv`: handheld import contract

The normal web journey is **Play → Update Library → choose `retro-library.csv`**. No JSON conversion, Steam upload, preview review, or separate confirmation is exposed. Rust validates and atomically commits the replacement, then refreshes recommendations. A failed or cancelled selection leaves the previous valid library untouched.

The UTF-8 RFC4180 header contains required `title,platform,filename,relative_path` fields and optional `work_id`. Header order is flexible; missing, duplicate, or unsupported headers are errors. The file limit is 25 MB and 50,000 records. Quoted commas, escaped double quotes, Unicode, CRLF/LF, and a UTF-8 BOM are valid. Empty records/required fields, malformed rows, duplicate case-sensitive `relative_path` values, invalid UTF-8, absolute/traversing paths, and excess rows are errors.

Paths must use forward slashes and be relative. `.`/`..`, empty components, drive prefixes and backslashes are rejected. Scanner-compatible stable IDs are derived from the exact system and path. No file content is read.

`work_id` uses a lowercase canonical slug. A public catalogue ID produces the same curated join as exact-title resolution. A valid slug absent from `works[]` is retained as metadata-only canonical identity with **no invented `genres`, `mechanics`, release or eligibility**. A malformed slug is an error. If the field is absent or empty, conservative exact whole-title/platform-scoped alias resolution is used. Unknown and unresolved rows cannot become recommendation candidates.

The preview/commit API reports `accepted`, `resolved`, and `unknown` as file-row counts; `added`, `removed`, and `unchanged` are unique eligible-work diffs. The simple UI consumes the validated commit immediately rather than presenting a separate review workflow. Existing scanner `titles[]` JSON and validated `DeviceResolution` JSON remain native/core compatibility inputs, with optional missing scanner `generated_at` defaulting to an empty marker rather than an invented time. Wrong JSON documents receive guidance to choose the scanner or handheld CSV.

A restored `DeviceResolution` whose `catalogue_revision` differs is migrated automatically instead of rejected. The migration reconstructs filename evidence from every stored entry, preserves stable IDs/variants, and resolves against the current catalogue. Current IDs join directly; absent IDs may use a unique exact platform/title alias; otherwise their old canonical identity remains metadata-only. Entry-count and ID-set equality checks prohibit silent file loss. Restore/reload is atomic and leaves user state, tiers/history and import history intact. `Health.device_migration` reports `from_revision`, `to_revision`, `files`, `resolved`, `unknown`, `added`, and `removed`; a persistent migration entry is added to local import history. Current-revision restores do not repeat it.

If migration cannot validate, bootstrap still succeeds with `restore_unaffected_local_data`: only the in-memory device is deferred, while valid preferences/work states/tiers/history remain available. The shim retains the original backup bytes, suppresses automatic persistence and exposes `repair_required`/`repair_error` plus Repair Library. Retrying migration or committing a valid current CSV replaces the old backup only after complete validation and storage success; otherwise the original bytes remain unchanged.

## `preference-baseline.json`: exact public schema

```text
{
  schema_version: "1.0",
  kind: "retro-next-run.preference-baseline",
  notice: string,
  anchors: [{
    anchor_id: string,          // unique baseline:* namespace
    label: string,              // generic preference-group label
    preference_tags: string[]   // optional non-personal editorial defaults; production has no anchors
  }]
}
```

`anchors_from_baseline` supports explicitly non-personal defaults with `playtime_minutes: null` and no global median, but the production `anchors` array is empty. New users therefore receive the existing neutral cold start based on public metadata and session filters. Existing restored state is not overwritten, and deletion returns to this neutral state. Synthetic `demo.json` remains isolated for evaluation.

## `retro-catalogue.json`: exact schema

JSON types below use `string?` for a nullable string. All object fields shown for `Work`, `Release`, `SessionFit`, `Alias`, `Provenance`, `Artwork` and `Discovery` are required except the explicitly marked optional alias scopes, discovery `language_note`, and optional `requirements` object. Within `TechnicalRequirements`, only `project_type`, `base`, `setup` and `performance_note` are required; its other fields are optional.

### Top level

| Field | JSON type | Meaning |
|---|---|---|
| `schema_version` | string | Currently `"1.0"`. Reject unsupported major versions. |
| `catalogue_revision` | string | Editorial/data revision, currently `2026-12-28`. |
| `title` | string | Human-readable catalogue name. |
| `deterministic` | boolean | `true`. |
| `license` | object | `{spdx: string, url: string, attribution: string}`. |
| `scope` | object | `{minimum_original_year: number, maximum_original_year: number, rule: string, recommendation_rule: string, ownership_rule: string}`. |
| `sources` | object map | Source ID to `OriginalSource` or `OfflineSource`, discriminated by `type`. |
| `platforms` | object map | Platform ID to `{name: string, kind: string}`. Current kinds: `arcade`, `computer`, `console`, `handheld`. |
| `taxonomy` | object | Exact shape below. |
| `works` | array of `Work` | Sorted by stable work ID. |
| `discovery_pool` | array of `Discovery` | Sorted by work ID; references works in `works`. |

`taxonomy` is:

```text
{
  genres: string[],
  mechanics: { [mechanic_id: string]: string },
  session_shapes: { [session_id: string]: string },
  interruption_tolerance: { [level_id: string]: string },
  handheld_fit: { [fit_id: string]: string }
}
```

`OriginalSource` has:

```text
{
  type: "original-editorial",
  revision: string,
  url: null,
  license: string,
  notes: string
}
```

`OfflineSource` has:

```text
{
  type: "offline-build-metadata",
  repository: string,
  commit: string,
  path: string,
  url: string,
  retrieved_on: string,
  sha256: string,
  license: string,
  license_url: string,
  notes: string
}
```

### `Work`

| Field | JSON type | Rule |
|---|---|---|
| `id` | string | Stable lowercase slug; canonical work key across platforms. |
| `title` | string | Canonical display title. |
| `kind` | string | `game` or `compilation`. |
| `series` | string? | Curated series label. |
| `aliases` | `Alias[]` | Alternate and regional titles; sorted deterministically. |
| `releases` | `Release[]` | Original platform-release records; sorted by year then platform. |
| `genres` | string[] | Curated IDs from `taxonomy.genres`. |
| `mechanics` | string[] | Curated IDs from `taxonomy.mechanics`. |
| `description` | string | Original concise editorial description, not scraped prose. |
| `session_fit` | `SessionFit` | Editorial fit, not emulator benchmark or minute estimate. |
| `included_work_ids` | string[] | Compilation/exclusion component tokens. Some components intentionally have no standalone `Work`; do not assume this list joins back to `works`. |
| `recommendation_eligible` | boolean | Known-feature works can be ranked and used from explicit local device/owned evidence. Generic Discover remains a curated ordinary-game subset. |
| `confidence` | string | Current curated works use `high`; not a numeric probability. |
| `provenance` | `Provenance[]` | Editorial provenance; release-specific evidence is on each release. |
| `artwork` | `Artwork` | Gallery entries use `{kind: "local-gallery", uri: "./art/index.json#<id>"}`. |
| `requirements` | `TechnicalRequirements?` | Optional public project/base/setup/compatibility metadata; no downloads or personal evidence. |

`TechnicalRequirements` contains `project_type` (`mod` or `rom-hack`), `base`, `setup`, `performance_note`, optional `base_work_id`, `engine`, `lightweight`, `status`, `language`, `maps`, `multiplayer` and `content_notes`. `lightweight: null`/omitted means unknown, `false` means demanding, and only `true` enters the lightweight facet. A positive entry requires an engine and an explicit untested-performance disclosure. `base_work_id`, when present, must reference a different public work; it is used for relationships such as Super Mario Advance 2 patches.

`Alias`:

```text
{
  name: string,
  kind: string,               // "alternate-title" in this revision
  platforms?: string[],        // if present, scope lookup to these platforms
  regions?: string[]           // optional additional region disambiguation
}
```

A global alias that maps to multiple works fails closed. Platform/region-scoped aliases take precedence. No fuzzy or prefix match is part of the contract.

`Release`:

```text
{
  platform: string,           // key in top-level platforms
  year: number,               // original platform-release year, not every region's date
  title: string,              // exact cleaned metadata title when available
  source_ids: string[],        // keys in top-level sources
  confidence: "high" | "medium"
}
```

`SessionFit`:

```text
{
  session: string,                    // key in taxonomy.session_shapes
  interruption_tolerance: string,     // high | medium | low
  handheld_fit: string,               // excellent | good | conditional
  note: string
}
```

`Provenance`:

```text
{source_id: string, fields: string[], confidence: string}
```

`Discovery`:

```text
{
  work_id: string,
  reason: string,
  language_note?: string
}
```

Discovery is a generic public editorial list. It intentionally has no absence, ownership or device field. Local `present_work_ids`, compilation membership and explicit owned-elsewhere marks are applied by Rust at runtime.

## `private/device-resolution.json`: exact entry contract

The private top level contains:

```text
{
  schema_version: string,
  catalogue_revision: string,
  private: true,
  distribution: string,
  source_device_sha256: string,
  limitations: string[],
  summary: object,                 // counts; safe to parse as serde_json::Value
  entries: DeviceResolution[],
  present_work_ids: string[],
  unresolved_entry_ids: string[]
}
```

`present_work_ids` contains canonical work IDs, public IDs and component/parent exclusion tokens. Not every token has a public `Work`.

Every `DeviceResolution` has exactly:

```text
{
  device_entry_id: string,
  system: string,
  original_filename: string,
  relative_path: string,
  status: "resolved_catalogue" | "resolved_metadata_only" |
          "resolved_modified_work" | "unresolved",
  canonical_work_id: string?,
  catalogue_work_id: string?,
  resolved_title: string?,
  release: ReleaseEvidence?,
  match: MatchEvidence,
  variant: Variant,
  recommendation_eligible: boolean,
  content_verified: false
}
```

`ReleaseEvidence`:

```text
{
  platform: string,
  year: number?,
  source_ids: string[],
  year_basis: string
}
```

`year_basis` distinguishes exact offline metadata, curated fallback after an exact public-work join, standard-IWAD curation and `unavailable-not-inferred`. Null is never replaced with zero or guessed from a filename.

`MatchEvidence`:

```text
{
  method: string?,
  confidence: "high" | "medium" | "none",
  source_ids: string[],
  reason: string
}
```

`Variant`:

```text
{
  kind: "standard" | "compilation" | "multidisc" | "hack",
  regions: string[],
  languages: string[],
  translation_languages: string[],
  fan_translations: string[],
  modifications: string[],
  rom_flags: string[],
  revision: string?,
  disc_number: number?,
  included_work_ids: string[],
  parent_work_id: string?,
  mame_romset: string?,
  mame_cloneof: string?
}
```

Unresolved entries have null canonical/catalogue/title/release identity and **no `genres` or `mechanics` fields**. Metadata-only entries retain title/year evidence but are not recommendation eligible and likewise have no invented genres.

## `data/steam-library.json`: exact private schema

Top level:

```text
{
  schema_version: string,
  private: true,
  distribution: string,
  normalization: {
    merge_key: "app_id",
    hours_precedence: string,
    playtime_unit: string,
    preference_tag_rule: string,
    ranking_rule: string
  },
  source_evidence: {
    hours_rows: number,
    rich_tag_rows: number,
    hours_sha256: string,
    rich_tags_sha256: string,
    rich_tag_column_count: number,
    preference_start_column_zero_based: number
  },
  summary: {
    apps: number,
    with_reported_playtime: number,
    without_reported_playtime: number,
    with_rich_tag_evidence: number,
    without_rich_tag_evidence: number
  },
  apps: SteamApp[]
}
```

Each `SteamApp` has exactly:

```text
{
  app_id: number,
  name: string,
  playtime_minutes: number?,       // whole minutes, null means unreported
  playtime_status: "reported" | "not_reported",
  preference_tags: string[],        // sorted, unique, raw x-tag evidence
  tag_evidence_status: "available" | "not_in_rich_export"
}
```

The merge key is app ID. The newer hours export wins even when its hours cell is empty. Rich columns are sliced **by index**, starting at the first `1980s` column; earlier duplicate `co-op`, `early access` and `online co-op` capability columns are not tags. Apps are sorted by numeric app ID, never playtime. No rating, taste weight, ranking or retro tier is generated.

## `data/demo.json`: exact public synthetic schema

```text
{
  schema_version: string,
  synthetic: true,
  anonymised: true,
  notice: string,
  profile: {id: "synthetic:player", display_name: "Demo Player"},
  taste_anchor_evidence: [{
    anchor_id: string,                  // starts with synthetic:
    label: string,                      // fictional title
    synthetic_playtime_minutes: number,
    preference_tags: string[]
  }],
  example_candidate_work_ids: string[]  // public Work IDs
}
```

These are not Steam apps and do not use numeric Steam app IDs. The demo contains no imported or anonymised-real play history; it is invented from scratch.

## Rust integration recipe

Use `serde`/`serde_json`. A minimal read model can omit fields it does not need because Serde ignores unknown fields by default:

```rust
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

#[derive(Deserialize)]
pub struct Catalogue {
    pub schema_version: String,
    pub works: Vec<Work>,
    pub discovery_pool: Vec<Discovery>,
}

#[derive(Deserialize)]
pub struct Work {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub aliases: Vec<Alias>,
    pub releases: Vec<Release>,
    pub genres: Vec<String>,
    pub mechanics: Vec<String>,
    pub description: String,
    pub session_fit: SessionFit,
    pub included_work_ids: Vec<String>,
    pub recommendation_eligible: bool,
    pub artwork: Artwork,
}

#[derive(Deserialize)]
pub struct Alias {
    pub name: String,
    pub kind: String,
    #[serde(default)] pub platforms: Vec<String>,
    #[serde(default)] pub regions: Vec<String>,
}

#[derive(Deserialize)]
pub struct Release {
    pub platform: String,
    pub year: u16,
    pub title: String,
    pub source_ids: Vec<String>,
    pub confidence: String,
}

#[derive(Deserialize)]
pub struct SessionFit {
    pub session: String,
    pub interruption_tolerance: String,
    pub handheld_fit: String,
    pub note: String,
}

#[derive(Deserialize)]
pub struct Artwork {
    pub kind: String,
    pub uri: Option<String>,
}

#[derive(Deserialize)]
pub struct Discovery {
    pub work_id: String,
    pub reason: String,
    pub language_note: Option<String>,
}

let catalogue: Catalogue = serde_json::from_str(include_str!(
    "../data/retro-catalogue.json"
))?;
assert_eq!(catalogue.schema_version, "1.0");
let works: HashMap<&str, &Work> = catalogue
    .works.iter().map(|work| (work.id.as_str(), work)).collect();
```

For a private handheld build, read `private/device-resolution.json` from a user-data path at runtime rather than `include_str!` in a public binary. Then:

1. Build candidates only where `status == "resolved_catalogue"`, the entry and joined work both have `recommendation_eligible == true`, and `catalogue_work_id` exists.
2. Deduplicate recommendations by `canonical_work_id`, not by file, version, compilation or disc. Keep all matching variants as launch/display alternatives.
3. Preserve translation/hack flags and group `disc_number` values by canonical work. Never launch only disc two as a new recommendation.
4. Show `resolved_metadata_only` and `unresolved` entries in a review/unknown lane without genres, mechanics or invented recommendations.
5. Join generic discovery entries through `works[work_id]`; do not re-run fuzzy matching in Rust or filter public data using a device scan.
6. Use `present_work_ids` as local opaque exclusion tokens on every request. Component IDs may intentionally lack public works.
7. Treat Steam rows as evidence only: null playtime is not zero, tags are not ratings, and no retro tier should be inferred automatically.
8. Exclude every S–F ranked canonical work from Picks without removing it from the library or board; unrank/undo restores normal eligibility.
9. Read the local image index by work ID. Use the title if artwork is unavailable.

A `OnceLock<Catalogue>` is sufficient for a native runtime; the same JSON can be deserialized directly in WASM. No build script, HTTP client or Python invocation belongs in the runtime engine.
