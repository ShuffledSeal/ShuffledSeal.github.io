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
UPDATED_CSV_SHA256 = "7c3cf3d8c6d6fb34bbcc5d4368d5535e115d61e83089f091eb69c7aae06890c3"


class QuietHandler(SimpleHTTPRequestHandler):
    def log_message(self, *_args):
        pass


def ready(page):
    page.wait_for_selector("html[data-engine='ready']", timeout=120_000)
    expect(page.locator("#main")).to_be_visible()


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
    chosen = chosen[:4]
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
    for index in range(cards.count()):
        card = cards.nth(index)
        assert card.get_attribute("data-availability") == "device"
        work_id = card.get_attribute("data-work-card")
        assert any(release["platform"] == "psp" for release in works[work_id]["releases"]), work_id
    if actual:
        expect(page.locator("#library-status-copy")).to_contain_text("eligible games")
    expect(cards.first.locator(".shot.ready").first).to_be_visible()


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
    wasm_responses = []
    checks = []
    allowed_host = urlparse(base).hostname
    data = catalogue()
    works = {work["id"]: work for work in data["works"]}
    synthetic_csv, synthetic_json, synthetic_resolved = synthetic_inputs()

    def watch(page):
        page.set_default_timeout(30_000)
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.on("response", lambda response: wasm_responses.append((response.status, response.headers.get("content-type", ""))) if response.url.endswith("retro_engine_v3_bg.wasm") else None)
        page.on("request", lambda request: unexpected_requests.append(request.url) if urlparse(request.url).hostname != allowed_host and not request.url.startswith("blob:") else None)

    play = context.new_page()
    watch(play)
    play.goto(base + "/index.html")
    ready(play)
    expect(play.locator("#evidence-chip")).to_have_text("Starting preferences")
    expect(play.locator("#scope-discover")).to_have_attribute("aria-selected", "true")
    expect(play.locator(".recommendation-lead")).to_have_count(1)
    expect(play.locator(".primary-nav a")).to_have_count(4)
    expect(play.locator("#open-import")).to_be_visible()
    expect(play.locator(".lead .shot-play.ready")).to_be_visible()
    play.locator(".lead .art-tab").nth(1).click()
    expect(play.locator(".lead .shot-cover.ready")).to_be_visible()
    play.locator(".lead .expand").click()
    expect(play.locator(".zoom .shot.ready")).to_be_visible()
    play.keyboard.press("Escape")
    expect(play.locator(".zoom")).to_have_count(0)
    checks.append("local gameplay and second image, zoom and keyboard exit")
    engine_assets = play.evaluate("performance.getEntriesByType('resource').map(entry => entry.name).filter(name => name.includes('/assets/engine/'))")
    assert any(name.endswith("retro_engine_v3_bg.wasm") for name in engine_assets)
    assert not any("retro_engine_v1" in name or "retro_engine_v2" in name for name in engine_assets)
    assert not list(DIST.rglob("*.csv")), "private CSV entered public dist"
    play.evaluate("localStorage.setItem('unrelated.sentinel', 'keep'); localStorage.setItem('roguelite.tiers', 'keep')")
    checks.append("automatic tag-only baseline, initial Discover hand, two-page navigation, and no public CSV")

    if ACTUAL:
        digest = hashlib.sha256(CSV_PATH.read_bytes()).hexdigest()
        assert digest == UPDATED_CSV_SHA256, "The supplied local CSV is not the audited updated input"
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

    expected = (1126, 1055, 13) if ACTUAL else (5, 4, 0)
    upload(play, csv_payload, expected)
    assert_psp(play, works, ACTUAL)
    if ACTUAL:
        expect(play.locator("#library-status-copy")).to_contain_text("1,067 catalogue matches")
        search_library(play, "", "device")
        expect(play.locator("#library-summary")).to_contain_text("1,067 results")
    expect(play.locator("#library-status-title")).to_contain_text(f"{1126 if ACTUAL else 5:,} files on device")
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
    expect(play.locator("#library-status-title")).to_contain_text(f"{1126 if ACTUAL else 5:,} files on device")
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
    play.get_by_role("button", name="Close details").click()
    checks.append("reload persistence, library pagination, and corrected canonical work details")

    tiers = context.new_page()
    watch(tiers)
    tiers.goto(base + "/tiers.html")
    ready(tiers)
    expect(tiers.locator("#tier-source")).to_have_value("device")
    expect(tiers.locator("#tier-count")).to_have_text("0 ranked")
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
    old_backup["device"]["catalogue_revision"] = "2026-12-27"
    play.evaluate("backup => localStorage.setItem('retro-next-run.recommendations.v1', JSON.stringify(backup))", old_backup)
    play.reload()
    ready(play)
    expect(play.locator("#library-import-status")).to_contain_text("migrated automatically from catalogue 2026-12-27 to 2026-12-28")
    expect(play.locator("#library-import-status")).to_contain_text(f"{1126 if ACTUAL else 5:,} files preserved")
    if ACTUAL:
        expect(play.locator("#library-import-status")).to_contain_text("13 unknown")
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
    retry_context.route("**/assets/engine/retro_engine_v3_bg.wasm", fail_first_wasm)
    retry_page = retry_context.new_page()
    watch(retry_page)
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
    assert not unexpected_requests, f"Unexpected requests: {unexpected_requests}"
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
