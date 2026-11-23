import assert from "node:assert/strict";
import { describe, it } from "node:test";
import type { StudioBridge } from "./boundary/contracts";
import { createObservedUiBridge } from "../ui/infrastructure/bridge-client/observe-bridge";

describe("React UI bridge promise observation", () => {
  it("preserves method receiver and returned promise while attaching a rejection observer", async () => {
    const reports: Array<{ method: string; error: unknown }> = [];
    const sentinel = new Error("native IPC rejected");
    const rejected = Promise.reject<void>(sentinel);
    const target = {
      calls: [] as string[],
      setTool(tool: string) {
        this.calls.push(tool);
      },
      setColorRgba() {
        return rejected;
      },
    };

    const bridge = createObservedUiBridge(
      target as unknown as StudioBridge,
      (method, error) => reports.push({ method, error }),
    );

    bridge.setTool("brush");
    assert.deepEqual(target.calls, ["brush"]);

    const returned = bridge.setColorRgba({ r: 0, g: 0, b: 0, a: 255 });
    assert.equal(returned, rejected);
    await assert.rejects(returned, sentinel);
    assert.deepEqual(reports, [{ method: "setColorRgba", error: sentinel }]);
  });

  it("does not report successful asynchronous bridge operations as failures", async () => {
    const reports: unknown[] = [];
    const bridge = createObservedUiBridge({
      setColorRgba: async () => undefined,
    } as unknown as StudioBridge, (_method, error) => reports.push(error));

    await bridge.setColorRgba({ r: 255, g: 0, b: 0, a: 255 });
    await Promise.resolve();
    assert.deepEqual(reports, []);
  });
});
