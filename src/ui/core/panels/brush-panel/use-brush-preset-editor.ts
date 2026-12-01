import { useCallback, useEffect, useRef, useState } from "react";
import type {
  ActiveToolId,
  BrushPreset,
  StudioBridge,
  BezierLutCurve,
} from "../../../infrastructure/bridge-client";
import {
  applyBrushPresetPatch,
  hasBrushPresetPatch,
  materializeBrushPresetPatch,
  mergeBrushPresetPatches,
  resolveBrushPresetEditorErrorMessage,
  type BrushPresetPatch,
} from "./brush-preset-editor-model";

interface DirtyPresetPatch {
  readonly presetId: string;
  readonly patch: BrushPresetPatch;
}

interface PendingPresetPatch extends DirtyPresetPatch {
  readonly id: number;
  promise: Promise<boolean>;
}

export interface BrushPresetEditor {
  readonly activePreset: BrushPreset;
  readonly commitError: string | null;
  readonly previewPresetPatch: (patch: BrushPresetPatch) => void;
  readonly commitPresetDraft: () => Promise<boolean>;
  readonly updatePreset: (patch: BrushPresetPatch) => Promise<boolean>;
  readonly updatePresetCurves: (patch: {
    pressureSizeCurve?: BezierLutCurve;
    pressureFlowCurve?: BezierLutCurve;
    velocitySizeCurve?: BezierLutCurve;
  }) => Promise<boolean>;
  readonly selectPreset: (presetId: string) => Promise<boolean>;
  readonly setTool: (tool: ActiveToolId) => Promise<boolean>;
  readonly flushPresetDraft: () => Promise<boolean>;
}

/**
 * Keeps responsive brush feedback in the UI while the Rust engine remains the
 * sole accepted state owner. Continuous pointer/keyboard gestures build a local
 * draft and submit one preset patch on gesture completion.
 */
