#!/usr/bin/env python3
"""Real Chromium/Firefox release smoke tests; synthetic by default, optional local private CSVs."""
from __future__ import annotations

import argparse
import csv
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import threading
import time
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from urllib.request import urlopen
from urllib.parse import urlsplit

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / "dist"
PARITY = ROOT / "tests" / "fixtures" / "native-wasm-parity.json"
RESULTS = ROOT / "evaluation" / "browser-results.json"
CSV_TEXT = """game,id,hours,last_played,metascore,userscore,wilsonscore,sdbrating,userscore_count,release_date
Balatro,2379780,0,,,98,98,97,1000,2024-02-20
Monster Train,1102190,20,,,96,96,95,1000,2020-05-21
Slay the Spire,646570,20,,,97,97,97,1000,2019-01-23
Slay the Spire 2,2868840,0.5,,,93,93,93,500,2026-03-01
Enter the Gungeon,2088570,1,,,96,96,95,1000,2016-04-05
The Binding of Isaac: Rebirth,250900,20,,,97,97,96,1000,2014-11-04
Synthetic Puzzle,900000001,0,,,88,88,87,100,2026-01-01
"""


def free_port() -> int:
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def wait_http(url: str, process: subprocess.Popen | None = None) -> None:
    for _ in range(200):
        if process is not None and process.poll() is not None:
            raise RuntimeError(f"native server exited with {process.returncode}")
        try:
            with urlopen(url, timeout=1) as response:
                if response.status == 200:
                    return
        except Exception:
            time.sleep(0.05)
    raise RuntimeError(f"server did not become ready: {url}")


def assert_equal(actual, expected, label: str) -> None:
    if actual != expected:
        raise AssertionError(f"{label} differs\nactual={actual!r}\nexpected={expected!r}")


