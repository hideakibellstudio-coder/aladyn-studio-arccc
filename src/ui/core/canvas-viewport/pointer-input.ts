import type { PointerSample } from "../../infrastructure/bridge-client";

export interface PointerInputEvent {
  clientX: number;
  clientY: number;
  pointerType: string;
  pressure: number;
  tiltX: number;
  tiltY: number;
  timeStamp: number;
  getCoalescedEvents?: () => PointerInputEvent[];
}

export interface DocumentPoint {
  x: number;
  y: number;
}

/** Bounded-rate diagnostic snapshot of the same PointerEvent samples sent to the engine. */
export interface PointerInputTelemetry {
  pointerType: string;
  pointerId: number;
  phase: "down" | "move" | "up" | "cancel";
  pressure: number;
  tiltX: number;
  tiltY: number;
  timestampMs: number;
  coalescedSamples: number;
}

/**
 * Normalize hardware pressure without discarding the pen's zero-pressure state.
 * Non-finite values are treated as missing device data rather than propagated.
 */
export function normalizePointerPressure(pointerType: string, pressure: number): number {
  if (pointerType === "pen") {
    if (Number.isFinite(pressure)) {
      return Math.min(1, Math.max(0, pressure));
    }
    return 0.5;
  }

  if (pointerType === "touch") {
    if (Number.isFinite(pressure) && pressure > 0) {
      return Math.min(1, Math.max(0.05, pressure));
    }
    return 0.65;
  }

  return 0.75;
}

export function toDocumentPointerSample(
  event: PointerInputEvent,
  mapToDocument: (clientX: number, clientY: number) => DocumentPoint,
): PointerSample {
  const point = mapToDocument(event.clientX, event.clientY);
  return {
    x: point.x,
    y: point.y,
    pressure: normalizePointerPressure(event.pointerType, event.pressure),
    tiltX: Number.isFinite(event.tiltX) ? event.tiltX : 0,
    tiltY: Number.isFinite(event.tiltY) ? event.tiltY : 0,
    timestampMs: event.timeStamp,
  };
}

function sameInputSample(left: PointerInputEvent, right: PointerInputEvent): boolean {
  return left.clientX === right.clientX &&
    left.clientY === right.clientY &&
    left.pointerType === right.pointerType &&
    left.pressure === right.pressure &&
    left.tiltX === right.tiltX &&
    left.tiltY === right.tiltY &&
    left.timeStamp === right.timeStamp;
}

/**
 * Return every coalesced sample in the order supplied by the browser.
 *
 * Sub-pixel movements and pressure-only changes are meaningful pen input. We
 * therefore do not apply a distance threshold or deduplicate samples. Some
 * implementations omit the dispatched parent event from getCoalescedEvents();
 * append it when it contains information not already represented by the last
 * coalesced sample.
 */
export function getCoalescedDocumentPointerSamples(
  event: PointerInputEvent,
  mapToDocument: (clientX: number, clientY: number) => DocumentPoint,
): PointerSample[] {
  let coalesced: PointerInputEvent[] = [];

  if (typeof event.getCoalescedEvents === "function") {
    try {
      coalesced = event.getCoalescedEvents();
    } catch {
      // Browsers may expose the method but reject it for synthetic/non-move events.
      coalesced = [];
    }
  }

  const orderedEvents = coalesced.length > 0 ? [...coalesced] : [event];
  const last = orderedEvents[orderedEvents.length - 1];

  if (last !== event && !sameInputSample(last, event)) {
    orderedEvents.push(event);
  }

  return orderedEvents.map((sample) => toDocumentPointerSample(sample, mapToDocument));
}
