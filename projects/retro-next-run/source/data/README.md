# Retro data contract and Rust integration

## Distribution boundary

| File | Status | Purpose |
|---|---|---|
| `data/retro-catalogue.json` | **Public** | Generic canonical works, releases, original editorial mechanics/descriptions, taxonomy and filtered discovery references. No device entries or Steam hours. |
| `data/demo.json` | **Public** | Entirely fictional, synthetic taste-anchor evidence and example work IDs. |
| `data/device-library.json` | **Private input** | Existing filename-only scan. Never publish. |
| `data/steam-library.json` | **Private output** | Per-app playtime and rich Steam tag evidence. Never publish. |
| `private/device-resolution.json` | **Private output** | Exact filename/DAT joins, variant information and work-level exclusion tokens. Never publish. |
| `private/validation-report.json` | **Private output** | Inventory-derived counts and discovery exclusions. |
| `private/validation-standalone.json` | **Private output** | Reopened-file validation result. |

The repository `.gitignore` excludes all personal imports, private outputs, CSVs and metadata caches. A filename match is not proof of ownership, authenticity, contents or playability; every resolved entry has `content_verified: false`.

## Rebuild and validate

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

The builder defaults to the private `data/device-library.json`. `--no-device` creates generic works but marks every discovery candidate `not-evaluated-no-device-input`; do not describe those candidates as absent. There are no wall-clock timestamps in generated JSON. Identical inputs produce byte-identical, sorted, indented UTF-8 JSON.

The Rust runtime needs neither Python nor network access. Only the public JSON files should be embedded in a public binary.

## `retro-catalogue.json`: exact schema

JSON types below use `string?` for a nullable string. All object fields shown for `Work`, `Release`, `SessionFit`, `Alias`, `Provenance`, `Artwork` and `Discovery` are required except the explicitly marked optional alias scopes and discovery `language_note`.

### Top level

| Field | JSON type | Meaning |
|---|---|---|
| `schema_version` | string | Currently `"1.0"`. Reject unsupported major versions. |
| `catalogue_revision` | string | Editorial/data revision, currently `2026-12-27`. |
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
| `recommendation_eligible` | boolean | True only for ordinary curated games. Compilations are false. |
| `confidence` | string | Current curated works use `high`; not a numeric probability. |
| `provenance` | `Provenance[]` | Editorial provenance; release-specific evidence is on each release. |
| `artwork` | `Artwork` | Always `{kind: "generated-placeholder", uri: null}` in this revision. |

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
  language_note?: string,
  absence_evidence: "work-level-exclusion-passed" | "not-evaluated-no-device-input"
}
```

Only `work-level-exclusion-passed` is a verified build-time absence result for the supplied scan. This remains filename-based evidence, not ownership or content proof.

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
    pub absence_evidence: String,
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
5. Join discovery entries through `works[work_id]`; do not re-run fuzzy matching in Rust. Rebuild after a device scan changes so absence evidence remains current.
6. Use `present_work_ids` as opaque exclusion tokens. Component IDs may intentionally lack public works.
7. Treat Steam rows as evidence only: null playtime is not zero, tags are not ratings, and no retro tier should be inferred automatically.
8. For `artwork.uri == null`, render a neutral generated/system-styled placeholder keyed by work ID. Do not download or bundle Libretro thumbnail artwork.

A `OnceLock<Catalogue>` is sufficient for a native runtime; the same JSON can be deserialized directly in WASM. No build script, HTTP client or Python invocation belongs in the runtime engine.
