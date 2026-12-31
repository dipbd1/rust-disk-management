import { summaryLine } from "../../lib/deletePreview";
import { useFileStore } from "../../store/useFileStore";

/** What moved and what did not, after a cleanup that only partly worked. */
export function RecycleReportDialog() {
  const report = useFileStore((state) => state.recycleReport);
  const dismiss = useFileStore((state) => state.dismissRecycleReport);
  const requestEmptyBin = useFileStore((state) => state.requestEmptyBin);
  if (!report) return null;
  const failed = report.failures.length;
  const permanent = report.method === "permanent";
  const verb = permanent ? "deleted" : "moved";
  return (
    <div className="fixed inset-0 z-50 grid place-items-center bg-black/60 p-4" role="presentation">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="recycle-report-title"
        className="flex w-full max-w-lg flex-col rounded-xl border border-white/10 bg-slate-900/95 p-4 shadow-2xl"
      >
        <h2 id="recycle-report-title" className="text-base font-medium text-white">
          {failed === 1 ? `1 item could not be ${verb}` : `${failed.toLocaleString()} items could not be ${verb}`}
        </h2>
        <p className="mt-2 text-sm text-slate-300">
          {report.movedCount > 0
            ? `${permanent ? "Permanently deleted" : "Moved to the Recycle Bin"}: ${summaryLine(report.movedCount, report.movedBytes)}.`
            : `Nothing was ${verb}.`}
          {report.stopped ? " You stopped before the end." : null}
        </p>
        <p className="mt-1 text-sm text-slate-400">These are still in place:</p>
        <ul className="mt-3 max-h-56 overflow-auto rounded-md border border-white/10 bg-black/20">
          {report.failures.map((failure) => (
            <li key={failure.path} className="border-b border-white/5 px-3 py-2 last:border-b-0">
              <p className="break-all text-sm text-slate-100">{failure.path}</p>
              <p className="text-[11px] break-words text-slate-400">{failure.reason}</p>
            </li>
          ))}
        </ul>
        <div className="mt-4 flex justify-end gap-2">
          {!permanent && report.movedCount > 0 ? (
            <button type="button" className="rounded-md border border-white/10 px-3 py-1.5 text-sm hover:bg-white/5" onClick={() => void requestEmptyBin()}>
              Empty bin…
            </button>
          ) : null}
          <button type="button" className="rounded-md border border-white/10 px-3 py-1.5 text-sm hover:bg-white/5" onClick={dismiss}>
            Close
          </button>
        </div>
      </div>
    </div>
  );
}
