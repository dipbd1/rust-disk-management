# Software Requirements Specification (SRS)
## Project: 3D Liquid Storage Manager for Windows

### 1. Purpose
A high-performance desktop storage analyzer and file management utility for Windows. It combines a fast, virtualized 2D file tree with an interactive 3D force-directed graph where folders and files are represented as glass spheres filled with animated colored liquid proportional to their storage footprint.

### 2. Functional Requirements (FR)

#### FR-1: Disk Discovery & Mounting
- **FR-1.1:** On launch, the Rust backend shall query all mounted Windows volumes (Fixed NTFS, exFAT, FAT32, and removable drives) and return total capacity, available space, and mount root (`C:\`, `D:\`, etc.).

#### FR-2: Multi-Threaded Directory Scanning
- **FR-2.1:** An elevated scan of an NTFS drive root shall read the Master File Table. Every other scan (a folder, a non-NTFS volume, or a process that is not elevated) shall walk the tree with parallel directory queries. File length, space on disk, and link tags come from that listing. The walk does not stat each file again, except a file whose data Windows keeps in another stream.
- **FR-2.1.1:** Every total, order, and share uses space on disk. File length is kept beside it and shown in Details. A file whose contents are only in the cloud is marked and counts as no space. No scan downloads it.
- **FR-2.1.2:** A cloud folder (OneDrive and other sync clients) is an ordinary folder in both scans, although NTFS stores it as a reparse point. Junctions, symlinks, and mount points are recorded and not followed.
- **FR-2.2:** Scanning must be non-blocking. Progress updates and partial tree chunks shall stream to the frontend via Tauri v2 IPC `Channel` at a throttled interval (every 100ms). While a scan is running, the graph draws the drive, up to 16 of its largest direct children, and up to five moons on each of the 12 largest of those folders. Level-1 balls keep a stable slot through the end of the scan. New moons ease out from their parent. The radar sweep, scanning label, and path ticker fade out over about 700ms when the scan ends. A click on any ball during the scan selects it and does not open a folder. The app toasts “Scanning in progress. Please wait.” at the top center of the window.
- **FR-2.3:** Users must be able to cancel an active scan immediately via an atomic cancellation token (`Arc<AtomicBool>`).
- **FR-2.4:** The scanner shall gracefully skip Windows system-locked directories (`System Volume Information`, `$Recycle.Bin`, restricted AppData junctions) without crashing, logging them as `access_deniedCount`.
- **FR-2.5:** On launch, if the process is not elevated and a fixed NTFS drive is present, the app shall explain that an administrator scan is faster and that a folder walk still works. The user can restart as administrator or continue. "Don't ask again" remembers the continue choice. A Faster scan action stays available afterward. A debug restart exits and starts an elevated `tauri dev` session. A release build exits and starts one elevated process.

#### FR-3: Left Pane — Virtualized Explorer & Context Menu
- **FR-3.1:** The left pane shall render a virtualized tree of folders and files capable of holding 100,000+ entries (`@tanstack/react-virtual`). Folders collapse. Files are leaves.
- **FR-3.2:** Nodes in the tree shall be sorted in descending order by cumulative byte size by default.
- **FR-3.3:** Right-clicking any node shall open a custom Context Menu providing:
  - Show in the liquid view
  - Reveal in Windows File Explorer
  - Move to Recycle Bin
  - Permanently Delete (with confirmation prompt)
  - Copy Full Path
- **FR-3.4:** The left column shall contain the virtualized folder tree and a docked selection-details panel. The panel collapses to its header and resizes vertically against the tree.
- **FR-3.5:** A single click selects the row. When that node is already in the liquid view, the ball centers and the others stay. A double click, or Enter on the row, opens the folder or file. A click during a scan selects the row and does not open it.

#### FR-4: Right Pane — 3D Liquid Sphere Graph
- **FR-4.1:** The right pane shall render the currently focused folder as a central 3D sphere and its immediate children as connected satellite spheres using a 3D force-directed layout (`d3-force-3d`).
- **FR-4.2:** Sphere radius shall scale logarithmically (`Math.cbrt` or clamped log scale) between a minimum (`0.4` units) and maximum (`3.5` units) so massive folders do not swallow the camera and tiny files remain clickable.
- **FR-4.3:** Each sphere shall display an internal GLSL liquid shader:
  - Fill height (`0.05` to `0.95`) represents the node's percentage share of the focused parent folder.
  - Liquid color maps to the dominant file category or folder state.
- **FR-4.4:** A single click on a sphere selects it and centers that ball. The other balls stay. A double click opens a folder or file, and a folder becomes the new central sphere with its children. The left-pane tree selection updates with either gesture.
- **FR-4.5:** To guarantee frame rate stability, the 3D graph shall render a maximum of 60 active child spheres at once; remaining smaller items in the focused directory shall be grouped into an aggregated "Other Files" sphere that can be expanded on demand.

#### FR-5: Safe File Operations & State Sync
- **FR-5.1:** Deleting a file/folder via "Move to Recycle Bin" shall invoke the native Windows Recycle Bin API (`trash` crate).
- **FR-5.2:** Upon successful deletion, the backend shall return the byte count that left the folder (`freedBytes`), and the frontend shall subtract that size up the ancestor tree in O(depth) time without requiring a full disk re-scan.
- **FR-5.3:** Before any user-initiated delete, the UI shall show a preview confirm listing the items (scrollable), total count, total size, and destination (Recycle Bin vs permanent).
- **FR-5.3.1:** Ctrl+click adds or removes a row and Shift+click takes a range in Explorer, Largest, Search, and Types. Delete, Shift+Delete, and the context menu act on every picked row. An item inside another picked folder is counted with that folder.
- **FR-5.3.2:** Deletes run in the background, one batch at a time, with a progress card. Stop ends the batch after the current item. A failed item does not stop the rest.
- **FR-5.4:** Successful deletes append a JSONL entry (timestamp, path, size, method) under the app data directory. The Deleted tab shows recent entries and offers Restore when a Recycle Bin match is found, otherwise Open Recycle Bin.

#### FR-6: Find the space
- **FR-6.1:** Largest files are a page from `ScanIndex` (default 400, clamp 1000). The default order is size descending. Name order is alphabetical, with larger files first when names tie. Folder order groups by parent path, then largest file in that folder. Each order can run in the other direction, and the order is applied to the full scan before paging. Choosing a row selects that file and focuses its parent in the graph. Opening the Largest tab does not load this list. A Scan button at the top of the section starts or restarts the active drive, or the first fixed drive when none is active. After that scan is ready, or once entries are listed, the bar shows Re-scan, Size, Name, and Folder. Re-scan starts the drive again.
- **FR-6.2:** Search matches file and folder names anywhere in the scan, paged the same way. Results stay in their own store slice, separate from tree pages and the hidden folder list. The query runs off the window's thread. `SEARCH_SECTION` turns the left-pane Search section on.
- **FR-6.3:** Types are the top 12 extensions by bytes plus one Other row (count and bytes). Choosing a row opens a paged file list for that extension, including Other.
- **FR-6.4:** A top-bar Folder action opens the native folder dialog. A drive root still uses the Master File Table when the process is elevated. Every other path uses the folder walk.

#### FR-7: Reclaim, with a sentence
- **FR-7.1:** Opening Reclaim does not scan. After a finished drive scan, a Scan button walks the index for catalog matches on a background thread, so the window stays responsive. Progress every 100ms reports how many index entries have been checked, the path being matched, and bytes found for each catalog group. The Recycle Bin is queried after that walk. Cancel stops the walk and keeps the previous report. Re-scan runs the pass again once rows are listed. Each row has a tier, the byte total, one sentence, and Reveal.
- **FR-7.2:** Safe covers user Temp, Windows Temp, the Windows Update download cache, the Delivery Optimization cache, thumbnail cache files, and browser caches. They can be recycled together after one confirm that shows count and bytes. For user Temp and Windows Temp the folder itself stays and its items move one by one, so an item in use stays alone.
- **FR-7.3:** Rebuilds covers `node_modules` beside a `package.json`, the npm cache, the pip cache, the Cargo registry, and Steam shader caches outside protected folders. The confirm is the same shape. The sentence says the tool will recreate them. `node_modules` is not offered inside `AppData`, `ProgramData`, an editor extension folder, a packaged app, or a Scoop app, because nothing would reinstall it there.
- **FR-7.4:** Review covers `Windows.old`, Downloads files of at least 100 MiB that are older than 30 days, and Docker or WSL virtual disks. One item at a time. There is no group clean.
- **FR-7.5:** System explains `hiberfil.sys` and `pagefile.sys` and offers no delete. Recycle Bin size comes from `SHQueryRecycleBinW`. Emptying it is a separate confirm and uses `SHEmptyRecycleBinW`, not `permanent_delete`.
- **FR-7.6:** Reclaim calls the Recycle Bin only. There is no "clean everything" and no permanent delete on this screen.
- **FR-7.7:** A match inside a folder that already has a row is not listed again, so its bytes count once.
- **FR-7.8:** A cleanup continues past an item that fails. If anything stayed, a dialog says how much moved and lists each remaining path with the reason.

#### FR-8: Duplicates people can trust
- **FR-8.1:** Duplicate review does not run during a scan. The user starts it. Cancel uses `Arc<AtomicBool>`. Progress streams on a channel.
- **FR-8.2:** Candidates are files of at least 1 MiB that share a size. Confirmation is a content hash. Hard links (same file id), offline files, cloud-recall files, and reparse points are skipped.
- **FR-8.3:** A group shows wasted bytes and a suggested keeper: a copy in the user libraries (Documents, Music, Pictures, Videos, Desktop) first, then an ordinary folder, and a temp or cache folder only when there is nothing else. The shortest path breaks a tie. The user can choose a different keeper, and copies in temp or cache folders are marked. Recycling the other copies happens after a confirm. The backend refuses unless one unchanged file of the group stays.
- **FR-8.4:** At most 100 groups are returned, largest wasted bytes first.

#### FR-9: What grew
- **FR-9.1:** A finished scan that was not cancelled saves a dated, compact snapshot for that root: total bytes, each direct child's size, and the 200 largest file paths and sizes. Up to 30 stay for each root: the 5 newest, then one a day. The file lives in the app data directory.
- **FR-9.2:** The next finished scan of the same root shows folders that grew and large files that are new or bigger than in the scan before it, or in the earlier scan the user picks. A file that the earlier list of 200 could have left out is labelled as entering that list, not as new. A snapshot from before 0.2.0 holds file lengths, so both sides of that comparison use lengths. The webview receives that delta list only. Choosing a folder row focuses that folder in the graph. Choosing a file row focuses its parent and selects the file.

#### FR-10: Area map, same cap
- **FR-10.1:** A visualizer toggle draws a squarified map of the current graph view: the focused folder, at most 60 children, and the existing aggregate. The liquid graph stays the default.
- **FR-10.2:** A click selects a tile, including the aggregate. A double click on a folder focuses it, the same as a liquid ball. Layout runs when the graph payload or the pane size changes, not inside `useFrame`. `GRAPH_CHILD_CAP` stays 60.

#### FR-11: Delete means the Recycle Bin
- **FR-11.1:** Delete asks with a preview (items, count, size, Recycle Bin destination), then moves the selection to the Recycle Bin. The toast says how much moved, that the bin must be emptied to free the space, and offers to empty it behind the usual confirm. In the liquid view a node in the current graph drains after the confirm. In the area map the delete runs at once. Shift+Delete keeps a stronger permanent-delete confirm (explicit acknowledgment). Drive roots, `\Windows\`, `\Program Files\`, and `\Program Files (x86)\` cannot be deleted through explorer trash or permanent delete. Neither can `\Users`, a whole user profile, `\ProgramData`, or `\Recovery`; files inside a profile or `\ProgramData` can (backend refuses even if the UI confirm is bypassed).

#### FR-12: In-app updates
- **FR-12.1:** On desktop startup the app shall check for updates in the background against the configured GitHub Releases `latest.json` endpoint. A check failure (offline, unsigned build, draft-only release) stays silent.
- **FR-12.2:** When a newer version is available, the UI shall show a dismissible prompt: update available with the version, plus Install and restart.
- **FR-12.3:** About shall expose a manual Check for updates action with the same install path.

### 3. Non-Functional Requirements (NFR)
- **NFR-1 (Frame Rate):** The 3D viewport and 2D UI must maintain 60 FPS during idle, camera orbit, and tree scrolling on modern integrated or discrete GPUs.
- **NFR-2 (Memory Footprint):** Frontend WebView memory usage must remain under 400 MB even when indexing 500,000 files; full deeply nested file lists should reside in Rust memory and only query active/expanded branches into JS when needed, or use flat indexed typed arrays.
- **NFR-3 (Safety):** Zero usage of `.unwrap()` or `.expect()` in Tauri command handlers. All OS/filesystem errors must serialize cleanly to the UI as user-friendly toast notifications.

### 4. Locked product decisions
These decisions are part of the contract. The implementation detail lives in [ARCHITECTURE.md](ARCHITECTURE.md). If a requirement changes, update this file and `ARCHITECTURE.md` and `AGENT.md` in the same change.

- React 19 stays (the scaffold is 19; do not downgrade to React 18).
- ReFS volumes are listed alongside NTFS, exFAT, and FAT32. Removable drives are listed regardless of filesystem.
- Drive roots (`C:\`) cannot be deleted. `permanent_delete_paths` is the only command allowed to erase bytes, and only after the UI confirmation modal. The backend also refuses never-delete prefixes on `trash_paths` and `permanent_delete_paths` without relying on the UI.
- Reclaim and duplicate review never delete permanently. They recycle through the Recycle Bin. Emptying the Recycle Bin uses the Windows recycle API.
- The never-delete list refuses `\Windows\` except the named safe caches for reclaim only (Windows Temp, Windows Update download cache, Delivery Optimization cache), `\Program Files\`, `\Program Files (x86)\`, `\Recovery\`, the `\Users`, user profile, and `\ProgramData` folders themselves, and drive roots. Duplicate review and explorer delete have no Windows-cache exception.
- Insight, search, reclaim, duplicate, and growth results are never merged into tree pages or the hidden folder list.
- The area map uses the existing graph payload. It does not raise `GRAPH_CHILD_CAP`.
- The growth file is a compact snapshot, not a second copy of the tree, and it is not sent wholesale to the webview.
- Growth rows show kind, parent, increase, and current size. The list sorts in the webview by growth, size, or kind.
- Hidden files are scanned. `System Volume Information` and `$Recycle.Bin` are not. Directory junctions are recorded but not followed.
- The filtered file list and the unfiltered tree use separate page caches.
- Bloom post-processing is intentionally omitted so integrated GPUs can hold 60 FPS. Liquid glow comes from the shader.
- Scrollable panels use the thin dark scrollbar from `src/index.css` (slate thumb, transparent track). The platform light scrollbar is not used, and scrollbars are not hidden.
