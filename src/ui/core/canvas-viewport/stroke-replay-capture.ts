import type { NativePointerDeliveryEvent } from "../../../bridge/boundary/contracts/pointer-delivery";
import type { NativeTabletDevice } from "../../../bridge/tauri";
import type { PointerSample, ViewportTransform } from "../../infrastructure/bridge-client";
import type { PointerInputEvent } from "./pointer-input";

export type StrokeReplayCaptureState = "idle" | "armed" | "recording" | "complete" | "invalid" | "aborted";
export type StrokeReplayEventKind = "pointerdown" | "pointermove" | "pointerup" | "pointercancel" | "lostpointercapture";
export type StrokeReplayEventSource = "dispatched" | "coalesced";

export interface StrokeReplayRawPointerEvent {
  readonly eventKind: StrokeReplayEventKind;
  readonly source: StrokeReplayEventSource;
  readonly batchIndex: number;
  readonly mappedSampleIndex: number | null;
  readonly pointerId: number | null;
  readonly pointerType: string | null;
  readonly isPrimary: boolean | null;
  readonly clientX: number | null;
  readonly clientY: number | null;
  readonly pageX: number | null;
  readonly pageY: number | null;
  readonly screenX: number | null;
  readonly screenY: number | null;
  readonly button: number | null;
  readonly buttons: number | null;
  readonly pressure: number | null;
  readonly tiltX: number | null;
  readonly tiltY: number | null;
  readonly twist: number | null;
  readonly tangentialPressure: number | null;
  readonly width: number | null;
  readonly height: number | null;
  readonly altitudeAngle: number | null;
  readonly azimuthAngle: number | null;
  readonly timeStamp: number | null;
  readonly isTrusted: boolean | null;
  readonly missingFields: readonly string[];
  readonly nonFiniteFields: readonly string[];
}

export interface StrokeReplayViewportContext {
  readonly rect: { readonly left: number; readonly top: number; readonly width: number; readonly height: number };
  readonly cssSize: { readonly width: number; readonly height: number };
  readonly devicePixelRatio: number;
  readonly transform: ViewportTransform;
}

export interface StrokeReplayDocumentContext {
  readonly name: string;
  readonly width: number;
  readonly height: number;
  readonly dpi: number;
  readonly documentBaseFormat: "application/vnd.aladyn.lumen+json";
  readonly documentBaseByteLength: number;
  readonly documentBaseSha256: string;
}

export interface StrokeReplayEngineContext {
  readonly bridgeContractVersion: string;
  readonly undoCount: number;
  readonly redoCount: number;
  readonly applicationVersion: string;
  readonly applicationCommit: string | null;
  readonly activePresetId: string;
  readonly activePreset: unknown;
  readonly pressureCalibration: unknown;
  readonly activeColor: unknown;
  readonly symmetryMode: string;
  readonly selectionRect: unknown;
  readonly selectionInverted: boolean;
  readonly activeLayer: unknown;
}

export interface StrokeReplayEnvironmentContext {
  readonly capturedAt: string;
  readonly performanceTimeOrigin: number;
  readonly armedAtMonotonicMs: number;
  readonly userAgent: string;
  readonly platform: string;
  readonly language: string;
  readonly viewport: StrokeReplayViewportContext;
  readonly document: StrokeReplayDocumentContext;
  readonly engine: StrokeReplayEngineContext;
  readonly windowsPenInventory: readonly NativeTabletDevice[] | null;
  readonly windowsPenInventoryQueryError: string | null;
  readonly activeDeviceAssociation: {
    readonly status: "unknown";
    readonly pointerIdScope: "webview-local";
  };
}

export type StrokeReplayCommandInput =
  | { readonly kind: "pointer_down"; readonly pointerId: number; readonly rawEvent: PointerInputEvent; readonly sample: PointerSample }
  | { readonly kind: "pointer_move_batch"; readonly pointerId: number; readonly rawEvents: readonly PointerInputEvent[]; readonly eventSources: readonly StrokeReplayEventSource[]; readonly eventSampleIndices: readonly (number | null)[]; readonly samples: readonly PointerSample[] }
  | { readonly kind: "tick_stroke_catchup"; readonly currentTimeMs: number }
  | { readonly kind: "pointer_up"; readonly strokePointerId: number; readonly triggerPointerId: number; readonly reason: "pointerup" | "implicit_contact_release"; readonly rawEvent: PointerInputEvent; readonly eventKind: StrokeReplayEventKind }
  | { readonly kind: "pointer_cancel"; readonly strokePointerId: number; readonly triggerPointerId: number; readonly reason: string; readonly rawEvent: PointerInputEvent; readonly eventKind: StrokeReplayEventKind }
  | { readonly kind: "pointer_event_observed"; readonly pointerId: number; readonly rawEvent: PointerInputEvent; readonly eventKind: "pointerup" | "pointercancel" | "lostpointercapture" };

