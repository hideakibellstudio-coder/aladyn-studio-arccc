/**
 * ARCcC Pillar 2 - UI Infrastructure: Bridge Client Singleton & Hook
 * Rule 15.4: Single exit point from UI (Pillar 2) to Bridge (Pillar 3).
 * UI components never import from `src/engine` directly.
 */

import { useEffect, useState } from 'react';
import {
  ARCCC_MODULE_CATALOG,
  ColorEngine,
  EngineBridgeClient,
  StudioStateSnapshot,
} from '../../../bridge';
import {
  PracticalFlowExecutionReport,
  PracticalSimulationCommand,
  mcpExecutePracticalFlow,
} from '../../../mcp-practical-vision';
import {
  PERFORMANCE_BASELINE,
  TelemetryBenchmarkJudge,
  TelemetryJudgeVerdict,
} from '../../../telemetry-benchmarking';

// Studio UI starts with no document open (startWithOpenDocument = false)
export const studioBridgeInstance = new EngineBridgeClient(1024, 768, false, false);

if (typeof window !== 'undefined') {
  (window as any).__STUDIO_BRIDGE__ = studioBridgeInstance;
}

export function useStudioBridge(): {
  snapshot: StudioStateSnapshot;
  bridge: EngineBridgeClient;
} {
  const [snapshot, setSnapshot] = useState<StudioStateSnapshot>(() =>
    studioBridgeInstance.getSnapshot()
  );

  useEffect(() => {
    return studioBridgeInstance.subscribe(() => {
      setSnapshot(studioBridgeInstance.getSnapshot());
    });
  }, []);

  return {
    snapshot,
    bridge: studioBridgeInstance,
  };
}

export {
  ARCCC_MODULE_CATALOG,
  ColorEngine,
  PERFORMANCE_BASELINE,
  TelemetryBenchmarkJudge,
  mcpExecutePracticalFlow,
};
export type {
  PracticalFlowExecutionReport,
  PracticalSimulationCommand,
  TelemetryJudgeVerdict,
};
export * from '../../../bridge';
