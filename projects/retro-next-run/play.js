import { startApp } from "./app.js";
import {
  announce, byId, captureFocus, element, emptyState, gameArt, platformName,
  releaseText, replaceChildren, restoreFocus, runAction, sessionLabel,
  showNotice, stateLabel, workLink,
} from "./ui.js";

const LIBRARY_PAGE_SIZE = 12;
let engine;
let platforms = {};
let scope = "discover";
let sessionAvoid = new Set();
let currentRecommendations;
let recommendationSequence = 0;
let librarySequence = 0;
let libraryPage = 1;
let openWorkId = null;

function humanize(value) {
  return String(value || "").replaceAll("-", " ").replace(/\b\w/g, (letter) => letter.toUpperCase());
}

function addPlatformOptions(select, entries, allLabel) {
  const options = [new Option(allLabel, "")];
  for (const platform of entries) options.push(new Option(platform.name, platform.id));
  select.replaceChildren(...options);
}

function recommendationRequest(kind = "daily") {
  return {
    request_kind: kind,
    scope,
    minutes: Number(byId("session-time").value),
    platform: byId("pick-platform").value || null,
    mood: byId("pick-mood").value,
    avoid_work_ids: [...sessionAvoid],
  };
}

function stateButtons(workId, state) {
  if (state && state !== "active") {
    return [element("button", {
      class: "button button--small button--quiet", type: "button",
      dataset: { action: "set-state", workId, state: "active", focusKey: `state-${workId}-restore` },
      text: "Restore to library",
    })];
  }
  return [
    element("button", { class: "button button--small", type: "button", dataset: { action: "set-state", workId, state: "shortlist", focusKey: `state-${workId}-shortlist` }, text: "+ Shortlist" }),
    element("button", { class: "button button--small button--quiet", type: "button", dataset: { action: "set-state", workId, state: "completed", focusKey: `state-${workId}-completed` }, text: "Mark completed" }),
    element("button", { class: "button button--small button--quiet", type: "button", dataset: { action: "set-state", workId, state: "dismissed", focusKey: `state-${workId}-dismissed` }, text: "Dismiss" }),
  ];
}

function ownershipButton(workId, owned) {
  return element("button", {
    class: "button button--small button--quiet", type: "button",
    "aria-pressed": String(Boolean(owned)),
    dataset: { action: "toggle-owned", workId, owned: String(Boolean(owned)), focusKey: `owned-${workId}` },
    text: owned ? "✓ Owned elsewhere" : "Own elsewhere",
  });
}

function reasonBox(explanation, { opposite = false, label = "Why this pick" } = {}) {
  return element("div", { class: `reason-box ${opposite ? "reason-box--opposite" : ""}` }, [
    element("strong", { text: label }),
    element("p", { text: explanation || "The engine did not supply an explanation. Treat this result as incomplete rather than guessing why it was chosen." }),
  ]);
}

function recommendationCard(recommendation, { lead = false, opposite = false, label = "Alternative" } = {}) {
  const work = recommendation.work;
  const state = recommendation.state || "active";
  if (lead) {
    return element("article", { class: "recommendation-lead", dataset: { workCard: work.id } }, [
      gameArt(work, platforms),
      element("div", { class: "recommendation-lead__body" }, [
        element("span", { class: "pick-label", text: "★ Daily top pick" }),
        element("h3", { text: work.title }),
        element("p", { class: "game-card__meta", text: releaseText(work, platforms) }),
        element("p", { text: work.description }),
        reasonBox(recommendation.explanation),
        element("ul", { class: "fit-list", "aria-label": "Fit notes" }, (recommendation.fit_notes || []).map((note) => element("li", { text: note }))),
        recommendation.tradeoff ? element("p", { class: "small muted", text: `Worth knowing: ${recommendation.tradeoff}` }) : null,
        element("div", { class: "game-card__actions" }, [
          workLink(work.id, "Full details"),
          ...stateButtons(work.id, state),
        ]),
      ]),
    ]);
  }

  return element("article", { class: `game-card ${opposite ? "opposite-card" : ""}`, dataset: { workCard: work.id } }, [
    gameArt(work, platforms),
    element("div", { class: "game-card__body" }, [
      element("span", { class: "status-badge", text: opposite ? "Opposite lane" : label }),
      element("h3", { text: work.title }),
      element("p", { class: "game-card__meta", text: releaseText(work, platforms) }),
      element("p", { class: "game-card__description", text: work.description }),
      reasonBox(recommendation.explanation, { opposite, label: opposite ? "Why change direction" : "Why it made the hand" }),
      recommendation.tradeoff ? element("p", { class: "small muted", text: `Trade-off: ${recommendation.tradeoff}` }) : null,
      element("div", { class: "game-card__actions" }, [workLink(work.id), ...stateButtons(work.id, state)]),
    ]),
  ]);
}

