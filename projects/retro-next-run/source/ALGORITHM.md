# Recommendation algorithm

Algorithm version: `retro-next-algorithm-1.0`. The implementation is in
`src/recommend.rs`; reviewed Steam-tag mappings are in `src/features.rs`.
Everything runs offline in native Rust and WASM. No runtime HTTP, community
score, emulator benchmark, or personal rating is consulted.

## 1. Evidence boundaries and canonical candidates

Candidates come only from public `Work` records with `recommendation_eligible=true`
and at least one curated mechanic. Compilations require explicit local device/owned
evidence and never enter generic Discover. Device files,
metadata-only titles, unresolved names, modified works, Steam app IDs, and
arbitrary browser strings cannot become candidates.

Device and scanner evidence joins to a canonical work. Direct CSV `work_id`
slugs use the same projection: public IDs join curated works, while valid IDs
absent from the public catalogue remain metadata-only and feature-free. Regions,
translations, revisions, discs, and collection variants are display evidence for
that one work, not separate candidates. Catalogue migration re-resolves stored
filename/stable-ID evidence without changing eligibility rules or dropping files;
it does not alter any scoring term. A public compilation is never eligible. A
compilation variant may support an already eligible ordinary canonical work;
canonical deduplication prevents multiplication.

Availability is selected with deterministic precedence:

1. `on_device`: a committed, resolved, eligible device join. This is
   filename/title evidence, **not** purchase ownership or content verification.
2. `owned_elsewhere`: only an explicit user assertion.
3. `discover`: a work from the generic public discovery pool not excluded by any
   local canonical presence token across platforms and compilation memberships.
   Loaded presence tokens are rechecked on every request. The public catalogue
   contains no presence, ownership or absence assertion.

Any work assigned a Retro Tier S–F is then excluded from top picks, contenders
and contrast before scoring. This does not change its library/device membership,
completed/shortlist/dismissed state, ownership assertion or history. Unranking or
undoing the rank restores eligibility subject to the other rules.

Catalogue support and editorial Discover selection are separate. A user-supplied
known work can be used from explicit local device/owned evidence without meeting
an editorial popularity or quality threshold. New uninstalled GBA ROM-hack
Discover entries instead require a complete or demonstrably stable meaningful
release, reliable project provenance, substantial polished content or an
exceptionally regarded focused improvement, and specific reception/review/
reputation/award evidence. Demos, abandoned/WIP projects, broken or mixed-evidence
releases and count-padding are excluded conservatively. No public field records
whether a work is installed; local exclusion remains runtime-only.

The optional `lightweight_only` request accepts only `requirements.lightweight =
Some(true)`. Unknown or demanding requirements are excluded. This is a
requirements-based expectation, never an FPS measurement, device certification
or guarantee; every such entry discloses that performance is untested and that
source-port, emulator and map choices matter.

Explicitly imported Steam games and previously saved local `baseline:*` anchors
are taste anchors only. The current public baseline has no anchors and is not
person-derived; new profiles use the neutral cold start below. `UserState` uses
the `retro-next-run.state.v1` namespace. There is no roguelite-tier reader, and
imports never populate retro tiers.

## 2. Features and Steam preference

`tag_mechanics` maps reviewed raw Steam tags to canonical retro mechanics.
Exact mappings have weight 1; deliberately broader mappings are weaker.
Unmapped tags contribute zero. Each anchor's mapped vector is L2-normalized so
having many tags does not automatically dominate. Candidate vectors contain
only known curated work mechanics.

Null playtime remains unreported, not zero. There is no under-10-hour or other
playtime eligibility cutoff. For reported minutes `m`, the default bounded
scale is:

```text
absolute = clamp(ln(1 + m) / ln(721), 0, 1)
playtime_weight = 0.35 + 0.65 * absolute
```

Unreported playtime with mapped tags has weight 0.35. If an optional per-game
population median is explicitly supplied, the scale is an equal blend of
`absolute` and `clamp(m / median, 0, 2) / 2`. The median only tempers scale; it
is not a userscore or personal rating. Disabled anchors do not contribute.

For candidate `c`:

```text
nearest = maximum cosine(c, anchor) over enabled supported anchors
broad   = cosine(c, playtime-weighted mean anchor profile)
raw     = 0.75 * nearest + 0.25 * broad
reliability = total_playtime_weight / (total_playtime_weight + 3)
S       = raw * reliability
```

If no anchor shares a mechanic, the broad supported profile is used; if no
mapped anchors exist, Steam affinity is `None`. The nearest-anchor term is
non-diluting: unrelated games do not average away one strong supported match.
Explanations name the actual nearest anchor and shared mechanics.

With supported anchors, preference is exactly:

```text
P = 0.75 * S + 0.25 * E
```

