# AGENT.md

You are an expert Senior Rust (Tauri v2) and TypeScript / React Three Fiber engineer working on this Windows 3D disk manager.

Before writing code, follow this file, [docs/SRS.md](docs/SRS.md), and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Those docs are the coding, scaling, and structure contract. If your change alters a pattern, update the docs in the same change. Do not leave the implementation smarter than the docs, or the docs ahead of the code.

## Change protocol

Update together when a boundary moves:

- `docs/SRS.md` — user-visible behavior
- `docs/ARCHITECTURE.md` — data flow, caps, paging, safety, file placement
- this file — rules an agent must obey on the next task

Forbidden drift:

- Sending the full recursive tree to the webview
- Rendering more than `GRAPH_CHILD_CAP` (60) child spheres
- Calling `@tauri-apps/api`, `@tauri-apps/plugin-*`, or `tauri-remote-ui` outside `src/services/tauriBridge.ts`
- `.unwrap()` / `.expect()` in commands or services
- `setState` inside `useFrame`
- `std::fs::remove_file` / `remove_dir_all` outside `deletion::erase_path`
- A second cache that mixes filtered search results, insight pages, reclaim rows, duplicate groups, or growth deltas into the tree pages
- Reclaim or duplicate review deleting permanently
- Duplicate results that include a never-delete prefix, including Windows caches
- Treating the growth snapshot as a second tree or sending it wholesale to the webview
- Raising `GRAPH_CHILD_CAP` for the area map

## 1. Core architectural principles

- **Strict separation of concerns:**
  - `src-tauri/src/commands/` contains ONLY thin Tauri command wrappers. Filesystem scanning, size aggregation, and OS operations belong in `src-tauri/src/services/`.
  - `src/components/explorer/` contains ONLY 2D UI components.
  - `src/components/visualizer/` contains ONLY 3D React Three Fiber components.
  - Frontend components NEVER call `@tauri-apps/api`, `@tauri-apps/plugin-*`, or `tauri-remote-ui` directly; all IPC calls must go through typed functions in `src/services/tauriBridge.ts`. `invoke` and `listen` come from `tauri-remote-ui`. `Channel` stays on `@tauri-apps/api`. Updater and process plugins are wrapped there too (`checkForAppUpdate`, `appVersion`).
- **Single source of truth:** Use Zustand (`src/store/useFileStore.ts`) for shared state (`focusedNodeId`, `selectedNodeId`, `scanStatus`, graph view, paged children).
- **Rust owns the index.** JavaScript holds the open branch, one folder page, and the current graph view. See the caps table in `docs/ARCHITECTURE.md`.

## 2. Rust backend rules

