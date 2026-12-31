import { beforeEach, describe, expect, it, vi } from "vitest";
import * as bridge from "../services/tauriBridge";
import { useVisualizerStore } from "../components/visualizer/visualizerState";
import { fileNode, graphOf } from "./testSupport";
import { initialData } from "./types";
import { useFileStore } from "./useFileStore";

vi.mock("../services/tauriBridge");

const FILE = "C:\\work\\old.iso";

async function confirmTrash() {
  const store = useFileStore.getState();
  store.requestTrash(FILE);
  await store.confirmRecycle();
}

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(bridge.trashPath).mockResolvedValue({ freedBytes: 10, removedPath: FILE, ancestors: [] });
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
    expect(bridge.trashPath).toHaveBeenCalledExactlyOnceWith(FILE);
    expect(useFileStore.getState().drainingId).toBeNull();
    expect(useFileStore.getState().nodes[FILE]).toBeUndefined();
  });

  it("waits for the drain while the liquid view is showing", async () => {
    await confirmTrash();
    expect(useFileStore.getState().drainingId).toBe(FILE);
    expect(bridge.trashPath).not.toHaveBeenCalled();
    useFileStore.getState().finishDrain(FILE);
    expect(bridge.trashPath).toHaveBeenCalledExactlyOnceWith(FILE);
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
