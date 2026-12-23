const TOUR_TIME = 25 * 60
const SM_BREAK_TIME = 5 * 60
const LG_BREAK_TIME = 15 * 60
const MAX_TOUR = 4
const FLUSH_INTERVAL_SECONDS = 5

let mode = 'pomodoro' // 'pomodoro' | 'unlimited'
let playing = false
let pomoPhase = 'focus' // 'focus' | 'break'
let pomoElapsed = 0
let unlimitedElapsed = 0
let curTour = 1

let unsavedSeconds = 0
let activeSessionId = null
let sessionStartedAt = null
let tickTimer = null
let lastTickMs = 0
let msAccum = 0

let soundEnabled = true
let soundPreset = 'crystal'
let soundVolume = 72

const widgetShell = document.getElementById('widget_shell')
const widgetPill = document.getElementById('widget_pill')
const playIcon = document.getElementById('play_icon')
const pauseIcon = document.getElementById('pause_icon')
const actBtn = document.getElementById('act_btn')
const resetBtn = document.getElementById('reset_btn')
const skipBreakBtn = document.getElementById('skip_break_btn')
const modePomoBtn = document.getElementById('mode_pomo')
const modeUnlimBtn = document.getElementById('mode_unlimited')
const statsBtn = document.getElementById('stats_btn')
const exitBtn = document.getElementById('exit_btn')
const neonTrack = document.getElementById('neon_track')
const progBar = document.getElementById('prog_bar')
const stateBadge = document.getElementById('state_badge')

function setText(id, txt) {
  const el = document.getElementById(id)
  if (el) el.textContent = txt
}

function formatTimer(totalSec) {
  const sec = Math.max(0, Math.floor(totalSec))
  const hours = Math.floor(sec / 3600)
  const mins = Math.floor((sec % 3600) / 60)
  const rem = sec % 60
  if (hours > 0) {
    return `${String(hours).padStart(2, '0')}:${String(mins).padStart(2, '0')}:${String(rem).padStart(2, '0')}`
  }
  return `${String(mins).padStart(2, '0')}:${String(rem).padStart(2, '0')}`
}

function hexToRgbValues(hex) {
  const clean = String(hex || '').replace('#', '').trim()
  if (clean.length === 3) {
    const r = parseInt(clean[0] + clean[0], 16)
    const g = parseInt(clean[1] + clean[1], 16)
    const b = parseInt(clean[2] + clean[2], 16)
    if (Number.isFinite(r) && Number.isFinite(g) && Number.isFinite(b)) return [r, g, b]
  }
  if (clean.length === 6) {
    const r = parseInt(clean.slice(0, 2), 16)
    const g = parseInt(clean.slice(2, 4), 16)
    const b = parseInt(clean.slice(4, 6), 16)
    if (Number.isFinite(r) && Number.isFinite(g) && Number.isFinite(b)) return [r, g, b]
  }
  return [244, 63, 94]
}

function getContrastInk(rgb) {
  const luma = (0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]) / 255
  return luma > 0.68 ? '#18181b' : '#ffffff'
}

function applyAppearance(appearance) {
  if (!appearance) return
  if (appearance.neonColor) {
    const rgb = hexToRgbValues(appearance.neonColor)
    document.documentElement.style.setProperty('--neon-color', appearance.neonColor)
    document.documentElement.style.setProperty('--neon-rgb', rgb.join(', '))
    document.documentElement.style.setProperty('--focus-ink', getContrastInk(rgb))
  }
  if (appearance.breakNeonColor) {
    const rgb = hexToRgbValues(appearance.breakNeonColor)
    document.documentElement.style.setProperty('--break-neon-color', appearance.breakNeonColor)
    document.documentElement.style.setProperty('--break-rgb', rgb.join(', '))
    document.documentElement.style.setProperty('--break-ink', getContrastInk(rgb))
  }
  if (appearance.flowNeonColor) {
    const rgb = hexToRgbValues(appearance.flowNeonColor)
    document.documentElement.style.setProperty('--flow-color', appearance.flowNeonColor)
    document.documentElement.style.setProperty('--flow-rgb', rgb.join(', '))
    document.documentElement.style.setProperty('--flow-ink', getContrastInk(rgb))
  }
  if (typeof appearance.soundEnabled === 'boolean') {
    soundEnabled = appearance.soundEnabled
  }
  if (appearance.soundPreset) {
    soundPreset = appearance.soundPreset
  }
  if (typeof appearance.soundVolume === 'number') {
    soundVolume = appearance.soundVolume
  }
}

