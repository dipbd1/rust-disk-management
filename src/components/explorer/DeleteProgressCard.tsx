import { formatBytes } from "../../lib/format";
import type { DeleteMethod } from "../../lib/recycle";
import { useFileStore } from "../../store/useFileStore";

const TITLES: Record<DeleteMethod, string> = {
  recycleBin: "Moving to the Recycle Bin",
  permanent: "Deleting permanently",
  emptyBin: "Emptying the Recycle Bin",
};

/** Fades in after a moment, so a quick delete does not flash it. */
export function DeleteProgressCard() {
  const run = useFileStore((state) => state.deleteRun);
  const stopDelete = useFileStore((state) => state.stopDelete);
  if (!run) return null;
  const counted = run.total > 1;
  const share = counted ? (run.done / run.total) * 100 : 0;
  return (
    <section
      aria-label={TITLES[run.method]}
      className="delete-progress fixed bottom-4 left-1/2 z-40 w-[26rem] max-w-[calc(100vw-2rem)] -translate-x-1/2 rounded-xl border border-white/10 bg-slate-900/95 p-3 text-sm shadow-2xl"
    >
      <div className="flex items-center gap-3">
        <p className="min-w-0 flex-1 truncate font-medium text-white" role="status">
          {run.stopping ? "Stopping after this item" : TITLES[run.method]}
        </p>
        {counted ? (
          <span className="shrink-0 text-xs text-slate-300 tabular-nums">
            {run.done.toLocaleString()} of {run.total.toLocaleString()} · {formatBytes(run.freedBytes)}
          </span>
        ) : null}
        {counted ? (
          <button
            type="button"
            disabled={run.stopping}
            className="shrink-0 rounded-md border border-white/10 px-2 py-1 text-xs hover:bg-white/5 disabled:opacity-40"
            onClick={() => void stopDelete()}
          >
            Stop
          </button>
        ) : null}
      </div>
      <div className="mt-2 h-1 overflow-hidden rounded bg-white/10">
        <div
          className={`h-full bg-cyan-300/80 ${counted ? "" : "w-full animate-pulse"}`}
          style={counted ? { width: `${share}%` } : undefined}
        />
      </div>
      {run.currentPath ? (
        <p className="mt-1.5 truncate text-[11px] text-slate-500" title={run.currentPath}>
          {run.currentPath}
        </p>
      ) : null}
    </section>
  );
}
