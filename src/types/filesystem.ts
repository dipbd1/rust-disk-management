export interface DriveInfo {
  mount: string;
  label: string;
  fileSystem: string;
  totalBytes: number;
  availableBytes: number;
  isRemovable: boolean;
}

export type NodeKind = "folder" | "file" | "aggregate";

export type FileCategory = "folder" | "media" | "code" | "heavy" | "other";

export interface FileNode {
  id: string;
  name: string;
  path: string;
  parentId: string | null;
  kind: NodeKind;
  category: FileCategory;
  /** Space on disk. Order, shares, and totals use this one. */
  sizeBytes: number;
  /** File length. More than `sizeBytes` for compressed, sparse, and cloud-only files. */
  fileBytes: number;
  /** The contents are in the cloud and Windows downloads them when the file is opened. */
  cloudOnly: boolean;
  childCount: number;
  folderCount?: number;
  fileCount?: number;
  percentOfParent: number;
}

export interface SatellitePreview {
  parentPath: string;
  nodes: FileNode[];
}

export interface ScanProgress {
  generation: number;
  scannedCount: number;
  currentPath: string;
  elapsedMs: number;
  accessDeniedCount: number;
  root: FileNode | null;
  topLevel: FileNode[];
  satellites?: SatellitePreview[];
  done: boolean;
  cancelled: boolean;
}

export interface ChildrenPage {
  parentPath: string;
  total: number;
  offset: number;
  nodes: FileNode[];
}

export interface GraphView {
  focus: FileNode;
  children: FileNode[];
  other: FileNode | null;
}

export interface DeleteResult {
  freedBytes: number;
  removedPath: string;
  ancestors: FileNode[];
}

export type DeletionMethod = "recycleBin" | "permanent";

export interface DeletionLogEntry {
  unixMs: number;
  path: string;
  sizeBytes: number;
  method: DeletionMethod;
}

export interface RestoreResult {
  restored: boolean;
  path: string;
  message: string;
}

export interface DeletePreviewItem {
  path: string;
  name: string;
  sizeBytes: number;
}

export interface ElevationStatus {
  elevated: boolean;
  ntfsPresent: boolean;
}

export interface InsightPage {
  total: number;
  offset: number;
  nodes: FileNode[];
}

export type LargestSort = "size" | "name" | "folder";

export interface LargestOrder {
  sort: LargestSort;
  descending: boolean;
}

export interface ExtensionRow {
  extension: string;
  count: number;
  sizeBytes: number;
  other: boolean;
}

export interface ExtensionRollup {
  rows: ExtensionRow[];
}

export type ReclaimTier = "safe" | "rebuild" | "review" | "system";

export interface ReclaimRow {
  id: string;
  tier: ReclaimTier;
  title: string;
  sentence: string;
  revealPath: string;
  sizeBytes: number;
  itemCount: number;
  canRecycle: boolean;
}

export interface RecycleBinStatus {
  sizeBytes: number;
  itemCount: number;
  available: boolean;
}

export interface ReclaimReport {
  rows: ReclaimRow[];
  recycleBin: RecycleBinStatus;
}

export interface ReclaimScanResult {
  cancelled: boolean;
  report: ReclaimReport | null;
}

export type ReclaimPhase = "index" | "bin";

export type ReclaimGroupStatus = "scanning" | "pending" | "done";

export interface ReclaimGroupTick {
  id: string;
  title: string;
  sizeBytes: number;
  status: ReclaimGroupStatus;
}

/** Throttled reclaim pass. `checked / total` is the index walk. The bin query is the last phase. */
export interface ReclaimProgress {
  checked: number;
  total: number;
  currentPath: string;
  phase: ReclaimPhase;
  groups: ReclaimGroupTick[];
  done: boolean;
  cancelled: boolean;
}

/** An item that stayed where it was, and why. */
export interface RecycleFailure {
  path: string;
  reason: string;
}

/** `freedBytes` left their folders. The space is free only once the bin is emptied. */
export interface RecycleBatch {
  freedBytes: number;
  results: DeleteResult[];
  failures: RecycleFailure[];
  /** Stopped before the end. What was not reached is in neither list. */
  cancelled: boolean;
}

export interface DeleteProgress {
  done: number;
  total: number;
  freedBytes: number;
  currentPath: string;
}

export interface DuplicateFile {
  path: string;
  name: string;
  sizeBytes: number;
  /** Sits in a temp or cache folder. */
  temporary: boolean;
}

export interface DuplicateGroup {
  id: string;
  sizeBytes: number;
  wastedBytes: number;
  keeper: DuplicateFile;
  copies: DuplicateFile[];
}

export interface DuplicateProgress {
  checked: number;
  total: number;
  currentPath: string;
  done: boolean;
  cancelled: boolean;
  truncated: boolean;
  groups: DuplicateGroup[];
}

/** `entered`: the earlier scan kept only its largest files, and this one was not among them. */
export type GrowthChange = "grew" | "new" | "entered";

export interface GrowthEntry {
  path: string;
  name: string;
  kind: NodeKind;
  change: GrowthChange;
  /** For `entered`, the most it can have been. */
  previousBytes: number;
  sizeBytes: number;
  deltaBytes: number;
}

/** `takenMs` is the id of a saved scan, and 0 when its date was not saved. */
export interface GrowthSnapshot {
  takenMs: number;
  totalBytes: number;
}

export interface GrowthDelta {
  root: string;
  hasBaseline: boolean;
  previousTotal: number;
  totalBytes: number;
  entries: GrowthEntry[];
  /** Earlier scans of this place, newest first. */
  snapshots: GrowthSnapshot[];
  baselineMs: number | null;
  /** The earlier scan saved file lengths, so both sides use them. */
  byLength: boolean;
}

export interface BinEmptyResult {
  freedBytes: number;
}
