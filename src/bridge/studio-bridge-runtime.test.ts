import assert from "node:assert/strict";
import { describe, it } from "node:test";
import type { StudioBridge } from "./boundary/contracts";
import {
  getStudioBridge,
  installStudioBridge,
  isStudioBridgeInstalled,
} from "./studio-bridge-runtime";

describe("Tauri StudioBridge registry", () => {
  it("requires one explicit installation and rejects every second owner", () => {
    assert.equal(isStudioBridgeInstalled(), false);
    assert.throws(() => getStudioBridge(), /must be bootstrapped/);

    const firstOwner = {} as StudioBridge;
    const secondOwner = {} as StudioBridge;
    installStudioBridge(firstOwner);

    assert.equal(isStudioBridgeInstalled(), true);
    assert.equal(getStudioBridge(), firstOwner);
    assert.throws(
      () => installStudioBridge(secondOwner),
      /second owner is forbidden/,
    );
    assert.equal(getStudioBridge(), firstOwner);
  });
});
