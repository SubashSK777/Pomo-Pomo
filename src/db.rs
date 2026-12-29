use chrono::{Duration, Local, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub fn format_local_date_now() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn add_days(date_str: &str, delta_days: i64) -> String {
    if let Ok(dt) = NaiveDate::parse_from_str(date_str, "%Y-%m-%d") {
        let shifted = dt + Duration::days(delta_days);
        return shifted.format("%Y-%m-%d").to_string();
    }
    date_str.to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DailyStudyRow {
    pub date: String,
    pub pomodoro_seconds: i64,
    pub unlimited_seconds: i64,
    pub total_seconds: i64,
    pub sessions_count: i64,
    pub pomodoros_completed: i64,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StudySessionRow {
    #[serde(default)]
    pub id: i64,
    pub date: String,
    pub mode: String,
    pub started_at: String,
    pub ended_at: String,
    pub duration_seconds: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppearanceConfig {
    pub neon_color: String,
    pub break_neon_color: String,
    pub flow_neon_color: String,
    pub theme_accent: String,
    pub sound_enabled: bool,
    pub sound_preset: String,
    pub sound_volume: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct ActiveTaskConfig {
    pub list_id: String,
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug)]
pub struct StudySummary {
    pub db_path: PathBuf,
    pub today: DailyStudyRow,
    pub current_streak: i64,
    pub longest_streak: i64,
    pub week_seconds: i64,
    pub total_all_time_seconds: i64,
    pub total_pomodoros: i64,
    pub total_days_studied: i64,
    pub daily_goal_minutes: i64,
    pub open_tasks_on_startup: bool,
    pub last_mode: String,
    pub appearance: AppearanceConfig,
    pub active_task: ActiveTaskConfig,
    pub daily_series: Vec<DailyStudyRow>,
    pub heatmap_series: Vec<DailyStudyRow>,
    pub recent_sessions: Vec<StudySessionRow>,
}

#[derive(Clone, Debug)]
pub struct ProgressPayload {
    pub session_id: Option<i64>,
    pub mode: String,
    pub delta_seconds: i64,
    pub completed_pomodoro: bool,
    pub started_at: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ImportResult {
    pub strategy: String,
    pub days_affected: usize,
    pub sessions_imported: usize,
    pub sessions_updated: usize,
}

#[derive(Clone, Debug)]
pub struct ExportResult {
    pub file_path: PathBuf,
    pub days_count: usize,
    pub sessions_count: usize,
}

#[derive(Serialize, Deserialize)]
struct JsonBackup {
    #[serde(default)]
    app: String,
    #[serde(default)]
    version: i32,
    #[serde(rename = "exportedAt", default)]
    exported_at: String,
    #[serde(default)]
    settings: HashMap<String, String>,
    daily_study: Vec<DailyStudyRow>,
    study_sessions: Vec<StudySessionRow>,
}

pub struct StudyDB {
    pub db_path: PathBuf,
    conn: Connection,
}

impl StudyDB {
    pub fn open(db_path: PathBuf) -> Result<Self, String> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed creating DB dir: {e}"))?;
        }
        let conn = Connection::open(&db_path).map_err(|e| format!("SQLite open failed: {e}"))?;
        let _ = conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 3000;",
        );
        let mut db = Self { db_path, conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&mut self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS daily_study (
                    date TEXT PRIMARY KEY,
                    pomodoro_seconds INTEGER NOT NULL DEFAULT 0,
                    unlimited_seconds INTEGER NOT NULL DEFAULT 0,
                    total_seconds INTEGER NOT NULL DEFAULT 0,
                    sessions_count INTEGER NOT NULL DEFAULT 0,
                    pomodoros_completed INTEGER NOT NULL DEFAULT 0,
                    updated_at TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS study_sessions (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    date TEXT NOT NULL,
                    mode TEXT NOT NULL,
                    started_at TEXT NOT NULL,
                    ended_at TEXT NOT NULL,
                    duration_seconds INTEGER NOT NULL DEFAULT 0
                );
                CREATE INDEX IF NOT EXISTS idx_study_sessions_date ON study_sessions(date);
                CREATE TABLE IF NOT EXISTS settings (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );",
            )
            .map_err(|e| format!("Schema init error: {e}"))?;

        let defaults = [
            ("daily_goal_minutes", "120"),
            ("last_mode", "pomodoro"),
            ("neon_color", "#f43f5e"),
            ("break_neon_color", "#22c55e"),
            ("flow_neon_color", "#facc15"),
            ("theme_accent", "#f43f5e"),
            ("sound_enabled", "true"),
            ("sound_preset", "crystal"),
            ("sound_volume", "72"),
            ("active_task_list_id", "@default"),
            ("active_task_id", ""),
            ("active_task_title", ""),
            ("open_tasks_on_startup", "true"),
        ];
        for (k, v) in defaults {
            self.conn
                .execute(
                    "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)",
                    params![k, v],
                )
                .map_err(|e| format!("Default setting failed: {e}"))?;
        }
        Ok(())
    }

    pub fn checkpoint_truncate(&self) {
        let _ = self.conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    }

    pub fn write_clean_sqlite_snapshot(&self, dest: &Path) -> Result<(), String> {
        if let Some(parent) = dest.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if dest.exists() {
            let _ = fs::remove_file(dest);
        }
        self.checkpoint_truncate();
        let mut dest_conn =
            Connection::open(dest).map_err(|e| format!("Failed creating snapshot DB: {e}"))?;
        {
            let backup = rusqlite::backup::Backup::new(&self.conn, &mut dest_conn)
                .map_err(|e| format!("SQLite backup init error: {e}"))?;
            backup
                .run_to_completion(100, std::time::Duration::from_millis(5), None)
                .map_err(|e| format!("SQLite backup error: {e}"))?;
        }
        Ok(())
    }

    pub fn get_setting(&self, key: &str, fallback: &str) -> String {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or_else(|| fallback.to_string())
    }

    pub fn set_setting(&self, key: &str, value: &str) {
        let _ = self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        );
    }

    pub fn record_progress(&mut self, p: ProgressPayload) -> Result<(Option<i64>, DailyStudyRow), String> {
        let clean_delta = p.delta_seconds.max(0);
        let clean_mode = if p.mode == "unlimited" {
            "unlimited"
        } else {
            "pomodoro"
        };
        let now = chrono::Utc::now();
        let now_iso = now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let today = format_local_date_now();
        let mut active_session_id = p.session_id.filter(|&id| id > 0);

        if clean_delta > 0 || p.completed_pomodoro {
            let pomo_delta = if clean_mode == "pomodoro" { clean_delta } else { 0 };
            let unlim_delta = if clean_mode == "unlimited" { clean_delta } else { 0 };
            let pomo_completed_delta: i64 = if p.completed_pomodoro { 1 } else { 0 };
            let mut new_session_created = false;

            if clean_delta > 0 {
                if let Some(sid) = active_session_id {
                    let existing: Option<(String, String)> = self
                        .conn
                        .query_row(
                            "SELECT date, mode FROM study_sessions WHERE id = ?1",
                            params![sid],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .optional()
                        .unwrap_or(None);

                    if let Some((edate, emode)) = existing {
                        if edate == today && emode == clean_mode {
                            self.conn
                                .execute(
                                    "UPDATE study_sessions SET duration_seconds = duration_seconds + ?1, ended_at = ?2 WHERE id = ?3",
                                    params![clean_delta, now_iso, sid],
                                )
                                .map_err(|e| format!("Update session error: {e}"))?;
                        } else {
                            active_session_id = None;
                        }
                    } else {
                        active_session_id = None;
                    }
                }

                if active_session_id.is_none() {
                    let start_iso = p.started_at.unwrap_or_else(|| {
                        (now - chrono::Duration::seconds(clean_delta))
                            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
                    });
                    self.conn
                        .execute(
                            "INSERT INTO study_sessions (date, mode, started_at, ended_at, duration_seconds)
                             VALUES (?1, ?2, ?3, ?4, ?5)",
                            params![today, clean_mode, start_iso, now_iso, clean_delta],
                        )
                        .map_err(|e| format!("Insert session error: {e}"))?;
                    active_session_id = Some(self.conn.last_insert_rowid());
                    new_session_created = true;
                }
            }

            let session_inc: i64 = if new_session_created { 1 } else { 0 };
            self.conn
                .execute(
                    "INSERT INTO daily_study (date, pomodoro_seconds, unlimited_seconds, total_seconds, sessions_count, pomodoros_completed, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                     ON CONFLICT(date) DO UPDATE SET
                       pomodoro_seconds = pomodoro_seconds + excluded.pomodoro_seconds,
                       unlimited_seconds = unlimited_seconds + excluded.unlimited_seconds,
                       total_seconds = total_seconds + excluded.total_seconds,
                       sessions_count = sessions_count + excluded.sessions_count,
                       pomodoros_completed = pomodoros_completed + excluded.pomodoros_completed,
                       updated_at = excluded.updated_at",
                    params![
                        today,
                        pomo_delta,
                        unlim_delta,
                        clean_delta,
                        session_inc,
                        pomo_completed_delta,
                        now_iso
                    ],
                )
                .map_err(|e| format!("Upsert daily_study error: {e}"))?;
        }

        let today_row = self.get_today_stats();
        Ok((active_session_id, today_row))
    }

    pub fn get_today_stats(&self) -> DailyStudyRow {
        let today = format_local_date_now();
        self.conn
            .query_row(
                "SELECT date, pomodoro_seconds, unlimited_seconds, total_seconds, sessions_count, pomodoros_completed, updated_at
                 FROM daily_study WHERE date = ?1",
                params![today],
                |r| {
                    Ok(DailyStudyRow {
                        date: r.get(0)?,
                        pomodoro_seconds: r.get(1)?,
                        unlimited_seconds: r.get(2)?,
                        total_seconds: r.get(3)?,
                        sessions_count: r.get(4)?,
                        pomodoros_completed: r.get(5)?,
                        updated_at: r.get(6)?,
                    })
                },
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or(DailyStudyRow {
                date: today,
                pomodoro_seconds: 0,
                unlimited_seconds: 0,
                total_seconds: 0,
                sessions_count: 0,
                pomodoros_completed: 0,
                updated_at: None,
            })
    }

    fn all_daily_rows(&self) -> Vec<DailyStudyRow> {
        let mut stmt = match self.conn.prepare(
            "SELECT date, pomodoro_seconds, unlimited_seconds, total_seconds, sessions_count, pomodoros_completed, updated_at
             FROM daily_study ORDER BY date ASC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt
            .query_map([], |r| {
                Ok(DailyStudyRow {
                    date: r.get(0)?,
                    pomodoro_seconds: r.get(1)?,
                    unlimited_seconds: r.get(2)?,
                    total_seconds: r.get(3)?,
                    sessions_count: r.get(4)?,
                    pomodoros_completed: r.get(5)?,
                    updated_at: r.get(6)?,
                })
            })
            .ok();
        match rows {
            Some(iter) => iter.filter_map(|x| x.ok()).collect(),
            None => Vec::new(),
        }
    }

    fn compute_streaks(all_rows: &[DailyStudyRow], today_str: &str) -> (i64, i64) {
        let active_dates: HashSet<&str> = all_rows
            .iter()
            .filter(|r| r.total_seconds > 0)
            .map(|r| r.date.as_str())
            .collect();

        let mut current_streak = 0_i64;
        let mut cursor = if active_dates.contains(today_str) {
            today_str.to_string()
        } else {
            add_days(today_str, -1)
        };
        while active_dates.contains(cursor.as_str()) {
            current_streak += 1;
            cursor = add_days(&cursor, -1);
        }

        let mut sorted: Vec<&str> = active_dates.into_iter().collect();
        sorted.sort_unstable();
        let mut longest_streak = 0_i64;
        let mut run = 0_i64;
        let mut prev: Option<&str> = None;
        for d in sorted {
            if let Some(p) = prev {
                if add_days(p, 1) == d {
                    run += 1;
                } else {
                    run = 1;
                }
            } else {
                run = 1;
            }
            if run > longest_streak {
                longest_streak = run;
            }
            prev = Some(d);
        }
        (current_streak, longest_streak)
    }

    pub fn get_appearance(&self) -> AppearanceConfig {
        AppearanceConfig {
            neon_color: self.get_setting("neon_color", "#f43f5e"),
            break_neon_color: self.get_setting("break_neon_color", "#22c55e"),
            flow_neon_color: self.get_setting("flow_neon_color", "#facc15"),
            theme_accent: self.get_setting("theme_accent", "#f43f5e"),
            sound_enabled: self.get_setting("sound_enabled", "true") != "false",
            sound_preset: self.get_setting("sound_preset", "crystal"),
            sound_volume: self
                .get_setting("sound_volume", "72")
                .parse::<i32>()
                .unwrap_or(72)
                .clamp(0, 100),
        }
    }

    pub fn get_active_task(&self) -> ActiveTaskConfig {
        ActiveTaskConfig {
            list_id: self.get_setting("active_task_list_id", "@default"),
            id: self.get_setting("active_task_id", ""),
            title: self.get_setting("active_task_title", ""),
        }
    }

    pub fn get_summary(&self, days: i64, heatmap_days: i64) -> StudySummary {
        let window_days = days.clamp(7, 90);
        let clean_heatmap_days = heatmap_days.clamp(84, 735);
        let today = format_local_date_now();
        let all_rows = self.all_daily_rows();
        let by_date: HashMap<&str, &DailyStudyRow> =
            all_rows.iter().map(|r| (r.date.as_str(), r)).collect();

        let today_stats = by_date
            .get(today.as_str())
            .map(|r| (*r).clone())
            .unwrap_or(DailyStudyRow {
                date: today.clone(),
                pomodoro_seconds: 0,
                unlimited_seconds: 0,
                total_seconds: 0,
                sessions_count: 0,
                pomodoros_completed: 0,
                updated_at: None,
            });

        let (current_streak, longest_streak) = Self::compute_streaks(&all_rows, &today);

        let mut daily_series = Vec::with_capacity(window_days as usize);
        for i in (0..window_days).rev() {
            let d = add_days(&today, -i);
            if let Some(r) = by_date.get(d.as_str()) {
                daily_series.push((*r).clone());
            } else {
                daily_series.push(DailyStudyRow {
                    date: d,
                    pomodoro_seconds: 0,
                    unlimited_seconds: 0,
                    total_seconds: 0,
                    sessions_count: 0,
                    pomodoros_completed: 0,
                    updated_at: None,
                });
            }
        }

        let mut heatmap_series = Vec::with_capacity(clean_heatmap_days as usize);
        for i in (0..clean_heatmap_days).rev() {
            let d = add_days(&today, -i);
            if let Some(r) = by_date.get(d.as_str()) {
                heatmap_series.push((*r).clone());
            } else {
                heatmap_series.push(DailyStudyRow {
                    date: d,
                    pomodoro_seconds: 0,
                    unlimited_seconds: 0,
                    total_seconds: 0,
                    sessions_count: 0,
                    pomodoros_completed: 0,
                    updated_at: None,
                });
            }
        }

        let mut week_seconds = 0_i64;
        for i in 0..7 {
            let d = add_days(&today, -i);
            if let Some(r) = by_date.get(d.as_str()) {
                week_seconds += r.total_seconds;
            }
        }

        let mut total_all_time_seconds = 0_i64;
        let mut total_pomodoros = 0_i64;
        let mut total_days_studied = 0_i64;
        for r in &all_rows {
            total_all_time_seconds += r.total_seconds;
            total_pomodoros += r.pomodoros_completed;
            if r.total_seconds > 0 {
                total_days_studied += 1;
            }
        }

        let daily_goal_minutes = self
            .get_setting("daily_goal_minutes", "120")
            .parse::<i64>()
            .unwrap_or(120)
            .clamp(5, 720);

        let recent_sessions = self.query_recent_sessions(30);

        StudySummary {
            db_path: self.db_path.clone(),
            today: today_stats,
            current_streak,
            longest_streak,
            week_seconds,
            total_all_time_seconds,
            total_pomodoros,
            total_days_studied,
            daily_goal_minutes,
            open_tasks_on_startup: self.get_setting("open_tasks_on_startup", "true") == "true",
            last_mode: self.get_setting("last_mode", "pomodoro"),
            appearance: self.get_appearance(),
            active_task: self.get_active_task(),
            daily_series,
            heatmap_series,
            recent_sessions,
        }
    }

    fn query_recent_sessions(&self, limit: i64) -> Vec<StudySessionRow> {
        let mut stmt = match self.conn.prepare(
            "SELECT id, date, mode, started_at, ended_at, duration_seconds
             FROM study_sessions ORDER BY id DESC LIMIT ?1",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt
            .query_map(params![limit], |r| {
                Ok(StudySessionRow {
                    id: r.get(0)?,
                    date: r.get(1)?,
                    mode: r.get(2)?,
                    started_at: r.get(3)?,
                    ended_at: r.get(4)?,
                    duration_seconds: r.get(5)?,
                })
            })
            .ok();
        match rows {
            Some(iter) => iter.filter_map(|x| x.ok()).collect(),
            None => Vec::new(),
        }
    }

    pub fn export_to_file(&self, file_path: &Path) -> Result<ExportResult, String> {
        let daily_rows = self.all_daily_rows();
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, date, mode, started_at, ended_at, duration_seconds FROM study_sessions ORDER BY id ASC",
            )
            .map_err(|e| format!("Export query error: {e}"))?;
        let session_rows: Vec<StudySessionRow> = stmt
            .query_map([], |r| {
                Ok(StudySessionRow {
                    id: r.get(0)?,
                    date: r.get(1)?,
                    mode: r.get(2)?,
                    started_at: r.get(3)?,
                    ended_at: r.get(4)?,
                    duration_seconds: r.get(5)?,
                })
            })
            .map_err(|e| format!("Export map error: {e}"))?
            .filter_map(|x| x.ok())
            .collect();

        let is_db = file_path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.eq_ignore_ascii_case("db"))
            .unwrap_or(false);

        if is_db {
            self.write_clean_sqlite_snapshot(file_path)?;
        } else {
            let mut s_stmt = self
                .conn
                .prepare("SELECT key, value FROM settings")
                .map_err(|e| format!("Settings query error: {e}"))?;
            let settings: HashMap<String, String> = s_stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(|e| format!("Settings map error: {e}"))?
                .filter_map(|x| x.ok())
                .collect();

            let payload = JsonBackup {
                app: "pomo-pomo".to_string(),
                version: 1,
                exported_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
                settings,
                daily_study: daily_rows.clone(),
                study_sessions: session_rows.clone(),
            };
            let json = serde_json::to_string_pretty(&payload)
                .map_err(|e| format!("JSON serialize failed: {e}"))?;
            fs::write(file_path, json).map_err(|e| format!("File write failed: {e}"))?;
        }

        Ok(ExportResult {
            file_path: file_path.to_path_buf(),
            days_count: daily_rows.len(),
            sessions_count: session_rows.len(),
        })
    }

    fn read_external_data(
        file_path: &Path,
    ) -> Result<(Vec<DailyStudyRow>, Vec<StudySessionRow>, HashMap<String, String>), String> {
        if !file_path.exists() {
            return Err("Selected file does not exist.".to_string());
        }
        let is_db = file_path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.eq_ignore_ascii_case("db"))
            .unwrap_or(false);

        if is_db {
            let ext = Connection::open(file_path)
                .map_err(|e| format!("Failed opening external SQLite file: {e}"))?;
            let mut t_stmt = ext
                .prepare("SELECT name FROM sqlite_master WHERE type='table'")
                .map_err(|e| format!("SQLite read error: {e}"))?;
            let tables: HashSet<String> = t_stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| format!("Table list error: {e}"))?
                .filter_map(|x| x.ok())
                .collect();
            if !tables.contains("daily_study") || !tables.contains("study_sessions") {
                return Err("SQLite file is missing daily_study / study_sessions tables.".to_string());
            }

            let mut d_stmt = ext
                .prepare("SELECT date, pomodoro_seconds, unlimited_seconds, total_seconds, sessions_count, pomodoros_completed, updated_at FROM daily_study ORDER BY date ASC")
                .map_err(|e| format!("Daily read error: {e}"))?;
            let daily: Vec<DailyStudyRow> = d_stmt
                .query_map([], |r| {
                    Ok(DailyStudyRow {
                        date: r.get(0)?,
                        pomodoro_seconds: r.get(1)?,
                        unlimited_seconds: r.get(2)?,
                        total_seconds: r.get(3)?,
                        sessions_count: r.get(4)?,
                        pomodoros_completed: r.get(5)?,
                        updated_at: r.get(6)?,
                    })
                })
                .map_err(|e| format!("Daily map error: {e}"))?
                .filter_map(|x| x.ok())
                .collect();

            let mut ss_stmt = ext
                .prepare("SELECT date, mode, started_at, ended_at, duration_seconds FROM study_sessions ORDER BY id ASC")
                .map_err(|e| format!("Session read error: {e}"))?;
            let sessions: Vec<StudySessionRow> = ss_stmt
                .query_map([], |r| {
                    Ok(StudySessionRow {
                        id: 0,
                        date: r.get(0)?,
                        mode: r.get(1)?,
                        started_at: r.get(2)?,
                        ended_at: r.get(3)?,
                        duration_seconds: r.get(4)?,
                    })
                })
                .map_err(|e| format!("Session map error: {e}"))?
                .filter_map(|x| x.ok())
                .collect();

            let mut settings = HashMap::new();
            if tables.contains("settings") {
                if let Ok(mut st_stmt) = ext.prepare("SELECT key, value FROM settings") {
                    if let Ok(iter) = st_stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
                        for item in iter.flatten() {
                            settings.insert(item.0, item.1);
                        }
                    }
                }
            }
            return Ok((daily, sessions, settings));
        }

        let raw = fs::read_to_string(file_path).map_err(|e| format!("Failed reading JSON: {e}"))?;
        let parsed: JsonBackup = serde_json::from_str(&raw)
            .map_err(|_| "JSON file is not a valid Pomo Pomo study export.".to_string())?;
        Ok((parsed.daily_study, parsed.study_sessions, parsed.settings))
    }

    pub fn import_from_file(&mut self, file_path: &Path, strategy: &str) -> Result<ImportResult, String> {
        let (daily_rows, session_rows, settings) = Self::read_external_data(file_path)?;

        if self.db_path.exists() {
            let bak = PathBuf::from(format!("{}.pre-import.bak", self.db_path.display()));
            let _ = self.write_clean_sqlite_snapshot(&bak);
        }

        let mut sessions_imported = 0_usize;
        let mut sessions_updated = 0_usize;
        let mut days_affected = 0_usize;
        let now_iso = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);

        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("Transaction failed: {e}"))?;

        if strategy == "replace" {
            tx.execute("DELETE FROM study_sessions", [])
                .map_err(|e| format!("Delete sessions failed: {e}"))?;
            tx.execute("DELETE FROM daily_study", [])
                .map_err(|e| format!("Delete daily failed: {e}"))?;

            for s in session_rows {
                if s.date.is_empty() || s.started_at.is_empty() || s.ended_at.is_empty() {
                    continue;
                }
                let clean_mode = if s.mode == "unlimited" { "unlimited" } else { "pomodoro" };
                let dur = s.duration_seconds.max(0);
                tx.execute(
                    "INSERT INTO study_sessions (date, mode, started_at, ended_at, duration_seconds) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![s.date, clean_mode, s.started_at, s.ended_at, dur],
                )
                .map_err(|e| format!("Insert session failed: {e}"))?;
                sessions_imported += 1;
            }

            for d in daily_rows {
                if d.date.is_empty() {
                    continue;
                }
                let pomo = d.pomodoro_seconds.max(0);
                let unlim = d.unlimited_seconds.max(0);
                let total = d.total_seconds.max(pomo + unlim);
                let count = d.sessions_count.max(0);
                let completed = d.pomodoros_completed.max(0);
                let upd = d.updated_at.unwrap_or_else(|| now_iso.clone());
                tx.execute(
                    "INSERT INTO daily_study (date, pomodoro_seconds, unlimited_seconds, total_seconds, sessions_count, pomodoros_completed, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![d.date, pomo, unlim, total, count, completed, upd],
                )
                .map_err(|e| format!("Insert daily failed: {e}"))?;
                days_affected += 1;
            }

            for (k, v) in settings {
                let _ = tx.execute(
                    "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![k, v],
                );
            }
        } else {
            let mut touched_dates = HashSet::new();
            let mut dates_with_sessions = HashSet::new();

            for s in session_rows {
                if s.date.is_empty() || s.started_at.is_empty() || s.ended_at.is_empty() {
                    continue;
                }
                let clean_mode = if s.mode == "unlimited" { "unlimited" } else { "pomodoro" };
                let dur = s.duration_seconds.max(0);
                dates_with_sessions.insert(s.date.clone());

                let existing: Option<(i64, i64)> = tx
                    .query_row(
                        "SELECT id, duration_seconds FROM study_sessions WHERE date = ?1 AND mode = ?2 AND started_at = ?3",
                        params![s.date, clean_mode, s.started_at],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()
                    .unwrap_or(None);

                if let Some((eid, edur)) = existing {
                    if dur > edur {
                        let extra = dur - edur;
                        tx.execute(
                            "UPDATE study_sessions SET duration_seconds = ?1, ended_at = ?2 WHERE id = ?3",
                            params![dur, s.ended_at, eid],
                        )
                        .map_err(|e| format!("Merge update session failed: {e}"))?;
                        let pomo_delta = if clean_mode == "pomodoro" { extra } else { 0 };
                        let unlim_delta = if clean_mode == "unlimited" { extra } else { 0 };
                        tx.execute(
                            "UPDATE daily_study SET
                               pomodoro_seconds = pomodoro_seconds + ?1,
                               unlimited_seconds = unlimited_seconds + ?2,
                               total_seconds = total_seconds + ?3,
                               updated_at = ?4
                             WHERE date = ?5",
                            params![pomo_delta, unlim_delta, extra, now_iso, s.date],
                        )
                        .map_err(|e| format!("Merge update daily failed: {e}"))?;
                        sessions_updated += 1;
                        touched_dates.insert(s.date);
                    }
                } else {
                    tx.execute(
                        "INSERT INTO study_sessions (date, mode, started_at, ended_at, duration_seconds) VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![s.date, clean_mode, s.started_at, s.ended_at, dur],
                    )
                    .map_err(|e| format!("Merge insert session failed: {e}"))?;
                    let pomo_delta = if clean_mode == "pomodoro" { dur } else { 0 };
                    let unlim_delta = if clean_mode == "unlimited" { dur } else { 0 };
                    tx.execute(
                        "INSERT INTO daily_study (date, pomodoro_seconds, unlimited_seconds, total_seconds, sessions_count, pomodoros_completed, updated_at)
                         VALUES (?1, ?2, ?3, ?4, 1, 0, ?5)
                         ON CONFLICT(date) DO UPDATE SET
                           pomodoro_seconds = pomodoro_seconds + excluded.pomodoro_seconds,
                           unlimited_seconds = unlimited_seconds + excluded.unlimited_seconds,
                           total_seconds = total_seconds + excluded.total_seconds,
                           sessions_count = sessions_count + 1,
                           updated_at = excluded.updated_at",
                        params![s.date, pomo_delta, unlim_delta, dur, now_iso],
                    )
                    .map_err(|e| format!("Merge upsert daily failed: {e}"))?;
                    sessions_imported += 1;
                    touched_dates.insert(s.date);
                }
            }

            for d in daily_rows {
                if d.date.is_empty() {
                    continue;
                }
                let pomo = d.pomodoro_seconds.max(0);
                let unlim = d.unlimited_seconds.max(0);
                let total = d.total_seconds.max(pomo + unlim);
                let count = d.sessions_count.max(0);
                let completed = d.pomodoros_completed.max(0);
                let local_completed: Option<i64> = tx
                    .query_row(
                        "SELECT pomodoros_completed FROM daily_study WHERE date = ?1",
                        params![d.date],
                        |r| r.get(0),
                    )
                    .optional()
                    .unwrap_or(None);

                if local_completed.is_none() && !dates_with_sessions.contains(&d.date) {
                    let upd = d.updated_at.unwrap_or_else(|| now_iso.clone());
                    tx.execute(
                        "INSERT INTO daily_study (date, pomodoro_seconds, unlimited_seconds, total_seconds, sessions_count, pomodoros_completed, updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![d.date, pomo, unlim, total, count, completed, upd],
                    )
                    .map_err(|e| format!("Merge daily row failed: {e}"))?;
                    touched_dates.insert(d.date);
                } else if let Some(l_comp) = local_completed {
                    if completed > l_comp {
                        tx.execute(
                            "UPDATE daily_study SET pomodoros_completed = ?1, updated_at = ?2 WHERE date = ?3",
                            params![completed, now_iso, d.date],
                        )
                        .map_err(|e| format!("Merge pomodoros failed: {e}"))?;
                        touched_dates.insert(d.date);
                    }
                }
            }

            days_affected = touched_dates.len();
        }

        tx.commit().map_err(|e| format!("Commit failed: {e}"))?;

        Ok(ImportResult {
            strategy: strategy.to_string(),
            days_affected,
            sessions_imported,
            sessions_updated,
        })
    }
}

