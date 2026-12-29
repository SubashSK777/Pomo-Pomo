# Changelog

All notable changes to **Pomo Pomo** are documented in this file.

---

## [v3.0.4] — 2026-12-29

### Windows Auto-Start & Open Today's Tasks on Laptop Startup / Wake
- **Auto-Start on Windows Login**: Added `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` support (`--startup`) in `src/dialogs.rs` and `build/setup.nsi`, plus a **Start on Windows login** toggle inside **Backup & Cloud** → **Windows Startup & Laptop Wake**.
- **Auto-Open Timer + Today's Tasks**: Launching with `--startup` (or waking the laptop from Sleep / Modern Standby via `WM_POWERBROADCAST`) displays the always-on-top timer capsule and automatically opens Focus Studio directly to the **Tasks** tab.
- **Startup Network Retry & Due Date Clarity**: Automatically retries initial Google Tasks loading up to 3 times on startup/wake so Wi-Fi reconnection succeeds cleanly, and highlights **`Due Today`** / **`Due Tomorrow`** / **`Overdue`** labels on tasks.

---

## [v3.0.3] — 2026-12-29

### Google Drive Backup Protection & Auto-Merge on Connect
- **Prevent Empty-DB Cloud Overwrite**: `sync_up_bytes`, `spawn_drive_upload`, and `blocking_quit_upload` now check `has_local_data()` and refuse to overwrite an existing `study.db` on Google Drive with an empty (`0`-session) local database.
- **Auto-Merge Existing Drive Backup Upon Connecting**: `BgEvent::DriveConnected` now automatically runs `spawn_startup_cloud_merge` when `auto_sync` is enabled, pulling and merging remote study history immediately so fresh installs never accidentally replace cloud progress.
- **Daily-Only Cloud Merge Refresh**: Updated `StartupCloudDownloadReady` to refresh UI and display a status notification whenever `days_affected > 0` as well as session additions/updates.

---

## [v3.0.2] — 2026-12-29

### Fixed Google Drive Restore, Import Backup, Export & Color Picker Crashes
- **Eliminated `RefCell` Re-Entrancy Panic Across Modal Win32 Dialogs**: Deferred `ask_merge_or_replace`, `open_backup_dialog`, `save_backup_dialog`, `pick_color_dialog`, and `reveal_file_in_explorer` outside thread-local `RT` (`RefCell`) borrows in `src/main.rs` and `src/studio.rs`. Previously, Win32 timer/mouse messages firing while the modal prompt was open re-entered `wnd_proc` and triggered an immediate `BorrowMutError` abort when clicking **Restore** (from Google Drive) or **Import Backup**.
- **Topmost Modal Prompts**: Added `MB_SETFOREGROUND | MB_TOPMOST` to `ask_merge_or_replace` so the Merge/Replace confirmation dialog stays visible above the always-on-top capsule and Focus Studio.
- **SQLite Restore Verification**: Added unit test coverage for `.db` full-snapshot replacement in `src/db.rs`.

---

## [v3.0.1] — 2026-12-29

### Fixed Google Drive & Google Tasks OAuth Connection
- **Wired Windows Native TLS (`schannel`) into HTTP Client**: Fixed `ureq` + `native-tls` initialization by attaching `native_tls::TlsConnector` explicitly to `ureq::AgentBuilder` (`Unknown Scheme: cannot make HTTPS request because no TLS backend is configured`).
- **Fixed Winsock Loopback OAuth Callback Listener**: Switched accepted loopback sockets back to blocking mode (`stream.set_nonblocking(false)`) before reading, read full multi-packet HTTP headers, ignored speculative empty sockets and `/favicon.ico` requests, and initialized COM cleanly around `ShellExecuteW`.
- **Better Connection Diagnostics & Smooth Upgrades**: Kept OAuth/sync errors visible on both **Google Tasks** and **Backup & Cloud** panels (and extended error toast visibility to 10 seconds), and updated `setup.nsi` to gracefully close a running capsule before upgrading.

---

## [v3.0.0] — 2026-12-29

