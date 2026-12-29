<p align="center">
  <img src="assets/pomo-pomo-banner.png" width="840" alt="Pomo Pomo — Minimal Pomodoro Timer & Focus Studio" />
</p>

<h1 align="center">Pomo Pomo: Minimal Pomodoro Timer &amp; Focus Studio</h1>

<h3 align="center">An unobtrusive, always-on-top Windows Pomodoro timer crafted for minimal distraction, Google Tasks flow, and effortless continuity.</h3>

<p align="center">
  <a href="https://pomo-pomo-app.vercel.app">
    <img src="https://img.shields.io/badge/Website-pomo--pomo--app.vercel.app-F43F5E?style=for-the-badge&logo=vercel&logoColor=white&labelColor=0D1117" alt="Visit Pomo Pomo Website" />
  </a>
  <a href="https://github.com/SubashSK777/Pomo-Pomo/releases/latest">
    <img src="https://img.shields.io/github/v/release/SubashSK777/Pomo-Pomo?style=for-the-badge&color=F43F5E&labelColor=0D1117" alt="Latest Release" />
  </a>
  <a href="https://github.com/SubashSK777/Pomo-Pomo/stargazers">
    <img src="https://img.shields.io/github/stars/SubashSK777/Pomo-Pomo?style=for-the-badge&color=FBBF24&labelColor=0D1117" alt="GitHub Stars" />
  </a>
  <img src="https://img.shields.io/badge/Built%20with-Rust-EA580C?style=for-the-badge&logo=rust&logoColor=white&labelColor=0D1117" alt="Built with Rust" />
  <img src="https://img.shields.io/badge/Windows-Installer%20%26%20Portable-0D1117?style=for-the-badge&logo=windows&logoColor=0078D6" alt="Windows 10 and 11" />
</p>

<p align="center">
  <a href="https://pomo-pomo-app.vercel.app"><strong>Visit Website</strong></a>
  &nbsp;&middot;&nbsp;
  <a href="https://github.com/SubashSK777/Pomo-Pomo/releases/latest"><strong>Download v3.0.4</strong></a>
  &nbsp;&middot;&nbsp;
  <a href="#why-pomo-pomo"><strong>Why Pomo Pomo</strong></a>
  &nbsp;&middot;&nbsp;
  <a href="#download"><strong>Install</strong></a>
  &nbsp;&middot;&nbsp;
  <a href="CHANGELOG.md"><strong>Changelog</strong></a>
</p>

---

**Pomo Pomo** is a free, open-source **native Rust** **minimal Pomodoro timer** and **floating desktop focus studio** for Windows 10 and 11. Built around a quiet `368×48` matte dark obsidian capsule that floats above full-screen apps, videos, and code editors, it pairs classic **25m / 5m / 15m Pomodoro intervals** with open-ended **Flow (`∞`)**, native **Google Tasks** integration, **streak heatmaps**, native synthesized **timer chimes**, and **offline-first SQLite** privacy with optional **Google Drive sync**.

> **What's New in v3.0.4 (Native Rust Rewrite):** Rebuilt from Electron to native Rust (`Win32 + Direct2D / DirectComposition`) — **3.65 MB** standalone portable `.exe` (`1.70 MB` installer), ~**42–69 MB** RAM, **0% idle CPU**, zero Chromium/Node bloat, Windows startup + laptop wake Tasks auto-open, and drop-in compatibility with your existing `study.db`.

---

### Why Pomo Pomo?

Most Pomodoro apps either fill your screen with noisy dashboards or strip away useful tracking. **Pomo Pomo** keeps the timer razor-minimal while giving you a refined **Focus Studio** when you want clarity:

- **Minimal Floating Capsule (`368×48`)** — Sits quietly at the top of your screen above full-screen editors, lectures, and browsers. **Menu (`☰`)** and **Close (`×`)** circles reveal only on hover and tuck away on leave, with jitter-free cursor dragging.
- **Classic Pomodoro + Unlimited Flow (`∞`)** — Run structured **25m Focus / 5m Short Relax / 15m Long Relax (every 4 Pomodoros)** cycles, or switch in one click to open-ended Flow tracking.
- **Native Google Tasks Flow** — Pick an active task inside Focus Studio (visible on capsule hover) and check it off when done—synced live back to your Google Tasks.
- **Visual Clarity & Living Streaks** — Track `7D` / `14D` / `30D` Pomodoro vs. Flow study charts, monitor your daily goal bar, and build consistency with an adaptive multi-week **Study Streak Heatmap**.
- **Offline-First SQLite, Optional Cloud** — Works immediately with **zero account** and zero telemetry using local `study.db` storage (`.json` / `.db` Export & Import). Connect Google Drive only if you want DPAPI-encrypted auto-sync across Windows PCs.
- **Refined Sound & Glow Studio** — Native synthesized end chimes (`Crystal Chime`, `Soft Bell`, `Zen Tone`), 5 curated themes (`Crimson`, `Cyan`, `Violet`, `Emerald`, `Amber`), and custom Focus, Break, and Flow edge glow colors.
- **Native Rust Battery & Memory Efficiency** — Single `3.65 MB` executable using Windows Direct2D / DirectComposition + SQLite directly with zero Chromium background processes.

---

### Minimal Floating Pomodoro Capsule

> Always within glance. Never in the way.

<p align="center">
  <img src="assets/pomo-pomo-demo.gif" width="780" alt="Pomo Pomo Minimal Floating Pomodoro Timer Walkthrough" />
</p>

