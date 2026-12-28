import { renderHealth, startApp } from "./app.js";
import { readLocalFile } from "./engine.js";
import {
  announce, byId, confirmDialog, downloadJson, element, emptyState,
  replaceChildren, runAction, showNotice,
} from "./ui.js";

const DIFF_PAGE_SIZE = 12;
let engine;
let currentHealth;
let pendingPreview = null;
let visibleChanges = DIFF_PAGE_SIZE;

function previewStats(summary) {
  const entries = [
    ["Current", summary.current ?? 0],
    ["Incoming", summary.incoming ?? 0],
    ["Added", summary.added ?? 0],
    ["Updated", summary.updated ?? 0],
    ["Removed", summary.removed ?? 0],
    ["Unchanged", summary.unchanged ?? 0],
  ];
  return element("div", { class: "preview-summary" }, entries.map(([label, value]) => element("div", { class: "preview-stat" }, [
    element("strong", { text: value }), element("span", { text: label }),
  ])));
}

function diffList() {
  const changes = pendingPreview?.changes || [];
  const shown = changes.slice(0, visibleChanges);
  return element("div", {}, [
    changes.length ? element("ul", { class: "diff-list" }, shown.map((change) => element("li", {}, [
      element("strong", {}, [
        element("span", { class: "change-label", text: change.change || "changed" }),
        element("span", { text: change.label || change.key || "Catalogue entry" }),
      ]),
      element("small", { text: [change.before && `Before: ${change.before}`, change.after && `After: ${change.after}`].filter(Boolean).join(" → ") || change.detail || "Engine-normalized change" }),
    ]))) : element("p", { class: "muted", text: "No row-level changes are required; review the totals and warnings before committing." }),
    changes.length > visibleChanges ? element("button", { class: "button button--small", type: "button", dataset: { action: "more-diff" }, text: `Show more changes (${changes.length - visibleChanges} remaining)` }) : null,
    changes.length > DIFF_PAGE_SIZE ? element("p", { class: "small muted", text: `Showing ${shown.length} of ${changes.length} row-level changes to keep the page keyboard-manageable.` }) : null,
  ]);
}

function renderPreview(preview, sourceLabel) {
  pendingPreview = preview;
  visibleChanges = DIFF_PAGE_SIZE;
  const ready = preview.status === "ready" && !(preview.errors || []).length;
  byId("preview-kind").textContent = preview.kind === "steam" ? "Steam / dry run" : "Device / dry run";
  const target = byId("import-preview");
  const errors = preview.errors || [];
  const warnings = preview.warnings || [];
  replaceChildren(target,
    element("p", { class: "section-intro", text: `${sourceLabel}. ${ready ? "This is a local dry run. Nothing has replaced your current data." : "Validation failed; the current local data remains unchanged."}` }),
    previewStats(preview.summary || {}),
    errors.length ? element("ul", { class: "warning-list", "aria-label": "Import errors" }, errors.map((error) => element("li", { text: error }))) : null,
    warnings.length ? element("ul", { class: "warning-list", "aria-label": "Import warnings" }, warnings.map((warning) => element("li", { text: warning }))) : null,
    element("h3", { text: "Replacement diff" }),
    element("div", { id: "diff-content" }, diffList()),
    ready ? element("div", { class: "panel panel--raised" }, [
      element("label", { class: "check-field" }, [
        element("input", { id: "commit-confirmation", type: "checkbox" }),
        element("span", { text: preview.kind === "steam" ? "I reviewed the diff and want to replace the current normalized Steam evidence with these two CSV files." : "I reviewed the diff and want to replace the current device projection with this scanner inventory. I understand filename matches do not verify content." }),
      ]),
      element("button", { class: "button button--danger", type: "button", dataset: { action: "commit-import" }, text: preview.kind === "steam" ? "Commit Steam replacement" : "Commit device replacement" }),
    ]) : null,
  );
  byId("preview-heading").tabIndex = -1;
  byId("preview-heading").focus();
  announce(ready ? `Import preview ready. ${preview.summary?.added ?? 0} additions, ${preview.summary?.updated ?? 0} updates and ${preview.summary?.removed ?? 0} removals. Review and confirm before replacement.` : "Import validation failed. Current data is unchanged. Review the errors in the preview.");
}

async function previewSteam(form, submitter) {
  const wide = byId("steam-wide").files[0];
  const hours = byId("steam-hours").files[0];
  await runAction(submitter, async () => {
    const [wideCsv, hoursCsv] = await Promise.all([readLocalFile(wide), readLocalFile(hours)]);
    const preview = await engine.previewSteamImport({
      wide_csv: wideCsv,
      hours_csv: hoursCsv,
      wide_filename: wide.name,
      hours_filename: hours.name,
    });
    renderPreview(preview, `${wide.name} + ${hours.name}`);
  }, { busyLabel: "Parsing locally…" });
}

async function previewDevice(submitter) {
  const file = byId("device-json").files[0];
  await runAction(submitter, async () => {
    const json = await readLocalFile(file);
    const preview = await engine.previewDeviceImport({ json, filename: file.name });
    renderPreview(preview, file.name);
  }, { busyLabel: "Parsing locally…" });
}