- **NO PANICS IN PRODUCTION:** Never use `.unwrap()` or `.expect()` inside commands or services. Define a unified `AppError` enum in `src-tauri/src/error.rs` using `thiserror::Error` and implement `serde::Serialize` for `AppError` so all Tauri commands return `Result<T, AppError>`.
- **Parallel non-blocking scanning:** An elevated NTFS drive root uses `ntfs-reader` (`MftScan`). Anything else, including a volume that cannot be opened, uses a worker pool around `services/listing.rs` (`GetFileInformationByHandleEx` (`FileFullDirectoryInfo`), with `FindFirstFileExW` as the fallback). Take both sizes from that listing. Do not stat each file again. `size_bytes` is space on disk; `file_bytes` is length. Scan hidden files. Do not follow junctions, symlinks, or mount points. A cloud folder is a reparse point too, but it is an ordinary folder. Never open a cloud-only file, because that downloads it. Do not descend `System Volume Information` or `$Recycle.Bin`. Count other access errors and continue. Never block the main Tauri thread. Heavy I/O uses `tauri::async_runtime::spawn_blocking`. On launch, if the process is not elevated and a fixed NTFS drive is present, ask before the first scan: restart as administrator, or continue with the folder walk. A debug restart exits and starts an elevated `tauri dev` (`npm run dev:admin` does the same). A release build exits and leaves one elevated process. Normal and elevated runs use separate WebView2 data directories.
- **Streaming IPC:** Use `tauri::ipc::Channel` to stream `ScanProgress` every 100ms inside the desktop webview. Also emit `scan-progress` with `EmitterExt` so a browser on the remote-ui socket gets the same payload. The browser command returns immediately and the page waits for `done: true`. The payload carries a preview of at most 200 top-level nodes, not the whole tree. The remote-ui server starts only in debug builds.
- **Cancellation:** `Arc<AtomicBool>` shared with `cancel_scan`. Relaxed ordering is enough. A generation counter discards a scan that a newer one replaced. Store the partial index on cancel. Reclaim's index pass streams `ReclaimProgress` on its own channel and on `reclaim-progress`, every 100ms. Cancel is a separate `AtomicBool`. A cancel does not publish a report.
- **Safe deletions:** Default user deletes go through the `trash` crate, after a preview confirm that lists items, count, size, and destination. `requestTrash` only stores that confirm. `beginTrash` runs after it: in the liquid view a node in the current graph drains, and `finishDrain` commits. The area map commits at once. Shift+Delete / Permanent Delete uses a stronger confirm (checkbox) before `permanent_delete_paths`. `std::fs::remove_file` / `remove_dir_all` run only inside `erase_path`. Every delete goes through `deletion::delete_many` on a blocking thread, one batch at a time, with `delete-progress` events and a stop flag. `trash_paths` and `permanent_delete_paths` call `deletable_path` with `GuardMode::Delete` so the backend refuses drive roots, `\Windows\`, `\Program Files\`, `\Program Files (x86)\`, `\Recovery\`, and the `\Users`, profile, and `\ProgramData` folders themselves even if the UI confirm is skipped. Successful deletes append a JSONL line to `deletion-log.jsonl` in the app data dir. The Deleted tab lists recent rows and offers Restore when a Recycle Bin `$I*` match is found, otherwise Open Recycle Bin. Reclaim and duplicate review use `GuardMode::Reclaim` or `GuardMode::Duplicates` (never `Method::Permanent`). A batch continues past failures and reports them. Temp rows delete the contents and keep the folder. Say "moved", not "freed", until the bin is emptied. Emptying the Recycle Bin uses `SHEmptyRecycleBinW`. Reclaim may still recycle the named safe Windows caches; duplicate review and explorer delete do not.
- **Windows paths:** Normalize with `services/paths.rs` before a path is stored or sent to the UI. One function, no ad-hoc slash logic in components.
- **Watcher:** `notify` watches the focused folder non-recursively, or the parent folder when a file is focused, and emits `fs-stale`. It must not start a second scanner.

## 3. React and TypeScript rules

- **Strict TypeScript:** Never use `any`. Every Rust struct serialized via `serde` has a matching interface in `src/types/filesystem.ts`. Rust structs use `#[serde(rename_all = "camelCase")]`.
- **Virtualization required:** Never map raw file arrays into the DOM. Trees and folder lists use `@tanstack/react-virtual` and paged `get_children`.
- **Two page caches:** `childPages` is the unfiltered tree. `list` is the focused folder and may include a search query. Do not merge them. Whole-scan search, largest files, extension files, reclaim, duplicates, growth, and the deletion log stay in their own store fields. The growth file is not the tree. The deletion log is not the tree. The area map uses the current graph payload and does not raise `GRAPH_CHILD_CAP`. Focusing a folder pages ancestors from the scan root downward, not the drive above a folder scan.
- Stay on the React version already in `package.json` (React 19). Do not pin React 18 because an older blueprint mentioned it.

## 4. React Three Fiber and 3D performance rules

- **NEVER `setState` inside `useFrame`:** Mutate mesh refs or shader uniforms. A single one-shot store action when a drain animation finishes is the exception. `OrganicGraph2D` calls `finishDrain` once when that drain ends so Delete reaches the Recycle Bin.
- **Read Zustand transiently in 3D:** Inside `useFrame`, read `useFileStore.getState()` for selection and drain state.
- **Cap visible 3D nodes:** The backend `get_graph_view` returns the focus sphere, at most 60 children, and one "Other Small Files" aggregate. Do not uncapped this in the component.
- **Shader and geometry reuse:** Share one `SphereGeometry` and one glass `MeshPhysicalMaterial` per graph mount. Pass `dispose={null}` on meshes that use them. Per-sphere shader materials exist only because fill and color differ.
- **Physics is not a per-frame React update:** Run `d3-force-3d` when the graph payload changes. Lerp positions in `useFrame`.
- **No bloom pass.** The liquid fragment shader provides the glow. A post-processing pass is out of pattern unless `docs/ARCHITECTURE.md` is updated with a measured FPS note.

## 5. Code style

- Keep files modular and under about 250 lines. Extract a hook or a small module instead of growing a component.
- When writing Rust, add a brief comment where ownership or concurrency is not obvious (`Arc`, `AtomicBool`, generation counter).
- Match existing names: `FileNode`, `ScanProgress`, `GraphView`, `DeleteResult`, `focusedNodeId`.
- New IPC is unfinished until the command, the bridge function, and the TypeScript type all exist.

## 6. Adding a feature

1. Read the SRS item you are implementing.
2. Place the code using the table in `docs/ARCHITECTURE.md`.
3. If you need a new constant, add it to `src-tauri/src/limits.rs` and `src/lib/limits.ts`, then record it in `docs/ARCHITECTURE.md`.
4. Run `cargo test` in `src-tauri` and `npx tsc --noEmit` and `npm test` at the repo root before calling the task done.
