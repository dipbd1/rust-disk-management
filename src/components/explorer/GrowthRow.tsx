import { categoryTextClass, nodeGlyph } from "../../lib/colors";
import { formatBytes } from "../../lib/format";
import { GROWTH_FILE_CAP } from "../../lib/limits";
import type { GrowthChange, GrowthEntry } from "../../types/filesystem";
import { deltaShare, growthNode, parentFolderLabel } from "./growthSort";

const BADGES: Record<GrowthChange, { label: string; title: string; className: string } | null> = {
  grew: null,
  new: { label: "New", title: "It was not there in the earlier scan.", className: "bg-emerald-400/15 text-emerald-200" },
  entered: {
    label: `Entered top ${GROWTH_FILE_CAP}`,
    title: `The earlier scan kept only its ${GROWTH_FILE_CAP} largest files. This one is new, or it was smaller than those.`,
    className: "bg-white/10 text-slate-300",
  },
};

interface GrowthRowProps {
  entry: GrowthEntry;
  maxDelta: number;
  selected: boolean;
  onOpen: (entry: GrowthEntry) => void;
}

export function GrowthRow({ entry, maxDelta, selected, onOpen }: GrowthRowProps) {
  const node = growthNode(entry);
  const kindLabel = entry.kind === "folder" ? "Folder" : "File";
  const badge = BADGES[entry.change];
  return (
    <button
      type="button"
      title={entry.path}
      aria-selected={selected}
      className={`flex h-[52px] w-full items-center gap-2 overflow-hidden px-2 text-left text-sm select-none ${selected ? "bg-cyan-400/15" : "hover:bg-white/5"}`}
      onClick={() => onOpen(entry)}
    >
      <span className="w-4 shrink-0 text-center" style={{ color: categoryTextClass(node) }} aria-hidden="true">
        {nodeGlyph(node)}
      </span>
      <span className="sr-only">{kindLabel}</span>
      <span className="min-w-0 flex-1">
        <span className="flex min-w-0 items-center gap-1.5">
          <span className="truncate">{entry.name}</span>
          {badge ? (
            <span className={`shrink-0 rounded-full px-1.5 text-[10px] leading-4 ${badge.className}`} title={badge.title}>
              {badge.label}
            </span>
          ) : null}
        </span>
        <span className="block truncate text-xs text-slate-500">{parentFolderLabel(entry.path)}</span>
      </span>
      <span className="flex shrink-0 flex-col items-end gap-1">
        <span className="flex items-center gap-2">
          <span className="h-1 w-12 overflow-hidden rounded bg-white/10" aria-hidden="true">
            <span className="block h-full bg-cyan-300/80" style={{ width: deltaShare(entry.deltaBytes, maxDelta) }} />
          </span>
          <span className="w-16 text-right font-mono text-[11px] text-emerald-200 tabular-nums">
            {entry.change === "entered" ? "≥" : ""}+{formatBytes(entry.deltaBytes)}
          </span>
        </span>
        <span className="text-[10px] whitespace-nowrap text-slate-500 tabular-nums">
          {formatBytes(entry.sizeBytes)} · was {entry.change === "entered" ? "at most " : ""}
          {formatBytes(entry.previousBytes)}
        </span>
      </span>
    </button>
  );
}