function playEndChime(phase) {
  if (!soundEnabled || !window.PomoSound) return
  try {
    window.PomoSound.playTimerEnd(soundPreset, soundVolume, phase)
  } catch (err) {
    console.error('Failed to play timer end sound:', err)
  }
}

function updateDisplay() {
  modePomoBtn.classList.toggle('active', mode === 'pomodoro')
  modeUnlimBtn.classList.toggle('active', mode === 'unlimited')

  const isBreak = mode === 'pomodoro' && pomoPhase === 'break'
  const isFlow = mode === 'unlimited'

  widgetShell.classList.toggle('is-break', isBreak)
  widgetShell.classList.toggle('is-unlimited', isFlow)
  widgetShell.classList.toggle('is-playing', playing)

  if (mode === 'pomodoro') {
    neonTrack.hidden = false
    skipBreakBtn.hidden = !isBreak

    if (!isBreak) {
      const remaining = Math.max(0, TOUR_TIME - pomoElapsed)
      setText('time', formatTimer(remaining))
      stateBadge.textContent = 'FOCUS'
      actBtn.title = playing ? 'Pause Focus' : 'Start Focus'

      const pct = Math.min(100, Math.max(0, (pomoElapsed / TOUR_TIME) * 100))
      progBar.style.width = `${pct.toFixed(2)}%`
    } else {
      const breakTotal = (curTour % MAX_TOUR === 0) ? LG_BREAK_TIME : SM_BREAK_TIME
      const remaining = Math.max(0, breakTotal - pomoElapsed)
      setText('time', formatTimer(remaining))
      stateBadge.textContent = 'RELAX'
      actBtn.title = playing ? 'Pause Relax' : 'Start Relax'

      const pct = Math.min(100, Math.max(0, (pomoElapsed / breakTotal) * 100))
      progBar.style.width = `${pct.toFixed(2)}%`
    }
  } else {
    neonTrack.hidden = true
    skipBreakBtn.hidden = true
    progBar.style.width = '0%'

    setText('time', formatTimer(unlimitedElapsed))
    stateBadge.textContent = 'FLOW'
    actBtn.title = playing ? 'Pause Flow' : 'Start Flow'
  }
}

function buildPayload(completedPomodoro, sessionEnded) {
  return {
    deltaSeconds: unsavedSeconds,
    mode,
    sessionId: activeSessionId,
    startedAt: sessionStartedAt,
    endedAt: new Date().toISOString(),
    completedPomodoro: Boolean(completedPomodoro),
    sessionEnded: Boolean(sessionEnded)
  }
}

async function flushProgress(completedPomodoro = false, sessionEnded = false) {
  if (unsavedSeconds <= 0 && !completedPomodoro && !sessionEnded) return
  if (mode === 'pomodoro' && pomoPhase === 'break' && !completedPomodoro) return

  const payload = buildPayload(completedPomodoro, sessionEnded)
  unsavedSeconds = 0

  try {
    const res = await window.pomotroAPI.recordProgress(payload)
    if (res && res.sessionId && !activeSessionId) {
      activeSessionId = res.sessionId
    }
  } catch (err) {
    console.error('Failed to record progress:', err)
  }
}

function flushProgressSync() {
  if (unsavedSeconds <= 0) return
  if (mode === 'pomodoro' && pomoPhase === 'break') return

  const payload = buildPayload(false, true)
  unsavedSeconds = 0
  try {
    window.pomotroAPI.flushSync(payload)
  } catch (err) {
    console.error('Sync flush failed:', err)
  }
}

function advanceOneSecond() {
  if (mode === 'pomodoro') {
    if (pomoPhase === 'focus') {
      pomoElapsed++
      unsavedSeconds++

      if (pomoElapsed >= TOUR_TIME) {
        playEndChime('focus')
        curTour++
        pomoPhase = 'break'
        pomoElapsed = 0
        flushProgress(true, true)
        activeSessionId = null
        sessionStartedAt = null
      } else if (unsavedSeconds >= FLUSH_INTERVAL_SECONDS) {
        flushProgress(false, false)
      }
    } else {
      const breakTotal = (curTour % MAX_TOUR === 0) ? LG_BREAK_TIME : SM_BREAK_TIME
      pomoElapsed++
      if (pomoElapsed >= breakTotal) {
        playEndChime('break')
        pomoPhase = 'focus'
        pomoElapsed = 0
        activeSessionId = null
        sessionStartedAt = new Date().toISOString()
      }
    }
  } else {
    unlimitedElapsed++
    unsavedSeconds++
    if (unsavedSeconds >= FLUSH_INTERVAL_SECONDS) {
      flushProgress(false, false)
    }
  }
}

