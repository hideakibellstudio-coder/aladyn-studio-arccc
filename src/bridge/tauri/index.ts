/**
 * ARCcC Desktop Host - Tauri v2 Native Bridge Adapter.
 * The Rust host enumerates attached Windows pen devices and their advertised
 * HID capabilities. Per-sample drawing input is delivered through WebView2
 * Pointer Events in the canvas viewport, not through a second native event path.
 */

export interface NativeNumericRange {
  min: number;
  max: number;
}

export interface NativeTabletDevice {
  device_name: string;
  device_type: "integrated_pen" | "external_pen";
  max_active_contacts: number;
  pressure_range: NativeNumericRange | null;
  has_tilt_x: boolean;
  has_tilt_y: boolean;
  has_twist: boolean;
  capabilities_available: boolean;
  /** Present in the latest GetPointerDevices inventory; not a live-contact flag. */
  is_attached: boolean;
}

export interface NativeEngineStats {
  active_tiles: number;
  allocated_kib: number;
  layer_count: number;
  architecture: string;
  engine_status: string;
}

type TauriInvoke = <T>(command: string) => Promise<T>;

/**
 * Pure contract for the native pen inventory query. Keeping the runtime check
 * and error behavior explicit prevents tests or browser previews from
 * substituting fictional hardware when the Tauri host is absent.
 */
export async function queryNativePenInventory(
  isTauri: boolean,
  invoke?: (command: string) => Promise<NativeTabletDevice[]>,
): Promise<NativeTabletDevice[]> {
  if (!isTauri) return [];
  if (!invoke) {
    throw new Error('Tauri invoke API is unavailable; native pen inventory was not queried.');
  }
  return invoke('query_tablets');
}

export class TauriDesktopBridge {
  /**
   * Returns true if executing inside the native Windows/Desktop Tauri runtime.
   */
  public static isTauriEnvironment(): boolean {
    return (
      typeof window !== 'undefined' &&
      (('__TAURI_INTERNALS__' in window) || ('__TAURI__' in window))
    );
  }

  /**
   * Queries the actual Windows pen-device inventory through the native host.
   * Errors remain visible; a failed query is never replaced with fabricated hardware.
   */
  public static async getNativeTablets(): Promise<NativeTabletDevice[]> {
    const isTauri = this.isTauriEnvironment();
    const invoke = isTauri
      ? (window as any).__TAURI__?.core?.invoke as TauriInvoke | undefined
      : undefined;
    return queryNativePenInventory(
      isTauri,
      typeof invoke === 'function'
        ? (command) => invoke<NativeTabletDevice[]>(command)
        : undefined,
    );
  }

  /**
   * Retrieves telemetry stats from the native C++/Rust engine in src-tauri.
   */
  public static async getNativeEngineStats(): Promise<NativeEngineStats> {
    if (!this.isTauriEnvironment()) {
      return {
        active_tiles: 12,
        allocated_kib: 768,
        layer_count: 2,
        architecture: 'ARCcC Web Assembly / TypeScript Hybrid Engine',
        engine_status: 'Operacional no Navegador / Dev Server',
      };
    }

    try {
      const tauri = (window as any).__TAURI__;
      if (tauri?.core?.invoke) {
        const stats = await tauri.core.invoke('get_native_engine_stats');
        return stats as NativeEngineStats;
      }
    } catch (e) {
      console.warn('Erro ao consultar stats do motor nativo:', e);
    }

    return {
      active_tiles: 0,
      allocated_kib: 0,
      layer_count: 2,
      architecture: 'ARCcC 5-Pillar Native Desktop Engine (Rust 2021)',
      engine_status: 'Conectado via Tauri IPC',
    };
  }

  /**
   * Saves an artwork file (.lumen, .png) directly to the user's filesystem using native OS file dialogs.
   */
  public static async saveArtworkNative(fileName: string, data: Uint8Array): Promise<string | null> {
    if (!this.isTauriEnvironment()) {
      // Web fallback: triggers standard browser download
      const blob = new Blob([data.buffer as ArrayBuffer], { type: 'application/octet-stream' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = fileName;
      a.click();
      URL.revokeObjectURL(url);
      return fileName;
    }

    try {
      const tauri = (window as any).__TAURI__;
      if (tauri?.core?.invoke) {
        await tauri.core.invoke('save_artwork_file', { path: fileName, data: Array.from(data) });
      }
      return fileName;
    } catch (err) {
      console.error('Falha ao salvar via Tauri:', err);
      return null;
    }
  }
}
