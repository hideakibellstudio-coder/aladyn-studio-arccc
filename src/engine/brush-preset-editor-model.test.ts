import assert from "node:assert/strict";
import { describe, it } from "node:test";
import type { BrushPreset } from "../engine";
import {
  applyBrushPresetPatch,
  hasBrushPresetPatch,
  materializeBrushPresetPatch,
  mergeBrushPresetPatches,
  resolveBrushPresetEditorErrorMessage,
} from "../ui/core/panels/brush-panel/brush-preset-editor-model";

const basePreset = {
  id: "flat-oil-impasto",
  defaultName: "Flat Oil Impasto",
  sizePx: 36,
  opacity: 0.95,
  oilParams: {
    impastoDepth: 0.65,
    bristleGrooves: 0.55,
    specularBrilliance: 0.45,
    viscosity: 0.75,
    paintDepletion: 0.15,
  },
  watercolorParams: {
    waterLevel: 0.65,
    pigmentBleed: 0.35,
    fringeIntensity: 0.6,
    granulation: 0.5,
  },
} as BrushPreset;

describe("Brush preset draft patch model", () => {
  it("applies top-level preset edits without mutating the accepted preset", () => {
    const next = applyBrushPresetPatch(basePreset, {
      sizePx: 72,
      opacity: 0.4,
    });

    assert.equal(next.sizePx, 72);
    assert.equal(next.opacity, 0.4);
    assert.equal(basePreset.sizePx, 36);
    assert.equal(basePreset.opacity, 0.95);
  });

  it("preserves every sibling field when one nested material parameter changes", () => {
    const next = applyBrushPresetPatch(basePreset, {
      oilParams: { viscosity: 0.2 },
    });

    assert.deepEqual(next.oilParams, {
      impastoDepth: 0.65,
      bristleGrooves: 0.55,
      specularBrilliance: 0.45,
      viscosity: 0.2,
      paintDepletion: 0.15,
    });
  });

  it("composes several edits to the same nested material object before one engine commit", () => {
    const first = mergeBrushPresetPatches({}, {
      oilParams: { viscosity: 0.2 },
    });
    const combined = mergeBrushPresetPatches(first, {
      oilParams: { impastoDepth: 0.9 },
      sizePx: 48,
    });

    assert.deepEqual(combined, {
      oilParams: {
        viscosity: 0.2,
        impastoDepth: 0.9,
      },
      sizePx: 48,
    });

    const next = applyBrushPresetPatch(basePreset, combined);
    assert.deepEqual(next.oilParams, {
      impastoDepth: 0.9,
      bristleGrooves: 0.55,
      specularBrilliance: 0.45,
      viscosity: 0.2,
      paintDepletion: 0.15,
    });
    assert.equal(next.sizePx, 48);
  });

  it("materializes partial nested edits into complete native parameter blocks", () => {
    const nativePatch = materializeBrushPresetPatch(basePreset, {
      oilParams: { viscosity: 0.2 },
    });

    assert.deepEqual(nativePatch.oilParams, {
      impastoDepth: 0.65,
      bristleGrooves: 0.55,
      specularBrilliance: 0.45,
      viscosity: 0.2,
      paintDepletion: 0.15,
    });
    assert.deepEqual(Object.keys(nativePatch), ["oilParams"]);
  });

  it("keeps edits to distinct material objects independent", () => {
    const patch = mergeBrushPresetPatches(
      { oilParams: { viscosity: 0.2 } },
      { watercolorParams: { granulation: 0.9 } },
    );
    const next = applyBrushPresetPatch(basePreset, patch);

    assert.equal(next.oilParams?.viscosity, 0.2);
    assert.equal(next.watercolorParams?.granulation, 0.9);
    assert.equal(next.watercolorParams?.waterLevel, 0.65);
  });

  it("recognizes empty versus non-empty commits", () => {
    assert.equal(hasBrushPresetPatch({}), false);
    assert.equal(hasBrushPresetPatch({ stabilizerEnabled: false }), true);
  });

  it("preserves native action errors for the UI and supplies a fallback for unknown failures", () => {
    assert.equal(
      resolveBrushPresetEditorErrorMessage(new Error("Preset was rejected"), "Fallback"),
      "Preset was rejected",
    );
    assert.equal(
      resolveBrushPresetEditorErrorMessage("transport unavailable", "Não foi possível aplicar."),
      "Não foi possível aplicar.",
    );
    assert.equal(
      resolveBrushPresetEditorErrorMessage(new Error("   "), "Falha desconhecida."),
      "Falha desconhecida.",
    );
  });
});