`E` is an editorial **coverage** prior, not a review: high/medium/other
confidence starts at 0.60/0.52/0.45, with +0.04 for multi-source release
coverage, +0.03 for provenance, and +0.03 for curated discovery coverage,
bounded to 0.35–0.70.

With no supported anchors, an explicit cold start is used:

```text
P = 0.50 * E + 0.30 * session_fit + 0.20 * handheld_fit
```

Session fit combines editorial shape, interruption tolerance, and the optional
minute preference. Handheld fit uses excellent/good/conditional = 1.0/0.8/0.45.
Minute labels are preferences, never completion-time estimates.

## 3. Independent retro profile and blending

Retro utilities are S=1.0, A=0.85, B=0.65, C=0.4, D=-0.35, F=-1.0.
They start empty and change only through explicit actions or a validated board
replacement.

For non-direct candidates, the nearest supported retro anchor contributes 75%
and a signed broader tier-feature profile 25%. The candidate itself is always
excluded from its retro anchor set (leave-one-out). A maximum of two anchors
from one series contribute to these profiles, limiting series dominance.
Nearest and broad terms shrink by `n/(n+3)` toward zero. Empty or unknown
profiles do not manufacture positive evidence.

Ranked candidates themselves never reach this scoring step. Their explicit
utility and left-to-right order remain on the Retro Tiers board, and their
feature vectors can inform other candidates through the retro profile above.
Unranking or undoing a rank restores ordinary non-direct recommendation scoring.

The effective tier count `n` counts distinct known-feature tiered works,
including completed works whose explicit tier evidence remains valid:

```text
alpha = min(0.85, n / (n + 4))
match_index = (1 - alpha) * P + alpha * R
```

Thus eight effective works produce alpha = 8/12 = 2/3. A shortlist is only a
queue and adds no score. Dismissal affects only that exact candidate.
Completed and dismissed works are excluded from main and contrast; completed
status does not imply loved and never deletes tier evidence.

Picks therefore contain only unranked candidates, ordered by the blended score
and deterministic MMR behavior below. The exposed `match_index` remains the
blend above, not a probability.

## 4. Eligibility, request context, and contrast

Ranked-work exclusion, platform, session-shape, interruption, handheld, minute,
and mood constraints are applied before scoring. `minutes=0` means flexible. Fifteen-minute requests
require compact/session-bounded editorial shapes and reject low interruption
tolerance; 30-minute requests reject undivided campaign/chapter shapes. Other
allowed values are 60 and 120.

Social requires known cooperative/party mechanics. Focused requires known
puzzle, tactical, strategic, management, deck, or immersive mechanics. Relaxed
requires high interruption tolerance and excludes known bullet-hell,
permadeath, and arcade-difficulty labels. Adventurous requires known
exploration, procedural, permadeath, or systemic/immersive mechanics. Unknown
features never satisfy these filters by invention.

`avoid_work_ids` are exact request-local skips, never saved dismissals. Daily
requests use the host's local `day_key` only as a deterministic tie-break;
scoring and persistent state are unchanged. Another requests honor supplied
skips without mutating history.

MMR is deterministic and limited to the unranked recommendation head. A
candidate must be within 0.35 match-index units of the best remaining fit.
The adjustment is:

```text
score - 0.06 * max_selected_mechanic_cosine
      - 0.05 * same_series
      - 0.02 * shared_platform
```

At most two unranked works per series are selected while alternatives exist;
deferred works fill only an otherwise short head. This preserves strong fits
while limiting redundancy.

An opposite pick must have known features, pass the same state/session/mood/
availability rules, have match index at least 0.10 and editorial coverage at
least 0.50, differ from the top work's series, not appear in the main head, and
have mechanic distance `1-cosine >= 0.45`. It maximizes distance, then fit. Its
explanation lists actual differing mechanics/genres. Unknown entries cannot be
used as artificial opposites.

## 5. Stable explanations and parity

Every raw recommendation contains availability evidence, actual shared
mechanics and anchors, all applicable score components and reliability,
caveats, catalogue revision, and algorithm version. The UI projection renders
concise text from these fields rather than computing a second score.

Exposed floating-point values and ordering keys are rounded to 12 decimal
places and negative zero is normalized. This avoids one-ULP native/WASM build
differences. `BTreeMap`/`BTreeSet`, explicit sort keys, canonical work IDs, and
a fixed seeded hash eliminate hash iteration and platform RNG effects.

## 6. Reproducible evaluation

```sh
source ~/.cargo/env
cargo run --example evaluation -- --check
```

The evaluation uses only synthetic works and fictional anchors. It compares the
full algorithm with editorial, seeded-random, unweighted-cosine, Steam-only,
tier-only, no-nearest, and no-MMR variants. See `EVALUATION.md` for actual
generated metrics and `evaluation/results.json` for every ranked list.
