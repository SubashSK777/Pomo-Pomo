![Pomo Pomo](assets/pomo-pomo-banner.png)

<p align="center">
  <img src="https://readme-typing-svg.herokuapp.com/?font=Plus+Jakarta+Sans&weight=700&size=24&pause=1000&color=38BDF8&center=true&vCenter=true&width=720&lines=Minimal+Desktop+Focus+Timer;Pomodoro+(25%2F5)+%C2%B7+Unlimited+Timer+(%E2%88%9E);Local+SQLite+Study+Log+%C2%B7+Daily+Streak+Charts" alt="Pomo Pomo" />
</p>

<p align="center">
  <a href="https://github.com/SubashSK777/Pomo-Pomo/releases/latest">
    <img src="https://img.shields.io/github/v/release/SubashSK777/Pomo-Pomo?style=for-the-badge&color=38BDF8&labelColor=0D1117" alt="Latest Release" />
  </a>
  <img src="https://img.shields.io/badge/Electron-25-0D1117?style=for-the-badge&logo=electron&logoColor=47848F" alt="Electron" />
  <img src="https://img.shields.io/badge/SQLite-sql.js-0D1117?style=for-the-badge&logo=sqlite&logoColor=38BDF8" alt="SQLite" />
  <img src="https://img.shields.io/badge/Windows-Setup%20%26%20Portable-0D1117?style=for-the-badge&logo=windows&logoColor=0078D6" alt="Windows" />
</p>

---

### Preview

<p align="center">
  <img src="assets/preview-timer.png" width="460" alt="Pomo Pomo Floating Timer Bar" />
</p>

<p align="center">
  <img src="assets/preview-overview.png" width="760" alt="Pomo Pomo Daily Study Time Overview" />
</p>

<p align="center">
  <img src="assets/preview-streak.png" width="760" alt="Pomo Pomo Study Streak Heatmap and Recent Sessions" />
</p>

---

### Features

- **Dual Timer Modes:** Switch between Pomodoro (`25m` focus / `5m` short break / `15m` long break) and Unlimited (`∞`) count-up mode with Play/Pause, Reset, and Skip Phase.
- **Always-on-Top Floating Bar:** Draggable `300×36` timer bar that remembers its position and stays visible over fullscreen apps.
- **Local SQLite Tracking (`study.db`):** Offline-first storage via `sql.js`, automatically saving sessions, streaks, and daily goal progress.
- **Google Drive Cloud Sync:** Connect your Google account in one click to sync and restore `study.db` automatically (`My Drive / Pomo Pomo`) after every completed session or switch accounts anytime while keeping your local database intact.
- **Daily Chart & Adaptive Heatmap:** View `7D` / `14D` / `30D` study breakdowns, recent sessions, and a streak heatmap that scales dynamically with the window width.
- **Themes, Backup & Windows Installer:** Customize accent and progress themes, export/import `.json` or `.db` backups (Merge or Replace), choose your install and database folder in Setup, or run the standalone portable `.exe`.

---

### Download (Windows)

Grab the latest builds from **[GitHub Releases](https://github.com/SubashSK777/Pomo-Pomo/releases/latest)**:

- **`Pomo-Pomo-v1.1.1-Setup.exe`** — Full Windows installer (choose installation folder & database location, with clean uninstall options)
- **`Pomo-Pomo-v1.1.1-Portable.exe`** — Standalone portable executable (no installation required)

---

### Structure & Database

```
Pomo-Pomo
├── main.js                # Electron main process, window management, tray & IPC
├── preload.js             # contextBridge API
├── db.js                  # SQLite database, streak calculation & export/import
├── gdrive.js              # Google Drive OAuth sync & cloud backup client
├── build/                 # NSIS installer script & setup icons
├── icon.png / icon.ico    # App icons
└── template/
    ├── index.html         # Floating timer bar
    ├── stats.html         # Overview, Streak & History, Appearance, Backup & Save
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

Built by **[Subash Kumar K](https://github.com/SubashSK777)** · See [CHANGELOG.md](CHANGELOG.md) · Licensed under [LICENSE](LICENSE).
