import { describe, expect, it } from "vitest";
import { fileNode } from "./testSupport";
import { pick, selectionOf } from "./selection";
import { initialData, type FileData } from "./types";

const rows = ["a", "b", "c", "d"].map((name) => fileNode(`C:\\work\\${name}`));
const [a, b, c, d] = rows.map((row) => row.path);
const CTRL = { ctrl: true, shift: false };
const SHIFT = { ctrl: false, shift: true };

function click(state: FileData, index: number, keys: { ctrl: boolean; shift: boolean }): FileData {
  return { ...state, ...pick(state, rows[index], keys, rows) };
}

describe("picking rows", () => {
  const start: FileData = { ...initialData, selectedNodeId: a, pickAnchor: a };

  it("adds and removes one row with Ctrl", () => {
    const two = click(start, 2, CTRL);
    expect(selectionOf(two)).toEqual([a, c]);
    expect(selectionOf(click(two, 0, CTRL))).toEqual([c]);
  });

  it("takes a range with Shift, in either direction, from the same start", () => {
    const from = { ...start, selectedNodeId: b, pickAnchor: b };
    const down = click(from, 3, SHIFT);
    expect(selectionOf(down)).toEqual([b, c, d]);
    expect(selectionOf(click(down, 0, SHIFT))).toEqual([a, b]);
  });

  it("leaves out a selected row that this list does not show", () => {
    const elsewhere = { ...start, selectedNodeId: "C:\\Users", pickAnchor: "C:\\Users" };
    expect(selectionOf(click(elsewhere, 1, CTRL))).toEqual([b]);
    expect(selectionOf(click(elsewhere, 1, SHIFT))).toEqual([b]);
  });

  it("never picks a drive root", () => {
    const root = fileNode("C:\\");
    expect(pick(start, root, CTRL, [root, ...rows])).toEqual({});
  });

  it("has nothing selected after the last row is taken out", () => {
    expect(selectionOf(click(start, 0, CTRL))).toEqual([]);
  });
});
