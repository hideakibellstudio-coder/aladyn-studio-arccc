/**
 * ARCcC Pillar 2 - UI Infrastructure: Native Studio Bridge Hook
 *
 * The React UI receives the bridge installed by the Tauri bootstrap. This
 * module does not construct an engine, import the legacy bridge, or provide
 * a TypeScript/WASM fallback.
 */
import { useEffect, useState } from "react";
import { getStudioBridge } from "../../../bridge/studio-bridge-runtime";
import { createObservedUiBridge } from "./observe-bridge";
import type {
  StudioBridge,
  StudioStateSnapshot,
} from "../../../bridge/boundary/contracts";
import {
  PracticalFlowExecutionReport,
  PracticalSimulationCommand,
  mcpExecutePracticalFlow,
} from "../../../mcp-practical-vision";
import {
  PERFORMANCE_BASELINE,
  TelemetryBenchmarkJudge,
  TelemetryJudgeVerdict,
} from "../../../telemetry-benchmarking";

export function useStudioBridge(): {
  snapshot: StudioStateSnapshot;
  bridge: StudioBridge;
} {
  const [bridge] = useState<StudioBridge>(() => createObservedUiBridge(getStudioBridge()));
  const [snapshot, setSnapshot] = useState<StudioStateSnapshot>(() => bridge.getSnapshot());

  useEffect(() => {
    const refresh = () => setSnapshot(bridge.getSnapshot());
    refresh();
    return bridge.subscribe(refresh);
  }, [bridge]);

  return { snapshot, bridge };
}

export {
  PERFORMANCE_BASELINE,
  TelemetryBenchmarkJudge,
  mcpExecutePracticalFlow,
};
export type {
  PracticalFlowExecutionReport,
  PracticalSimulationCommand,
  TelemetryJudgeVerdict,
};
export * from "../../../bridge/ui-api";
