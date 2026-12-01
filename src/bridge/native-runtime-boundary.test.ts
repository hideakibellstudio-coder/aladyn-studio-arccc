import test from "node:test";
import assert from "node:assert/strict";
import path from "node:path";
import { build } from "esbuild";

const projectRoot = process.cwd();

test("Tauri application runtime has one native Rust engine path", async () => {
  const result = await build({
    absWorkingDir: projectRoot,
    entryPoints: ["src/main.tsx"],
    bundle: true,
    write: false,
    metafile: true,
    packages: "external",
    platform: "browser",
    target: "es2022",
    logLevel: "silent",
    loader: {
      ".css": "empty",
      ".svg": "dataurl",
      ".png": "dataurl",
      ".webp": "dataurl",
      ".json": "json",
    },
    alias: {
      "@": projectRoot,
    },
  });

  const graph = Object.keys(result.metafile.inputs).map((input) =>
    path.relative(projectRoot, path.resolve(projectRoot, input))
      .replace(/\\/g, "/")
      .toLowerCase(),
  );

  const graphSet = new Set(graph);
  assert.ok(
    graphSet.has("src/bridge/native-session-client.ts"),
    "the app must reach the native session client",
  );
  assert.ok(
    graphSet.has("src/bridge/native-studio-bridge-adapter.ts"),
    "the app must reach the native StudioBridge adapter",
  );

  const forbiddenRuntimePaths = [
    "src/bridge/core/bindings/",
    "src/engine/boundary/",
    "src/engine-wasm/",
    "src/engine/core/brush/materials/",
    "src/engine/core/brush/index.ts",
    "src/engine/core/canvas/",
    "src/engine/core/layer/",
    "src/engine/core/selection/",
    "src/mcp-practical-vision/index.ts",
  ];

  const violations = graph.filter((modulePath) =>
    forbiddenRuntimePaths.some((forbidden) => modulePath.includes(forbidden)),
  );
  const allowedUiEngineModules = new Set([
    "src/engine/utils/index.ts",
    "src/engine/utils/tile-constants.ts",
    "src/engine/core/math/index.ts",
    "src/engine/core/color/index.ts",
    "src/engine/core/texture/index.ts",
    "src/engine/core/brush/tip-shape/index.ts",
    "src/engine/core/stroke/pressure-calibration.ts",
  ]);
  const reachableEngineModules = graph.filter((modulePath) =>
    modulePath.startsWith("src/engine/"),
  );
  const unapprovedEngineModules = reachableEngineModules.filter(
    (modulePath) => !allowedUiEngineModules.has(modulePath),
  );
  assert.deepEqual(
    unapprovedEngineModules,
    [],
    [
      "The Tauri UI may import only the reviewed pure presentation/value helpers from src/engine.",
      "Stroke emission, materials, canvas, selection, layer state and engine boundary must remain outside the UI runtime graph.",
      "Unapproved engine modules: " + unapprovedEngineModules.join(", "),
    ].join("\n"),
  );
  assert.deepEqual(
    violations,
    [],
    [
      "The Tauri app entry graph must not include a legacy TypeScript/WASM painting runtime.",
      "Keep Rust document/rendering state behind NativeEngineSession and StudioBridge.",
      `Reachable forbidden modules: ${violations.join(", ")}`,
    ].join("\n"),
  );
});
