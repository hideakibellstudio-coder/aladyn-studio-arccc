/**
 * ARCcC Pillar 4 - Native MCP Audit Entry Point
 *
 * The former Node runner constructed EngineBridgeClient directly. That
 * executed the legacy TypeScript/WASM engine and was not evidence about the
 * Tauri-owned Rust session. It is intentionally fail-closed until this entry
 * point is backed by a real NativeEngineSession/Tauri IPC harness.
 */
console.error(
  "[MCP Audit] Disabled: the legacy Node runner would create a second engine runtime. " +
  "Native MCP validation must use the Tauri NativeEngineSession protocol; that harness is not implemented yet.",
);
process.exitCode = 2;