function renderRecommendations(result) {
  currentRecommendations = result;
  const content = byId("recommendation-content");
  content.setAttribute("aria-busy", "false");
  byId("scope-notice").textContent = result.scope_notice || "Recommendations use the selected evidence and exclude dismissed works.";
  byId("pick-context").textContent = `${scope === "device" ? "ON DEVICE" : scope === "owned" ? "OWNED ELSEWHERE" : "DISCOVER"} · ${sessionLabel(byId("session-time").value).toUpperCase()}`;
  if (!result.top) {
    replaceChildren(content, emptyState("No eligible picks in this lane", result.empty_message || "Try another platform, a flexible session or a different scope. Dismissed games remain individually restorable in the library."));
    return;
  }
  const children = [recommendationCard(result.top, { lead: true })];
  if (result.contenders?.length) {
    children.push(element("div", { class: "subsection-heading" }, [element("h3", { text: "Three contenders" }), element("p", { text: "Not filler: each alternative has a distinct reason to be here." })]));
    children.push(element("div", { class: "card-grid" }, result.contenders.slice(0, 3).map((item) => recommendationCard(item))));
  }
  if (result.opposite) {
    children.push(element("div", { class: "subsection-heading" }, [element("h3", { text: "The useful opposite" }), element("p", { text: "A deliberate contrast, included to keep the taste profile from becoming an echo chamber." })]));
    children.push(element("div", { class: "card-grid" }, recommendationCard(result.opposite, { opposite: true })));
  }
  replaceChildren(content, children);
}

async function loadRecommendations(kind = "daily") {
  const sequence = ++recommendationSequence;
  const content = byId("recommendation-content");
  content.setAttribute("aria-busy", "true");
  try {
    const result = await engine.getRecommendations(recommendationRequest(kind));
    if (sequence !== recommendationSequence) return;
    if (!result || (!result.top && !Array.isArray(result.contenders))) throw new Error("The engine returned an invalid recommendation hand.");
    renderRecommendations(result);
    if (kind === "another") {
      showNotice(result.top ? `New session pick: ${result.top.work.title}. The previous pick was skipped only for this session, not dismissed.` : "No more eligible picks for this session. Adjust a filter or clear a saved dismissal.", "success");
    }
  } catch (error) {
    if (sequence !== recommendationSequence) return;
    content.setAttribute("aria-busy", "false");
    replaceChildren(content, emptyState("Picks could not be prepared", error.message), element("button", { class: "button", type: "button", dataset: { action: "retry-recommendations" }, text: "Retry picks" }));
    showNotice(error.message, "error");
  }
}

function renderTaste(profile) {
  byId("evidence-chip").textContent = profile.synthetic ? "Public synthetic demo" : "Your local evidence";
  const signals = element("ul", { class: "signal-list" }, (profile.signals || []).map((signal) => element("li", {}, [
    element("strong", { text: signal.label }),
    element("p", { text: signal.explanation }),
  ])));
  const anchors = element("ol", { class: "anchor-list" }, (profile.anchors || []).map((anchor) => element("li", {}, [
    element("strong", { text: anchor.label }),
    element("small", { text: [anchor.preference_tags || [], anchor.synthetic_playtime_minutes != null ? `${anchor.synthetic_playtime_minutes} synthetic minutes` : anchor.hours_text].flat().filter(Boolean).join(" · ") }),
  ])));
  const left = element("div", {}, [
    element("h3", { text: profile.synthetic ? "A fictional starting point" : "Signals from your evidence" }),
    element("p", { class: "muted", text: profile.summary }),
    signals,
  ]);
  const right = element("div", {}, [
    element("h3", { text: profile.synthetic ? "Synthetic taste anchors" : "Evidence anchors" }),
    anchors,
    element("p", { class: "small muted", text: profile.notice || "Playtime and tags describe evidence; they are not ratings and do not create retro tiers." }),
  ]);
  replaceChildren(byId("taste-profile"), element("div", { class: "taste-layout" }, [left, right]));
}

