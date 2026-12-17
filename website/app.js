const PLAY_SVG = `<svg viewBox="0 0 24 24" width="11" height="11" fill="currentColor"><path d="M8 5v14l11-7z"/></svg>`
const PAUSE_SVG = `<svg viewBox="0 0 24 24" width="11" height="11" fill="currentColor"><rect x="6" y="5" width="4" height="14" rx="1"/><rect x="14" y="5" width="4" height="14" rx="1"/></svg>`
const RING_CIRC = 94.25

const capsule = document.getElementById('demo_capsule')
const playBtn = document.getElementById('demo_play_btn')
const resetBtn = document.getElementById('demo_reset_btn')
const skipBtn = document.getElementById('demo_skip_btn')
const timeEl = document.getElementById('demo_time')
const phaseEl = document.getElementById('demo_phase_label')
const cycleEl = document.getElementById('demo_cycle_label')
const todayEl = document.getElementById('demo_today_label')
const trackEl = document.getElementById('demo_track')
const barEl = document.getElementById('demo_bar')
const ringEl = document.getElementById('demo_ring_prog')
const pomoBtn = document.getElementById('demo_mode_pomo')
const flowBtn = document.getElementById('demo_mode_flow')

let state = 'focus' // 'focus' | 'break' | 'flow'
let running = true
let remainingSec = 18 * 60 + 42
let flowSec = 42 * 60 + 18

function fmtClock(sec) {
  const m = String(Math.floor(sec / 60)).padStart(2, '0')
  const s = String(sec % 60).padStart(2, '0')
  return `${m}:${s}`
}

function renderDemo() {
  playBtn.innerHTML = running ? PAUSE_SVG : PLAY_SVG
  capsule.classList.toggle('is-break', state === 'break')
  capsule.classList.toggle('is-flow', state === 'flow')
  pomoBtn.classList.toggle('active', state !== 'flow')
  flowBtn.classList.toggle('active', state === 'flow')

  document.querySelectorAll('.sim-state-btn').forEach((b) => {
    b.classList.toggle('active', b.dataset.preset === state)
  })

  if (state === 'focus') {
    skipBtn.hidden = true
    trackEl.hidden = false
    const ratio = 1 - remainingSec / (25 * 60)
    barEl.style.width = `${Math.max(5, Math.min(100, ratio * 100))}%`
    ringEl.style.strokeDashoffset = `${RING_CIRC * (1 - ratio)}`
    timeEl.textContent = fmtClock(remainingSec)
    phaseEl.textContent = running ? 'FOCUS' : 'PAUSED'
    cycleEl.textContent = '1/4'
    todayEl.textContent = '1h 25m'
  } else if (state === 'break') {
    skipBtn.hidden = false
    trackEl.hidden = false
    const ratio = remainingSec / (5 * 60)
    barEl.style.width = `${Math.max(5, Math.min(100, ratio * 100))}%`
    ringEl.style.strokeDashoffset = `${RING_CIRC * (1 - ratio)}`
    timeEl.textContent = fmtClock(remainingSec)
    phaseEl.textContent = 'BREAK'
    cycleEl.textContent = '1/4'
    todayEl.textContent = '1h 50m'
  } else {
    skipBtn.hidden = true
    trackEl.hidden = true
    timeEl.textContent = fmtClock(flowSec)
    phaseEl.textContent = running ? 'FLOW' : 'PAUSED'
    cycleEl.textContent = '∞'
    todayEl.textContent = '2h 32m'
  }
}

function applyPreset(next) {
  state = next
  running = true
  if (next === 'focus') remainingSec = 18 * 60 + 42
  else if (next === 'break') remainingSec = 2 * 60 + 54
  else flowSec = 42 * 60 + 18
  renderDemo()
}

document.querySelectorAll('.sim-state-btn').forEach((btn) => {
  btn.addEventListener('click', () => applyPreset(btn.dataset.preset))
})

pomoBtn.addEventListener('click', () => applyPreset('focus'))
flowBtn.addEventListener('click', () => applyPreset('flow'))
skipBtn.addEventListener('click', () => applyPreset('focus'))
playBtn.addEventListener('click', () => {
  running = !running
  renderDemo()
})
resetBtn.addEventListener('click', () => applyPreset(state))

setInterval(() => {
  if (!running) return
  if (state === 'flow') {
    flowSec++
  } else if (remainingSec > 0) {
    remainingSec--
  } else {
    applyPreset(state === 'focus' ? 'break' : 'focus')
    return
  }
  renderDemo()
}, 1000)

renderDemo()

// Focus Studio screenshot tabs
const SHOTS = {
  overview: { src: 'assets/preview-overview.png', alt: 'Pomo Pomo Focus Studio Overview' },
  streak: { src: 'assets/preview-streak.png', alt: 'Pomo Pomo Streak Heatmap and Quick Sync' },
  backup: { src: 'assets/preview-backup.png', alt: 'Pomo Pomo Google Drive Cloud Sync and Backup' }
}

const shotImg = document.getElementById('studio_shot_img')
document.querySelectorAll('.studio-tab').forEach((tab) => {
  tab.addEventListener('click', () => {
    const info = SHOTS[tab.dataset.shot]
    if (!info || !shotImg) return
    document.querySelectorAll('.studio-tab').forEach((t) => {
      const active = t === tab
      t.classList.toggle('active', active)
      t.setAttribute('aria-selected', active ? 'true' : 'false')
    })
    shotImg.src = info.src
    shotImg.alt = info.alt
  })
})
