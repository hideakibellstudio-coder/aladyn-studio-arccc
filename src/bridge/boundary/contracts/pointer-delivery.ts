/**
 * Observability events for pointer samples sent through the native session.
 * These are local telemetry events, not additional IPC messages or protocol fields.
 */

export interface NativePointerDeliveryFrame {
  readonly requestId: string;
  readonly sessionId: string;
  readonly sequence: number;
  readonly pointerOperationCount: number;
  readonly pointerSampleCount: number;
  readonly firstSampleTimestampMs: number;
  readonly lastSampleTimestampMs: number;
}

export interface NativePointerDeliverySubmissionEvent extends NativePointerDeliveryFrame {
  readonly stage: "submitted";
  readonly submittedAtMonotonicMs: number;
}

export interface NativePointerDeliveryCompletionEvent extends NativePointerDeliveryFrame {
  readonly stage: "acknowledged" | "unconfirmed";
  readonly submittedAtMonotonicMs: number;
  readonly completedAtMonotonicMs: number;
  readonly roundTripMs: number;
  /** The sequence carried by the returned native frame, or null when no valid ACK was received. */
  readonly acknowledgedSequence: number | null;
  readonly stateRevision: number | null;
  readonly renderRevision: number | null;
}

export type NativePointerDeliveryEvent =
  | NativePointerDeliverySubmissionEvent
  | NativePointerDeliveryCompletionEvent;
