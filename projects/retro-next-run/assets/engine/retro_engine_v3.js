/* @ts-self-types="./retro_engine_v3.d.ts" */

/**
 * Long-lived browser engine. The catalogue is parsed and feature-prepared by
 * the constructor; JS only transports files, persistence and DOM updates.
 */
export class Engine {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        EngineFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_engine_free(ptr, 0);
    }
    /**
     * @param {string} resolution_json
     * @returns {string}
     */
    commit_device(resolution_json) {
        let deferred3_0;
        let deferred3_1;
        try {
            const ptr0 = passStringToWasm0(resolution_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.engine_commit_device(this.__wbg_ptr, ptr0, len0);
            var ptr2 = ret[0];
            var len2 = ret[1];
            if (ret[3]) {
                ptr2 = 0; len2 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred3_0 = ptr2;
            deferred3_1 = len2;
            return getStringFromWasm0(ptr2, len2);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
    /**
     * @param {string} preview_id
     * @returns {string}
     */
    commit_import(preview_id) {
        let deferred3_0;
        let deferred3_1;
        try {
            const ptr0 = passStringToWasm0(preview_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.engine_commit_import(this.__wbg_ptr, ptr0, len0);
            var ptr2 = ret[0];
            var len2 = ret[1];
            if (ret[3]) {
                ptr2 = 0; len2 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred3_0 = ptr2;
            deferred3_1 = len2;
            return getStringFromWasm0(ptr2, len2);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
    /**
     * @param {string} hours_csv
     * @param {string} rich_csv
     * @returns {string}
     */
    commit_steam(hours_csv, rich_csv) {
        let deferred4_0;
        let deferred4_1;
        try {
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passStringToWasm0(hours_csv, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passStringToWasm0(rich_csv, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
                if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
                throw e;
            }
            const ret = wasm.engine_commit_steam(this.__wbg_ptr, ptr0, len0, ptr1, len1);
            var ptr3 = ret[0];
            var len3 = ret[1];
            if (ret[3]) {
                ptr3 = 0; len3 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred4_0 = ptr3;
            deferred4_1 = len3;
            return getStringFromWasm0(ptr3, len3);
        } finally {
            wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
        }
    }
    /**
     * @param {string} preview_id
     * @returns {string}
     */
    commit_tier_import(preview_id) {
        let deferred3_0;
        let deferred3_1;
        try {
            const ptr0 = passStringToWasm0(preview_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.engine_commit_tier_import(this.__wbg_ptr, ptr0, len0);
            var ptr2 = ret[0];
            var len2 = ret[1];
            if (ret[3]) {
                ptr2 = 0; len2 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred3_0 = ptr2;
            deferred3_1 = len2;
            return getStringFromWasm0(ptr2, len2);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    delete_all_local_data() {
        let deferred2_0;
        let deferred2_1;
        try {
            const ret = wasm.engine_delete_all_local_data(this.__wbg_ptr);
            var ptr1 = ret[0];
            var len1 = ret[1];
            if (ret[3]) {
                ptr1 = 0; len1 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred2_0 = ptr1;
            deferred2_1 = len1;
            return getStringFromWasm0(ptr1, len1);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * @param {string} call_json
     * @returns {string}
     */
    dispatch(call_json) {
        let deferred3_0;
        let deferred3_1;
        try {
            const ptr0 = passStringToWasm0(call_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.engine_dispatch(this.__wbg_ptr, ptr0, len0);
            var ptr2 = ret[0];
            var len2 = ret[1];
            if (ret[3]) {
                ptr2 = 0; len2 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred3_0 = ptr2;
            deferred3_1 = len2;
            return getStringFromWasm0(ptr2, len2);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    evaluate() {
        let deferred2_0;
        let deferred2_1;
        try {
            const ret = wasm.engine_evaluate(this.__wbg_ptr);
            var ptr1 = ret[0];
            var len1 = ret[1];
            if (ret[3]) {
                ptr1 = 0; len1 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred2_0 = ptr1;
            deferred2_1 = len1;
            return getStringFromWasm0(ptr1, len1);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    export_local_data() {
        let deferred2_0;
        let deferred2_1;
        try {
            const ret = wasm.engine_export_local_data(this.__wbg_ptr);
            var ptr1 = ret[0];
            var len1 = ret[1];
            if (ret[3]) {
                ptr1 = 0; len1 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred2_0 = ptr1;
            deferred2_1 = len1;
            return getStringFromWasm0(ptr1, len1);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    export_state() {
        let deferred2_0;
        let deferred2_1;
        try {
            const ret = wasm.engine_export_state(this.__wbg_ptr);
            var ptr1 = ret[0];
            var len1 = ret[1];
            if (ret[3]) {
                ptr1 = 0; len1 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred2_0 = ptr1;
            deferred2_1 = len1;
            return getStringFromWasm0(ptr1, len1);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    export_tiers() {
        let deferred2_0;
        let deferred2_1;
        try {
            const ret = wasm.engine_export_tiers(this.__wbg_ptr);
            var ptr1 = ret[0];
            var len1 = ret[1];
            if (ret[3]) {
                ptr1 = 0; len1 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred2_0 = ptr1;
            deferred2_1 = len1;
            return getStringFromWasm0(ptr1, len1);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    get_import_history() {
        let deferred2_0;
        let deferred2_1;
        try {
            const ret = wasm.engine_get_import_history(this.__wbg_ptr);
            var ptr1 = ret[0];
            var len1 = ret[1];
            if (ret[3]) {
                ptr1 = 0; len1 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred2_0 = ptr1;
            deferred2_1 = len1;
            return getStringFromWasm0(ptr1, len1);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * @param {string} request_json
     * @returns {string}
     */
    get_library(request_json) {
        let deferred3_0;
        let deferred3_1;
        try {
            const ptr0 = passStringToWasm0(request_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.engine_get_library(this.__wbg_ptr, ptr0, len0);
            var ptr2 = ret[0];
            var len2 = ret[1];
            if (ret[3]) {
                ptr2 = 0; len2 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred3_0 = ptr2;
            deferred3_1 = len2;
            return getStringFromWasm0(ptr2, len2);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    get_platforms() {
        let deferred2_0;
        let deferred2_1;
        try {
            const ret = wasm.engine_get_platforms(this.__wbg_ptr);
            var ptr1 = ret[0];
            var len1 = ret[1];
            if (ret[3]) {
                ptr1 = 0; len1 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred2_0 = ptr1;
            deferred2_1 = len1;
            return getStringFromWasm0(ptr1, len1);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * @param {string} request_json
     * @returns {string}
     */
    get_recommendations(request_json) {
        let deferred3_0;
        let deferred3_1;
        try {
            const ptr0 = passStringToWasm0(request_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.engine_get_recommendations(this.__wbg_ptr, ptr0, len0);
            var ptr2 = ret[0];
            var len2 = ret[1];
            if (ret[3]) {
                ptr2 = 0; len2 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred3_0 = ptr2;
            deferred3_1 = len2;
            return getStringFromWasm0(ptr2, len2);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    get_taste_profile() {
        let deferred2_0;
        let deferred2_1;
        try {
            const ret = wasm.engine_get_taste_profile(this.__wbg_ptr);
            var ptr1 = ret[0];
            var len1 = ret[1];
            if (ret[3]) {
                ptr1 = 0; len1 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred2_0 = ptr1;
            deferred2_1 = len1;
            return getStringFromWasm0(ptr1, len1);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    get_tier_board() {
        let deferred2_0;
        let deferred2_1;
        try {
            const ret = wasm.engine_get_tier_board(this.__wbg_ptr);
            var ptr1 = ret[0];
            var len1 = ret[1];
            if (ret[3]) {
                ptr1 = 0; len1 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred2_0 = ptr1;
            deferred2_1 = len1;
            return getStringFromWasm0(ptr1, len1);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * @param {string} request_json
     * @returns {string}
     */
    get_tier_pool(request_json) {
        let deferred3_0;
        let deferred3_1;
        try {
            const ptr0 = passStringToWasm0(request_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.engine_get_tier_pool(this.__wbg_ptr, ptr0, len0);
            var ptr2 = ret[0];
            var len2 = ret[1];
            if (ret[3]) {
                ptr2 = 0; len2 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred3_0 = ptr2;
            deferred3_1 = len2;
            return getStringFromWasm0(ptr2, len2);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
    /**
     * @param {string} work_id
     * @returns {string}
     */
    get_work(work_id) {
        let deferred3_0;
        let deferred3_1;
        try {
            const ptr0 = passStringToWasm0(work_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.engine_get_work(this.__wbg_ptr, ptr0, len0);
            var ptr2 = ret[0];
            var len2 = ret[1];
            if (ret[3]) {
                ptr2 = 0; len2 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred3_0 = ptr2;
            deferred3_1 = len2;
            return getStringFromWasm0(ptr2, len2);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    health() {
        let deferred2_0;
        let deferred2_1;
        try {
            const ret = wasm.engine_health(this.__wbg_ptr);
            var ptr1 = ret[0];
            var len1 = ret[1];
            if (ret[3]) {
                ptr1 = 0; len1 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred2_0 = ptr1;
            deferred2_1 = len1;
            return getStringFromWasm0(ptr1, len1);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * @param {string} demo_json
     */
    load_demo(demo_json) {
        const ptr0 = passStringToWasm0(demo_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.engine_load_demo(this.__wbg_ptr, ptr0, len0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * @param {string} baseline_json
     */
    load_preference_baseline(baseline_json) {
        const ptr0 = passStringToWasm0(baseline_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.engine_load_preference_baseline(this.__wbg_ptr, ptr0, len0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * @param {string} catalogue_json
     */
    constructor(catalogue_json) {
        const ptr0 = passStringToWasm0(catalogue_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.engine_new(ptr0, len0);
        if (ret[2]) {
            throw takeFromExternrefTable0(ret[1]);
        }
        this.__wbg_ptr = ret[0];
        EngineFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * @param {string} resolution_json
     * @returns {string}
     */
    preview_device(resolution_json) {
        let deferred3_0;
        let deferred3_1;
        try {
            const ptr0 = passStringToWasm0(resolution_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.engine_preview_device(this.__wbg_ptr, ptr0, len0);
            var ptr2 = ret[0];
            var len2 = ret[1];
            if (ret[3]) {
                ptr2 = 0; len2 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred3_0 = ptr2;
            deferred3_1 = len2;
            return getStringFromWasm0(ptr2, len2);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
    /**
     * @param {string} scanner_json
     * @returns {string}
     */
    preview_device_import(scanner_json) {
        let deferred3_0;
        let deferred3_1;
        try {
            const ptr0 = passStringToWasm0(scanner_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.engine_preview_device_import(this.__wbg_ptr, ptr0, len0);
            var ptr2 = ret[0];
            var len2 = ret[1];
            if (ret[3]) {
                ptr2 = 0; len2 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred3_0 = ptr2;
            deferred3_1 = len2;
            return getStringFromWasm0(ptr2, len2);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
    /**
     * @param {Uint8Array | number[]} input
     * @param {string | null} [filename]
     * @returns {string}
     */
    preview_device_import_bytes(input, filename) {
        let deferred4_0;
        let deferred4_1;
        try {
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passArray8ToWasm0(input, wasm.__wbindgen_malloc);
                len0 = WASM_VECTOR_LEN;
                ptr1 = isLikeNone(filename) ? 0 : passStringToWasm0(filename, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
                if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
                throw e;
            }
            const ret = wasm.engine_preview_device_import_bytes(this.__wbg_ptr, ptr0, len0, ptr1, len1);
            var ptr3 = ret[0];
            var len3 = ret[1];
            if (ret[3]) {
                ptr3 = 0; len3 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred4_0 = ptr3;
            deferred4_1 = len3;
            return getStringFromWasm0(ptr3, len3);
        } finally {
            wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
        }
    }
    /**
     * @param {string} hours_csv
     * @param {string} rich_csv
     * @returns {string}
     */
    preview_steam(hours_csv, rich_csv) {
        let deferred4_0;
        let deferred4_1;
        try {
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passStringToWasm0(hours_csv, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passStringToWasm0(rich_csv, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
                if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
                throw e;
            }
            const ret = wasm.engine_preview_steam(this.__wbg_ptr, ptr0, len0, ptr1, len1);
            var ptr3 = ret[0];
            var len3 = ret[1];
            if (ret[3]) {
                ptr3 = 0; len3 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred4_0 = ptr3;
            deferred4_1 = len3;
            return getStringFromWasm0(ptr3, len3);
        } finally {
            wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
        }
    }
    /**
     * @param {string} wide_csv
     * @param {string} hours_csv
     * @returns {string}
     */
    preview_steam_import(wide_csv, hours_csv) {
        let deferred4_0;
        let deferred4_1;
        try {
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passStringToWasm0(wide_csv, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passStringToWasm0(hours_csv, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
                if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
                throw e;
            }
            const ret = wasm.engine_preview_steam_import(this.__wbg_ptr, ptr0, len0, ptr1, len1);
            var ptr3 = ret[0];
            var len3 = ret[1];
            if (ret[3]) {
                ptr3 = 0; len3 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred4_0 = ptr3;
            deferred4_1 = len3;
            return getStringFromWasm0(ptr3, len3);
        } finally {
            wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
        }
    }
    /**
     * @param {string} wide_csv
     * @param {string} hours_csv
     * @param {string | null} [wide_filename]
     * @param {string | null} [hours_filename]
     * @returns {string}
     */
    preview_steam_import_named(wide_csv, hours_csv, wide_filename, hours_filename) {
        let deferred6_0;
        let deferred6_1;
        try {
            let ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3;
            try {
                ptr0 = passStringToWasm0(wide_csv, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passStringToWasm0(hours_csv, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len1 = WASM_VECTOR_LEN;
                ptr2 = isLikeNone(wide_filename) ? 0 : passStringToWasm0(wide_filename, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len2 = WASM_VECTOR_LEN;
                ptr3 = isLikeNone(hours_filename) ? 0 : passStringToWasm0(hours_filename, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len3 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr3) { wasm.__wbindgen_free(ptr3, len3 * 1, 1); }
                if (ptr2) { wasm.__wbindgen_free(ptr2, len2 * 1, 1); }
                if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
                if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
                throw e;
            }
            const ret = wasm.engine_preview_steam_import_named(this.__wbg_ptr, ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3);
            var ptr5 = ret[0];
            var len5 = ret[1];
            if (ret[3]) {
                ptr5 = 0; len5 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred6_0 = ptr5;
            deferred6_1 = len5;
            return getStringFromWasm0(ptr5, len5);
        } finally {
            wasm.__wbindgen_free(deferred6_0, deferred6_1, 1);
        }
    }
    /**
     * @param {string} json
     * @returns {string}
     */
    preview_tier_import(json) {
        let deferred3_0;
        let deferred3_1;
        try {
            const ptr0 = passStringToWasm0(json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.engine_preview_tier_import(this.__wbg_ptr, ptr0, len0);
            var ptr2 = ret[0];
            var len2 = ret[1];
            if (ret[3]) {
                ptr2 = 0; len2 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred3_0 = ptr2;
            deferred3_1 = len2;
            return getStringFromWasm0(ptr2, len2);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
    /**
     * @param {string} request_json
     * @returns {string}
     */
    recommend(request_json) {
        let deferred3_0;
        let deferred3_1;
        try {
            const ptr0 = passStringToWasm0(request_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.engine_recommend(this.__wbg_ptr, ptr0, len0);
            var ptr2 = ret[0];
            var len2 = ret[1];
            if (ret[3]) {
                ptr2 = 0; len2 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred3_0 = ptr2;
            deferred3_1 = len2;
            return getStringFromWasm0(ptr2, len2);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
    /**
     * @param {string} catalogue_json
     * @param {string} demo_json
     * @returns {string}
     */
    reload_catalogue(catalogue_json, demo_json) {
        let deferred4_0;
        let deferred4_1;
        try {
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passStringToWasm0(catalogue_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passStringToWasm0(demo_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
                if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
                throw e;
            }
            const ret = wasm.engine_reload_catalogue(this.__wbg_ptr, ptr0, len0, ptr1, len1);
            var ptr3 = ret[0];
            var len3 = ret[1];
            if (ret[3]) {
                ptr3 = 0; len3 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred4_0 = ptr3;
            deferred4_1 = len3;
            return getStringFromWasm0(ptr3, len3);
        } finally {
            wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    remove_device() {
        let deferred2_0;
        let deferred2_1;
        try {
            const ret = wasm.engine_remove_device(this.__wbg_ptr);
            var ptr1 = ret[0];
            var len1 = ret[1];
            if (ret[3]) {
                ptr1 = 0; len1 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred2_0 = ptr1;
            deferred2_1 = len1;
            return getStringFromWasm0(ptr1, len1);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * @param {string} state_json
     */
    replace_state(state_json) {
        const ptr0 = passStringToWasm0(state_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.engine_replace_state(this.__wbg_ptr, ptr0, len0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * @returns {string}
     */
    reset_recommendations() {
        let deferred2_0;
        let deferred2_1;
        try {
            const ret = wasm.engine_reset_recommendations(this.__wbg_ptr);
            var ptr1 = ret[0];
            var len1 = ret[1];
            if (ret[3]) {
                ptr1 = 0; len1 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred2_0 = ptr1;
            deferred2_1 = len1;
            return getStringFromWasm0(ptr1, len1);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * @param {string} json
     */
    restore_local_data(json) {
        const ptr0 = passStringToWasm0(json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.engine_restore_local_data(this.__wbg_ptr, ptr0, len0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * @param {string} json
     */
    restore_unaffected_local_data(json) {
        const ptr0 = passStringToWasm0(json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.engine_restore_unaffected_local_data(this.__wbg_ptr, ptr0, len0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * @param {string} work_id
     * @param {boolean} value
     * @returns {string}
     */
    set_owned_elsewhere(work_id, value) {
        let deferred4_0;
        let deferred4_1;
        try {
            const val2 = +value;
            const ptr0 = passStringToWasm0(work_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.engine_set_owned_elsewhere(this.__wbg_ptr, ptr0, len0, val2);
            var ptr3 = ret[0];
            var len3 = ret[1];
            if (ret[3]) {
                ptr3 = 0; len3 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred4_0 = ptr3;
            deferred4_1 = len3;
            return getStringFromWasm0(ptr3, len3);
        } finally {
            wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
        }
    }
    /**
     * @param {boolean} available
     * @returns {string}
     */
    set_storage_available(available) {
        let deferred2_0;
        let deferred2_1;
        try {
            const ret = wasm.engine_set_storage_available(this.__wbg_ptr, available);
            var ptr1 = ret[0];
            var len1 = ret[1];
            if (ret[3]) {
                ptr1 = 0; len1 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred2_0 = ptr1;
            deferred2_1 = len1;
            return getStringFromWasm0(ptr1, len1);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * @param {string} work_id
     * @param {string} state_json
     * @returns {string}
     */
    set_work_state(work_id, state_json) {
        let deferred4_0;
        let deferred4_1;
        try {
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passStringToWasm0(work_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passStringToWasm0(state_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 1, 1); }
                if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 1, 1); }
                throw e;
            }
            const ret = wasm.engine_set_work_state(this.__wbg_ptr, ptr0, len0, ptr1, len1);
            var ptr3 = ret[0];
            var len3 = ret[1];
            if (ret[3]) {
                ptr3 = 0; len3 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred4_0 = ptr3;
            deferred4_1 = len3;
            return getStringFromWasm0(ptr3, len3);
        } finally {
            wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
        }
    }
    /**
     * @param {string} action_json
     * @returns {string}
     */
    state_action(action_json) {
        let deferred3_0;
        let deferred3_1;
        try {
            const ptr0 = passStringToWasm0(action_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.engine_state_action(this.__wbg_ptr, ptr0, len0);
            var ptr2 = ret[0];
            var len2 = ret[1];
            if (ret[3]) {
                ptr2 = 0; len2 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred3_0 = ptr2;
            deferred3_1 = len2;
            return getStringFromWasm0(ptr2, len2);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    storage_keys() {
        let deferred2_0;
        let deferred2_1;
        try {
            const ret = wasm.engine_storage_keys(this.__wbg_ptr);
            var ptr1 = ret[0];
            var len1 = ret[1];
            if (ret[3]) {
                ptr1 = 0; len1 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred2_0 = ptr1;
            deferred2_1 = len1;
            return getStringFromWasm0(ptr1, len1);
        } finally {
            wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
        }
    }
    /**
     * @param {string} action_json
     * @returns {string}
     */
    tier_action(action_json) {
        let deferred3_0;
        let deferred3_1;
        try {
            const ptr0 = passStringToWasm0(action_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len0 = WASM_VECTOR_LEN;
            const ret = wasm.engine_tier_action(this.__wbg_ptr, ptr0, len0);
            var ptr2 = ret[0];
            var len2 = ret[1];
            if (ret[3]) {
                ptr2 = 0; len2 = 0;
                throw takeFromExternrefTable0(ret[2]);
            }
            deferred3_0 = ptr2;
            deferred3_1 = len2;
            return getStringFromWasm0(ptr2, len2);
        } finally {
            wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
        }
    }
}
if (Symbol.dispose) Engine.prototype[Symbol.dispose] = Engine.prototype.free;
function __wbg_get_imports() {
    const import0 = {
        __proto__: null,
        __wbg___wbindgen_throw_a69a1cfc42edeaa0: function(arg0, arg1) {
            throw new Error(getStringFromWasm0(arg0, arg1));
        },
        __wbindgen_generic_0000000000000001: function(arg0, arg1) {
            // Cast intrinsic for `Ref(String) -> Externref`.
            const ret = getStringFromWasm0(arg0, arg1);
            return ret;
        },
        __wbindgen_init_externref_table: function() {
            const table = wasm.__wbindgen_externrefs;
            table.set(0, undefined);
            table.set(1024, undefined);
            table.set(1025, null);
            table.set(1026, true);
            table.set(1027, false);
        },
    };
    return {
        __proto__: null,
        "./retro_engine_v3_bg.js": import0,
    };
}

const EngineFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_engine_free(ptr, 1));

function getStringFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    if (len <= 12) {
        const mem = getUint8ArrayMemory0();
        const end = ptr + len;
        let str = '';
        let i = ptr;
        for (; i + 4 <= end; i += 4) {
            const a = mem[i], b = mem[i + 1], c = mem[i + 2], d = mem[i + 3];
            if ((a | b | c | d) > 0x7F) break;
            str += String.fromCharCode(a, b, c, d);
        }
        for (; i < end; i++) {
            if (mem[i] > 0x7F) break;
            str += String.fromCharCode(mem[i]);
        }
        if (i === end) return str;
    }
    return decodeText(getUint8ArrayMemory0().subarray(ptr, ptr + len));
}

let cachedUint8ArrayMemory0 = null;
function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
        cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
}

function isLikeNone(x) {
    return x === undefined || x === null;
}

function passArray8ToWasm0(arg, malloc) {
    const ptr = malloc(arg.length * 1, 1) >>> 0;
    getUint8ArrayMemory0().set(arg, ptr / 1);
    WASM_VECTOR_LEN = arg.length;
    return ptr;
}

function passStringToWasm0(arg, malloc, realloc) {
    if (realloc === undefined) {
        const buf = cachedTextEncoder.encode(arg);
        const ptr = malloc(buf.length, 1) >>> 0;
        getUint8ArrayMemory0().subarray(ptr, ptr + buf.length).set(buf);
        WASM_VECTOR_LEN = buf.length;
        return ptr;
    }

    let len = arg.length;
    let ptr = malloc(len, 1) >>> 0;

    const mem = getUint8ArrayMemory0();

    let offset = 0;

    for (; offset < len; offset++) {
        const code = arg.charCodeAt(offset);
        if (code > 0x7F) break;
        mem[ptr + offset] = code;
    }
    if (offset !== len) {
        if (offset !== 0) {
            arg = arg.slice(offset);
        }
        ptr = realloc(ptr, len, len = offset + arg.length * 3, 1) >>> 0;
        const view = getUint8ArrayMemory0().subarray(ptr + offset, ptr + len);
        const ret = cachedTextEncoder.encodeInto(arg, view);

        offset += ret.written;
        ptr = realloc(ptr, len, offset, 1) >>> 0;
    }

    WASM_VECTOR_LEN = offset;
    return ptr;
}

function takeFromExternrefTable0(idx) {
    const value = wasm.__wbindgen_externrefs.get(idx);
    wasm.__externref_table_dealloc(idx);
    return value;
}

let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
cachedTextDecoder.decode();
const MAX_SAFARI_DECODE_BYTES = 2146435072;
let numBytesDecoded = 0;
function decodeText(bytes) {
    numBytesDecoded += bytes.length;
    if (numBytesDecoded >= MAX_SAFARI_DECODE_BYTES) {
        cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
        cachedTextDecoder.decode();
        numBytesDecoded = bytes.length;
    }
    return cachedTextDecoder.decode(bytes);
}

const cachedTextEncoder = new TextEncoder();

if (!('encodeInto' in cachedTextEncoder)) {
    cachedTextEncoder.encodeInto = function (arg, view) {
        const buf = cachedTextEncoder.encode(arg);
        view.set(buf);
        return {
            read: arg.length,
            written: buf.length
        };
    };
}

let WASM_VECTOR_LEN = 0;

let wasmModule, wasmInstance, wasm;
function __wbg_finalize_init(instance, module) {
    wasmInstance = instance;
    wasm = instance.exports;
    wasmModule = module;
    cachedUint8ArrayMemory0 = null;
    wasm.__wbindgen_start();
    return wasm;
}

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (!module.ok) {
            throw new Error(`failed to fetch Wasm: ${module.status} ${module.statusText} fetching '${module.url}'`);
        }

        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);
            } catch (e) {
                const validResponse = expectedResponseType(module.type);

                if (validResponse && module.headers.get('Content-Type') !== 'application/wasm') {
                    console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                } else { throw e; }
            }
        }

        const bytes = await module.arrayBuffer();
        return await WebAssembly.instantiate(bytes, imports);
    } else {
        const instance = await WebAssembly.instantiate(module, imports);

        if (instance instanceof WebAssembly.Instance) {
            return { instance, module };
        } else {
            return instance;
        }
    }

    function expectedResponseType(type) {
        switch (type) {
            case 'basic': case 'cors': case 'default': return true;
        }
        return false;
    }
}

function initSync(module) {
    if (wasm !== undefined) return wasm;


    if (module !== undefined) {
        if (Object.getPrototypeOf(module) === Object.prototype) {
            ({module} = module)
        } else {
            console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
        }
    }

    const imports = __wbg_get_imports();
    if (!(module instanceof WebAssembly.Module)) {
        module = new WebAssembly.Module(module);
    }
    const instance = new WebAssembly.Instance(module, imports);
    return __wbg_finalize_init(instance, module);
}

let __wbg_init_promise;
async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;
    if (__wbg_init_promise === undefined) {
        __wbg_init_promise = __wbg_init_once(module_or_path);
        __wbg_init_promise.catch(() => { __wbg_init_promise = undefined; });
    }
    return __wbg_init_promise;
}

async function __wbg_init_once(module_or_path) {

    if (module_or_path !== undefined) {
        if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
            ({module_or_path} = module_or_path)
        } else {
            console.warn('using deprecated parameters for the initialization function; pass a single object instead')
        }
    }

    if (module_or_path === undefined) {
        module_or_path = new URL('retro_engine_v3_bg.wasm', import.meta.url);
    }
    const imports = __wbg_get_imports();

    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }

    const { instance, module } = await __wbg_load(await module_or_path, imports);

    return __wbg_finalize_init(instance, module);
}

export { initSync, __wbg_init as default };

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
  let lastStorageValue = null;
  const pendingStorage = new Map();
  try {
    saved = host.storage.getItem(RETRO_STORAGE_KEY);
  } catch (error) {
    storageError = retroError(error, "Browser storage could not be read.");
  }
  lastStorageValue = saved;
  if (saved !== null) {
    try {
      raw.restore_local_data(saved);
      // Migrate a first-run synthetic-demo snapshot to the neutral public cold
      // start; never overwrite restored private Steam evidence or device data.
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
      const snapshot = backupJson();
      host.storage.setItem(RETRO_STORAGE_KEY, snapshot);
      lastStorageValue = snapshot;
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
    pendingStorage.clear();
    if (snapshot === null) {
      // Another page may have performed a full deletion. Restore the neutral
      // cold start rather than resurrecting stale private state on the next save.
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
      return latest;
    }
    if (latest !== lastStorageValue || (latest !== null && latest !== backupJson())) {
      restoreSnapshot(latest);
    }
    lastStorageValue = latest;
    return latest;
  }

  function rememberPreview(preview, snapshot) {
    if (preview?.preview_id) pendingStorage.set(preview.preview_id, snapshot);
    return preview;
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

  function readCurrent(method, ...args) {
    refreshFromStorage();
    return read(method, ...args);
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

  function mutatePending(method, previewId) {
    // Compare with the exact storage token seen by this preview. Null is a valid
    // token for an unsaved neutral first run; a cross-tab deletion after a real
    // saved state is still rejected instead of resurrecting private data.
    if (!pendingStorage.has(previewId) || storedSnapshot() !== pendingStorage.get(previewId)) {
      throw new Error("Local data changed in another tab. Create and review a new preview before committing.");
    }
    const result = mutateCurrent(method, previewId);
    pendingStorage.delete(previewId);
    return result;
  }

  updateStorageHealth();
  if (storageError === null) {
    try {
      // Existing valid state is written back only after full Rust validation.
      // A neutral first run stays in memory until the user saves a real change.
      if (saved !== null) persist();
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

    getPlatforms() { return readCurrent("get_platforms"); },
    getWork(workId) { return readCurrent("get_work", workId); },
    getTasteProfile() { return readCurrent("get_taste_profile"); },
    getLibrary(request) { return readCurrent("get_library", JSON.stringify(request)); },
    getRecommendations(request) {
      return readCurrent("get_recommendations", JSON.stringify({
        ...request,
        day_key: host.clock.dayKey(),
      }));
    },
    setWorkState(workId, state) { return mutate("set_work_state", workId, JSON.stringify(state)); },
    setOwnedElsewhere(workId, value) { return mutate("set_owned_elsewhere", workId, Boolean(value)); },

    getTierBoard() { return readCurrent("get_tier_board"); },
    getTierPool(request) { return readCurrent("get_tier_pool", JSON.stringify(request)); },
    tierAction(action) { return mutate("tier_action", JSON.stringify(action)); },
    previewTierImport(json) {
      // A preview is side-effect free with respect to committed data, though
      // its opaque single-use handle intentionally lives only in memory.
      const snapshot = refreshFromStorage();
      return rememberPreview(read("preview_tier_import", json), snapshot);
    },
    commitTierImport(previewId) { return mutatePending("commit_tier_import", previewId); },
    exportTiers() { return readCurrent("export_tiers"); },

    previewSteamImport(input) {
      const snapshot = refreshFromStorage();
      return rememberPreview(read(
        "preview_steam_import_named",
        input.wide_csv,
        input.hours_csv,
        input.wide_filename || null,
        input.hours_filename || null,
      ), snapshot);
    },
    previewDeviceImport(input) {
      const snapshot = refreshFromStorage();
      if (input.bytes) {
        return rememberPreview(read("preview_device_import_bytes", input.bytes, input.filename || null), snapshot);
      }
      // Compatibility for older hosts/tests; production sends raw bytes so
      // Rust can validate UTF-8 without File.text() replacement characters.
      return rememberPreview(read("preview_device_import", input.json), snapshot);
    },
    importDevice(input) {
      // One user action, but still the same Rust validation and atomic commit.
      // No pending confirmation or private preview maze is exposed by the UI.
      const snapshot = refreshFromStorage();
      const preview = rememberPreview(read("preview_device_import_bytes", input.bytes, input.filename || null), snapshot);
      if (preview.status !== "ready") {
        throw new Error((preview.errors || []).join(" ") || "The handheld CSV is invalid; your previous library is unchanged.");
      }
      if (repairSnapshot !== null) {
        const result = repairMutation(() => retroParse(raw.commit_import(preview.preview_id)));
        pendingStorage.delete(preview.preview_id);
        return result;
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

    exportLocalData() { return readCurrent("export_local_data"); },
    resetRecommendations() { return mutate("reset_recommendations"); },
    deleteAllLocalData() {
      const before = backupJson();
      let previousKeys;
      try {
        previousKeys = host.storage.keys().map((key) => [key, host.storage.getItem(key)]);
        retroParse(raw.delete_all_local_data());
        for (const key of host.storage.keys()) host.storage.removeItem(key);
        pendingStorage.clear();
        lastStorageValue = null;
        repairSnapshot = null;
        repairError = null;
        // Full deletion leaves no storage key, not even a fresh backup. The
        // neutral cold start is held in memory and recreated on next load.
        raw.load_preference_baseline(baseline);
        storageError = null;
        updateStorageHealth();
        return { message: "All Retro Next Run local data was deleted. Neutral local recommendations are active." };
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
