# Recommendation algorithms

This document describes the two **separate** engines without replacing either with a JavaScript approximation:

| Engine | Version | Implementation | Browser/native entry points |
|---|---|---|---|
| Roguelite, local hybrid | `roguelite-hybrid-v2` | `src/recommender.rs`, `src/hybrid.rs`, `src/graph.rs`, `src/semantic.rs` | `recommender::recommend`, `contrast`; WASM `recommend_json` |
| General library, researched v2 | `general-v2` | `src/general.rs` | `general::recommend`, `recommend_bundle`; WASM `general_recommend_json` |

The package version and algorithm versions are different. An algorithm version changes when eligibility, signals, constants, ordering, explanation semantics, or persisted-state meaning changes. Such a change requires a `CHANGELOG.md` entry and intentional `cargo run --example evaluation -- --write` regeneration. The current state schema does not store an algorithm version and there is no automatic migration or hidden fallback engine.

Scores are ordering heuristics, not probabilities, review predictions, sponsored placements, or measures of personal satisfaction. A shortlist is only a queue in both engines.

## 1. Shared input, eligibility and state

`Game` contains a Steam ID, title, whole played minutes, curated group/description/tags, optional export ratings, and optional general metadata. Hours are `minutes / 60`. The default playtime cap is 10 hours and eligibility is strictly `hours < cap`; 10:00 exactly is excluded. The UI also allows 2 and 5 hours. Unplayed means zero minutes. The native CSV loader rounds nonnegative decimal hours to the nearest whole minute.

`Preferences` contains independent sets of shortlisted, dismissed and completed IDs. Completed and dismissed candidates are excluded from both engines. Native detail pages deliberately score with those two filters suspended so a game can be restored; no recommendation is emitted into the main list. Shortlist membership never changes score or order.

Roguelite filters additionally accept `curiosity=familiar|balanced|surprising`, `reference` and `avoid`. Missing fields from v5 URLs deserialize as Balanced/empty. These are request/URL-local and are not persisted into preferences. The native app persists preferences in `data/state.json`, an uploaded CSV in `data/steam-library.csv`, and the local tier override in `data/tiers.json`. The online app instead uses the exact localStorage keys documented in `README.md`. The engines themselves perform no storage, network, clock, random-number, or Steam API calls. There is no daily rotation in either recommendation engine. The standalone board's existing saved shuffle seed is independent and unchanged.

## 2. Roguelite local hybrid (`roguelite-hybrid-v2`)

`src/recommender.rs` retains the public mechanic/curated-relationship evidence and exposes the API. `src/hybrid.rs` implements personalization and ranking, `src/graph.rs` the bounded item graph, and `src/semantic.rs` frozen-vector lookup. The frozen old implementation is `src/legacy_v5.rs`, compiled natively only for evaluation. It is not a hidden production fallback.

### 2.1 Mechanic traits, rarity and direct evidence

The v5 broad and distinctive traits are retained. New conservative phrase evidence covers `challenging`, `long_runs`, and `meta_progression`; explicit phrases such as `survivor-like`, `twin-stick`, `positional cards`, and `pinball` can supply distinctive traits to unknown/custom games instead of relying solely on app-ID tables. No trait is inferred from playtime, tier, dismissal, or completion.

For corpus size `N` and trait document frequency `df`:

```text
idf(f) = ln(1 + (N - df + 0.5) / (df + 0.5))
w(f) = base_v5_weight(f) * (0.75 + 0.25 * idf(f))   # production
```

The no-IDF ablation uses `w = base_v5_weight`. Cosine uses squared `w` exactly as v5 did with unadjusted weights. Empty vectors have zero similarity. Without a shared distinctive trait (base weight at least 1.5), computed similarity remains capped at 0.52 for a deckbuilder overlap and 0.24 otherwise. A curated relationship with strength `s` becomes `min(1, 0.90*s + 0.10*computed)`. Curated pairs remain symmetric and retain their original human-written explanation text.

