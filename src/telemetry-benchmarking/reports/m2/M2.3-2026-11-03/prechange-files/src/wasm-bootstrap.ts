/**
 * Loads the application module only after the Engine WASM initialization attempt settles.
 *
 * Importing the UI eagerly evaluates its module graph, including the singleton
 * EngineBridgeClient. Delaying that import lets the singleton select WASM when
 * initialization succeeds, while still allowing the TypeScript fallback on failure.
 */
export async function loadApplicationAfterWasmInitialization<T>(
  initializeWasm: () => Promise<unknown>,
  loadApplication: () => Promise<T>,
  onInitializationError: (error: unknown) => void = () => undefined
): Promise<T> {
  try {
    await initializeWasm();
  } catch (error) {
    onInitializationError(error);
  }

  return loadApplication();
}
