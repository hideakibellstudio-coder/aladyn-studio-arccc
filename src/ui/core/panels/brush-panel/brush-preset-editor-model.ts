import type { BrushPreset } from "../../../infrastructure/bridge-client";

type NestedPresetKey =
  | "pencilParams"
  | "markerParams"
  | "watercolorParams"
  | "oilParams"
  | "smudgeParams"
  | "blurParams";

/** Top-level values may be partial; material blocks may patch individual fields. */
export type BrushPresetPatch = Omit<Partial<BrushPreset>, NestedPresetKey> & {
  readonly [Key in NestedPresetKey]?:
    Partial<NonNullable<BrushPreset[Key]>>;
};

const NESTED_PRESET_KEYS: readonly NestedPresetKey[] = [
  "pencilParams",
  "markerParams",
  "watercolorParams",
  "oilParams",
  "smudgeParams",
  "blurParams",
];

/**
 * Compose two preset patches without dropping sibling fields inside material
 * parameter objects. The native engine still applies one canonical shallow
 * preset merge; this helper makes each nested value complete before sending it.
 */
export function mergeBrushPresetPatches(
  previous: BrushPresetPatch,
  next: BrushPresetPatch,
): BrushPresetPatch {
  const merged: Record<string, unknown> = {
    ...previous,
    ...next,
  };

  for (const key of NESTED_PRESET_KEYS) {
    if (!Object.prototype.hasOwnProperty.call(next, key)) continue;

    const nextValue = next[key];
    if (nextValue === undefined) {
      merged[key] = undefined;
      continue;
    }

    const previousValue = previous[key];
    merged[key] = {
      ...(previousValue && typeof previousValue === "object" ? previousValue : {}),
      ...(nextValue as unknown as Record<string, unknown>),
    };
  }

  return merged as BrushPresetPatch;
}

export function applyBrushPresetPatch(
  preset: BrushPreset,
  patch: BrushPresetPatch,
): BrushPreset {
  const merged: Record<string, unknown> = {
    ...preset,
    ...patch,
  };

  for (const key of NESTED_PRESET_KEYS) {
    if (!Object.prototype.hasOwnProperty.call(patch, key)) continue;

    const nextValue = patch[key];
    if (nextValue === undefined) {
      merged[key] = undefined;
      continue;
    }

    const previousValue = preset[key];
    merged[key] = {
      ...(previousValue && typeof previousValue === "object" ? previousValue : {}),
      ...(nextValue as unknown as Record<string, unknown>),
    };
  }

  return merged as unknown as BrushPreset;
}

export function materializeBrushPresetPatch(
  preset: BrushPreset,
  patch: BrushPresetPatch,
): Partial<BrushPreset> {
  const materialized: Record<string, unknown> = { ...patch };

  for (const key of NESTED_PRESET_KEYS) {
    if (!Object.prototype.hasOwnProperty.call(patch, key)) continue;

    const nextValue = patch[key];
    if (nextValue === undefined) {
      materialized[key] = undefined;
      continue;
    }

    const previousValue = preset[key];
    materialized[key] = {
      ...(previousValue && typeof previousValue === "object" ? previousValue : {}),
      ...(nextValue as unknown as Record<string, unknown>),
    };
  }

  return materialized as Partial<BrushPreset>;
}

export function resolveBrushPresetEditorErrorMessage(
  error: unknown,
  fallbackMessage: string,
): string {
  if (error instanceof Error && error.message.trim().length > 0) {
    return error.message.trim();
  }
  return fallbackMessage;
}

export function hasBrushPresetPatch(patch: BrushPresetPatch): boolean {
  return Object.keys(patch).length > 0;
}
