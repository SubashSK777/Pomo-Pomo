const fs = require('fs')
const path = require('path')
const initSqlJs = require('sql.js')

function formatLocalDate(date = new Date()) {
  const y = date.getFullYear()
  const m = String(date.getMonth() + 1).padStart(2, '0')
  const d = String(date.getDate()).padStart(2, '0')
  return `${y}-${m}-${d}`
}

function addDays(dateStr, deltaDays) {
  const [y, m, d] = dateStr.split('-').map(Number)
  const dt = new Date(y, m - 1, d)
  dt.setDate(dt.getDate() + deltaDays)
  return formatLocalDate(dt)
}

class StudyDB {
  constructor(dbPath) {
    this.dbPath = dbPath
    this.db = null
    this.SQL = null
  }

  async init() {
    const dir = path.dirname(this.dbPath)
    if (!fs.existsSync(dir)) {
      fs.mkdirSync(dir, { recursive: true })
    }

    const SQL = await initSqlJs({
      locateFile: (file) => path.join(__dirname, 'node_modules', 'sql.js', 'dist', file)
    })
    this.SQL = SQL

    if (fs.existsSync(this.dbPath)) {
      const fileBuffer = fs.readFileSync(this.dbPath)
      this.db = new SQL.Database(fileBuffer)
    } else {
      this.db = new SQL.Database()
    }

    this.db.run(`
      CREATE TABLE IF NOT EXISTS daily_study (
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
      );
    `)

    this._ensureSetting('daily_goal_minutes', '120')
    this._ensureSetting('last_mode', 'pomodoro')
    this._ensureSetting('neon_color', '#f43f5e')
    this._ensureSetting('break_neon_color', '#22c55e')
    this._ensureSetting('flow_neon_color', '#facc15')
    this._ensureSetting('theme_accent', '#f43f5e')
    this._ensureSetting('sound_enabled', 'true')
    this._ensureSetting('sound_preset', 'crystal')
    this._ensureSetting('sound_volume', '72')
    this._ensureSetting('active_task_list_id', '@default')
    this._ensureSetting('active_task_id', '')
    this._ensureSetting('active_task_title', '')
    this.save()
  }

  _ensureSetting(key, defaultValue) {
    const stmt = this.db.prepare('SELECT value FROM settings WHERE key = ?')
    stmt.bind([key])
    const exists = stmt.step()
    stmt.free()
    if (!exists) {
      this.db.run('INSERT INTO settings (key, value) VALUES (?, ?)', [key, String(defaultValue)])
    }
  }

  getSetting(key, fallback = null) {
    const stmt = this.db.prepare('SELECT value FROM settings WHERE key = ?')
    stmt.bind([key])
    let val = fallback
    if (stmt.step()) {
      val = stmt.getAsObject().value
    }
    stmt.free()
    return val
  }

  setSetting(key, value) {
    this.db.run(
      'INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value',
      [key, String(value)]
    )
    this.save()
  }

  save() {
    if (!this.db) return
    const data = this.db.export()
    const buffer = Buffer.from(data)
    const tmpPath = `${this.dbPath}.tmp`
    fs.writeFileSync(tmpPath, buffer)
    fs.renameSync(tmpPath, this.dbPath)
  }

  _queryOne(sql, params = []) {
    const stmt = this.db.prepare(sql)
    stmt.bind(params)
    const row = stmt.step() ? stmt.getAsObject() : null
    stmt.free()
    return row
  }

  _queryAll(sql, params = []) {
    const stmt = this.db.prepare(sql)
    stmt.bind(params)
    const rows = []
    while (stmt.step()) {
      rows.push(stmt.getAsObject())
    }
    stmt.free()
    return rows
  }

