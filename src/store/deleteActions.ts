import type { StoreApi } from "zustand";
import type { GraphView } from "../types/filesystem";
import { errorMessage } from "../lib/format";
import { pathTail, previewTotals } from "../lib/deletePreview";
import { useVisualizerStore } from "../components/visualizer/visualizerState";
import {
  cancelDelete,
  copyPath,
  permanentDeletePaths,
  revealInExplorer,
  trashPaths,
} from "../services/tauriBridge";
import { deleteBusy, runBatch } from "./batch";
import { nodeByPath } from "./cache";
import { deletable } from "./selection";
import type { FileStore } from "./types";

type SetFile = StoreApi<FileStore>["setState"];
type GetFile = StoreApi<FileStore>["getState"];

function inGraph(view: GraphView | null, path: string): boolean {
  if (!view) return false;
  if (view.focus.path === path || view.focus.id === path) return true;
  if (view.children.some((node) => node.path === path || node.id === path)) return true;
  return view.other?.path === path || view.other?.id === path;
}

function preview(state: FileStore, paths: readonly string[]) {
  const items = paths.map((path) => {
    const node = nodeByPath(state.nodes, path);
    return { path, name: node?.name || pathTail(path), sizeBytes: node?.sizeBytes ?? 0 };
  });
  return { items, ...previewTotals(items) };
}

async function moveToBin(set: SetFile, get: GetFile, paths: string[]): Promise<void> {
  await runBatch(set, get, "recycleBin", paths.length, (onProgress) => trashPaths(paths, onProgress));
}

export function requestTrash(set: SetFile, get: GetFile, picked: readonly string[]): void {
  if (get().recyclePrompt) return;
  const paths = deletable(get(), picked);
  if (paths.length === 0 || deleteBusy(set, get)) return;
  set({
    recyclePrompt: {
      kind: "path",
      paths,
      title: "Move to the Recycle Bin?",
      ...preview(get(), paths),
      note: "You can restore from the Recycle Bin or the Deleted tab.",
    },
  });
}

export function beginTrash(set: SetFile, get: GetFile, picked: readonly string[]): void {
  const paths = deletable(get(), picked);
  if (paths.length === 0) return;
  // Only the liquid canvas plays the drain and calls `finishDrain`. The area map has nothing to wait for.
  const liquid = useVisualizerStore.getState().surface === "liquid";
  if (paths.length === 1 && liquid && inGraph(get().graphView, paths[0])) {
    set({ drainingId: paths[0] });
    return;
  }
  void moveToBin(set, get, paths);
}

export function finishDrain(set: SetFile, get: GetFile, path: string): void {
  if (get().drainingId !== path) return;
  set({ drainingId: null });
  void moveToBin(set, get, [path]);
}

export function requestPermanentDelete(set: SetFile, get: GetFile, picked: readonly string[]): void {
  const paths = deletable(get(), picked);
  if (paths.length === 0 || deleteBusy(set, get)) return;
  set({
    permanentPrompt: {
      paths,
      title: "Permanently delete?",
      ...preview(get(), paths),
      note: "This skips the Recycle Bin. Prefer Delete (or Move to Recycle Bin) unless you are sure.",
    },
  });
}

export async function confirmPermanentDelete(set: SetFile, get: GetFile): Promise<void> {
  const prompt = get().permanentPrompt;
  set({ permanentPrompt: null });
  const paths = prompt ? deletable(get(), prompt.paths) : [];
  if (paths.length === 0) return;
  await runBatch(set, get, "permanent", paths.length, (onProgress) => permanentDeletePaths(paths, onProgress));
}

/** The item being deleted finishes. Nothing after it starts. */
export async function stopDelete(set: SetFile, get: GetFile): Promise<void> {
  const run = get().deleteRun;
  if (!run || run.stopping) return;
  set({ deleteRun: { ...run, stopping: true } });
  try {
    await cancelDelete();
  } catch (error) {
    set({ toast: errorMessage(error) });
  }
}

export async function reveal(path: string, set: SetFile): Promise<void> {
  try {
    await revealInExplorer(path);
  } catch (error) {
    set({ toast: errorMessage(error) });
  }
}

export async function copyNodePath(path: string, set: SetFile): Promise<void> {
  try {
    await copyPath(path);
  } catch (error) {
    set({ toast: errorMessage(error) });
  }
}