async function loadTaste() {
  try {
    renderTaste(await engine.getTasteProfile());
  } catch (error) {
    replaceChildren(byId("taste-profile"), emptyState("Taste profile unavailable", error.message), element("button", { class: "button", type: "button", dataset: { action: "retry-taste" }, text: "Retry profile" }));
  }
}

function libraryCard(item) {
  const { work } = item;
  const state = item.state || "active";
  return element("article", { class: "game-card", dataset: { workCard: work.id } }, [
    gameArt(work, platforms),
    element("div", { class: "game-card__body" }, [
      element("span", { class: "status-badge", dataset: { state }, text: stateLabel(state) }),
      element("h3", { text: work.title }),
      element("p", { class: "game-card__meta", text: releaseText(work, platforms) }),
      element("p", { class: "game-card__description", text: work.description }),
      reasonBox(work.session_fit?.note, { label: "Session fit" }),
      element("p", { class: "small muted", text: `${platformName(work, platforms)} · ${humanize(work.session_fit?.session)} · ${humanize(work.session_fit?.interruption_tolerance)} interruption tolerance` }),
      element("div", { class: "game-card__actions" }, [workLink(work.id), ownershipButton(work.id, item.owned_elsewhere), ...stateButtons(work.id, state)]),
    ]),
  ]);
}

async function loadLibrary(page = libraryPage) {
  const sequence = ++librarySequence;
  const results = byId("library-results");
  results.setAttribute("aria-busy", "true");
  const request = {
    query: byId("library-search").value.trim(),
    platform: byId("library-platform").value || null,
    collection: byId("library-collection").value,
    page,
    page_size: LIBRARY_PAGE_SIZE,
  };
  try {
    const result = await engine.getLibrary(request);
    if (sequence !== librarySequence) return;
    libraryPage = result.page;
    const counts = result.counts || {};
    replaceChildren(byId("library-summary"),
      element("span", { text: `${result.total} matching ${result.total === 1 ? "work" : "works"}` }),
      element("span", { text: `Shortlisted: ${counts.shortlist ?? 0}` }),
      element("span", { text: `Completed: ${counts.completed ?? 0}` }),
      element("span", { text: `Dismissed: ${counts.dismissed ?? 0}` }),
    );
    replaceChildren(results, result.items?.length ? result.items.map(libraryCard) : emptyState(
      request.collection === "all" ? "No works match" : `No ${request.collection} games here`,
      request.collection === "all" ? "Try a shorter title search or all platforms." : "Choose another saved-state filter, or restore an individual game from its card.",
    ));
    byId("library-page").textContent = `Page ${result.page} of ${Math.max(1, Math.ceil(result.total / LIBRARY_PAGE_SIZE))}`;
    byId("library-previous").disabled = !result.has_previous;
    byId("library-next").disabled = !result.has_next;
    results.setAttribute("aria-busy", "false");
  } catch (error) {
    if (sequence !== librarySequence) return;
    results.setAttribute("aria-busy", "false");
    replaceChildren(results, emptyState("Library could not be read", error.message), element("button", { class: "button", type: "button", dataset: { action: "library-retry" }, text: "Retry library" }));
    byId("library-previous").disabled = true;
    byId("library-next").disabled = true;
  }
}

async function changeOwnedElsewhere(button) {
  const workId = button.dataset.workId;
  const value = button.dataset.owned !== "true";
  const focusKey = captureFocus();
  await runAction(button, async () => {
    const result = await engine.setOwnedElsewhere(workId, value);
    await loadLibrary(libraryPage);
    if (scope === "owned") await loadRecommendations();
    showNotice(result.message || (value ? "Added to Owned elsewhere as an explicit user assertion." : "Removed from Owned elsewhere; taste and saved states are unchanged."), "success");
  }, { busyLabel: "Saving…" });
  restoreFocus(focusKey, byId("library-heading"));
}

