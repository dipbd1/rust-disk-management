# Architecture and scaling patterns

This file is the source of truth for how the app is structured and how it stays fast. `docs/SRS.md` says what the product must do. This file says how code is allowed to do it. `AGENT.md` tells coding agents to follow both and to update them when a pattern changes.

## Data flow

```text
TopDriveBar / tree / graph
        │  Zustand actions only
        ▼
src/services/tauriBridge.ts     ← only frontend module that imports Tauri IPC
        │  invoke + listen (tauri-remote-ui) and Channel (@tauri-apps/api)
        ▼
src-tauri/src/commands/         ← thin wrappers, no scanning logic
        ▼
src-tauri/src/services/         ← scanner, index, watcher, drive listing
        ▼
ScanIndex (RAM)                 ← full tree stays here
```

The webview never receives the whole recursive tree. It receives:

- drive list
- a progress payload every 100ms with the root, at most 200 largest direct children, and moons for the 12 largest of those folders (5 children each)
- one page of direct children (default 400, max 1000) for a folder the user opened
- one graph view: the focused folder, its 60 largest children, and one aggregate sphere
- one insight page (largest files, whole-scan search, or extension files; default 400, max 1000)
- one extension rollup (top 12 plus Other)
- reclaim rows (catalog matches only) and the Recycle Bin size
- duplicate groups (at most 100) after an opt-in review
- a growth delta list for the current root
- a capped recent deletion-log page (not the tree)

## Constants (keep these in sync)

| Constant | Rust | TypeScript | Value |
| --- | --- | --- | --- |
| Child page size | `limits::CHILD_PAGE_DEFAULT` | `CHILD_PAGE_SIZE` | 400 |
| Child page max | `limits::CHILD_PAGE_MAX` | requested by Rust clamp | 1000 |
| Graph children | `limits::GRAPH_CHILD_CAP` | `GRAPH_CHILD_CAP` | 60 |
| Progress preview | `limits::PROGRESS_PREVIEW` | not sent above this | 200 |
| Moon parents | `limits::SATELLITE_PARENTS` | `SATELLITE_PARENTS` | 12 |
| Moons per parent | `limits::SATELLITE_CHILDREN` | `SATELLITE_CHILDREN` | 5 |
| Progress interval | `limits::PROGRESS_INTERVAL_MS` | n/a | 100 |
| Heavy file | `limits::HEAVY_FILE_BYTES` | `HEAVY_FILE_BYTES` | 5 GiB |
| Insight page | `limits::INSIGHT_PAGE_DEFAULT` | `INSIGHT_PAGE_SIZE` | 400 |
| Extension rollup | `limits::EXTENSION_TOP` | `EXTENSION_TOP` | 12 |
| Duplicate minimum | `limits::DUPLICATE_MIN_BYTES` | `DUPLICATE_MIN_BYTES` | 1 MiB |
| Duplicate groups | `limits::DUPLICATE_GROUP_CAP` | `DUPLICATE_GROUP_CAP` | 100 |
| Growth files | `limits::GROWTH_FILE_CAP` | `GROWTH_FILE_CAP` | 200 |
| Growth snapshots per root | `limits::GROWTH_SNAPSHOT_CAP` | `GROWTH_SNAPSHOT_CAP` | 30 |
| Newest snapshots that all stay | `limits::GROWTH_RECENT_KEEP` | `GROWTH_RECENT_KEEP` | 5 |
| Rows in a delete dialog | none | `PREVIEW_ROW_CAP` | 200 |
| Old download | `limits::RECLAIM_DOWNLOAD_MIN_BYTES` | `RECLAIM_DOWNLOAD_MIN_BYTES` | 100 MiB |
| Download age | `limits::RECLAIM_DOWNLOAD_AGE_DAYS` | `RECLAIM_DOWNLOAD_AGE_DAYS` | 30 days |
| Deletion log | `limits::DELETION_LOG_CAP` | `DELETION_LOG_CAP` | 200 |
| Sphere radius | n/a | `scale.ts` | 0.4 – 3.5 |

Rust is authoritative for paging and the graph cap. Do not re-implement the cap only in the UI.

## Backend patterns

