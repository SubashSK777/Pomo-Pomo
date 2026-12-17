![Pomo Pomo](assets/pomo-pomo-banner.png)

<p align="center">
  <img src="https://readme-typing-svg.herokuapp.com/?font=Plus+Jakarta+Sans&weight=700&size=24&pause=1000&color=F43F5E&center=true&vCenter=true&width=760&lines=Top-Center+Capsule+Focus+Timer;Pomodoro+(25%2F5)+%C2%B7+Unlimited+Flow+(%E2%88%9E);Rounded+Focus+Studio+%C2%B7+Google+Drive+Cloud+Sync" alt="Pomo Pomo" />
</p>

<p align="center">
  <a href="https://pomo-pomo-app.vercel.app">
    <img src="https://img.shields.io/badge/Website-pomo--pomo--app.vercel.app-F43F5E?style=for-the-badge&logo=vercel&logoColor=white&labelColor=0D1117" alt="Live Website" />
  </a>
  <a href="https://github.com/SubashSK777/Pomo-Pomo/releases/latest">
    <img src="https://img.shields.io/github/v/release/SubashSK777/Pomo-Pomo?style=for-the-badge&color=F43F5E&labelColor=0D1117" alt="Latest Release" />
  </a>
  <img src="https://img.shields.io/badge/Electron-25-0D1117?style=for-the-badge&logo=electron&logoColor=47848F" alt="Electron" />
  <img src="https://img.shields.io/badge/SQLite-sql.js-0D1117?style=for-the-badge&logo=sqlite&logoColor=F43F5E" alt="SQLite" />
  <img src="https://img.shields.io/badge/Windows-Setup%20%26%20Portable-0D1117?style=for-the-badge&logo=windows&logoColor=0078D6" alt="Windows" />
</p>

<p align="center">
  <strong><a href="https://pomo-pomo-app.vercel.app">Visit Website</a></strong> &nbsp;&middot;&nbsp;
  <strong><a href="https://github.com/SubashSK777/Pomo-Pomo/releases/latest">Download v1.1.2</a></strong> &nbsp;&middot;&nbsp;
  <strong><a href="CHANGELOG.md">Changelog</a></strong>
</p>

---

### Preview

<p align="center">
  <img src="assets/preview-timer.png" width="460" alt="Pomo Pomo Top-Center Floating Capsule Timer" />
</p>

<p align="center">
  <img src="assets/preview-overview.png" width="780" alt="Pomo Pomo Focus Studio — Overview & Daily Study Time" />
</p>

<p align="center">
  <img src="assets/preview-streak.png" width="780" alt="Pomo Pomo Focus Studio — Streak Heatmap, Quick Sync & Recent Sessions" />
</p>

<p align="center">
  <img src="assets/preview-backup.png" width="780" alt="Pomo Pomo Focus Studio — Google Drive Cloud Sync & Backup" />
</p>

---

### Features

- **Top-Center Capsule Timer:** Anchors centered right below your laptop webcam bezel, stays visible over fullscreen apps, and remembers custom dragged coordinates without clipping off-screen.
- **Pomodoro + Unlimited Flow (`∞`):** Switch effortlessly between classic `25m / 5m / 15m` Pomodoro cycles (with circular Hippo progress ring, bottom neon edge, and break-only **Skip Rest**) and clean count-up **Unlimited Flow** mode.
- **Rounded Focus Studio Window:** `18px` rounded midnight-slate interface with custom circular window controls and four focused pages: **Overview**, **Streak & History**, **Appearance**, and **Backup & Cloud**.
- **Clean Study Analytics & Adaptive Heatmap:** Stacked Pomodoro & Flow bars with intuitive `30m`/`1h` axis ticks, `7D`/`14D`/`30D` views, and a streak heatmap that expands dynamically when maximized.
- **Google Drive Cloud Sync:** One-click browser OAuth with Windows DPAPI encryption (`My Drive / Pomo Pomo / study.db`), automatic post-session uploads, quick sync from **Streak & History**, full **Restore** / **Disconnect** controls in **Backup & Cloud**, and account switching with local database preservation.
- **Setup Wizard & Offline Backups:** Elevated UAC installer letting you choose both installation and database directories, plus `.json` / `.db` export and import (`Merge` or `Replace`) and 5 customizable color themes.

---

### Download (Windows)

Download directly from **[pomo-pomo-app.vercel.app](https://pomo-pomo-app.vercel.app)** or **[GitHub Releases](https://github.com/SubashSK777/Pomo-Pomo/releases/latest)**:

- **`Pomo-Pomo-v1.1.2-Setup.exe`** — Elevated Windows Setup wizard (choose install folder & database location, Desktop/Start Menu shortcuts, and clean uninstaller)
- **`Pomo-Pomo-v1.1.2-Portable.exe`** — Standalone portable executable (zero installation required)

---

### Structure & Database

```
Pomo-Pomo
├── main.js                # Electron main process, top-center bounds, rounded stats window & IPC
├── preload.js             # contextBridge API
├── db.js                  # SQLite database, streak calculation & JSON/SQLite backup
├── gdrive.js              # Google Drive OAuth sync & Windows DPAPI credential storage
├── build/                 # NSIS installer script & setup assets
├── website/               # Landing page deployed at https://pomo-pomo-app.vercel.app
├── icon.png / icon.ico    # App icons
└── template/
    ├── index.html         # Top-center capsule floating timer
    ├── stats.html         # Focus Studio (Overview, Streak & History, Appearance, Backup & Cloud)
    ├── css/
    └── js/
```

| Table | Purpose | Key Columns |
| :--- | :--- | :--- |
| `daily_study` | Daily totals | `date`, `pomodoro_seconds`, `unlimited_seconds`, `total_seconds`, `sessions_count`, `pomodoros_completed` |
| `study_sessions` | Session log | `id`, `date`, `mode`, `started_at`, `ended_at`, `duration_seconds` |
| `settings` | Preferences | `daily_goal_minutes`, `last_mode`, `neon_color`, `break_neon_color`, `theme_accent`, `widget_x`, `widget_y` |

---

### Quick Start (From Source)

```bash
git clone https://github.com/SubashSK777/Pomo-Pomo.git
cd Pomo-Pomo
npm install
npm start
```

Build the Windows `.exe` packages:

```bash
npm run build
```

---

### Author & License

Built by **[Subash Kumar K](https://github.com/SubashSK777)** &middot; **[Live Site](https://pomo-pomo-app.vercel.app)** &middot; See [CHANGELOG.md](CHANGELOG.md) &middot; Licensed under [LICENSE](LICENSE).
