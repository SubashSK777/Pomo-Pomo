const TOUR_TIME = 25 * 60
const SM_BREAK_TIME = 5 * 60
const LG_BREAK_TIME = 15 * 60
const MAX_TOUR = 4
const FLUSH_INTERVAL_SECONDS = 5
const RING_CIRCUMFERENCE = 94.25

const PLAY_ICON = `<svg viewBox="0 0 24 24" width="10" height="10" fill="currentColor" aria-hidden="true"><path d="M8 5v14l11-7z"/></svg>`
const PAUSE_ICON = `<svg viewBox="0 0 24 24" width="10" height="10" fill="currentColor" aria-hidden="true"><rect x="6" y="5" width="4" height="14" rx="1"/><rect x="14" y="5" width="4" height="14" rx="1"/></svg>`

let mode = 'pomodoro' // 'pomodoro' | 'unlimited'
let playing = false
let tickTimer = null
let lastTickMs = 0
let msAccum = 0

// Pomodoro state
let pomoPhase = 'focus' // 'focus' | 'break'
let pomoElapsed = 0
let curTour = 0

// Unlimited state
let unlimitedElapsed = 0

// Persistence state
let activeSessionId = null
let sessionStartedAt = null
let unsavedSeconds = 0
let flushInFlight = false
let dbTodaySeconds = 0
let currentStreak = 0

const widgetShell = document.getElementById('widget-shell')
const actBtn = document.getElementById('act_btn')
const resetBtn = document.getElementById('reset_btn')
const skipBreakBtn = document.getElementById('skip_break_btn')
const modePomoBtn = document.getElementById('mode_pomodoro')
const modeUnlimBtn = document.getElementById('mode_unlimited')
const statsBtn = document.getElementById('stats_btn')
const exitBtn = document.getElementById('exit_btn')
const neonTrack = document.getElementById('neon_track')
const progBar = document.getElementById('prog-bar')
const ringProg = document.getElementById('ring_prog')

function applyAppearance(appearance) {
  if (!appearance) return
  if (appearance.neonColor) {
    document.documentElement.style.setProperty('--neon-color', appearance.neonColor)
  }
  if (appearance.breakNeonColor) {
    document.documentElement.style.setProperty('--break-neon-color', appearance.breakNeonColor)
  }
}

function getBreakDuration() {
  return (curTour > 0 && curTour % MAX_TOUR === 0) ? LG_BREAK_TIME : SM_BREAK_TIME
}

function updateDisplay() {
  const liveTotal = dbTodaySeconds + unsavedSeconds
  setText('today_total', formatDurationShort(liveTotal))

  const streakBadge = document.getElementById('streak_badge')
  const displayStreak = (liveTotal > 0 && currentStreak === 0) ? 1 : currentStreak
  streakBadge.textContent = `${displayStreak}d`
  streakBadge.classList.toggle('has-streak', displayStreak > 0)

  modePomoBtn.classList.toggle('active', mode === 'pomodoro')
  modeUnlimBtn.classList.toggle('active', mode === 'unlimited')

  actBtn.innerHTML = playing ? PAUSE_ICON : PLAY_ICON
  actBtn.classList.toggle('playing', playing)
  actBtn.classList.toggle('unlimited-active', playing && mode === 'unlimited')

  const isBreak = mode === 'pomodoro' && pomoPhase === 'break'
  widgetShell.classList.toggle('is-break', isBreak)
  widgetShell.classList.toggle('is-unlimited', mode === 'unlimited')

  if (mode === 'pomodoro') {
    neonTrack.hidden = false
    skipBreakBtn.hidden = !isBreak
    skipBreakBtn.title = 'Skip rest & start next focus'
    const hasProgress = pomoElapsed > 0 || pomoPhase === 'break' || curTour > 0
    resetBtn.disabled = !hasProgress && !playing

    if (pomoPhase === 'focus') {
      const remaining = Math.max(0, TOUR_TIME - pomoElapsed)
      setText('time', formatTimer(remaining))
      setText('period_expl', playing ? 'FOCUS' : (pomoElapsed > 0 ? 'PAUSED' : 'POMO'))
      setText('period_detail', `${curTour}/${MAX_TOUR}`)
      const ratio = Math.min(1, Math.max(0, pomoElapsed / TOUR_TIME))
      progBar.classList.remove('progress-bar-break')
      progBar.style.width = `${ratio * 100}%`
      if (ringProg) {
        ringProg.style.strokeDashoffset = `${RING_CIRCUMFERENCE * (1 - ratio)}`
      }
    } else {
      const breakTotal = getBreakDuration()
      const remaining = Math.max(0, breakTotal - pomoElapsed)
      setText('time', formatTimer(remaining))
      setText('period_expl', (curTour % MAX_TOUR === 0) ? 'L.BREAK' : 'BREAK')
      setText('period_detail', `${curTour}/${MAX_TOUR}`)
      progBar.classList.add('progress-bar-break')
      const ratio = Math.max(0, 1 - pomoElapsed / breakTotal)
      progBar.style.width = `${ratio * 100}%`
      if (ringProg) {
        ringProg.style.strokeDashoffset = `${RING_CIRCUMFERENCE * (1 - ratio)}`
      }
    }
  } else {
    // No bottom progress bar or ring arc in Unlimited Flow mode
    neonTrack.hidden = true
    progBar.classList.remove('progress-bar-break')
    progBar.style.width = '0%'
    if (ringProg) {
      ringProg.style.strokeDashoffset = `${RING_CIRCUMFERENCE}`
    }
    skipBreakBtn.hidden = true
    resetBtn.disabled = unlimitedElapsed === 0 && !playing

    setText('time', formatTimer(unlimitedElapsed))
    setText('period_expl', playing ? 'FLOW' : (unlimitedElapsed > 0 ? 'PAUSED' : 'FLOW'))
    setText('period_detail', '∞')
  }
}

