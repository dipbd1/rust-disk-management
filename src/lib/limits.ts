/** Keep in sync with src-tauri/src/limits.rs and docs/ARCHITECTURE.md. */
export const CHILD_PAGE_SIZE = 400;
export const GRAPH_CHILD_CAP = 60;
export const HEAVY_FILE_BYTES = 5 * 1024 * 1024 * 1024;
export const SATELLITE_PARENTS = 12;
export const SATELLITE_CHILDREN = 5;
export const INSIGHT_PAGE_SIZE = 400;
export const EXTENSION_TOP = 12;
export const DUPLICATE_MIN_BYTES = 1024 * 1024;
export const DUPLICATE_GROUP_CAP = 100;
export const GROWTH_FILE_CAP = 200;
export const GROWTH_SNAPSHOT_CAP = 30;
export const GROWTH_RECENT_KEEP = 5;
export const RECLAIM_DOWNLOAD_MIN_BYTES = 100 * 1024 * 1024;
export const RECLAIM_DOWNLOAD_AGE_DAYS = 30;
export const DELETION_LOG_CAP = 200;
/** Rows a delete dialog lists before it says how many more there are. */
export const PREVIEW_ROW_CAP = 200;
