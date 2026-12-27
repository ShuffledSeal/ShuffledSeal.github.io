/* tslint:disable */
/* eslint-disable */

/**
 * Refresh playtimes and Steam ratings from an uploaded library CSV, also in Rust.
 */
export function apply_csv_json(games_json: string, csv_text: string): string;

/**
 * General Steam recommendations using rarity-weighted genres and community tags.
 */
export function general_recommend_json(games_json: string, preferences_json: string, filters_json: string): string;

/**
 * Read a JSON backup exported from the standalone tier list. Extra board
 * settings are intentionally ignored; only version and tier placements matter.
 */
export function normalise_tiers_json(input: string): string;

/**
 * Run the same tier-driven engine used by the native Axum application.
 * All input stays in the browser; no library or tier data is uploaded.
 */
export function recommend_json(games_json: string, tiers_json: string, preferences_json: string, filters_json: string): string;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly apply_csv_json: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly general_recommend_json: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly normalise_tiers_json: (a: number, b: number, c: number) => void;
    readonly recommend_json: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => void;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_add_to_stack_pointer: (a: number) => number;
    readonly __wbindgen_export: (a: number, b: number) => number;
    readonly __wbindgen_export2: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_export3: (a: number, b: number, c: number) => void;
    readonly __wbindgen_export4: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
