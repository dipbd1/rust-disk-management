import { formatBytes } from "./format";
import type { RecycleBatch, RecycleBinStatus, RecycleFailure } from "../types/filesystem";

export const STAYS_FREE_TOAST = "Emptied the Recycle Bin. This space stays free.";

/** Which of the three deletes ran. */
export type DeleteMethod = "recycleBin" | "permanent" | "emptyBin";

/** A toast with a button that opens the empty-bin confirm. Plain toasts are strings. */
export interface BinToast {
  text: string;
  offerEmptyBin: true;
}

/** Shown when part of a batch stayed where it was. */
export interface RecycleReport {
  method: DeleteMethod;
  stopped: boolean;
  movedCount: number;
  movedBytes: number;
  failures: RecycleFailure[];
}

/** Recycling moves bytes to another folder on the same drive. Nothing is free until the bin is emptied. */
export function movedToast(bytes: number): BinToast {
  return {
    text: `Moved ${formatBytes(bytes)} to the Recycle Bin. Empty the bin to free the space.`,
    offerEmptyBin: true,
  };
}

function doneToast(batch: RecycleBatch, method: DeleteMethod): BinToast | string {
  const stopped = batch.cancelled ? "Stopped. " : "";
  if (batch.results.length === 0) return `${stopped}Nothing was deleted.`;
  if (method === "permanent") return `${stopped}Permanently deleted · ${formatBytes(batch.freedBytes)} freed`;
  const moved = movedToast(batch.freedBytes);
  return { ...moved, text: `${stopped}${moved.text}` };
}

export function batchOutcome(
  batch: RecycleBatch,
  method: DeleteMethod,
): { toast: BinToast | string | null; recycleReport: RecycleReport | null } {
  if (batch.failures.length === 0) return { toast: doneToast(batch, method), recycleReport: null };
  return {
    toast: null,
    recycleReport: {
      method,
      stopped: batch.cancelled,
      movedCount: batch.results.length,
      movedBytes: batch.freedBytes,
      failures: batch.failures,
    },
  };
}

export function emptyBinPrompt(bin: RecycleBinStatus) {
  return {
    kind: "bin" as const,
    title: "Empty the Recycle Bin?",
    items: [],
    totalCount: bin.available ? bin.itemCount : 0,
    totalBytes: bin.available ? bin.sizeBytes : 0,
    note: bin.available
      ? "Windows will permanently remove everything already in the bin. They do not return to the bin. On an SSD they are usually not recoverable."
      : "Windows will permanently remove whatever is in the bin. The size could not be read. They do not return to the bin. On an SSD they are usually not recoverable.",
    outcome: STAYS_FREE_TOAST,
  };
}
