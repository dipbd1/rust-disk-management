import { duplicatePrompt, groupFiles, keptFile } from "../../lib/duplicates";
import { formatBytes } from "../../lib/format";
import { useFileStore } from "../../store/useFileStore";
import type { DuplicateGroup } from "../../types/filesystem";

export function DuplicateCard({
  group,
  keepPath,
  onKeep,
}: {
  group: DuplicateGroup;
  keepPath: string | undefined;
  onKeep: (path: string) => void;
}) {
  const promptRecycle = useFileStore((state) => state.promptRecycle);
  const kept = keptFile(group, keepPath);
  return (
    <article className="rounded-md border border-white/10 p-2">
      <div className="flex items-center justify-between gap-2">
        <p className="text-sm text-slate-100">{formatBytes(group.wastedBytes)} wasted</p>
        <button
          type="button"
          className="h-7 rounded-md border border-amber-300/40 px-2 text-xs text-amber-100"
          onClick={() => promptRecycle(duplicatePrompt(group, keepPath))}
        >
          Recycle copies
        </button>
      </div>
      <fieldset className="mt-1 max-h-40 overflow-auto">
        <legend className="text-[11px] text-slate-400">Choose the file to keep</legend>
        {groupFiles(group).map((file) => {
          const keeping = file.path === kept.path;
          return (
            <label key={file.path} className="flex cursor-pointer items-center gap-2 rounded px-1 py-0.5 hover:bg-white/5">
              <input
                type="radio"
                name={`keep-${group.id}`}
                className="h-3.5 w-3.5 shrink-0 accent-cyan-400"
                checked={keeping}
                onChange={() => onKeep(file.path)}
              />
              <span className={`min-w-0 flex-1 truncate text-[11px] ${keeping ? "text-cyan-100" : "text-slate-400"}`} title={file.path}>
                {file.path}
              </span>
              {file.temporary ? <span className="shrink-0 text-[10px] text-amber-200">Temporary</span> : null}
              {keeping ? <span className="shrink-0 text-[10px] text-cyan-200">Keep</span> : null}
            </label>
          );
        })}
      </fieldset>
    </article>
  );
}
