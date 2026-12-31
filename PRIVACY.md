# Privacy policy: Liquid Storage Manager

**Effective:** 31 December 2026. **Applies to:** the Liquid Storage Manager desktop app for Windows, version 0.1.0 and later, from GitHub Releases, WinGet, or Scoop.

**Publisher:** Dip Chowdhury ([github.com/dipbd1](https://github.com/dipbd1))

## Summary

- Scanning, searching, and cleanup happen on your PC. The app does not send file names, paths, sizes, file contents, scan results, or deletion history to the publisher or anyone else.
- The app has no account, advertising, analytics, telemetry, or crash reporting.
- It saves some file and folder paths on your PC so it can show growth between scans and your recent deletions. Paths can reveal personal information, such as your Windows user name or the names of your documents. You can delete these records at any time.
- From version 0.1.1, the app contacts GitHub to check for updates.

## What the app reads

- **Drives and folders you scan.** The app reads file and folder names, paths, sizes, and related file-system details such as modified dates. The app may start scanning your first fixed drive when it opens. If you choose to run it as administrator, it can read the NTFS Master File Table, which lists every file on the drive, including files of other Windows users.
- **File contents, only for Duplicates.** When you start a duplicate review, the app reads files of at least 1 MiB that share a size and computes a SHA-256 hash of each. It skips files that are only in the cloud, so it does not download them. The contents and hashes are not saved to disk.
- **The Recycle Bin.** The app reads its size, and reads its records when you restore an item.
- **The folder you are viewing.** The app watches it for changes so it can tell you the view is out of date.

The scan index, search text, duplicate results, and cleanup lists are kept in memory and are gone when the app closes.

## What the app saves on your PC

Everything below is stored in the profile of the Windows account that runs the app. If you start it as administrator with a different account, that account's profile is used.

| Record | Location | Contents | How long it is kept |
| --- | --- | --- | --- |
| Growth snapshots | `%APPDATA%\com.anarchy.disk-space-management\growth-snapshots.json` | For each drive or folder scanned to completion: its path and total size, and from 0.2.0 the date and time of the scan; the path, name, type, and size of each item directly inside it; and the path, name, and size of its 200 largest files | From 0.2.0, up to 30 dated snapshots per scanned drive or folder: the 5 newest, then at most one per day. When there are more, the oldest are removed. Before 0.2.0, one undated snapshot, which each new scan of the same location replaced. They stay until you delete them. |
| Deletion log (from 0.1.1) | `%APPDATA%\com.anarchy.disk-space-management\deletion-log.jsonl` | For each item removed with the app, including cleanup and duplicate removal: time, path, size, and whether it went to the Recycle Bin or was permanently deleted | Until you delete it. The Deleted tab shows the newest 200 entries; the file keeps older ones too. |
| App window data | `%LOCALAPPDATA%\com.anarchy.disk-space-management\webview-user` and `webview-admin` | Files that Microsoft Edge WebView2 creates to show the window, such as its cache, and your choice to skip the administrator prompt | Until you delete it |

Items you send to the Recycle Bin stay there under Windows' own rules. If you use **Copy path**, the path goes to the Windows clipboard.

## Network use

- **Updates (from 0.1.1).** Each time the app starts, and when you choose **About → Check for updates**, it requests a small version file from GitHub Releases. If you choose to install an update, it downloads the installer from GitHub. As with any web request, GitHub receives your IP address and basic request details, such as the updater's name and version. The request contains no scan data. GitHub handles it under the [GitHub Privacy Statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).
- **Microsoft Edge WebView2.** The app's window uses this Windows component. If it is missing, the app's installer may download it from Microsoft. Microsoft maintains WebView2, and it may send Microsoft its own diagnostic data under your Windows settings and the [Microsoft Privacy Statement](https://privacy.microsoft.com/privacystatement).
- **Network folders.** If you scan a network location, Windows reads it over your network.

The app makes no other network connections of its own. The publisher runs no server that receives data from the app.

## Your controls

- **Choose what is scanned.** Scan a single folder instead of a drive, or cancel a scan. A cancelled scan does not save a growth snapshot.
- **Stay without administrator rights.** The app works without them.
- **Delete saved records.** Close the app, press Win+R, open `%APPDATA%\com.anarchy.disk-space-management`, and delete `growth-snapshots.json`, `deletion-log.jsonl`, or the whole folder. To clear the window data, also delete `%LOCALAPPDATA%\com.anarchy.disk-space-management`. The app has no button for this yet. Deleting these records does not affect your own files. Growth starts again from the next scan, without the earlier dates, and the Deleted tab becomes empty.
- **Uninstalling.** The setup (`.exe`) uninstaller has a **Delete the application data** option. Silent uninstalls, and uninstalls of the MSI or Scoop version, can leave the folders above behind, so delete them yourself.
- **Avoid update checks.** There is no setting to turn off the check at startup. You can block the app's internet access in your firewall; everything except updates still works.

## Safeguards

- Saved records stay in your Windows user profile and rely on Windows account permissions. The app does not encrypt them. Administrators of the PC, and other programs running under your account, can read them.
- Update checks and downloads use HTTPS, and the app checks an update's signature before installing it.
- Deletes go to the Recycle Bin unless you choose permanent delete, and the app refuses to delete drive roots and protected Windows folders.

## Sharing

The publisher does not receive your data from the app, so there is none to sell, share, or hand over. If you open a GitHub issue, whatever you put in it is public. Remove personal paths from screenshots and logs first.

## Changes and contact

Changes to this policy are published at this address, and the [file history](https://github.com/dipbd1/rust-disk-management/commits/main/PRIVACY.md) shows each one. For questions, [open an issue](https://github.com/dipbd1/rust-disk-management/issues).
