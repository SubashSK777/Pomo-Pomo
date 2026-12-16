![Pomo Pomo — Minimal Hippo Focus Timer & Streak Studio](assets/pomo-pomo-banner.svg)

<p align="center">
  <img src="https://readme-typing-svg.herokuapp.com/?font=Plus+Jakarta+Sans&weight=700&size=26&pause=1000&color=38BDF8&center=true&vCenter=true&width=780&lines=Minimal+Draggable+Always-on-Top+Hippo+Timer;Pomodoro+Neon+Progress+Line+%C2%B7+Unlimited+Flow+(%E2%88%9E);Local+SQLite+Study+Database+%C2%B7+Zero+Cloud+Lock-In;4-Page+Zero-Scroll+Streak%2C+Appearance+%26+Backup+Studio" alt="Pomo Pomo Typing SVG" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Pomo_Pomo-Hippo_Focus_%26_Streak_Studio-38BDF8?style=for-the-badge" alt="Pomo Pomo Badge" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Electron-25.2-0D1117?style=for-the-badge&logo=electron&logoColor=47848F" alt="Electron" />
  <img src="https://img.shields.io/badge/SQLite-sql.js_WASM-0D1117?style=for-the-badge&logo=sqlite&logoColor=38BDF8" alt="SQLite" />
  <img src="https://img.shields.io/badge/JavaScript-ES2022-0D1117?style=for-the-badge&logo=javascript&logoColor=F7DF1E" alt="JavaScript" />
  <img src="https://img.shields.io/badge/Offline--First-100%25_Local_DB-0D1117?style=for-the-badge" alt="Offline-First" />
</p>

---

### 🖥️ Live Interface & 4-Page Studio Preview

<p align="center">
  <img src="assets/pomo-pomo-preview.svg" alt="Pomo Pomo Draggable Widget and 4-Page Studio Preview" />
</p>

---

### ✨ Key Features

- 🦛 **Cute Minimal Hippo Branding & Custom Frameless Window:** Custom hippo icon (`icon.png` / `icon.ico`), matching dark frameless title bar with minimize, maximize/restore, and close controls, and modern `Plus Jakarta Sans` + `JetBrains Mono` typography.
- 🧲 **Draggable & Stays Above Fullscreen Videos:** Drag the `300×36` floating bar anywhere on screen (position saved automatically), pinned at the `screen-saver` topmost level so it stays visible even while watching fullscreen tutorials.
- 💡 **Neon Bottom-Border Progress Line (Pomodoro Only):** A sleek glowing neon progress line along the bottom border tracks Pomodoro Focus & Break progress without cluttering the background—and stays hidden in Unlimited (`∞`) mode.
- 🎯 **Dual Timer Modes + Skip Phase:**
  - **Pomodoro (`25m` / `5m` / `15m`):** Includes Play/Pause, Reset, and an always-visible Skip (`⏭`) button to jump between Focus and Break.
  - **Unlimited Flow (`∞`):** Count-up stopwatch (`MM:SS` → `H:MM:SS`) for uninterrupted deep work.
- 📑 **Zero-Scroll 4-Page Studio:**
  1. **Overview:** Streak & daily KPIs + interactive `7D` / `14D` / `30D` stacked daily study chart.
  2. **Streak & History:** 20-week GitHub-style streak heatmap + recent study sessions log.
  3. **Appearance:** Live neon color presets & custom color pickers for Focus border glow, Break border glow, and dashboard accent theme.
  4. **Backup & Save:** Daily goal stepper, JSON / `.db` export & import (Merge or Replace), database save path actions (Copy / Open Folder), and Reset Timer Position.
- 🗄️ **Local SQLite Database (`study.db`):** Powered by `sql.js` (WASM SQLite), checkpointing every 5 seconds and on pause/reset/mode-switch/exit with sleep-gap protection.

---

### 🛠️ Project Structure & SQLite Schema

```
Pomo-Pomo
├── main.js                # Electron main process, screen-saver topmost, drag persistence, IPC
├── preload.js             # Secure contextBridge API (window.pomotroAPI)
├── db.js                  # sql.js SQLite manager, streak engine, appearance & export/import
├── icon.png / icon.ico    # Minimal cute hippo app icons
└── template/
    ├── index.html         # Compact draggable floating clock with bottom neon line
    ├── stats.html         # 4-page frameless dark Studio (Overview / Streak / Appearance / Backup)
    ├── css/               # Dark slate themes & custom scrollbars
    └── js/                # Drift-free timer loop, Canvas chart & Studio logic
```

| Table | Purpose | Key Columns |
| :--- | :--- | :--- |
| `daily_study` | Daily aggregated totals | `date`, `pomodoro_seconds`, `unlimited_seconds`, `total_seconds`, `sessions_count`, `pomodoros_completed` |
| `study_sessions` | Individual timed sessions | `id`, `date`, `mode`, `started_at`, `ended_at`, `duration_seconds` |
| `settings` | Preferences & appearance | `daily_goal_minutes`, `last_mode`, `neon_color`, `break_neon_color`, `theme_accent`, `widget_x`, `widget_y` |

---

### 🚀 Quick Start

```bash
# 1. Clone the repository
git clone https://github.com/SubashSK777/Pomo-Pomo.git
cd Pomo-Pomo

# 2. Install dependencies
npm install

# 3. Launch Pomo Pomo
npm start
```

<details>
<summary><b>Build a Windows Executable</b></summary>

```bash
npm run build
```

Packages a standalone Windows build under `dist/` using `electron-packager`.

</details>

---

### 🌐 Author & License

Built by **[Subash Kumar K](https://github.com/SubashSK777)** · Licensed under [LICENSE](LICENSE).