function onTick() {
  if (!playing) return
  const now = Date.now()
  const dt = now - lastTickMs
  lastTickMs = now

  msAccum += dt
  let changed = false
  while (msAccum >= 1000) {
    msAccum -= 1000
    advanceOneSecond()
    changed = true
  }

  if (changed) {
    updateDisplay()
  }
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
  updateDisplay()
  await flushProgress(false, true)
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
  if (mode !== 'pomodoro' || pomoPhase !== 'break') return
  pomoPhase = 'focus'
  pomoElapsed = 0
  activeSessionId = null
  sessionStartedAt = playing ? new Date().toISOString() : null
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

// Smooth Detached Hover Reveal + Windows Cursor Guard
let hoverGuardTimer = null

function setHovered(active) {
  widgetShell.classList.toggle('is-hovered', active)
  if (active) {
    if (!hoverGuardTimer) {
      hoverGuardTimer = setInterval(async () => {
        if (isDragging) return
        try {
          const inside = await window.pomotroAPI.isCursorInsideWidget()
          if (!inside) setHovered(false)
        } catch {
          setHovered(false)
        }
      }, 140)
    }
  } else if (hoverGuardTimer) {
    clearInterval(hoverGuardTimer)
    hoverGuardTimer = null
  }
}

widgetShell.addEventListener('mouseenter', () => setHovered(true))
widgetShell.addEventListener('mouseleave', () => {
  if (!isDragging) setHovered(false)
})
window.addEventListener('blur', () => {
  if (!isDragging) setHovered(false)
})

// Smooth Main-Process Cursor Dragging (zero DPI twitching, keeps hover active)
let isDragging = false

widgetPill.addEventListener('pointerdown', (e) => {
  if (e.button !== 0) return
  if (e.target.closest('button') || e.target.closest('.mode-switch')) return

  isDragging = true
  widgetShell.classList.add('is-dragging')
  try {
    widgetPill.setPointerCapture(e.pointerId)
  } catch {
    // Ignore pointer capture errors
  }
  window.pomotroAPI.startWidgetDrag()
})

function endDrag(e) {
  if (!isDragging) return
  isDragging = false
  widgetShell.classList.remove('is-dragging')
  if (e && e.pointerId !== undefined) {
    try {
      if (widgetPill.hasPointerCapture(e.pointerId)) {
        widgetPill.releasePointerCapture(e.pointerId)
      }
    } catch {
      // Ignore release errors
    }
  }
  window.pomotroAPI.endWidgetDrag()
}

widgetPill.addEventListener('pointerup', endDrag)
widgetPill.addEventListener('pointercancel', endDrag)
widgetPill.addEventListener('lostpointercapture', endDrag)
window.addEventListener('blur', () => endDrag())

// Control Listeners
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
statsBtn.addEventListener('click', () => window.pomotroAPI.openStatsWindow())
exitBtn.addEventListener('click', async () => {
  await pauseTimer()
  await flushProgress(false, true)
  window.pomotroAPI.quitApp()
})

window.addEventListener('beforeunload', () => {
  flushProgressSync()
})

window.pomotroAPI.onStudyDataUpdated((payload) => {
  if (payload && payload.appearance) {
    applyAppearance(payload.appearance)
  }
  if (payload && payload.activeTask) {
    widgetPill.title = payload.activeTask.title ? `Focusing on: ${payload.activeTask.title}` : ''
  }
  updateDisplay()
})

async function initWidget() {
  try {
    const info = await window.pomotroAPI.getTodayStats()
    if (info) {
      if (info.lastMode === 'unlimited' || info.lastMode === 'pomodoro') {
        mode = info.lastMode
      }
      if (info.appearance) {
        applyAppearance(info.appearance)
      }
      if (info.activeTask && info.activeTask.title) {
        widgetPill.title = `Focusing on: ${info.activeTask.title}`
      }
    }
  } catch (err) {
    console.error('Failed to load initial widget settings:', err)
  }

  // Subtle startup edge sweep in Pomodoro mode
  if (mode === 'pomodoro') {
    progBar.style.width = '100%'
    setTimeout(() => {
      progBar.style.width = '0%'
      updateDisplay()
    }, 450)
  } else {
    updateDisplay()
  }
}

initWidget()