- `ScanIndex` is an arena: `Vec<NodeRecord>` plus `HashMap` path → id. Each node has `size_bytes` (space on disk, used for every order and total) and `file_bytes` (length), and a file can be `cloud_only`. Both sizes bubble to ancestors while scanning. Children are sorted once at the end.
- IDs sent to the UI are normalized Windows paths. `normalize_path` strips `\\?\`, flips slashes, and keeps the trailing slash only for drive roots (`C:\`).
- `start_scan` runs on `spawn_blocking`. A generation counter drops results from a scan that was replaced. Cancel is `Arc<AtomicBool>` with relaxed ordering.
- An elevated NTFS drive root is read with `ntfs-reader` (`MftScan`), one sequential pass over the Master File Table. `mft/entry.rs` reads both sizes from the record: length is the unnamed data stream; space on disk is that length in whole clusters, or 8-byte steps inside the record, or the `WofCompressedData` stream. The library does not expose the allocated size of sparse, NTFS-compressed, and cloud files, so `settle_sizes` asks `GetCompressedFileSizeW` for those after the pass. A folder with a cloud reparse tag is a container. Hard-link bytes are counted once, under the Win32 name. Every other reparse point is recorded and not treated as a container. If the volume cannot be opened, the scan falls through to the folder walk.
- Every other root uses a worker pool around `services/listing.rs`, which reads a folder with `GetFileInformationByHandleEx` (`FileFullDirectoryInfo`): length, allocation, attributes, and reparse tag in one query. A drive that refuses it falls back to `FindFirstFileExW`. `GetCompressedFileSizeW` runs only for a file with contents and no allocation that is not cloud, sparse, or compressed. Workers only enumerate. The blocking thread owns the index. `insert_ready` does not parse a path that is already normalized.
- On launch, a non-elevated process with a fixed NTFS drive asks whether to restart as administrator. Continue starts the folder walk. The choice can be remembered. The top bar keeps a Faster scan action. `npm run dev:admin` runs `tauri dev` elevated, so Cargo owns the process. Stop any other dev session first; both need port 1420. The in-app restart does the same handoff and then exits. A release build starts the installed exe and exits. Normal and elevated runs use different WebView2 directories under the app local data dir: `webview-user` or `webview-admin`.
- Progress streaming uses a callback in the scanner. The command adapts that callback to `tauri::ipc::Channel`. Tests do not need a Tauri runtime.
- On cancel, the partial index is kept so the user can browse what was already found.
- Every delete is `deletion::delete_many`, called from `commands/delete_cmd.rs` on `spawn_blocking`. `trash_one` uses the `trash` crate. `erase_path` is the only caller of `remove_file` / `remove_dir_all`. `AppState::begin_delete` allows one batch at a time and `cancel_delete` stops it between items. Progress is the `delete-progress` event, for the webview and the browser. Both run `deletable_path` with `GuardMode::Delete` (drive roots, `\Windows\`, `\Program Files\`, `\Program Files (x86)\`, `\Recovery\`, and the `\Users`, profile, and `\ProgramData` folders themselves) before touching disk, independent of UI confirms. Reclaim and duplicate recycle use `GuardMode::Reclaim` or `GuardMode::Duplicates` so named Windows caches stay reclaim-only. A `Target` with `contents_only` (the Temp rows) lists the folder and deletes its items, so the folder and anything in use stay. `delete_many` drops paths inside another selected path, continues past a failure, and returns `results` and `failures`. Both then call `ScanIndex::remove_path`, which subtracts both sizes up the ancestor chain and returns those nodes. A batch sends each ancestor once, with its last totals. Successful deletes append to `deletion-log.jsonl` in `app_data_dir` (capped read of 200 newest rows). `restore_deleted` best-effort matches a Recycle Bin `$I*` info file and renames the `$R*` content back; if that fails, the UI opens the Recycle Bin via `shell:RecycleBinFolder`. Delete confirms are structured previews (items, count, bytes, destination), not free-text only.
- The watcher is non-recursive on the focused folder, or the parent folder when a file is focused, debounced, and emits `fs-stale`. It does not rescan. The UI shows a rescan action. Rescan always restarts from the active drive so ancestor totals stay honest.
- Commands return `Result<T, AppError>`. `AppError` serializes as a string. No `.unwrap()` or `.expect()` in commands or services. `Builder::run` in `lib.rs` is the one allowed startup `.expect()`.
- Insight queries live in `services/insights/`. The insight cache (size-descending file ids, one alternate largest-files order, the extension rollup, and the last search hit list) sits beside the session, keyed by the index revision. Largest files can be ordered by size, name, or parent folder. Search and extension files stay size-descending. It is not the tree and it is not merged into `childPages` or `list`.
- Reclaim matching, the never-delete guard, and duplicate grouping live in `services/reclaim/`, `services/guard.rs`, and `services/duplicates/`. Commands in `commands/reclaim_cmd.rs` only adapt the reclaim results. Opening Reclaim does not scan. `reclaim_report` is async: it copies node facts under the session lock, then matches the catalog on `spawn_blocking` and queries the Recycle Bin after that walk. `node_modules` needs a `package.json` fact in the same folder, and a fact inside a listed folder is skipped, which relies on the index inserting parents first. The matcher takes a progress callback so tests do not need a Tauri runtime. Progress uses a `Channel` in the webview and `reclaim-progress` on the browser socket, throttled to 100ms. Each tick carries the entries checked, the current path, and the catalog group totals. It does not carry the row list. Cancel is a separate `AtomicBool` plus a generation counter. A cancelled pass does not publish a report, so the previous report stays. The command returns that report, or `cancelled` with no report. The browser calls `reclaim_report_remote`, which returns immediately, and waits for `reclaim-report`, or for a cancelled `reclaim-progress`, so the socket invoke does not time out. Download age checks run after the session lock is released. Recycle resolves targets the same way, then calls `deletion::delete_many`. Reclaim and duplicate recycle never use `Method::Permanent`.
- Duplicate hashing runs on `spawn_blocking`, off the scan thread, and only after the user starts it. Cancel is a separate `AtomicBool`. Progress uses a `Channel` in the webview and `duplicate-progress` on the browser socket. Groups are capped at 100. `duplicate_copy_paths` accepts any file of a group, including the suggested keeper, and refuses unless an unchanged file of that group stays on disk.
- A non-cancelled scan writes `growth-snapshots.json` in the app data directory (`app_data_dir`). The file stores dated snapshots per root, each with the total, direct child sizes, and the 200 largest files, thinned by `history/store.rs`. `growth_delta` compares the scan in memory with the snapshot the user picked, or the one before this scan, and returns the delta and the list of dates. The snapshots are not sent to the webview. The webview reorders that in-memory delta by growth, size, or kind. Choosing a growth row focuses that folder in the graph, or the parent folder of a file, and selects the entry.
- Recycle Bin size is `SHQueryRecycleBinW`, through `recycle_bin_status` when the toast offers to empty the bin. Emptying it is `SHEmptyRecycleBinW`. The scanner still does not descend `$Recycle.Bin`.
- Folder scan uses `tauri-plugin-dialog` from `pick_scan_folder`. The existing scanner chooses MFT or the folder walk.
- Auto-updates use `tauri-plugin-updater` (endpoint `…/releases/latest/download/latest.json`) and `tauri-plugin-process` for relaunch. `bundle.createUpdaterArtifacts` is true; release CI signs with `TAURI_SIGNING_PRIVATE_KEY` and uploads `latest.json`. When that secret is absent, the release workflow disables updater artifacts for that run so MSI/NSIS still build. The public key lives in `plugins.updater.pubkey` (see `RELEASING.md` for private-key secrets). Frontend calls go only through `tauriBridge.ts`. Startup check is non-blocking; About has a manual check.
- Debug builds start `tauri-remote-ui` on `127.0.0.1:9090` from `lib.rs`, with the desktop window left active. Release builds do not open that socket. Vite proxies `/remote_ui_ws`, `/remote_ui_info`, and `/remote_ui_disconnect` to that port. A browser on `http://localhost:1420` uses the same commands once that process is listening. If the socket drops, the page reconnects instead of leaving for the plugin disconnect screen.
- The desktop webview calls `start_scan` and receives progress on a `Channel`. The browser calls `start_scan_remote`, which returns immediately, and waits for `scan-progress` with `done: true`. That avoids the remote-ui invoke timeout. Boot attaches to a scan already running for that drive, or replays a finished one. Choosing a drive or Rescan passes `force` and starts a new walk. One emit task coalesces browser progress. Failures emit `scan-error`. `fs-stale` uses `EmitterExt` too.

