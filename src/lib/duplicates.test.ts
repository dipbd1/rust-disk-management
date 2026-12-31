import { describe, expect, it } from "vitest";
import type { DuplicateGroup } from "../types/filesystem";
import { duplicatePrompt, groupFiles } from "./duplicates";

const file = (path: string, temporary = false) => ({ path, name: "photo.jpg", sizeBytes: 10, temporary });
const PICTURES = "C:\\Users\\me\\Pictures\\photo.jpg";
const DISK = "D:\\photo.jpg";
const TEMP = "C:\\Users\\me\\AppData\\Local\\Temp\\photo.jpg";
const group: DuplicateGroup = {
  id: "h",
  sizeBytes: 10,
  wastedBytes: 20,
  keeper: file(PICTURES),
  copies: [file(DISK), file(TEMP, true)],
};

describe("choosing which duplicate to keep", () => {
  it("keeps the suggested file by default", () => {
    const prompt = duplicatePrompt(group, undefined);
    expect(prompt.paths).toEqual([DISK, TEMP]);
    expect(prompt.note).toContain(PICTURES);
  });

  it("recycles every file except the chosen one", () => {
    const prompt = duplicatePrompt(group, DISK);
    expect(prompt.paths).toEqual([PICTURES, TEMP]);
    expect(prompt.totalCount).toBe(2);
    expect(prompt.note).toContain(DISK);
  });

  it("falls back to the suggestion when the choice is not in the group", () => {
    expect(duplicatePrompt(group, "C:\\other.jpg").paths).toEqual([DISK, TEMP]);
  });

  it("warns when the chosen file is in a temporary folder", () => {
    expect(duplicatePrompt(group, TEMP).note).toMatch(/temporary folder/i);
    expect(duplicatePrompt(group, DISK).note).not.toMatch(/temporary folder/i);
  });

  it("lists the suggested file first", () => {
    expect(groupFiles(group).map((item) => item.path)).toEqual([PICTURES, DISK, TEMP]);
  });
});
