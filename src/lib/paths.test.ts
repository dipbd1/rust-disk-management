import { describe, expect, it } from "vitest";
import { outermostPaths, removedTest } from "./paths";

describe("removed paths", () => {
  it("covers a folder and what is in it, not a name that only starts the same", () => {
    const gone = removedTest(["C:\\dev\\cache"]);
    expect(gone("C:\\dev\\cache")).toBe(true);
    expect(gone("C:\\dev\\cache\\a\\b.bin")).toBe(true);
    expect(gone("C:\\dev\\cache-two")).toBe(false);
    expect(gone("C:\\dev")).toBe(false);
  });

  it("drops repeats and paths inside another", () => {
    expect(outermostPaths(["C:\\a\\b", "C:\\a", "C:\\ab", "C:\\a"])).toEqual(["C:\\a", "C:\\ab"]);
  });
});
