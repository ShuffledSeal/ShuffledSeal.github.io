# Evaluation

## Reproducible synthetic fixture

The generated report uses **24 entirely synthetic games and three fictional profiles**. Names and `synthetic-*` IDs are invented; no Steam export, local override, browser storage, personal playtime, or real community record is read. Tactical and action records deliberately include deckbuilding to exercise the tier engine without relying on production app-ID membership tables.

Run from the repository root:

```sh
source ~/.cargo/env
cargo run --example evaluation -- --check
```

Regenerate after an intentional algorithm or fixture change:

```sh
cargo run --example evaluation -- --write
```

The command checks byte-stable `evaluation/results.json`, this document, and `tests/fixtures/native-wasm-parity.json`. The parity fixture contains synthetic inputs plus the exact expected native JSON.

## Results

All numbers are deterministic diagnostics on the small synthetic fixture, **not probabilities, personal satisfaction, or evidence that playtime proves liking**. Higher is better except intra-list similarity, which is a diversity diagnostic rather than a quality target. Zero contrast distance with zero contrast coverage means no contrast was supplied.

| Engine / variant | nDCG@10 | Recall@5 | Recall@10 | MRR | Pairwise Jaccard | Coverage | Explanation | Anchor evidence | Contrast distance | Contrast coverage |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| general / full | 0.821238 | 1.000000 | 1.000000 | 1.000000 | 0.174912 | 1.000000 | 1.000000 | 1.000000 | 0.000000 | 0.000000 |
| general / no_mmr | 0.913402 | 1.000000 | 1.000000 | 1.000000 | 0.199647 | 1.000000 | 1.000000 | 1.000000 | 0.000000 | 0.000000 |
| general / no_nearest | 0.804972 | 1.000000 | 1.000000 | 1.000000 | 0.260670 | 1.000000 | 1.000000 | 1.000000 | 0.000000 | 0.000000 |
| general / quality | 0.045217 | 0.000000 | 0.166667 | 0.071711 | 0.198765 | 1.000000 | 1.000000 | 1.000000 | 0.000000 | 0.000000 |
| general / seeded_random | 0.333333 | 0.333333 | 0.333333 | 0.378655 | 0.308995 | 1.000000 | 1.000000 | 1.000000 | 0.000000 | 0.000000 |
| roguelite / full | 0.451966 | 0.333333 | 1.000000 | 0.251323 | 0.680000 | 1.000000 | 1.000000 | 0.500000 | 0.933333 | 1.000000 |
| roguelite / no_tiers | 0.000000 | 0.000000 | 0.000000 | 0.067455 | 0.405556 | 1.000000 | 1.000000 | 0.000000 | 0.000000 | 0.000000 |
| roguelite / quality | 0.045217 | 0.000000 | 0.166667 | 0.071711 | 0.405556 | 1.000000 | 1.000000 | 0.500000 | 0.000000 | 0.000000 |
| roguelite / seeded_random | 0.333333 | 0.333333 | 0.333333 | 0.378655 | 0.447407 | 1.000000 | 1.000000 | 0.500000 | 0.000000 | 0.000000 |

## Definitions and scope

- **nDCG@10**: mean normalized discounted cumulative gain using the two linear graded targets in each profile.
- **Recall@5 / Recall@10**: mean fraction of the two relevant synthetic targets appearing in the first five/ten results.
- **MRR**: mean reciprocal rank of the first relevant target.
- **Pairwise Jaccard / intra_list_similarity**: mean pairwise Jaccard overlap in the top ten. The roguelite engine uses its exposed traits; general uses raw normalized metadata tag strings. This is not the engines' internal cosine and lower is not automatically better.
- **recommendation_coverage**: returned eligible results divided by independently counted eligible fixture games after the strict cap, completed and dismissed exclusions.
- **explanation_coverage**: fraction of returned results with a nonempty reason and finite native score.
- **anchor_explanation_coverage**: fraction with at least one actual anchor ID. Cold-start and quality lists may legitimately score lower.
- **contrast_distance**: mean one-minus-maximum trait Jaccard against the two positive anchors, only over supplied contrasts.
- **contrast_coverage**: fraction of profiles with a contrast. Only the full roguelite variant is assigned its production contrast; main-list baselines are not given a free contrast credit. The general engine has no contrast lane.

Quality sorts the same eligible full candidate pool by the existing rating view. Seeded random deterministically reorders that pool with FNV-1a over profile and game ID; it adds no RNG dependency. `no_tiers` supplies an empty snapshot, `no_nearest` removes only the general nearest-reference term, and `no_mmr` leaves general raw-score ordering intact. Baselines reuse eligibility and explanation plumbing so they do not smuggle completed or over-cap games into the comparison.

Every profile marks an unrelated story game completed, dismisses an unrelated puzzle game, and shortlists one target. The report checks exclusion, strict playtime caps, shortlist score-neutrality, left-order anchor priority, and repeated-run determinism. Full ranked ID lists and contrast picks are in [`evaluation/results.json`](evaluation/results.json).

## Native/WASM parity and deterministic web rebuilds

```sh
./tools/build_web.sh
python3 tools/browser_smoke.py --browser chromium
python3 tools/browser_smoke.py --browser firefox
python3 tools/check_rebuild.py
```

The browser check runs the actual wasm-bindgen adapter against the native parity fixture and compares recommendation IDs, scores, prose, profiles, CSV output and normalized tier JSON. Browser results are written separately to `evaluation/browser-results.json` because browser versions and validation timing are not part of the deterministic native report. `check_rebuild.py` hashes the complete `dist/` tree, rebuilds it, and requires byte-identical files.

## Honest tradeoffs

On this fixture, general full has nDCG@10 **0.821238** and pairwise Jaccard **0.174912**, while no-MMR has **0.913402** and **0.199647**, respectively. These values are reported whether or not MMR wins a relevance metric. The fixture is intentionally small and cannot establish real-world relevance, calibration, diversity satisfaction, or catalogue coverage. Unknown-game behavior, metadata sparsity and the production curated-ID relationships require separate review.