export type StrokeReplayCommand =
  | { readonly sequence: number; readonly observedAtMonotonicMs: number; readonly kind: "pointer_down"; readonly pointerId: number; readonly rawEvent: StrokeReplayRawPointerEvent; readonly sample: PointerSample }
  | { readonly sequence: number; readonly observedAtMonotonicMs: number; readonly kind: "pointer_move_batch"; readonly pointerId: number; readonly rawEvents: readonly StrokeReplayRawPointerEvent[]; readonly samples: readonly PointerSample[]; readonly deferRecomposite: readonly boolean[] }
  | { readonly sequence: number; readonly observedAtMonotonicMs: number; readonly kind: "tick_stroke_catchup"; readonly currentTimeMs: number }
  | { readonly sequence: number; readonly observedAtMonotonicMs: number; readonly kind: "pointer_up"; readonly strokePointerId: number; readonly triggerPointerId: number; readonly reason: "pointerup" | "implicit_contact_release"; readonly rawEvent: StrokeReplayRawPointerEvent }
  | { readonly sequence: number; readonly observedAtMonotonicMs: number; readonly kind: "pointer_cancel"; readonly strokePointerId: number; readonly triggerPointerId: number; readonly reason: string; readonly rawEvent: StrokeReplayRawPointerEvent }
  | { readonly sequence: number; readonly observedAtMonotonicMs: number; readonly kind: "pointer_event_observed"; readonly pointerId: number; readonly rawEvent: StrokeReplayRawPointerEvent };

export interface StrokeReplayCaptureMetadata {
  readonly environment: StrokeReplayEnvironmentContext;
  readonly documentBaseJson: string;
}

export interface StrokeReplayCaptureReport {
  readonly schemaVersion: "aladyn.stroke-replay/v1";
  readonly captureId: string;
  readonly state: "complete";
  readonly termination: "pointerup" | "pointercancel";
  readonly exportedAt: string;
  readonly environment: StrokeReplayEnvironmentContext;
  readonly documentBase: { readonly encoding: "utf-8-json"; readonly content: string };
  readonly commands: readonly StrokeReplayCommand[];
  readonly deliveryEvents: readonly NativePointerDeliveryEvent[];
  readonly counts: {
    readonly commands: number;
    readonly rawPointerEvents: number;
    readonly mappedPointerSamples: number;
    readonly catchupTicks: number;
    readonly deliveryEvents: number;
  };
}

export interface StrokeReplayCaptureSnapshot {
  readonly state: StrokeReplayCaptureState;
  readonly captureId: string | null;
  readonly pointerId: number | null;
  readonly commandCount: number;
  readonly rawPointerEventCount: number;
  readonly mappedPointerSampleCount: number;
  readonly catchupTickCount: number;
  readonly deliveryEventCount: number;
  readonly pendingDeliveryCount: number;
  readonly invalidReason: string | null;
  readonly termination: "pointerup" | "pointercancel" | null;
}

type CaptureListener = (snapshot: StrokeReplayCaptureSnapshot) => void;

export interface StrokeReplayCaptureLimits {
  readonly maxDocumentBaseBytes: number;
  readonly maxRawPointerEvents: number;
  readonly maxMappedPointerSamples: number;
  readonly maxCommands: number;
  readonly maxDeliveryEvents: number;
}

const DEFAULT_LIMITS: StrokeReplayCaptureLimits = {
  maxDocumentBaseBytes: 32 * 1024 * 1024,
  maxRawPointerEvents: 65_536,
  maxMappedPointerSamples: 65_536,
  maxCommands: 131_072,
  maxDeliveryEvents: 8_192,
};

