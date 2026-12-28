import {loadGuide, gameArt, picLink, details, rating, platformLabels, shortPlatform, human, requirementBadge} from "./gallery.js";
import {workLink} from "./ui.js";
import { startApp } from "./app.js";
import { readLocalFile } from "./engine.js";
import {
  announce, byId, captureFocus, confirmDialog, downloadJson, element,
  emptyState, releaseText, replaceChildren, restoreFocus, runAction, showNotice,
} from "./ui.js";

const POOL_PAGE_SIZE = 24;
let engine;
let platforms = {};
let board;
let poolItems = [];
let poolTotal = 0;
let poolNextOffset = null;
let poolSequence = 0;
let pendingRestoreId = null;

function addPlatforms(entries) {
  byId("tier-platform").replaceChildren(new Option("All platforms", ""), ...entries.map((platform) => new Option(platformLabels[platform.id], platform.id)));
  platforms = Object.fromEntries(entries.map((platform) => [platform.id, platform]));
}

function poolRequest(offset = 0) {
  return {
    source: byId("tier-source").value,
    query: byId("tier-search").value.trim(),
    platform: byId("tier-platform").value || null,
    offset,
    limit: POOL_PAGE_SIZE,
  };
}

function renderBoard(nextBoard) {
  board = nextBoard;
  const total = board.tiers.reduce((sum, tier) => sum + tier.items.length, 0);
  byId("tier-count").textContent = `${total} ranked`;
  byId("tier-undo").disabled = !board.can_undo;
  byId("tier-redo").disabled = !board.can_redo;
  const columns = board.tiers.map((tier) => {
    const items = tier.items.length ? tier.items.map((work, index) => {
      const currentTier = tier.id;
      const title = work.title;
      return element("li", { class: "tier-item", draggable: "true", dataset: { workId: work.id } }, [
        element("button", { type: "button", class: "ranked", title: "Change tier · "+title, dataset: { action: "rank", workId: work.id, currentTier, focusKey: "tier-"+work.id+"-change" } },[
          gameArt(work),element("strong",{text:title})
        ]),
        element("div", { class: "tier-item__actions" }, [
          ...["earlier","later"].map((direction,i)=>element("button", {type:"button",
            disabled:i===0?index===0:index===tier.items.length-1,
            dataset:{action:"tier-move",workId:work.id,direction,focusKey:"tier-"+work.id+"-"+direction},
            "aria-label":"Move "+title+" "+direction+" in "+tier.id, text:i===0?"←":"→"})),
          element("button", {type:"button",dataset:{action:"unrank",workId:work.id,focusKey:"tier-"+work.id+"-unrank"}, "aria-label":"Unrank "+title,title:"Unrank",text:"×"})
        ])
      ]);
    }) : element("li", { class: "tier-empty", text:"Drag here" });
    return element("section",{class:"tier-column",dataset:{tier:tier.id},"aria-label":tier.label},[
      element("h3",{class:"tier-letter",title:tier.label},[tier.id,element("small",{text:tier.label.split(" · ")[1]})]),
      element("ol",{class:"tier-items"},items)
    ]);
  });
  replaceChildren(byId("tiers-board"), columns);
  byId("tiers-board").setAttribute("aria-busy", "false");
}

async function loadBoard() {
  byId("tiers-board").setAttribute("aria-busy", "true");
  try {
    renderBoard(await engine.getTierBoard());
  } catch (error) {
    byId("tiers-board").setAttribute("aria-busy", "false");
    replaceChildren(byId("tiers-board"), emptyState("Tier board unavailable", error.message), element("button", { class: "button", type: "button", dataset: { action: "retry-board" }, text: "Retry board" }));
    showNotice(error.message, "error");
  }
}

