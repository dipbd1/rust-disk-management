import { isDriveRoot, outermostPaths } from "../lib/paths";
import type { FileNode } from "../types/filesystem";
import { nodeByPath } from "./cache";
import type { FileData } from "./types";

export interface PickKeys {
  ctrl: boolean;
  shift: boolean;
}

/** The paths that Delete and the menus act on: the picked set, or the one selected row. */
export function selectionOf(state: Pick<FileData, "pickedPaths" | "selectedNodeId">): string[] {
  if (state.pickedPaths.length > 0) return state.pickedPaths;
  return state.selectedNodeId ? [state.selectedNodeId] : [];
}

export function canDestroy(state: Pick<FileData, "nodes">, path: string): boolean {
  if (isDriveRoot(path)) return false;
  return nodeByPath(state.nodes, path)?.kind !== "aggregate";
}

/** What a delete of `paths` covers. An item inside another picked folder goes with that folder. */
export function deletable(state: Pick<FileData, "nodes">, paths: readonly string[]): string[] {
  return outermostPaths(paths.filter((path) => canDestroy(state, path)));
}

/**
 * Ctrl adds or removes one row. Shift takes every row from the last plain or Ctrl click to this one.
 * `rows` is the list on screen, so a row that another tab selected never joins in unseen.
 */
export function pick(state: FileData, node: FileNode, keys: PickKeys, rows: readonly FileNode[]): Partial<FileData> {
  const order = rows.map((row) => row.path).filter((path) => canDestroy(state, path));
  const target = order.indexOf(node.path);
  if (target < 0) return {};
  const shown = new Set(order);
  const base = selectionOf(state).filter((path) => shown.has(path));
  if (keys.shift) {
    const from = state.pickAnchor ? order.indexOf(state.pickAnchor) : -1;
    const start = from >= 0 ? from : base.length > 0 ? order.indexOf(base[0]) : target;
    const range = order.slice(Math.min(start, target), Math.max(start, target) + 1);
    const picked = keys.ctrl ? [...new Set([...base, ...range])] : range;
    return { pickedPaths: picked, pickAnchor: order[start], selectedNodeId: node.path };
  }
  const picked = base.includes(node.path) ? base.filter((path) => path !== node.path) : [...base, node.path];
  return { pickedPaths: picked, pickAnchor: node.path, selectedNodeId: picked[picked.length - 1] ?? null };
}