export function useBrushPresetEditor(
  acceptedPreset: BrushPreset,
  bridge: StudioBridge,
): BrushPresetEditor {
  const [activePreset, setActivePreset] = useState(acceptedPreset);
  const [commitError, setCommitError] = useState<string | null>(null);
  const activePresetRef = useRef(acceptedPreset);
  const dirtyPatchRef = useRef<DirtyPresetPatch | null>(null);
  const pendingPatchesRef = useRef<PendingPresetPatch[]>([]);
  const nextTransactionIdRef = useRef(0);

  const reconcile = useCallback((accepted: BrushPreset) => {
    let next = accepted;

    for (const pending of pendingPatchesRef.current) {
      if (pending.presetId === accepted.id) {
        next = applyBrushPresetPatch(next, pending.patch);
      }
    }

    const dirty = dirtyPatchRef.current;
    if (dirty?.presetId === accepted.id) {
      next = applyBrushPresetPatch(next, dirty.patch);
    } else if (dirty) {
      dirtyPatchRef.current = null;
    }

    activePresetRef.current = next;
    setActivePreset(next);
  }, []);

  useEffect(() => {
    reconcile(acceptedPreset);
  }, [acceptedPreset, reconcile]);

  const previewPresetPatch = useCallback((patch: BrushPresetPatch) => {
    if (!hasBrushPresetPatch(patch)) return;

    const current = activePresetRef.current;
    const existing = dirtyPatchRef.current;
    const dirtyPatch: DirtyPresetPatch = {
      presetId: current.id,
      patch: mergeBrushPresetPatches(
        existing?.presetId === current.id ? existing.patch : {},
        patch,
      ),
    };
    dirtyPatchRef.current = dirtyPatch;

    const next = applyBrushPresetPatch(current, patch);
    activePresetRef.current = next;
    setActivePreset(next);
    setCommitError(null);
  }, []);

  const commitPresetDraft = useCallback((): Promise<boolean> => {
    const dirty = dirtyPatchRef.current;
    if (!dirty || !hasBrushPresetPatch(dirty.patch)) {
      return Promise.resolve(true);
    }

    dirtyPatchRef.current = null;
    const transaction: PendingPresetPatch = {
      id: ++nextTransactionIdRef.current,
      presetId: dirty.presetId,
      patch: dirty.patch,
      promise: Promise.resolve(true),
    };
    pendingPatchesRef.current = [...pendingPatchesRef.current, transaction];
    reconcile(bridge.getSnapshot().activePreset);

    transaction.promise = Promise.resolve()
      .then(() => {
        let nativeBase = bridge.getSnapshot().activePreset;
        for (const pending of pendingPatchesRef.current) {
          if (
            pending.id < transaction.id &&
            pending.presetId === transaction.presetId
          ) {
            nativeBase = applyBrushPresetPatch(nativeBase, pending.patch);
          }
        }
        return bridge.updateActivePreset(
          materializeBrushPresetPatch(nativeBase, transaction.patch),
        );
      })
      .then(
        () => {
          setCommitError(null);
          return true;
        },
        (error: unknown) => {
          setCommitError(
            error instanceof Error
              ? error.message
              : "Não foi possível confirmar as alterações do pincel.",
          );
          const newerDraft = dirtyPatchRef.current;
          const retryPatch = newerDraft?.presetId === transaction.presetId
            ? mergeBrushPresetPatches(transaction.patch, newerDraft.patch)
            : transaction.patch;
          dirtyPatchRef.current = {
            presetId: transaction.presetId,
            patch: retryPatch,
          };
          return false;
        },
      )
      .then((succeeded) => {
        pendingPatchesRef.current = pendingPatchesRef.current.filter(
          (pending) => pending.id !== transaction.id,
        );
        reconcile(bridge.getSnapshot().activePreset);
        return succeeded;
      });

    return transaction.promise;
  }, [bridge, reconcile]);

  const flushPresetDraft = useCallback(async (): Promise<boolean> => {
    while (true) {
      const latestSucceeded = await commitPresetDraft();
      const pending = pendingPatchesRef.current.map((transaction) => transaction.promise);
      const earlierResults = pending.length > 0 ? await Promise.all(pending) : [];
      if (!latestSucceeded || !earlierResults.every(Boolean)) return false;

      // A request that failed while a later request was in flight is restored as
      // a dirty draft. Never close the editor or switch presets past that draft.
      if (!dirtyPatchRef.current) return true;
    }
  }, [commitPresetDraft]);

  const updatePreset = useCallback(async (patch: BrushPresetPatch) => {
    previewPresetPatch(patch);
    return commitPresetDraft();
  }, [commitPresetDraft, previewPresetPatch]);

  const updatePresetCurves = useCallback(async (patch: {
    pressureSizeCurve?: BezierLutCurve;
    pressureFlowCurve?: BezierLutCurve;
    velocitySizeCurve?: BezierLutCurve;
  }) => {
    const serializable = JSON.parse(JSON.stringify(patch)) as BrushPresetPatch;
    previewPresetPatch(serializable);
    return commitPresetDraft();
  }, [commitPresetDraft, previewPresetPatch]);

  const selectPreset = useCallback(async (presetId: string) => {
    if (!await flushPresetDraft()) return false;

    try {
      await bridge.selectPreset(presetId);
      dirtyPatchRef.current = null;
      pendingPatchesRef.current = [];
      reconcile(bridge.getSnapshot().activePreset);
      setCommitError(null);
      return true;
    } catch (error) {
      setCommitError(resolveBrushPresetEditorErrorMessage(
        error,
        "Não foi possível selecionar o preset no motor.",
      ));
      reconcile(bridge.getSnapshot().activePreset);
      return false;
    }
  }, [bridge, flushPresetDraft, reconcile]);

  const setTool = useCallback(async (tool: ActiveToolId) => {
    if (!await flushPresetDraft()) return false;

    try {
      await bridge.setTool(tool);
      reconcile(bridge.getSnapshot().activePreset);
      setCommitError(null);
      return true;
    } catch (error) {
      setCommitError(resolveBrushPresetEditorErrorMessage(
        error,
        "Não foi possível ativar a ferramenta no motor.",
      ));
      reconcile(bridge.getSnapshot().activePreset);
      return false;
    }
  }, [bridge, flushPresetDraft, reconcile]);

  return {
    activePreset,
    commitError,
    previewPresetPatch,
    commitPresetDraft,
    updatePreset,
    updatePresetCurves,
    selectPreset,
    setTool,
    flushPresetDraft,
  };
}
