export const byId = (id) => document.getElementById(id);

export function element(tag, options = {}, children = []) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(options)) {
    if (value === undefined || value === null || value === false) continue;
    if (key === "class") node.className = value;
    else if (key === "text") node.textContent = value;
    else if (key === "dataset") Object.assign(node.dataset, value);
    else if (["value", "checked", "selected", "disabled"].includes(key)) node[key] = value;
    else if (value === true) node.setAttribute(key, "");
    else node.setAttribute(key, String(value));
  }
  const list = Array.isArray(children) ? children.flat(Infinity) : [children];
  for (const child of list) {
    if (child === undefined || child === null || child === false) continue;
    node.append(child instanceof Node ? child : document.createTextNode(String(child)));
  }
  return node;
}

export function replaceChildren(target, ...children) {
  target.replaceChildren(...children.flat(Infinity).filter(Boolean));
}

export function announce(message) {
  const region = byId("live-region");
  if (!region) return;
  region.textContent = "";
  window.setTimeout(() => { region.textContent = message; }, 30);
}

let timer;
export function showNotice(message, tone = "info") {
  const region = byId("action-notice");
  if (!region) return;
  region.textContent = message;
  region.dataset.tone = tone;
  region.hidden = false;
  clearTimeout(timer);
  timer = setTimeout(clearNotice, tone === "error" ? 7000 : 3500);
  announce(message);
}

export function clearNotice() {
  const region = byId("action-notice");
  if (region) region.hidden = true;
}

export function friendlyError(error) {
  if (error?.name === "AbortError") return "The operation was cancelled. Your previous local data is unchanged.";
  return error?.message || "Something went wrong. Your previous local data is unchanged; try again.";
}

export async function runAction(button, action, { busyLabel = "Working…" } = {}) {
  if (!button || button.disabled) return;
  const oldLabel = [...button.childNodes];
  button.disabled = true;
  button.setAttribute("aria-busy", "true");
  if (busyLabel) button.textContent = busyLabel;
  clearNotice();
  try {
    return await action();
  } catch (error) {
    showNotice(friendlyError(error), "error");
    return undefined;
  } finally {
    button.disabled = false;
    button.removeAttribute("aria-busy");
    button.replaceChildren(...oldLabel);
  }
}

export function captureFocus() {
  const active = document.activeElement;
  if (!(active instanceof HTMLElement)) return null;
  return active.dataset.focusKey || (active.id ? `#${active.id}` : null);
}

export function restoreFocus(key, fallback) {
  if (!key) return;
  window.requestAnimationFrame(() => {
    const target = key.startsWith("#") ? byId(key.slice(1)) : document.querySelector(`[data-focus-key="${CSS.escape(key)}"]`);
    const destination = target || fallback;
    if (destination instanceof HTMLElement && !destination.disabled) destination.focus({ preventScroll: true });
  });
}

export function platformName(work, platforms) {
  const first = work?.releases?.[0]?.platform;
  return platforms?.[first]?.name || first || "Retro platform";
}

export function releaseText(work, platforms) {
  const releases = work?.releases || [];
  if (!releases.length) return "Release details unavailable";
  return releases.map((release) => `${release.year} · ${platforms?.[release.platform]?.name || release.platform}`).join(" / ");
}

export function stateLabel(state) {
  return ({ active: "In library", shortlist: "Shortlisted", completed: "Completed", dismissed: "Dismissed" })[state] || "In library";
}

export function sessionLabel(minutes) {
  return ({ 0: "Flexible time", 15: "About 15 minutes", 30: "About 30 minutes", 60: "About an hour", 120: "A longer session" })[Number(minutes)] || "Flexible time";
}

export function confirmDialog({ title, body, confirmLabel = "Confirm", danger = false }) {
  return new Promise((resolve) => {
    const dialog = element("dialog", { class: "dialog confirm-dialog", "aria-labelledby": "confirm-title" });
    const form = element("form", { method: "dialog" });
    const heading = element("h2", { id: "confirm-title", text: title });
    const copy = element("div", { class: "dialog__copy" });
    if (Array.isArray(body)) {
      for (const paragraph of body) copy.append(element("p", { text: paragraph }));
    } else copy.append(element("p", { text: body }));
    const cancel = element("button", { class: "button button--quiet", type: "submit", value: "cancel", text: "Cancel" });
    const confirm = element("button", { class: `button ${danger ? "button--danger" : "button--primary"}`, type: "submit", value: "confirm", text: confirmLabel });
    form.append(heading, copy, element("div", { class: "button-row dialog__actions" }, [cancel, confirm]));
    dialog.append(form);
    document.body.append(dialog);
    let settled = false;
    const finish = (value) => {
      if (settled) return;
      settled = true;
      resolve(value);
      dialog.remove();
    };
    dialog.addEventListener("close", () => finish(dialog.returnValue === "confirm"));
    dialog.addEventListener("cancel", () => finish(false));
    dialog.showModal();
    cancel.focus();
  });
}

export function downloadJson(payload) {
  if (!payload || typeof payload.json !== "string") throw new Error("The engine returned no export data.");
  const blob = new Blob([payload.json], { type: "application/json;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const link = element("a", { href: url, download: payload.filename || "retro-next-run-backup.json" });
  document.body.append(link);
  link.click();
  link.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function emptyState(title, body) {
  return element("div", { class: "empty-state" }, [
    element("span", { class: "empty-state__glyph", "aria-hidden": "true", text: "◇" }),
    element("h3", { text: title }),
    element("p", { text: body }),
  ]);
}

export function workLink(workId, label = "Details") {
  const url = new URL("./index.html", document.baseURI);
  url.searchParams.set("work", workId);
  return element("a", {
    class: "text-link",
    href: `${url.pathname.split("/").pop()}${url.search}`,
    dataset: { workLink: workId },
    text: label,
  });
}
