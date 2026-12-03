import type { PointerSample } from "../../infrastructure/bridge-client";

export interface PointerInputEvent {
  clientX: number;
  clientY: number;
  pointerType: string;
  pressure: number;
  tiltX: number;
  tiltY: number;
  timeStamp: number;
  pointerId?: number;
  isPrimary?: boolean;
  pageX?: number;
  pageY?: number;
  screenX?: number;
  screenY?: number;
  button?: number;
  buttons?: number;
  twist?: number;
  tangentialPressure?: number;
  width?: number;
  height?: number;
  altitudeAngle?: number;
  azimuthAngle?: number;
  isTrusted?: boolean;
  getCoalescedEvents?: () => PointerInputEvent[];
}

export interface DocumentPoint {
  x: number;
  y: number;
}

export interface CoalescedDocumentPointerBatch {
  /** Exact ordered events used to produce samples, read from getCoalescedEvents only once. */
  readonly events: readonly PointerInputEvent[];
  /** Identifies dispatched-parent events versus entries returned by the browser. */
  readonly eventSources: readonly ("dispatched" | "coalesced")[];
  /** Maps each raw event to one mapped sample, or null when it adds raw-only data. */
  readonly eventSampleIndices: readonly (number | null)[];
  /** Exact normalized samples that the viewport must send to StudioBridge. */
  readonly samples: readonly PointerSample[];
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

/**
 * Capture-only variant. It returns the exact event objects and source labels
 * used for the mapped samples, with a single read of getCoalescedEvents().
 * The non-capture painting path intentionally continues to use the lean helper
 * above so it does not allocate raw-event/source arrays.
 */
function sameCapturedPointerEvent(left: PointerInputEvent, right: PointerInputEvent): boolean {
  return left.pointerId === right.pointerId &&
    left.pointerType === right.pointerType &&
    left.isPrimary === right.isPrimary &&
    left.clientX === right.clientX &&
    left.clientY === right.clientY &&
    left.pageX === right.pageX &&
    left.pageY === right.pageY &&
    left.screenX === right.screenX &&
    left.screenY === right.screenY &&
    left.button === right.button &&
    left.buttons === right.buttons &&
    left.pressure === right.pressure &&
    left.tiltX === right.tiltX &&
    left.tiltY === right.tiltY &&
    left.twist === right.twist &&
    left.tangentialPressure === right.tangentialPressure &&
    left.width === right.width &&
    left.height === right.height &&
    left.altitudeAngle === right.altitudeAngle &&
    left.azimuthAngle === right.azimuthAngle &&
    left.timeStamp === right.timeStamp &&
    left.isTrusted === right.isTrusted;
}

export function getCoalescedDocumentPointerBatch(
  event: PointerInputEvent,
  mapToDocument: (clientX: number, clientY: number) => DocumentPoint,
): CoalescedDocumentPointerBatch {
  let coalesced: PointerInputEvent[] = [];

  if (typeof event.getCoalescedEvents === "function") {
    try {
      coalesced = event.getCoalescedEvents();
    } catch {
      coalesced = [];
    }
  }

  // Keep the exact legacy painting sample selection. Capture-only raw events
  // can be appended independently when their non-sample fields changed.
  const sampleEvents = coalesced.length > 0 ? [...coalesced] : [event];
  const samples = sampleEvents.map((sample) => toDocumentPointerSample(sample, mapToDocument));

  const events = [...sampleEvents];
  const eventSources: Array<"dispatched" | "coalesced"> = coalesced.length > 0
    ? sampleEvents.map(() => "coalesced")
    : ["dispatched"];
  const eventSampleIndices: Array<number | null> = sampleEvents.map((_, index) => index);
  const last = sampleEvents[sampleEvents.length - 1];

  if (coalesced.length > 0 && last !== event) {
    if (!sameInputSample(last, event)) {
      // The original helper would append this event and send its sample.
      events.push(event);
      eventSources.push("dispatched");
      eventSampleIndices.push(samples.length);
      samples.push(toDocumentPointerSample(event, mapToDocument));
    } else if (!sameCapturedPointerEvent(last, event)) {
      // The browser dispatched a distinct event containing additional raw data,
      // but the legacy helper would not generate a new painting sample for it.
      events.push(event);
      eventSources.push("dispatched");
      eventSampleIndices.push(null);
    }
  }

  return { events, eventSources, eventSampleIndices, samples };
}