function historyContent(entries) {
  if (!entries.length) return emptyState("No imports committed", "The public synthetic demo is active. Failed previews do not replace data; committed successes and failures appear here with their local status.");
  return element("ul", { class: "history-list" }, entries.map((entry) => element("li", {}, [
    element("div", {}, [
      element("strong", { text: entry.title || (entry.kind === "steam" ? "Steam evidence import" : "Device scanner import") }),
      element("p", { text: `${entry.completed_at || "Local session"} · ${entry.summary_text || "No row counts supplied"}` }),
      entry.error ? element("p", { text: entry.error }) : null,
    ]),
    element("span", { class: "history-status", text: entry.status || "unknown" }),
  ])));
}

async function loadHistory() {
  try {
    const entries = await engine.getImportHistory();
    replaceChildren(byId("import-history"), historyContent(entries));
  } catch (error) {
    replaceChildren(byId("import-history"), emptyState("Import history unavailable", error.message), element("button", { class: "button", type: "button", dataset: { action: "refresh-history" }, text: "Retry history" }));
    showNotice(error.message, "error");
  }
}

function resetPreview() {
  pendingPreview = null;
  byId("preview-kind").textContent = "No preview";
  replaceChildren(byId("import-preview"), emptyState("No pending replacement", "Choose CSV or scanner files to create a new local preview. Existing committed data stays as reported in import history."));
}

async function commitPending(button) {
  if (!pendingPreview) return;
  const confirmation = byId("commit-confirmation");
  if (!confirmation?.checked) {
    showNotice("Review the diff and select the replacement confirmation checkbox before committing.", "error");
    confirmation?.focus();
    return;
  }
  const previewId = pendingPreview.preview_id;
  await runAction(button, async () => {
    const result = await engine.commitImport(previewId);
    byId("steam-import-form").reset();
    byId("device-import-form").reset();
    resetPreview();
    await Promise.all([loadHistory(), refreshHealth()]);
    showNotice(result.message || "Import committed. The replacement summary is now in local import history.", "success");
  }, { busyLabel: "Committing…" });
}

async function refreshHealth(evaluation) {
  currentHealth = await engine.health();
  renderHealth(byId("engine-health"), currentHealth, evaluation);
}

function bindEvents() {
  byId("steam-import-form").addEventListener("submit", (event) => {
    event.preventDefault();
    previewSteam(event.currentTarget, event.submitter);
  });
  byId("device-import-form").addEventListener("submit", (event) => {
    event.preventDefault();
    previewDevice(event.submitter);
  });

  document.addEventListener("click", async (event) => {
    const button = event.target.closest("button[data-action]");
    if (!button) return;
    const action = button.dataset.action;
    if (action === "more-diff") {
      visibleChanges += DIFF_PAGE_SIZE;
      replaceChildren(byId("diff-content"), diffList());
      const more = document.querySelector("[data-action='more-diff']");
      (more || byId("commit-confirmation"))?.focus();
      return;
    }
    if (action === "commit-import") await commitPending(button);
    else if (action === "refresh-history") await runAction(button, loadHistory, { busyLabel: "Refreshing…" });
    else if (action === "export-data") {
      await runAction(button, async () => {
        downloadJson(await engine.exportLocalData());
        showNotice("Local backup prepared. Treat the downloaded JSON as private: it can contain imported play history and filename-only device paths.", "success");
      }, { busyLabel: "Exporting…" });
    } else if (action === "reset-recommendations") {
      const confirmed = await confirmDialog({
        title: "Reset recommendation state?",
        body: ["This clears every shortlist, completed and dismissed state. Games return to the active library.", "It does not clear Retro Tiers or delete imported Steam/device evidence. Export a backup first if needed."],
        confirmLabel: "Reset recommendations",
        danger: true,
      });
      if (confirmed) await runAction(button, async () => {
        const result = await engine.resetRecommendations();
        await refreshHealth();
        showNotice(result.message || "Recommendation states reset. Retro Tiers and imported evidence were not changed.", "success");
      }, { busyLabel: "Resetting…" });
    } else if (action === "delete-all") {
      const confirmed = await confirmDialog({
        title: "Delete all Retro Next Run local data?",
        body: ["This permanently erases imports, import history, recommendation states and Retro Tiers from this browser profile.", "It cannot be undone unless you exported backups. Public catalogue and synthetic demo files are not deleted."],
        confirmLabel: "Delete everything",
        danger: true,
      });
      if (confirmed) await runAction(button, async () => {
        const result = await engine.deleteAllLocalData();
        byId("steam-import-form").reset();
        byId("device-import-form").reset();
        resetPreview();
        await Promise.all([loadHistory(), refreshHealth()]);
        showNotice(result.message || "All Retro Next Run local data was deleted. The public synthetic demo is active again.", "success");
      }, { busyLabel: "Deleting…" });
    } else if (action === "evaluate") {
      await runAction(button, async () => {
        const evaluation = await engine.evaluate();
        await refreshHealth(evaluation);
        const reportReady = Array.isArray(evaluation.variants) && Boolean(evaluation.fixture_version);
        const passed = evaluation.ok === true || reportReady;
        showNotice(passed ? (reportReady ? "Synthetic evaluation completed; variant metrics are available below." : "Engine self-check passed.") : "Engine self-check reported a failure. Review the named checks below.", passed ? "success" : "error");
      }, { busyLabel: "Checking…" });
    }
  });
}

async function mountData(engineClient, health) {
  engine = engineClient;
  currentHealth = health;
  bindEvents();
  renderHealth(byId("engine-health"), currentHealth);
  await loadHistory();
  announce("Your Data is ready. Imports require a local preview and explicit replacement confirmation.");
}

startApp(mountData);
