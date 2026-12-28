# Evaluation

## Reproducible synthetic fixture

This report is generated from **27 entirely synthetic works and three fictional profiles**. No personal Steam counts, device paths, exact library totals, community scores or user ratings are used. The `steam:*` identifiers in the fixture are invented labels for synthetic evidence, not real app records.

Run from the repository root:

```sh
source ~/.cargo/env
cargo run --example evaluation -- --check
```

Regenerate after an intentional algorithm or fixture change:

```sh
cargo run --example evaluation -- --write
```

The same command also checks/writes `tests/fixtures/native-wasm-parity.json`. The fixture is shared by native tests and the WASM adapter, which delegates to the same core.

## Metric results

All values are deterministic heuristic evaluation metrics, not probabilities. Higher is better except `relevance_loss` and `intra_list_similarity`; similarity is a diversity diagnostic and should not be optimized at the expense of relevance. Contrast distance is reported only for supplied contrasts.

| Variant | nDCG@10 | Recall@5 | Recall@10 | MRR | Pairwise | ILS | Genres@10 | Platforms@10 | Series@10 | Relevance loss | Coverage | Explanation | Contrast distance | Contrast coverage |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| full | 0.878744 | 0.650794 | 0.698413 | 1.000000 | 0.800000 | 0.060120 | 8.00 | 8.67 | 9.00 | 0.240769 | 1.000000 | 1.000000 | 1.000000 | 1.000000 |
| editorial_quality | 0.391807 | 0.206349 | 0.412698 | 0.733333 | 0.575000 | 0.049439 | 8.00 | 8.33 | 8.00 | 0.574994 | 1.000000 | 1.000000 | 1.000000 | 1.000000 |
| seeded_random | 0.264451 | 0.198413 | 0.293651 | 0.500000 | 0.475000 | 0.085579 | 5.33 | 7.67 | 6.33 | 0.700789 | 1.000000 | 1.000000 | 1.000000 | 1.000000 |
| unweighted_feature_cosine | 0.913682 | 0.595238 | 0.793651 | 1.000000 | 0.912500 | 0.105674 | 7.33 | 6.67 | 7.67 | 0.169340 | 1.000000 | 1.000000 | 0.000000 | 0.000000 |
| steam_only | 0.887406 | 0.595238 | 0.698413 | 1.000000 | 0.850000 | 0.071910 | 8.00 | 8.00 | 9.00 | 0.240769 | 1.000000 | 1.000000 | 0.500000 | 0.333333 |
| tier_only | 0.911631 | 0.650794 | 0.753968 | 1.000000 | 0.837500 | 0.060799 | 8.00 | 8.33 | 8.67 | 0.180163 | 1.000000 | 1.000000 | 0.500000 | 0.333333 |
| no_nearest | 0.885509 | 0.650794 | 0.698413 | 1.000000 | 0.825000 | 0.060120 | 8.00 | 8.67 | 9.00 | 0.240769 | 1.000000 | 1.000000 | 1.000000 | 1.000000 |
| no_mmr | 0.935538 | 0.650794 | 0.753968 | 1.000000 | 0.925000 | 0.104564 | 6.67 | 7.67 | 7.00 | 0.156353 | 1.000000 | 1.000000 | 1.000000 | 1.000000 |

## Definitions

- **contrast_coverage**: Fraction of queries with an eligible non-main contrast.
- **contrast_distance**: Mean one-minus-mechanic-cosine for supplied contrasts; zero when no contrast exists.
- **distinct_genres_at_10**: Mean count of distinct genres in each top ten.
- **distinct_platforms_at_10**: Mean count of distinct release platforms in each top ten.
- **distinct_series_at_10**: Mean count of distinct series in each top ten.
- **explanation_coverage**: Fraction of results with availability, finite score, versions, caveats and any expected nearest-anchor evidence.
- **intra_list_similarity**: Mean pairwise curated-mechanic cosine inside each top ten; lower is more diverse, not necessarily better relevance.
- **mrr**: Mean reciprocal rank of the first relevant result.
- **ndcg_at_10**: Mean graded nDCG over three synthetic profiles.
- **pairwise_relevance_accuracy**: Relevant-only pairs ordered by relevance; two unranked items count as a half-correct tie.
- **recall_at_10**: Mean fraction of profile-relevant works returned in the first ten.
- **recall_at_5**: Mean fraction of profile-relevant works returned in the first five.
- **recommendation_coverage**: Mean returned count divided by min(10, eligible candidates).
- **relevance_loss**: One minus unweighted top-ten relevance divided by ideal top-ten relevance.

## Configuration

- Fixture: `synthetic-evaluation-1.0`
- Algorithm: `retro-next-algorithm-1.0`
- Profiles: 3
- Candidate works: 27
- Seeded-random seed: `1592598566`
- Head size: 10
- Availability: synthetic `on_device`

The full report, including every ranked list and contrast, is in [`evaluation/results.json`](evaluation/results.json). Baselines intentionally reuse eligibility and explanation plumbing so comparisons do not include completed or unknown-feature works. `no_nearest` removes the nearest-anchor term; `no_mmr` leaves score ordering untouched. Editorial, random and unweighted-cosine baselines do not use MMR.
