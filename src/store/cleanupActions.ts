import { formatBytes, errorMessage } from "../lib/format";
import { emptyBinPrompt } from "../lib/recycle";
import {
  cancelDuplicateReview,
  cancelReclaim as requestCancelReclaim,
  emptyRecycleBin,
  reclaimReport,
  recycleBinStatus,
  recycleDuplicateCopies,
  recycleReclaim,
  startDuplicateReview,
} from "../services/tauriBridge";
import type { DuplicateProgress } from "../types/filesystem";
import { deleteBusy, runBatch } from "./batch";
import { beginTrash } from "./deleteActions";
import type { FileStore, RecyclePrompt } from "./types";
import type { StoreApi } from "zustand";

type SetFile = StoreApi<FileStore>["setState"];
type GetFile = StoreApi<FileStore>["getState"];

let reclaimToken = 0;

export async function loadReclaim(set: SetFile, get: GetFile): Promise<void> {
  if (get().reclaimBusy) return;
  const token = ++reclaimToken;
  set({ reclaimBusy: true, reclaimProgress: null });
  try {
    const result = await reclaimReport((progress) => {
      if (token !== reclaimToken || !get().reclaimBusy) return;
      set({ reclaimProgress: progress });
    });
    if (token !== reclaimToken || !get().reclaimBusy || !result.report) return;
    set({ reclaim: result.report });
  } catch (error) {
    if (token === reclaimToken) set({ toast: errorMessage(error) });
  } finally {
    if (token === reclaimToken) set({ reclaimBusy: false, reclaimProgress: null });
  }
}

export async function cancelReclaim(set: SetFile): Promise<void> {
  try {
    await requestCancelReclaim();
  } catch (error) {
    set({ toast: errorMessage(error) });
  }
}

export async function startDuplicates(set: SetFile, get: GetFile): Promise<void> {
  if (get().duplicateRun?.running || get().scanStatus === "scanning") return;
  set({
    duplicateRun: {
      running: true,
      checked: 0,
      total: 0,
      currentPath: "",
      done: false,
      cancelled: false,
      truncated: false,
      groups: [],
    },
  });
  try {
    const finalProgress = await startDuplicateReview((progress) => {
      set({ duplicateRun: { ...progress, running: !progress.done } });
    });
    set({ duplicateRun: { ...finalProgress, running: false } });
  } catch (error) {
    set({ duplicateRun: null, toast: errorMessage(error) });
  }
}

export async function cancelDuplicates(set: SetFile): Promise<void> {
  try {
    await cancelDuplicateReview();
  } catch (error) {
    set({ toast: errorMessage(error) });
  }
}

export function promptRecycle(set: SetFile, prompt: RecyclePrompt): void {
  set({ recyclePrompt: prompt });
}

export function dismissRecycle(set: SetFile): void {
  set({ recyclePrompt: null });
}

export function dismissRecycleReport(set: SetFile): void {
  set({ recycleReport: null });
}

/** Asks before emptying, with the size of the whole bin and not just the last move. */
export async function requestEmptyBin(set: SetFile, get: GetFile): Promise<void> {
  try {
    const bin = await recycleBinStatus();
    if (get().recyclePrompt) return;
    set({ toast: null, recycleReport: null, recyclePrompt: emptyBinPrompt(bin) });
  } catch (error) {
    set({ toast: errorMessage(error) });
  }
}

export async function confirmRecycle(set: SetFile, get: GetFile): Promise<void> {
  const prompt = get().recyclePrompt;
  if (!prompt) return;
  set({ recyclePrompt: null });
  if (deleteBusy(set, get)) return;
  if (prompt.kind === "path") {
    beginTrash(set, get, prompt.paths);
    return;
  }
  if (prompt.kind === "reclaim") {
    const { ids } = prompt;
    const ran = await runBatch(set, get, "recycleBin", 0, (onProgress) => recycleReclaim(ids, onProgress));
    if (ran) await loadReclaim(set, get);
    return;
  }
  if (prompt.kind === "duplicates") {
    const { paths } = prompt;
    const ran = await runBatch(set, get, "recycleBin", paths.length, (onProgress) => recycleDuplicateCopies(paths, onProgress));
    if (ran) set({ duplicateRun: null });
    return;
  }
  await emptyBin(set, get, prompt.outcome);
}

async function emptyBin(set: SetFile, get: GetFile, outcome: string | undefined): Promise<void> {
  set({ deleteRun: { method: "emptyBin", stopping: false, done: 0, total: 0, freedBytes: 0, currentPath: "" } });
  try {
    const emptied = await emptyRecycleBin();
    set({ toast: outcome ?? `Emptied the Recycle Bin · ${formatBytes(emptied.freedBytes)} freed` });
  } catch (error) {
    set({ toast: errorMessage(error) });
    return;
  } finally {
    set({ deleteRun: null });
  }
  // The offer in a toast can come from any tab. Do not start a pass for a report nobody has open.
  if (get().reclaim) await loadReclaim(set, get);
}

export function duplicateLabel(progress: DuplicateProgress): string {
  const total = progress.total > 0 ? ` / ${progress.total.toLocaleString()}` : "";
  return `${progress.checked.toLocaleString()}${total}`;
}
