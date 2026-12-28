# Recommendation algorithms

This document describes the two **separate** engines without replacing either with a JavaScript approximation:

| Engine | Version | Implementation | Browser/native entry points |
|---|---|---|---|
| Roguelite, tier-driven | `roguelite-tier-v1` | `src/recommender.rs` | `recommender::recommend`, `contrast`; WASM `recommend_json` |
| General library, researched v2 | `general-v2` | `src/general.rs` | `general::recommend`, `recommend_bundle`; WASM `general_recommend_json` |

The package version and algorithm versions are different. An algorithm version changes when eligibility, signals, constants, ordering, explanation semantics, or persisted-state meaning changes. Such a change requires a `CHANGELOG.md` entry and intentional `cargo run --example evaluation -- --write` regeneration. The current state schema does not store an algorithm version and there is no automatic migration or hidden fallback engine.

Scores are ordering heuristics, not probabilities, review predictions, sponsored placements, or measures of personal satisfaction. A shortlist is only a queue in both engines.

## 1. Shared input, eligibility and state

`Game` contains a Steam ID, title, whole played minutes, curated group/description/tags, optional export ratings, and optional general metadata. Hours are `minutes / 60`. The default playtime cap is 10 hours and eligibility is strictly `hours < cap`; 10:00 exactly is excluded. The UI also allows 2 and 5 hours. Unplayed means zero minutes. The native CSV loader rounds nonnegative decimal hours to the nearest whole minute.

`Preferences` contains independent sets of shortlisted, dismissed and completed IDs. Completed and dismissed candidates are excluded from both engines. Native detail pages deliberately score with those two filters suspended so a game can be restored; no recommendation is emitted into the main list. Shortlist membership never changes score or order.

The native app persists preferences in `data/state.json`, an uploaded CSV in `data/steam-library.csv`, and the local tier override in `data/tiers.json`. The online app instead uses the exact localStorage keys documented in `README.md`. The engines themselves perform no storage, network, clock, random-number, or Steam API calls. There is no daily rotation in either recommendation engine. The standalone board's existing saved shuffle seed is independent and unchanged.

## 2. Roguelite tier-driven engine (`roguelite-tier-v1`)

### 2.1 Traits and exact feature weights

`traits()` combines reviewed app-ID membership, Steam-tag checks and conservative phrase checks over the title/editorial description. Broad traits are `action`, `deckbuilder`, `tactical`, `platformer`, `shooter`, `bullet`, `builds`, `exploration`, `survival`, `coop`, `quick`, `strategy`, and `story`. Distinctive membership traits are `horde_survivor`, `twin_stick`, `first_person`, `poker_scoring`, `combo_scoring`, `dice_building`, `positional_cards`, `auto_battler`, `pinball_physics`, `immersive_runs`, and `dungeon_loot`. The exact phrase and app-ID tables remain in `src/recommender.rs`; no trait is inferred from playtime or tier alone.

| Trait | Weight | Trait | Weight |
|---|---:|---|---:|
| builds | 0.16 | action | 0.22 |
| exploration | 0.25 | story | 0.35 |
| survival | 0.40 | quick | 0.45 |
| shooter | 0.65 | strategy | 0.65 |
| bullet | 0.75 | coop | 0.75 |
| platformer | 0.85 | tactical | 0.85 |
| deckbuilder | 1.15 | horde_survivor / twin_stick / first_person | 2.15 |
| auto_battler / pinball_physics / immersive_runs / dungeon_loot | 2.10 | poker_scoring / combo_scoring / dice_building / positional_cards | 2.35 |
| any unknown fallback | 0.30 |  |  |

For candidate `c` and anchor `a`, similarity is a cosine over **squared** feature weights:

```text
numerator = sum(weight(f)^2 for f in traits(c) intersect traits(a))
denominator = max(0.001,
                  sqrt(sum(weight(f)^2 for f in traits(c))) *
                  sqrt(sum(weight(f)^2 for f in traits(a))))
similarity = numerator / denominator
```

Empty vectors return zero. Without shared distinctive weight `>= 1.5`, similarity is capped at **0.52** when both have deckbuilder, otherwise **0.24**. The result is clamped to 0–1. This prevents broad words such as “action” or “builds” from acting like a close mechanical relationship.

Reviewed editorial pairs supply a strength `s` and explanation. They are symmetric. The final mechanical similarity is:

```text
min(1, 0.86 * s + 0.14 * computed_similarity)
```

The strengths and human-written relationship prose are the `CURATED_RELATIONSHIPS` table in source. They range from 0.74 to 0.99; for example Slay the Spire→Slay the Spire 2 is 0.99, The Binding of Isaac→Enter the Gungeon is 0.98, Balatro→Luck be a Landlord is 0.96, and Risk of Rain 2→Roboquest is 0.89. These are editorial similarities, not scraped ratings. A source release must preserve this table to preserve live ordering.

### 2.2 Tier and left-to-right signals

Known names map to base weights:

| Tier | Base | Tier | Base |
|---|---:|---|---:|
| S+ / S | 14.0 | A+ / A / A- | 10.0 |
| B+ / B / B- | 6.5 | C+ / C / C- | 3.5 |
| D+ / D / D- | -2.0 | F | -10.0 |

Other names use `10 - 2 * zero_based_tier_position`, so custom tiers still decrease from top to bottom. Within any tier, zero-based game position `i` gets:

```text
order_multiplier = max(0.70, 1.08 - 0.04 * i)
anchor_weight = base_weight * order_multiplier
```

