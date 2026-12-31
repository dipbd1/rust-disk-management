import { useRef } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { categoryTextClass, nodeGlyph } from "../../lib/colors";
import { nodeTitle } from "../../lib/format";
import { useFileStore } from "../../store/useFileStore";
import type { FileNode } from "../../types/filesystem";
import { NodeContextMenu } from "./NodeContextMenu";
import { SizeCell } from "./SizeCell";
import { parentFolderLabel } from "./growthSort";
import { useRowSelected } from "./useRowSelected";

const ROW_HEIGHT = 44;

interface NodePageProps {
  nodes: FileNode[];
  total: number;
  empty: string;
  onOpen: (node: FileNode) => void;
  onLoadMore?: () => void;
}

export function NodePage({ nodes, total, empty, onOpen, onLoadMore }: NodePageProps) {
  const parentRef = useRef<HTMLDivElement>(null);
  const isSelected = useRowSelected();
  const pickNode = useFileStore((state) => state.pickNode);
  const more = Boolean(onLoadMore) && nodes.length < total;
  const count = nodes.length + (more ? 1 : 0);
  const virtualizer = useVirtualizer({
    count,
    getScrollElement: () => parentRef.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 8,
  });
  if (nodes.length === 0) {
    return <p className="px-3 py-4 text-sm text-slate-500">{empty}</p>;
  }
  return (
    <div ref={parentRef} className="min-h-0 flex-1 overflow-auto">
      <div className="relative w-full" style={{ height: virtualizer.getTotalSize() }}>
        {virtualizer.getVirtualItems().map((item) => {
          const node = nodes[item.index];
          return (
            <div key={node?.id ?? "more"} className="absolute top-0 left-0 w-full" style={{ transform: `translateY(${item.start}px)` }}>
              {node ? (
                <NodeContextMenu node={node}>
                  <button
                    type="button"
                    aria-selected={isSelected(node)}
                    className={`flex h-11 w-full items-center gap-2 px-3 text-left text-sm select-none ${isSelected(node) ? "bg-cyan-400/15" : "hover:bg-white/5"}`}
                    onClick={(event) => {
                      if (event.ctrlKey || event.shiftKey) pickNode(node, { ctrl: event.ctrlKey, shift: event.shiftKey }, nodes);
                      else onOpen(node);
                    }}
                    title={nodeTitle(node)}
                  >
                    <span className={`w-4 shrink-0 text-center ${categoryTextClass(node)}`}>{nodeGlyph(node)}</span>
                    <span className="min-w-0 flex-1">
                      <span className="block truncate">{node.name}</span>
                      <span className="block truncate text-xs text-slate-500">{parentFolderLabel(node.path)}</span>
                    </span>
                    <SizeCell node={node} />
                  </button>
                </NodeContextMenu>
              ) : (
                <button type="button" className="h-11 w-full px-3 text-left text-xs text-cyan-200 hover:bg-white/5" onClick={onLoadMore}>
                  Load more
                </button>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