## Frontend patterns

- Zustand (`useFileStore`) is the only shared state. Components do not call `invoke`.
- Tree pages (`childPages`, source `preview` or `index`) and the filtered folder list (`list`) are separate. A search must not replace the tree cache. The folder list is not rendered; `list` and `refreshList` stay so filtered results never mix into tree pages. Whole-scan search, largest files, extension files, reclaim, duplicates, growth, and the deletion log use their own store fields. Search results stay in `searchPage`. `SEARCH_SECTION` in `src/lib/features.ts` only controls whether the left-pane Search tab and panel render. An expanded folder draws its file rows from that same child page. Files are leaves.
- The area map reads `graphView` only. A click selects a tile. A double click on a folder focuses it. Squarify runs when that payload or the pane size changes. `useFrame` is not involved. The liquid surface stays the default. `GRAPH_CHILD_CAP` stays 60. Focusing a folder pages ancestors from the scan root downward. A folder scan's index does not contain the drive above that root, so the walk does not request `C:\`.
- The selection details panel is a 2D layout widget (`components/layout/ViewerInspector.tsx`) docked under the folder tree by `SplitWorkspace`. It is not an overlay on the graph. `SplitWorkspace` owns the panel height ratio and collapsed flag. The graph surface is the canvas and HUD only. The column eases to about 64% of the width and the details inspector collapses only while a reclaim report has content (a row with bytes, or a known Recycle Bin size above zero). An empty, waiting, or zero result keeps the split the user set. The liquid graph stays in the remaining width. Choosing a reclaim row focuses that folder in the graph. Other tabs keep that split and restore the inspector.
- While `scanStatus` is `scanning`, the canvas reads `progress` inside the animation frame and draws the root, at most 16 direct children, and the capped moons beside the largest folders. It does not write `graphView` on each tick. Each level-1 path keeps the slot angle it got the first time it appeared, including after the scan finishes. Publishing `graphView` for the hub already on screen does not replay the drill-in. A new moon eases out from its parent. The radar sweep, scanning label, and path ticker fade out over about 700ms. A click during the scan selects the ball and does not drill in, because the index is published when the scan finishes. Any ball click during the scan toasts “Scanning in progress. Please wait.” at the top center of the window.
- Lists render through `@tanstack/react-virtual`. A "load more" row fetches the next page. Do not map a filesystem array into DOM nodes.
- Reclaim tiers are single-open disclosures and start collapsed. Each header shows the item count. Scratch files leave the byte total off the header because the Move action already states the selected size. Rebuilds, review, and leave-these show that total beside the count. The open tier's rows are a virtual list in the dashboard scroller, which is the only scroll surface on that screen. The open header sticks while its rows are in view. On the wide layout the Recycle Bin card sticks to the top of that same scroller.
- 3D code lives under `src/components/visualizer/`. `useFrame` may write refs and shader uniforms. It may call `useFileStore.getState()`. It must not call a React `setState` every frame. A one-shot action (the drain finished) is allowed. The on-screen liquid canvas is `OrganicGraph2D`. Delete asks first. After that confirm, a node in the current graph sets a drain, and that canvas calls `finishDrain` once when the drain ends. The area map has no drain, so `beginTrash` commits at once there.
- Sphere geometry and the glass `MeshPhysicalMaterial` are allocated once per graph mount and passed down. Liquid `ShaderMaterial`s are per sphere because their uniforms differ. Meshes that share geometry use `dispose={null}` so one unmount does not free the shared GPU buffer.
- `d3-force-3d` runs when the graph payload changes, not every frame. `useFrame` only lerps meshes toward those targets.
- Category colors: folders cyan `#00F0FF` → `#0066FF`, media `#FF007A` → `#7928CA`, code/archives/binaries `#00FF87` → `#00B4DB`, files over 5 GiB `#FFC837` → `#FF8008`.
- Shared chrome lives in `src/index.css` (page background `#0b0f17`, text `#e2e8f0`). Scrollbars are one global rule there: 8px, transparent track, slate-600 thumb (`#475569`), slate-400 on hover (`#94a3b8`). Firefox gets that through `scrollbar-width` / `scrollbar-color` only; Chromium, including the Tauri webview, uses the `::-webkit-scrollbar` rules in the same file. Every overflow surface uses it. Do not restyle a panel's scrollbar on its own.