async function flushProgress(completedPomodoro = false, sessionEnded = false) {
  const hasSessionActivity = unsavedSeconds > 0 || completedPomodoro || (sessionEnded && Boolean(activeSessionId))
  if (!hasSessionActivity) return
  if (flushInFlight) return

  const delta = unsavedSeconds
  unsavedSeconds = 0
  flushInFlight = true

  try {
    const res = await window.pomotroAPI.recordProgress({
      sessionId: activeSessionId,
      mode,
      deltaSeconds: delta,
      completedPomodoro,
      sessionEnded,
      startedAt: sessionStartedAt
    })
    if (res) {
      if (res.sessionId) activeSessionId = res.sessionId
      if (res.today) dbTodaySeconds = Number(res.today.total_seconds) || 0
    }
  } catch (err) {
    unsavedSeconds += delta
    console.error('Failed to flush study progress:', err)
  } finally {
    flushInFlight = false
    updateDisplay()
  }
}

function flushProgressSync() {
  if (unsavedSeconds <= 0) return
  const delta = unsavedSeconds
  unsavedSeconds = 0
  try {
    window.pomotroAPI.flushSync({
      sessionId: activeSessionId,
      mode,
      deltaSeconds: delta,
      completedPomodoro: false,
      startedAt: sessionStartedAt
    })
  } catch (err) {
    console.error('Sync flush failed:', err)
  }
}

function advanceOneSecond() {
  if (mode === 'pomodoro') {
    if (pomoPhase === 'focus') {
      pomoElapsed++
      unsavedSeconds++
      if (!sessionStartedAt) {
        sessionStartedAt = new Date(Date.now() - 1000).toISOString()
      }

      if (pomoElapsed >= TOUR_TIME) {
        curTour++
        pomoPhase = 'break'
        pomoElapsed = 0
        flushProgress(true, true)
        activeSessionId = null
        sessionStartedAt = null
      } else if (unsavedSeconds >= FLUSH_INTERVAL_SECONDS) {
        flushProgress(false)
      }
    } else {
      pomoElapsed++
      const breakTotal = getBreakDuration()
      if (pomoElapsed >= breakTotal) {
        pomoPhase = 'focus'
        pomoElapsed = 0
        activeSessionId = null
        sessionStartedAt = null
      }
    }
  } else {
    unlimitedElapsed++
    unsavedSeconds++
    if (!sessionStartedAt) {
      sessionStartedAt = new Date(Date.now() - 1000).toISOString()
    }
    if (unsavedSeconds >= FLUSH_INTERVAL_SECONDS) {
      flushProgress(false)
    }
  }
}

