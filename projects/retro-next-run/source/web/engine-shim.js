
/*
 * Production browser adapter. Appended to wasm-bindgen's `retro_engine_v3.js`
 * by tools/build_web.sh so the deployed engine is exactly one JS/WASM pair.
 * Domain work remains in Rust; this file only transports JSON, host assets,
 * local time and one atomic namespaced storage snapshot.
 */
export const ENGINE_API_VERSION = 3;

const RETRO_STORAGE_KEY = "recommendations.v1";
const RETRO_STORAGE_NAMESPACE = "retro-next-run.";

function retroParse(json) {
  return JSON.parse(json);
}

function retroError(error, fallback) {
  if (error instanceof Error) return error;
  return new Error(typeof error === "string" && error ? error : fallback);
}

export async function createEngine(host) {
  if (!host || host.apiVersion !== ENGINE_API_VERSION) {
    throw new Error("Retro Next Run requires host API version 3.");
  }
  if (host.storage?.namespace !== RETRO_STORAGE_NAMESPACE) {
    throw new Error("Retro Next Run storage must use only the retro-next-run. namespace.");
  }

  await __wbg_init({ module_or_path: new URL("retro_engine_v3_bg.wasm", import.meta.url) });
  const [catalogue, demo, baseline] = await Promise.all([
    host.assets.read("catalogue"),
    host.assets.read("demo"),
    host.assets.read("baseline"),
  ]);
  const raw = new Engine(catalogue);
  raw.load_preference_baseline(baseline);

  let storageError = null;
  let repairSnapshot = null;
  let repairError = null;
  let saved = null;
  try {
    saved = host.storage.getItem(RETRO_STORAGE_KEY);
  } catch (error) {
    storageError = retroError(error, "Browser storage could not be read.");
  }
  if (saved !== null) {
    try {
      raw.restore_local_data(saved);
      // Migrate a first-run synthetic-demo snapshot to the automatic public
      // baseline; never overwrite restored private Steam evidence or device data.
      if (retroParse(raw.health()).synthetic_demo) raw.load_preference_baseline(baseline);
    } catch (error) {
      // Recovery is a bootstrap state, never a fatal startup error. Keep the
      // original bytes untouched and restore every unaffected preference/tier.
      repairSnapshot = saved;
      repairError = retroError(error, "The saved handheld library needs repair.");
      try {
        raw.restore_unaffected_local_data(saved);
      } catch (fallbackError) {
        const migrationMessage = repairError.message;
        const fallbackMessage = retroError(fallbackError, "Unaffected state restore failed.").message;
        repairError = new Error(`${migrationMessage} Unaffected backup state could not be restored (${fallbackMessage}); the original storage is still preserved.`);
      }
    }
  }

  function updateStorageHealth() {
    raw.set_storage_available(storageError === null);
  }

  function backupJson() {
    return retroParse(raw.export_local_data()).json;
  }

  function persist(allowRepair = false) {
    if (repairSnapshot !== null && !allowRepair) {
      // Startup/recovery reads must never overwrite the preserved original.
      updateStorageHealth();
      return;
    }
    try {
      // One key makes a state/device/history/tier replacement atomic in
      // localStorage. The value is the same validated backup format exported
      // to users; pending preview handles are deliberately not serialized.
      host.storage.setItem(RETRO_STORAGE_KEY, backupJson());
      storageError = null;
    } catch (error) {
      storageError = retroError(error, "Browser storage could not save this change.");
    }
    updateStorageHealth();
    if (storageError) throw storageError;
  }

  function read(method, ...args) {
    try {
      return retroParse(raw[method](...args));
    } catch (error) {
      throw retroError(error, `Rust engine operation ${method} failed.`);
    }
  }

  function storedSnapshot() {
    try {
      const value = host.storage.getItem(RETRO_STORAGE_KEY);
      storageError = null;
      updateStorageHealth();
      return value;
    } catch (error) {
      storageError = retroError(error, "Browser storage could not be read before this change.");
      updateStorageHealth();
      throw storageError;
    }
  }

  function restoreSnapshot(snapshot) {
    if (snapshot === null) {
      // Another page may have performed a full deletion. Rehydrate the public
      // demo rather than resurrecting stale private state on the next save.
      raw.delete_all_local_data();
      raw.load_preference_baseline(baseline);
    } else {
      raw.restore_local_data(snapshot);
    }
  }

  function refreshFromStorage() {
    const latest = storedSnapshot();
    if (repairSnapshot !== null) {
      if (latest !== repairSnapshot) {
        throw new Error("Saved recovery data changed in another tab. Reload before repairing; no local data was overwritten.");
      }
      return;
    }
    if (latest !== backupJson()) restoreSnapshot(latest);
  }

  function repairMutation(operation) {
    const original = repairSnapshot;
    if (original === null) throw new Error("No saved library repair is pending.");
    try {
      const result = operation(original);
      // Only a fully validated repair/current CSV is allowed to replace the
      // original backup. A storage failure rolls back to unaffected state.
      persist(true);
      repairSnapshot = null;
      repairError = null;
      updateStorageHealth();
      return result;
    } catch (error) {
      repairError = retroError(error, "Library repair failed; the original saved data is unchanged.");
      try {
        raw.restore_unaffected_local_data(original);
      } catch {
        // The original host bytes remain preserved even if the fallback cannot
        // be restored; the readable action error is reported without erasure.
      }
      updateStorageHealth();
      throw repairError;
    }
  }

  function mutateCurrent(method, ...args) {
    if (repairSnapshot !== null) {
      throw new Error("Repair the saved library before changing data. The original backup is preserved and no preference or tier has been erased.");
    }
    const before = backupJson();
    try {
      const result = retroParse(raw[method](...args));
      persist();
      return result;
    } catch (error) {
      // Raw operations are atomic for domain validation. This restore also
      // covers a host persistence failure after an otherwise valid mutation.
      try {
        raw.restore_local_data(before);
      } catch (restoreError) {
        throw retroError(restoreError, "The engine could not roll back a failed local change.");
      }
      updateStorageHealth();
      throw retroError(error, "The local change failed and was rolled back.");
    }
  }

  function mutate(method, ...args) {
    // Pages are long-lived. Refresh before mutation so an old Play/Data tab
    // cannot overwrite a newer import or board from another same-origin tab.
    refreshFromStorage();
    return mutateCurrent(method, ...args);
  }

  function mutatePending(method, ...args) {
    // Restoring would correctly invalidate the opaque handle, so a stale
    // preview must instead be reviewed again against the newer committed data.
    if (storedSnapshot() !== backupJson()) {
      throw new Error("Local data changed in another tab. Create and review a new preview before committing.");
    }
    return mutateCurrent(method, ...args);
  }

  updateStorageHealth();
  if (storageError === null) {
    try {
      // This also verifies writability. A restored value is written back only
      // after full Rust validation; failure leaves the saved key untouched.
      persist();
    } catch {
      // Storage-less browsing remains available. health() reports the failure
      // and every later action still requires a successful save.
    }
  }

  return Object.freeze({
    health() {
      const health = read("health");
      if (repairSnapshot !== null) {
        health.repair_required = true;
        health.repair_error = repairError?.message || "The saved handheld library needs repair.";
        health.warnings = [...(health.warnings || []), `Original saved library preserved for repair: ${health.repair_error}`];
      }
      if (storageError) {
        health.warnings = [...(health.warnings || []), `Local storage: ${storageError.message}`];
      }
      return health;
    },
    evaluate() { return read("evaluate"); },
    reloadCatalogue() {
      return (async () => {
        refreshFromStorage();
        const before = backupJson();
        try {
          const [nextCatalogue, nextDemo] = await Promise.all([
            host.assets.read("catalogue"),
            host.assets.read("demo"),
          ]);
          const result = retroParse(raw.reload_catalogue(nextCatalogue, nextDemo));
          persist();
          return result;
        } catch (error) {
          raw.restore_local_data(before);
          updateStorageHealth();
          throw retroError(error, "Catalogue reload failed; the previous catalogue remains active.");
        }
      })();
    },

    getPlatforms() { return read("get_platforms"); },
    getWork(workId) { return read("get_work", workId); },
    getTasteProfile() { return read("get_taste_profile"); },
    getLibrary(request) { return read("get_library", JSON.stringify(request)); },
    getRecommendations(request) {
      return read("get_recommendations", JSON.stringify({
        ...request,
        day_key: host.clock.dayKey(),
      }));
    },
    setWorkState(workId, state) { return mutate("set_work_state", workId, JSON.stringify(state)); },
    setOwnedElsewhere(workId, value) { return mutate("set_owned_elsewhere", workId, Boolean(value)); },

    getTierBoard() { return read("get_tier_board"); },
    getTierPool(request) { return read("get_tier_pool", JSON.stringify(request)); },
    tierAction(action) { return mutate("tier_action", JSON.stringify(action)); },
    previewTierImport(json) {
      // A preview is side-effect free with respect to committed data, though
      // its opaque single-use handle intentionally lives only in memory.
      refreshFromStorage();
      return read("preview_tier_import", json);
    },
    commitTierImport(previewId) { return mutatePending("commit_tier_import", previewId); },
    exportTiers() { return read("export_tiers"); },

    previewSteamImport(input) {
      refreshFromStorage();
      return read(
        "preview_steam_import_named",
        input.wide_csv,
        input.hours_csv,
        input.wide_filename || null,
        input.hours_filename || null,
      );
    },
    previewDeviceImport(input) {
      refreshFromStorage();
      if (input.bytes) {
        return read("preview_device_import_bytes", input.bytes, input.filename || null);
      }
      // Compatibility for older hosts/tests; production sends raw bytes so
      // Rust can validate UTF-8 without File.text() replacement characters.
      return read("preview_device_import", input.json);
    },
    importDevice(input) {
      // One user action, but still the same Rust validation and atomic commit.
      // No pending confirmation or private preview maze is exposed by the UI.
      refreshFromStorage();
      const preview = read("preview_device_import_bytes", input.bytes, input.filename || null);
      if (preview.status !== "ready") {
        throw new Error((preview.errors || []).join(" ") || "The handheld CSV is invalid; your previous library is unchanged.");
      }
      if (repairSnapshot !== null) {
        return repairMutation(() => retroParse(raw.commit_import(preview.preview_id)));
      }
      return mutatePending("commit_import", preview.preview_id);
    },
    repairLibrary() {
      if (repairSnapshot === null) return read("health");
      const latest = storedSnapshot();
      if (latest !== repairSnapshot) {
        throw new Error("Saved recovery data changed in another tab. Reload before repairing; no local data was overwritten.");
      }
      return repairMutation((original) => {
        raw.restore_local_data(original);
        return retroParse(raw.health());
      });
    },
    commitImport(previewId) { return mutatePending("commit_import", previewId); },
    getImportHistory() { return read("get_import_history"); },

    exportLocalData() { return read("export_local_data"); },
    resetRecommendations() { return mutate("reset_recommendations"); },
    deleteAllLocalData() {
      const before = backupJson();
      let previousKeys;
      try {
        previousKeys = host.storage.keys().map((key) => [key, host.storage.getItem(key)]);
        retroParse(raw.delete_all_local_data());
        for (const key of host.storage.keys()) host.storage.removeItem(key);
        repairSnapshot = null;
        repairError = null;
        // Full deletion leaves no storage key, not even a fresh backup. The
        // public synthetic demo is in memory and is recreated on next load.
        raw.load_preference_baseline(baseline);
        storageError = null;
        updateStorageHealth();
        return { message: "All Retro Next Run local data was deleted. The public synthetic demo is active again." };
      } catch (error) {
        try {
          raw.restore_local_data(before);
          if (previousKeys) {
            for (const [key, value] of previousKeys) {
              if (value !== null) host.storage.setItem(key, value);
            }
          }
        } catch {
          // Preserve the original, actionable storage error below.
        }
        storageError = retroError(error, "Local data deletion failed.");
        updateStorageHealth();
        throw storageError;
      }
    },
  });
}
