let wasm;

const cachedTextDecoder = (typeof TextDecoder !== 'undefined' ? new TextDecoder('utf-8', { ignoreBOM: true, fatal: true }) : { decode: () => { throw Error('TextDecoder not available') } } );

if (typeof TextDecoder !== 'undefined') { cachedTextDecoder.decode(); };

let cachedUint8ArrayMemory0 = null;

function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
        cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
}

function getStringFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return cachedTextDecoder.decode(getUint8ArrayMemory0().subarray(ptr, ptr + len));
}
/**
 * @param {number} byte_val
 * @returns {number}
 */
export function wasm_srgb8_to_linear(byte_val) {
    const ret = wasm.wasm_srgb8_to_linear(byte_val);
    return ret;
}

/**
 * @param {number} ix
 * @param {number} iy
 * @param {number} seed
 * @returns {number}
 */
export function wasm_deterministic_noise_2d(ix, iy, seed) {
    const ret = wasm.wasm_deterministic_noise_2d(ix, iy, seed);
    return ret;
}

/**
 * @param {number} linear_val
 * @returns {number}
 */
export function wasm_linear_to_srgb8(linear_val) {
    const ret = wasm.wasm_linear_to_srgb8(linear_val);
    return ret;
}

let WASM_VECTOR_LEN = 0;

function passArray8ToWasm0(arg, malloc) {
    const ptr = malloc(arg.length * 1, 1) >>> 0;
    getUint8ArrayMemory0().set(arg, ptr / 1);
    WASM_VECTOR_LEN = arg.length;
    return ptr;
}
/**
 * @param {Uint8Array} buffer
 * @returns {string}
 */
export function wasm_fnv1a_hash_bytes(buffer) {
    let deferred2_0;
    let deferred2_1;
    try {
        const ptr0 = passArray8ToWasm0(buffer, wasm.__wbindgen_malloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasm_fnv1a_hash_bytes(ptr0, len0);
        deferred2_0 = ret[0];
        deferred2_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
    } finally {
        wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
    }
}

const cachedTextEncoder = (typeof TextEncoder !== 'undefined' ? new TextEncoder('utf-8') : { encode: () => { throw Error('TextEncoder not available') } } );

const encodeString = (typeof cachedTextEncoder.encodeInto === 'function'
    ? function (arg, view) {
    return cachedTextEncoder.encodeInto(arg, view);
}
    : function (arg, view) {
    const buf = cachedTextEncoder.encode(arg);
    view.set(buf);
    return {
        read: arg.length,
        written: buf.length
    };
});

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
        const ret = encodeString(arg, view);

        offset += ret.written;
        ptr = realloc(ptr, len, offset, 1) >>> 0;
    }

    WASM_VECTOR_LEN = offset;
    return ptr;
}

function getArrayU8FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint8ArrayMemory0().subarray(ptr / 1, ptr / 1 + len);
}

function isLikeNone(x) {
    return x === undefined || x === null;
}

function takeFromExternrefTable0(idx) {
    const value = wasm.__wbindgen_export_0.get(idx);
    wasm.__externref_table_dealloc(idx);
    return value;
}

let cachedFloat64ArrayMemory0 = null;

function getFloat64ArrayMemory0() {
    if (cachedFloat64ArrayMemory0 === null || cachedFloat64ArrayMemory0.byteLength === 0) {
        cachedFloat64ArrayMemory0 = new Float64Array(wasm.memory.buffer);
    }
    return cachedFloat64ArrayMemory0;
}

function getArrayF64FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getFloat64ArrayMemory0().subarray(ptr / 8, ptr / 8 + len);
}

const WasmAladynEngineFacadeFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmaladynenginefacade_free(ptr >>> 0, 1));

