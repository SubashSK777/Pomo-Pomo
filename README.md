![Pomo Pomo](assets/pomo-pomo-banner.png)

<p align="center">
  <img src="https://readme-typing-svg.herokuapp.com/?font=Plus+Jakarta+Sans&weight=700&size=24&pause=1000&color=38BDF8&center=true&vCenter=true&width=720&lines=Minimal+Desktop+Focus+Timer;Pomodoro+(25%2F5)+%C2%B7+Unlimited+Timer+(%E2%88%9E);Local+SQLite+Study+Log+%C2%B7+Daily+Streak+Charts" alt="Pomo Pomo" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Electron-25.2-0D1117?style=for-the-badge&logo=electron&logoColor=47848F" alt="Electron" />
  <img src="https://img.shields.io/badge/SQLite-sql.js-0D1117?style=for-the-badge&logo=sqlite&logoColor=38BDF8" alt="SQLite" />
  <img src="https://img.shields.io/badge/JavaScript-ES2022-0D1117?style=for-the-badge&logo=javascript&logoColor=F7DF1E" alt="JavaScript" />
</p>

---

### Preview

<p align="center">
  <img src="assets/pomo-pomo-preview.svg" alt="Pomo Pomo Floating Clock and Daily Chart Preview" />
</p>

<p align="center">
  <img src="assets/pomo-pomo-views.svg" alt="Pomo Pomo Streak Heatmap, Appearance, and Backup Preview" />
</p>

---

### Features

- **Two Timer Modes:** Switch between classic **Pomodoro** (`25m` focus / `5m` short break / `15m` long break) and an **Unlimited (`∞`)** count-up timer in one click. Includes Play/Pause, Reset, and Skip Phase.
- **Draggable & Always on Top:** Move the compact `300×36` timer bar anywhere on screen (position is remembered) and keep it visible over fullscreen windows.
- **Local SQLite Database (`study.db`):** Tracks daily study totals and individual sessions offline via `sql.js`, saving every 5 seconds and on pause, reset, mode switch, or exit.
- **Daily Chart & Streak Heatmap:** View `7D` / `14D` / `30D` daily study breakdown, current & longest streaks, a 26-week heatmap, and recent sessions.
- **Appearance & Backup:** Customize accent/progress colors, set a daily study goal, and export or import backups as `.json` or `.db` (Merge or Replace).

---

### Structure & Database

```
Pomo-Pomo
├── main.js                # Electron main process, window management, tray & IPC
├── preload.js             # contextBridge API
├── db.js                  # SQLite database, streak calculation & export/import
├── icon.png / icon.ico    # Transparent outline hippo app icons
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

### Quick Start

```bash
git clone https://github.com/SubashSK777/Pomo-Pomo.git
cd Pomo-Pomo
npm install
npm start
```

Build a Windows package:

```bash
npm run build
```

---

### Author & License

Built by **[Subash Kumar K](https://github.com/SubashSK777)** · Licensed under [LICENSE](LICENSE).
