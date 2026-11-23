import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  getCoalescedDocumentPointerSamples,
  normalizePointerPressure,
  toDocumentPointerSample,
  type PointerInputEvent,
} from "./pointer-input";

function pointer(
  overrides: Partial<PointerInputEvent> = {},
): PointerInputEvent {
  return {
    clientX: 10,
    clientY: 20,
    pointerType: "pen",
    pressure: 0.5,
    tiltX: 12,
    tiltY: -7,
    timeStamp: 100,
    ...overrides,
  };
}

describe("CanvasViewport pointer input", () => {
  it("preserves every coalesced sample, including sub-pixel movement and pressure-only changes", () => {
    const first = pointer({ clientX: 10, clientY: 20, pressure: 0.2, timeStamp: 100 });
    const second = pointer({ clientX: 10.1, clientY: 20.1, pressure: 0.4, timeStamp: 104 });
    const third = pointer({ clientX: 10.1, clientY: 20.1, pressure: 0.7, timeStamp: 108 });
    const parent = pointer({ clientX: 10.2, clientY: 20.1, pressure: 0.8, timeStamp: 112 });
    const mapped: Array<[number, number]> = [];

    const result = getCoalescedDocumentPointerSamples({
      ...parent,
      getCoalescedEvents: () => [first, second, third],
    }, (x, y) => {
      mapped.push([x, y]);
      return { x: x * 2, y: y * 3 };
    });

    assert.equal(result.length, 4);
    assert.deepEqual(result.map((sample) => sample.timestampMs), [100, 104, 108, 112]);
    assert.deepEqual(result.map((sample) => sample.pressure), [0.2, 0.4, 0.7, 0.8]);
    assert.deepEqual(result.map((sample) => [sample.x, sample.y]), [
      [20, 60],
      [20.2, 60.300000000000004],
      [20.2, 60.300000000000004],
      [20.4, 60.300000000000004],
    ]);
    assert.equal(mapped.length, 4);
  });

  it("does not append a duplicate parent event already present in the coalesced list", () => {
    const finalSample = pointer({ clientX: 18, clientY: 29, pressure: 0.9, timeStamp: 140 });
    const result = getCoalescedDocumentPointerSamples({
      ...finalSample,
      getCoalescedEvents: () => [
        pointer({ timeStamp: 120 }),
        finalSample,
      ],
    }, (x, y) => ({ x, y }));

    assert.equal(result.length, 2);
    assert.equal(result[1].timestampMs, 140);
    assert.equal(result[1].pressure, 0.9);
  });

  it("falls back to the dispatched event when coalesced events are unavailable or empty", () => {
    const event = pointer({ clientX: 33, clientY: 44, pressure: 0.6, timeStamp: 250 });

    assert.deepEqual(
      getCoalescedDocumentPointerSamples(event, (x, y) => ({ x, y })),
      [{
        x: 33,
        y: 44,
        pressure: 0.6,
        tiltX: 12,
        tiltY: -7,
        timestampMs: 250,
      }],
    );

    assert.equal(
      getCoalescedDocumentPointerSamples({
        ...event,
        getCoalescedEvents: () => [],
      }, (x, y) => ({ x, y })).length,
      1,
    );
  });

  it("normalizes pen, touch and mouse pressure and rejects non-finite pressure", () => {
    assert.equal(normalizePointerPressure("pen", 0), 0);
    assert.equal(normalizePointerPressure("pen", 1.4), 1);
    assert.equal(normalizePointerPressure("pen", Number.NaN), 0.5);
    assert.equal(normalizePointerPressure("touch", 0), 0.65);
    assert.equal(normalizePointerPressure("touch", 0.01), 0.05);
    assert.equal(normalizePointerPressure("touch", 0.8), 0.8);
    assert.equal(normalizePointerPressure("mouse", 0.2), 0.75);
  });

  it("preserves tilt and substitutes zero only for non-finite tilt values", () => {
    const result = toDocumentPointerSample(pointer({
      tiltX: Number.NaN,
      tiltY: Number.POSITIVE_INFINITY,
    }), (x, y) => ({ x, y }));

    assert.equal(result.tiltX, 0);
    assert.equal(result.tiltY, 0);
  });
});