  recordProgress({ sessionId = null, mode = 'pomodoro', deltaSeconds = 0, completedPomodoro = false, startedAt = null }) {
    const cleanDelta = Math.max(0, Math.floor(Number(deltaSeconds) || 0))
    const cleanMode = mode === 'unlimited' ? 'unlimited' : 'pomodoro'
    const now = new Date()
    const nowIso = now.toISOString()
    const today = formatLocalDate(now)

    let activeSessionId = sessionId ? Number(sessionId) : null

    if (cleanDelta > 0 || completedPomodoro) {
      const pomoDelta = cleanMode === 'pomodoro' ? cleanDelta : 0
      const unlimDelta = cleanMode === 'unlimited' ? cleanDelta : 0
      const pomoCompletedDelta = completedPomodoro ? 1 : 0

      let newSessionCreated = false
      if (cleanDelta > 0) {
        if (activeSessionId) {
          const existing = this._queryOne('SELECT id, date, mode FROM study_sessions WHERE id = ?', [activeSessionId])
          if (existing && existing.date === today && existing.mode === cleanMode) {
            this.db.run(
              'UPDATE study_sessions SET duration_seconds = duration_seconds + ?, ended_at = ? WHERE id = ?',
              [cleanDelta, nowIso, activeSessionId]
            )
          } else {
            activeSessionId = null
          }
        }

        if (!activeSessionId) {
          const startIso = startedAt || new Date(now.getTime() - cleanDelta * 1000).toISOString()
          this.db.run(
            'INSERT INTO study_sessions (date, mode, started_at, ended_at, duration_seconds) VALUES (?, ?, ?, ?, ?)',
            [today, cleanMode, startIso, nowIso, cleanDelta]
          )
          const inserted = this._queryOne('SELECT last_insert_rowid() AS id')
          activeSessionId = inserted ? inserted.id : null
          newSessionCreated = true
        }
      }

      const sessionInc = newSessionCreated ? 1 : 0
      this.db.run(
        `INSERT INTO daily_study (date, pomodoro_seconds, unlimited_seconds, total_seconds, sessions_count, pomodoros_completed, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(date) DO UPDATE SET
           pomodoro_seconds = pomodoro_seconds + excluded.pomodoro_seconds,
           unlimited_seconds = unlimited_seconds + excluded.unlimited_seconds,
           total_seconds = total_seconds + excluded.total_seconds,
           sessions_count = sessions_count + excluded.sessions_count,
           pomodoros_completed = pomodoros_completed + excluded.pomodoros_completed,
           updated_at = excluded.updated_at`,
        [today, pomoDelta, unlimDelta, cleanDelta, sessionInc, pomoCompletedDelta, nowIso]
      )

      this.save()
    }

    const todayRow = this.getTodayStats()
    return {
      sessionId: activeSessionId,
      today: todayRow
    }
  }

  getTodayStats() {
    const today = formatLocalDate(new Date())
    const row = this._queryOne('SELECT * FROM daily_study WHERE date = ?', [today])
    return row || {
      date: today,
      pomodoro_seconds: 0,
      unlimited_seconds: 0,
      total_seconds: 0,
      sessions_count: 0,
      pomodoros_completed: 0,
      updated_at: null
    }
  }

  computeStreaks(allRows, todayStr) {
    const activeDates = new Set(
      allRows.filter((r) => Number(r.total_seconds) > 0).map((r) => r.date)
    )

    // Current streak: consecutive active days up to today (or yesterday if today hasn't started yet)
    let currentStreak = 0
    let cursor = activeDates.has(todayStr) ? todayStr : addDays(todayStr, -1)
    while (activeDates.has(cursor)) {
      currentStreak++
      cursor = addDays(cursor, -1)
    }

    // Longest streak across all recorded dates
    const sortedDates = Array.from(activeDates).sort()
    let longestStreak = 0
    let run = 0
    let prevDate = null
    for (const d of sortedDates) {
      if (prevDate && addDays(prevDate, 1) === d) {
        run++
      } else {
        run = 1
      }
      if (run > longestStreak) longestStreak = run
      prevDate = d
    }

    return { currentStreak, longestStreak }
  }