Thus the sequence starts **1.08, 1.04, 1.00, 0.96…**, floored at **0.70**. The same multiplier applies to negative tiers. Positive weights are anchors; negative weights are negative signals. Ranked profile order is weight descending, then game name.

A ranked candidate receives its own bonus: `min(weight / 4, 3)` for positive weight, or `weight * 2` for negative weight. An unranked candidate receives zero. F-tier candidates themselves are omitted. App `606140` is also explicitly excluded, preserving the current curated exclusion. Completed/dismissed status removes a candidate but **does not erase its explicit tier evidence** in this engine.

### 2.3 Main score and non-dilution

Mood is an exact trait filter before scoring. For each candidate, anchor similarities below **0.30** are discarded. Remaining matches sort by `similarity * anchor_weight` descending, and only the first **four** contribute. For those top matches:

```text
total = sum(anchor_weight^1.6)
weighted = sum(similarity^2 * anchor_weight^1.6) / total
affinity = 0.55 * weighted + 0.45 * strongest_similarity
```

No matches means affinity zero. The strongest-nearest term is 45%, so adding many weak anchors does not simply average away a close match. This is bounded non-dilution within the top four, not a claim that the broader 55% term can never change.

Other constants are:

```text
quality = clamp((wilson_score_or_72 - 65) / 32, 0, 1)
discovery = 3.0 if unplayed, otherwise 1.5
mood_bonus = 2.0 when a mood is selected, otherwise 0
familiarity_tiebreak = min(ln(hours + 1), 2.0)
negative_penalty = max(similarity(candidate, negative_anchor) *
                       abs(negative_weight) * 1.4)

raw = clamp(76 * affinity + 15 * quality + discovery + mood_bonus
            + familiarity_tiebreak + candidate_tier_bonus - negative_penalty,
            1, 99)
displayed_score = round(raw)
```

There is no roguelite MMR pass. Order is raw score descending, optional Wilson score descending, then title ascending. Search and play/queue filters run after recommendation generation. Explicit rating, least-played and name sorts change only presentation; they do not rescore.

### 2.4 Profile, explanations and contrast

The profile sums positive anchor weights for six display groups only: action, deckbuilder, tactical, shooter, bullet and strategy. Each is divided by the largest total (or 1), converted to a bounded integer percentage, sorted, and truncated to four. The five strongest anchors are shown. Serialized profile weights are rounded to 12 decimal places after scoring; internal scoring weights are not rounded.

An explanation prefers the highest `strength * (0.75 + anchor_weight / 20)` curated direct relationship and names its actual tier anchor. Otherwise it selects up to two matches sharing the candidate's primary trait (priority deckbuilder, bullet, platformer, shooter, tactical, action, then builds), ordered by similarity times tier weight. It names the traits, tiers and games actually used. If no match exists it says more ranked games are needed rather than inventing an anchor.

Contrast is a separate single pick, not the lowest-ranked main recommendation. It excludes over-cap, completed, dismissed, app `606140`, and **every ranked game**. For eligible unranked `c`:

```text
closest = max mechanical_similarity(c, positive_anchor), or 0
quality = clamp((wilson_score_or_70 - 65) / 32, 0, 1)
novelty = min(12, sum(feature_weight(f) for candidate traits f
                      absent from every positive anchor))
contrast_raw = clamp(60 * (1 - closest) + 24 * quality + novelty
                     + (3 if unplayed else 0), 1, 99)
```

Highest contrast raw score wins. Its explanation includes the editorial description and the top two profile leanings. Completed/dismissed exclusions therefore apply to main and contrast, while a shortlist has no effect. Contrast has no separate general-v2 equivalent.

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

Ordered sets/maps, explicit tie-breaks and no wall-clock/RNG input make rankings repeatable. Output-only profile weight rounding avoids exposing platform floating-point noise; it does not change candidate order. Synthetic exact-output parity inputs and expected native JSON are in `tests/fixtures/native-wasm-parity.json`. Browser checks compare the real WASM adapter in Chromium and Firefox. The evaluation's no-MMR and no-nearest configurations are internal evaluation entry points; production defaults are unchanged.

## 5. Limitations

- Curated roguelite traits and relationships can be incomplete or wrong; phrase matching is deliberately heuristic and app-ID memberships do not generalize automatically to unknown/custom games.
- Steam tags, vote counts, review quality, global medians and series labels are incomplete point-in-time metadata. Newly imported unknown games have sparse cold-start recommendations until metadata is rebuilt.
- Playtime-relative engagement is not liking, completion, skill, or a rating. A heavily played game can be disliked; an unplayed game supplies no general anchor evidence.
- Roguelite match percentages and contrast percentages are heuristic scales. General `P1…P99` labels are empirical library percentiles. None is a calibrated probability.
- MMR trades relevance for diversity on some fixtures. `EVALUATION.md` retains the actual no-MMR comparison rather than claiming a universal improvement.
- The small synthetic evaluation does not measure real-user satisfaction, real catalogue relevance, future metadata drift, or all possible native/WASM inputs. Browser and deterministic-build checks are release checks, not quality proof.

## 6. Reproduce

```sh
source ~/.cargo/env
cargo test --all-targets
cargo run --example evaluation -- --check
./tools/build_web.sh
python3 tools/browser_smoke.py --browser chromium
python3 tools/browser_smoke.py --browser firefox
```

See [`EVALUATION.md`](EVALUATION.md) for metric definitions, actual values, baselines and tradeoffs.
