import type { ChildPage, FileData, FolderList } from "./types";
import type { ChildrenPage, DeleteResult, FileNode, GraphView, InsightPage, ScanProgress } from "../types/filesystem";
import { CHILD_PAGE_SIZE, GRAPH_CHILD_CAP } from "../lib/limits";
import { nearestAncestorId, removedTest } from "../lib/paths";

export function upsert(nodes: Record<string, FileNode>, incoming: readonly FileNode[]): Record<string, FileNode> {
  if (incoming.length === 0) return nodes;
  const next = { ...nodes };
  for (const node of incoming) next[node.id] = node;
  return next;
}

export function nodeByPath(nodes: Record<string, FileNode>, path: string): FileNode | undefined {
  const direct = nodes[path];
  if (direct) return direct;
  for (const node of Object.values(nodes)) {
    if (node.id === path || node.path === path) return node;
  }
  return undefined;
}

export function capGraph(view: GraphView): GraphView {
  return {
    focus: view.focus,
    children: view.children.slice(0, GRAPH_CHILD_CAP),
    other: view.other,
  };
}

export function graphNodes(view: GraphView): FileNode[] {
  const nodes = [view.focus, ...view.children];
  if (view.other) nodes.push(view.other);
  return nodes;
}

export function placeholderNode(mount: string, label: string, usedBytes: number): FileNode {
  return {
    id: mount,
    name: label || mount.replace(/\\$/, ""),
    path: mount,
    parentId: null,
    kind: "folder",
    category: "folder",
    sizeBytes: Math.max(0, usedBytes),
    fileBytes: Math.max(0, usedBytes),
    cloudOnly: false,
    childCount: 0,
    percentOfParent: 0,
  };
}

export function applyPreview(state: FileData, progress: ScanProgress): Partial<FileData> {
  const incoming = progress.root ? [progress.root, ...progress.topLevel] : progress.topLevel;
  const nodes = upsert(state.nodes, incoming);
  let childPages = state.childPages;
  let rootId = state.rootId;
  let expandedIds = state.expandedIds;
  let focusedNodeId = state.focusedNodeId;
  let selectedNodeId = state.selectedNodeId;
  if (progress.root) {
    rootId = progress.root.id;
    if (!expandedIds.includes(progress.root.id)) expandedIds = [...expandedIds, progress.root.id];
    if (!focusedNodeId) focusedNodeId = progress.root.id;
    if (!selectedNodeId) selectedNodeId = progress.root.id;
    const existing = childPages[progress.root.path];
    if (!existing || existing.source === "preview") {
      childPages = {
        ...childPages,
        [progress.root.path]: {
          parentPath: progress.root.path,
          nodes: progress.topLevel,
          total: Math.max(progress.topLevel.length, progress.root.childCount),
          complete: false,
          source: "preview",
        },
      };
    }
  }
  return {
    nodes,
    childPages,
    rootId,
    expandedIds,
    focusedNodeId,
    selectedNodeId,
    progress,
    scanStatus: progress.cancelled ? "cancelled" : "scanning",
  };
}

export function applyIndexPage(state: FileData, page: ChildrenPage, append: boolean): Partial<FileData> {
  const previous = state.childPages[page.parentPath];
  const base = append && previous ? previous.nodes : [];
  const seen = new Set(base.map((node) => node.id));
  const merged = base.slice();
  for (const node of page.nodes) {
    if (!seen.has(node.id)) merged.push(node);
  }
  const pageEntry: ChildPage = {
    parentPath: page.parentPath,
    nodes: merged,
    total: page.total,
    complete: merged.length >= page.total || page.nodes.length < CHILD_PAGE_SIZE,
    source: "index",
  };
  return {
    nodes: upsert(state.nodes, page.nodes),
    childPages: { ...state.childPages, [page.parentPath]: pageEntry },
  };
}

export function applyList(state: FileData, page: ChildrenPage, query: string, append: boolean): Partial<FileData> {
  const previous = append && state.list?.parentPath === page.parentPath ? state.list.nodes : [];
  const seen = new Set(previous.map((node) => node.id));
  const merged = previous.slice();
  for (const node of page.nodes) {
    if (!seen.has(node.id)) merged.push(node);
  }
  const list: FolderList = {
    parentPath: page.parentPath,
    query,
    nodes: merged,
    total: page.total,
    complete: merged.length >= page.total || page.nodes.length < CHILD_PAGE_SIZE,
  };
  return { nodes: upsert(state.nodes, page.nodes), list };
}

function prunePage(page: InsightPage | null, gone: (path: string) => boolean): InsightPage | null {
  if (!page) return null;
  const nodes = page.nodes.filter((node) => !gone(node.path));
  return { ...page, nodes, total: Math.max(nodes.length, page.total - (page.nodes.length - nodes.length)) };
}

/** Takes everything a batch deleted out of the store, and puts in the new totals of the parents. */
export function applyDeletes(state: FileData, results: readonly DeleteResult[]): Partial<FileData> {
  if (results.length === 0) return { drainingId: null, deletionLog: null };
  const removed = results.map((result) => result.removedPath);
  const gone = removedTest(removed);
  const parents = new Map<string, FileNode>();
  for (const result of results) {
    for (const node of result.ancestors) if (!gone(node.path)) parents.set(node.id, node);
  }
  const patch = (node: FileNode) => parents.get(node.id) ?? node;

  const nodes: Record<string, FileNode> = {};
  for (const [id, node] of Object.entries(state.nodes)) {
    if (!gone(node.path) && !gone(id)) nodes[id] = node;
  }
  for (const [id, node] of parents) nodes[id] = node;

  const childPages: Record<string, ChildPage> = {};
  for (const [key, page] of Object.entries(state.childPages)) {
    if (gone(key)) continue;
    const kept = page.nodes.filter((node) => !gone(node.path));
    const patched = kept.length !== page.nodes.length || kept.some((node) => parents.has(node.id));
    childPages[key] = patched
      ? { ...page, nodes: kept.map(patch), total: Math.max(kept.length, page.total - (page.nodes.length - kept.length)) }
      : page;
  }

  let list = state.list;
  if (list && gone(list.parentPath)) {
    list = null;
  } else if (list) {
    const kept = list.nodes.filter((node) => !gone(node.path)).map(patch);
    list = { ...list, nodes: kept, total: Math.max(kept.length, list.total - (list.nodes.length - kept.length)) };
  }

  const nearest = (path: string) => nearestAncestorId([...parents.values()], path) ?? state.rootId;
  const { focusedNodeId: focus, selectedNodeId: selected } = state;
  const focusedNodeId = focus !== null && gone(focus) ? nearest(focus) : focus;
  const selectedNodeId = selected !== null && gone(selected) ? focusedNodeId : selected;
  const pickedPaths = state.pickedPaths.filter((path) => !gone(path));

  let graphView = state.graphView;
  if (graphView && gone(graphView.focus.path)) {
    graphView = null;
  } else if (graphView) {
    graphView = {
      focus: patch(graphView.focus),
      children: graphView.children.filter((node) => !gone(node.path)).map(patch),
      other: graphView.other && !gone(graphView.other.path) ? patch(graphView.other) : null,
    };
  }

  return {
    nodes,
    childPages,
    list,
    expandedIds: state.expandedIds.filter((id) => !gone(id)),
    focusedNodeId,
    selectedNodeId,
    pickedPaths,
    graphView,
    drainingId: null,
    largestPage: prunePage(state.largestPage, gone),
    searchPage: prunePage(state.searchPage, gone),
    extensionPage: prunePage(state.extensionPage, gone),
    extensions: null,
    reclaim: null,
    deletionLog: null,
  };
}
