import { formatBytes } from "../../lib/format";
import type { FileNode } from "../../types/filesystem";

/** Space on disk. A cloud-only file takes none, so its own size is named beside the mark. */
export function SizeCell({ node }: { node: FileNode }) {
  return (
    <>
      {node.cloudOnly ? (
        <span className="shrink-0 rounded-full bg-sky-400/15 px-1.5 text-[10px] leading-4 whitespace-nowrap text-sky-200">
          Cloud only · {formatBytes(node.fileBytes)}
        </span>
      ) : null}
      <span className="w-16 shrink-0 text-right text-xs text-slate-400 tabular-nums">{formatBytes(node.sizeBytes)}</span>
    </>
  );
}
