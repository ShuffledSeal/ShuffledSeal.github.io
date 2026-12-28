#!/usr/bin/env python3
"""Real Rust/WASM release tests for the simple Retro Next Run journey.

Local production build:
    RETRO_TEST_BROWSER=chromium python3 web/testing/real_smoke.py
    RETRO_TEST_BROWSER=firefox python3 web/testing/real_smoke.py

Actual local inputs (never copied or printed):
    RETRO_TEST_DEVICE_CSV=/private/retro-library.csv \
    RETRO_TEST_DEVICE_JSON=/private/device-library.json \
    RETRO_TEST_BROWSER=chromium python3 web/testing/real_smoke.py

Set RETRO_TEST_BASE_URL to run the same real upload flow against the live Pages
site. Playwright uses a temporary browser profile; imports remain local to it.
"""
from __future__ import annotations

import csv
import hashlib
import io
import json
import os
import re
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[2]
DIST = Path(os.environ.get("RETRO_TEST_DIST", ROOT / "dist"))
BROWSER_NAME = os.environ.get("RETRO_TEST_BROWSER", "chromium")
BASE_URL = os.environ.get("RETRO_TEST_BASE_URL", "").rstrip("/")
CSV_PATH = Path(os.environ["RETRO_TEST_DEVICE_CSV"]) if os.environ.get("RETRO_TEST_DEVICE_CSV") else None
JSON_PATH = Path(os.environ["RETRO_TEST_DEVICE_JSON"]) if os.environ.get("RETRO_TEST_DEVICE_JSON") else None
ACTUAL = CSV_PATH is not None
BASELINE_CATALOGUE = Path(os.environ["RETRO_TEST_BASELINE_CATALOGUE"]) if os.environ.get("RETRO_TEST_BASELINE_CATALOGUE") else None


class QuietHandler(SimpleHTTPRequestHandler):
    def log_message(self, *_args):
        pass


def ready(page):
    page.wait_for_selector("html[data-engine='ready']", timeout=120_000)
    expect(page.locator("#main")).to_be_visible()


def assert_csp(page):
    policy = page.locator("meta[http-equiv='Content-Security-Policy']").get_attribute("content")
    assert policy
    for directive in ["default-src 'self'", "connect-src 'self'", "img-src 'self' blob:", "font-src 'self'", "style-src 'self'", "script-src 'self' 'wasm-unsafe-eval'", "object-src 'none'", "base-uri 'none'", "frame-src 'none'", "worker-src 'none'", "media-src 'none'", "form-action 'self'"]:
        assert directive in policy, directive
    expect(page.locator("meta[name='referrer']")).to_have_attribute("content", "no-referrer")
    assert page.locator("script:not([src])").count() == 0
    assert page.locator("iframe, object, embed, video, audio").count() == 0


def assert_external_links(page):
    links = page.eval_on_selector_all("a[target='_blank']", "nodes => nodes.map(node => ({href: node.href, rel: node.rel, referrer: node.referrerPolicy}))")
    assert any(urlparse(link["href"]).netloc != urlparse(page.url).netloc for link in links), "Expected at least one user-initiated external reference"
    for link in links:
        assert link["href"].startswith("https://") or urlparse(link["href"]).hostname == urlparse(page.url).hostname
        assert {"noopener", "noreferrer"} <= set(link["rel"].split())
        assert link["referrer"] == "no-referrer"
    remote_images = page.eval_on_selector_all("img", "nodes => nodes.map(node => node.currentSrc || node.src).filter(src => /^https?:/.test(src) && new URL(src).origin !== location.origin)")
    assert not remote_images


def settled(page, selector="#recommendation-content"):
    expect(page.locator(selector)).to_have_attribute("aria-busy", "false", timeout=60_000)


def no_body_overflow(page):
    dimensions = page.evaluate("({body: document.documentElement.scrollWidth, viewport: window.innerWidth})")
    assert dimensions["body"] <= dimensions["viewport"], dimensions


def catalogue():
    return json.loads((DIST / "assets/data/retro-catalogue.json").read_text())


def synthetic_inputs():
    data = catalogue()
    works = {work["id"]: work for work in data["works"]}
    psp = [work for work in data["works"] if work["kind"] == "game" and work["recommendation_eligible"] and any(r["platform"] == "psp" for r in work["releases"])]
    chosen = [works["final-fantasy-type-0"]]
    chosen.extend(work for work in psp if work["id"] != chosen[0]["id"])
    chosen = chosen[:8]
    rows = []
    titles = []
    systems = {}
    for index, work in enumerate(chosen):
        title = 'Synthetic, "Quoted" ☃' if index == 0 else work["title"]
        filename = f"Synthetic {index}.chd"
        path = f"synthetic/{index}.chd"
        entry_id = "psp-" + hashlib.sha256(f"psp\0{path}".encode()).hexdigest()[:20]
        rows.append([title, "psp", filename, path, work["id"]])
        titles.append({"id": entry_id, "title": title, "original_filename": filename, "system": "psp", "extension": ".chd", "relative_path": path, "title_source": "synthetic", "metadata": {"work_id": work["id"]}})
        systems = {"psp": {"name": "Sony PlayStation Portable", "source_root": "synthetic", "files": len(chosen), "extensions": {".chd": len(chosen)}}}
    rows.append(["Unknown synthetic, ☃", "psp", "unknown.chd", "synthetic/unknown.chd", "unknown-metadata-work"])
    titles.append({"id": "psp-unknown", "title": "Unknown synthetic, ☃", "original_filename": "unknown.chd", "system": "psp", "extension": ".chd", "relative_path": "synthetic/unknown.chd", "title_source": "synthetic", "metadata": {"work_id": "unknown-metadata-work"}})
    systems["psp"]["files"] += 1
    systems["psp"]["extensions"][".chd"] += 1
    output = io.StringIO()
    writer = csv.writer(output, lineterminator="\r\n")
    writer.writerow(["title", "platform", "filename", "relative_path", "work_id"])
    writer.writerows(rows)
    snapshot = {"schema_version": "1.0", "source": {"synthetic": True}, "id_scheme": "synthetic stable IDs", "summary": {"synthetic": True}, "systems": systems, "titles": titles}
    return output.getvalue().encode(), json.dumps(snapshot).encode(), len(chosen)


