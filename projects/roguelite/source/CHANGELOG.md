# Changelog

All notable release changes are documented here. Algorithm version identifiers are defined in `ALGORITHM.md`; package and algorithm versions are intentionally separate.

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
