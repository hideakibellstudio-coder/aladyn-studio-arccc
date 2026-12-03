import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  getCoalescedDocumentPointerBatch,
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

  it("capture batch reads coalesced events once and returns the exact event/sample correspondence", () => {
    const first = pointer({
      pointerId: 7,
      clientX: 10,
      pressure: 0.2,
      timeStamp: 100,
      pageX: 110,
      pageY: 120,
      button: 0,
      buttons: 1,
    });
    const last = pointer({
      pointerId: 7,
      clientX: 11,
      pressure: 0.7,
      timeStamp: 104,
      pageX: 111,
      pageY: 120,
    });
    const parent = pointer({
      pointerId: 7,
      clientX: 12,
      pressure: 0.8,
      timeStamp: 108,
    });
    let reads = 0;
    const batch = getCoalescedDocumentPointerBatch({
      ...parent,
      getCoalescedEvents: () => {
        reads += 1;
        return [first, last];
      },
    }, (x, y) => ({ x: x * 2, y: y * 3 }));

    assert.equal(reads, 1);
    assert.equal(batch.events[0], first);
    assert.equal(batch.events[1], last);
    assert.equal(batch.events[2].clientX, parent.clientX);
    assert.equal(batch.events[2].pressure, parent.pressure);
    assert.deepEqual(batch.eventSources, ["coalesced", "coalesced", "dispatched"]);
    assert.deepEqual(batch.eventSampleIndices, [0, 1, 2]);
    assert.deepEqual(batch.samples, getCoalescedDocumentPointerSamples({
      ...parent,
      getCoalescedEvents: () => [first, last],
    }, (x, y) => ({ x: x * 2, y: y * 3 })));
    assert.deepEqual(batch.samples.map((sample) => sample.timestampMs), [100, 104, 108]);
  });

  it("capture batch retains a parent whose non-spatial PointerEvent fields changed", () => {
    const coalesced = pointer({
      pointerId: 6,
      clientX: 15,
      pressure: 0.4,
      timeStamp: 300,
      buttons: 1,
      twist: 0,
      width: 2,
      height: 2,
    });
    const parent = pointer({
      pointerId: 6,
      clientX: 15,
      pressure: 0.4,
      timeStamp: 300,
      buttons: 2,
      twist: 45,
      width: 3,
      height: 4,
    });
    const batch = getCoalescedDocumentPointerBatch({
      ...parent,
      getCoalescedEvents: () => [coalesced],
    }, (x, y) => ({ x, y }));

    assert.equal(batch.events.length, 2);
    assert.deepEqual(batch.eventSources, ["coalesced", "dispatched"]);
    assert.deepEqual(batch.eventSampleIndices, [0, null]);
    assert.equal(batch.samples.length, 1);
    assert.deepEqual(batch.samples, getCoalescedDocumentPointerSamples({
      ...parent,
      getCoalescedEvents: () => [coalesced],
    }, (x, y) => ({ x, y })));
    assert.equal(batch.events[1].buttons, 2);
    assert.equal(batch.events[1].twist, 45);
    assert.equal(batch.events[1].width, 3);
  });

  it("capture batch identifies dispatched fallback and does not append an identical parent", () => {
    const event = pointer({ pointerId: 4, timeStamp: 200 });
    const fallback = getCoalescedDocumentPointerBatch(event, (x, y) => ({ x, y }));
    assert.deepEqual(fallback.events, [event]);
    assert.deepEqual(fallback.eventSources, ["dispatched"]);

    let reads = 0;
    const duplicateParent = getCoalescedDocumentPointerBatch({
      ...event,
      getCoalescedEvents: () => {
        reads += 1;
        return [pointer({ pointerId: 4, timeStamp: 190 }), event];
      },
    }, (x, y) => ({ x, y }));
    assert.equal(reads, 1);
    assert.equal(duplicateParent.events.length, 2);
    assert.deepEqual(duplicateParent.eventSources, ["coalesced", "coalesced"]);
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
