// Ambient 3D forward-drifting faceted ruby triangles canvas background
(() => {
  const canvas = document.getElementById('bg_triangles')
  if (!canvas) return
  const ctx = canvas.getContext('2d')
  let width = 0
  let height = 0
  let dpr = 1
  let pointerX = 0
  let pointerY = 0
  let smoothX = 0
  let smoothY = 0

  const COUNT = 110
  const triangles = []

  function spawnTriangle(randomDepth = false) {
    // Spread across normalized 3D frustum moving from far (z = 1.0) toward camera (z -> 0.08)
    const angle = Math.random() * Math.PI * 2
    const radius = 0.08 + Math.random() * 0.92
    return {
      rx: Math.cos(angle) * radius * (Math.random() * 1.15 + 0.35),
      ry: Math.sin(angle) * radius * (Math.random() * 1.15 + 0.35),
      z: randomDepth ? (0.12 + Math.random() * 0.88) : (0.90 + Math.random() * 0.14),
      speed: 0.0024 + Math.random() * 0.0022,
      baseSize: 6.5 + Math.random() * 6.5,
      rot: Math.random() * Math.PI * 2,
      spin: (Math.random() - 0.5) * 0.009
    }
  }

  function resize() {
    dpr = Math.min(window.devicePixelRatio || 1, 2)
    width = window.innerWidth
    height = window.innerHeight
    canvas.width = Math.floor(width * dpr)
    canvas.height = Math.floor(height * dpr)
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
    if (triangles.length === 0) {
      for (let i = 0; i < COUNT; i++) triangles.push(spawnTriangle(true))
    }
  }

  window.addEventListener('resize', resize)
  window.addEventListener('mousemove', (e) => {
    pointerX = (e.clientX / Math.max(1, width) - 0.5) * 44
    pointerY = (e.clientY / Math.max(1, height) - 0.5) * 44
  })

  function drawFacetedTriangle(px, py, size, angle, alpha) {
    if (alpha <= 0.01 || size <= 0.5) return

    ctx.save()
    ctx.translate(px, py)
    ctx.rotate(angle)

    const p0x = 0, p0y = -size
    const p1x = size * 0.866, p1y = size * 0.5
    const p2x = -size * 0.866, p2y = size * 0.5

    // Main translucent ruby gradient body
    const grad = ctx.createLinearGradient(p0x, p0y, p1x, p1y)
    grad.addColorStop(0, `rgba(253, 164, 175, ${alpha * 1.15})`)
    grad.addColorStop(0.55, `rgba(244, 63, 94, ${alpha * 0.78})`)
    grad.addColorStop(1, `rgba(190, 18, 60, ${alpha * 0.34})`)

    ctx.beginPath()
    ctx.moveTo(p0x, p0y)
    ctx.lineTo(p1x, p1y)
    ctx.lineTo(p2x, p2y)
    ctx.closePath()
    ctx.fillStyle = grad
    ctx.fill()

    // Left internal specular facet for smooth crystal texture
    ctx.beginPath()
    ctx.moveTo(p0x, p0y)
    ctx.lineTo(0, 0)
    ctx.lineTo(p2x, p2y)
    ctx.closePath()
    ctx.fillStyle = `rgba(255, 228, 230, ${alpha * 0.34})`
    ctx.fill()

    // Crisp hairline edge
    ctx.beginPath()
    ctx.moveTo(p0x, p0y)
    ctx.lineTo(p1x, p1y)
    ctx.lineTo(p2x, p2y)
    ctx.closePath()
    ctx.strokeStyle = `rgba(253, 164, 175, ${Math.min(0.52, alpha * 1.45)})`
    ctx.lineWidth = 0.8
    ctx.stroke()

    ctx.restore()
  }

  function step() {
    smoothX += (pointerX - smoothX) * 0.05
    smoothY += (pointerY - smoothY) * 0.05

    ctx.clearRect(0, 0, width, height)
    const cx = width * 0.5
    const cy = height * 0.44
    const spread = Math.max(width, height) * 0.55

    for (let i = 0; i < triangles.length; i++) {
      const t = triangles[i]
      t.z -= t.speed
      t.rot += t.spin

      if (t.z <= 0.08) {
        triangles[i] = spawnTriangle(false)
        continue
      }

      const proximity = 1 - t.z // 0 = far horizon, ~0.92 = foreground
      const invZ = 1 / t.z
      const px = cx + (t.rx * invZ * spread * 0.34) + smoothX * proximity
      const py = cy + (t.ry * invZ * spread * 0.34) + smoothY * proximity

      if (px < -40 || px > width + 40 || py < -40 || py > height + 40) {
        triangles[i] = spawnTriangle(false)
        continue
      }

      // Smooth fade-in from deep space and gentle scale expansion toward the viewer
      const fadeIn = Math.min(1, Math.max(0, (1 - t.z) / 0.28))
      const fadeNear = Math.min(1, Math.max(0, (t.z - 0.08) / 0.14))
      const alpha = 0.32 * fadeIn * fadeNear * (0.45 + proximity * 0.75)
      const size = t.baseSize * (0.28 + proximity * 0.95)

      drawFacetedTriangle(px, py, size, t.rot, alpha)
    }
    requestAnimationFrame(step)
  }

  resize()
  requestAnimationFrame(step)
})()

// Live GitHub Star count in top nav bar
;(async () => {
  const countEl = document.getElementById('gh_star_count')
  if (!countEl) return
  try {
    const res = await fetch('https://api.github.com/repos/SubashSK777/Pomo-Pomo')
    if (!res.ok) return
    const data = await res.json()
    if (typeof data.stargazers_count === 'number') {
      countEl.textContent = String(data.stargazers_count)
      countEl.hidden = false
    }
  } catch {}
})()

// Interactive Capsule Timer Simulator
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
  overview: { src: 'assets/preview-overview.png', alt: 'Pomo Pomo Focus Studio — Daily Clarity' },
  streak: { src: 'assets/preview-streak.png', alt: 'Pomo Pomo Focus Studio — Living Streaks' },
  backup: { src: 'assets/preview-backup.png', alt: 'Pomo Pomo Focus Studio — Cloud Continuity' }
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