function finiteNumber(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

function rawNumericField(
  event: PointerInputEvent,
  key: keyof PointerInputEvent,
  name: string,
  missing: string[],
  nonFinite: string[],
): number | null {
  const value = event[key];
  if (value === undefined || value === null) {
    missing.push(name);
    return null;
  }
  if (typeof value !== "number" || !Number.isFinite(value)) {
    nonFinite.push(name);
    return null;
  }
  return value;
}

function rawBooleanField(value: boolean | undefined, name: string, missing: string[]): boolean | null {
  if (value === undefined) {
    missing.push(name);
    return null;
  }
  return value;
}

export function serializeStrokeReplayPointerEvent(
  event: PointerInputEvent,
  eventKind: StrokeReplayEventKind,
  source: StrokeReplayEventSource,
  batchIndex: number,
  mappedSampleIndex: number | null = null,
): StrokeReplayRawPointerEvent {
  const missing: string[] = [];
  const nonFinite: string[] = [];
  const numeric = (key: keyof PointerInputEvent, name: string) =>
    rawNumericField(event, key, name, missing, nonFinite);

  return {
    eventKind,
    source,
    batchIndex,
    mappedSampleIndex,
    pointerId: numeric("pointerId", "pointerId"),
    pointerType: typeof event.pointerType === "string"
      ? event.pointerType
      : (missing.push("pointerType"), null),
    isPrimary: rawBooleanField(event.isPrimary, "isPrimary", missing),
    clientX: numeric("clientX", "clientX"),
    clientY: numeric("clientY", "clientY"),
    pageX: numeric("pageX", "pageX"),
    pageY: numeric("pageY", "pageY"),
    screenX: numeric("screenX", "screenX"),
    screenY: numeric("screenY", "screenY"),
    button: numeric("button", "button"),
    buttons: numeric("buttons", "buttons"),
    pressure: numeric("pressure", "pressure"),
    tiltX: numeric("tiltX", "tiltX"),
    tiltY: numeric("tiltY", "tiltY"),
    twist: numeric("twist", "twist"),
    tangentialPressure: numeric("tangentialPressure", "tangentialPressure"),
    width: numeric("width", "width"),
    height: numeric("height", "height"),
    altitudeAngle: numeric("altitudeAngle", "altitudeAngle"),
    azimuthAngle: numeric("azimuthAngle", "azimuthAngle"),
    timeStamp: numeric("timeStamp", "timeStamp"),
    isTrusted: rawBooleanField(event.isTrusted, "isTrusted", missing),
    missingFields: missing,
    nonFiniteFields: nonFinite,
  };
}

export function createStrokeReplayCaptureId(nowMs = Date.now()): string {
  const randomPart = typeof crypto !== "undefined" && "randomUUID" in crypto
    ? crypto.randomUUID()
    : String(Math.trunc(nowMs).toString(36)) + "-" + Math.random().toString(36).slice(2, 10);
  return "stroke-" + randomPart;
}

export class StrokeReplayCaptureController {
  private state: StrokeReplayCaptureState = "idle";
  private metadata: StrokeReplayCaptureMetadata | null = null;
  private captureId: string | null = null;
  private strokePointerId: number | null = null;
  private commands: StrokeReplayCommand[] = [];
  private deliveryEvents: NativePointerDeliveryEvent[] = [];
  private readonly pendingDeliveryRequestIds = new Set<string>();
  private commandSequence = 0;
  private rawPointerEventCount = 0;
  private mappedPointerSampleCount = 0;
  private catchupTickCount = 0;
  private invalidReason: string | null = null;
  private termination: "pointerup" | "pointercancel" | null = null;
  private terminalObservationOpen = false;
  private readonly listeners = new Set<CaptureListener>();
  private readonly now: () => number;
  private readonly limits: StrokeReplayCaptureLimits;
  private lastPublishedAtMs = Number.NEGATIVE_INFINITY;
  private lastPublishedState: StrokeReplayCaptureState = "idle";
  private readonly publicationIntervalMs = 100;

  public constructor(
    now: () => number = () => performance.now(),
    limits: Partial<StrokeReplayCaptureLimits> = {},
  ) {
    this.now = now;
    this.limits = { ...DEFAULT_LIMITS, ...limits };
  }

  public get isArmedOrRecording(): boolean {
    return this.state === "armed" || this.state === "recording";
  }

  public arm(metadata: StrokeReplayCaptureMetadata): void {
    if (this.isArmedOrRecording) {
      throw new Error("A Stroke Replay capture is already armed or recording.");
    }
    const baseByteLength = new TextEncoder().encode(metadata.documentBaseJson).byteLength;
    if (baseByteLength > this.limits.maxDocumentBaseBytes) {
      throw new RangeError("The initial document snapshot exceeds the configured capture limit.");
    }
    if (metadata.environment.document.documentBaseByteLength !== baseByteLength) {
      throw new Error("The document-base byte count does not match the captured JSON payload.");
    }
    if (!/^[0-9a-f]{64}$/i.test(metadata.environment.document.documentBaseSha256)) {
      throw new Error("The document-base SHA-256 fingerprint is missing or malformed.");
    }
    this.metadata = metadata;
    this.captureId = createStrokeReplayCaptureId(this.now());
    this.strokePointerId = null;
    this.commands = [];
    this.deliveryEvents = [];
    this.pendingDeliveryRequestIds.clear();
    this.commandSequence = 0;
    this.rawPointerEventCount = 0;
    this.mappedPointerSampleCount = 0;
    this.catchupTickCount = 0;
    this.invalidReason = null;
    this.termination = null;
    this.terminalObservationOpen = false;
    this.state = "armed";
    this.publish();
  }

  public recordCommand(input: StrokeReplayCommandInput): void {
    if (this.state === "complete" && input.kind === "pointer_down") {
      // A new stroke closes the previous stroke's late-terminal observation
      // window. Subsequent pointer IDs cannot leak into the completed archive.
      this.terminalObservationOpen = false;
      return;
    }
    if (this.state === "complete" && input.kind === "pointer_event_observed" &&
      !this.terminalObservationOpen) {
      return;
    }
    if (this.state === "armed") {
      if (input.kind !== "pointer_down" || input.rawEvent.pointerType !== "pen") return;
      this.strokePointerId = input.pointerId;
      this.state = "recording";
    } else if (
      this.state !== "recording" &&
      !(this.state === "complete" && input.kind === "pointer_event_observed")
    ) {
      return;
    }

    if (
      input.kind !== "pointer_down" &&
      input.kind !== "tick_stroke_catchup" &&
      ("strokePointerId" in input || input.kind === "pointer_event_observed") &&
      (input.kind === "pointer_event_observed"
        ? input.pointerId
        : input.strokePointerId) !== this.strokePointerId
    ) {
      this.invalidate("A terminal event referenced a different pointer than the captured stroke.");
      return;
    }
    if (input.kind === "pointer_move_batch" && input.pointerId !== this.strokePointerId) {
      this.invalidate("A move batch referenced a different pointer than the captured stroke.");
      return;
    }
    if (this.commands.length >= this.limits.maxCommands) {
      this.invalidate("The capture exceeded its configured command safety limit.");
      return;
    }

    const sequence = this.commandSequence++;
    const observedAtMonotonicMs = finiteNumber(this.now()) ?? 0;
    let command: StrokeReplayCommand;

    switch (input.kind) {
      case "pointer_down": {
        if (input.rawEvent.pointerId !== input.pointerId) {
          this.invalidate("The pointer-down raw event does not match the captured pointerId.");
          return;
        }
        if (this.commands.length !== 0 || this.strokePointerId !== input.pointerId) {
          this.invalidate("The capture contains an unexpected second pointer-down command.");
          return;
        }
        this.rawPointerEventCount += 1;
        this.mappedPointerSampleCount += 1;
        command = {
          sequence,
          observedAtMonotonicMs,
          kind: input.kind,
          pointerId: input.pointerId,
          rawEvent: serializeStrokeReplayPointerEvent(input.rawEvent, "pointerdown", "dispatched", 0, 0),
          sample: { ...input.sample },
        };
        break;
      }
      case "pointer_move_batch": {
        if (input.rawEvents.some((event) => event.pointerId !== input.pointerId)) {
          this.invalidate("A move batch contains a raw event from a different pointerId.");
          return;
        }
        const mappedIndices = input.eventSampleIndices.filter(
          (index): index is number => index !== null,
        );
        const mappedIndexSet = new Set(mappedIndices);
        if (
          input.samples.length === 0 ||
          input.rawEvents.length === 0 ||
          input.rawEvents.length !== input.eventSources.length ||
          input.rawEvents.length !== input.eventSampleIndices.length ||
          mappedIndices.length !== input.samples.length ||
          mappedIndexSet.size !== input.samples.length ||
          mappedIndices.some((index) => !Number.isInteger(index) || index < 0 || index >= input.samples.length) ||
          Array.from({ length: input.samples.length }, (_, index) => index)
            .some((index) => !mappedIndexSet.has(index))
        ) {
          this.invalidate("A move batch did not preserve its one-to-one raw-event/sample mapping.");
          return;
        }
        this.rawPointerEventCount += input.rawEvents.length;
        this.mappedPointerSampleCount += input.samples.length;
        const rawEvents = input.rawEvents.map((event, index) =>
          serializeStrokeReplayPointerEvent(
            event,
            "pointermove",
            input.eventSources[index],
            index,
            input.eventSampleIndices[index],
          )
        );
        const samples = input.samples.map((sample) => ({ ...sample }));
        command = {
          sequence,
          observedAtMonotonicMs,
          kind: input.kind,
          pointerId: input.pointerId,
          rawEvents,
          samples,
          deferRecomposite: samples.map((_, index) => index < samples.length - 1),
        };
        break;
      }
      case "tick_stroke_catchup": {
        if (!Number.isFinite(input.currentTimeMs) || input.currentTimeMs < 0) {
          this.invalidate("A catch-up tick contained an invalid monotonic timestamp.");
          return;
        }
        this.catchupTickCount += 1;
        command = { sequence, observedAtMonotonicMs, kind: input.kind, currentTimeMs: input.currentTimeMs };
        break;
      }
      case "pointer_up": {
        if (input.rawEvent.pointerId !== input.triggerPointerId) {
          this.invalidate("The pointer-up raw event does not match its trigger pointerId.");
          return;
        }
        if (this.strokePointerId === null) {
          this.invalidate("A pointer-up command arrived before pointer-down.");
          return;
        }
        this.rawPointerEventCount += 1;
        command = {
          sequence,
          observedAtMonotonicMs,
          kind: input.kind,
          strokePointerId: input.strokePointerId,
          triggerPointerId: input.triggerPointerId,
          reason: input.reason,
          rawEvent: serializeStrokeReplayPointerEvent(input.rawEvent, input.eventKind, "dispatched", 0),
        };
        this.termination = "pointerup";
        this.terminalObservationOpen = true;
        break;
      }
      case "pointer_cancel": {
        if (input.rawEvent.pointerId !== input.triggerPointerId) {
          this.invalidate("The pointer-cancel raw event does not match its trigger pointerId.");
          return;
        }
        if (this.strokePointerId === null) {
          this.invalidate("A pointer-cancel command arrived before pointer-down.");
          return;
        }
        this.rawPointerEventCount += 1;
        command = {
          sequence,
          observedAtMonotonicMs,
          kind: input.kind,
          strokePointerId: input.strokePointerId,
          triggerPointerId: input.triggerPointerId,
          reason: input.reason,
          rawEvent: serializeStrokeReplayPointerEvent(input.rawEvent, input.eventKind, "dispatched", 0),
        };
        this.termination = "pointercancel";
        this.terminalObservationOpen = true;
        break;
      }
      case "pointer_event_observed": {
        if (
          this.state !== "complete" ||
          this.strokePointerId === null ||
          input.pointerId !== this.strokePointerId
        ) {
          return;
        }
        if (input.rawEvent.pointerId !== input.pointerId) {
          this.invalidate("A terminal observation does not match the captured pointerId.");
          return;
        }
        this.rawPointerEventCount += 1;
        command = {
          sequence,
          observedAtMonotonicMs,
          kind: input.kind,
          pointerId: input.pointerId,
          rawEvent: serializeStrokeReplayPointerEvent(
            input.rawEvent,
            input.eventKind,
            "dispatched",
            0,
          ),
        };
        break;
      }
    }

    if (this.rawPointerEventCount > this.limits.maxRawPointerEvents ||
      this.mappedPointerSampleCount > this.limits.maxMappedPointerSamples) {
      this.invalidate("The capture exceeded its configured lossless event/sample limit.");
      return;
    }

    this.commands.push(command);
    if (input.kind === "pointer_up" || input.kind === "pointer_cancel") this.state = "complete";
    this.publish();
  }

  public recordDelivery(event: NativePointerDeliveryEvent): void {
    if (event.stage === "submitted") {
      // The pointer-down command is recorded before bridge.pointerDown, so this
      // request belongs to the armed capture. Ignore everything else.
      if (this.state !== "recording" || this.pendingDeliveryRequestIds.has(event.requestId)) {
        return;
      }
      this.pendingDeliveryRequestIds.add(event.requestId);
    } else {
      // Late ACKs are accepted after pointer-up, but only for requests submitted
      // during this capture. Unrelated/previous-stroke ACKs are ignored.
      if (!this.pendingDeliveryRequestIds.delete(event.requestId)) return;
    }

    if (this.deliveryEvents.length >= this.limits.maxDeliveryEvents) {
      this.invalidate("The capture exceeded its configured delivery-event safety limit.");
      return;
    }
    this.deliveryEvents.push({ ...event });
    this.publish(event.stage !== "submitted");
  }

  public abort(reason: string): void {
    if (this.state === "armed") {
      this.state = "aborted";
      this.invalidReason = reason;
    } else if (this.state === "recording") {
      this.invalidate(reason);
    }
    this.publish();
  }

  public clear(): void {
    this.state = "idle";
    this.metadata = null;
    this.captureId = null;
    this.strokePointerId = null;
    this.commands = [];
    this.deliveryEvents = [];
    this.pendingDeliveryRequestIds.clear();
    this.commandSequence = 0;
    this.rawPointerEventCount = 0;
    this.mappedPointerSampleCount = 0;
    this.catchupTickCount = 0;
    this.invalidReason = null;
    this.termination = null;
    this.terminalObservationOpen = false;
    this.publish();
  }

  public snapshot(): StrokeReplayCaptureSnapshot {
    return {
      state: this.state,
      captureId: this.captureId,
      pointerId: this.strokePointerId,
      commandCount: this.commands.length,
      rawPointerEventCount: this.rawPointerEventCount,
      mappedPointerSampleCount: this.mappedPointerSampleCount,
      catchupTickCount: this.catchupTickCount,
      deliveryEventCount: this.deliveryEvents.length,
      pendingDeliveryCount: this.pendingDeliveryRequestIds.size,
      invalidReason: this.invalidReason,
      termination: this.termination,
    };
  }

  public exportReport(exportedAt = new Date().toISOString()): StrokeReplayCaptureReport {
    if (this.state !== "complete" || !this.metadata || !this.captureId || !this.termination) {
      throw new Error("Only a complete, non-overflowed Stroke Replay capture can be exported.");
    }
    if (this.pendingDeliveryRequestIds.size > 0) {
      throw new Error("The stroke is complete, but native pointer delivery acknowledgements are still pending.");
    }
    return {
      schemaVersion: "aladyn.stroke-replay/v1",
      captureId: this.captureId,
      state: "complete",
      termination: this.termination,
      exportedAt,
      environment: this.metadata.environment,
      documentBase: { encoding: "utf-8-json", content: this.metadata.documentBaseJson },
      commands: this.commands.map((command) => structuredClone(command)),
      deliveryEvents: this.deliveryEvents.map((event) => ({ ...event })),
      counts: {
        commands: this.commands.length,
        rawPointerEvents: this.rawPointerEventCount,
        mappedPointerSamples: this.mappedPointerSampleCount,
        catchupTicks: this.catchupTickCount,
        deliveryEvents: this.deliveryEvents.length,
      },
    };
  }

  public subscribe(listener: CaptureListener): () => void {
    this.listeners.add(listener);
    listener(this.snapshot());
    return () => this.listeners.delete(listener);
  }

  private invalidate(reason: string): void {
    this.state = "invalid";
    this.invalidReason = reason;
    this.termination = null;
    this.terminalObservationOpen = false;
    this.publish();
  }

  private publish(force = false): void {
    if (this.listeners.size === 0) return;
    const now = finiteNumber(this.now()) ?? 0;
    const stateChanged = this.state !== this.lastPublishedState;
    if (!force && !stateChanged && now - this.lastPublishedAtMs < this.publicationIntervalMs) {
      return;
    }
    this.lastPublishedAtMs = now;
    this.lastPublishedState = this.state;
    const snapshot = this.snapshot();
    for (const listener of this.listeners) listener(snapshot);
  }
}