def csv_expectations(raw, works):
    """Derive private expectations at runtime; never print rows or paths."""
    rows = list(csv.DictReader(io.StringIO(raw.decode("utf-8-sig"))))
    public_ids = {row["work_id"].strip() for row in rows if row.get("work_id", "").strip() in works}
    eligible_ids = {work_id for work_id in public_ids if works[work_id]["recommendation_eligible"]}
    unknown = sum(not row.get("work_id", "").strip() for row in rows)
    paths = {row["relative_path"] for row in rows if row.get("relative_path")}
    return (len(rows), len(eligible_ids), unknown), len(public_ids), paths


def input_payload(path, synthetic, name):
    if path:
        assert path.is_file()
        return str(path)
    return {"name": name, "mimeType": "text/csv" if name.endswith(".csv") else "application/json", "buffer": synthetic}


def upload(page, payload, expected=None):
    if not page.locator("#update-library").is_visible():
        page.locator("#open-import").click()
    page.locator("#device-csv").set_input_files(payload)
    expect(page.locator("#update-library")).not_to_be_visible(timeout=120_000)
    expect(page.locator("#library-import-status")).to_contain_text("files accepted")
    expect(page.locator("#update-library-button")).to_be_enabled()
    settled(page)
    assert page.evaluate("localStorage.getItem('retro-next-run.recommendations.v1')")
    if expected:
        accepted, eligible, unknown = expected
        expect(page.locator("#library-import-status")).to_contain_text(
            f"{accepted:,} files accepted · {eligible:,} eligible games · {unknown} unknown files"
        )


def search_library(page, query="", collection="all"):
    page.locator("#library-search").fill(query)
    page.locator("#library-collection").select_option(collection)
    page.locator("#library-search").press("Enter")
    settled(page, "#library-results")


def assert_psp(page, works, actual):
    expect(page.locator("#scope-device")).to_have_attribute("aria-selected", "true")
    expect(page.locator("#session-time")).to_have_value("0")
    page.locator("#pick-platform").select_option("psp")
    settled(page)
    expect(page.locator(".recommendation-lead")).to_have_count(1)
    cards = page.locator("#recommendation-content [data-work-card]")
    assert cards.count() >= 3
    card_ids = cards.evaluate_all("nodes => nodes.map(node => node.dataset.workCard)")
    assert len(card_ids) == len(set(card_ids)) and all(card_ids)
    for index in range(cards.count()):
        card = cards.nth(index)
        assert card.get_attribute("data-availability") == "device"
        work_id = card.get_attribute("data-work-card")
        assert any(release["platform"] == "psp" for release in works[work_id]["releases"]), work_id
    if actual:
        expect(page.locator("#library-status-copy")).to_contain_text("eligible games")
    expect(cards.first.locator(".shot.ready").first).to_be_visible()


def assert_device_platform(page, works, platform):
    expect(page.locator("#scope-device")).to_have_attribute("aria-selected", "true")
    page.locator("#session-time").select_option("0")
    page.locator("#pick-platform").select_option(platform)
    settled(page)
    expect(page.locator(".recommendation-lead")).to_have_count(1)
    cards = page.locator("#recommendation-content [data-work-card]")
    assert cards.count() >= 1
    card_ids = cards.evaluate_all("nodes => nodes.map(node => node.dataset.workCard)")
    assert len(card_ids) == len(set(card_ids)) and all(card_ids)
    for work_id in card_ids:
        assert any(release["platform"] == platform for release in works[work_id]["releases"])


def validate_new_gallery(page, work_ids):
    result = page.evaluate("""async ids => {
      const gallery = await import('./gallery.js');
      await gallery.loadGuide();
      const data = await fetch('./assets/data/retro-catalogue.json').then(response => response.json());
      let ready = 0, fallback = 0, coveredWorks = 0;
      for (const work of data.works.filter(work => ids.includes(work.id))) {
        const kinds = ['play', 'cover', 'title', 'gba_play', 'gba_cover', 'gba_title'].filter(type => gallery.details(work)[type]);
        for (const kind of kinds.length ? kinds : ['play']) {
          const host = document.createElement('div');
          const art = gallery.gameArt(work, kind, true);
          host.append(art);
          host.hidden = true;
          document.body.append(host);
          await new Promise((resolve, reject) => {
            const timeout = setTimeout(() => { observer.disconnect(); reject(new Error('Artwork decode timeout')); }, 20000);
            const done = () => art.classList.contains('ready') || art.classList.contains('missing');
            const finish = () => { if (!done()) return; clearTimeout(timeout); observer.disconnect(); resolve(); };
            const observer = new MutationObserver(finish);
            observer.observe(art, {attributes: true, subtree: true, attributeFilter: ['class']});
            finish();
          });
          if (kinds.length) {
            if (!art.classList.contains('ready')) throw new Error('New packed artwork failed to decode');
            ready += 1;
          } else {
            if (!art.classList.contains('typographic-fallback')) throw new Error('Missing authored title fallback');
            fallback += 1;
          }
          host.remove();
        }
        coveredWorks += 1;
      }
      return {ready, fallback, coveredWorks, total: ids.length};
    }""", sorted(work_ids))
    assert result["total"] == result["coveredWorks"]
    return result


