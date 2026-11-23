import type { StudioBridge } from "../../../bridge/boundary/contracts";

function isPromiseLike<T>(value: unknown): value is PromiseLike<T> {
  return (
    (typeof value === "object" && value !== null) ||
    typeof value === "function"
  ) && typeof (value as { then?: unknown }).then === "function";
}

/**
 * UI event handlers historically invoked a synchronous bridge and did not
 * await its return value. Native mutations are asynchronous. Attach a
 * diagnostic rejection observer at the React boundary while returning the
 * original Promise unchanged, so explicit callers (MCP/tests) still observe
 * and can assert failures.
 */
export function createObservedUiBridge(
  bridge: StudioBridge,
  onError: (method: string, error: unknown) => void = (method, error) => {
    console.error(`[Studio UI] Native bridge operation "${method}" failed:`, error);
  },
): StudioBridge {
  return new Proxy(bridge, {
    get(target, property) {
      const value = Reflect.get(target, property, target);
      if (typeof value !== "function") return value;

      return (...args: unknown[]) => {
        const result = Reflect.apply(value, target, args) as unknown;
        if (isPromiseLike(result)) {
          // This observer handles UI fire-and-forget calls; it does not replace
          // or resolve the Promise returned to an explicitly awaiting caller.
          void Promise.resolve(result).catch((error: unknown) => {
            onError(String(property), error);
          });
        }
        return result;
      };
    },
  });
}