### Complete Native Rust Rewrite
Rebuilt **Pomo Pomo** from the ground up in **Rust** (`Win32 + Direct2D / DirectComposition`) for dramatically lower memory usage, instant startup, smoother rendering, and near-zero battery drain on Windows — while preserving 100% of the visual design and database compatibility of v2.x.

- **Ultra-Lightweight Footprint**:
  - **Portable executable**: `3.61 MB` single standalone `.exe` with zero runtime DLL dependencies outside Windows system libraries (down from `66.51 MB` Electron portable).
  - **NSIS Setup installer**: `1.69 MB` (`Pomo-Pomo-v3.0.0-Setup.exe`, down from `66.82 MB`).
  - **Idle & Active Memory**: ~`55–69 MB` working set with `0%` idle CPU overhead (vs. ~`784 MB` across 4 Chromium/Node processes in v2.1.0).
- **Exact UI & Feature Parity**:
  - Always-on-top `368×48` matte obsidian floating capsule with hover-only Menu (`☰`) and Close (`×`) circles, smooth cursor-delta Win32 dragging, hover-expanded active focus task drawer, and animated bottom progress bar.
  - Full 5-tab **Focus Studio** (`848×640` via native secondary viewport): Overview (`7D` / `14D` / `30D` Pomodoro vs. Flow stacked bar charts & daily goal gauge), Google Tasks, Streak Heatmap (14–104 adaptive weeks) & Google Drive Auto-Sync, Appearance & Chime Sound settings (`Crimson`, `Cyan`, `Violet`, `Emerald`, `Amber` + custom hex pickers), and SQLite/JSON Backup & Restore (`Merge` / `Replace`).
- **Native Synthesized Audio & SQLite**:
  - Replaced Chromium Web Audio with native PCM waveform synthesis (`Crystal Chime`, `Soft Bell`, `Zen Tone`) played via Windows `winmm.dll`.
  - Bundled SQLite (`rusqlite`) with drop-in `study.db` compatibility for existing v1.x/v2.x databases, custom `resources/db-location.txt` path support, and `--db-dir` CLI override.
- **Google OAuth 2.0 + PKCE & DPAPI**:
  - Native loopback OAuth server (`ureq` TLS via Windows Schannel), Windows DPAPI encrypted credential storage (`gdrive-auth.dat`), live Google Tasks list/task CRUD, and automatic background Google Drive sync.
- **Zero-Footprint Portable Build Toolchain**:
  - Added self-contained PowerShell scripts (`scripts/install-dev-env.ps1`, `scripts/use-dev-env.ps1`, `scripts/build.ps1`, `scripts/run-test.ps1`, `scripts/uninstall-dev-env.ps1`) to provision Rust, MinGW-w64, and NSIS without polluting `PATH`, build/package release artifacts, and cleanly restore the machine afterward.
  - Protected OAuth client secrets via `.gitignore` (`assets/gdrive-oauth.json` excluded; public template provided at `assets/gdrive-oauth.example.json`).

---

## [v2.1.0] — 2026-12-23

### Flow Mode Color Customization, Faster Cold Launch & Setup Polish
- **Flow Mode Color Customization:** Added full color customization for Flow (`∞`) mode via `flow_neon_color` (`db.js`), a new **Flow Neon Color** row with 7 preset swatches and a custom hex picker in **Appearance** (`template/stats.html`, `template/js/stats.js`, `template/css/stats.css`), and a 3-capsule live preview strip showing **FOCUS**, **RELAX**, and **FLOW** side by side.
- **Adaptive Flow Contrast Ink:** Added luminance-aware contrast ink calculation (`getContrastInk` in `template/js/main.js`, `isLightColorHex` in `template/js/stats.js`, `--flow-ink` in `template/css/style.css`) so bright or dark custom Flow colors keep icons crisp across Play/Pause, badges, borders, neon edge tracks, and detached hover circles.
- **Single-Click Launch & Fast Startup:** Enabled `asar: true` packaging (`package.json`), deferred heavy startup work until window creation, and updated single-instance focus handling (`main.js`) so launching from the Start Menu or tray responds smoothly in a single click.
- **Non-Blocking NSIS Finish:** Reworked Setup finish launch hooks in `build/installer.nsh` so the installer completes cleanly without hanging.