def restore_state(page, work_id, state):
    search_library(page, "Final Fantasy Type-0")
    card = page.locator(f"#library-results [data-work-card='{work_id}']")
    expect(card).to_have_count(1)
    card.locator("h3 a").click()
    page.locator(f"#work-dialog [data-state='{state}']").first.click()
    expect(page.locator("#work-dialog .detail-status .chip").first).to_be_visible()
    page.get_by_role("button", name="Close details").click()
    search_library(page, "Final Fantasy Type-0", state if state != "dismissed" else "dismissed")
    expect(page.locator(f"#library-results [data-work-card='{work_id}']")).to_have_count(1)
    page.locator(f"#library-results [data-work-card='{work_id}'] [data-state='active']").click()
    search_library(page, "Final Fantasy Type-0", state if state != "dismissed" else "dismissed")
    expect(page.locator("#library-results .empty-state")).to_be_visible()


def rank(page, work_id, tier="A"):
    page.locator(f"[data-work-id='{work_id}'][data-action='rank']").click()
    page.locator(f"#rank-tier-options input[value='{tier}']").check()
    page.locator("#rank-form button[type='submit']").click()
    expect(page.locator("#rank-dialog")).not_to_be_visible()


def run_suite(browser, base):
    context = browser.new_context(viewport={"width": 1280, "height": 900}, accept_downloads=True)
    errors = []
    unexpected_requests = []
    leaked_requests = []
    wasm_responses = []
    checks = []
    parsed_base = urlparse(base)
    allowed_origin = f"{parsed_base.scheme}://{parsed_base.netloc}"
    leak_terms = set()
    data = catalogue()
    works = {work["id"]: work for work in data["works"]}
    new_work_ids = set()
    if BASELINE_CATALOGUE:
        before = json.loads(BASELINE_CATALOGUE.read_text())
        new_work_ids = set(works) - {work["id"] for work in before["works"]}
        assert new_work_ids
        gallery_index = json.loads((DIST / "art/index.json").read_text())
        if any(key.startswith("gba_") for key in gallery_index.get("super-mario-world", {})):
            new_work_ids.add("super-mario-world")
    synthetic_csv, synthetic_json, synthetic_resolved = synthetic_inputs()

    def watch(page):
        page.set_default_timeout(30_000)
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.on("console", lambda message: errors.append("CSP: " + message.text) if message.type == "error" and "Content Security Policy" in message.text else None)
        page.on("response", lambda response: wasm_responses.append((response.status, response.headers.get("content-type", ""))) if response.url.endswith("retro_engine_v3_bg.wasm") else None)

        def observe(request):
            parsed = urlparse(request.url)
            origin = f"{parsed.scheme}://{parsed.netloc}" if parsed.scheme in {"http", "https"} else parsed.scheme
            if parsed.scheme in {"http", "https"} and origin != allowed_origin:
                unexpected_requests.append({"origin": origin, "type": request.resource_type})
            body = request.post_data or ""
            if any(term and (term in request.url or term in body) for term in leak_terms):
                leaked_requests.append("Imported local path/data detected in a request")

        def guard(route, request):
            parsed = urlparse(request.url)
            origin = f"{parsed.scheme}://{parsed.netloc}" if parsed.scheme in {"http", "https"} else parsed.scheme
            if parsed.scheme in {"http", "https"} and origin != allowed_origin:
                route.abort("blockedbyclient")
            else:
                route.continue_()

        page.on("request", observe)
        page.route("**/*", guard)
        page.add_init_script("""
          (() => {
            const audit = window.__retroPrivacyAudit = {fetch: [], fetchBodies: [], xhr: [], xhrBodies: [], beacon: [], websocket: [], eventsource: [], serviceWorker: []};
            const nativeFetch = window.fetch.bind(window);
            window.fetch = (input, init = {}) => {
              audit.fetch.push(String(input instanceof Request ? input.url : input));
              if (typeof init.body === 'string') audit.fetchBodies.push(init.body);
              return nativeFetch(input, init);
            };
            const open = XMLHttpRequest.prototype.open;
            const send = XMLHttpRequest.prototype.send;
            XMLHttpRequest.prototype.open = function(method, url, ...rest) { audit.xhr.push(String(url)); return open.call(this, method, url, ...rest); };
            XMLHttpRequest.prototype.send = function(body) { if (typeof body === 'string') audit.xhrBodies.push(body); return send.call(this, body); };
            if (navigator.sendBeacon) navigator.sendBeacon = (url, body) => { audit.beacon.push(String(url)); if (typeof body === 'string') audit.xhrBodies.push(body); return false; };
            if (window.WebSocket) window.WebSocket = new Proxy(window.WebSocket, {construct(target, args) { audit.websocket.push(String(args[0])); return Reflect.construct(target, args); }});
            if (window.EventSource) window.EventSource = new Proxy(window.EventSource, {construct(target, args) { audit.eventsource.push(String(args[0])); return Reflect.construct(target, args); }});
            if (navigator.serviceWorker) navigator.serviceWorker.register = (...args) => { audit.serviceWorker.push(String(args[0])); return Promise.reject(new Error('Service workers disabled by privacy test')); };
          })();
        """)

    play = context.new_page()
    watch(play)
    play.goto(base + "/index.html")
    ready(play)
    assert_csp(play)
    expect(play.locator("#evidence-chip")).to_have_text("Neutral start")
    expect(play.locator(".privacy-summary")).to_contain_text("no account or server upload")
    assert play.evaluate("Object.keys(localStorage).filter(key => key.startsWith('retro-next-run.')).length") == 0
    expect(play.locator("#scope-discover")).to_have_attribute("aria-selected", "true")
    expect(play.locator(".recommendation-lead")).to_have_count(1)
    expect(play.locator(".primary-nav a")).to_have_count(4)
    expect(play.locator("#open-import")).to_be_visible()
    expect(play.locator(".lead .shot.ready, .lead .typographic-fallback").first).to_be_visible()
    if play.locator(".lead .art-tab").count() > 1:
        play.locator(".lead .art-tab").nth(1).click()
        expect(play.locator(".lead .shot.ready")).to_be_visible()
    play.locator(".lead .expand").click()
    expect(play.locator(".zoom .shot.ready, .zoom .typographic-fallback").first).to_be_visible()
    play.keyboard.press("Escape")
    expect(play.locator(".zoom")).to_have_count(0)
    checks.append("local gameplay and second image, zoom and keyboard exit")
    expect(play.locator("#lightweight-only")).to_be_visible()
    play.locator("#lightweight-only").check()
    settled(play)
    lightweight_ids = play.locator("#recommendation-content [data-work-card]").evaluate_all("nodes => nodes.map(node => node.dataset.workCard)")
    assert lightweight_ids
    assert all(works[work_id].get("requirements", {}).get("lightweight") is True for work_id in lightweight_ids)
    expect(play.locator("#recommendation-content .requirement-yes").first).to_contain_text("untested")
    play.locator("#lightweight-only").uncheck()
    settled(play)
    checks.append("requirements-backed lightweight filter excludes unknown/demanding works and explains untested performance")
    engine_assets = play.evaluate("performance.getEntriesByType('resource').map(entry => entry.name).filter(name => name.includes('/assets/engine/'))")
    assert any(name.endswith("retro_engine_v3_bg.wasm") for name in engine_assets)
    assert not any("retro_engine_v1" in name or "retro_engine_v2" in name for name in engine_assets)
    assert not list(DIST.rglob("*.csv")), "private CSV entered public dist"
    play.evaluate("localStorage.setItem('unrelated.sentinel', 'keep'); localStorage.setItem('roguelite.tiers', 'keep')")
    checks.append("CSP-compatible real WASM, neutral first run without storage, initial Discover hand, local art, and no public CSV")

    raw_csv = CSV_PATH.read_bytes() if ACTUAL else synthetic_csv
    expected, catalogue_matches, private_paths = csv_expectations(raw_csv, works)
    leak_terms.update(private_paths)
    leak_terms.add(raw_csv.decode("utf-8-sig"))
    csv_payload = input_payload(CSV_PATH, synthetic_csv, "retro-library.csv")
    json_payload = input_payload(JSON_PATH, synthetic_json, "device-library.json")
    upload(play, json_payload)
    expect(play.locator("#scope-device")).to_have_attribute("aria-selected", "true")
    play.locator("#session-time").select_option("0")
    assert_psp(play, works, ACTUAL and JSON_PATH is not None)
    checks.append("one-action scanner JSON compatibility import, immediate On device default, and real PSP cards")

    restore_state(play, "final-fantasy-type-0", "shortlist")
    restore_state(play, "final-fantasy-type-0", "completed")
    restore_state(play, "final-fantasy-type-0", "dismissed")
    checks.append("shortlist, completed, dismissed and individual restore on real engine state")

    upload(play, csv_payload, expected)
    stored_after_csv = play.evaluate("localStorage.getItem('retro-next-run.recommendations.v1')")
    assert stored_after_csv
    assert raw_csv.decode("utf-8-sig") not in stored_after_csv
    assert play.evaluate("Object.keys(localStorage).filter(key => key.startsWith('retro-next-run.')).join(',')") == "retro-next-run.recommendations.v1"
    assert not play.evaluate("Object.keys(sessionStorage).filter(key => key.startsWith('retro-next-run.') && key !== 'retro-next-run.scope').length")
    network_audit = play.evaluate("JSON.stringify(window.__retroPrivacyAudit)")
    assert not any(term and term in network_audit for term in leak_terms), "Imported local data entered a network API"
    assert play.evaluate("(() => { const a = window.__retroPrivacyAudit; return a.xhr.length + a.beacon.length + a.websocket.length + a.eventsource.length + a.serviceWorker.length; })()") == 0
    assert_psp(play, works, ACTUAL)
    if ACTUAL:
        actual_rows = list(csv.DictReader(io.StringIO(raw_csv.decode("utf-8-sig"))))
        actual_public_ids = {row["work_id"].strip() for row in actual_rows if row.get("work_id", "").strip() in works}
        represented_platforms = {release["platform"] for work_id in actual_public_ids for release in works[work_id]["releases"]}
        for platform in sorted(represented_platforms):
            assert_device_platform(play, works, platform)
        assert_psp(play, works, ACTUAL)
        expect(play.locator("#library-status-copy")).to_contain_text(f"{catalogue_matches:,} catalogue matches")
        search_library(play, "", "device")
        expect(play.locator("#library-summary")).to_contain_text(f"{catalogue_matches:,} results")
    expect(play.locator("#library-status-title")).to_contain_text(f"{expected[0]:,} files on device")
    checks.append("direct quoted UTF-8 CSV commit with accurate accepted/resolved/unknown counts and PSP recommendations")

    play.locator("#scope-discover").click()
    settled(play)
    upload(play, csv_payload, expected)
    expect(play.locator("#scope-discover")).to_have_attribute("aria-selected", "true")
    play.locator("#open-import").click()
    play.locator("#view-device").click()
    settled(play)
    assert_psp(play, works, ACTUAL)
    checks.append("explicit Discover choice survives reimport; View on-device picks returns to PSP")

    play.locator("#open-import").click()
    before_failed = play.evaluate("localStorage.getItem('retro-next-run.recommendations.v1')")
    play.locator("#device-csv").set_input_files({"name": "broken.csv", "mimeType": "text/csv", "buffer": b"title,platform\nbroken,psp\n"})
    expect(play.locator("#library-import-status")).to_contain_text("Import failed.", timeout=120_000)
    expect(play.locator("#library-import-status")).to_contain_text("previous library is unchanged")
    assert play.evaluate("localStorage.getItem('retro-next-run.recommendations.v1')") == before_failed
    expect(play.locator(".recommendation-lead")).to_have_count(1)
    play.locator("#device-csv").set_input_files([])
    assert play.evaluate("localStorage.getItem('retro-next-run.recommendations.v1')") == before_failed
    checks.append("malformed import and empty/cancelled selection preserve valid library and visible PSP hand")

    play.reload()
    ready(play)
    expect(play.locator("#library-status-title")).to_contain_text(f"{expected[0]:,} files on device")
    play.locator("#session-time").select_option("0")
    assert_psp(play, works, ACTUAL)
    search_library(play)
    expect(play.locator("#library-results .game-card")).to_have_count(12)
    play.locator("#library-next").click()
    expect(play.locator("#library-page")).to_contain_text("Page 2")
    play.locator("#library-previous").click()
    expect(play.locator("#library-page")).to_contain_text("Page 1")
    search_library(play, "Final Fantasy Type-0")
    play.locator("[data-work-link='final-fantasy-type-0']").first.click()
    expect(play.locator("#work-dialog")).to_be_visible()
    expect(play.locator("#work-dialog-title")).to_have_text("Final Fantasy Type-0")
    assert_external_links(play)
    play.get_by_role("button", name="Close details").click()
    checks.append("reload persistence, library pagination, and corrected canonical work details")

    for work_id in ["pirate-doom-ii", "fire-emblem-vision-quest", "sma2-super-mario-world-color-restoration"]:
        search_library(play, works[work_id]["title"])
        play.locator(f"#library-results [data-work-card='{work_id}'] h3 a").click()
        expect(play.locator("#work-dialog")).to_be_visible()
        expect(play.locator("#work-dialog .requirements-panel")).to_be_visible()
        expect(play.locator("#work-dialog .requirements-panel")).to_contain_text("Base / patch target")
        expect(play.locator("#work-dialog .requirements-panel")).to_contain_text("legally obtained")
        expect(play.locator("#work-dialog .shot.ready").first).to_be_visible()
        assert_external_links(play)
        play.get_by_role("button", name="Close details").click()
    search_library(play, "Super Mario World")
    play.locator("#library-results [data-work-card='super-mario-world'] h3 a").click()
    expect(play.locator("#work-dialog .art-tab", has_text="GBA gameplay")).to_be_visible()
    play.locator("#work-dialog .art-tab", has_text="GBA gameplay").click()
    expect(play.locator("#work-dialog .shot.ready").first).to_be_visible()
    play.get_by_role("button", name="Close details").click()
    checks.append("representative Doom/GBA/SMA2 details expose requirements, real local art and protected user-initiated project links")

    tiers = context.new_page()
    watch(tiers)
    tiers.goto(base + "/tiers.html")
    ready(tiers)
    expect(tiers.locator("#tier-source")).to_have_value("device")
    expect(tiers.locator("#tier-count")).to_have_text("0 ranked")
    assert_csp(tiers)

    visible_id = play.locator(".recommendation-lead").get_attribute("data-work-card")
    visible_title = works[visible_id]["title"]
    before_rank_state = play.evaluate("JSON.stringify({states: JSON.parse(localStorage.getItem('retro-next-run.recommendations.v1')).state.work_states, owned: JSON.parse(localStorage.getItem('retro-next-run.recommendations.v1')).state.owned_elsewhere, history: JSON.parse(localStorage.getItem('retro-next-run.recommendations.v1')).state.history})")
    tiers.locator("#tier-search").fill(visible_title)
    tiers.locator("#tier-filter-form button[type='submit']").click()
    settled(tiers, "#tier-pool")
    rank(tiers, visible_id, "S")
    expect(play.locator(f"#recommendation-content [data-work-card='{visible_id}']")).to_have_count(0)
    expect(play.locator(".recommendation-lead")).to_have_count(1)
    play.locator("#another-pick").click()
    settled(play)
    expect(play.locator(f"#recommendation-content [data-work-card='{visible_id}']")).to_have_count(0)
    expect(play.locator(".recommendation-lead")).to_have_count(1)
    expect(tiers.locator("#tier-count")).to_have_text("1 ranked")
    expect(tiers.locator(f".tier-item[data-work-id='{visible_id}']")).to_have_count(1)
    search_library(play, visible_title)
    expect(play.locator(f"#library-results [data-work-card='{visible_id}']")).to_have_count(1)

    play.reload()
    ready(play)
    play.locator("#session-time").select_option("0")
    assert_psp(play, works, ACTUAL)
    expect(play.locator(f"#recommendation-content [data-work-card='{visible_id}']")).to_have_count(0)
    rank(tiers, visible_id, "F")
    expect(tiers.locator("#tier-count")).to_have_text("1 ranked")
    expect(play.locator(f"#recommendation-content [data-work-card='{visible_id}']")).to_have_count(0)
    tiers.locator(f".tier-item[data-work-id='{visible_id}'] [data-action='unrank']").click()
    expect(tiers.locator("#tier-count")).to_have_text("0 ranked")
    expect(play.locator(f"#recommendation-content [data-work-card='{visible_id}']")).to_have_count(1)
    rank(tiers, visible_id, "A")
    expect(play.locator(f"#recommendation-content [data-work-card='{visible_id}']")).to_have_count(0)
    tiers.locator("#tier-undo").click()
    expect(tiers.locator("#tier-count")).to_have_text("0 ranked")
    expect(play.locator(f"#recommendation-content [data-work-card='{visible_id}']")).to_have_count(1)
    tiers.locator("#tier-redo").click()
    expect(tiers.locator("#tier-count")).to_have_text("1 ranked")
    expect(play.locator(f"#recommendation-content [data-work-card='{visible_id}']")).to_have_count(0)
    tiers.locator("#tier-undo").click()
    expect(tiers.locator("#tier-count")).to_have_text("0 ranked")
    expect(play.locator(f"#recommendation-content [data-work-card='{visible_id}']")).to_have_count(1)
    after_rank_state = play.evaluate("JSON.stringify({states: JSON.parse(localStorage.getItem('retro-next-run.recommendations.v1')).state.work_states, owned: JSON.parse(localStorage.getItem('retro-next-run.recommendations.v1')).state.owned_elsewhere, history: JSON.parse(localStorage.getItem('retro-next-run.recommendations.v1')).state.history})")
    before_state = json.loads(before_rank_state)
    after_state = json.loads(after_rank_state)
    assert after_state["states"] == before_state["states"] and after_state["owned"] == before_state["owned"]
    assert len(after_state["history"]) >= len(before_state["history"])
    assert after_state["history"][:len(before_state["history"])] == before_state["history"]
    checks.append("visible ranked pick leaves top/contenders/contrast immediately across tabs, persists on reload/tier change, and unrank/undo restores it without state/history loss")

    tiers.locator("#tier-search").fill("Final Fantasy Type-0")
    tiers.locator("#tier-filter-form button[type='submit']").click()
    settled(tiers, "#tier-pool")
    rank(tiers, "final-fantasy-type-0")
    tiers.locator("#tier-search").fill("")
    tiers.locator("#tier-filter-form button[type='submit']").click()
    settled(tiers, "#tier-pool")
    second = tiers.locator("#tier-pool [data-action='rank']").first.get_attribute("data-work-id")
    assert second and second != "final-fantasy-type-0"
    rank(tiers, second)
    expect(tiers.locator("#tier-count")).to_have_text("2 ranked")
    tiers.locator("[data-work-id='final-fantasy-type-0'][data-direction='later']").click()
    expect(tiers.locator(".tier-item").first).to_have_attribute("data-work-id", second)
    tiers.locator("#tier-undo").click()
    expect(tiers.locator(".tier-item").first).to_have_attribute("data-work-id", "final-fantasy-type-0")
    tiers.locator("#tier-redo").click()
    with tiers.expect_download() as download_info:
        tiers.locator("[data-action='export-tiers']").click()
    board_backup = Path(download_info.value.path()).read_text()
    assert "relative_path" not in board_backup
    assert "roguelite" not in board_backup
    exported_board = json.loads(board_backup)
    assert set(exported_board) == {"schema_version", "kind", "tiers"}
    assert exported_board["kind"] == "retro-next-run.retro-tiers"
    assert not any(path in board_backup for path in private_paths), "Private path entered tier export"
    tiers.reload()
    ready(tiers)
    expect(tiers.locator("#tier-count")).to_have_text("2 ranked")
    for width in [320, 390]:
        tiers.set_viewport_size({"width": width, "height": 850})
        no_body_overflow(tiers)
    checks.append("tap-to-rank, reorder, undo/redo, path-free export, independent persistence, and mobile tiers")

    # Reproduce the live 2026-12-27 restore failure using the actual committed
    # backup, then add durable completed/tier evidence before a cold reload.
    search_library(play, "Final Fantasy Type-0")
    play.locator("#library-results [data-work-card='final-fantasy-type-0'] h3 a").click()
    play.locator("#work-dialog [data-state='completed']").click()
    play.get_by_role("button", name="Close details").click()
    old_backup = play.evaluate("JSON.parse(localStorage.getItem('retro-next-run.recommendations.v1'))")
    old_backup["state"]["taste_anchors"] = [{"id": "baseline:legacy-generic-check", "source": "baseline", "label": "Generic legacy local anchor", "playtime_minutes": None, "preference_tags": ["puzzle"], "enabled": True}]
    old_backup["device"]["catalogue_revision"] = "2026-12-27"
    play.evaluate("backup => localStorage.setItem('retro-next-run.recommendations.v1', JSON.stringify(backup))", old_backup)
    play.reload()
    ready(play)
    expect(play.locator("#library-import-status")).to_contain_text("migrated automatically from catalogue 2026-12-27 to 2026-12-28")
    expect(play.locator("#library-import-status")).to_contain_text(f"{expected[0]:,} files preserved")
    expect(play.locator("#library-import-status")).to_contain_text(f"{expected[2]} unknown")
    assert play.evaluate("JSON.parse(localStorage.getItem('retro-next-run.recommendations.v1')).state.taste_anchors.some(anchor => anchor.id === 'baseline:legacy-generic-check')")
    play.locator("#session-time").select_option("0")
    assert_psp(play, works, ACTUAL)
    search_library(play, "Final Fantasy Type-0", "completed")
    expect(play.locator("#library-results [data-work-card='final-fantasy-type-0']")).to_have_count(1)
    tiers.reload()
    ready(tiers)
    expect(tiers.locator("#tier-count")).to_have_text("2 ranked")

    play.reload()
    ready(play)
    expect(play.locator("#library-import-status")).not_to_contain_text("migrated automatically")
    play.locator("#session-time").select_option("0")
    assert_psp(play, works, ACTUAL)
    upload(play, csv_payload, expected)
    search_library(play, "Final Fantasy Type-0", "completed")
    expect(play.locator("#library-results [data-work-card='final-fantasy-type-0']")).to_have_count(1)
    tiers.reload()
    ready(tiers)
    expect(tiers.locator("#tier-count")).to_have_text("2 ranked")
    checks.append("old 2026-12-27 backup auto-migrates with completed/tiers intact, reloads cleanly, and accepts current CSV")

    # Fresh context + seed on a static same-origin asset: the next navigation is
    # the first createEngine/bootstrap call, not a post-boot repair method test.
    cold_context = browser.new_context(viewport={"width": 1280, "height": 900})
    cold = cold_context.new_page()
    watch(cold)
    cold.goto(base + "/assets/data/demo.json")
    cold.evaluate("backup => localStorage.setItem('retro-next-run.recommendations.v1', JSON.stringify(backup))", old_backup)
    cold.goto(base + "/index.html")
    ready(cold)
    expect(cold.locator("#library-import-status")).to_contain_text("migrated automatically from catalogue 2026-12-27 to 2026-12-28")
    cold.locator("#session-time").select_option("0")
    assert_psp(cold, works, ACTUAL)
    search_library(cold, "Final Fantasy Type-0", "completed")
    expect(cold.locator("#library-results [data-work-card='final-fantasy-type-0']")).to_have_count(1)
    cold_tiers = cold_context.new_page()
    watch(cold_tiers)
    cold_tiers.goto(base + "/tiers.html")
    ready(cold_tiers)
    expect(cold_tiers.locator("#tier-count")).to_have_text("2 ranked")
    cold_context.close()
    checks.append("exact first-createEngine boot migrates old 2026-12-27 storage with PSP/completed/tier state")

    recovery_context = browser.new_context(viewport={"width": 1280, "height": 900})
    recovery = recovery_context.new_page()
    watch(recovery)
    bad_backup = json.loads(json.dumps(old_backup))
    bad_backup["device"]["entries"][0]["content_verified"] = True
    preserved_raw = json.dumps(bad_backup)
    recovery.goto(base + "/assets/data/demo.json")
    recovery.evaluate("raw => localStorage.setItem('retro-next-run.recommendations.v1', raw)", preserved_raw)
    recovery.goto(base + "/index.html")
    ready(recovery)
    recovery.locator("#open-import").click()
    expect(recovery.locator("#repair-library")).to_be_visible()
    expect(recovery.locator("#library-status-title")).to_have_text("Repair saved library")
    expect(recovery.locator("#library-import-status")).to_contain_text("No storage was overwritten")
    assert recovery.evaluate("localStorage.getItem('retro-next-run.recommendations.v1')") == preserved_raw
    if recovery.locator("#update-library").is_visible():
        recovery.get_by_role("button", name="Close import").click()
    search_library(recovery, "Final Fantasy Type-0", "completed")
    expect(recovery.locator("#library-results [data-work-card='final-fantasy-type-0']")).to_have_count(1)
    recovery_tiers = recovery_context.new_page()
    watch(recovery_tiers)
    recovery_tiers.goto(base + "/tiers.html")
    ready(recovery_tiers)
    expect(recovery_tiers.locator("#tier-count")).to_have_text("2 ranked")
    recovery.locator("#open-import").click()
    recovery.locator("#repair-library").click()
    expect(recovery.locator("#library-import-status")).to_contain_text("Repair failed.")
    assert recovery.evaluate("localStorage.getItem('retro-next-run.recommendations.v1')") == preserved_raw
    upload(recovery, csv_payload, expected)
    if recovery.locator("#update-library").is_visible():
        recovery.get_by_role("button", name="Close import").click()
    search_library(recovery, "Final Fantasy Type-0", "completed")
    expect(recovery.locator("#library-results [data-work-card='final-fantasy-type-0']")).to_have_count(1)
    expect(recovery.locator("#repair-library")).not_to_be_visible()
    recovery_tiers.reload()
    ready(recovery_tiers)
    expect(recovery_tiers.locator("#tier-count")).to_have_text("2 ranked")
    recovery_context.close()
    checks.append("failed boot migration still starts with unaffected state/Repair, preserves original bytes, and current CSV completes recovery")

    for width in [320, 390]:
        play.set_viewport_size({"width": width, "height": 850})
        no_body_overflow(play)
    play.set_viewport_size({"width": 1280, "height": 900})
    assert play.evaluate("localStorage.getItem('unrelated.sentinel')") == "keep"
    assert play.evaluate("localStorage.getItem('roguelite.tiers')") == "keep"
    assert not play.evaluate("Object.keys(localStorage).some(key => key.startsWith('roguelite-next-run'))")
    checks.append("320/390 Play layouts and no roguelite storage reads/writes")

    if new_work_ids:
        art_page = context.new_page()
        watch(art_page)
        art_page.goto(base + "/index.html")
        ready(art_page)
        art_result = validate_new_gallery(art_page, new_work_ids)
        art_page.close()
        checks.append(f"all {art_result['total']} new/variant works decode every packed image or use an authored title fallback ({art_result['ready']} images; {art_result['fallback']} fallbacks)")

    play.evaluate("localStorage.setItem('retro-next-run.legacy-check', 'delete'); sessionStorage.setItem('retro-next-run.future-session-check', 'delete'); sessionStorage.setItem('unrelated.session', 'keep'); sessionStorage.setItem('roguelite.scope', 'keep')")
    tiers.evaluate("sessionStorage.setItem('retro-next-run.other-tab-check', 'delete'); sessionStorage.setItem('unrelated.other-tab', 'keep')")
    play.locator("#delete-local-data").click()
    expect(play.locator(".confirm-dialog")).to_be_visible()
    play.locator(".confirm-dialog button[value='cancel']").click()
    assert play.evaluate("localStorage.getItem('retro-next-run.recommendations.v1')")
    play.locator("#delete-local-data").click()
    with play.expect_navigation(wait_until="load"):
        play.locator(".confirm-dialog button[value='confirm']").click()
    ready(play)
    expect(play.locator("#evidence-chip")).to_have_text("Neutral start")
    expect(play.locator(".recommendation-lead")).to_have_count(1)
    assert play.evaluate("Object.keys(localStorage).filter(key => key.startsWith('retro-next-run.')).length") == 0
    assert play.evaluate("Object.keys(sessionStorage).filter(key => key.startsWith('retro-next-run.')).length") == 0
    assert play.evaluate("localStorage.getItem('unrelated.sentinel')") == "keep"
    assert play.evaluate("localStorage.getItem('roguelite.tiers')") == "keep"
    assert play.evaluate("sessionStorage.getItem('unrelated.session')") == "keep"
    assert play.evaluate("sessionStorage.getItem('roguelite.scope')") == "keep"
    tiers.wait_for_function("!Object.keys(sessionStorage).some(key => key.startsWith('retro-next-run.'))")
    assert tiers.evaluate("sessionStorage.getItem('unrelated.other-tab')") == "keep"
    tiers.reload()
    ready(tiers)
    expect(tiers.locator("#tier-count")).to_have_text("0 ranked")
    assert not context.cookies()
    checks.append("confirmed deletion clears all and only Retro local/session keys across tabs, preserves unrelated storage, leaves cookies empty, and restores a working neutral state")

    redirected = context.new_page()
    watch(redirected)
    redirected.goto(base + "/data.html")
    redirected.wait_for_url(re.compile(r"/index\.html#update-library$"))
    ready(redirected)
    expect(redirected.locator("#update-library-button")).to_be_visible()
    redirected.close()
    checks.append("legacy Data URL redirects to the one-action main-page CSV control")

    retry_context = browser.new_context()
    attempts = {"count": 0}
    def fail_first_wasm(route):
        attempts["count"] += 1
        if attempts["count"] == 1:
            route.fulfill(status=503, content_type="application/wasm", body=b"")
        else:
            route.continue_()
    retry_page = retry_context.new_page()
    watch(retry_page)
    retry_page.route("**/assets/engine/retro_engine_v3_bg.wasm", fail_first_wasm)
    retry_page.goto(base + "/index.html")
    expect(retry_page.locator("html")).to_have_attribute("data-engine", "error", timeout=120_000)
    retry_page.locator("#retry-engine").click()
    ready(retry_page)
    assert attempts["count"] >= 2
    retry_context.close()
    context.close()
    checks.append("failed real-WASM initialization retries successfully")

    assert wasm_responses and any(status == 200 and "application/wasm" in mime for status, mime in wasm_responses), wasm_responses
    assert not errors, f"Browser page errors: {errors}"
    assert not unexpected_requests, f"Unexpected cross-origin requests: {unexpected_requests}"
    assert not leaked_requests, "Imported local path/data appeared in a request"
    for check in checks:
        print(f"PASS {BROWSER_NAME}: {check}")
    print(f"PASS {BROWSER_NAME}: {len(checks)} real-WASM groups; actual local CSV/JSON={ACTUAL and JSON_PATH is not None}; no browser exceptions or cross-origin requests")


def main():
    assert DIST.is_dir(), "Run tools/build_web.sh first"
    assert (DIST / "assets/engine/retro_engine_v3_bg.wasm").stat().st_size > 0
    server = None
    base = BASE_URL
    if not base:
        server = ThreadingHTTPServer(("127.0.0.1", 0), partial(QuietHandler, directory=str(DIST)))
        threading.Thread(target=server.serve_forever, daemon=True).start()
        base = f"http://127.0.0.1:{server.server_port}"
    try:
        with sync_playwright() as playwright:
            browser = getattr(playwright, BROWSER_NAME).launch(headless=True, executable_path=os.environ.get("RETRO_TEST_EXECUTABLE"))
            try:
                run_suite(browser, base)
            finally:
                browser.close()
    finally:
        if server:
            server.shutdown()
            server.server_close()


if __name__ == "__main__":
    main()