function poolCard(work) {
  const r=work.releases.find(r=>r.platform===byId("tier-platform").value)||work.releases[0];
  return element("article",{class:"pool-card",draggable:"true",dataset:{workId:work.id}},[
    element("div",{class:"art-top"},[picLink(work),element("span",{class:"system-badge",text:shortPlatform(r.platform)})]),
    element("div",{class:"card-info"},[
      element("div",{class:"card-data"},[r.year+" · "+human(work.genres[0]),rating(work)]),
      element("h3",{},workLink(work.id,work.title)),requirementBadge(work),
      element("button",{class:"button button--small",type:"button",dataset:{action:"rank",workId:work.id,focusKey:"pool-"+work.id+"-rank"},"aria-label":"Rank "+work.title,text:"Rank +"})
    ])
  ]);
}

async function loadPool({ append = false } = {}) {
  const sequence = ++poolSequence;
  const offset = append ? poolItems.length : 0;
  const target = byId("tier-pool");
  target.setAttribute("aria-busy", "true");
  byId("tier-more").disabled = true;
  try {
    const result = await engine.getTierPool(poolRequest(offset));
    if (sequence !== poolSequence) return;
    poolItems = append ? [...poolItems, ...result.items] : result.items;
    poolTotal = result.total;
    poolNextOffset = result.next_offset;
    replaceChildren(target, poolItems.length ? poolItems.map(poolCard) : emptyState(
      byId("tier-source").value === "device" ? "No unranked games on device" : "No unranked games match",
      byId("tier-source").value === "device" ? "Update retro-library.csv on Play, broaden the filters, or unrank a work. Filename matches remain unverified." : "Try a shorter title search or all platforms. Ranked works intentionally leave this pool.",
    ));
    byId("tier-pool-summary").textContent = `${poolTotal.toLocaleString()} games available`;
    byId("tier-pool-position").textContent = poolItems.length ? `Showing ${poolItems.length} of ${poolTotal}` : "0 shown";
    byId("tier-more").hidden = poolNextOffset === null || poolNextOffset === undefined;
    byId("tier-more").disabled = poolNextOffset === null || poolNextOffset === undefined;
    target.setAttribute("aria-busy", "false");
  } catch (error) {
    if (sequence !== poolSequence) return;
    target.setAttribute("aria-busy", "false");
    replaceChildren(target, emptyState("Pool could not be loaded", error.message), element("button", { class: "button", type: "button", dataset: { action: "retry-pool" }, text: "Retry pool" }));
    byId("tier-more").hidden = true;
    showNotice(error.message, "error");
  }
}

async function applyTierResult(result, { focusKey, reloadPool = true } = {}) {
  renderBoard(result.board);
  if (reloadPool) await loadPool();
  showNotice(result.message || "Tier board updated.", "success");
  restoreFocus(focusKey, byId("board-heading"));
}

function openRankDialog(workId, currentTier) {
  const work = [...poolItems, ...(board?.tiers || []).flatMap((tier) => tier.items)].find((item) => item.id === workId);
  if (!work) {
    showNotice("That work is no longer in this projection. Refresh the pool and try again.", "error");
    return;
  }
  byId("rank-image").replaceChildren(gameArt(work,"cover",true));
  byId("rank-work-id").value = work.id;
  byId("rank-dialog-title").textContent = currentTier ? `Change tier: ${work.title}` : `Rank: ${work.title}`;
  byId("rank-dialog-description").textContent = `${releaseText(work, platforms)}. ${work.description}`;
  const options = board.tiers.map((tier) => element("label", { class: "radio-option" }, [
    element("input", { type: "radio", name: "tier_id", value: tier.id, required: true, checked: tier.id === currentTier }),
    element("span", { text: tier.id }),
  ]));
  const fieldset = byId("rank-tier-options");
  fieldset.replaceChildren(element("legend", { text: "Choose a tier" }), ...options);
  byId("rank-dialog").showModal();
  const checked = fieldset.querySelector("input:checked") || fieldset.querySelector("input");
  checked?.focus();
}