  getSummary(days = 14, heatmapDays = 182) {
    const windowDays = Math.max(7, Math.min(90, Number(days) || 14))
    const cleanHeatmapDays = Math.max(84, Math.min(735, Number(heatmapDays) || 182))
    const today = formatLocalDate(new Date())
    const allRows = this._queryAll('SELECT * FROM daily_study ORDER BY date ASC')
    const byDate = new Map(allRows.map((r) => [r.date, r]))

    const todayStats = byDate.get(today) || {
      date: today,
      pomodoro_seconds: 0,
      unlimited_seconds: 0,
      total_seconds: 0,
      sessions_count: 0,
      pomodoros_completed: 0,
      updated_at: null
    }

    const { currentStreak, longestStreak } = this.computeStreaks(allRows, today)

    const dailySeries = []
    for (let i = windowDays - 1; i >= 0; i--) {
      const d = addDays(today, -i)
      const r = byDate.get(d)
      dailySeries.push({
        date: d,
        pomodoro_seconds: r ? Number(r.pomodoro_seconds) : 0,
        unlimited_seconds: r ? Number(r.unlimited_seconds) : 0,
        total_seconds: r ? Number(r.total_seconds) : 0,
        sessions_count: r ? Number(r.sessions_count) : 0,
        pomodoros_completed: r ? Number(r.pomodoros_completed) : 0
      })
    }

    const heatmapSeries = []
    for (let i = cleanHeatmapDays - 1; i >= 0; i--) {
      const d = addDays(today, -i)
      const r = byDate.get(d)
      heatmapSeries.push({
        date: d,
        total_seconds: r ? Number(r.total_seconds) : 0,
        pomodoro_seconds: r ? Number(r.pomodoro_seconds) : 0,
        unlimited_seconds: r ? Number(r.unlimited_seconds) : 0
      })
    }

    // Last 7 days total
    let weekSeconds = 0
    for (let i = 6; i >= 0; i--) {
      const d = addDays(today, -i)
      const r = byDate.get(d)
      if (r) weekSeconds += Number(r.total_seconds)
    }

    let totalAllTimeSeconds = 0
    let totalPomodoros = 0
    let totalDaysStudied = 0
    for (const r of allRows) {
      const tot = Number(r.total_seconds)
      totalAllTimeSeconds += tot
      totalPomodoros += Number(r.pomodoros_completed || 0)
      if (tot > 0) totalDaysStudied++
    }

    const dailyGoalMinutes = Number(this.getSetting('daily_goal_minutes', '120')) || 120
    const lastMode = this.getSetting('last_mode', 'pomodoro')
    const appearance = {
      neonColor: this.getSetting('neon_color', '#f43f5e'),
      breakNeonColor: this.getSetting('break_neon_color', '#22c55e'),
      flowNeonColor: this.getSetting('flow_neon_color', '#facc15'),
      themeAccent: this.getSetting('theme_accent', '#f43f5e'),
      soundEnabled: this.getSetting('sound_enabled', 'true') !== 'false',
      soundPreset: this.getSetting('sound_preset', 'crystal'),
      soundVolume: Math.max(0, Math.min(100, Number(this.getSetting('sound_volume', '72')) || 72))
    }

    const activeTask = {
      listId: this.getSetting('active_task_list_id', '@default'),
      id: this.getSetting('active_task_id', ''),
      title: this.getSetting('active_task_title', '')
    }

    const recentSessions = this._queryAll(
      'SELECT id, date, mode, started_at, ended_at, duration_seconds FROM study_sessions ORDER BY id DESC LIMIT 30'
    )

    return {
      dbPath: this.dbPath,
      today: todayStats,
      currentStreak,
      longestStreak,
      weekSeconds,
      totalAllTimeSeconds,
      totalPomodoros,
      totalDaysStudied,
      dailyGoalMinutes,
      lastMode,
      appearance,
      activeTask,
      dailySeries,
      heatmapSeries,
      recentSessions
    }
  }

  exportToFile(filePath) {
    this.save()
    const dailyRows = this._queryAll('SELECT * FROM daily_study ORDER BY date ASC')
    const sessionRows = this._queryAll('SELECT date, mode, started_at, ended_at, duration_seconds FROM study_sessions ORDER BY id ASC')
    const settingsRows = this._queryAll('SELECT key, value FROM settings')

    if (filePath.toLowerCase().endsWith('.db')) {
      fs.copyFileSync(this.dbPath, filePath)
    } else {
      const payload = {
        app: 'pomo-pomo',
        version: 1,
        exportedAt: new Date().toISOString(),
        settings: Object.fromEntries(settingsRows.map((r) => [r.key, r.value])),
        daily_study: dailyRows,
        study_sessions: sessionRows
      }
      fs.writeFileSync(filePath, JSON.stringify(payload, null, 2), 'utf8')
    }

    return {
      filePath,
      daysCount: dailyRows.length,
      sessionsCount: sessionRows.length
    }
  }