def run_private_csvs(browser, base: str, native_base: str, paths: list[Path], attach, wait_engine) -> list[str]:
    """Exercise real replacement inputs without returning/logging private values."""
    context = browser.new_context(viewport={"width": 1280, "height": 900})
    page = attach(context.new_page(), "private-csv")
    page.goto(base + "/", wait_until="networkidle")
    wait_engine(page)
    board_before = page.evaluate("localStorage.getItem('roguelite-offline-board-v1')")
    try:
        for path in paths:
            with path.open(newline="", encoding="utf-8-sig") as stream:
                expected_entries = sum(1 for _ in csv.DictReader(stream))
            page.locator("#csv-file").set_input_files(str(path))
            page.wait_for_function(
                "expected => document.querySelector('#library-label').textContent.startsWith(`${expected}-game`) && document.querySelector('#library-label').textContent.includes('refreshed locally')",
                arg=expected_entries,
            )
            assert page.locator("#hero h2").inner_text()
            assert page.locator("#games .game-card").count() > 0

        # The newest supplied complete replacement remains saved and deterministic.
        signature = page.locator("#hero").inner_text() + "\n" + page.locator("#games").inner_text()
        page.reload(wait_until="networkidle")
        wait_engine(page)
        assert signature == page.locator("#hero").inner_text() + "\n" + page.locator("#games").inner_text()
        app_text = page.locator("#app").inner_text()
        assert "Public-description similarity" in app_text
        assert "Evidence:" in app_text
        assert page.locator("#profile .taste-network").count() == 1
        assert page.locator("#profile [data-reference]").count() > 0

        # Curiosity is operational on the actual imported library, not only fixtures.
        before = page.locator("#games [data-detail]").evaluate_all("nodes => nodes.map(node => node.dataset.detail)")
        page.locator('[data-curiosity="surprising"]').click()
        page.wait_for_function("location.search.includes('curiosity=surprising')")
        after = page.locator("#games [data-detail]").evaluate_all("nodes => nodes.map(node => node.dataset.detail)")
        assert before != after
        page.reload(wait_until="networkidle")
        wait_engine(page)
        assert after == page.locator("#games [data-detail]").evaluate_all("nodes => nodes.map(node => node.dataset.detail)")
        page.locator('[data-curiosity="balanced"]').click()

        # Positive session reference: deep-link, reload and clear.
        reference_card = page.locator("#games a.card-art").first
        reference_id = reference_card.get_attribute("data-detail")
        reference_card.click()
        page.locator("#detail-dialog [data-reference]").click()
        page.locator("#session-context").wait_for(state="visible")
        assert page.evaluate("new URLSearchParams(location.search).get('reference')") == reference_id
        assert "For this session" in page.locator("#app").inner_text()
        page.reload(wait_until="networkidle")
        wait_engine(page)
        page.locator("#session-context").wait_for(state="visible")
        page.locator("[data-clear-session]").click()

        # Temporary negative intent must not become a global dismissal.
        avoid_card = page.locator("#games a.card-art").first
        avoid_id = avoid_card.get_attribute("data-detail")
        avoid_card.click()
        page.locator("#detail-dialog [data-avoid]").click()
        page.locator("#session-context").wait_for(state="visible")
        saved = page.evaluate("JSON.parse(localStorage.getItem('roguelite-next-run-online-v1') || '{}')")
        assert avoid_id not in saved.get("dismissed", [])
        page.locator("[data-clear-session]").click()

        # Actual completed/shortlist/dismissed state and restoration.
        completed_id = page.locator("#hero [data-complete]").get_attribute("data-complete")
        page.locator("#hero [data-complete]").click()
        page.locator("#restore-completed").wait_for(state="visible")
        page.locator("#restore-completed").click()
        assert page.locator("#hero [data-complete]").get_attribute("data-complete") == completed_id
        page.locator("#hero [data-shortlist]").click()
        assert page.locator("#shortlist-count").inner_text() == "1"
        page.locator('[data-nav="shortlist"]').click()
        assert page.locator("#games [data-shortlist]").count() == 1
        page.locator("#games [data-shortlist]").first.click()
        assert page.locator("#shortlist-count").inner_text() == "0"
        page.locator("#reset").click()
        dismissed_card = page.locator("#games a.card-art").first
        dismissed_card.click()
        page.once("dialog", lambda dialog: dialog.accept())
        page.locator("#detail-dialog [data-dismiss]").click()
        page.locator("#restore").wait_for(state="visible")
        page.locator("#restore").click()
        assert page.evaluate("localStorage.getItem('roguelite-offline-board-v1')") == board_before

        # Compute the actual online result in WASM, then compare the complete
        # visible recommendation objects with a fresh native import/API result.
        web_result = page.evaluate(
            """async () => {
                const engine = await import('./wasm/roguelite_engine_v6.js');
                await engine.default('./wasm/roguelite_engine_v6_bg.wasm');
                const catalogue = await (await fetch('data/catalogue.json')).json();
                const tiers = await (await fetch('data/tiers.json')).json();
                const raw = localStorage.getItem('roguelite-next-run-steam-csv-v1');
                const saved = JSON.parse(localStorage.getItem('roguelite-next-run-online-v1') || '{}');
                const preferences = {shortlist:saved.shortlist || [], dismissed:saved.dismissed || [], completed:saved.completed || []};
                const filters = {q:'',mood:'all',play:'all',sort:'match',cap:10,curiosity:'balanced',reference:'',avoid:''};
                const imported = JSON.parse(engine.apply_csv_json(JSON.stringify(catalogue), raw));
                return JSON.parse(engine.recommend_json(JSON.stringify(imported.games), JSON.stringify(tiers), JSON.stringify(preferences), JSON.stringify(filters))).visible;
            }"""
        )
        native = attach(context.new_page(), "private-native")
        native.goto(native_base + "/", wait_until="networkidle")
        native.locator("input[name='csv']").set_input_files(str(paths[-1]))
        native.locator("form[action='/refresh'] button").click()
        native.wait_for_load_state("networkidle")
        assert native.locator(".hero").count() == 1
        assert native.locator(".evidence-note").count() > 0
        with urlopen(native_base + "/api/recommendations", timeout=30) as response:
            native_result = json.load(response)["recommendations"]
        if web_result != native_result:
            raise AssertionError("private native/WASM recommendation objects differ")

        # The same actual replacement also boots the separate General engine.
        page.goto(base + "/general.html", wait_until="networkidle")
        wait_engine(page)
        assert page.locator("#hero h2").inner_text()
        assert page.locator("#library-label").inner_text()
        return [
            "private-csv-sequential-replacement-and-reload",
            "private-csv-graph-semantic-evidence",
            "private-csv-curiosity-determinism",
            "private-csv-more-less-session-controls",
            "private-csv-completed-shortlist-dismiss-restore",
            "private-csv-tier-independence",
            "private-csv-native-wasm-parity",
            "private-csv-general-import",
        ]
    finally:
        context.close()


