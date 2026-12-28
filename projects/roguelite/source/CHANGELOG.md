# Changelog

All notable release changes are documented here. Algorithm version identifiers are defined in `ALGORITHM.md`; package and algorithm versions are intentionally separate.

## [1.1.0] - 2026-12-28

Branch-only research/innovation candidate. This entry does not claim that the release has been integrated, tagged or deployed.

### Added

- `roguelite-hybrid-v2`: leave-one-out tier and robust playtime anchors, non-diluting nearest references, Bayesian review quality, bounded mechanic IDF, empirical library percentiles, and confidence/tradeoff evidence.
- A deterministic symmetric item graph using curated mechanics, sparse co-occurrence and public semantic neighbours. Familiar/Balanced/Surprising controls alter real path/novelty/diversity behavior; More/Less-like-this supplies session-only intent.
- Four-item constrained MMR with evidence floors and family/mechanic/near-duplicate limits, plus purposeful bridge contrast instead of an arbitrary distant outlier.
- A concrete recent-research prototype: frozen Snowflake Arctic Embed XS (2024) public-description embeddings, immutable revision, corpus-mean de-biasing and per-item int8 quantization, evaluated through no-semantic and public neighbour audits. No runtime model, network inference or private training data.
- Live 2024–2026 primary-research review in `RESEARCH.md`, with venue/status, exact URLs/DOIs, transfer decisions, classical foundations and rejected generative/sequential/multimodal methods.
- Forty-eight synthetic games and thirteen profiles covering multiple mechanics/tastes, fast/slow sessions, sparse/new/cold users, noisy playtime, small/rich libraries and popularity isolation. Evaluation includes frozen v5, General-informed baseline, quality/popularity/random baselines and semantic/graph/rerank/constraint/playtime/IDF/curiosity/bridge ablations.
- Browser coverage for curiosity, session deep links/reload/clear, temporary Less-like-this and cross-origin requests; optional private-CSV import validation without logging its path or contents.

### Changed

- Web/WASM assets move atomically from v5 to v6; General v2 behavior is preserved, with its existing percentile now explicitly serialized as `percentile` as well as `score`.
- Roguelite contrast requires real shared/different evidence and can return no pick when none exists.
- Source staging includes public/synthetic semantic assets, audits and research documentation. Normal CI/builds do not download the model.

### Preserved

- Existing v1 localStorage/native preference, raw CSV and standalone tier-board keys and semantics. No history/profile database was added. Old filter data deserializes non-destructively with Balanced/empty session defaults.
- Completed/dismissed exclusion and restore, shortlist score-neutrality, explicit ranked order, F-tier signals, standalone ranking/shuffle, pixel-sky identity, local CSV sharing and no-JS native forms.
- Offline/local recommendation runtime with no analytics, tracking, remote assets, external inference or third-party recommendation API.

### Evaluation caveat

The final hybrid improves v5 on the richer fixture but does not dominate every baseline or metric. Semantic fusion, graph paths and constrained reranking have distinct tradeoffs; exact results, including quality/no-rerank wins where present, are generated in `EVALUATION.md` and `evaluation/results.json`.

## [1.0.0] - 2026-12-28

This is a locally prepared source-release snapshot, not a claim that a tag or deployment has been published.

### Added

- Complete `roguelite-tier-v1` and researched `general-v2` algorithm reference, including exact constants, ordering, explanations, state semantics and limitations.
- Reproducible evaluation using 24 synthetic games and three fictional profiles, with quality/seeded-random baselines, no-tier/no-nearest/no-MMR ablations, relevance/diversity/coverage/explanation/contrast metrics, and full ranked outputs.
- Checked native/WASM parity fixtures and real Chromium/Firefox workflow validation, including native forms, CSV sharing, completed/dismissed/shortlist state, deep links, standalone backups, seeded shuffle and 320/390 layouts.
- Clean source-release allowlist/stager, file manifest, CI workflow and deterministic complete-web-rebuild check.
- Public demo tier snapshot and a native catalogue fallback that does not embed a private Steam CSV.
- Public setup, privacy/deletion, architecture, build, deployment, license and source documentation, including notices in the static package.

### Fixed

- Unknown imported general games no longer request nonexistent cover images; the existing text fallback appears without a 404 console error.
- The online ranked-game label uses singular “game” for one ranked entry.
- Tests use explicit public fixtures rather than depending on a maintainer's local tier override or private CSV.

### Preserved

- Existing live ranking formulas and weights, left-order semantics, completed/shortlist/dismissed behavior, CSV meanings, standalone board storage/shuffle, and browser localStorage personalization.
- Existing public bundled catalogue/general-library data and current online default tier snapshot. Local `data/tiers.json` and saved CSV/state remain local overrides and are not copied into the web package.
- Existing GitHub Pages deployment ownership: this source project contains validation CI only and does not publish or modify the Pages repository.
