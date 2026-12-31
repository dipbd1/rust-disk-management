import { useMemo } from "react";
import { useFileStore } from "../../store/useFileStore";
import type { FileNode } from "../../types/filesystem";

/** Picked rows, or the one selected row when nothing is picked. */
export function useRowSelected(): (node: FileNode) => boolean {
  const pickedPaths = useFileStore((state) => state.pickedPaths);
  const selectedNodeId = useFileStore((state) => state.selectedNodeId);
  return useMemo(() => {
    const picked = new Set(pickedPaths);
    return (node) => (picked.size > 0 ? picked.has(node.path) : node.id === selectedNodeId);
  }, [pickedPaths, selectedNodeId]);
}
