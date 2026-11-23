import type { StudioBridge } from "./boundary/contracts";

let installedBridge: StudioBridge | null = null;

/**
 * Installs the one authoritative UI bridge for the lifetime of this WebView.
 * Duplicate installation is always rejected, even when the same instance is
 * supplied twice; startup ordering must be explicit and testable.
 */
export function installStudioBridge(bridge: StudioBridge): void {
  if (installedBridge !== null) {
    throw new Error(
      "[StudioBridgeRuntime] A StudioBridge is already installed; a second owner is forbidden.",
    );
  }
  installedBridge = bridge;
}

export function getStudioBridge(): StudioBridge {
  if (installedBridge === null) {
    throw new Error(
      "[StudioBridgeRuntime] The native StudioBridge must be bootstrapped before the UI is imported.",
    );
  }
  return installedBridge;
}

export function isStudioBridgeInstalled(): boolean {
  return installedBridge !== null;
}
