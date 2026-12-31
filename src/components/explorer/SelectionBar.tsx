import { useMemo } from "react";
import { summaryLine } from "../../lib/deletePreview";
import { deletable } from "../../store/selection";
import { useFileStore } from "../../store/useFileStore";

/** Shown while two or more rows are picked. */
export function SelectionBar() {
  const picked = useFileStore((state) => state.pickedPaths);
  const nodes = useFileStore((state) => state.nodes);
  const clearPicked = useFileStore((state) => state.clearPicked);
  const requestTrash = useFileStore((state) => state.requestTrash);
  const bytes = useMemo(
    () => deletable({ nodes }, picked).reduce((sum, path) => sum + (nodes[path]?.sizeBytes ?? 0), 0),
    [nodes, picked],
  );
  if (picked.length < 2) return null;
  return (
    <div className="flex h-8 shrink-0 items-center gap-2 border-b border-white/10 bg-cyan-400/10 px-3 text-xs">
      <span className="min-w-0 flex-1 truncate text-cyan-100" role="status">
        Selected: {summaryLine(picked.length, bytes)}
      </span>
      <button type="button" className="shrink-0 text-amber-200 hover:underline" onClick={() => requestTrash(picked)}>
        Move to Recycle Bin
      </button>
      <button type="button" className="shrink-0 text-slate-300 hover:underline" onClick={clearPicked}>
        Clear
      </button>
    </div>
  );
}