Frozen public-text vectors add a separately ablatable view. If quantized cosine is `e = clamp(raw_cosine, -1, 1)`, let `p = max(0, e)`. Direct similarity is:

```text
m > 0:  direct = 0.90*m + 0.10*p
m = 0:  direct = 0.04*p
```

where `m` is the curated/computed mechanic similarity. Thus marketing/description overlap cannot become a strong mechanical match on its own. Unknown imported IDs have no embedding and use `p = 0`. The model, exact revision, mean-centring and quantization are specified in `RESEARCH.md`; there is no runtime model inference.

### 2.2 Bounded item graph and paths

Candidate pairs come from sparse mechanic inverted lists and the precomputed semantic top-five list. A mechanic posting longer than **48** cannot generate pairs, preventing common tags from forcing a dense browser-side O(n²) pass. Curated pairs can still score directly even if they are not selected as graph edges.

For each candidate pair, the semantic fusion above is applied. An edge requires score at least **0.20** and at least one of: curated evidence, a shared distinctive trait, or two shared traits. All eligible edges sort by score descending, then left/right app ID ascending. Greedy insertion is symmetric with maximum degree **8 per node**. There are no self loops. Ties and adjacency order are deterministic. The graph stores no user rows and no collaborative signal.

A direct candidate/anchor similarity is still available even if degree limits omit its graph edge. For Balanced and Surprising only, the graph additionally finds the best two-edge path through a third, distinct game:

```text
Balanced:   path = min(0.32, 0.45 * edge(anchor, bridge) * edge(bridge, candidate))
Surprising: path = min(0.42, 0.60 * edge(anchor, bridge) * edge(bridge, candidate))
```

Paths below **0.08** are discarded; Familiar disables them. Only one best path is used, never recursive propagation. This bounds both compute and the ability of one hub to connect to everything. Each selected path names its bridge in evidence when used.

### 2.3 Explicit tiers and weak robust playtime

The S/A/B/C/D/F base weights and left-to-right multiplier are unchanged:

```text
S+/S = 14; A+/A/A- = 10; B+/B/B- = 6.5; C+/C/C- = 3.5;
D+/D/D- = -2; F = -10; custom tier at position p = 10 - 2*p
order_multiplier = max(0.70, 1.08 - 0.04*game_position)
original_weight = base * order_multiplier
```

Positive tier anchor weight is `clamp(original_weight / 14, 0.01, 1.08)`. Completed/dismissed games remain eligible as **explicit tier evidence**, matching v5, although they cannot be candidates. F-tier candidates and curated app `606140` remain excluded. Shortlist membership never affects score, graph weight or order.

Robust playtime is separate and weak. If a game has public `general.median_mins`, it supplies typical hours. Otherwise typical hours are the median positive playtime for its primary mechanic when at least four observations exist, falling back to the current library's positive-playtime median and then 4 h. This is computed locally and never published. For played hours `h`:

```text
log_ratio = clamp(ln((h + 0.5) / (max(typical, 0) + 0.5)), -4, 4)
preference = 1 / (1 + exp(-log_ratio / 2))
confidence = min(h / (h + 2), 0.95)
play_weight = preference * confidence
```

Zero hours produce no play anchor. Dismissed games do not become play anchors; completed play history may contribute weak engagement but is not interpreted as liking. Explicit tier evidence always remains the primary channel. There is no inferred tier from playtime.

### 2.4 Leave-one-out nearest references and affinity

For candidate `c`, every anchor except `c` itself can contribute. Direct and permitted path evidence use the best value. Minimum retained similarity is **0.18 Familiar**, **0.08 Balanced**, and **0.06 Surprising**. For anchor weight `a` and similarity `s`:

```text
support = s * sqrt(a)
```

Matches sort by support, similarity, then anchor ID. The nearest reference is the first, so unrelated added anchors cannot dilute it. The strongest eight matches supply the broad term:

```text
weighted = sum(s_i^2 * a_i^1.6) / sum(a_i^1.6)
affinity = 0.40 * weighted + 0.60 * nearest_support
```

No matches means zero affinity. This preserves v5's non-dilution goal while removing its fixed four-anchor cap and self-reference problem.

Let `C_tier = 1 - exp(-sum(min(tier_anchor_weight, 1))/3)` and `C_play = 1 - exp(-sum(play_weight)/4)`. If tiers exist, `C = C_tier + (1-C_tier)*0.35*C_play`; otherwise `C = C_play`. Long-term fit is tier affinity when there is no play channel, `0.82*tier + 0.18*play` when both exist, and play affinity in tier-free play history mode.

A valid **More like this** reference is a session-only anchor with weight 1. If it produces a match, `fit = 0.55*long_term + 0.45*session` and `C = max(C, 0.85*session_affinity)`. Otherwise no session support is invented. A **Less like this** reference subtracts `12*direct_similarity` for that request only; it does not dismiss an item, change a tier, or become a permanent negative profile.

### 2.5 Bayesian quality, curiosity and base score

Review counts use exact general positive/negative metadata when present, otherwise export positive percentage × review count. The prior is the median positive fraction for games with at least 20 reviews, fallback 0.5:

```text
quality = (positive + 200*prior) / (positive + negative + 200)
```

Missing evidence receives the prior. This is shrunk community quality, not personal quality.

For each eligible candidate:

```text
base = (1-C)*quality + C*(0.85*fit + 0.15*quality)
candidate_bonus = min(original_weight/4, 3) if ranked positive;
                  2*original_weight if ranked negative; 0 if unranked
discovery = 1.5 if unplayed else 0.5
negative_penalty = max(direct(c, negative_anchor) * abs(original_weight) * 1.4),
                   excluding the candidate itself
novelty = curiosity_novelty_weight * (1 - nearest_similarity), or 0 with no reference
curiosity_novelty_weight = 0 Familiar / 0.75 Balanced / 4.0 Surprising
raw = clamp(100*base + candidate_bonus + discovery + novelty
            - negative_penalty - less_like_this_penalty, 1, 99)
displayed_match = round(raw)
```

The selected mood remains a real trait filter. The old playtime logarithm tiebreak and fixed mood bonus are removed. Match scores are heuristics, not probabilities.

### 2.6 Library percentiles, retrieval and constrained reranking

Before diversity, eligible raw scores are sorted. For an equal-score group at zero-based ascending ranks `start..end`, `match_index = (start + 0.5*group_size)/result_count`; `P = round(1 + 98*match_index)`, clamped to 1–99. `Recommendation.percentile` is separate from the roguelite match score. P is empirical position in the current eligible/mood-filtered library, not a calibrated probability.

Default match order uses two bounded stages:

1. Start with the first **48** raw candidates. Add eligible graph/semantic neighbours of positive tier and session anchors from the raw tail, up to **72** total, then restore deterministic raw order. All non-retrieved games remain available in the tail; catalogue eligibility is not silently reduced.
2. Greedily diversify only the four-item top-pick/contender hand. The strongest raw pick stays #1. For remaining candidate `c`, `redundancy = max direct(c, selected)` and a same-family pair has redundancy at least 0.98:

```text
MMR = relevance * match_index - (1-relevance)*redundancy
relevance = 0.98 Familiar / 0.95 Balanced / 0.88 Surprising
active mood/search requests use at least 0.975 where passed into this stage
```

While selecting positions #2–#4 and alternatives exist, skip a candidate if it repeats a family, is the third use of the same primary mechanic, or has direct similarity at least **0.96** to an already selected game. Once the hand has personal evidence, candidates must also have strongest tier/play/session evidence of at least **0.18 Familiar / 0.12 Balanced / 0.08 Surprising**; the floor is 0.08 for sparse profiles. This prevents quality from turning diversity into an unrelated pick. If constraints leave no candidate, deterministic unconstrained MMR is the fallback rather than returning a short hand. Family uses public series metadata when available, otherwise a conservative title base before `:` with a trailing numeric/Roman sequel marker removed. Ties prefer raw score then lexicographically smaller ID. The remaining pool and tail return to raw order. Rating/least/name are presentation sorts, and search/play/queue filters retain their established behavior.