pub fn read_configured_db_dir(exe_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        exe_dir.join("db-location.txt"),
        exe_dir.join("resources").join("db-location.txt"),
    ];
    for cfg in candidates {
        if !cfg.exists() {
            continue;
        }
        if let Ok(bytes) = fs::read(&cfg) {
            let text = if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
                let u16s: Vec<u16> = bytes[2..]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                String::from_utf16_lossy(&u16s)
            } else {
                String::from_utf8_lossy(&bytes).to_string()
            };
            let cleaned = text.replace('\0', "").trim().trim_matches('"').to_string();
            if !cleaned.is_empty() {
                return Some(PathBuf::from(cleaned));
            }
        }
    }
    None
}

pub fn get_app_data_dir() -> PathBuf {
    let appdata = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    appdata.join("pomo-pomo")
}

pub fn resolve_database_path(override_dir: Option<&Path>) -> PathBuf {
    if let Some(dir) = override_dir {
        return dir.join("study.db");
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            if let Some(dir) = read_configured_db_dir(exe_dir) {
                return dir.join("study.db");
            }
        }
    }
    get_app_data_dir().join("study.db")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "pomo_test_{name}_{}_{}.db",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ))
    }

    #[test]
    fn test_db_schema_progress_export_and_merge() {
        let p1 = temp_db_path("a");
        let p2 = temp_db_path("b");
        let exp = std::env::temp_dir().join(format!("pomo_exp_{}.json", std::process::id()));

        let mut db = StudyDB::open(p1.clone()).expect("open db1");
        let (sid, today) = db
            .record_progress(ProgressPayload {
                session_id: None,
                mode: "pomodoro".to_string(),
                delta_seconds: 1500,
                completed_pomodoro: true,
                started_at: Some("2026-12-29T04:00:00.000Z".to_string()),
            })
            .expect("record progress");
        assert!(sid.is_some());
        assert_eq!(today.pomodoro_seconds, 1500);
        assert_eq!(today.pomodoros_completed, 1);

        let sum = db.get_summary(14, 182);
        assert_eq!(sum.current_streak, 1);
        assert_eq!(sum.total_pomodoros, 1);
        assert_eq!(sum.daily_series.len(), 14);
        assert_eq!(sum.heatmap_series.len(), 182);

        let er = db.export_to_file(&exp).expect("export json");
        assert_eq!(er.days_count, 1);
        assert_eq!(er.sessions_count, 1);

        let mut db2 = StudyDB::open(p2.clone()).expect("open db2");
        let ir = db2.import_from_file(&exp, "merge").expect("merge json");
        assert_eq!(ir.sessions_imported, 1);
        // Re-merging same JSON must be idempotent
        let ir2 = db2.import_from_file(&exp, "merge").expect("idempotent merge");
        assert_eq!(ir2.sessions_imported, 0);
        assert_eq!(ir2.sessions_updated, 0);

        // Verify .db import (used by Google Drive Restore and Import Backup .db)
        let p3 = temp_db_path("c");
        let mut db3 = StudyDB::open(p3.clone()).expect("open db3");
        let snap = temp_db_path("snap");
        db.write_clean_sqlite_snapshot(&snap).expect("snapshot");
        let ir_db = db3.import_from_file(&snap, "replace").expect("replace db");
        assert_eq!(ir_db.sessions_imported, 1);
        assert_eq!(db3.get_summary(14, 182).total_pomodoros, 1);

        drop(db);
        drop(db2);
        drop(db3);
        let _ = fs::remove_file(&p1);
        let _ = fs::remove_file(format!("{}-wal", p1.display()));
        let _ = fs::remove_file(format!("{}-shm", p1.display()));
        let _ = fs::remove_file(&p2);
        let _ = fs::remove_file(format!("{}-wal", p2.display()));
        let _ = fs::remove_file(format!("{}-shm", p2.display()));
        let _ = fs::remove_file(format!("{}.pre-import.bak", p2.display()));
        let _ = fs::remove_file(&p3);
        let _ = fs::remove_file(format!("{}-wal", p3.display()));
        let _ = fs::remove_file(format!("{}-shm", p3.display()));
        let _ = fs::remove_file(format!("{}.pre-import.bak", p3.display()));
        let _ = fs::remove_file(&snap);
        let _ = fs::remove_file(&exp);
    }
}
