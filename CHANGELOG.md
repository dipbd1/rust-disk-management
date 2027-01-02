# Changelog

All notable changes to Liquid Storage Manager are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.1] — 2027-01-02

### Fixed

- Windows listed the publisher as "anarchy"; it is now "Dip Chowdhury", and the setup keeps the install folder from earlier versions

## [0.2.0] — 2026-12-31

### Added

- Select several files or folders with Ctrl and Shift in Explorer, Largest, Search, and Types, then delete them together
- Search tab: finds a name anywhere in the scan
- Growth keeps up to 30 dated scans for each drive or folder, and you choose which one to compare with
- Files that are only in the cloud are marked, and Details shows the file size as well as the space on disk
- A progress card for deletes, with a Stop button

### Changed

- Sizes everywhere are the space a file takes on the drive, not its length; cloud-only, compressed, and sparse files no longer look larger than they are
- Deletes, search, Growth, and emptying the bin run in the background, so the window keeps responding
- `PRIVACY.md` describes the dated Growth snapshots

### Fixed

- The administrator scan left out the contents of OneDrive folders
- Growth showed an old file as new when it moved up into the 200 largest; it now says the file entered that list
- One open file in Temp kept the whole folder in place; the rest of Temp is now moved and the item in use is listed
- Largest, Search, and Types lost their list after a delete

## [0.1.2] — 2026-12-31

### Added

- Choose which file to keep in a duplicate group; copies in temp or cache folders are marked
- After a move to the Recycle Bin, an offer to empty the bin, behind the usual confirm
- Interface tests for the delete and cleanup actions (`npm test`), run in CI
- Privacy policy (`PRIVACY.md`), linked from the README and the WinGet manifest's `PrivacyUrl`

### Changed

- WinGet manifests use schema 1.28.0
- Moving items to the Recycle Bin says "moved", not "freed"; the space returns when the bin is emptied
- The delete guard also refuses `\Users`, a whole user profile, `\ProgramData`, and `\Recovery`; files inside a profile or `\ProgramData` can still be deleted

### Fixed

- Duplicates suggested keeping a Temp copy over the one in Pictures; it now prefers personal folders and avoids temp and cache folders
- Recycling duplicates is refused if the file to keep is missing or has changed since the review
- Reclaim offered `node_modules` inside installed programs, editor extensions, and global npm tools; it now needs a `package.json` beside it and skips those places
- Deleting from the area map did nothing until the liquid view was opened
- A cleanup stopped at the first item that failed; it now continues and lists what stayed and why
- Reclaim listed and counted a match inside another match twice
- The duplicate finder crashed on a duplicate file named `users`

## [0.1.1] — 2026-11-25

### Added

- README screenshots and demo media for the public repo front page (#3)
- WinGet and Scoop packaging manifests under `packaging/`, plus a publish-to-WinGet workflow gated on `WINGET_TOKEN` (#4)
- In-app auto-updater (`tauri-plugin-updater` + process relaunch): startup check, dismissible prompt, About → Check for updates (#5)
- Updater public key in `tauri.conf.json`; release workflow signs `.sig` files and uploads `latest.json` when `TAURI_SIGNING_PRIVATE_KEY` is set (#5, #7)
- Delete preview lists items, count, size, and destination before Recycle Bin or permanent delete (#6)
- JSONL deletion log in app data plus a Deleted tab with Restore / Open Recycle Bin (#6)

### Changed

- Permanent delete requires a stronger confirm (acknowledgment checkbox) (#6)
- Draft release notes mention updater artifacts and that `/releases/latest/` only serves published releases (#5)

### Fixed

- Clippy on MSRV 1.85: avoid `is_multiple_of` (stabilized later) (#6)

## [0.1.0] — 2026-11-24

First public Windows release.

### Added

- Disk map with Rust-owned scan index, virtualized explorer, and liquid / area-map views
- Elevated NTFS MFT scan and `FindFirstFileEx` folder walk fallback
- Reclaim, duplicates, largest files, types, search, and growth panels
- Recycle Bin deletes by default; permanent delete behind a confirm
- Backend never-delete guards on explorer trash and permanent delete (`\Windows\`, Program Files, drive roots)
- Windows CI (fmt, clippy, tests, frontend build)
- Draft GitHub Release workflow for MSI and NSIS installers on `v*` tags
- MIT license

### Notes

- Windows-only; not published to crates.io

[Unreleased]: https://github.com/dipbd1/rust-disk-management/compare/v0.2.1...HEAD
[0.2.1]: https://github.com/dipbd1/rust-disk-management/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/dipbd1/rust-disk-management/compare/v0.1.2...v0.2.0
[0.1.2]: https://github.com/dipbd1/rust-disk-management/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/dipbd1/rust-disk-management/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/dipbd1/rust-disk-management/releases/tag/v0.1.0
