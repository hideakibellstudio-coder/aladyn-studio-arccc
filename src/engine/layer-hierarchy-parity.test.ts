import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { ColorSpaceMode } from "./utils";
import { LayerStackEngine } from "./core/layer";

describe("TypeScript layer hierarchy parity", () => {
  it("reparents a layer and rebuilds the flat stack in tree order", () => {
    const stack = new LayerStackEngine();
    const rootUid = stack.activeLayerUid;
    const groupUid = stack.addGroup("Group").uid;
    const existingChildUid = stack.addLayer("Existing Child", groupUid).uid;

    stack.activeLayerUid = rootUid;
    const reparentedUid = stack.addLayer("Reparented").uid;
    assert.equal(stack.setLayerParent(reparentedUid, groupUid), true);

    assert.deepEqual(
      stack.layers.map((layer) => layer.uid),
      [rootUid, groupUid, reparentedUid, existingChildUid],
    );
    assert.equal(stack.getLayerByUid(groupUid)?.collapsed, false);
  });

  it("reorders a complete group subtree among root siblings", () => {
    const stack = new LayerStackEngine();
    const rootUid = stack.activeLayerUid;
    const groupAUid = stack.addGroup("Group A").uid;
    const childAUid = stack.addLayer("Child A", groupAUid).uid;

    stack.activeLayerUid = rootUid;
    const rootSiblingUid = stack.addLayer("Root Sibling").uid;
    stack.activeLayerUid = rootSiblingUid;
    const groupBUid = stack.addGroup("Group B").uid;
    const childBUid = stack.addLayer("Child B", groupBUid).uid;

    assert.equal(stack.reorderLayer(groupBUid, "up"), true);
    assert.deepEqual(
      stack.layers.map((layer) => layer.uid),
      [rootUid, rootSiblingUid, groupAUid, childAUid, groupBUid, childBUid],
    );
    assert.equal(stack.reorderLayer(childBUid, "down"), false);
  });

  it("keeps cloned group descendants after the original group's complete subtree", () => {
    const stack = new LayerStackEngine();
    const rootUid = stack.activeLayerUid;
    const groupUid = stack.addGroup("Original").uid;
    const childUid = stack.addLayer("Child", groupUid).uid;
    const nestedUid = stack.addGroup("Nested", groupUid).uid;
    const nestedChildUid = stack.addLayer("Nested Child", nestedUid).uid;

    const duplicate = stack.duplicateLayer(groupUid);
    assert.ok(duplicate);
    const ordered = stack.layers.map((layer) => layer.uid);
    const originalNestedChildIndex = ordered.indexOf(nestedChildUid);
    const duplicateGroupIndex = ordered.indexOf(duplicate.uid);

    assert.equal(ordered[0], rootUid);
    assert.ok(ordered.indexOf(groupUid) < ordered.indexOf(childUid));
    assert.ok(ordered.indexOf(childUid) < ordered.indexOf(nestedUid));
    assert.ok(ordered.indexOf(nestedUid) < originalNestedChildIndex);
    assert.ok(originalNestedChildIndex < duplicateGroupIndex);

    const copiedChild = stack.layers.find(
      (layer) => layer.uid !== childUid && layer.name === "Child Copy",
    );
    assert.equal(copiedChild?.parentUid, duplicate.uid);
  });

  it("only merges adjacent drawing siblings in the same group", () => {
    const stack = new LayerStackEngine();
    const groupUid = stack.addGroup("Folder").uid;
    const firstUid = stack.addLayer("First", groupUid).uid;
    assert.equal(
      stack.mergeLayerDown(firstUid, 512, 512, ColorSpaceMode.LINEAR_LIGHT).merged,
      false,
    );

    const secondUid = stack.addLayer("Second", groupUid).uid;
    assert.equal(
      stack.mergeLayerDown(groupUid, 512, 512, ColorSpaceMode.LINEAR_LIGHT).merged,
      false,
    );
    assert.equal(
      stack.mergeLayerDown(secondUid, 512, 512, ColorSpaceMode.LINEAR_LIGHT).merged,
      true,
    );
    assert.ok(stack.getLayerByUid(firstUid));
    assert.equal(stack.getLayerByUid(secondUid), undefined);
  });
});
