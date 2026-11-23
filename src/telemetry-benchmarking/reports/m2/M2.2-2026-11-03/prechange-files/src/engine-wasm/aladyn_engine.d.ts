/* tslint:disable */
/* eslint-disable */
export function wasm_srgb8_to_linear(byte_val: number): number;
export function wasm_deterministic_noise_2d(ix: number, iy: number, seed: number): number;
export function wasm_linear_to_srgb8(linear_val: number): number;
export function wasm_fnv1a_hash_bytes(buffer: Uint8Array): string;
export class WasmAladynEngineFacade {
  free(): void;
  end_stroke(): void;
  get_height(): number;
  move_stroke(x: number, y: number, pressure: number, tilt_x: number, tilt_y: number, timestamp_ms: number, defer_recomposite: boolean): void;
  begin_stroke(x: number, y: number, pressure: number, tilt_x: number, tilt_y: number, timestamp_ms: number): void;
  delete_layer(uid: number): boolean;
  cancel_stroke(): void;
  flatten_group(group_uid: number): boolean;
  has_selection(): boolean;
  reorder_layer(uid: number, direction_up: boolean): boolean;
  close_document(): void;
  get_redo_count(): number;
  get_undo_count(): number;
  set_layer_name(uid: number, name: string): void;
  clear_selection(): void;
  duplicate_layer(uid: number): number | undefined;
  get_color_space(): string;
  get_icc_profile(): string;
  get_paper_color(): Uint8Array;
  set_color_space(cs_str: string): void;
  set_icc_profile(icc_str: string): void;
  set_paper_color(r: number, g: number, b: number, a: number): void;
  expand_selection(px: number): void;
  get_active_color(): Uint8Array;
  get_presets_json(): string;
  invert_selection(): void;
  merge_layer_down(uid: number): boolean;
  set_active_color(r: number, g: number, b: number, a: number): void;
  set_layer_locked(uid: number, locked: boolean): void;
  set_layer_parent(uid: number, parent_uid?: number | null): boolean;
  get_document_name(): string;
  get_paper_visible(): boolean;
  get_symmetry_mode(): string;
  get_textures_json(): string;
  has_open_document(): boolean;
  set_document_name(name: string): void;
  set_layer_opacity(uid: number, opacity: number): void;
  set_layer_visible(uid: number, visible: boolean): void;
  set_paper_texture(texture_id: string, strength: number): void;
  set_paper_visible(visible: boolean): void;
  set_symmetry_mode(mode_str: string): void;
  clear_active_layer(): void;
  execute_flood_fill(x: number, y: number, tolerance: number): void;
  recomposite_region(x: number, y: number, width: number, height: number, compute_hash: boolean): void;
  set_selection_rect(x: number, y: number, width: number, height: number): void;
  get_secondary_color(): Uint8Array;
  rotate_document_180(): void;
  set_layer_collapsed(uid: number, collapsed: boolean): boolean;
  set_secondary_color(r: number, g: number, b: number, a: number): void;
  tick_stroke_catchup(current_time_ms: number): boolean;
  create_document_json(spec_json: string): boolean;
  export_lumen_package(): string;
  flip_document_pixels(horizontal: boolean): void;
  get_active_layer_uid(): number;
  get_active_preset_id(): string;
  get_paper_texture_id(): string;
  import_lumen_package(json_string: string): void;
  render_export_buffer(include_paper?: boolean | null, only_active_layer?: boolean | null, scale?: number | null): Uint8Array;
  set_active_layer_uid(uid: number): void;
  set_active_preset_id(id: string): void;
  set_layer_alpha_lock(uid: number, alpha_lock: boolean): void;
  set_layer_blend_mode(uid: number, mode_str: string): void;
  composited_buffer_len(): number;
  composited_buffer_ptr(): number;
  flatten_visible_layers(): void;
  get_active_preset_json(): string;
  get_selection_inverted(): boolean;
  set_group_pass_through(uid: number, pass_through: boolean): boolean;
  get_selection_rect_json(): string;
  sample_eyedropper_color(x: number, y: number): Uint8Array;
  set_layer_clipping_mask(uid: number, clipping_mask: boolean): void;
  update_layer_properties(uid: number, name?: string | null, visible?: boolean | null, locked?: boolean | null, alpha_lock?: boolean | null, clipping_mask?: boolean | null, opacity?: number | null, blend_mode?: string | null, parent_uid?: number | null, collapsed?: boolean | null): void;
  get_layers_metadata_json(): string;
  import_raster_image_rgba(width: number, height: number, rgba_bytes: Uint8Array, document_name?: string | null): void;
  resize_canvas_dimensions(new_width: number, new_height: number): void;
  set_pressure_calibration(floor: number, ceiling: number, gamma: number): void;
  flush_pending_recomposite(): void;
  get_active_stroke_tip_pos(): Float64Array | undefined;
  get_all_active_tiles_json(): string;
  get_last_damage_rect_json(): string;
  recomposite_full_document(): void;
  update_active_preset_json(patch_json: string): boolean;
  get_layer_thumbnail_pixels(uid: number, thumb_w: number, thumb_h: number): Uint8Array;
  get_paper_texture_strength(): number;
  invert_active_layer_colors(): void;
  get_telemetry_snapshot_json(): string;
  get_pressure_calibration_json(): string;
  fill_active_layer_or_selection(): void;
  consume_pending_damage_rect_json(): string;
  constructor(width: number, height: number, seed_starter_artwork: boolean, start_with_open_document: boolean);
  redo(): boolean;
  undo(): boolean;
  get_dpi(): number;
  can_redo(): boolean;
  can_undo(): boolean;
  is_group(uid: number): boolean;
  add_group(name?: string | null, parent_uid?: number | null): number;
  add_layer(name?: string | null, parent_uid?: number | null): number;
  get_width(): number;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
  readonly memory: WebAssembly.Memory;
  readonly __wbg_wasmaladynenginefacade_free: (a: number, b: number) => void;
  readonly wasm_deterministic_noise_2d: (a: number, b: number, c: number) => number;
  readonly wasm_fnv1a_hash_bytes: (a: number, b: number) => [number, number];
  readonly wasm_linear_to_srgb8: (a: number) => number;
  readonly wasm_srgb8_to_linear: (a: number) => number;
  readonly wasmaladynenginefacade_add_group: (a: number, b: number, c: number, d: number) => number;
  readonly wasmaladynenginefacade_add_layer: (a: number, b: number, c: number, d: number) => number;
  readonly wasmaladynenginefacade_begin_stroke: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
  readonly wasmaladynenginefacade_can_redo: (a: number) => number;
  readonly wasmaladynenginefacade_can_undo: (a: number) => number;
  readonly wasmaladynenginefacade_cancel_stroke: (a: number) => void;
  readonly wasmaladynenginefacade_clear_active_layer: (a: number) => void;
  readonly wasmaladynenginefacade_clear_selection: (a: number) => void;
  readonly wasmaladynenginefacade_close_document: (a: number) => void;
  readonly wasmaladynenginefacade_composited_buffer_len: (a: number) => number;
  readonly wasmaladynenginefacade_composited_buffer_ptr: (a: number) => number;
  readonly wasmaladynenginefacade_consume_pending_damage_rect_json: (a: number) => [number, number];
  readonly wasmaladynenginefacade_create_document_json: (a: number, b: number, c: number) => number;
  readonly wasmaladynenginefacade_delete_layer: (a: number, b: number) => number;
  readonly wasmaladynenginefacade_duplicate_layer: (a: number, b: number) => number;
  readonly wasmaladynenginefacade_end_stroke: (a: number) => void;
  readonly wasmaladynenginefacade_execute_flood_fill: (a: number, b: number, c: number, d: number) => void;
  readonly wasmaladynenginefacade_expand_selection: (a: number, b: number) => void;
  readonly wasmaladynenginefacade_export_lumen_package: (a: number) => [number, number, number, number];
  readonly wasmaladynenginefacade_fill_active_layer_or_selection: (a: number) => void;
  readonly wasmaladynenginefacade_flatten_group: (a: number, b: number) => number;
  readonly wasmaladynenginefacade_flatten_visible_layers: (a: number) => void;
  readonly wasmaladynenginefacade_flip_document_pixels: (a: number, b: number) => void;
  readonly wasmaladynenginefacade_flush_pending_recomposite: (a: number) => void;
  readonly wasmaladynenginefacade_get_active_color: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_active_layer_uid: (a: number) => number;
  readonly wasmaladynenginefacade_get_active_preset_id: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_active_preset_json: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_active_stroke_tip_pos: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_all_active_tiles_json: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_color_space: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_document_name: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_dpi: (a: number) => number;
  readonly wasmaladynenginefacade_get_height: (a: number) => number;
  readonly wasmaladynenginefacade_get_icc_profile: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_last_damage_rect_json: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_layer_thumbnail_pixels: (a: number, b: number, c: number, d: number) => [number, number];
  readonly wasmaladynenginefacade_get_layers_metadata_json: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_paper_color: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_paper_texture_id: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_paper_texture_strength: (a: number) => number;
  readonly wasmaladynenginefacade_get_paper_visible: (a: number) => number;
  readonly wasmaladynenginefacade_get_presets_json: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_pressure_calibration_json: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_redo_count: (a: number) => number;
  readonly wasmaladynenginefacade_get_secondary_color: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_selection_inverted: (a: number) => number;
  readonly wasmaladynenginefacade_get_selection_rect_json: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_symmetry_mode: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_telemetry_snapshot_json: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_textures_json: (a: number) => [number, number];
  readonly wasmaladynenginefacade_get_undo_count: (a: number) => number;
  readonly wasmaladynenginefacade_get_width: (a: number) => number;
  readonly wasmaladynenginefacade_has_open_document: (a: number) => number;
  readonly wasmaladynenginefacade_has_selection: (a: number) => number;
  readonly wasmaladynenginefacade_import_lumen_package: (a: number, b: number, c: number) => [number, number];
  readonly wasmaladynenginefacade_import_raster_image_rgba: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
  readonly wasmaladynenginefacade_invert_active_layer_colors: (a: number) => void;
  readonly wasmaladynenginefacade_invert_selection: (a: number) => void;
  readonly wasmaladynenginefacade_is_group: (a: number, b: number) => number;
  readonly wasmaladynenginefacade_merge_layer_down: (a: number, b: number) => number;
  readonly wasmaladynenginefacade_move_stroke: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
  readonly wasmaladynenginefacade_new: (a: number, b: number, c: number, d: number) => number;
  readonly wasmaladynenginefacade_recomposite_full_document: (a: number) => void;
  readonly wasmaladynenginefacade_recomposite_region: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
  readonly wasmaladynenginefacade_redo: (a: number) => number;
  readonly wasmaladynenginefacade_render_export_buffer: (a: number, b: number, c: number, d: number, e: number) => [number, number];
  readonly wasmaladynenginefacade_reorder_layer: (a: number, b: number, c: number) => number;
  readonly wasmaladynenginefacade_resize_canvas_dimensions: (a: number, b: number, c: number) => void;
  readonly wasmaladynenginefacade_rotate_document_180: (a: number) => void;
  readonly wasmaladynenginefacade_sample_eyedropper_color: (a: number, b: number, c: number) => [number, number];
  readonly wasmaladynenginefacade_set_active_color: (a: number, b: number, c: number, d: number, e: number) => void;
  readonly wasmaladynenginefacade_set_active_layer_uid: (a: number, b: number) => void;
  readonly wasmaladynenginefacade_set_active_preset_id: (a: number, b: number, c: number) => void;
  readonly wasmaladynenginefacade_set_color_space: (a: number, b: number, c: number) => void;
  readonly wasmaladynenginefacade_set_document_name: (a: number, b: number, c: number) => void;
  readonly wasmaladynenginefacade_set_group_pass_through: (a: number, b: number, c: number) => number;
  readonly wasmaladynenginefacade_set_icc_profile: (a: number, b: number, c: number) => void;
  readonly wasmaladynenginefacade_set_layer_alpha_lock: (a: number, b: number, c: number) => void;
  readonly wasmaladynenginefacade_set_layer_blend_mode: (a: number, b: number, c: number, d: number) => void;
  readonly wasmaladynenginefacade_set_layer_clipping_mask: (a: number, b: number, c: number) => void;
  readonly wasmaladynenginefacade_set_layer_collapsed: (a: number, b: number, c: number) => number;
  readonly wasmaladynenginefacade_set_layer_locked: (a: number, b: number, c: number) => void;
  readonly wasmaladynenginefacade_set_layer_name: (a: number, b: number, c: number, d: number) => void;
  readonly wasmaladynenginefacade_set_layer_opacity: (a: number, b: number, c: number) => void;
  readonly wasmaladynenginefacade_set_layer_parent: (a: number, b: number, c: number) => number;
  readonly wasmaladynenginefacade_set_layer_visible: (a: number, b: number, c: number) => void;
  readonly wasmaladynenginefacade_set_paper_color: (a: number, b: number, c: number, d: number, e: number) => void;
  readonly wasmaladynenginefacade_set_paper_texture: (a: number, b: number, c: number, d: number) => void;
  readonly wasmaladynenginefacade_set_paper_visible: (a: number, b: number) => void;
  readonly wasmaladynenginefacade_set_pressure_calibration: (a: number, b: number, c: number, d: number) => void;
  readonly wasmaladynenginefacade_set_secondary_color: (a: number, b: number, c: number, d: number, e: number) => void;
  readonly wasmaladynenginefacade_set_selection_rect: (a: number, b: number, c: number, d: number, e: number) => void;
  readonly wasmaladynenginefacade_set_symmetry_mode: (a: number, b: number, c: number) => void;
  readonly wasmaladynenginefacade_tick_stroke_catchup: (a: number, b: number) => number;
  readonly wasmaladynenginefacade_undo: (a: number) => number;
  readonly wasmaladynenginefacade_update_active_preset_json: (a: number, b: number, c: number) => number;
  readonly wasmaladynenginefacade_update_layer_properties: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number, n: number) => void;
  readonly __wbindgen_export_0: WebAssembly.Table;
  readonly __wbindgen_malloc: (a: number, b: number) => number;
  readonly __wbindgen_free: (a: number, b: number, c: number) => void;
  readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
  readonly __externref_table_dealloc: (a: number) => void;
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

export function getWasmMemory(): WebAssembly.Memory | null;