---

## [v2.0.0] — 2026-12-21

### Matte Liquid Capsule, Google Tasks & Timer Chimes
- **Matte Liquid Capsule Redesign:** Streamlined the floating bar (`368×48`) into a pure matte dark obsidian capsule (`template/index.html`, `template/css/style.css`, `template/js/main.js`) with subtle accent-tinted borders (Ruby `FOCUS`, Mint `RELAX`, Yellow `FLOW`), instant CSS-driven Play/Pause toggling, and the Pomo Pomo outline Hippo icon paired with Infinity (`∞`).
- **Hover Reveal Controls & Jitter-Free Dragging:** Hidden **Menu (`☰`)** and **Close (`×`)** circles slide smoothly out on hover in matching accent colors and tuck cleanly away on leave; replaced renderer-relative window dragging with main-process cursor tracking via `setBounds` (`main.js`, `preload.js`) so dragging stays rock-steady on High-DPI displays.
- **Google Tasks Integration:** Added a dedicated **Tasks** tab inside Focus Studio powered by the Google Tasks REST API (`gdrive.js`, `db.js`, `main.js`, `preload.js`) sharing unified OAuth + DPAPI token encryption, featuring task list switching, quick task creation, active focus selection (shown on the capsule's hover tooltip), theme-matched dark checkboxes, and live completion sync.
- **Timer-End Sound Effects & Studio Polish:** Added Web Audio synthesized end chimes (`Crystal Chime`, `Soft Bell`, `Zen Tone`) with mute toggle, volume slider, and live preview in **Appearance** (`template/js/sound.js`), updated the Appearance preview capsules to match the live timer, widened Focus Studio (`848×640`) for single-row 5-tab navigation, and enabled double-click maximize/restore on the top bar.

---

## [v1.1.2] — 2026-12-17

### Complete Visual Redesign & Top-Center Capsule
- **Floating Capsule Timer:** Rebuilt the always-on-top floating bar (`368×44`) as a rounded frosted obsidian capsule (`template/index.html`, `template/css/style.css`, `template/js/main.js`) with a circular Hippo progress ring wrapping Pomodoro focus/break progress, circular pill controls, flame streak badge, and recessed bottom neon progress edge.
- **Break-Only Skip Control:** Hid the Skip Rest button during Pomodoro Focus and Unlimited Flow (`∞`) modes so it appears exclusively during breaks (`mode === 'pomodoro' && pomoPhase === 'break'`).
- **Top-Center Placement & Clamping:** Updated `getDefaultWidgetBounds` and `getInitialWidgetBounds` in `main.js` so the timer launches horizontally centered at the top edge below the laptop webcam bezel and stays clamped inside active display bounds.
- **Rounded Focus Studio Dashboard:** Configured `transparent: true` (`#00000000`) on `statsWindow` (`main.js`) for crisp `18px` rounded window corners over an architectural midnight-slate gradient (`template/css/stats.css`), complete with a sculpted circular Minimize / Maximize / Close pill control bar and Ruby-ringed Hippo crest (`template/stats.html`).
- **Clean Chart Y-Axis Ticks & Quick Sync Strip:** Replaced fractional chart axis labels (`38m`, `1.3h`) with clean `15m` / `30m` / `1h` step intervals (`template/js/stats.js`), added a compact **Google Drive Sync** quick strip (`Sync` + connected email pill, with **Disconnect** kept exclusively in **Backup & Cloud**), and refreshed the pill navigation and rounded session rows.
- **Landing Page & Release Assets:** Added the `website/` landing page with an interactive capsule simulator and regenerated all `assets/` preview screenshots to match v1.1.2.

---

## [v1.1.1] — 2026-12-17

### Google Drive Cloud Sync
- Added Google Drive OAuth 2.0 + PKCE cloud sync ([`gdrive.js`](gdrive.js)) using the `drive.file` scope to store and update `study.db` inside **`My Drive / Pomo Pomo`**.
- Encrypted OAuth credentials, tokens, and sync metadata locally using Electron `safeStorage` (Windows DPAPI), with silent refresh-token renewal.
- Enabled `prompt=select_account consent` during sign-in so users can disconnect and switch to a different Google Drive account at any time while keeping their local `study.db` intact on disk.
- Wired automatic background sync after completed Pomodoro sessions, paused/ended sessions (`completedPomodoro || sessionEnded`), and app shutdown (`before-quit` flush with timeout guard), plus idempotent startup merge (`importFromFile(..., 'merge')`) when connected.
- Added the **Google Drive Cloud Sync** card in **Backup & Save** (`Connect to Google Drive`, connected email indicator, **Sync**, **Restore** with Merge/Replace prompt, **Disconnect**, and **Auto-sync sessions** toggle).
- Updated Windows packaging (`package.json`) to bundle `gdrive.js` and optional `gdrive-oauth.json` (`build` & `v1.1.1` Setup/Portable `.exe` release).

---

## [v1.0.1] — 2026-12-17

### Dashboard Charts & Adaptive Heatmap
- Replaced cyan/purple bar styling with theme-synced **Pomodoro** accent gradients paired with subtle frosted silver/slate **Unlimited** bars across all 5 Appearance themes (`Cyan`, `Crimson`, `Violet`, `Emerald`, `Amber`, plus custom colors), along with subtle diagonal texture and dual per-segment hover borders.
- Synced legend swatches and recent session mode pills dynamically via CSS variables (`syncChartPaletteVars`).
- Fixed the **Study Streak Heatmap** `Less … More` legend squares (`13px × 13px`) and added padded recessed framing (`10px 12px`) so cells and today's indicator no longer collide with bounding box edges.
- Locked heatmap cells to `19px × 19px` squares and added dynamic week scaling across `db.js`, `main.js`, `preload.js`, and `stats.js` so maximizing or resizing the window adds/adjusts weeks and updates the `Study Streak Heatmap (N Weeks)` heading automatically.
- Updated `README.md` previews with 2× screenshots in the Crimson theme (`preview-timer.png`, `preview-overview.png`, `preview-streak.png`).

### Elevated Windows Installer & Uninstaller
- Switched NSIS packaging from one-click user mode to an elevated UAC (`perMachine: true`) Setup wizard (`build/installer.nsh`) with Welcome, customizable Install Location, and a custom **Choose Database Location** page.
- Persisted the installer-selected database directory to `resources/db-location.txt` and `HKLM\Software\Pomo Pomo` (`DatabaseDir`), and updated `main.js` (`resolveDatabasePath`) to load `study.db` automatically from the configured location.
- Added high-contrast Setup/Uninstall branding: multi-size dark hippo badge title-bar icon (`build/installerIcon.ico`), top-right header badge (`build/installerHeader.bmp`), and dark Welcome/Finish sidebar (`build/installerSidebar.bmp`).
- Added an optional **Study Database Options** page (`un.DatabaseCleanupPageCreate`) to the NSIS uninstaller with an unchecked-by-default *"Also delete my local study database (study.db)"* checkbox.

---

## [v1.0.0] — 2026-12-16

### Initial Release
- Released **Pomo Pomo**, a compact `300×36` draggable, always-on-top desktop focus timer built on Electron (`v25`).
- Added **Pomodoro** (`25m` focus / `5m` short break / `15m` long break) and **Unlimited (`∞`)** count-up modes with Play/Pause, Reset, Skip Phase, system tray menu, and bottom-border Pomodoro progress indicator.
- Added local SQLite tracking (`study.db` via `sql.js`) for `daily_study`, `study_sessions`, and `settings`, flushing every 5 seconds and on pause, reset, mode switch, and exit.
- Built the 4-page dashboard window (**Overview**, **Streak & History**, **Appearance**, **Backup & Save**) with `7D`/`14D`/`30D` daily study bar chart, `26`-week streak heatmap, customizable neon/theme colors, daily study goal stepper, and `.json`/`.db` Export & Import (`Merge` or `Replace`).
- Configured initial Windows packaging via `electron-builder` for `Setup.exe` and `Portable.exe` distributions.