def run_browser(playwright, browser_name: str, base: str, native_base: str, temp: Path, private_csvs: list[Path]) -> dict:
    browser = getattr(playwright, browser_name).launch(headless=True)
    errors: list[str] = []
    workflows: list[str] = []

    def attach(page, label: str):
        allowed_hosts = {urlsplit(base).netloc, urlsplit(native_base).netloc}
        def check_request(request):
            parsed = urlsplit(request.url)
            if parsed.scheme in {"http", "https"} and parsed.netloc not in allowed_hosts:
                errors.append(f"{label}: cross-origin request: {parsed.scheme}://{parsed.netloc}")
        page.on("request", check_request)
        page.on("pageerror", lambda error: errors.append(f"{label}: pageerror: {error}"))
        page.on(
            "console",
            lambda message: errors.append(f"{label}: console: {message.text}")
            if message.type == "error"
            else None,
        )
        return page

    def wait_engine(page) -> None:
        page.wait_for_function("window.engineBooted === true", timeout=45_000)
        page.locator("#app").wait_for(state="visible")

    try:
        context = browser.new_context(viewport={"width": 1280, "height": 900}, accept_downloads=True)
        page = attach(context.new_page(), "roguelite/parity")

        # Native and actual WASM must produce the same complete JSON fixtures.
        page.goto(base + "/", wait_until="networkidle")
        wait_engine(page)
        fixture = json.loads(PARITY.read_text())
        actual = page.evaluate(
            """async (fixture) => {
                const engine = await import('./wasm/roguelite_engine_v6.js');
                await engine.default('./wasm/roguelite_engine_v6_bg.wasm');
                const r = fixture.inputs.roguelite;
                const g = fixture.inputs.general;
                const c = fixture.inputs.csv;
                return {
                  roguelite: JSON.parse(engine.recommend_json(
                    JSON.stringify(r.games), JSON.stringify(r.tiers),
                    JSON.stringify(r.preferences), JSON.stringify(r.filters))),
                  general: JSON.parse(engine.general_recommend_json(
                    JSON.stringify(g.games), JSON.stringify(g.preferences), JSON.stringify(g.filters))),
                  csv: JSON.parse(engine.apply_csv_json(JSON.stringify(c.games), c.csv_text)),
                  tier_backup: JSON.parse(engine.normalise_tiers_json(JSON.stringify(fixture.inputs.tier_backup))),
                };
            }""",
            fixture,
        )
        for key, expected in fixture["expected"].items():
            assert_equal(actual[key], expected, f"native/WASM {key}")
        workflows.extend(["native-wasm-recommendation-parity", "native-wasm-csv-parity", "tier-backup-normalisation-parity"])

        # Completed, shortlist, queue, dismissal and individual restore behavior.
        top_id = page.locator("#hero [data-complete]").get_attribute("data-complete")
        page.locator("#hero [data-complete]").click()
        page.locator("#restore-completed").wait_for(state="visible")
        assert top_id in page.evaluate("JSON.parse(localStorage.getItem('roguelite-next-run-online-v1')).completed")
        assert page.locator("#hero [data-complete]").get_attribute("data-complete") != top_id
        page.locator("#restore-completed").click()
        assert page.locator("#hero [data-complete]").get_attribute("data-complete") == top_id
        page.locator("#hero [data-shortlist]").click()
        assert page.locator("#shortlist-count").inner_text() == "1"
        page.locator('[data-nav="shortlist"]').click()
        assert page.locator("#games [data-shortlist]").count() == 1
        assert page.locator("#games [data-shortlist]").first.get_attribute("data-shortlist") == top_id
        page.locator("#reset").click()
        workflows.extend(["completed-and-restore", "shortlist-queue-and-restore"])

        # Curiosity is a real, deterministic URL-local ranking control.
        before_curiosity = page.locator("#games .game-card").evaluate_all("cards => cards.map(card => card.innerText)")
        page.locator('[data-curiosity="surprising"]').click()
        page.wait_for_function("location.search.includes('curiosity=surprising')")
        assert page.locator('[data-curiosity="surprising"]').get_attribute("aria-pressed") == "true"
        assert page.locator("#games .game-card").evaluate_all("cards => cards.map(card => card.innerText)") != before_curiosity
        page.locator('[data-curiosity="familiar"]').click()
        page.wait_for_function("location.search.includes('curiosity=familiar')")
        page.locator('[data-curiosity="balanced"]').click()
        workflows.append("curiosity-control-changes-real-ranking")

        # Real deep link survives reload and close removes only the detail parameter.
        detail = page.locator("#games a.card-art").first
        detail_id = detail.get_attribute("data-detail")
        detail.click()
        page.locator("#detail-dialog[open]").wait_for()
        assert f"detail={detail_id}" in page.url
        page.reload(wait_until="networkidle")
        wait_engine(page)
        page.locator("#detail-dialog[open]").wait_for()
        assert page.locator("#detail-dialog").get_attribute("data-game") == detail_id
        page.locator("[data-close]").click()
        page.wait_for_function("!location.search.includes('detail=')")
        assert "detail=" not in page.url
        workflows.append("detail-deep-link-reload-and-close")

        page.locator(f'#games [data-detail="{detail_id}"]').first.click()
        page.once("dialog", lambda dialog: dialog.accept())
        page.locator(f'#detail-dialog [data-dismiss="{detail_id}"]').click()
        page.locator("#restore").wait_for(state="visible")
        assert detail_id in page.evaluate("JSON.parse(localStorage.getItem('roguelite-next-run-online-v1')).dismissed")
        page.locator("#restore").click()
        assert detail_id not in page.evaluate("JSON.parse(localStorage.getItem('roguelite-next-run-online-v1')).dismissed")
        workflows.append("dismiss-and-restore")

        # Session-only positive/negative references survive deep links but never
        # become saved taste, completion or dismissal feedback.
        session_card = page.locator("#games a.card-art").first
        session_id = session_card.get_attribute("data-detail")
        session_card.click()
        page.locator('#detail-dialog [data-reference]').click()
        page.locator("#session-context").wait_for(state="visible")
        assert f"reference={session_id}" in page.url
        assert "For this session" in page.locator("#hero .reason").inner_text() or page.locator("#games").inner_text().find("For this session") >= 0
        page.reload(wait_until="networkidle")
        wait_engine(page)
        page.locator("#session-context").wait_for(state="visible")
        page.locator("[data-clear-session]").click()
        page.wait_for_function("!location.search.includes('reference=') || new URLSearchParams(location.search).get('reference') === ''")
        session_card = page.locator("#games a.card-art").first
        avoid_id = session_card.get_attribute("data-detail")
        session_card.click()
        page.locator('#detail-dialog [data-avoid]').click()
        page.locator("#session-context").wait_for(state="visible")
        saved = page.evaluate("JSON.parse(localStorage.getItem('roguelite-next-run-online-v1') || '{}')")
        assert avoid_id not in saved.get("dismissed", [])
        page.locator("[data-clear-session]").click()
        workflows.extend(["more-like-this-deep-link-reload-clear", "less-like-this-is-temporary-not-dismissal"])

        # One CSV is shared by both pages, including a previously unknown general game.
        page.evaluate("localStorage.setItem('roguelite-smoke-unrelated', 'keep')")
        page.locator("#csv-file").set_input_files({"name": "synthetic-steam.csv", "mimeType": "text/csv", "buffer": CSV_TEXT.encode()})
        page.wait_for_function("document.querySelector('#library-label').textContent.startsWith('7-game')")
        assert "Synthetic Puzzle" in page.evaluate("localStorage.getItem('roguelite-next-run-steam-csv-v1')")
        page.goto(base + "/general.html", wait_until="networkidle")
        wait_engine(page)
        assert page.locator("#library-label").inner_text().startswith("7-game")
        assert page.locator("#hero h2").inner_text() == "Synthetic Puzzle"
        page.locator("#hero [data-complete]").click()
        assert "900000001" in page.evaluate("JSON.parse(localStorage.getItem('roguelite-next-run-online-v1')).completed")
        page.locator("#restore-completed").click()
        general_detail = page.locator("#games a.card-art").first
        general_id = general_detail.get_attribute("data-detail")
        general_detail.click()
        page.locator("#detail-dialog[open]").wait_for()
        page.reload(wait_until="networkidle")
        wait_engine(page)
        assert page.locator("#detail-dialog").get_attribute("data-game") == general_id
        page.locator("[data-close]").click()
        workflows.extend(["shared-csv-between-engines", "general-completed-and-deep-link"])

        # Reset has a narrow deletion scope and never clears unrelated origin keys or tiers.
        tier_board = page.evaluate(
            """async () => {
                const snapshot = await (await fetch('data/tiers.json')).json();
                return {...snapshot, groups:['core','hybrid','classic','custom'], play:'all', sort:'most', seed:23, custom:[], hidden:[]};
            }"""
        )
        saved_tier_text = json.dumps(tier_board, separators=(",", ":"))
        page.evaluate("([key, value]) => localStorage.setItem(key, value)", ["roguelite-offline-board-v1", saved_tier_text])
        page.once("dialog", lambda dialog: dialog.accept())
        with page.expect_navigation(wait_until="networkidle"):
            page.locator("#reset-saved").click()
        wait_engine(page)
        storage = page.evaluate(
            """() => ({
                csv: localStorage.getItem('roguelite-next-run-steam-csv-v1'),
                prefs: localStorage.getItem('roguelite-next-run-online-v1'),
                tiers: localStorage.getItem('roguelite-offline-board-v1'),
                unrelated: localStorage.getItem('roguelite-smoke-unrelated')
            })"""
        )
        assert storage["csv"] is None and storage["prefs"] is None
        assert storage["tiers"] == saved_tier_text and storage["unrelated"] == "keep"
        workflows.append("reset-saved-data-preserves-tiers-and-unrelated-keys")

        # A full board backup both drives recommendations and persists for reload.
        imported = dict(tier_board)
        imported["tiers"] = [{**tier, "games": []} for tier in tier_board["tiers"]]
        imported["tiers"][0]["games"] = ["646570"]
        imported_text = json.dumps(imported)
        page.goto(base + "/", wait_until="networkidle")
        wait_engine(page)
        page.locator("#tier-file").set_input_files({"name": "synthetic-tiers.json", "mimeType": "application/json", "buffer": imported_text.encode()})
        page.wait_for_function("document.querySelector('#tier-label').textContent.includes('1 ranked game')")
        assert page.evaluate("localStorage.getItem('roguelite-offline-board-v1')") == imported_text
        page.reload(wait_until="networkidle")
        wait_engine(page)
        assert "1 ranked game" in page.locator("#tier-label").inner_text()
        workflows.append("tier-backup-import-persistence")
        context.close()

        # Standalone board: click-to-rank, reload, backup, unrank, restore and seeded shuffle.
        board_context = browser.new_context(viewport={"width": 1280, "height": 900}, accept_downloads=True)
        board = attach(board_context.new_page(), "standalone")
        board.goto(base + "/tier-list.html", wait_until="networkidle")
        game = board.locator("#games .cover").first
        game_id = game.get_attribute("data-id")
        game.click()
        board.locator('#modal [data-rank="0"]').click()
        assert game_id in board.evaluate("JSON.parse(localStorage.getItem('roguelite-offline-board-v1')).tiers[0].games")
        board.reload(wait_until="networkidle")
        assert game_id in board.evaluate("JSON.parse(localStorage.getItem('roguelite-offline-board-v1')).tiers[0].games")
        board.locator("#settings").click()
        with board.expect_download() as download_info:
            board.locator("#backup").click()
        backup_path = temp / f"{browser_name}-tier-backup.json"
        download_info.value.save_as(backup_path)
        backup = json.loads(backup_path.read_text())
        assert game_id in backup["tiers"][0]["games"]
        board.locator(f'#board .cover[data-id="{game_id}"]').click()
        board.locator("#putBack").click()
        assert game_id not in board.evaluate("JSON.parse(localStorage.getItem('roguelite-offline-board-v1')).tiers[0].games")
        board.locator("#restore").set_input_files(str(backup_path))
        board.locator("#ok").click()
        assert game_id in board.evaluate("JSON.parse(localStorage.getItem('roguelite-offline-board-v1')).tiers[0].games")
        board.locator("#sort").select_option("shuffle")
        order = board.locator("#games .cover").evaluate_all("cards => cards.map(card => card.dataset.id)")
        seed = board.evaluate("JSON.parse(localStorage.getItem('roguelite-offline-board-v1')).seed")
        board.reload(wait_until="networkidle")
        assert board.locator("#games .cover").evaluate_all("cards => cards.map(card => card.dataset.id)") == order
        assert board.evaluate("JSON.parse(localStorage.getItem('roguelite-offline-board-v1')).seed") == seed
        workflows.extend(["standalone-rank-persistence", "standalone-backup-restore", "standalone-seeded-shuffle-reload"])
        board_context.close()

        # Native server: no-JS forms, completed state, deep link, CSV persistence and tier route.
        native_context = browser.new_context(viewport={"width": 1280, "height": 900})
        native = attach(native_context.new_page(), "native")
        native.goto(native_base + "/", wait_until="networkidle")
        native_top = native.locator(".hero form[action^='/complete/']").get_attribute("action").rsplit("/", 1)[1]
        native.locator(".hero form[action^='/complete/'] button").click()
        native.wait_for_load_state("networkidle")
        native.locator("form[action='/restore-completed']").wait_for(state="visible")
        assert native.locator(".hero form[action^='/complete/']").get_attribute("action").rsplit("/", 1)[1] != native_top
        native.locator("form[action='/restore-completed'] button").click()
        native.wait_for_load_state("networkidle")
        assert native.locator(".hero form[action^='/complete/']").get_attribute("action").endswith(native_top)
        native.locator(".hero form[action^='/shortlist/'] button").click()
        native.wait_for_load_state("networkidle")
        assert native.locator(".nav-count").inner_text() == "1"
        href = native.locator(".game-card .card-art").first.get_attribute("href")
        native.goto(native_base + href, wait_until="networkidle")
        native.locator("h1.detail-title").wait_for()
        native.reload(wait_until="networkidle")
        native.locator("h1.detail-title").wait_for()
        native.goto(native_base + "/", wait_until="networkidle")
        native.locator("input[name='csv']").set_input_files({"name": "synthetic-steam.csv", "mimeType": "text/csv", "buffer": CSV_TEXT.encode()})
        native.locator("form[action='/refresh'] button").click()
        native.wait_for_load_state("networkidle")
        assert "7-game Steam library" in native.locator(".library-update strong").inner_text()
        response = native.goto(native_base + "/tier-list", wait_until="networkidle")
        assert response.status == 200 and native.locator("#board").is_visible()
        workflows.extend(["native-completed-restore", "native-shortlist", "native-deep-link", "native-csv-and-standalone-route"])
        native_context.close()

        # Optional maintainer-supplied private CSV: exercised in an isolated
        # context. No private path/row/game/playtime/entry count is published.
        if private_csvs:
            workflows.extend(run_private_csvs(browser, base, native_base, private_csvs, attach, wait_engine))

        # Root overflow and primary actions at exact mobile release widths.
        for width in (320, 390):
            for path in ("/", "/general.html", "/tier-list.html"):
                mobile_context = browser.new_context(viewport={"width": width, "height": 800})
                mobile = attach(mobile_context.new_page(), f"mobile-{width}-{path}")
                mobile.goto(base + path, wait_until="networkidle")
                if path != "/tier-list.html":
                    wait_engine(mobile)
                overflow = mobile.evaluate("document.documentElement.scrollWidth - window.innerWidth")
                assert overflow <= 1, f"{browser_name} {path} at {width}px overflows by {overflow}px"
                if path == "/":
                    mobile.locator("#hero [data-complete]").click()
                    mobile.locator("#restore-completed").wait_for(state="visible")
                mobile_context.close()
            native_mobile_context = browser.new_context(viewport={"width": width, "height": 800})
            native_mobile = attach(native_mobile_context.new_page(), f"native-mobile-{width}")
            native_mobile.goto(native_base + "/", wait_until="networkidle")
            overflow = native_mobile.evaluate("document.documentElement.scrollWidth - window.innerWidth")
            assert overflow <= 1, f"native {width}px overflow: {overflow}px"
            native_mobile_context.close()
        workflows.append("mobile-320-390-all-pages-and-native")

        if errors:
            raise AssertionError("Browser console/page errors:\n" + "\n".join(errors))
        return {
            "browser_version": browser.version,
            "native_wasm_parity": True,
            "console_or_page_errors": 0,
            "cross_origin_requests": 0,
            "private_csv_tested": bool(private_csvs),
            "private_csv_files_tested": len(private_csvs),
            "private_csv_native_wasm_parity": bool(private_csvs),
            "mobile_widths": [320, 390],
            "workflows": workflows,
        }
    finally:
        browser.close()


