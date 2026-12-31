import type { FileNode, GraphView, RecycleBatch } from "../types/filesystem";

export function fileNode(path: string, sizeBytes = 10): FileNode {
  return {
    id: path,
    name: path.slice(path.lastIndexOf("\\") + 1),
    path,
    parentId: null,
    kind: "file",
    category: "other",
    sizeBytes,
    fileBytes: sizeBytes,
    cloudOnly: false,
    childCount: 0,
    percentOfParent: 0,
  };
}

export function graphOf(focus: string, children: string[]): GraphView {
  return { focus: { ...fileNode(focus), kind: "folder" }, children: children.map((path) => fileNode(path)), other: null };
}

export function batchOf(moved: string[], failed: string[] = []): RecycleBatch {
  return {
    freedBytes: moved.length * 10,
    results: moved.map((removedPath) => ({ freedBytes: 10, removedPath, ancestors: [] })),
    failures: failed.map((path) => ({ path, reason: "in use" })),
    cancelled: false,
  };
}
