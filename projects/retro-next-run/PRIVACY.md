# Retro Next Run privacy

## Local-only library and recommendations

Retro Next Run has no account, analytics, telemetry, advertising, tracking pixel, remote font/image/style/script, automatic external media, or upload endpoint. The normal application requests only same-origin static HTML, CSS, JavaScript, JSON, fonts, packed artwork and Rust/WebAssembly files.

A selected CSV or scanner JSON is read only after you choose it. Rust/WebAssembly validates it and computes recommendations on your device. **Raw selected file bytes and temporary import previews are not persisted.** Recommendation results are not cached as a separate feed: they are recomputed locally from public metadata, your saved local state, current filters and the local day.

The public starting configuration contains no preference anchors and is not derived from Steam history, device ownership or any personal library. Initial picks therefore use neutral cold-start behavior: public game metadata and session filters. The public discovery list is generic; device, compilation and owned-elsewhere exclusions are applied locally for each request.

## Exactly what is stored

| Storage | Key | Contents and purpose |
|---|---|---|
| `localStorage` | `retro-next-run.recommendations.v1` | One atomic JSON snapshot, created only when you save a change. It contains preference anchors; completed/shortlist/dismissed states; explicit owned-elsewhere marks; Retro Tiers and their undo/redo/history; import/migration history; and the resolved local device snapshot needed to restore and migrate your library. |
| `sessionStorage` | `retro-next-run.scope` | Only the current tab’s `discover`, `device` or `owned` choice. It contains no library rows or recommendation results. |

The device snapshot can include supplied game titles, filenames, relative paths, platforms, canonical work IDs and match/variant evidence. Filenames and relative paths remain necessary for stable catalogue migration. They stay in this browser and are not put in request URLs, public assets, the DOM’s path attributes, or the tier export. No raw selected CSV byte stream is stored.

No new cookies, IndexedDB database, service worker, Cache Storage store or remote preference service is used. The browser may ordinarily HTTP-cache the public static assets.

## Delete or export

Use **Delete local Retro data** in either app footer and confirm. It removes every `retro-next-run.*` key from shared local storage and Retro session keys in open current-version app tabs, then restores a working neutral state. It does not call `localStorage.clear()` and does not delete Roguelite or unrelated keys. Closing a tab also ends that tab’s session storage. Clearing this site’s browser storage deletes the saved Retro state as well.

The explicit **Retro Tiers → Export** download contains only canonical public work IDs and their tier order. It is user-initiated and contains no filenames, paths, imported rows, preference anchors or history. The web UI does not expose a full private-backup download.

## Network and infrastructure limits

“Local-only” describes your imported data and computation, not zero network use. Loading the site sends ordinary static-site requests to GitHub Pages. GitHub’s infrastructure can receive information such as your IP address, user agent, requested public asset and standard request metadata under its own policies. The app cannot make GitHub’s infrastructure anonymous or disable its logs.

External reference, video, artwork-source and database links open only when you click them. App-created external links use `noopener`, `noreferrer` and `no-referrer`; no external media is embedded automatically. Clicking one leaves the local-only boundary and the destination receives its own request under its own privacy policy.

Browser local storage is **unencrypted**. Other people using this browser profile, browser extensions, developer tools, and scripts running on the same origin can potentially read it. The `retro-next-run.` namespace prevents accidental key collisions, not access by another same-origin script. Export files and anything you subsequently send to another site are outside the app’s deletion control.
