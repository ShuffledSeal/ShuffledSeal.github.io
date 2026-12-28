# Sources, transformations, rights and coverage

## Gallery edition, 28 December 2026

The gallery extends the 304 original entries to 1,209 titles across 21 platform classifications, including Doom engine/source ports. It contains 1,197 games and 12 playable collections; 1,186 ordinary games are independently selected for Discover. The completion expansion adds 55 Doom mods and 35 GBA works, with 24 new uninstalled GBA editorial selections. Device exclusions are evaluated locally at runtime against the generic pool. The original catalogue methodology and historic validation figures follow below.

- [Libretro Thumbnails](https://github.com/libretro-thumbnails/libretro-thumbnails) and the [LaunchBox Games Database](https://gamesdb.launchbox-app.com/) supplied game images. See [the image manifest](../art/credits.json) for each original URL. Local images are size-optimised. Cover variants can depict another region, and arcade entries can use flyers. NetHack has a title image in place of a cover.
- Platform records from the [LaunchBox database export](https://gamesdb.launchbox-app.com/Metadata.zip) supplied additional release, studio, publisher, player, community rating and external link data. The 27 December 2026 snapshot is static. Database IDs in [the gallery index](../art/index.json) resolve via `https://gamesdb.launchbox-app.com/games/dbid/{id}/`. Some games have multiple editions. Studio, artwork and ratings describe the reference edition.
- Descriptions, playing advice and session guidance are editorial. Ratings use a five-point scale. Player counts can include alternating players and linked handhelds. Video availability depends on the host.
- Artwork, screenshots, game names and logos remain with their respective owners. The catalogue text licence does not extend to those images. Fonts are covered separately in [OFL.txt](static/fonts/OFL.txt).

## Completion and Discover additions

The repeatable public pipeline is `tools/completion_curation.py` plus `tools/build_completion.py`; source/quality references are generated in [COMPLETION_SOURCES.md](COMPLETION_SOURCES.md). Artwork is fetched only by an explicit build-time flag, decoded locally, size-bounded and stored in the existing packs with per-image HTTPS credits. No ROM, mod payload, prepatched image or automatic download is included.

Super Mario World retains its SNES art and canonical ID. Super Mario Advance 2 remains the 2001 GBA release of that work, with a short GBA alias and separately labelled GBA gameplay/title/cover art from [commit-pinned Libretro thumbnails](https://github.com/libretro-thumbnails/Nintendo_-_Game_Boy_Advance/commit/a529df102e5d86724c112b0056cc9a81b60a2f58). Accepted SMA2 patches link their public RHDN project/review evidence and explicitly reference `super-mario-world` as their base work.

New uninstalled GBA editorial additions require complete/stable meaningful releases, reliable provenance and specific quality evidence (reviews, sustained reception, established reputation, awards or contest recognition). Mixed evidence, unstable/incomplete releases and count-padding are rejected. Local catalogue support for a user-supplied work is independent of this editorial gate and never publishes ownership, presence or absence. Expected-lightweight labels are requirements-based and performance remains untested.

## Original catalogue source policy

- Metadata is used **offline at build time** from a pinned Libretro database commit: [`75b018f679a938334ef4e3c4981e53ecfa6341fc`](https://github.com/libretro/libretro-database/tree/75b018f679a938334ef4e3c4981e53ecfa6341fc), retrieved 2026-12-27.
- The builder can fetch these exact files with `--fetch-metadata`; every file must match the SHA-256 below before it is accepted. Once cached, no network is used.
- No ROM, ZIP, CSO, RVZ, WAD, PK3 or disc contents were read. No content hashes were calculated. Device matches are filename/metadata joins only and never prove ownership, authenticity, completeness or playability.
- The two Steam CSVs are user-provided private inputs. They are not copied into the repository, and no redistribution right is assumed. Their normalized output remains private and is excluded by `.gitignore`.
- The device scan and private resolution are personal imports and are excluded from public distribution. `retro-catalogue.json` has no device paths, entry IDs, per-device availability flags or Steam playtime.

## Libretro / No-Intro / Redump / GameTDB inputs

Repository license: [Libretro database `LICENSE`](https://github.com/libretro/libretro-database/blob/75b018f679a938334ef4e3c4981e53ecfa6341fc/LICENSE), **Creative Commons Attribution-ShareAlike 4.0 International (CC BY-SA 4.0)**. License text: <https://creativecommons.org/licenses/by-sa/4.0/legalcode>. The generated adapted catalogue carries the same license and attribution to Libretro contributors and the relevant upstream metadata contributors.

The header revision is the version inside each DAT, not a claim about the upstream project's latest release. All URLs below are immutable raw files at the pinned commit.

### SNES

- No-Intro-style DAT, header `2026.11.14`: [Nintendo - Super Nintendo Entertainment System.dat](https://raw.githubusercontent.com/libretro/libretro-database/75b018f679a938334ef4e3c4981e53ecfa6341fc/metadat/no-intro/Nintendo%20-%20Super%20Nintendo%20Entertainment%20System.dat)
  - SHA-256 `c46a41df05343c66c0a4d40cb13570ea9806a8539318667656fcbc835ae1c568`
- Release-year table, no independent header version: [releaseyear/Nintendo - Super Nintendo Entertainment System.dat](https://raw.githubusercontent.com/libretro/libretro-database/75b018f679a938334ef4e3c4981e53ecfa6341fc/metadat/releaseyear/Nintendo%20-%20Super%20Nintendo%20Entertainment%20System.dat)
  - SHA-256 `a38acd1af1d9f2aa9ebe9efaa74d2335fdb40aefff8512c9fd1dedf8577d3998`

### Game Boy Color

- No-Intro-style DAT, header `2026.11.14`: [Nintendo - Game Boy Color.dat](https://raw.githubusercontent.com/libretro/libretro-database/75b018f679a938334ef4e3c4981e53ecfa6341fc/metadat/no-intro/Nintendo%20-%20Game%20Boy%20Color.dat)
  - SHA-256 `b035e7daa626e392f6147b3765ca748c48ce8b5f32873768a8fdd3d331073b36`
- Release-year table: [releaseyear/Nintendo - Game Boy Color.dat](https://raw.githubusercontent.com/libretro/libretro-database/75b018f679a938334ef4e3c4981e53ecfa6341fc/metadat/releaseyear/Nintendo%20-%20Game%20Boy%20Color.dat)
  - SHA-256 `a89f8dedb4d231c473a3189b27a1f0073ec03cb6917842c44772370d66f67e56`

### Game Boy Advance

- No-Intro-style DAT, header `2026.11.14`: [Nintendo - Game Boy Advance.dat](https://raw.githubusercontent.com/libretro/libretro-database/75b018f679a938334ef4e3c4981e53ecfa6341fc/metadat/no-intro/Nintendo%20-%20Game%20Boy%20Advance.dat)
  - SHA-256 `6b54ff4f66f3ffdca0dd0dd4fc2bb855e016faf2dd58a5017db20c7b30171b06`
- Release-year table: [releaseyear/Nintendo - Game Boy Advance.dat](https://raw.githubusercontent.com/libretro/libretro-database/75b018f679a938334ef4e3c4981e53ecfa6341fc/metadat/releaseyear/Nintendo%20-%20Game%20Boy%20Advance.dat)
  - SHA-256 `cf33d7020d686f002391b157c7fb15bc0bfe12865d490992fe90223d317f6733`

### PlayStation Portable

- No-Intro-style DAT, header `2021.10.24`: [no-intro/Sony - PlayStation Portable.dat](https://raw.githubusercontent.com/libretro/libretro-database/75b018f679a938334ef4e3c4981e53ecfa6341fc/metadat/no-intro/Sony%20-%20PlayStation%20Portable.dat)
  - SHA-256 `e7bde572ccef22b95651d68f309700708b76b2ce57060953c41cced5642db000`
- Redump-derived DAT, header `2026.12.5`: [metadat/Sony - PlayStation Portable.dat](https://raw.githubusercontent.com/libretro/libretro-database/75b018f679a938334ef4e3c4981e53ecfa6341fc/metadat/Sony%20-%20PlayStation%20Portable.dat)
  - SHA-256 `ee6b0cb0fd213adfd37ccb0636c3414d7894962582bf19335da6f5bcd41857f2`
- Release-year table, keyed primarily by disc serial: [releaseyear/Sony - PlayStation Portable.dat](https://raw.githubusercontent.com/libretro/libretro-database/75b018f679a938334ef4e3c4981e53ecfa6341fc/metadat/releaseyear/Sony%20-%20PlayStation%20Portable.dat)
  - SHA-256 `7f1b5694f7a8bd1c66282bfc8e7346f46bde3664476bdec3b2359ac36ab4ee02`

### GameCube

- GameTDB-derived DAT, header `2026.11.15`: [Nintendo - GameCube.dat](https://raw.githubusercontent.com/libretro/libretro-database/75b018f679a938334ef4e3c4981e53ecfa6341fc/dat/Nintendo%20-%20GameCube.dat)
  - SHA-256 `e76685d053f33b4bd09054f6aec7da37715d7586b59642587ef0201b5debd346`
- Direct release-year fields are used. No GameCube year is inferred from a different region when regional records disagree.

## MAME and FBNeo inputs

- MAME 2003-Plus XML: [MAME 2003-Plus XML.xml](https://raw.githubusercontent.com/libretro/libretro-database/75b018f679a938334ef4e3c4981e53ecfa6341fc/metadat/mame/MAME%202003-Plus%20XML.xml)
  - SHA-256 `b919cab9b231104d483a9e24216029b946200a2544c1f9fd2cb463d294c5e884`
  - Used for exact ROM-set ID, description, year, manufacturer and `cloneof` evidence. Clone relationships are retained rather than blindly collapsing different titles into a parent.
- FinalBurn Neo / FBNeo arcade DAT, header `1.0.0.03`: [FBNeo - Arcade Games.dat](https://raw.githubusercontent.com/libretro/libretro-database/75b018f679a938334ef4e3c4981e53ecfa6341fc/metadat/fbneo-split/FBNeo%20-%20Arcade%20Games.dat)
  - SHA-256 `77ffdbb8fb7c9750763c0b1dcece718c6a4110a58c0066499598d9df0a770be2`
  - Used as exact arcade-title/year corroboration and as a fallback if a ROM set is absent from MAME 2003-Plus.

Upstream project references and rights information:

- Libretro database structure and field guidance: [repository README](https://github.com/libretro/libretro-database/blob/75b018f679a938334ef4e3c4981e53ecfa6341fc/README.md).
- No-Intro DAT origin: <https://datomatic.no-intro.org/>.
- Redump project: <http://redump.org/>.
- GameTDB: <https://www.gametdb.com/>.
- MAME: <https://www.mamedev.org/>.
- FBNeo: <https://github.com/finalburnneo/FBNeo>.

Game titles, character names and trademarks remain the property of their respective owners. No such ownership or endorsement is claimed. No game prose is copied from Wikipedia, Wikidata, MobyGames or Libretro descriptions. Wikidata was not incorporated in this revision; the practical researched public metadata baseline is the pinned offline DAT/XML set above.

## PSP corrective references (2026-12-28)

These references support specific reviewed corrections; no article prose or artwork is copied into the catalogue.

- **Final Fantasy Type-0 / Reishiki:** Square Enix's [official 2011 release notice](https://www.jp.square-enix.com/company/ja/news/2011/html/7abf05d151cb8e0ee6afc31041a257e1.html) confirms the Reishiki title, PSP platform, 2011-10-27 release, RPG genre and action combat with multiple protagonists. Square Enix's [official gameplay summary](http://www.square-enix.co.jp/uh/title/uljm-06217.html) confirms missions and three-character parties. The English title, Agito XIII alias, action-RPG classification, 14-character party pool, real-time combat and world-map strategy are corroborated by [Final Fantasy Type-0, Wikipedia revision 1386510244](https://en.wikipedia.org/w/index.php?title=Final_Fantasy_Type-0&oldid=1386510244) (page last edited 2026-11-18; facts only, CC BY-SA text not reused).
- **Gurumin:** [Nihon Falcom's official game record](https://www.falcom.co.jp/games-data/gurumin_psp) gives the original PSP release as 2006-06-29 and genre as action RPG. The public release year is therefore 2006; later regional releases are not substituted for the original platform year.
- **PixelJunk Monsters Deluxe:** [Q-Games' 2009 availability notice](https://www.q-games.com/en/2009-10-01-2) confirms the 2009 PSP PSN release. [PlayStation's 2010 UMD announcement](https://blog.playstation.com/2010/04/27/new-release-pixeljunk-monsters-deluxe-umd-for-10) confirms the later UMD edition and online cooperative play. The public catalogue uses the original PSP year and does not infer a user’s edition from a filename.

These are generic public metadata references. No personal CSV, scanner inventory, private resolution or per-file audit is included in the public distribution.

## Original editorial curation

`tools/catalogue_curation.py`, revision `2026-12-28`, contains original concise descriptions, genre and mechanics judgments, series labels, explicit aliases, compilation membership and handheld/session-fit judgments. It contains no inventory paths, inventory IDs, Steam app IDs or playtime. Descriptions are not scraped text. Release years are broad original platform-release years; private resolution may separately preserve an exact regional metadata year.

The mechanics taxonomy deliberately distinguishes:

- systemic interaction and immersive simulation;
- general and nonlinear exploration;
- precision and momentum platforming;
- FPS, shmup, bullet hell, run-and-gun, twin-stick, gallery and rail shooting;
- action RPG, party RPG, turn-based RPG and monster collection;
- grid tactics, turn-based strategy, RTS, real-time tactics and tower defense;
- actual deck construction and Battle Network folder construction;
- score chasing and time attack;
- survival resource management, survival horror, psychological horror and action horror;
- co-op campaign, local co-op and online co-op without implying current service availability;
- arcade difficulty and genuine permadeath/procedural dungeons.

A game is not tagged as a deckbuilder merely because cards appear in it. Compilations are excluded from generic Discover to avoid package/component multiplication, but their stable works can be ranked and recommended from explicit local device/owned evidence; included-work IDs support local exclusion.

## Transformations

### Device resolution

1. Remove only known archive/media extensions and bracketed translation/modification tags for lookup. Preserve all original regions, languages, translation credits, modifications, ROM flags and revisions in the private variant.
2. Try exact DAT game/ROM filename identity first. If absent, try a conservative normalized **whole-title** alias on the same platform. Prefix, substring, edit-distance and similarity matches are never confirmation.
3. Use the small reviewed alias table for specific translated titles and unambiguous spelling variants. Region-scoped aliases distinguish cases such as SNES `Final Fantasy II` (Final Fantasy IV) from the actual Final Fantasy II, and SNES `Alien vs Predator` from the distinct arcade game.
4. Link years by DAT CRC, PSP serial or exact full DAT comment/name. Filter normalized matches by scanned region where possible. A curated year is used privately only after an exact public-work join and is labelled `original-curation-v1-after-exact-work-join`; otherwise missing years remain null.
5. Resolve MAME solely by exact ROM-set ID against the pinned MAME XML. Bare ROM-set IDs can receive researched labels only through those exact joins; no genre is assigned unless the work is separately curated in the public catalogue.
6. Standard Doom IWAD names use exact curated conventions at medium confidence because contents were not inspected. Other Doom mods remain unresolved rather than inheriting Doom genres.
7. Known Pokémon modified works are marked `resolved_modified_work`, excluded from recommendations and connected to a parent only for conservative work exclusion. Ambiguous filenames such as short hack/homebrew names remain unresolved.
8. Compilation members propagate into work-level exclusion. Multidisc entries retain disc numbers and share one canonical work. Fan translations remain the same canonical work but retain their translation evidence.

### Generic discovery and local exclusion

The public discovery pool contains every recommendation-eligible curated work and is generated independently of private inputs. It has no presence, ownership or absence field. For each local request, Rust applies canonical device-work exclusions across all platforms, compilation members, known modified-work parents and explicit owned-elsewhere marks. Those local tokens are never copied into the public catalogue.

The resulting examples include genuine deck construction (`Yu-Gi-Oh! Forbidden Memories`, `SNK vs. Capcom: Card Fighters Clash`), folder construction (`Rockman EXE 4.5 Real Operation`), shmups (`Ikaruga`, `Radiant Silvergun`, `DoDonPachi`), run-and-gun (`Metal Slug`, `Gunstar Heroes`), grid tactics (`Front Mission 3`, `Vandal Hearts`), JRPGs (`Suikoden II`, `Skies of Arcadia`), survival/horror (`Dino Crisis`, `Fatal Frame II`), local co-op (`Streets of Rage 2`, `Guardian Heroes`), score chasing (`NiGHTS`, `Star Fox 64`) and authentic early roguelikes (`NetHack`, `Angband`, `Ancient Domains of Mystery`). Japanese-only discovery entries carry explicit language notes.

### Steam normalization

- Merge by numeric Steam app ID. Rows in the newer hours export define the output app set; rich-tag rows are joined by that ID and may be absent.
- Newer hours win unconditionally, including an empty value. Empty becomes `playtime_minutes: null` / `not_reported`, never zero and never an older fallback.
- Decimal hours are converted to whole minutes, rounded half-up. No false precision is presented as seconds.
- Read CSV cells by numeric index. The rich export has 452 columns; preference evidence starts at zero-based index 62, the first `1980s` column. All earlier controller, family-sharing, demo and capability columns are excluded.
- Duplicate names are handled by position: later preference tags such as `co-op`, `early access` and `online co-op` can be retained while earlier same-named capability columns cannot leak in.
- Output is sorted by app ID. No personal rankings, taste weights, roguelite-app tiers or automatic retro tiers are generated.
- The legacy core importer detects the 10-column and 452-column formats by header width in either slot order. Two 10-column inputs are rejected rather than inventing missing tag evidence; the normal retro web UI does not expose Steam uploads.

### Public neutral start

`preference-baseline.json` has an empty `anchors` array and is not derived from any Steam history, device inventory or ownership record. New users receive the existing cold-start recommendation formula from public game metadata and session filters. Existing valid local state is preserved on upgrade; the person-derived historical starting groups are no longer shipped.

### Demo

`demo.json` is invented synthetic data with `synthetic:*` IDs and fictional labels. It is not anonymised real history, contains no numeric Steam IDs and does not embed the device inventory. Its candidate IDs are generic public work references only.

## Validation and coverage

Run:

```sh
python3 tools/build_catalogue.py --metadata-dir .cache/libretro-metadata \
  --steam-hours /private/path/to/newer-hours.csv \
  --steam-tags /private/path/to/rich-tags.csv
python3 tools/validate_data.py
```

Validation reopens the written JSON and checks counts, unique IDs, stable slugs, retro years, known platforms and taxonomy, alias scopes and fail-closed ambiguity, missing metadata, source entry-ID coverage, unresolved null identity, no invented genres, local compilation-member evidence, generic discovery coverage, Steam merge/schema invariants, synthetic demo safety, public/private field separation, optional CSV resolved-ID fidelity, and reviewed public Type-0/Gurumin/PixelJunk metadata regressions.

### Private validation coverage

Inventory totals, per-system joins, personal playtime totals, exact device paths and private validation reports are deliberately omitted from public documentation and test fixtures. Optional local tests derive expectations at runtime without recording them. Local validation still checks resolved/metadata-only/modified/unresolved distinctions, exact year availability, compilation and multidisc grouping, modified-work exclusion and null—not guessed—years. Metadata-only and unresolved entries never receive curated genres or mechanics.

### Public catalogue coverage

- **304 canonical works**, all with an original concise description and curated mechanics.
- **297 recommendation-eligible games** and seven non-recommendable compilation works.
- **336 platform-release records** across 20 platform IDs: 273 have exact offline metadata corroboration; 63 are explicitly curation-only.
- **101 alternate aliases** and 51 curated mechanics in use. The one known ambiguous global alias (`Alien vs Predator`) fails closed and is resolved only by platform scope.
- Discovery entries are generic public work references. Inventory-specific candidate totals and omitted-work details remain in private local reports.

### Steam evidence coverage

- Personal app, playtime and tag totals remain in private local validation output.
- No ranking or retro-tier data is emitted.

The exact runtime field contract and Rust integration instructions are in [`data/README.md`](data/README.md).
