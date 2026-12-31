import { getVersion as tauriGetVersion } from "@tauri-apps/api/app";
import { Channel } from "@tauri-apps/api/core";
import { relaunch as tauriRelaunch } from "@tauri-apps/plugin-process";
import { check as tauriCheckUpdate } from "@tauri-apps/plugin-updater";
import { invoke } from "tauri-remote-ui/api/core";
import { listen } from "tauri-remote-ui/api/event";
import type {
  BinEmptyResult,
  ChildrenPage,
  DeleteProgress,
  DeletionLogEntry,
  DriveInfo,
  DuplicateProgress,
  ElevationStatus,
  ExtensionRollup,
  GraphView,
  GrowthDelta,
  InsightPage,
  LargestSort,
  ReclaimProgress,
  ReclaimReport,
  ReclaimScanResult,
  RecycleBatch,
  RecycleBinStatus,
  RestoreResult,
  ScanProgress,
} from "../types/filesystem";

/** Available update from the configured GitHub Releases endpoint, or null when none / not in the desktop webview. */
export interface AppUpdateInfo {
  version: string;
  body: string | null;
  installAndRelaunch: () => Promise<void>;
}

/** The only module that imports Tauri IPC. `Channel` stays on `@tauri-apps/api`; `invoke` and `listen` use the remote-ui shim so a browser can reach the running app. Updater and process plugins stay here too. */
export function listDrives(): Promise<DriveInfo[]> {
  return invoke<DriveInfo[]>("list_drives");
}