<p align="center">
  <img src="assets/preview-timer.png" width="780" alt="Pomo Pomo Minimal Pomodoro Focus, Relax, and Flow Capsule Modes" />
</p>

---

### Focus Studio — Pomodoro Analytics, Tasks & Streaks

> Your effort, illuminated.

<p align="center">
  <img src="assets/preview-overview.png" width="780" alt="Pomo Pomo Focus Studio — Daily Pomodoro Clarity Overview" />
</p>

<p align="center">
  <img src="assets/preview-tasks.png" width="780" alt="Pomo Pomo Focus Studio — Google Tasks Integration" />
</p>

<p align="center">
  <img src="assets/preview-streak.png" width="780" alt="Pomo Pomo Focus Studio — Living Pomodoro Streaks and Google Drive Sync" />
</p>

<p align="center">
  <img src="assets/preview-appearance.png" width="780" alt="Pomo Pomo Focus Studio — Pomodoro Glow, Sound Chimes & Accent Studio" />
</p>

<p align="center">
  <img src="assets/preview-backup.png" width="780" alt="Pomo Pomo Focus Studio — Local SQLite Backup and Cloud Continuity" />
</p>

---

### Crafted for Deep Work

| Capability | What You Get in Pomo Pomo |
| :--- | :--- |
| **Always in sight** | Always-on-top `368×48` floating Pomodoro bar hovers cleanly above full-screen apps, videos, and IDEs with hover-only controls and smooth High-DPI dragging. |
| **Two rhythms, zero friction** | Structured `25:00` Focus / `05:00` Short Relax / `15:00` Long Relax Pomodoro cycles with break-skip, or open-ended **Flow (`∞`)** count-up sessions. |
| **Tasks that stay in sync** | Choose an active focus task from Google Tasks inside Focus Studio and mark it completed without breaking flow. |
| **Clarity at a glance** | Compare daily Pomodoro sprints and Flow hours against your daily goal, inspect `7D`/`14D`/`30D` bars, and light up your multi-week streak heatmap. |
| **Local-first & cloud-ready** | Offline SQLite (`study.db`) storage with `.json`/`.db` Export & Import (`Merge` or `Replace`), plus optional DPAPI-encrypted Google Drive auto-sync. |
| **Sound & glow tuned to you** | Native synthesized harmonic end-of-session chimes (`Crystal Chime`, `Soft Bell`, `Zen Tone`), volume control, and customizable edge glow colors. |

---

### Download

Grab the latest **v3.0.4** release from **[pomo-pomo-app.vercel.app](https://pomo-pomo-app.vercel.app)** or **[GitHub Releases](https://github.com/SubashSK777/Pomo-Pomo/releases/latest)**:

| Edition | Size | Install |
| :--- | :--- | :--- |
| **Windows Installer** | `1.70 MB` | [`Pomo-Pomo-v3.0.4-Setup.exe`](https://github.com/SubashSK777/Pomo-Pomo/releases/download/v3.0.4/Pomo-Pomo-v3.0.4-Setup.exe) |
| **Portable App** | `3.65 MB` | [`Pomo-Pomo-v3.0.4-Portable.exe`](https://github.com/SubashSK777/Pomo-Pomo/releases/download/v3.0.4/Pomo-Pomo-v3.0.4-Portable.exe) |

<details>
<summary><strong>Install with Scoop</strong></summary>

```powershell
scoop bucket add pomo-pomo https://github.com/SubashSK777/Pomo-Pomo
scoop install pomo-pomo
```

</details>

<details>
<summary><strong>Build from source (Rust — Zero Permanent System Changes)</strong></summary>

Pomo Pomo includes a self-contained PowerShell toolchain bootstrapper that installs portable **Rust + MinGW-w64 + NSIS** under `%LOCALAPPDATA%\PomoPomoRustDev` without modifying your system `PATH` — and removes everything cleanly when you are done.

```powershell
git clone https://github.com/SubashSK777/Pomo-Pomo.git
cd Pomo-Pomo

# (Optional) Provide your own Google Desktop OAuth credentials for Google Tasks & Drive sync:
# Copy-Item assets\gdrive-oauth.example.json assets\gdrive-oauth.json

# 1. Install isolated portable Rust + MinGW-w64 + NSIS toolchain
powershell -ExecutionPolicy Bypass -File .\scripts\install-dev-env.ps1

# 2. Build & package Portable + Setup.exe into dist\
powershell -ExecutionPolicy Bypass -File .\scripts\build.ps1 -Release -Package

# 3. Launch against an isolated test copy (or pass -UseLiveDb for %APPDATA%\pomo-pomo)
powershell -ExecutionPolicy Bypass -File .\scripts\run-test.ps1

# 4. (Optional) Remove the temporary build toolchain while keeping your compiled dist\ artifacts
powershell -ExecutionPolicy Bypass -File .\scripts\uninstall-dev-env.ps1
```

</details>

---

<p align="center">
  If <strong>Pomo Pomo</strong> helps your daily Pomodoro sessions, consider giving it a ⭐ <a href="https://github.com/SubashSK777/Pomo-Pomo"><strong>Star on GitHub</strong></a>.
</p>

<p align="center">
  Crafted by <a href="https://github.com/SubashSK777"><strong>Subash Kumar K</strong></a>
  &nbsp;&middot;&nbsp;
  <a href="https://pomo-pomo-app.vercel.app">Website</a>
  &nbsp;&middot;&nbsp;
  <a href="CHANGELOG.md">Changelog</a>
  &nbsp;&middot;&nbsp;
  <a href="LICENSE">License</a>
</p>