function updateCachedRecommendation(workId, state) {
  if (!currentRecommendations) return;
  for (const recommendation of [currentRecommendations.top, ...(currentRecommendations.contenders || []), currentRecommendations.opposite]) {
    if (recommendation?.work.id === workId) recommendation.state = state;
  }
}

async function changeWorkState(button) {
  const { workId, state } = button.dataset;
  const focusKey = captureFocus();
  await runAction(button, async () => {
    const result = await engine.setWorkState(workId, state);
    updateCachedRecommendation(workId, state);
    if (currentRecommendations) renderRecommendations(currentRecommendations);
    await loadLibrary(libraryPage);
    if (openWorkId === workId) await renderWorkDetail(workId);
    showNotice(result.message || `${stateLabel(state)} updated. You can restore this game individually at any time.`, "success");
  }, { busyLabel: "Saving…" });
  restoreFocus(focusKey, byId("library-heading"));
}

function workUrl(id) {
  const url = new URL(window.location.href);
  url.searchParams.set("work", id);
  return url;
}

function closeWorkFromUrl() {
  if (history.state?.rnrWork) {
    history.back();
  } else {
    const url = new URL(window.location.href);
    url.searchParams.delete("work");
    history.replaceState(null, "", `${url.pathname}${url.search}${url.hash}`);
    byId("work-dialog").close();
  }
}

async function renderWorkDetail(workId) {
  const dialog = byId("work-dialog");
  const content = byId("work-dialog-content");
  const result = await engine.getWork(workId);
  if (openWorkId !== workId) return;
  const { work } = result;
  const state = result.state || "active";
  replaceChildren(content,
    gameArt(work, platforms),
    element("p", { class: "eyebrow", text: "Catalogue detail" }),
    element("h2", { id: "work-dialog-title", text: work.title }),
    element("p", { class: "detail-meta", text: releaseText(work, platforms) }),
    element("span", { class: "status-badge", dataset: { state }, text: stateLabel(state) }),
    element("div", { class: "detail-section" }, [element("h3", { text: "What it is" }), element("p", { text: work.description })]),
    element("div", { class: "detail-section" }, [element("h3", { text: "Session fit" }), element("p", { text: work.session_fit?.note }), element("p", { text: `${humanize(work.session_fit?.session)} · ${humanize(work.session_fit?.handheld_fit)} handheld fit · ${humanize(work.session_fit?.interruption_tolerance)} interruption tolerance` })]),
    element("div", { class: "detail-section" }, [element("h3", { text: "Mechanics" }), element("ul", {}, (work.mechanics || []).map((mechanic) => element("li", { text: humanize(mechanic) })))]),
    element("div", { class: "detail-section" }, [element("h3", { text: "Original releases" }), element("ul", {}, (work.releases || []).map((release) => element("li", { text: `${release.year} · ${platforms[release.platform]?.name || release.platform} · ${release.title}` })))]),
    element("div", { class: "button-row dialog__actions" }, [
      element("button", { class: "button button--quiet", type: "button", dataset: { action: "close-work" }, text: "Close details" }),
      ...stateButtons(work.id, state),
    ]),
  );
  dialog.querySelector("[data-action='close-work']")?.focus({ preventScroll: true });
}

async function syncWorkFromUrl() {
  const id = new URL(window.location.href).searchParams.get("work");
  const dialog = byId("work-dialog");
  if (!id) {
    openWorkId = null;
    if (dialog.open) dialog.close();
    return;
  }
  if (id === openWorkId && dialog.open) return;
  openWorkId = id;
  replaceChildren(byId("work-dialog-content"), element("h2", { id: "work-dialog-title", text: "Loading game details…" }), element("p", { text: "Reading the prepared catalogue." }));
  if (!dialog.open) dialog.showModal();
  try {
    await renderWorkDetail(id);
  } catch (error) {
    if (openWorkId !== id) return;
    replaceChildren(byId("work-dialog-content"),
      element("h2", { id: "work-dialog-title", text: "Game details unavailable" }),
      element("p", { class: "dialog__copy", text: error.message }),
      element("div", { class: "button-row dialog__actions" }, [
        element("button", { class: "button", type: "button", dataset: { action: "retry-work", workId: id }, text: "Retry details" }),
        element("button", { class: "button button--primary", type: "button", dataset: { action: "close-work" }, text: "Close" }),
      ]),
    );
  }
}