### 2.7 Evidence, tradeoffs and neighbourhood inspection

Explanation priority is session reference, nearest explicit tier reference, then weak play reference. It names real games and up to three shared mechanic labels. Curated text is used only for its actual pair. A two-hop result names the bridge; semantic-assisted text discloses bounded public-description support. Anchor IDs never include the candidate as its own nearest reference.

Evidence level is **high** only for a direct tier match with at least two supporting ranked references and similarity at least 0.45; **medium** for similarity at least 0.12; otherwise **low**. No-anchor quality discovery is labelled `cold`/no usable personal reference. These are evidence categories, not confidence probabilities.

Tradeoffs are emitted only from recorded features: more demanding, longer versus shorter runs, or a different primary mechanic relative to the named reference. No difficulty or certainty is invented for sparse games. The browser profile exposes at most three positive anchors with at most three actual graph neighbours each; each neighbour offers an accessible More-like-this action.

### 2.8 Purposeful bridge contrast

Contrast remains a separate, unranked, under-cap, non-completed/non-dismissed pick. Production contrast does **not** simply maximize distance. A candidate must have a direct positive-tier anchor with similarity in **0.08–0.72**, one or two shared traits with base weight at least 0.40, and a meaningful difference: different primary mechanic, different `challenging`/`quick` evidence, or at least one novel feature.

```text
novelty = min(12, sum(base_weight of features absent from all positive anchors))/12
bridge_fit = clamp(1 - abs(closest - 0.40)/0.40, 0, 1)
contrast_raw = clamp(100*(0.45*quality + 0.35*bridge_fit + 0.20*novelty), 1, 99)
```

If no real bridge exists, no contrast is emitted. The no-bridge ablation retains a maximum-distance-style choice for comparison. Contrast reasons name the tier anchor and shared bridge. A shortlist has no effect.

## 3. General library engine (`general-v2`)

General v2 uses the user's Steam export plus point-in-time Steam/SteamSpy community metadata prepared offline by `tools/build_general.py` and `tools/enrich_general.py`. Runtime scoring is offline. Tags are evidence about a game, not explicit user ratings. Median-relative playtime is an engagement proxy, not proof of liking.

### 3.1 Playable corpus and canonical metadata

Known non-game IDs `1281930`, `431960`, and `993090` are excluded. Names ending/identifying demos, public tests, playtests, test branches, or unstable branches are excluded. Utility/software genres are excluded: utilities, software, software training, game development, animation & modeling, design & illustration, video production, audio production, web publishing, photo editing, and accounting.

Tag/genre aliases are canonicalized after trim/lowercase/whitespace normalization. Deckbuilding variants become `deckbuilder`; co-op variants including online/local become `co-op`; single-player, multiplayer, open-world, story-rich, rogue-like/roguelite, and short-game variants are similarly merged. Repeated aliases use the **maximum** vote count, not a sum, preventing double counting. Display labels are derived only after scoring.

### 3.2 Vote/rank/rarity-weighted tag vectors

For `N` playable games and feature document frequency `df`:

```text
idf = ln(1 + (N - df + 0.5) / (df + 0.5))
median_tag_count = median nonempty tag count, fallback 1
length_norm = 0.75 + 0.25 * game_tag_count / max(1, median_tag_count)
probability = tag_votes / total_tag_votes
adjusted = probability / length_norm
saturation = adjusted / (0.05 + adjusted)
rank_strength = 0.85 + 0.15 / sqrt(1 + zero_based_vote_rank)
raw_tag_weight = idf * saturation * rank_strength
```