export class WasmAladynEngineFacade {

    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmAladynEngineFacadeFinalization.unregister(this);
        return ptr;
    }

    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmaladynenginefacade_free(ptr, 0);
    }
    end_stroke() {
        wasm.wasmaladynenginefacade_end_stroke(this.__wbg_ptr);
    }
    /**
     * @returns {number}
     */
    get_height() {
        const ret = wasm.wasmaladynenginefacade_get_height(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @param {number} x
     * @param {number} y
     * @param {number} pressure
     * @param {number} tilt_x
     * @param {number} tilt_y
     * @param {number} timestamp_ms
     * @param {boolean} defer_recomposite
     */
    move_stroke(x, y, pressure, tilt_x, tilt_y, timestamp_ms, defer_recomposite) {
        wasm.wasmaladynenginefacade_move_stroke(this.__wbg_ptr, x, y, pressure, tilt_x, tilt_y, timestamp_ms, defer_recomposite);
    }
    /**
     * @param {number} x
     * @param {number} y
     * @param {number} pressure
     * @param {number} tilt_x
     * @param {number} tilt_y
     * @param {number} timestamp_ms
     */
    begin_stroke(x, y, pressure, tilt_x, tilt_y, timestamp_ms) {
        wasm.wasmaladynenginefacade_begin_stroke(this.__wbg_ptr, x, y, pressure, tilt_x, tilt_y, timestamp_ms);
    }
    /**
     * @param {number} uid
     * @returns {boolean}
     */
    delete_layer(uid) {
        const ret = wasm.wasmaladynenginefacade_delete_layer(this.__wbg_ptr, uid);
        return ret !== 0;
    }
    cancel_stroke() {
        wasm.wasmaladynenginefacade_cancel_stroke(this.__wbg_ptr);
    }
    /**
     * @param {number} group_uid
     * @returns {boolean}
     */
    flatten_group(group_uid) {
        const ret = wasm.wasmaladynenginefacade_flatten_group(this.__wbg_ptr, group_uid);
        return ret !== 0;
    }
    /**
     * @returns {boolean}
     */
    has_selection() {
        const ret = wasm.wasmaladynenginefacade_has_selection(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @param {number} uid
     * @param {boolean} direction_up
     * @returns {boolean}
     */
    reorder_layer(uid, direction_up) {
        const ret = wasm.wasmaladynenginefacade_reorder_layer(this.__wbg_ptr, uid, direction_up);
        return ret !== 0;
    }
    close_document() {
        wasm.wasmaladynenginefacade_close_document(this.__wbg_ptr);
    }
    /**
     * @returns {number}
     */
    get_redo_count() {
        const ret = wasm.wasmaladynenginefacade_get_redo_count(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    get_undo_count() {
        const ret = wasm.wasmaladynenginefacade_get_undo_count(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @param {number} uid
     * @param {string} name
     */
    set_layer_name(uid, name) {
        const ptr0 = passStringToWasm0(name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.wasmaladynenginefacade_set_layer_name(this.__wbg_ptr, uid, ptr0, len0);
    }
    clear_selection() {
        wasm.wasmaladynenginefacade_clear_selection(this.__wbg_ptr);
    }
    /**
     * @param {number} uid
     * @returns {number | undefined}
     */
    duplicate_layer(uid) {
        const ret = wasm.wasmaladynenginefacade_duplicate_layer(this.__wbg_ptr, uid);
        return ret === 0x100000001 ? undefined : ret;
    }
    /**
     * @returns {string}
     */
    get_color_space() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_get_color_space(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    get_icc_profile() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_get_icc_profile(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {Uint8Array}
     */
    get_paper_color() {
        const ret = wasm.wasmaladynenginefacade_get_paper_color(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * @param {string} cs_str
     */
    set_color_space(cs_str) {
        const ptr0 = passStringToWasm0(cs_str, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.wasmaladynenginefacade_set_color_space(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * @param {string} icc_str
     */
    set_icc_profile(icc_str) {
        const ptr0 = passStringToWasm0(icc_str, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.wasmaladynenginefacade_set_icc_profile(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * @param {number} r
     * @param {number} g
     * @param {number} b
     * @param {number} a
     */
    set_paper_color(r, g, b, a) {
        wasm.wasmaladynenginefacade_set_paper_color(this.__wbg_ptr, r, g, b, a);
    }
    /**
     * @param {number} px
     */
    expand_selection(px) {
        wasm.wasmaladynenginefacade_expand_selection(this.__wbg_ptr, px);
    }
    /**
     * @returns {Uint8Array}
     */
    get_active_color() {
        const ret = wasm.wasmaladynenginefacade_get_active_color(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * @returns {string}
     */
    get_presets_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_get_presets_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    invert_selection() {
        wasm.wasmaladynenginefacade_invert_selection(this.__wbg_ptr);
    }
    /**
     * @param {number} uid
     * @returns {boolean}
     */
    merge_layer_down(uid) {
        const ret = wasm.wasmaladynenginefacade_merge_layer_down(this.__wbg_ptr, uid);
        return ret !== 0;
    }
    /**
     * @param {number} r
     * @param {number} g
     * @param {number} b
     * @param {number} a
     */
    set_active_color(r, g, b, a) {
        wasm.wasmaladynenginefacade_set_active_color(this.__wbg_ptr, r, g, b, a);
    }
    /**
     * @param {number} uid
     * @param {boolean} locked
     */
    set_layer_locked(uid, locked) {
        wasm.wasmaladynenginefacade_set_layer_locked(this.__wbg_ptr, uid, locked);
    }
    /**
     * @param {number} uid
     * @param {number | null} [parent_uid]
     * @returns {boolean}
     */
    set_layer_parent(uid, parent_uid) {
        const ret = wasm.wasmaladynenginefacade_set_layer_parent(this.__wbg_ptr, uid, isLikeNone(parent_uid) ? 0x100000001 : (parent_uid) >>> 0);
        return ret !== 0;
    }
    /**
     * @returns {string}
     */
    get_document_name() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_get_document_name(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {boolean}
     */
    get_paper_visible() {
        const ret = wasm.wasmaladynenginefacade_get_paper_visible(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @returns {string}
     */
    get_symmetry_mode() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_get_symmetry_mode(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    get_textures_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_get_textures_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {boolean}
     */
    has_open_document() {
        const ret = wasm.wasmaladynenginefacade_has_open_document(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @param {string} name
     */
    set_document_name(name) {
        const ptr0 = passStringToWasm0(name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.wasmaladynenginefacade_set_document_name(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * @param {number} uid
     * @param {number} opacity
     */
    set_layer_opacity(uid, opacity) {
        wasm.wasmaladynenginefacade_set_layer_opacity(this.__wbg_ptr, uid, opacity);
    }
    /**
     * @param {number} uid
     * @param {boolean} visible
     */
    set_layer_visible(uid, visible) {
        wasm.wasmaladynenginefacade_set_layer_visible(this.__wbg_ptr, uid, visible);
    }
    /**
     * @param {string} texture_id
     * @param {number} strength
     */
    set_paper_texture(texture_id, strength) {
        const ptr0 = passStringToWasm0(texture_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.wasmaladynenginefacade_set_paper_texture(this.__wbg_ptr, ptr0, len0, strength);
    }
    /**
     * @param {boolean} visible
     */
    set_paper_visible(visible) {
        wasm.wasmaladynenginefacade_set_paper_visible(this.__wbg_ptr, visible);
    }
    /**
     * @param {string} mode_str
     */
    set_symmetry_mode(mode_str) {
        const ptr0 = passStringToWasm0(mode_str, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.wasmaladynenginefacade_set_symmetry_mode(this.__wbg_ptr, ptr0, len0);
    }
    clear_active_layer() {
        wasm.wasmaladynenginefacade_clear_active_layer(this.__wbg_ptr);
    }
    /**
     * @param {number} x
     * @param {number} y
     * @param {number} tolerance
     */
    execute_flood_fill(x, y, tolerance) {
        wasm.wasmaladynenginefacade_execute_flood_fill(this.__wbg_ptr, x, y, tolerance);
    }
    /**
     * @param {number} x
     * @param {number} y
     * @param {number} width
     * @param {number} height
     * @param {boolean} compute_hash
     */
    recomposite_region(x, y, width, height, compute_hash) {
        wasm.wasmaladynenginefacade_recomposite_region(this.__wbg_ptr, x, y, width, height, compute_hash);
    }
    /**
     * @param {number} x
     * @param {number} y
     * @param {number} width
     * @param {number} height
     */
    set_selection_rect(x, y, width, height) {
        wasm.wasmaladynenginefacade_set_selection_rect(this.__wbg_ptr, x, y, width, height);
    }
    /**
     * @returns {Uint8Array}
     */
    get_secondary_color() {
        const ret = wasm.wasmaladynenginefacade_get_secondary_color(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    rotate_document_180() {
        wasm.wasmaladynenginefacade_rotate_document_180(this.__wbg_ptr);
    }
    /**
     * @param {number} uid
     * @param {boolean} collapsed
     * @returns {boolean}
     */
    set_layer_collapsed(uid, collapsed) {
        const ret = wasm.wasmaladynenginefacade_set_layer_collapsed(this.__wbg_ptr, uid, collapsed);
        return ret !== 0;
    }
    /**
     * @param {number} r
     * @param {number} g
     * @param {number} b
     * @param {number} a
     */
    set_secondary_color(r, g, b, a) {
        wasm.wasmaladynenginefacade_set_secondary_color(this.__wbg_ptr, r, g, b, a);
    }
    /**
     * @param {number} current_time_ms
     * @returns {boolean}
     */
    tick_stroke_catchup(current_time_ms) {
        const ret = wasm.wasmaladynenginefacade_tick_stroke_catchup(this.__wbg_ptr, current_time_ms);
        return ret !== 0;
    }
    /**
     * @param {string} spec_json
     * @returns {boolean}
     */
    create_document_json(spec_json) {
        const ptr0 = passStringToWasm0(spec_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasmaladynenginefacade_create_document_json(this.__wbg_ptr, ptr0, len0);
        return ret !== 0;
    }
    /**
     * @returns {string}
     */
    export_lumen_package() {
        let deferred2_0;
        let deferred2_1;
        try {
            const ret = wasm.wasmaladynenginefacade_export_lumen_package(this.__wbg_ptr);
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
     * @param {boolean} horizontal
     */
    flip_document_pixels(horizontal) {
        wasm.wasmaladynenginefacade_flip_document_pixels(this.__wbg_ptr, horizontal);
    }
    /**
     * @returns {number}
     */
    get_active_layer_uid() {
        const ret = wasm.wasmaladynenginefacade_get_active_layer_uid(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {string}
     */
    get_active_preset_id() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_get_active_preset_id(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    get_paper_texture_id() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_get_paper_texture_id(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @param {string} json_string
     */
    import_lumen_package(json_string) {
        const ptr0 = passStringToWasm0(json_string, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasmaladynenginefacade_import_lumen_package(this.__wbg_ptr, ptr0, len0);
        if (ret[1]) {
            throw takeFromExternrefTable0(ret[0]);
        }
    }
    /**
     * @param {boolean | null} [include_paper]
     * @param {boolean | null} [only_active_layer]
     * @param {number | null} [scale]
     * @returns {Uint8Array}
     */
    render_export_buffer(include_paper, only_active_layer, scale) {
        const ret = wasm.wasmaladynenginefacade_render_export_buffer(this.__wbg_ptr, isLikeNone(include_paper) ? 0xFFFFFF : include_paper ? 1 : 0, isLikeNone(only_active_layer) ? 0xFFFFFF : only_active_layer ? 1 : 0, !isLikeNone(scale), isLikeNone(scale) ? 0 : scale);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * @param {number} uid
     */
    set_active_layer_uid(uid) {
        wasm.wasmaladynenginefacade_set_active_layer_uid(this.__wbg_ptr, uid);
    }
    /**
     * @param {string} id
     */
    set_active_preset_id(id) {
        const ptr0 = passStringToWasm0(id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.wasmaladynenginefacade_set_active_preset_id(this.__wbg_ptr, ptr0, len0);
    }
    /**
     * @param {number} uid
     * @param {boolean} alpha_lock
     */
    set_layer_alpha_lock(uid, alpha_lock) {
        wasm.wasmaladynenginefacade_set_layer_alpha_lock(this.__wbg_ptr, uid, alpha_lock);
    }
    /**
     * @param {number} uid
     * @param {string} mode_str
     */
    set_layer_blend_mode(uid, mode_str) {
        const ptr0 = passStringToWasm0(mode_str, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        wasm.wasmaladynenginefacade_set_layer_blend_mode(this.__wbg_ptr, uid, ptr0, len0);
    }
    /**
     * @returns {number}
     */
    composited_buffer_len() {
        const ret = wasm.wasmaladynenginefacade_composited_buffer_len(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    composited_buffer_ptr() {
        const ret = wasm.wasmaladynenginefacade_composited_buffer_ptr(this.__wbg_ptr);
        return ret >>> 0;
    }
    flatten_visible_layers() {
        wasm.wasmaladynenginefacade_flatten_visible_layers(this.__wbg_ptr);
    }
    /**
     * @returns {string}
     */
    get_active_preset_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_get_active_preset_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {boolean}
     */
    get_selection_inverted() {
        const ret = wasm.wasmaladynenginefacade_get_selection_inverted(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @param {number} uid
     * @param {boolean} pass_through
     * @returns {boolean}
     */
    set_group_pass_through(uid, pass_through) {
        const ret = wasm.wasmaladynenginefacade_set_group_pass_through(this.__wbg_ptr, uid, pass_through);
        return ret !== 0;
    }
    /**
     * @returns {string}
     */
    get_selection_rect_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_get_selection_rect_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @param {number} x
     * @param {number} y
     * @returns {Uint8Array}
     */
    sample_eyedropper_color(x, y) {
        const ret = wasm.wasmaladynenginefacade_sample_eyedropper_color(this.__wbg_ptr, x, y);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * @param {number} uid
     * @param {boolean} clipping_mask
     */
    set_layer_clipping_mask(uid, clipping_mask) {
        wasm.wasmaladynenginefacade_set_layer_clipping_mask(this.__wbg_ptr, uid, clipping_mask);
    }
    /**
     * @param {number} uid
     * @param {string | null} [name]
     * @param {boolean | null} [visible]
     * @param {boolean | null} [locked]
     * @param {boolean | null} [alpha_lock]
     * @param {boolean | null} [clipping_mask]
     * @param {number | null} [opacity]
     * @param {string | null} [blend_mode]
     * @param {number | null} [parent_uid]
     * @param {boolean | null} [collapsed]
     */
    update_layer_properties(uid, name, visible, locked, alpha_lock, clipping_mask, opacity, blend_mode, parent_uid, collapsed) {
        var ptr0 = isLikeNone(name) ? 0 : passStringToWasm0(name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len0 = WASM_VECTOR_LEN;
        var ptr1 = isLikeNone(blend_mode) ? 0 : passStringToWasm0(blend_mode, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len1 = WASM_VECTOR_LEN;
        wasm.wasmaladynenginefacade_update_layer_properties(this.__wbg_ptr, uid, ptr0, len0, isLikeNone(visible) ? 0xFFFFFF : visible ? 1 : 0, isLikeNone(locked) ? 0xFFFFFF : locked ? 1 : 0, isLikeNone(alpha_lock) ? 0xFFFFFF : alpha_lock ? 1 : 0, isLikeNone(clipping_mask) ? 0xFFFFFF : clipping_mask ? 1 : 0, !isLikeNone(opacity), isLikeNone(opacity) ? 0 : opacity, ptr1, len1, isLikeNone(parent_uid) ? 0x100000001 : (parent_uid) >>> 0, isLikeNone(collapsed) ? 0xFFFFFF : collapsed ? 1 : 0);
    }
    /**
     * @returns {string}
     */
    get_layers_metadata_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_get_layers_metadata_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @param {number} width
     * @param {number} height
     * @param {Uint8Array} rgba_bytes
     * @param {string | null} [document_name]
     */
    import_raster_image_rgba(width, height, rgba_bytes, document_name) {
        const ptr0 = passArray8ToWasm0(rgba_bytes, wasm.__wbindgen_malloc);
        const len0 = WASM_VECTOR_LEN;
        var ptr1 = isLikeNone(document_name) ? 0 : passStringToWasm0(document_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len1 = WASM_VECTOR_LEN;
        wasm.wasmaladynenginefacade_import_raster_image_rgba(this.__wbg_ptr, width, height, ptr0, len0, ptr1, len1);
    }
    /**
     * @param {number} new_width
     * @param {number} new_height
     */
    resize_canvas_dimensions(new_width, new_height) {
        wasm.wasmaladynenginefacade_resize_canvas_dimensions(this.__wbg_ptr, new_width, new_height);
    }
    /**
     * @param {number} floor
     * @param {number} ceiling
     * @param {number} gamma
     */
    set_pressure_calibration(floor, ceiling, gamma) {
        wasm.wasmaladynenginefacade_set_pressure_calibration(this.__wbg_ptr, floor, ceiling, gamma);
    }
    flush_pending_recomposite() {
        wasm.wasmaladynenginefacade_flush_pending_recomposite(this.__wbg_ptr);
    }
    /**
     * @returns {Float64Array | undefined}
     */
    get_active_stroke_tip_pos() {
        const ret = wasm.wasmaladynenginefacade_get_active_stroke_tip_pos(this.__wbg_ptr);
        let v1;
        if (ret[0] !== 0) {
            v1 = getArrayF64FromWasm0(ret[0], ret[1]).slice();
            wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
        }
        return v1;
    }
    /**
     * @returns {string}
     */
    get_all_active_tiles_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_get_all_active_tiles_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    get_last_damage_rect_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_get_last_damage_rect_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    recomposite_full_document() {
        wasm.wasmaladynenginefacade_recomposite_full_document(this.__wbg_ptr);
    }
    /**
     * @param {string} patch_json
     * @returns {boolean}
     */
    update_active_preset_json(patch_json) {
        const ptr0 = passStringToWasm0(patch_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasmaladynenginefacade_update_active_preset_json(this.__wbg_ptr, ptr0, len0);
        return ret !== 0;
    }
    /**
     * @param {number} uid
     * @param {number} thumb_w
     * @param {number} thumb_h
     * @returns {Uint8Array}
     */
    get_layer_thumbnail_pixels(uid, thumb_w, thumb_h) {
        const ret = wasm.wasmaladynenginefacade_get_layer_thumbnail_pixels(this.__wbg_ptr, uid, thumb_w, thumb_h);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * @returns {number}
     */
    get_paper_texture_strength() {
        const ret = wasm.wasmaladynenginefacade_get_paper_texture_strength(this.__wbg_ptr);
        return ret;
    }
    invert_active_layer_colors() {
        wasm.wasmaladynenginefacade_invert_active_layer_colors(this.__wbg_ptr);
    }
    /**
     * @returns {string}
     */
    get_telemetry_snapshot_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_get_telemetry_snapshot_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @returns {string}
     */
    get_pressure_calibration_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_get_pressure_calibration_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    fill_active_layer_or_selection() {
        wasm.wasmaladynenginefacade_fill_active_layer_or_selection(this.__wbg_ptr);
    }
    /**
     * @returns {string}
     */
    consume_pending_damage_rect_json() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.wasmaladynenginefacade_consume_pending_damage_rect_json(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * @param {number} width
     * @param {number} height
     * @param {boolean} seed_starter_artwork
     * @param {boolean} start_with_open_document
     */
    constructor(width, height, seed_starter_artwork, start_with_open_document) {
        const ret = wasm.wasmaladynenginefacade_new(width, height, seed_starter_artwork, start_with_open_document);
        this.__wbg_ptr = ret >>> 0;
        WasmAladynEngineFacadeFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * @returns {boolean}
     */
    redo() {
        const ret = wasm.wasmaladynenginefacade_redo(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @returns {boolean}
     */
    undo() {
        const ret = wasm.wasmaladynenginefacade_undo(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @returns {number}
     */
    get_dpi() {
        const ret = wasm.wasmaladynenginefacade_get_dpi(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {boolean}
     */
    can_redo() {
        const ret = wasm.wasmaladynenginefacade_can_redo(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @returns {boolean}
     */
    can_undo() {
        const ret = wasm.wasmaladynenginefacade_can_undo(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @param {number} uid
     * @returns {boolean}
     */
    is_group(uid) {
        const ret = wasm.wasmaladynenginefacade_is_group(this.__wbg_ptr, uid);
        return ret !== 0;
    }
    /**
     * @param {string | null} [name]
     * @param {number | null} [parent_uid]
     * @returns {number}
     */
    add_group(name, parent_uid) {
        var ptr0 = isLikeNone(name) ? 0 : passStringToWasm0(name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasmaladynenginefacade_add_group(this.__wbg_ptr, ptr0, len0, isLikeNone(parent_uid) ? 0x100000001 : (parent_uid) >>> 0);
        return ret >>> 0;
    }
    /**
     * @param {string | null} [name]
     * @param {number | null} [parent_uid]
     * @returns {number}
     */
    add_layer(name, parent_uid) {
        var ptr0 = isLikeNone(name) ? 0 : passStringToWasm0(name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        var len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasmaladynenginefacade_add_layer(this.__wbg_ptr, ptr0, len0, isLikeNone(parent_uid) ? 0x100000001 : (parent_uid) >>> 0);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    get_width() {
        const ret = wasm.wasmaladynenginefacade_get_width(this.__wbg_ptr);
        return ret >>> 0;
    }
}

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);

            } catch (e) {
                if (module.headers.get('Content-Type') != 'application/wasm') {
                    console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                } else {
                    throw e;
                }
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
}

function __wbg_get_imports() {
    const imports = {};
    imports.wbg = {};
    imports.wbg.__wbg_now_496313d607efcdf3 = function() {
        const ret = performance.now();
        return ret;
    };
    imports.wbg.__wbindgen_init_externref_table = function() {
        const table = wasm.__wbindgen_export_0;
        const offset = table.grow(4);
        table.set(0, undefined);
        table.set(offset + 0, undefined);
        table.set(offset + 1, null);
        table.set(offset + 2, true);
        table.set(offset + 3, false);
        ;
    };
    imports.wbg.__wbindgen_string_new = function(arg0, arg1) {
        const ret = getStringFromWasm0(arg0, arg1);
        return ret;
    };
    imports.wbg.__wbindgen_throw = function(arg0, arg1) {
        throw new Error(getStringFromWasm0(arg0, arg1));
    };

    return imports;
}

function __wbg_init_memory(imports, memory) {

}

function __wbg_finalize_init(instance, module) {
    wasm = instance.exports;
    __wbg_init.__wbindgen_wasm_module = module;
    cachedFloat64ArrayMemory0 = null;
    cachedUint8ArrayMemory0 = null;


    wasm.__wbindgen_start();
    return wasm;
}

function initSync(module) {
    if (wasm !== undefined) return wasm;


    if (typeof module !== 'undefined') {
        if (Object.getPrototypeOf(module) === Object.prototype) {
            ({module} = module)
        } else {
            console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
        }
    }

    const imports = __wbg_get_imports();

    __wbg_init_memory(imports);

    if (!(module instanceof WebAssembly.Module)) {
        module = new WebAssembly.Module(module);
    }

    const instance = new WebAssembly.Instance(module, imports);

    return __wbg_finalize_init(instance, module);
}

async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;


    if (typeof module_or_path !== 'undefined') {
        if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
            ({module_or_path} = module_or_path)
        } else {
            console.warn('using deprecated parameters for the initialization function; pass a single object instead')
        }
    }

    if (typeof module_or_path === 'undefined') {
        module_or_path = new URL('aladyn_engine_bg.wasm', import.meta.url);
    }
    const imports = __wbg_get_imports();

    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }

    __wbg_init_memory(imports);

    const { instance, module } = await __wbg_load(await module_or_path, imports);

    return __wbg_finalize_init(instance, module);
}

export { initSync };
export default __wbg_init;

export function getWasmMemory() { return wasm ? wasm.memory : null; }
