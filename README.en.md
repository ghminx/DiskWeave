<h1 align="center">
  <img src="assets/brand/diskweave-logo.png" alt="DiskWeave" width="300">
</h1>

<p align="center"><strong>See what takes up space. Find the files you want to keep.</strong></p>
<p align="center">Disk usage and file search in one Windows desktop app.</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-native-9A472B?style=flat-square&amp;logo=rust&amp;logoColor=white" alt="Built with Rust"></a>
  <a href="https://github.com/emilk/egui"><img src="https://img.shields.io/badge/UI-egui-51418A?style=flat-square" alt="UI built with egui"></a>
  <a href="https://learn.microsoft.com/en-us/windows/win32/"><img src="https://img.shields.io/badge/Platform-Win32-245780?style=flat-square" alt="Native Win32 integration"></a>
  <a href="https://github.com/BLAKE3-team/BLAKE3"><img src="https://img.shields.io/badge/Duplicate%20hash-BLAKE3-23665D?style=flat-square" alt="BLAKE3 for duplicate detection"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-405366?style=flat-square" alt="MIT license"></a>
</p>

<p align="center">
  <a href="https://github.com/ghminx/DiskWeave/releases/download/v1.0.3/DiskWeave-1.0.3-windows-x64.zip"><img src="https://img.shields.io/badge/Download-Windows%20x64-246FA8?style=for-the-badge" alt="Download for Windows x64"></a>
</p>

<p align="center">
  <a href="#quick-start">Quick Start</a> · <a href="docs/portable-readme.md">User Guide (Korean)</a> · <a href="https://github.com/ghminx/DiskWeave/releases/tag/v1.0.3">Release Notes</a><br>
  <sub>Windows 10/11 x64 · Portable ZIP · v1.0.3</sub><br>
  <a href="README.md">한국어</a> · <strong>English</strong>
</p>

[![DiskWeave poster showing the dark interface and three uses: search, analyze, and organize](docs/ui/diskweave-poster.png)](docs/ui/diskweave-poster.png)

## Quick Start

1. Download the Windows ZIP, extract it, and open `DiskWeave.exe`. The interface is in Korean.
2. Pick a drive or folder and select **스캔 시작** (Start scan). Use the search box above the results to find files by name or path within your chosen scope.
3. To search somewhere you haven't scanned, choose **다른 폴더 지정** (Choose a folder) or **내 PC 전체** (This PC). Right-click a match and choose **용량 분석으로 이동** (Go to disk analysis) to inspect its location.

To search while using another app, select the gear icon and enable the global search shortcut. The default is `Ctrl+Alt+Space`.

## What You Can Do

| If you want to… | Use DiskWeave to… |
| --- | --- |
| **See what's taking up space** | Find large folders in the tree and treemap, then look at the largest files or the breakdown by extension. |
| **Find a file by name** | Search the current folder, scanned locations, a folder you choose, or your PC's local fixed drives. |
| **Clean up downloads or backups** | Open two folders side by side, copy or move files, and group duplicates by content. Hard links to the same file are shown separately. |
| **See what changed after a cleanup** | Compare two saved scans to see additions, removals, and size changes, or export the file list as CSV. |

DiskWeave can refresh the list as files change in an open folder. Storage totals and searches over scanned locations use the last completed scan. Standard scans and folder refresh work with a regular Windows account.

## Preview

[![DiskWeave showing a folder tree, a size-sorted list, an extension breakdown, and a treemap](docs/ui/diskweave-overview.png)](docs/ui/diskweave-overview.png)

*A sample scan in DiskWeave v0.1.15. The treemap shows `Footage` using 105 MiB out of 240 MiB.*

## Release Notes

Deletion starts after one confirmation. Files go to the Recycle Bin by default, with a separate option to delete them permanently. When measurable, progress is based on the number of items processed.

You can delete folders that contain symbolic links or standard directory junctions. Link targets outside the selected folder are preserved.

DiskWeave opens an update prompt when it finds a newer stable release at startup. Choose **Update** to install it and restart the app, or **Cancel** to keep using your current version. You can also check for updates in **Settings → About**. The app opens normally when offline.

DiskWeave backs up the current executable before replacing it and attempts to restore it if the new version fails to start. If an interrupted update leaves the app unable to open, follow the [recovery instructions](docs/portable-readme.md).

The distributed executable is unsigned, so Smart App Control on Windows 11 may block it. [v1.0.3 release notes](https://github.com/ghminx/DiskWeave/releases/tag/v1.0.3)

## Build from Source

Install stable Rust, the MSVC build tools, and the Windows SDK on Windows x64. Run these commands from the repository root to launch the GUI, search folder names in the CLI, or package the portable ZIP.

~~~powershell
cargo run --locked --release
cargo run --locked --release -- 'D:\Workspace' --find 'Video'
pwsh -NoProfile -File tools/Build-Portable.ps1
~~~

[Architecture and tests (Korean)](docs/architecture.md)

## License

DiskWeave is licensed under the [MIT License](LICENSE). See [NOTICE](NOTICE) for project attribution. The portable ZIP includes license notices for bundled dependencies and the Pretendard font.