function onTick() {
  if (!playing) return
  const now = Date.now()
  let deltaMs = now - lastTickMs
  lastTickMs = now

  if (deltaMs < 0 || deltaMs > 5000) {
    deltaMs = 0
  }

  msAccum += deltaMs
  let ticked = false
  while (msAccum >= 1000) {
    msAccum -= 1000
    advanceOneSecond()
    ticked = true
  }
  if (ticked) updateDisplay()
}

function startTimer() {
  if (playing) return
  playing = true
  lastTickMs = Date.now()
  msAccum = 0
  if (!sessionStartedAt && (mode === 'unlimited' || pomoPhase === 'focus')) {
    sessionStartedAt = new Date().toISOString()
  }
  if (!tickTimer) {
    tickTimer = setInterval(onTick, 250)
  }
  updateDisplay()
}

async function pauseTimer() {
  if (!playing) return
  playing = false
  if (tickTimer) {
    clearInterval(tickTimer)
    tickTimer = null
  }
  msAccum = 0
  await flushProgress(false, true)
  updateDisplay()
}

async function resetTimer() {
  await pauseTimer()
  activeSessionId = null
  sessionStartedAt = null

  if (mode === 'pomodoro') {
    pomoPhase = 'focus'
    pomoElapsed = 0
  } else {
    unlimitedElapsed = 0
  }
  updateDisplay()
}

async function skipPhase() {
  if (mode !== 'pomodoro') return
  if (pomoPhase === 'focus') {
    await flushProgress(false, true)
    curTour++
    pomoPhase = 'break'
    pomoElapsed = 0
    activeSessionId = null
    sessionStartedAt = null
  } else {
    pomoPhase = 'focus'
    pomoElapsed = 0
    activeSessionId = null
    sessionStartedAt = playing ? new Date().toISOString() : null
  }
  if (playing) {
    lastTickMs = Date.now()
    msAccum = 0
  }
  updateDisplay()
}

async function switchMode(nextMode) {
  if (nextMode === mode) return
  await pauseTimer()
  activeSessionId = null
  sessionStartedAt = null
  mode = nextMode
  updateDisplay()
  try {
    await window.pomotroAPI.setSetting('last_mode', mode)
  } catch (err) {
    console.error('Failed to save mode setting:', err)
  }
}

actBtn.addEventListener('click', () => {
  if (playing) {
    pauseTimer()
  } else {
    startTimer()
  }
})

resetBtn.addEventListener('click', () => {
  resetTimer()
})

skipBreakBtn.addEventListener('click', () => {
  skipPhase()
})

modePomoBtn.addEventListener('click', () => switchMode('pomodoro'))
modeUnlimBtn.addEventListener('click', () => switchMode('unlimited'))
statsBtn.addEventListener('click', () => window.pomotroAPI.toggleStatsWindow())
exitBtn.addEventListener('click', async () => {
  await pauseTimer()
  await flushProgress(false, true)
  window.pomotroAPI.quitApp()
})

window.addEventListener('beforeunload', () => {
  flushProgressSync()
})

window.pomotroAPI.onStudyDataUpdated((payload) => {
  if (payload && payload.today) {
    dbTodaySeconds = Number(payload.today.total_seconds) || 0
  }
  if (payload && typeof payload.currentStreak === 'number') {
    currentStreak = payload.currentStreak
  }
  if (payload && payload.appearance) {
    applyAppearance(payload.appearance)
  }
  updateDisplay()
})

async function initWidget() {
  try {
    const info = await window.pomotroAPI.getTodayStats()
    if (info) {
      dbTodaySeconds = Number(info.today?.total_seconds) || 0
      currentStreak = Number(info.currentStreak) || 0
      if (info.lastMode === 'unlimited' || info.lastMode === 'pomodoro') {
        mode = info.lastMode
      }
      if (info.appearance) {
        applyAppearance(info.appearance)
      }
    }
  } catch (err) {
    console.error('Failed to load initial stats:', err)
  }

  // Brief neon startup sweep in Pomodoro mode
  if (mode === 'pomodoro') {
    progBar.style.width = '100%'
    setTimeout(() => {
      progBar.style.width = '0%'
      updateDisplay()
    }, 500)
  } else {
    updateDisplay()
  }
}

initWidget()
