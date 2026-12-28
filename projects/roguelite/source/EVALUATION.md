# Evaluation

## Reproducible fixtures and scope

The report uses **48 entirely synthetic games and 13 fictional profiles** (12 with graded relevance, plus cold start). No Steam export, local override, browser storage, personal playtime or private record is read. The public semantic proxy is separate and explicitly not an independent user-relevance benchmark. Secondary relevance labels deliberately cross into a different neighbouring mechanic (deckbuilding→tactics, bullet-heaven→action, etc.) so the fixture does not reward near-duplicate hands by construction.

```sh
source ~/.cargo/env
cargo run --example evaluation -- --check
```

Regenerate only after intentional algorithm/fixture changes with `--write`. The check covers this document, `evaluation/results.json` and exact native/WASM parity JSON.

## Classical baseline vs recent prototype vs final hybrid

- **v5** is the frozen old tier engine.
- **general_informed** keeps robust engagement, IDF, Bayesian quality and non-diluting references but disables semantics, graph paths and constrained reranking.
- **full** adds frozen 2024 Arctic-Embed public-text vectors, bounded graph retrieval, inference-time curiosity, constrained MMR and bridge contrast. Other rows are ablations or quality/popularity/random baselines.

Higher is better except intra-list similarity and calibration error. Synthetic metrics are diagnostics, not satisfaction or proof that playtime means liking. Cold start is excluded from ranking averages rather than assigned a fake zero.

| Engine / variant | nDCG@10 | Recall@5 | Recall@10 | MRR | Pairwise Jaccard | Catalogue coverage | Calibration error | Explanation | Anchor evidence | Contrast coverage | Bridge coverage | Top-4 mechanic diversity |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| general / full | 0.253544 | 0.402778 | 0.451389 | 0.195833 | 0.346490 | 0.854167 | 0.355803 | 1.000000 | 0.923077 | 0.000000 | 0.000000 | 0.519231 |
| general / no_mmr | 0.279728 | 0.402778 | 0.451389 | 0.240278 | 0.389052 | 0.833333 | 0.326027 | 1.000000 | 0.923077 | 0.000000 | 0.000000 | 0.269231 |
| general / no_nearest | 0.308078 | 0.361111 | 0.576389 | 0.222917 | 0.445492 | 0.875000 | 0.274006 | 1.000000 | 0.923077 | 0.000000 | 0.000000 | 0.423077 |
| general / popularity | 0.000000 | 0.000000 | 0.000000 | 0.039420 | 0.461274 | 0.437500 | 0.843281 | 1.000000 | 0.923077 | 0.000000 | 0.000000 | 0.250000 |
| general / quality | 0.012263 | 0.000000 | 0.027778 | 0.036863 | 0.296581 | 0.395833 | 0.857302 | 1.000000 | 0.923077 | 0.000000 | 0.000000 | 0.480769 |
| general / seeded_random | 0.095086 | 0.062500 | 0.208333 | 0.131591 | 0.493610 | 0.895833 | 0.700213 | 1.000000 | 0.923077 | 0.000000 | 0.000000 | 0.250000 |
| roguelite / familiar | 0.254545 | 0.152778 | 0.534722 | 0.162533 | 0.420565 | 0.791667 | 0.273974 | 1.000000 | 0.923077 | 0.923077 | 1.000000 | 0.692308 |
| roguelite / full | 0.270800 | 0.152778 | 0.618056 | 0.160850 | 0.428395 | 0.812500 | 0.294609 | 1.000000 | 0.923077 | 0.923077 | 1.000000 | 0.692308 |
| roguelite / general_informed | 0.323407 | 0.298611 | 0.576389 | 0.280484 | 0.490702 | 0.791667 | 0.299079 | 1.000000 | 0.923077 | 0.923077 | 0.000000 | 0.365385 |
| roguelite / no_bridge_contrast | 0.270800 | 0.152778 | 0.618056 | 0.160850 | 0.428395 | 0.812500 | 0.294609 | 1.000000 | 0.923077 | 0.923077 | 0.000000 | 0.692308 |
| roguelite / no_constraints | 0.357236 | 0.361111 | 0.618056 | 0.315909 | 0.504692 | 0.833333 | 0.286481 | 1.000000 | 0.923077 | 0.923077 | 1.000000 | 0.365385 |
| roguelite / no_graph | 0.287756 | 0.152778 | 0.659722 | 0.161607 | 0.423865 | 0.791667 | 0.264230 | 1.000000 | 0.923077 | 0.923077 | 1.000000 | 0.692308 |
| roguelite / no_idf | 0.268819 | 0.131944 | 0.618056 | 0.156283 | 0.432537 | 0.812500 | 0.283372 | 1.000000 | 0.923077 | 0.923077 | 1.000000 | 0.692308 |
| roguelite / no_playtime | 0.210056 | 0.152778 | 0.402778 | 0.175271 | 0.396635 | 0.791667 | 0.310467 | 1.000000 | 0.469063 | 0.923077 | 1.000000 | 0.692308 |
| roguelite / no_rerank | 0.359806 | 0.361111 | 0.618056 | 0.320076 | 0.504692 | 0.833333 | 0.286481 | 1.000000 | 0.923077 | 0.923077 | 1.000000 | 0.307692 |
| roguelite / no_semantic | 0.235822 | 0.131944 | 0.555556 | 0.142336 | 0.412705 | 0.770833 | 0.301489 | 1.000000 | 0.923077 | 0.923077 | 1.000000 | 0.692308 |
| roguelite / no_tiers | 0.139723 | 0.152778 | 0.298611 | 0.142436 | 0.357159 | 0.666667 | 0.490085 | 1.000000 | 0.923077 | 0.000000 | 0.000000 | 0.769231 |
| roguelite / popularity | 0.010700 | 0.000000 | 0.020833 | 0.042198 | 0.617554 | 0.541667 | 0.696451 | 1.000000 | 0.923077 | 0.000000 | 0.000000 | 0.288462 |
| roguelite / quality | 0.468236 | 0.513889 | 0.847222 | 0.383333 | 0.386268 | 0.458333 | 0.503485 | 1.000000 | 0.923077 | 0.000000 | 0.000000 | 0.288462 |
| roguelite / seeded_random | 0.102870 | 0.062500 | 0.229167 | 0.131591 | 0.533631 | 0.937500 | 0.591147 | 1.000000 | 0.923077 | 0.000000 | 0.000000 | 0.250000 |
| roguelite / surprising | 0.236887 | 0.152778 | 0.493056 | 0.160218 | 0.426424 | 0.812500 | 0.302214 | 1.000000 | 0.923077 | 0.923077 | 1.000000 | 0.692308 |
| roguelite_v5 / full | 0.186889 | 0.041667 | 0.472222 | 0.100255 | 0.723777 | 0.687500 | 0.379511 | 1.000000 | 0.131990 | 1.000000 | 0.000000 | 0.269231 |
| roguelite_v5 / popularity | 0.010700 | 0.000000 | 0.020833 | 0.042198 | 0.661636 | 0.541667 | 0.625129 | 1.000000 | 0.131990 | 0.000000 | 0.000000 | 0.288462 |
| roguelite_v5 / quality | 0.012263 | 0.000000 | 0.027778 | 0.038801 | 0.635344 | 0.500000 | 0.622856 | 1.000000 | 0.131990 | 0.000000 | 0.000000 | 0.250000 |
| roguelite_v5 / seeded_random | 0.102870 | 0.062500 | 0.229167 | 0.131591 | 0.647354 | 0.937500 | 0.507670 | 1.000000 | 0.131990 | 0.000000 | 0.000000 | 0.250000 |

