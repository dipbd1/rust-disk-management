import type {
  DeletePreviewItem,
  DeleteProgress,
  DeletionLogEntry,
  DriveInfo,
  DuplicateProgress,
  ExtensionRollup,
  FileNode,
  GraphView,
  GrowthDelta,
  GrowthEntry,
  InsightPage,
  LargestOrder,
  ReclaimProgress,
  ReclaimReport,
  ScanProgress,
} from "../types/filesystem";
import type { BinToast, DeleteMethod, RecycleReport } from "../lib/recycle";
import type { PickKeys } from "./selection";

export type LeftTab =
  | "explorer"
  | "largest"
  | "search"
  | "types"
  | "reclaim"
  | "duplicates"
  | "growth"
  | "deleted";

export interface ExtensionTarget {
  extension: string;
  other: boolean;
}

export interface DuplicateRun extends DuplicateProgress {
  running: boolean;
}

/** The delete that is running. `total` is 0 while the bin empties. */
export interface DeleteRun extends DeleteProgress {
  method: DeleteMethod;
  stopping: boolean;
}

type PreviewFields = {
  title: string;
  items: DeletePreviewItem[];
  totalCount: number;
  totalBytes: number;
  note?: string;
};

export type RecyclePrompt =
  | (PreviewFields & { kind: "reclaim"; ids: string[] })
  | (PreviewFields & { kind: "bin"; outcome?: string })
  | (PreviewFields & { kind: "duplicates"; paths: string[] })
  | (PreviewFields & { kind: "path"; paths: string[] });

export type PermanentPrompt = PreviewFields & { paths: string[] };

export type ScanStatus = "idle" | "scanning" | "ready" | "cancelled" | "error";

export type PageSource = "preview" | "index";

export interface ChildPage {
  parentPath: string;
  nodes: FileNode[];
  total: number;
  complete: boolean;
  source: PageSource;
}

export interface FolderList {
  parentPath: string;
  query: string;
  nodes: FileNode[];
  total: number;
  complete: boolean;
}

export interface FileData {
  drives: DriveInfo[];
  activeDrive: string | null;
  rootId: string | null;
  scanStatus: ScanStatus;
  progress: ScanProgress | null;
  nodes: Record<string, FileNode>;
  childPages: Record<string, ChildPage>;
  list: FolderList | null;
  focusedNodeId: string | null;
  selectedNodeId: string | null;
  /** Rows picked with Ctrl or Shift. Empty after a plain click, which sets only `selectedNodeId`. */
  pickedPaths: string[];
  pickAnchor: string | null;
  expandedIds: string[];
  graphView: GraphView | null;
  query: string;
  stale: boolean;
  stalePath: string | null;
  toast: string | BinToast | null;
  permanentPrompt: PermanentPrompt | null;
  drainingId: string | null;
  deleteRun: DeleteRun | null;
  elevated: boolean;
  elevationPrompt: boolean;
  pendingMount: string | null;
  leftTab: LeftTab;
  largestPage: InsightPage | null;
  searchPage: InsightPage | null;
  extensions: ExtensionRollup | null;
  extensionTarget: ExtensionTarget | null;
  extensionPage: InsightPage | null;
  reclaim: ReclaimReport | null;
  reclaimBusy: boolean;
  reclaimProgress: ReclaimProgress | null;
  duplicateRun: DuplicateRun | null;
  growth: GrowthDelta | null;
  recyclePrompt: RecyclePrompt | null;
  recycleReport: RecycleReport | null;
  deletionLog: DeletionLogEntry[] | null;
}

export interface FileActions {
  boot: () => Promise<void>;
  scanDrive: (mount: string) => Promise<void>;
  cancelScan: () => Promise<void>;
  rescan: () => Promise<void>;
  setQuery: (query: string) => void;
  selectNode: (id: string) => void;
  pickNode: (node: FileNode, keys: PickKeys, rows: readonly FileNode[]) => void;
  clearPicked: () => void;
  focusNode: (id: string) => Promise<void>;
  toggleExpanded: (id: string) => Promise<void>;
  loadMoreTree: (parentPath: string) => Promise<void>;
  loadMoreList: () => Promise<void>;
  reveal: (path: string) => Promise<void>;
  copyNodePath: (path: string) => Promise<void>;
  requestTrash: (paths: readonly string[]) => void;
  finishDrain: (path: string) => void;
  requestPermanentDelete: (paths: readonly string[]) => void;
  confirmPermanentDelete: () => Promise<void>;
  dismissConfirm: () => void;
  stopDelete: () => Promise<void>;
  loadDeletionLog: () => Promise<void>;
  restoreDeletion: (path: string) => Promise<void>;
  openRecycleBinFolder: () => Promise<void>;
  dismissToast: () => void;
  continueWithoutElevation: (remember: boolean) => Promise<void>;
  restartElevated: () => Promise<void>;
  setLeftTab: (tab: LeftTab) => void;
  loadLargest: (order: LargestOrder) => Promise<void>;
  loadMoreLargest: (order: LargestOrder) => Promise<void>;
  searchWhole: (query: string) => Promise<void>;
  loadMoreSearch: (query: string) => Promise<void>;
  loadExtensions: () => Promise<void>;
  closeExtension: () => void;
  openExtension: (target: ExtensionTarget) => Promise<void>;
  loadMoreExtension: () => Promise<void>;
  openLocated: (node: FileNode) => Promise<void>;
  openGrowth: (entry: GrowthEntry) => Promise<void>;
  loadReclaim: () => Promise<void>;
  cancelReclaim: () => Promise<void>;
  loadGrowth: (baseline: number) => Promise<void>;
  scanFolder: () => Promise<void>;
  startDuplicates: () => Promise<void>;
  cancelDuplicates: () => Promise<void>;
  promptRecycle: (prompt: RecyclePrompt) => void;
  confirmRecycle: () => Promise<void>;
  dismissRecycle: () => void;
  dismissRecycleReport: () => void;
  requestEmptyBin: () => Promise<void>;
}

export type FileStore = FileData & FileActions;

export const initialData: FileData = {
  drives: [],
  activeDrive: null,
  rootId: null,
  scanStatus: "idle",
  progress: null,
  nodes: {},
  childPages: {},
  list: null,
  focusedNodeId: null,
  selectedNodeId: null,
  pickedPaths: [],
  pickAnchor: null,
  expandedIds: [],
  graphView: null,
  query: "",
  stale: false,
  stalePath: null,
  toast: null,
  permanentPrompt: null,
  drainingId: null,
  deleteRun: null,
  elevated: false,
  elevationPrompt: false,
  pendingMount: null,
  leftTab: "explorer",
  largestPage: null,
  searchPage: null,
  extensions: null,
  extensionTarget: null,
  extensionPage: null,
  reclaim: null,
  reclaimBusy: false,
  reclaimProgress: null,
  duplicateRun: null,
  growth: null,
  recyclePrompt: null,
  recycleReport: null,
  deletionLog: null,
};
