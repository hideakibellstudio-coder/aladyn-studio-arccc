import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { BlendMode } from "./utils";
import type { LayerMetadata } from "./core/layer";
import {
  buildHierarchicalTree,
  canDeleteLayer,
  canMergeLayerDown,
  canMoveLayer,
  collectLayerSubtreeUids,
} from "../ui/core/panels/layers-panel/layer-tree";

function makeLayer(
  uid: number,
  name: string,
  options: Partial<Pick<LayerMetadata, "nodeType" | "parentUid" | "collapsed">> = {},
): LayerMetadata {
  const nodeType = options.nodeType ?? "drawing";
  return {
    uid,
    name,
    visible: true,
    locked: false,
    alphaLock: false,
    clippingMask: false,
    opacity: 1,
    blendMode: nodeType === "group" ? BlendMode.PASS_THROUGH : BlendMode.NORMAL,
    activeTileCount: 0,
    allocatedKiB: 0,
    nodeType,
    parentUid: options.parentUid ?? null,
    collapsed: options.collapsed ?? false,
    passThrough: nodeType === "group",
  };
}

describe("Layers panel hierarchy and operation availability", () => {
  it("renders root and nested siblings in top-to-bottom compositor order", () => {
    const layers = [
      makeLayer(1, "Background"),
      makeLayer(2, "Character", { nodeType: "group" }),
      makeLayer(3, "Ink", { parentUid: 2 }),
      makeLayer(4, "Details", { nodeType: "group", parentUid: 2 }),
      makeLayer(5, "Eyes", { parentUid: 4 }),
      makeLayer(6, "Foreground"),
    ];

    const rows = buildHierarchicalTree(layers);
    assert.deepEqual(
      rows.map(({ layer, depth }) => [layer.uid, depth]),
      [
        [6, 0],
        [2, 0],
        [4, 1],
        [5, 2],
        [3, 1],
        [1, 0],
      ],
    );
    assert.equal(rows.find((row) => row.layer.uid === 2)?.childCount, 2);
  });

  it("keeps collapsed group descendants out of the visible tree but retains metadata", () => {
    const layers = [
      makeLayer(1, "Background"),
      makeLayer(2, "Group", { nodeType: "group", collapsed: true }),
      makeLayer(3, "Child", { parentUid: 2 }),
    ];

    const rows = buildHierarchicalTree(layers);
    assert.deepEqual(rows.map((row) => row.layer.uid), [2, 1]);
    assert.equal(rows[0].hasChildren, true);
    assert.equal(rows[0].childCount, 1);
  });

  it("keeps orphaned records visible instead of silently hiding them", () => {
    const layers = [
      makeLayer(1, "Background"),
      makeLayer(2, "Invalid Parent"),
      makeLayer(3, "Orphan Child", { parentUid: 2 }),
    ];

    const rows = buildHierarchicalTree(layers);
    assert.deepEqual(rows.map((row) => row.layer.uid), [3, 2, 1]);
    assert.ok(rows.every((row) => row.depth === 0));
  });

  it("collects nested descendants and prevents deleting the entire document", () => {
    const layers = [
      makeLayer(1, "Base"),
      makeLayer(2, "Group", { nodeType: "group" }),
      makeLayer(3, "Child", { parentUid: 2 }),
      makeLayer(4, "Nested", { nodeType: "group", parentUid: 2 }),
      makeLayer(5, "Nested Child", { parentUid: 4 }),
    ];

    assert.deepEqual(
      [...collectLayerSubtreeUids(layers, 2)].sort((a, b) => a - b),
      [2, 3, 4, 5],
    );
    assert.equal(canDeleteLayer(layers, 2), true);
    assert.equal(canDeleteLayer(layers.slice(1), 2), false);
    assert.equal(canDeleteLayer(layers, 999), false);
  });

  it("enables move only when a sibling exists in the requested direction", () => {
    const layers = [
      makeLayer(1, "Base"),
      makeLayer(2, "Group", { nodeType: "group" }),
      makeLayer(3, "Child A", { parentUid: 2 }),
      makeLayer(4, "Child B", { parentUid: 2 }),
      makeLayer(5, "Top"),
    ];

    assert.equal(canMoveLayer(layers, 5, "up"), false);
    assert.equal(canMoveLayer(layers, 5, "down"), true);
    assert.equal(canMoveLayer(layers, 3, "down"), false);
    assert.equal(canMoveLayer(layers, 3, "up"), true);
    assert.equal(canMoveLayer(layers, 2, "up"), true);
    assert.equal(canMoveLayer(layers, 2, "down"), true);
    assert.equal(canMoveLayer(layers, 1, "down"), false);
    assert.equal(canMoveLayer(layers, 999, "up"), false);
  });

  it("only enables merge for an adjacent drawing sibling with the same parent", () => {
    const validSiblings = [
      makeLayer(1, "Base"),
      makeLayer(2, "Group", { nodeType: "group" }),
      makeLayer(3, "Bottom", { parentUid: 2 }),
      makeLayer(4, "Top", { parentUid: 2 }),
      makeLayer(5, "Foreground"),
    ];
    assert.equal(canMergeLayerDown(validSiblings, 4), true);
    assert.equal(canMergeLayerDown(validSiblings, 3), false);
    assert.equal(canMergeLayerDown(validSiblings, 2), false);

    const separatedByGroup = [
      makeLayer(1, "Base"),
      makeLayer(2, "Parent", { nodeType: "group" }),
      makeLayer(3, "Bottom", { parentUid: 2 }),
      makeLayer(4, "Nested", { nodeType: "group", parentUid: 2 }),
      makeLayer(5, "Top", { parentUid: 2 }),
    ];
    assert.equal(canMergeLayerDown(separatedByGroup, 5), false);
  });
});