  _readExternalData(filePath) {
    if (!fs.existsSync(filePath)) {
      throw new Error('Selected file does not exist.')
    }

    if (filePath.toLowerCase().endsWith('.db')) {
      const buf = fs.readFileSync(filePath)
      const extDb = new this.SQL.Database(buf)
      try {
        const readAll = (sql) => {
          const stmt = extDb.prepare(sql)
          const rows = []
          while (stmt.step()) rows.push(stmt.getAsObject())
          stmt.free()
          return rows
        }
        const tables = new Set(
          readAll("SELECT name FROM sqlite_master WHERE type='table'").map((r) => r.name)
        )
        if (!tables.has('daily_study') || !tables.has('study_sessions')) {
          throw new Error('SQLite file is missing Pomotro daily_study / study_sessions tables.')
        }
        const daily_study = readAll('SELECT * FROM daily_study ORDER BY date ASC')
        const study_sessions = readAll('SELECT date, mode, started_at, ended_at, duration_seconds FROM study_sessions ORDER BY id ASC')
        const settings = tables.has('settings')
          ? Object.fromEntries(readAll('SELECT key, value FROM settings').map((r) => [r.key, r.value]))
          : {}
        return { daily_study, study_sessions, settings }
      } finally {
        extDb.close()
      }
    }

    const raw = fs.readFileSync(filePath, 'utf8')
    const parsed = JSON.parse(raw)
    if (!parsed || !Array.isArray(parsed.daily_study) || !Array.isArray(parsed.study_sessions)) {
      throw new Error('JSON file is not a valid Pomotro study export.')
    }
    return {
      daily_study: parsed.daily_study,
      study_sessions: parsed.study_sessions,
      settings: parsed.settings && typeof parsed.settings === 'object' ? parsed.settings : {}
    }
  }

