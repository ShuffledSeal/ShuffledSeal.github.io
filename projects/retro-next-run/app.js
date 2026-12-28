import { createEngine } from "./engine.js";
import { byId, confirmDialog, element, friendlyError, replaceChildren, runAction } from "./ui.js";

const RETRO_PREFIX = "retro-next-run.";

function retroKeys(storage) {
  const keys = [];
  for (let index = 0; index < storage.length; index += 1) {
    const key = storage.key(index);
    if (key?.startsWith(RETRO_PREFIX)) keys.push(key);
  }
  return keys;
}

function bindDeleteLocalData(engine) {
  const button = byId("delete-local-data");
  if (!button) return;
  button.addEventListener("click", async () => {
    const confirmed = await confirmDialog({
      title: "Delete local Retro data?",
      body: [
        "This permanently deletes the imported library and its locally stored filenames/relative paths, preferences, completed/shortlist/dismissed states, tiers, history and this tab’s Retro scope.",
        "Only retro-next-run.* local and session keys are removed. Roguelite and unrelated storage are not touched.",
      ],
      confirmLabel: "Delete local Retro data",
      danger: true,
    });
    if (!confirmed) return;
    await runAction(button, async () => {
      await engine.deleteAllLocalData();
      for (const key of retroKeys(window.sessionStorage)) window.sessionStorage.removeItem(key);
      if (retroKeys(window.localStorage).length || retroKeys(window.sessionStorage).length) {
        throw new Error("Some Retro browser keys could not be deleted. Check browser storage permissions and try again.");
      }
      window.location.reload();
    }, { busyLabel: "Deleting…" });
  });
}

/** Shared robust bootstrap. Page modules attach event delegation once on success. */
export function startApp(mount) {
  const boot = byId("boot-status");
  const main = byId("main");
  const retry = byId("retry-engine");
  let starting = false;

  async function start() {
    if (starting) return;
    starting = true;
    retry.disabled = true;
    retry.hidden = true;
    boot.dataset.state = "loading";
    replaceChildren(boot, element("div", { class: "boot-card", role: "status" }, [
      element("span", { class: "loader", "aria-hidden": "true" }),
      element("div", {}, [
        element("strong", { text: "Warming up the local engine" }),
        element("p", { text: "Loading the public retro catalogue. No account or network service is used for your library." }),
      ]),
    ]));

    try {
      const engine = await createEngine();
      const health = await engine.health();
      await mount(engine, health);
      bindDeleteLocalData(engine);
      boot.hidden = true;
      main.hidden = false;
      main.removeAttribute("aria-busy");
      document.documentElement.dataset.engine = "ready";
    } catch (error) {
      main.hidden = true;
      boot.dataset.state = "error";
      const panel = element("div", { class: "boot-card boot-card--error" }, [
        element("span", { class: "boot-card__code", text: "ENGINE / OFFLINE" }),
        element("h1", { text: "The pocket engine did not start" }),
        element("p", { text: friendlyError(error) }),
        element("p", { class: "muted", text: "No recommendation, import or tier data was changed. Check that the versioned Rust/WASM assets were deployed together, then retry." }),
      ]);
      replaceChildren(boot, panel);
      boot.hidden = false;
      retry.hidden = false;
      boot.append(retry);
      document.documentElement.dataset.engine = "error";
    } finally {
      retry.disabled = false;
      starting = false;
    }
  }

  window.addEventListener("storage", (event) => {
    if (event.key?.startsWith(RETRO_PREFIX) && event.newValue === null) {
      for (const key of retroKeys(window.sessionStorage)) window.sessionStorage.removeItem(key);
    }
  });
  retry.addEventListener("click", start);
  start();
}

export function renderHealth(target, health, evaluation) {
  const checks = evaluation?.checks || [];
  const rows = [
    ["Engine", `API v${health.api_version} · ${health.engine_version || "version reported by shim"}`],
    ["Catalogue", `${health.catalogue_revision || "unknown"} · ${health.work_count ?? "unknown"} works`],
    ["Input", health.preference_baseline ? "Saved local preference anchors" : health.synthetic_demo ? "Public synthetic demo" : "Neutral cold start or local imported evidence"],
    ["Persistence", health.storage_available === false ? "Unavailable; changes may not survive reload" : "Namespaced local storage"],
  ];
  const list = element("dl", { class: "health-list" }, rows.flatMap(([term, value]) => [
    element("dt", { text: term }), element("dd", { text: value }),
  ]));
  const checkList = element("ul", { class: "check-list" }, checks.map((check) =>
    element("li", { dataset: { result: check.passed ? "pass" : "fail" } }, [
      element("strong", { text: check.passed ? "PASS · " : "FAIL · " }),
      element("span", { text: `${check.name}: ${check.detail}` }),
    ])));
  let evaluationView;
  if (evaluation && Array.isArray(evaluation.variants)) {
    // Native Rust EvaluationReport: present metrics without inventing a verdict.
    evaluationView = element("div", {}, [
      element("h3", { text: "Synthetic evaluation complete" }),
      element("p", { class: "muted", text: `${evaluation.fixture_version} · ${evaluation.profiles} profiles · ${evaluation.candidate_works} candidate works. ${evaluation.fixture_notice}` }),
      ...evaluation.variants.map((variant) => {
        const metrics = element("dl", { class: "health-list" }, Object.entries(variant.metrics).flatMap(([name, value]) => [
          element("dt", { text: name.replaceAll("_", " ") }),
          element("dd", { text: typeof value === "number" ? value.toFixed(4) : String(value) }),
        ]));
        return element("details", { class: "format-guide" }, [
          element("summary", { text: `${variant.variant} · ${variant.queries.length} queries` }),
          metrics,
        ]);
      }),
    ]);
  } else if (evaluation) {
    evaluationView = element("div", {}, [
      element("h3", { text: evaluation.ok ? "Self-check passed" : "Self-check needs attention" }),
      checkList,
    ]);
  } else {
    evaluationView = element("p", { class: "muted", text: "Run the engine self-check to validate deterministic fixtures and local adapter health." });
  }
  replaceChildren(target, list, evaluationView);
}