def save_result(browser: str, result: dict) -> None:
    existing = {"schema": "roguelite-next-run-browser-validation-1", "browsers": {}}
    if RESULTS.exists():
        existing = json.loads(RESULTS.read_text())
    existing["browsers"][browser] = result
    existing["browsers"] = dict(sorted(existing["browsers"].items()))
    RESULTS.parent.mkdir(parents=True, exist_ok=True)
    RESULTS.write_text(json.dumps(existing, indent=2, ensure_ascii=False) + "\n")


def main() -> None:
    Path("/tmp/opencode").mkdir(parents=True, exist_ok=True)
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", choices=["chromium", "firefox", "all"], default="all")
    parser.add_argument("--private-csv", type=Path, action="append", default=[], help="Optional local complete CSV; repeat for sequential replacement; contents/paths are never recorded")
    args = parser.parse_args()
    if any(not path.is_file() or path.stat().st_size > 10 * 1024 * 1024 for path in args.private_csv):
        raise SystemExit("each --private-csv must be an existing file no larger than 10 MiB")
    if not (DIST / "wasm" / "roguelite_engine_v6_bg.wasm").exists():
        raise SystemExit("Run ./tools/build_web.sh first")
    if not (ROOT / "target" / "release" / "roguelite-next-run").exists():
        raise SystemExit("Run cargo build --release --bin roguelite-next-run first")

    class QuietHandler(SimpleHTTPRequestHandler):
        def log_message(self, *_args):
            pass

        def handle(self):
            try:
                super().handle()
            except (BrokenPipeError, ConnectionResetError):
                # Headless pages may cancel an in-flight image during teardown.
                pass

    handler = lambda *args, **kwargs: QuietHandler(*args, directory=str(DIST), **kwargs)
    server = ThreadingHTTPServer(("127.0.0.1", 0), handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    native_port = free_port()
    native = None
    try:
        with tempfile.TemporaryDirectory(prefix="roguelite-smoke-", dir="/tmp/opencode") as directory:
            temp = Path(directory)
            log = (temp / "native.log").open("w")
            env = os.environ.copy()
            standalone = ROOT / "standalone" / "Roguelite-Tier-List.html"
            if standalone.exists():
                env["ROGUELITE_TIER_LIST"] = str(standalone)
            native = subprocess.Popen(
                [str(ROOT / "target" / "release" / "roguelite-next-run"), "--port", str(native_port), "--data-dir", str(temp / "native-data")],
                cwd=ROOT,
                env=env,
                stdout=log,
                stderr=subprocess.STDOUT,
            )
            native_base = f"http://127.0.0.1:{native_port}"
            wait_http(native_base + "/api/health", native)
            base = f"http://127.0.0.1:{server.server_port}"
            with sync_playwright() as playwright:
                browsers = ["chromium", "firefox"] if args.browser == "all" else [args.browser]
                for name in browsers:
                    result = run_browser(playwright, name, base, native_base, temp, args.private_csv)
                    save_result(name, result)
                    print(f"PASS {name}: {len(result['workflows'])} workflows; exact native/WASM parity; no console errors")
            native.terminate()
            native.wait(timeout=10)
            native = None
            log.close()
    finally:
        if native is not None:
            native.terminate()
            native.wait(timeout=10)
        server.shutdown()
        server.server_close()
        thread.join(timeout=5)


if __name__ == "__main__":
    main()
