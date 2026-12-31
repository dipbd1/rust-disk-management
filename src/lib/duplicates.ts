import type { DeletePreviewItem, DuplicateFile, DuplicateGroup } from "../types/filesystem";

export interface DuplicatePrompt {
  kind: "duplicates";
  paths: string[];
  title: string;
  items: DeletePreviewItem[];
  totalCount: number;
  totalBytes: number;
  note: string;
}

/** Every file in the group. The suggested keeper is first. */
export function groupFiles(group: DuplicateGroup): DuplicateFile[] {
  return [group.keeper, ...group.copies];
}

/** `keepPath` is the user's choice. Without one, or if it left the group, the suggestion stays. */
export function keptFile(group: DuplicateGroup, keepPath: string | undefined): DuplicateFile {
  return groupFiles(group).find((file) => file.path === keepPath) ?? group.keeper;
}

export function duplicatePrompt(group: DuplicateGroup, keepPath: string | undefined): DuplicatePrompt {
  const kept = keptFile(group, keepPath);
  const extras = groupFiles(group).filter((file) => file.path !== kept.path);
  const warning = kept.temporary ? " (in a temporary folder, which Windows or an app may clear)" : "";
  return {
    kind: "duplicates",
    paths: extras.map((file) => file.path),
    title: "Recycle the extra copies?",
    items: extras.map(({ path, name, sizeBytes }) => ({ path, name, sizeBytes })),
    totalCount: extras.length,
    totalBytes: group.wastedBytes,
    note: `This file stays: ${kept.path}${warning}`,
  };
}