  importFromFile(filePath, strategy = 'merge') {
    const imported = this._readExternalData(filePath)

    if (fs.existsSync(this.dbPath)) {
      fs.copyFileSync(this.dbPath, `${this.dbPath}.pre-import.bak`)
    }

    let sessionsImported = 0
    let sessionsUpdated = 0
    let daysAffected = 0
    const nowIso = new Date().toISOString()

    if (strategy === 'replace') {
      this.db.run('DELETE FROM study_sessions')
      this.db.run('DELETE FROM daily_study')

      for (const s of imported.study_sessions) {
        const cleanMode = s.mode === 'unlimited' ? 'unlimited' : 'pomodoro'
        const dur = Math.max(0, Math.floor(Number(s.duration_seconds) || 0))
        if (!s.date || !s.started_at || !s.ended_at) continue
        this.db.run(
          'INSERT INTO study_sessions (date, mode, started_at, ended_at, duration_seconds) VALUES (?, ?, ?, ?, ?)',
          [String(s.date), cleanMode, String(s.started_at), String(s.ended_at), dur]
        )
        sessionsImported++
      }

      for (const d of imported.daily_study) {
        if (!d.date) continue
        const pomo = Math.max(0, Math.floor(Number(d.pomodoro_seconds) || 0))
        const unlim = Math.max(0, Math.floor(Number(d.unlimited_seconds) || 0))
        const total = Math.max(pomo + unlim, Math.floor(Number(d.total_seconds) || 0))
        const count = Math.max(0, Math.floor(Number(d.sessions_count) || 0))
        const completed = Math.max(0, Math.floor(Number(d.pomodoros_completed) || 0))
        this.db.run(
          `INSERT INTO daily_study (date, pomodoro_seconds, unlimited_seconds, total_seconds, sessions_count, pomodoros_completed, updated_at)
           VALUES (?, ?, ?, ?, ?, ?, ?)`,
          [String(d.date), pomo, unlim, total, count, completed, d.updated_at || nowIso]
        )
        daysAffected++
      }

      for (const [k, v] of Object.entries(imported.settings)) {
        this.db.run(
          'INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value',
          [String(k), String(v)]
        )
      }
    } else {
      // Idempotent merge: deduplicate sessions by (date, mode, started_at)
      const touchedDates = new Set()
      const datesWithImportedSessions = new Set()

      for (const s of imported.study_sessions) {
        if (!s.date || !s.started_at || !s.ended_at) continue
        const cleanDate = String(s.date)
        const cleanMode = s.mode === 'unlimited' ? 'unlimited' : 'pomodoro'
        const dur = Math.max(0, Math.floor(Number(s.duration_seconds) || 0))
        datesWithImportedSessions.add(cleanDate)

        const existing = this._queryOne(
          'SELECT id, duration_seconds FROM study_sessions WHERE date = ? AND mode = ? AND started_at = ?',
          [cleanDate, cleanMode, String(s.started_at)]
        )

        if (!existing) {
          this.db.run(
            'INSERT INTO study_sessions (date, mode, started_at, ended_at, duration_seconds) VALUES (?, ?, ?, ?, ?)',
            [cleanDate, cleanMode, String(s.started_at), String(s.ended_at), dur]
          )
          const pomoDelta = cleanMode === 'pomodoro' ? dur : 0
          const unlimDelta = cleanMode === 'unlimited' ? dur : 0
          this.db.run(
            `INSERT INTO daily_study (date, pomodoro_seconds, unlimited_seconds, total_seconds, sessions_count, pomodoros_completed, updated_at)
             VALUES (?, ?, ?, ?, 1, 0, ?)
             ON CONFLICT(date) DO UPDATE SET
               pomodoro_seconds = pomodoro_seconds + excluded.pomodoro_seconds,
               unlimited_seconds = unlimited_seconds + excluded.unlimited_seconds,
               total_seconds = total_seconds + excluded.total_seconds,
               sessions_count = sessions_count + 1,
               updated_at = excluded.updated_at`,
            [cleanDate, pomoDelta, unlimDelta, dur, nowIso]
          )
          sessionsImported++
          touchedDates.add(cleanDate)
        } else if (dur > Number(existing.duration_seconds || 0)) {
          const extra = dur - Number(existing.duration_seconds || 0)
          this.db.run(
            'UPDATE study_sessions SET duration_seconds = ?, ended_at = ? WHERE id = ?',
            [dur, String(s.ended_at), existing.id]
          )
          const pomoDelta = cleanMode === 'pomodoro' ? extra : 0
          const unlimDelta = cleanMode === 'unlimited' ? extra : 0
          this.db.run(
            `UPDATE daily_study SET
               pomodoro_seconds = pomodoro_seconds + ?,
               unlimited_seconds = unlimited_seconds + ?,
               total_seconds = total_seconds + ?,
               updated_at = ?
             WHERE date = ?`,
            [pomoDelta, unlimDelta, extra, nowIso, cleanDate]
          )
          sessionsUpdated++
          touchedDates.add(cleanDate)
        }
      }

      // Import daily_study rows for dates that had no individual session rows, and preserve higher pomodoros_completed
      for (const d of imported.daily_study) {
        if (!d.date) continue
        const cleanDate = String(d.date)
        const pomo = Math.max(0, Math.floor(Number(d.pomodoro_seconds) || 0))
        const unlim = Math.max(0, Math.floor(Number(d.unlimited_seconds) || 0))
        const total = Math.max(pomo + unlim, Math.floor(Number(d.total_seconds) || 0))
        const count = Math.max(0, Math.floor(Number(d.sessions_count) || 0))
        const completed = Math.max(0, Math.floor(Number(d.pomodoros_completed) || 0))

        const localDay = this._queryOne('SELECT * FROM daily_study WHERE date = ?', [cleanDate])
        if (!localDay && !datesWithImportedSessions.has(cleanDate)) {
          this.db.run(
            `INSERT INTO daily_study (date, pomodoro_seconds, unlimited_seconds, total_seconds, sessions_count, pomodoros_completed, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)`,
            [cleanDate, pomo, unlim, total, count, completed, d.updated_at || nowIso]
          )
          touchedDates.add(cleanDate)
        } else if (localDay && completed > Number(localDay.pomodoros_completed || 0)) {
          this.db.run(
            'UPDATE daily_study SET pomodoros_completed = ?, updated_at = ? WHERE date = ?',
            [completed, nowIso, cleanDate]
          )
          touchedDates.add(cleanDate)
        }
      }

      daysAffected = touchedDates.size
    }

    this.save()
    return {
      strategy,
      daysAffected,
      sessionsImported,
      sessionsUpdated
    }
  }
}

module.exports = { StudyDB, formatLocalDate }
