import { create } from "zustand";
import { errorMessage } from "../lib/format";
import {
  confirmPermanentDelete,
  copyNodePath,
  finishDrain,
  requestPermanentDelete,
  requestTrash,
  reveal,
  stopDelete,
} from "./deleteActions";
import { loadDeletionLog, openRecycleBinFolder, restoreDeletion } from "./deletionLogActions";
import { focusNode, loadMoreList, loadMoreTree, setQuery, toggleExpanded } from "./navActions";
import {
  cancelDuplicates,
  cancelReclaim,
  confirmRecycle,
  dismissRecycle,
  dismissRecycleReport,
  loadReclaim,
  promptRecycle,
  requestEmptyBin,
  startDuplicates,
} from "./cleanupActions";
import {
  loadExtensions,
  loadGrowth,
  loadLargest,
  loadMoreExtension,
  loadMoreLargest,
  loadMoreSearch,
  openExtension,
  openGrowth,
  openLocated,
  scanFolder,
  searchWhole,
} from "./insightActions";
import { boot, cancelActiveScan, continueWithoutElevation, rescan, restartElevated, scanDrive } from "./scanActions";
import { pick } from "./selection";
import { initialData, type FileStore } from "./types";

export const useFileStore = create<FileStore>((set, get) => ({
  ...initialData,
  boot: () => boot(set, get),
  scanDrive: (mount) => scanDrive(set, get, mount, true),
  cancelScan: async () => {
    try {
      await cancelActiveScan();
    } catch (error) {
      set({ toast: errorMessage(error) });
    }
  },
  rescan: () => rescan(set, get),
  setQuery: (query) => setQuery(set, get, query),
  selectNode: (id) => set({ selectedNodeId: id, pickedPaths: [], pickAnchor: id }),
  pickNode: (node, keys, rows) => set((state) => pick(state, node, keys, rows)),
  clearPicked: () => set({ pickedPaths: [] }),
  focusNode: (id) => focusNode(set, get, id),
  toggleExpanded: (id) => toggleExpanded(set, get, id),
  loadMoreTree: (parentPath) => loadMoreTree(set, get, parentPath),
  loadMoreList: () => loadMoreList(set, get),
  reveal: (path) => reveal(path, set),
  copyNodePath: (path) => copyNodePath(path, set),
  requestTrash: (paths) => requestTrash(set, get, paths),
  finishDrain: (path) => finishDrain(set, get, path),
  requestPermanentDelete: (paths) => requestPermanentDelete(set, get, paths),
  confirmPermanentDelete: () => confirmPermanentDelete(set, get),
  dismissConfirm: () => set({ permanentPrompt: null }),
  stopDelete: () => stopDelete(set, get),
  loadDeletionLog: () => loadDeletionLog(set),
  restoreDeletion: (path) => restoreDeletion(set, path),
  openRecycleBinFolder: () => openRecycleBinFolder(set),
  dismissToast: () => set({ toast: null }),
  continueWithoutElevation: (remember) => continueWithoutElevation(set, get, remember),
  restartElevated: () => restartElevated(set, get),
  setLeftTab: (tab) => set({ leftTab: tab, pickedPaths: [], pickAnchor: null }),
  loadLargest: (order) => loadLargest(set, order),
  loadMoreLargest: (order) => loadMoreLargest(set, get, order),
  searchWhole: (query) => searchWhole(set, query),
  loadMoreSearch: (query) => loadMoreSearch(set, get, query),
  loadExtensions: () => loadExtensions(set),
  closeExtension: () => set({ extensionTarget: null, extensionPage: null, pickedPaths: [] }),
  openExtension: (target) => openExtension(set, target),
  loadMoreExtension: () => loadMoreExtension(set, get),
  openLocated: (node) => openLocated(set, get, node),
  openGrowth: (entry) => openGrowth(set, get, entry),
  loadReclaim: () => loadReclaim(set, get),
  cancelReclaim: () => cancelReclaim(set),
  loadGrowth: (baseline) => loadGrowth(set, get, baseline),
  scanFolder: () => scanFolder(set, get),
  startDuplicates: () => startDuplicates(set, get),
  cancelDuplicates: () => cancelDuplicates(set),
  promptRecycle: (prompt) => promptRecycle(set, prompt),
  confirmRecycle: () => confirmRecycle(set, get),
  dismissRecycle: () => dismissRecycle(set),
  dismissRecycleReport: () => dismissRecycleReport(set),
  requestEmptyBin: () => requestEmptyBin(set, get),
}));