## Exact comparisons and honest tradeoffs

- v5 → final: nDCG **0.186889 → 0.270800**, recall@5 **0.041667 → 0.152778**, pairwise Jaccard **0.723777 → 0.428395**, calibration error **0.379511 → 0.294609**.
- General-informed → final: nDCG **0.323407 → 0.270800**, Jaccard **0.490702 → 0.428395**, top-four mechanic diversity **0.365385 → 0.692308**.
- Semantic ablation: final versus no-semantic nDCG **0.270800 / 0.235822**, Jaccard **0.428395 / 0.412705**. Any tie or regression is reported, not presented as a semantic win.
- Constrained reranking: final versus no-rerank nDCG **0.270800 / 0.359806**, Jaccard **0.428395 / 0.504692**, top-four mechanic diversity **0.692308 / 0.307692**.

`recommendation_coverage`, MRR, contrast distance and complete ranked outputs remain in `evaluation/results.json`. Aggregate catalogue coverage is unique top-ten IDs across profiles divided by all 48 synthetic works; it is not the per-query eligible-result fraction. Calibration is mean 0.5×L1 distance between normalized anchor and top-ten trait distributions. Bridge coverage requires shared and differing anchor features; it does not measure delight.

## Recent semantic prototype audit

Public 170-game editorial-pair proxy (not independent relevance labels): raw Arctic recall@5 **0.164286**, MRR@5 **0.076310**; mean-centred/quantized recall@5 **0.171429**, MRR@5 **0.084286**. Mean absolute per-dimension quantization error: mean **0.000326029**, worst item **0.000502092**. Raw and centred nearest lists are in `evaluation/semantic-neighbours-raw.json` and `evaluation/semantic-neighbours.json`; synthetic nearest lists are also checked in.

## Controls, state and parity checks

The suite checks exclusions/caps, shortlist score-neutrality, left-order tier priority, honest cold start, visible curiosity effects, session-reference explanations and temporary less-like-this behavior. Repeated runs require identical IDs, scores and prose. Real-browser instructions and limitations are in `README.md`; `tools/browser_smoke.py` executes production WASM, workflows, mobile layouts, CSV/tier persistence and cross-origin-request checks.

No result establishes real-user satisfaction, calibration of match probabilities, production relevance, or metadata stability. A modern method is retained only for controllable/explainable behavior and the measured multi-objective tradeoff, not for novelty alone.

### Additional tradeoffs and rejected dominance claims

- Quality-only nDCG is **0.468236** versus final **0.270800**, but aggregate catalogue coverage is **0.458333** versus **0.812500** and calibration error **0.503485** versus **0.294609**. A quality baseline winning nDCG would be reported as a fixture/relevance warning, not hidden.
- No-graph nDCG/calibration are **0.287756/0.264230** versus final **0.270800/0.294609**. Graph retrieval is retained for bounded path explanations and curiosity behavior, not a claim that it improves every ranking metric.
- Full versus no-bridge contrast has bridge coverage **1.000000/0.000000**; identical main-list metrics are expected because this ablation changes only the separate contrast lane.
- Anti-fatigue constraints: full versus no-constraints nDCG **0.270800/0.357236**, Jaccard **0.428395/0.504692**, top-four mechanic diversity **0.692308/0.365385**. This isolates hard family/mechanic/near-duplicate limits from disabling retrieval/MMR entirely.
- Familiar/Balanced/Surprising nDCG values are **0.254545/0.270800/0.236887** and Jaccard values **0.420565/0.428395/0.426424**. These are explicit user-selectable operating points, not a claim that more novelty is always better.

Two-hop evidence is present in **0.051082** of final results versus **0.000000** without graph retrieval; semantic-assisted direct evidence is present in **0.713161** versus **0.000000** without semantics. These coverage diagnostics show the controls/evidence are active, not that every path is a good recommendation.
