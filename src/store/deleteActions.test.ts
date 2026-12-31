import { beforeEach, describe, expect, it, vi } from "vitest";
import * as bridge from "../services/tauriBridge";
import { useVisualizerStore } from "../components/visualizer/visualizerState";
import { batchOf, fileNode, graphOf } from "./testSupport";
import type { RecycleBatch } from "../types/filesystem";
import { initialData } from "./types";
import { useFileStore } from "./useFileStore";

vi.mock("../services/tauriBridge");

const FILE = "C:\\work\\old.iso";

async function confirmTrash() {
  const store = useFileStore.getState();
  store.requestTrash([FILE]);
  await store.confirmRecycle();
}

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(bridge.trashPaths).mockResolvedValue(batchOf([FILE]));
  useVisualizerStore.setState({ surface: "liquid" });
  useFileStore.setState({
    ...initialData,
    nodes: { [FILE]: fileNode(FILE) },
    graphView: graphOf("C:\\work", [FILE]),
  });
});

describe("confirming a move to the Recycle Bin", () => {
  it("deletes straight away while the area map is showing", async () => {
    useVisualizerStore.setState({ surface: "map" });
    await confirmTrash();
    await vi.waitFor(() => expect(useFileStore.getState().toast).not.toBeNull());
    expect(bridge.trashPaths).toHaveBeenCalledExactlyOnceWith([FILE], expect.any(Function));
    expect(useFileStore.getState().drainingId).toBeNull();
    expect(useFileStore.getState().nodes[FILE]).toBeUndefined();
  });

  it("waits for the drain while the liquid view is showing", async () => {
    await confirmTrash();
    expect(useFileStore.getState().drainingId).toBe(FILE);
    expect(bridge.trashPaths).not.toHaveBeenCalled();
    useFileStore.getState().finishDrain(FILE);
    expect(bridge.trashPaths).toHaveBeenCalledExactlyOnceWith([FILE], expect.any(Function));
  });

  it("says the item moved, and offers to empty the bin", async () => {
    useVisualizerStore.setState({ surface: "map" });
    await confirmTrash();
    await vi.waitFor(() => expect(useFileStore.getState().toast).not.toBeNull());
    expect(useFileStore.getState().toast).toEqual({
      text: "Moved 10 B to the Recycle Bin. Empty the bin to free the space.",
      offerEmptyBin: true,
    });
  });
});

describe("deleting several items", () => {
  const OTHER = "C:\\work\\new.iso";
  const INSIDE = "C:\\work\\docs\\a.txt";
  const DOCS = "C:\\work\\docs";

  beforeEach(() => {
    const nodes = Object.fromEntries([FILE, OTHER, INSIDE].map((path) => [path, fileNode(path)]));
    useFileStore.setState({
      nodes: { ...nodes, [DOCS]: { ...fileNode(DOCS, 40), kind: "folder" } },
      largestPage: { total: 5, offset: 0, nodes: [fileNode(FILE), fileNode(OTHER)] },
    });
  });

  it("asks once, and counts a file inside a picked folder with the folder", () => {
    useFileStore.getState().requestTrash([FILE, INSIDE, DOCS, "C:\\"]);
    expect(useFileStore.getState().recyclePrompt).toMatchObject({ paths: [FILE, DOCS], totalCount: 2, totalBytes: 50 });
  });

  it("does not wait for a drain, and takes what went out of the open lists", async () => {
    vi.mocked(bridge.trashPaths).mockResolvedValue(batchOf([FILE, DOCS], [OTHER]));
    useFileStore.setState({ pickedPaths: [FILE, OTHER, DOCS] });
    useFileStore.getState().requestTrash([FILE, OTHER, DOCS]);
    await useFileStore.getState().confirmRecycle();
    await vi.waitFor(() => expect(useFileStore.getState().recycleReport).not.toBeNull());
    const state = useFileStore.getState();
    expect(Object.keys(state.nodes)).toEqual([OTHER]);
    expect(state.largestPage).toMatchObject({ total: 4, nodes: [{ path: OTHER }] });
    expect(state.pickedPaths).toEqual([OTHER]);
    expect(state.deleteRun).toBeNull();
  });

  it("shows progress, stops once, and refuses a second delete", async () => {
    let finish: (batch: RecycleBatch) => void = () => {};
    vi.mocked(bridge.permanentDeletePaths).mockImplementation((_paths, onProgress) => {
      onProgress({ done: 1, total: 2, freedBytes: 10, currentPath: OTHER });
      return new Promise((resolve) => (finish = resolve));
    });
    const store = useFileStore.getState();
    store.requestPermanentDelete([FILE, OTHER]);
    const running = store.confirmPermanentDelete();
    expect(useFileStore.getState().deleteRun).toMatchObject({ method: "permanent", done: 1, total: 2 });
    store.requestTrash([OTHER]);
    expect(useFileStore.getState().recyclePrompt).toBeNull();
    expect(useFileStore.getState().toast).toContain("still running");
    await store.stopDelete();
    await store.stopDelete();
    expect(bridge.cancelDelete).toHaveBeenCalledOnce();
    finish({ ...batchOf([FILE]), cancelled: true });
    await running;
    expect(useFileStore.getState().toast).toBe("Stopped. Permanently deleted · 10 B freed");
  });
});