Tags sort by votes descending then name before rank strength. The tag vector is L2-normalized. Each genre starts at `idf / genre_count`, is L2-normalized, and combines as **0.85 tags + 0.15 genres**. Closely related features share facets (cards, multiplayer, RPG, first-person combat, platformers, roguelites and open world); each combined feature is divided by the square root of its facet count before a final L2 normalization. Cosine/dot results are finite and clamped to 0–1.

Metadata reliability is:

```text
vote_reliability = total_votes / (total_votes + 200)
reliability = max(vote_reliability, 0.25 if any genre exists else 0)
```

### 3.3 Playtime normalization and quality prior

Typical hours come from positive `median_mins / 60`. The global typical is the playable median, fallback **4 h**. A genre median is used only with at least **8** observations, otherwise it falls back to global. Missing per-game medians use the geometric mean (mean of natural logs, then exp) of its genre medians, or global when no genre exists.

For played hours `h > 0` and typical hours `t`:

```text
log_ratio = clamp(ln((h + 0.5) / (max(t, 0) + 0.5)), -4, 4)
preference = 1 / (1 + exp(-log_ratio / 2))
confidence = min(h / (h + 2), 0.95)
engagement = preference * confidence
```

Zero hours produce zero engagement. All eligible played games with nonempty vectors can become anchors except dismissed games; completed games remain valid history. Anchor weight is `engagement * reliability`.

Series contributions in the broad profile are scaled so their total anchor weight is at most **1.5**. Exact normalized-title duplicates have combined weight capped at 1.0. The profile is the sum of weighted anchor vectors and its confidence is:

```text
profile_confidence = 1 - exp(-total_scaled_anchor_weight / 4)
```

Positive/negative review counts use exact metadata when available, otherwise export percentage × review count. The quality prior is the median positive fraction among playable games with at least **20** reviews, fallback **0.5**. Bayesian quality is:

```text
quality = (positive + 200 * prior) / (positive + negative + 200)
```

Missing review evidence receives the prior. This is community quality, not a personal rating.

### 3.4 Non-diluting affinity and base score

Candidates must be playable, strictly below cap, and not completed/dismissed. Candidate self-contribution is subtracted from the broad profile (leave-one-out). If the residual profile norm is nonzero:

```text
profile_affinity = dot(candidate, residual_profile) / norm(residual_profile)
```

Every other anchor is considered for nearest reference. Its supported similarity is:

```text
similarity * sqrt(original_unscaled_anchor_weight)
```

The greatest supported similarity wins, with lexicographic app-ID tie-breaking. A zero-similarity reference is not reported. Adding an unrelated weak anchor cannot reduce this nearest term. Final affinity is:

```text
raw_affinity = 0.35 * profile_affinity + 0.65 * nearest_affinity
```

`neutral_affinity` is the median raw affinity among eligible candidates with reliability at least **0.5** and a nonempty vector, fallback zero. Personal affinity shrinks by candidate reliability:

```text
personal = reliability * raw_affinity + (1 - reliability) * neutral_affinity
score = (1 - profile_confidence) * quality
        + profile_confidence * (0.85 * personal + 0.15 * quality)
raw_score = clamp(100 * score, 0, 100)
```

Cold start therefore uses quality without fake references. Results sort by raw score then app ID. Normalized alphanumeric titles are deduplicated after sorting, retaining the strongest entry.

For a group of equal raw scores occupying zero-based ascending ranks `start..end`, the empirical match index is `(start + 0.5 * group_size) / result_count`. Displayed library percentile is `round(1 + 98 * match_index)`, clamped to 1–99. It is a within-result-set percentile, not a match probability.

### 3.5 MMR diversity, filtering and explanations

Only the default match view applies MMR. It considers the first **40** raw-ranked candidates, fixes the top result, and greedily selects at most **25** head items. In an unfiltered view relevance weight is **0.875**; a mood or search raises it to **0.975**. For candidate `c`:

```text
redundancy = max cosine(c, already_selected)
# Same-series similarity is raised to at least 0.95.
MMR_value = relevance_weight * match_index
            - (1 - relevance_weight) * redundancy
```

