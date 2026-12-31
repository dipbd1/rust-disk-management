import { beforeEach, describe, expect, it, vi } from "vitest";
import * as bridge from "../services/tauriBridge";
import { batchOf, fileNode } from "./testSupport";
import { initialData, type RecyclePrompt } from "./types";
import { useFileStore } from "./useFileStore";

vi.mock("../services/tauriBridge");

const A = "C:\\work\\a.bin";
const B = "C:\\work\\b.bin";
const PREVIEW = { title: "", items: [], totalCount: 0, totalBytes: 0 };
const RECLAIM: RecyclePrompt = { ...PREVIEW, kind: "reclaim", ids: ["a", "b"] };

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(bridge.reclaimReport).mockResolvedValue({ cancelled: true, report: null });
  useFileStore.setState({ ...initialData, nodes: { [A]: fileNode(A), [B]: fileNode(B) } });
});

describe("a cleanup batch", () => {
  it("removes what moved and reports what did not", async () => {
    vi.mocked(bridge.recycleReclaim).mockResolvedValue(batchOf([A], [B]));
    useFileStore.setState({ recyclePrompt: RECLAIM });
    await useFileStore.getState().confirmRecycle();
    const state = useFileStore.getState();
    expect(state.nodes[A]).toBeUndefined();
    expect(state.nodes[B]).toBeDefined();
    expect(state.recycleReport).toMatchObject({ method: "recycleBin", movedCount: 1, movedBytes: 10, failures: [{ path: B, reason: "in use" }] });
    expect(state.toast).toBeNull();
  });

  it("says moved and offers to empty the bin when everything moved", async () => {
    vi.mocked(bridge.recycleDuplicateCopies).mockResolvedValue(batchOf([A, B]));
    useFileStore.setState({ recyclePrompt: { ...PREVIEW, kind: "duplicates", paths: [A, B] } });
    await useFileStore.getState().confirmRecycle();
    const state = useFileStore.getState();
    expect(state.recycleReport).toBeNull();
    expect(state.toast).toEqual({
      text: "Moved 20 B to the Recycle Bin. Empty the bin to free the space.",
      offerEmptyBin: true,
    });
  });
});

describe("offering to empty the bin", () => {
  it("asks first, with the size of the whole bin", async () => {
    vi.mocked(bridge.recycleBinStatus).mockResolvedValue({ sizeBytes: 2048, itemCount: 7, available: true });
    await useFileStore.getState().requestEmptyBin();
    expect(useFileStore.getState().recyclePrompt).toMatchObject({ kind: "bin", totalCount: 7, totalBytes: 2048 });
    expect(bridge.emptyRecycleBin).not.toHaveBeenCalled();
  });

  it("does not start a reclaim pass that nobody opened", async () => {
    vi.mocked(bridge.emptyRecycleBin).mockResolvedValue({ freedBytes: 2048 });
    useFileStore.setState({ recyclePrompt: { ...PREVIEW, kind: "bin" } });
    await useFileStore.getState().confirmRecycle();
    expect(bridge.reclaimReport).not.toHaveBeenCalled();
  });
});
