import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  BrushEngine,
  DEFAULT_BRUSH_PRESETS,
  SparseTileGrid,
  SymmetryMode,
  type BrushPreset,
  type ColorRGBA,
  type PointerSample,
} from "../engine";

const sample: PointerSample = {
  x: 64,
  y: 64,
  pressure: 1,
  tiltX: 0,
  tiltY: 0,
  timestampMs: 1,
};

const color: ColorRGBA = { r: 40, g: 80, b: 120, a: 255 };

function presetFor(engineType: "standard" | "inker"): BrushPreset {
  const source = DEFAULT_BRUSH_PRESETS.find((preset) =>
    preset.id === (engineType === "standard" ? "soft-airbrush" : "g-pen-ink"),
  );
  assert.ok(source, `missing built-in ${engineType} preset`);

  return {
    ...source,
    engineType,
    opacity: 0.8,
    flow: 0.25,
    pressureSize: false,
    pressureOpacity: false,
    velocityToFlow: 0,
    scatterCount: 1,
  };
}

function build(preset: BrushPreset) {
  return BrushEngine.buildDabsForSample(
    sample,
    0,
    preset,
    color,
    128,
    128,
    SymmetryMode.NONE,
  );
}

describe("Brush opacity and flow semantics", () => {
  it("keeps Standard opacity as the stroke ceiling and applies flow once in the material", () => {
    const standard = presetFor("standard");
    const dabs = build(standard);

    assert.equal(dabs.length, 1);
    assert.equal(dabs[0]?.opacity, 0.8);
    assert.equal(standard.flow, 0.25);
  });

  it("combines opacity and flow once for non-Standard materials", () => {
    const inker = presetFor("inker");
    const dabs = build(inker);

    assert.equal(dabs.length, 1);
    assert.equal(dabs[0]?.opacity, 0.2);
  });

  it("emits no dabs when opacity is zero", () => {
    const standard = { ...presetFor("standard"), opacity: 0 };
    const inker = { ...presetFor("inker"), opacity: 0 };

    assert.deepEqual(build(standard), []);
    assert.deepEqual(build(inker), []);
  });

  it("emits no dabs when flow is zero", () => {
    const standard = { ...presetFor("standard"), flow: 0 };
    const inker = { ...presetFor("inker"), flow: 0 };

    assert.deepEqual(build(standard), []);
    assert.deepEqual(build(inker), []);
  });

  it("creates the configured number of deterministic scatter particles per symmetry point", () => {
    const scatteredPreset = {
      ...presetFor("standard"),
      scatterCount: 4,
      scatterRadius: 1,
    };
    const first = build(scatteredPreset);
    const second = build(scatteredPreset);

    assert.equal(first.length, 4);
    assert.deepEqual(first, second);
    assert.ok(first.some((dab) => dab.x !== sample.x || dab.y !== sample.y));

    const symmetric = BrushEngine.buildDabsForSample(
      sample,
      0,
      scatteredPreset,
      color,
      128,
      128,
      SymmetryMode.QUAD,
    );
    assert.equal(symmetric.length, 16);
  });

  it("matches the native scatter-coordinate golden values", () => {
    const source = DEFAULT_BRUSH_PRESETS.find((preset) => preset.id === "soft-airbrush");
    assert.ok(source);
    const preset: BrushPreset = {
      ...source,
      sizePx: 20,
      opacity: 1,
      flow: 1,
      hardness: 0.8,
      angleDeg: 0,
      roundness: 1,
      pressureSize: false,
      pressureOpacity: false,
      scatterCount: 4,
      scatterRadius: 1,
    };
    const dabs = build(preset);

    assert.equal(dabs.length, 4);
    assert.ok(Math.abs(dabs[0]!.x - 61.079559129677364) < 1e-9);
    assert.ok(Math.abs(dabs[0]!.y - 58.825998140877346) < 1e-9);
    assert.ok(Math.abs(dabs[0]!.radius - 2.4044706744320634) < 1e-9);
  });

  it("caps scatter particle count at the engine limit of sixteen per symmetry point", () => {
    const scatteredPreset = {
      ...presetFor("standard"),
      scatterCount: 64,
      scatterRadius: 1,
    };
    assert.equal(build(scatteredPreset).length, 16);
  });

  it("uses the same pencil tilt threshold and contact-area response as the native engine", () => {
    const source = DEFAULT_BRUSH_PRESETS.find((preset) => preset.id === "hb-pencil-sketch");
    assert.ok(source);
    const pencil: BrushPreset = {
      ...source,
      engineType: "pencil",
      sizePx: 8,
      roundness: 0.75,
      angleDeg: 35,
      followTrajectory: false,
      pressureSize: false,
      pressureOpacity: false,
      pencilParams: {
        graphiteHardness: 0.5,
        tiltShadingEnabled: true,
      },
    };

    const atThreshold = build({
      ...pencil,
      pencilParams: { ...pencil.pencilParams!, tiltShadingEnabled: true },
    });
    const thresholdSample = BrushEngine.buildDabsForSample(
      { ...sample, tiltX: 25 },
      0,
      pencil,
      color,
      128,
      128,
      SymmetryMode.NONE,
    );
    const fullTilt = BrushEngine.buildDabsForSample(
      { ...sample, tiltX: 90 },
      0,
      pencil,
      color,
      128,
      128,
      SymmetryMode.NONE,
    );

    assert.equal(atThreshold[0]?.radius, 4);
    assert.equal(thresholdSample[0]?.radius, 4);
    assert.ok(Math.abs(fullTilt[0]!.radius - 12.8) < 1e-12);
    assert.ok(Math.abs(fullTilt[0]!.roundness - 0.3375) < 1e-12);
    assert.ok(Math.abs(fullTilt[0]!.angleRad - Math.PI / 2) < 1e-12);
  });

  it("does not allocate a tile when a zero-opacity dab is rasterized directly", () => {
    const grid = new SparseTileGrid();
    const preset = presetFor("standard");
    const [dab] = build(preset);
    assert.ok(dab);

    const damage = BrushEngine.rasterizeDab(
      grid,
      { ...dab, opacity: 0 },
      128,
      128,
      false,
      undefined,
      preset,
    );

    assert.equal(damage, null);
    assert.equal(grid.activeTileCount, 0);
  });
});