function inDesktopWebview(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function appVersion(): Promise<string> {
  if (!inDesktopWebview()) return "0.0.0-browser";
  return tauriGetVersion();
}

/** Non-blocking check against `plugins.updater.endpoints`. Returns null when up to date, offline, or not in the desktop shell. */
export async function checkForAppUpdate(): Promise<AppUpdateInfo | null> {
  if (!inDesktopWebview()) return null;
  const update = await tauriCheckUpdate();
  if (!update) return null;
  return {
    version: update.version,
    body: update.body ?? null,
    async installAndRelaunch() {
      await update.downloadAndInstall();
      await tauriRelaunch();
    },
  };
}

function gate<T>(): {
  promise: Promise<T>;
  resolve: (value: T) => void;
  reject: (error: unknown) => void;
  once: (apply: () => void) => void;
} {
  let resolve: (value: T) => void = () => {};
  let reject: (error: unknown) => void = () => {};
  let settled = false;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return {
    promise,
    resolve: (value) => resolve(value),
    reject: (error) => reject(error),
    once(apply) {
      if (settled) return;
      settled = true;
      apply();
    },
  };
}

export async function startScan(
  path: string,
  onProgress: (progress: ScanProgress) => void,
  force = false,
): Promise<ScanProgress> {
  if (inDesktopWebview()) {
    const channel = new Channel<ScanProgress>();
    channel.onmessage = onProgress;
    return invoke<ScanProgress>("start_scan", { path, onProgress: channel });
  }
  // The socket invoke times out at 30s. The walk itself finishes on `scan-progress` with `done`.
  return awaitBrowserScan(path, onProgress, force);
}

function awaitBrowserScan(
  path: string,
  onProgress: (progress: ScanProgress) => void,
  force: boolean,
): Promise<ScanProgress> {
  const done = gate<ScanProgress>();
  return (async () => {
    const stopProgress = await listen<ScanProgress>("scan-progress", (event) => {
      onProgress(event.payload);
      if (event.payload.done) done.once(() => done.resolve(event.payload));
    });
    const stopError = await listen<string>("scan-error", (event) => {
      done.once(() => done.reject(new Error(event.payload)));
    });
    try {
      await invoke("start_scan_remote", { path, force });
      return await done.promise;
    } finally {
      stopProgress();
      stopError();
    }
  })();
}

export function cancelScan(): Promise<void> {
  return invoke("cancel_scan");
}

export function getChildren(
  path: string,
  offset: number,
  limit: number,
  query: string | null,
): Promise<ChildrenPage> {
  return invoke<ChildrenPage>("get_children", { path, offset, limit, query });
}

export function getGraphView(path: string): Promise<GraphView> {
  return invoke<GraphView>("get_graph_view", { path });
}

type OnDelete = (progress: DeleteProgress) => void;

/** Every batch reports on the same event. Only one runs at a time. */
async function runDelete(command: string, args: Record<string, unknown>, onProgress: OnDelete): Promise<RecycleBatch> {
  const stop = await listen<DeleteProgress>("delete-progress", (event) => onProgress(event.payload));
  try {
    return await invoke<RecycleBatch>(command, args);
  } finally {
    stop();
  }
}

export function trashPaths(paths: string[], onProgress: OnDelete): Promise<RecycleBatch> {
  return runDelete("trash_paths", { paths }, onProgress);
}

export function permanentDeletePaths(paths: string[], onProgress: OnDelete): Promise<RecycleBatch> {
  return runDelete("permanent_delete_paths", { paths }, onProgress);
}

export function cancelDelete(): Promise<void> {
  return invoke("cancel_delete");
}

export function recentDeletions(): Promise<DeletionLogEntry[]> {
  return invoke<DeletionLogEntry[]>("recent_deletions");
}

export function restoreDeleted(path: string): Promise<RestoreResult> {
  return invoke<RestoreResult>("restore_deleted", { path });
}

export function openRecycleBin(): Promise<void> {
  return invoke("open_recycle_bin");
}

export function revealInExplorer(path: string): Promise<void> {
  return invoke("reveal_in_explorer", { path });
}

export function copyPath(path: string): Promise<void> {
  return invoke("copy_path", { path });
}

export function watchPath(path: string): Promise<void> {
  return invoke("watch_path", { path });
}

export function onFsStale(handler: (path: string) => void): Promise<() => void> {
  return listen<string>("fs-stale", (event) => {
    handler(event.payload);
  });
}

export function elevationStatus(): Promise<ElevationStatus> {
  return invoke<ElevationStatus>("elevation_status");
}

/** `true` when Windows accepted the elevated launch and this process is exiting. */
export function relaunchElevated(): Promise<boolean> {
  return invoke<boolean>("relaunch_elevated");
}

export function largestFiles(offset: number, limit: number, sort: LargestSort, descending: boolean): Promise<InsightPage> {
  return invoke<InsightPage>("largest_files", { offset, limit, sort, descending });
}

export function searchIndex(query: string, offset: number, limit: number): Promise<InsightPage> {
  return invoke<InsightPage>("search_index", { query, offset, limit });
}

export function extensionRollup(): Promise<ExtensionRollup> {
  return invoke<ExtensionRollup>("extension_rollup");
}

export function extensionFiles(extension: string, other: boolean, offset: number, limit: number): Promise<InsightPage> {
  return invoke<InsightPage>("extension_files", { extension, other, offset, limit });
}

export function reclaimReport(onProgress: (progress: ReclaimProgress) => void): Promise<ReclaimScanResult> {
  if (inDesktopWebview()) {
    const channel = new Channel<ReclaimProgress>();
    channel.onmessage = onProgress;
    return invoke<ReclaimScanResult>("reclaim_report", { onProgress: channel });
  }
  return awaitBrowserReclaim(onProgress);
}

export function cancelReclaim(): Promise<void> {
  return invoke("cancel_reclaim");
}

function awaitBrowserReclaim(onProgress: (progress: ReclaimProgress) => void): Promise<ReclaimScanResult> {
  const done = gate<ReclaimScanResult>();
  return (async () => {
    const stopProgress = await listen<ReclaimProgress>("reclaim-progress", (event) => {
      onProgress(event.payload);
      if (event.payload.done && event.payload.cancelled) done.once(() => done.resolve({ cancelled: true, report: null }));
    });
    const stopReport = await listen<ReclaimReport>("reclaim-report", (event) => {
      done.once(() => done.resolve({ cancelled: false, report: event.payload }));
    });
    const stopError = await listen<string>("reclaim-error", (event) => {
      done.once(() => done.reject(new Error(event.payload)));
    });
    try {
      await invoke("reclaim_report_remote");
      return await done.promise;
    } finally {
      stopProgress();
      stopReport();
      stopError();
    }
  })();
}

export function recycleReclaim(ids: string[], onProgress: OnDelete): Promise<RecycleBatch> {
  return runDelete("recycle_reclaim", { ids }, onProgress);
}

export function recycleBinStatus(): Promise<RecycleBinStatus> {
  return invoke<RecycleBinStatus>("recycle_bin_status");
}

export function emptyRecycleBin(): Promise<BinEmptyResult> {
  return invoke<BinEmptyResult>("empty_recycle_bin");
}

/** `baseline` is the `takenMs` of an earlier scan. Without it, the scan before this one. */
export function growthDelta(baseline: number | null = null): Promise<GrowthDelta> {
  return invoke<GrowthDelta>("growth_delta", { baseline });
}

export function pickScanFolder(): Promise<string | null> {
  return invoke<string | null>("pick_scan_folder");
}

export function cancelDuplicateReview(): Promise<void> {
  return invoke("cancel_duplicate_review");
}

export function recycleDuplicateCopies(paths: string[], onProgress: OnDelete): Promise<RecycleBatch> {
  return runDelete("recycle_duplicate_copies", { paths }, onProgress);
}

export async function startDuplicateReview(onProgress: (progress: DuplicateProgress) => void): Promise<DuplicateProgress> {
  if (inDesktopWebview()) {
    const channel = new Channel<DuplicateProgress>();
    channel.onmessage = onProgress;
    return invoke<DuplicateProgress>("start_duplicate_review", { onProgress: channel });
  }
  return awaitBrowserDuplicates(onProgress);
}

function awaitBrowserDuplicates(onProgress: (progress: DuplicateProgress) => void): Promise<DuplicateProgress> {
  const done = gate<DuplicateProgress>();
  return (async () => {
    const stopProgress = await listen<DuplicateProgress>("duplicate-progress", (event) => {
      onProgress(event.payload);
      if (event.payload.done) done.once(() => done.resolve(event.payload));
    });
    const stopError = await listen<string>("duplicate-error", (event) => {
      done.once(() => done.reject(new Error(event.payload)));
    });
    try {
      await invoke("start_duplicate_review_remote");
      return await done.promise;
    } finally {
      stopProgress();
      stopError();
    }
  })();
}