## Where new code goes

| Change | Home |
| --- | --- |
| New IPC | `commands/` wrapper, `services/` logic, `tauriBridge.ts`, `types/filesystem.ts`, register in `lib.rs` |
| Insight, reclaim, duplicate, growth IPC | `commands/insights_cmd.rs`, `commands/reclaim_cmd.rs`, `services/insights/`, `services/reclaim/`, `services/duplicates/`, `services/history/` |
| Deletes | `commands/delete_cmd.rs`, `services/deletion.rs`, `src/store/batch.ts`, `src/store/selection.ts` |
| Deletion log / restore | `commands/fs_ops_cmd.rs`, `services/deletion_log.rs`, `services/restore.rs`, Deleted tab |
| New filesystem behavior | `services/`, then a store action |
| New 2D widget | `components/explorer/` or `components/layout/` |
| New 3D object | `components/visualizer/` and, if it shades, `shaders/` |
| New serializable field | Rust struct with `rename_all = "camelCase"` and the matching TypeScript field in the same change |
| Auto-updater | `tauri-plugin-updater` + `tauri-plugin-process` in `lib.rs`, capabilities, `tauri.conf.json` plugins.updater; JS only via `tauriBridge.ts` (`checkForAppUpdate`, `appVersion`); UI in `components/layout/UpdatePrompt.tsx` and `AboutDialog.tsx` |

Keep files under about 250 lines. Split a hook or a `limits` / `paths` module before a file becomes a second feature.

## Change protocol

Any change to module boundaries, IPC shape, paging, the graph cap, deletion safety, or the scan index updates all three of:

1. `docs/SRS.md` if the user-visible requirement changed
2. `docs/ARCHITECTURE.md` for the pattern
3. `AGENT.md` if the agent rule changed

Do not "temporarily" stream the full tree, render uncapped spheres, or call `@tauri-apps/api` from a component.