async function rankFromForm(form, submitter) {
  const workId = byId("rank-work-id").value;
  const tierId = new FormData(form).get("tier_id");
  if (!tierId) return;
  await runAction(submitter, async () => {
    const result = await engine.tierAction({ type: "rank", work_id: workId, tier_id: tierId });
    byId("rank-dialog").close();
    await applyTierResult(result, { focusKey: `tier-${workId}-change` });
  }, { busyLabel: "Placing…" });
}

async function previewTierRestore(form, submitter) {
  const file = byId("tier-restore-file").files[0];
  await runAction(submitter, async () => {
    const json = await readLocalFile(file, { maxBytes: 5 * 1024 * 1024 });
    const preview = await engine.previewTierImport(json);
    pendingRestoreId = preview.preview_id;
    const summary = preview.summary || {};
    const target = byId("tier-restore-preview");
    const errors = preview.errors || [];
    const warnings = preview.warnings || [];
    replaceChildren(target,
      element("p", { class: "dialog__copy", text: preview.valid ? `Backup is valid. It will replace the current board with ${summary.ranked ?? 0} ranked retro works.` : "This backup cannot be restored. Your current board is unchanged." }),
      element("ul", { class: "check-list" }, Object.entries(summary.by_tier || {}).map(([tier, count]) => element("li", { text: `Tier ${tier}: ${count} works` }))),
      warnings.length ? element("ul", { class: "warning-list" }, warnings.map((warning) => element("li", { text: warning }))) : null,
      errors.length ? element("ul", { class: "warning-list" }, errors.map((error) => element("li", { text: error }))) : null,
      element("p", { class: "small muted", text: "Restore replaces rather than merges. Unknown, modern or out-of-catalogue IDs are rejected by the engine." }),
    );
    document.querySelector("[data-action='commit-tier-restore']").disabled = !preview.valid;
    byId("tier-restore-dialog").showModal();
  }, { busyLabel: "Validating…" });
}