function setScope(nextScope, focus = false) {
  scope = nextScope;
  sessionAvoid.clear();
  const tabs = [...document.querySelectorAll("[data-scope]")];
  for (const tab of tabs) {
    const selected = tab.dataset.scope === scope;
    tab.setAttribute("aria-selected", String(selected));
    tab.tabIndex = selected ? 0 : -1;
    if (selected) {
      byId("recommendations").setAttribute("aria-labelledby", tab.id);
      if (focus) tab.focus();
    }
  }
  loadRecommendations();
}

function bindEvents() {
  byId("pick-form").addEventListener("submit", (event) => {
    event.preventDefault();
    sessionAvoid.clear();
    runAction(event.submitter, () => loadRecommendations(), { busyLabel: "Dealing…" });
  });

  document.querySelector("[role='tablist']").addEventListener("click", (event) => {
    const tab = event.target.closest("[data-scope]");
    if (tab && tab.dataset.scope !== scope) setScope(tab.dataset.scope);
  });

  document.querySelector("[role='tablist']").addEventListener("keydown", (event) => {
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    const tabs = [...document.querySelectorAll("[data-scope]")];
    const current = tabs.findIndex((tab) => tab.dataset.scope === scope);
    const next = event.key === "Home" ? 0 : event.key === "End" ? tabs.length - 1 : (current + (event.key === "ArrowRight" ? 1 : -1) + tabs.length) % tabs.length;
    setScope(tabs[next].dataset.scope, true);
  });

  byId("library-form").addEventListener("submit", (event) => {
    event.preventDefault();
    runAction(event.submitter, () => loadLibrary(1), { busyLabel: "Searching…" });
  });

  document.addEventListener("click", (event) => {
    const link = event.target.closest("[data-work-link]");
    if (link && event.button === 0 && !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey) {
      event.preventDefault();
      history.pushState({ rnrWork: true }, "", workUrl(link.dataset.workLink));
      syncWorkFromUrl();
      return;
    }
    const button = event.target.closest("button[data-action]");
    if (!button) return;
    const action = button.dataset.action;
    if (action === "another") {
      const top = currentRecommendations?.top?.work.id;
      if (top) sessionAvoid.add(top);
      runAction(button, () => loadRecommendations("another"), { busyLabel: "Shuffling…" });
    } else if (action === "set-state") changeWorkState(button);
    else if (action === "toggle-owned") changeOwnedElsewhere(button);
    else if (action === "library-previous") runAction(button, () => loadLibrary(libraryPage - 1), { busyLabel: "Loading…" });
    else if (action === "library-next") runAction(button, () => loadLibrary(libraryPage + 1), { busyLabel: "Loading…" });
    else if (action === "retry-recommendations") runAction(button, () => loadRecommendations(), { busyLabel: "Retrying…" });
    else if (action === "retry-taste") runAction(button, loadTaste, { busyLabel: "Retrying…" });
    else if (action === "library-retry") runAction(button, () => loadLibrary(libraryPage), { busyLabel: "Retrying…" });
    else if (action === "retry-work") runAction(button, () => renderWorkDetail(button.dataset.workId), { busyLabel: "Retrying…" });
    else if (action === "close-work") closeWorkFromUrl();
  });

  byId("work-dialog").addEventListener("cancel", (event) => {
    event.preventDefault();
    closeWorkFromUrl();
  });
  window.addEventListener("popstate", syncWorkFromUrl);
}

async function mountPlay(engineClient, health) {
  engine = engineClient;
  const platformEntries = await engine.getPlatforms();
  platforms = Object.fromEntries(platformEntries.map((platform) => [platform.id, platform]));
  addPlatformOptions(byId("pick-platform"), platformEntries, "Any retro platform");
  addPlatformOptions(byId("library-platform"), platformEntries, "All platforms");
  byId("evidence-chip").textContent = health.synthetic_demo ? "Public synthetic demo" : "Local evidence";
  bindEvents();
  await Promise.all([loadRecommendations(), loadTaste(), loadLibrary(1)]);
  await syncWorkFromUrl();
  announce("Play is ready. Daily recommendations, taste profile and library loaded.");
}

startApp(mountPlay);
