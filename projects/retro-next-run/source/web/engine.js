/*
 * Retro Next Run browser ↔ engine adapter, API version 3.
 *
 * Production always loads the Rust/WASM JS shim at:
 *   ./assets/engine/retro_engine_v3.js
 *
 * The shim must export `createEngine(host)` and return a long-lived, prepared
 * engine implementing EngineClient's methods. See web/ENGINE_CONTRACT.md for
 * exact request/response shapes. There is deliberately no production mock or
 * JavaScript recommendation/import/ranking fallback.
 */

export const ENGINE_API_VERSION = 3;
export const STORAGE_NAMESPACE = "retro-next-run.";
const ENGINE_MODULE = "./assets/engine/retro_engine_v3.js";
const ASSET_URLS = Object.freeze({
  catalogue: "./assets/data/retro-catalogue.json",
  demo: "./assets/data/demo.json",
  baseline: "./assets/data/preference-baseline.json",
});

function localDayKey() {
  const date = new Date();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${date.getFullYear()}-${month}-${day}`;
}

/** The only browser localStorage adapter. All keys are retro-next-run.*. */
export function createStorageAdapter(storage = window.localStorage) {
  return Object.freeze({
    namespace: STORAGE_NAMESPACE,
    getItem(key) {
      return storage.getItem(`${STORAGE_NAMESPACE}${key}`);
    },
    setItem(key, value) {
      storage.setItem(`${STORAGE_NAMESPACE}${key}`, String(value));
    },
    removeItem(key) {
      storage.removeItem(`${STORAGE_NAMESPACE}${key}`);
    },
    keys() {
      const keys = [];
      for (let index = 0; index < storage.length; index += 1) {
        const key = storage.key(index);
        if (key?.startsWith(STORAGE_NAMESPACE)) keys.push(key.slice(STORAGE_NAMESPACE.length));
      }
      return keys.sort();
    },
  });
}

export const editions = [];
async function readPublicAsset(name, signal) {
  const url = ASSET_URLS[name];
  if (!url) throw new Error(`Unknown public asset: ${name}`);
  const target = new URL(url, document.baseURI);
  if (target.origin !== window.location.origin) throw new Error("Retro assets must be same-origin.");
  const response = await fetch(target, { signal, credentials: "same-origin", referrerPolicy: "no-referrer" });
  if (!response.ok) {
    throw new Error(`Could not load ${name} (${response.status} ${response.statusText}).`);
  }
  const text = await response.text();
  // Compilations are readable in the guide but excluded from the engine’s game pool.
  if (name === "catalogue") {
    const { works } = JSON.parse(text);
    editions.splice(0, editions.length, ...works.filter(w => w.kind === "compilation"));
  }
  return text;
}

/** Local File adapters. Import parsing and UTF-8 validation belong to Rust. */
function checkedLocalFile(file, maxBytes) {
  if (!(file instanceof File)) throw new Error("Choose a local file first.");
  if (file.size === 0) throw new Error(`${file.name} is empty.`);
  if (file.size > maxBytes) {
    throw new Error(`${file.name} is larger than ${Math.round(maxBytes / 1024 / 1024)} MB. Choose the CSV or scanner JSON file, not an archive or ROM.`);
  }
  return file;
}

export async function readLocalFile(file, { maxBytes = 25 * 1024 * 1024 } = {}) {
  return checkedLocalFile(file, maxBytes).text();
}

export async function readLocalFileBytes(file, { maxBytes = 25 * 1024 * 1024 } = {}) {
  return new Uint8Array(await checkedLocalFile(file, maxBytes).arrayBuffer());
}

class EngineClient {
  #native;

  constructor(native) {
    this.#native = native;
  }

  #call(method, ...args) {
    const fn = this.#native?.[method];
    if (typeof fn !== "function") {
      throw new Error(`Engine API v${ENGINE_API_VERSION} is missing ${method}(). Update the Rust/WASM shim and reload.`);
    }
    return Promise.resolve(fn.apply(this.#native, args));
  }

  health() { return this.#call("health"); }
  evaluate() { return this.#call("evaluate"); }
  reloadCatalogue() { return this.#call("reloadCatalogue"); }

  getPlatforms() { return this.#call("getPlatforms"); }
  getWork(workId) { return this.#call("getWork", workId); }
  getTasteProfile() { return this.#call("getTasteProfile"); }
  getRecommendations(request) { return this.#call("getRecommendations", request); }
  getLibrary(request) { return this.#call("getLibrary", request); }
  setWorkState(workId, state) { return this.#call("setWorkState", workId, state); }
  setOwnedElsewhere(workId, value) { return this.#call("setOwnedElsewhere", workId, value); }

  getTierBoard() { return this.#call("getTierBoard"); }
  getTierPool(request) { return this.#call("getTierPool", request); }
  tierAction(action) { return this.#call("tierAction", action); }
  previewTierImport(json) { return this.#call("previewTierImport", json); }
  commitTierImport(previewId) { return this.#call("commitTierImport", previewId); }
  exportTiers() { return this.#call("exportTiers"); }

  previewSteamImport(input) { return this.#call("previewSteamImport", input); }
  previewDeviceImport(input) { return this.#call("previewDeviceImport", input); }
  importDevice(input) { return this.#call("importDevice", input); }
  repairLibrary() { return this.#call("repairLibrary"); }
  commitImport(previewId) { return this.#call("commitImport", previewId); }
  getImportHistory() { return this.#call("getImportHistory"); }

  exportLocalData() { return this.#call("exportLocalData"); }
  resetRecommendations() { return this.#call("resetRecommendations"); }
  deleteAllLocalData() { return this.#call("deleteAllLocalData"); }
}

/**
 * Bootstrap exactly one current, versioned production engine. `createEngine`
 * prepares the catalogue before resolving; callers retain it for the page life.
 */
export async function createEngine({ signal } = {}) {
  let module;
  try {
    module = await import(ENGINE_MODULE);
  } catch (error) {
    throw new Error(`The Rust/WASM engine could not be started. Expected ${ENGINE_MODULE}. ${error.message}`, { cause: error });
  }

  if (module.ENGINE_API_VERSION !== ENGINE_API_VERSION || typeof module.createEngine !== "function") {
    throw new Error(`Engine module version mismatch. This UI requires ENGINE_API_VERSION=${ENGINE_API_VERSION} and createEngine(host).`);
  }

  const host = Object.freeze({
    apiVersion: ENGINE_API_VERSION,
    assets: Object.freeze({ read: (name) => readPublicAsset(name, signal) }),
    storage: createStorageAdapter(),
    clock: Object.freeze({ dayKey: localDayKey }),
  });

  const native = await module.createEngine(host);
  const client = new EngineClient(native);
  const health = await client.health();
  if (Number(health.api_version) !== ENGINE_API_VERSION || health.catalogue_ready !== true) {
    throw new Error("The engine returned an incompatible API version or an unprepared catalogue.");
  }
  return client;
}