function bindEvents() {
  let timer,dragId=null;
  byId("tier-search").addEventListener("input",()=>{clearTimeout(timer);timer=setTimeout(()=>loadPool(),160);});
  for(const id of ["tier-platform","tier-source"]) byId(id).addEventListener("change",()=>loadPool());
  const clear=()=>document.querySelectorAll(".dragover").forEach(el=>el.classList.remove("dragover"));
  document.addEventListener("dragstart",event=>{
    const tile=event.target.closest(".pool-card,.tier-item");
    if(!tile)return;
    dragId=tile.dataset.workId;
    event.dataTransfer.setData("text/plain",dragId);
    event.dataTransfer.effectAllowed="move";
  });
  document.addEventListener("dragend",()=>{dragId=null;clear();});
  byId("tiers-board").addEventListener("dragover",event=>{
    const target=event.target.closest("[data-tier]");
    if(!dragId||!target)return;
    event.preventDefault();clear();target.classList.add("dragover");
  });
  byId("tiers-board").addEventListener("drop",async event=>{
    const target=event.target.closest("[data-tier]");
    if(!dragId||!target)return;
    event.preventDefault();
    const id=dragId;dragId=null;clear();
    try{await applyTierResult(await engine.tierAction({type:"rank",work_id:id,tier_id:target.dataset.tier}),{});}
    catch(err){showNotice(err.message,"error");}
  });
  byId("tier-filter-form").addEventListener("submit", (event) => {
    event.preventDefault();
    clearTimeout(timer);
    runAction(event.submitter, () => loadPool(), { busyLabel: "Filtering…" });
  });
  byId("rank-form").addEventListener("submit", (event) => {
    event.preventDefault();
    rankFromForm(event.currentTarget, event.submitter);
  });
  byId("tier-restore-form").addEventListener("submit", (event) => {
    event.preventDefault();
    previewTierRestore(event.currentTarget, event.submitter);
  });

  document.addEventListener("click", async (event) => {
    const button = event.target.closest("button[data-action]");
    if (!button) return;
    const { action, workId, direction } = button.dataset;
    if (action === "rank") openRankDialog(workId, button.dataset.currentTier);
    else if (action === "tier-move") {
      const focusKey = captureFocus();
      await runAction(button, async () => {
        const result = await engine.tierAction({ type: "move", work_id: workId, direction });
        await applyTierResult(result, { focusKey, reloadPool: false });
      }, { busyLabel: "Moving…" });
    } else if (action === "unrank") {
      await runAction(button, async () => {
        const result = await engine.tierAction({ type: "unrank", work_id: workId });
        await applyTierResult(result, { focusKey: `pool-${workId}-rank` });
      }, { busyLabel: "Unranking…" });
    } else if (action === "undo" || action === "redo") {
      const focusKey = captureFocus();
      await runAction(button, async () => {
        const result = await engine.tierAction({ type: action });
        await applyTierResult(result, { focusKey });
      }, { busyLabel: action === "undo" ? "Undoing…" : "Redoing…" });
    } else if (action === "more-pool") runAction(button, () => loadPool({ append: true }), { busyLabel: "Loading…" });
    else if (action === "retry-board") runAction(button, loadBoard, { busyLabel: "Retrying…" });
    else if (action === "retry-pool") runAction(button, () => loadPool(), { busyLabel: "Retrying…" });
    else if (action === "export-tiers") {
      await runAction(button, async () => {
        downloadJson(await engine.exportTiers());
        showNotice("Retro Tiers backup prepared. The JSON download contains only canonical retro work IDs and tier positions.", "success");
      }, { busyLabel: "Exporting…" });
    } else if (action === "clear-tiers") {
      const confirmed = await confirmDialog({ title: "Clear the retro tier board?", body: "This removes every ranking but leaves imports and recommendation states untouched. Undo remains available after clearing.", confirmLabel: "Clear board", danger: true });
      if (confirmed) await runAction(button, async () => {
        const result = await engine.tierAction({ type: "clear" });
        await applyTierResult(result, { focusKey: "tier-filter-submit" });
      }, { busyLabel: "Clearing…" });
    } else if (action === "close-rank") byId("rank-dialog").close();
    else if (action === "close-tier-restore") { pendingRestoreId = null; byId("tier-restore-dialog").close(); }
    else if (action === "commit-tier-restore") {
      if (!pendingRestoreId) return;
      await runAction(button, async () => {
        const result = await engine.commitTierImport(pendingRestoreId);
        pendingRestoreId = null;
        byId("tier-restore-dialog").close();
        byId("tier-restore-form").reset();
        await applyTierResult(result, { focusKey: "tier-restore-file" });
      }, { busyLabel: "Restoring…" });
    }
  });

  window.addEventListener("storage", (event) => {
    if (event.key !== "retro-next-run.recommendations.v1") return;
    if (event.newValue === null) { window.location.reload(); return; }
    Promise.all([loadBoard(), loadPool()]).catch((error) => showNotice("Local data changed in another tab; reload to synchronise. "+error.message, "error"));
  });

  document.addEventListener("keydown", (event) => {
    if (document.querySelector("dialog[open]") || event.target.matches("input, select, textarea")) return;
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "z") {
      event.preventDefault();
      const action = event.shiftKey ? "redo" : "undo";
      const button = byId(`tier-${action}`);
      if (!button.disabled) button.click();
    }
  });
}

async function mountTiers(engineClient, health) {
  engine = engineClient;
  await loadGuide();
  const saved=await engine.getLibrary({query:"",platform:null,collection:"shortlist",page:1,page_size:1});
  byId("short-count").textContent=saved.total;
  if (health.device_loaded) byId("tier-source").value = "device";
  addPlatforms(await engine.getPlatforms());
  bindEvents();
  await Promise.all([loadBoard(), loadPool()]);
  announce("Retro Tiers is ready. The board and unranked retro pool are loaded.");
}

startApp(mountTiers);
