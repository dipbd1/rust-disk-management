import type { StoreApi } from "zustand";
import { errorMessage } from "../lib/format";
import { batchOutcome, type DeleteMethod } from "../lib/recycle";
import { watchPath } from "../services/tauriBridge";
import type { DeleteProgress, RecycleBatch } from "../types/filesystem";
import { applyDeletes } from "./cache";
import { loadGraph, refreshList, watchFocused } from "./navActions";
import type { FileStore } from "./types";

type SetFile = StoreApi<FileStore>["setState"];
type GetFile = StoreApi<FileStore>["getState"];

const BUSY = "A delete is still running. Please wait.";

/** Only one delete runs at a time. Says so and returns true when one is running. */
export function deleteBusy(set: SetFile, get: GetFile): boolean {
  if (!get().deleteRun) return false;
  set({ toast: BUSY });
  return true;
}

/**
 * Runs a delete with its progress on screen, then takes what went out of every list.
 * Resolves to false when the whole batch was refused.
 */
export async function runBatch(
  set: SetFile,
  get: GetFile,
  method: DeleteMethod,
  total: number,
  start: (onProgress: (progress: DeleteProgress) => void) => Promise<RecycleBatch>,
): Promise<boolean> {
  if (deleteBusy(set, get)) return false;
  const before = get().focusedNodeId;
  set({ deleteRun: { method, stopping: false, done: 0, total, freedBytes: 0, currentPath: "" } });
  try {
    const batch = await start((progress) => {
      set((state) => (state.deleteRun ? { deleteRun: { ...state.deleteRun, ...progress } } : {}));
    });
    set((state) => ({ ...applyDeletes(state, batch.results), ...batchOutcome(batch, method), deleteRun: null }));
  } catch (error) {
    set({ toast: errorMessage(error), drainingId: null, deleteRun: null });
    return false;
  }
  await refreshFocus(set, get, before);
  return true;
}

async function refreshFocus(set: SetFile, get: GetFile, before: string | null): Promise<void> {
  const focus = get().focusedNodeId;
  if (!focus) return;
  try {
    await loadGraph(set, get, focus);
    if (focus === before) return;
    await refreshList(set, get, focus, get().query);
    await watchPath(watchFocused(get, focus));
  } catch (error) {
    set({ toast: errorMessage(error) });
  }
}