With a nonempty profile and at least 25 referenced candidates in the pool, candidates without a nearest reference are skipped while alternatives exist. Ties prefer higher raw score then lexicographically smaller ID. Remaining pool items return to raw order; the tail beyond 40 is never repeatedly penalized. Rating, least-played and name sorts bypass MMR. Filters are applied before the final sort/MMR, but percentiles remain those of the unfiltered eligible set.

Explanations name up to three shared features with the nearest played reference and its actual playtime. Where supported, up to two broad-profile features are included. If no single reference exists but the profile contributes, the explanation says so. Cold start and sparse-metadata discovery use explicit text and no fabricated anchor IDs. Profile display lists the five highest-weight anchors and four normalized leanings; serialized weights are rounded to 12 decimal places after all scoring and MMR decisions.

## 4. Native/WASM parity and determinism

Both browser functions deserialize the same models, sanitize filters, and call the same Rust engines as native code. CSV replacement and tier-backup normalization also run in that shared Rust core. There is no JavaScript recommender or scoring fallback.

Ordered sets/maps, explicit tie-breaks and no wall-clock/RNG input make rankings repeatable. Output-only profile weight rounding avoids exposing platform floating-point noise; it does not change candidate order. Synthetic exact-output parity inputs and expected native JSON are in `tests/fixtures/native-wasm-parity.json`. Browser checks compare the real WASM adapter in Chromium and Firefox. The evaluation's no-MMR/no-nearest (General) and semantic/graph/rerank/constraint/playtime/IDF/curiosity/bridge (roguelite) configurations are internal evaluation entry points; production defaults are explicit.

## 5. Limitations

- Curated roguelite traits and relationships can be incomplete or wrong. Phrase matching is deliberately heuristic; unknown games without explicit mechanic language or a bundled vector remain sparse.
- Frozen text embeddings can encode description-template, marketing, title or popularity-like associations. Mean-centring and low fusion weights reduce but do not eliminate this risk; the public neighbour audit is not independent relevance evidence.
- Steam tags, vote counts, review quality, global medians and series labels are incomplete point-in-time metadata. Newly imported unknown games have sparse cold-start recommendations until explicitly rebuilt.
- Playtime-relative engagement is not liking, completion, skill, or a rating. A heavily played game can be disliked; an unplayed game supplies no play anchor.
- Roguelite match/contrast percentages are heuristic scales. Both engines' `P1…P99` labels are empirical library percentiles. None is a calibrated probability.
- Graph paths, curiosity and constrained MMR trade relevance, calibration and diversity differently across fixtures. `EVALUATION.md` retains no-semantic/no-graph/no-rerank/no-constraint/no-playtime/no-IDF/curiosity/no-bridge comparisons rather than claiming universal improvement.
- Synthetic evaluation does not measure real-user satisfaction, actual catalogue relevance, future metadata/model drift, or all possible native/WASM inputs. Browser and deterministic-build checks are release checks, not quality proof.

## 6. Reproduce

```sh
source ~/.cargo/env
cargo test --all-targets
cargo run --example evaluation -- --check
./tools/build_web.sh
python3 tools/browser_smoke.py --browser chromium
python3 tools/browser_smoke.py --browser firefox
```

The ordinary suite uses checked-in public/synthetic vectors and needs no model download. To audit the semantic asset itself, create a maintainer-only environment with `tools/semantic-requirements.txt`, run `python3 tools/build_fixtures.py`, then run `tools/build_semantic.py` for the public catalogue and with `--allow-synthetic --catalogue data/synthetic-catalogue.json --output data/evaluation-semantic-embeddings.json --audit evaluation/synthetic-semantic-neighbours.json` for evaluation. See `RESEARCH.md` for the exact model/revision and raw-centred comparison.

See [`EVALUATION.md`](EVALUATION.md) for metric definitions, actual values, baselines and tradeoffs.
