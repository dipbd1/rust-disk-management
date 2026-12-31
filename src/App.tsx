import { useEffect, useState } from "react";
import { ConfirmDelete } from "./components/explorer/ConfirmDelete";
import { DeleteProgressCard } from "./components/explorer/DeleteProgressCard";
import { RecycleConfirm } from "./components/explorer/RecycleConfirm";
import { RecycleReportDialog } from "./components/explorer/RecycleReportDialog";
import { Toast } from "./components/explorer/Toast";
import { AboutDialog } from "./components/layout/AboutDialog";
import { ElevationPrompt } from "./components/layout/ElevationPrompt";
import { SplitWorkspace } from "./components/layout/SplitWorkspace";
import { TopDriveBar } from "./components/layout/TopDriveBar";
import { UpdatePrompt } from "./components/layout/UpdatePrompt";
import { selectionOf } from "./store/selection";
import { useFileStore } from "./store/useFileStore";

function isTypingTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable;
}

export default function App() {
  const boot = useFileStore((state) => state.boot);
  const [aboutOpen, setAboutOpen] = useState(false);

  useEffect(() => {
    void boot();
  }, [boot]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (isTypingTarget(event.target)) return;
      const state = useFileStore.getState();
      if (state.permanentPrompt || state.recyclePrompt) return;
      if (event.key === "Escape") state.clearPicked();
      if (event.key !== "Delete") return;
      event.preventDefault();
      const selection = selectionOf(state);
      if (event.shiftKey) state.requestPermanentDelete(selection);
      else state.requestTrash(selection);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  return (
    <div className="flex h-full min-h-0 flex-col bg-[#0B0F17] text-slate-100">
      <TopDriveBar onOpenAbout={() => setAboutOpen(true)} />
      <SplitWorkspace />
      <ElevationPrompt />
      <AboutDialog open={aboutOpen} onClose={() => setAboutOpen(false)} />
      <UpdatePrompt />
      <ConfirmDelete />
      <RecycleConfirm />
      <RecycleReportDialog />
      <DeleteProgressCard />
      <Toast />
    </div>
  );
}
