let selectedDays = 14
let currentSummary = null
let chartBars = []
let hoveredBarIndex = -1
let currentActiveTask = { listId: '@default', id: '', title: '' }
let latestDriveStatus = null
let tasksLoadedOnce = false
let selectedTaskListId = '@default'

function rgba(rgb, alpha) {
  return `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, ${alpha})`
}

const THEME_BAR_PAIRS = {
  '#38bdf8': {
    pomo: { top: '#38bdf8', bot: '#0369a1', border: '#7dd3fc' },
    unlim: { top: '#f5f5f4', bot: '#78716c', border: '#ffffff' }
  },
  '#f43f5e': {
    pomo: { top: '#fb7185', bot: '#be123c', border: '#fda4af' },
    unlim: { top: '#f1f5f9', bot: '#64748b', border: '#ffffff' }
  },
  '#a855f7': {
    pomo: { top: '#c084fc', bot: '#7e22ce', border: '#e9d5ff' },
    unlim: { top: '#f1f5f9', bot: '#64748b', border: '#ffffff' }
  },
  '#22c55e': {
    pomo: { top: '#4ade80', bot: '#15803d', border: '#86efac' },
    unlim: { top: '#e2e8f0', bot: '#64748b', border: '#f8fafc' }
  },
  '#f59e0b': {
    pomo: { top: '#fbbf24', bot: '#b45309', border: '#fde68a' },
    unlim: { top: '#cbd5e1', bot: '#475569', border: '#f1f5f9' }
  }
}

function hexToRgb(hex) {
  const clean = String(hex || '').replace('#', '').trim()
  if (clean.length === 3) {
    return {
      r: parseInt(clean[0] + clean[0], 16) || 56,
      g: parseInt(clean[1] + clean[1], 16) || 189,
      b: parseInt(clean[2] + clean[2], 16) || 248
    }
  }
  if (clean.length === 6) {
    return {
      r: parseInt(clean.slice(0, 2), 16) || 56,
      g: parseInt(clean.slice(2, 4), 16) || 189,
      b: parseInt(clean.slice(4, 6), 16) || 248
    }
  }
  return { r: 56, g: 189, b: 248 }
}

function mixRgb(a, b, t) {
  return {
    r: Math.round(a.r + (b.r - a.r) * t),
    g: Math.round(a.g + (b.g - a.g) * t),
    b: Math.round(a.b + (b.b - a.b) * t)
  }
}

function rgbToHex(c) {
  const h = (n) => Math.max(0, Math.min(255, Math.round(n))).toString(16).padStart(2, '0')
  return `#${h(c.r)}${h(c.g)}${h(c.b)}`
}

function getBarPalette(accentHex) {
  const key = String(accentHex || '#f43f5e').trim().toLowerCase()
  const preset = THEME_BAR_PAIRS[key]
  if (preset) {
    return {
      pomo: {
        topHex: preset.pomo.top,
        botHex: preset.pomo.bot,
        borderHex: preset.pomo.border,
        top: hexToRgb(preset.pomo.top),
        bottom: hexToRgb(preset.pomo.bot),
        border: hexToRgb(preset.pomo.border)
      },
      unlim: {
        topHex: preset.unlim.top,
        botHex: preset.unlim.bot,
        borderHex: preset.unlim.border,
        top: hexToRgb(preset.unlim.top),
        bottom: hexToRgb(preset.unlim.bot),
        border: hexToRgb(preset.unlim.border)
      }
    }
  }

  const base = hexToRgb(key)
  const dark = { r: 15, g: 23, b: 42 }
  const white = { r: 248, g: 250, b: 252 }
  const pomoBot = mixRgb(base, dark, 0.48)
  const pomoBorder = mixRgb(base, white, 0.42)
  const unlimDef = THEME_BAR_PAIRS['#f43f5e'].unlim
  return {
    pomo: {
      topHex: key,
      botHex: rgbToHex(pomoBot),
      borderHex: rgbToHex(pomoBorder),
      top: base,
      bottom: pomoBot,
      border: pomoBorder
    },
    unlim: {
      topHex: unlimDef.top,
      botHex: unlimDef.bot,
      borderHex: unlimDef.border,
      top: hexToRgb(unlimDef.top),
      bottom: hexToRgb(unlimDef.bot),
      border: hexToRgb(unlimDef.border)
    }
  }
}

function syncChartPaletteVars(accentHex) {
  const palette = getBarPalette(accentHex)
  const rootStyle = document.documentElement.style
  rootStyle.setProperty('--pomo-bar-top', palette.pomo.topHex)
  rootStyle.setProperty('--pomo-bar-bot', palette.pomo.botHex)
  rootStyle.setProperty('--pomo-bar-border', palette.pomo.borderHex)
  rootStyle.setProperty('--unlim-bar-top', palette.unlim.topHex)
  rootStyle.setProperty('--unlim-bar-bot', palette.unlim.botHex)
  rootStyle.setProperty('--unlim-bar-border', palette.unlim.borderHex)
  return palette
}

const HEATMAP_CELL = 17
const HEATMAP_GAP = 4

function getDesiredHeatmapWeeks() {
  const scroll = document.querySelector('.heatmap-scroll')
  let innerWidth = 0
  if (scroll && scroll.clientWidth > 0) {
    innerWidth = scroll.clientWidth - 24
  } else {
    const wrap = document.querySelector('.pages-wrap')
    if (wrap && wrap.clientWidth > 0) {
      innerWidth = wrap.clientWidth - 56
    }
  }
  if (innerWidth <= 0) return 26
  return Math.max(14, Math.min(104, Math.floor((innerWidth + HEATMAP_GAP) / (HEATMAP_CELL + HEATMAP_GAP))))
}

function traceTopRoundedRect(ctx, x, y, w, h, radius) {
  const r = Math.max(0, Math.min(radius, w / 2, h))
  ctx.beginPath()
  ctx.moveTo(x, y + h)
  ctx.lineTo(x, y + r)
  ctx.quadraticCurveTo(x, y, x + r, y)
  ctx.lineTo(x + w - r, y)
  ctx.quadraticCurveTo(x + w, y, x + w, y + r)
  ctx.lineTo(x + w, y + h)
  ctx.closePath()
}

function formatHuman(totalSeconds) {
  const sec = Math.max(0, Math.floor(Number(totalSeconds) || 0))
  const h = Math.floor(sec / 3600)
  const m = Math.floor((sec % 3600) / 60)
  const s = sec % 60
  if (h > 0) return m > 0 ? `${h}h ${m}m` : `${h}h`
  if (m > 0) return `${m}m`
  if (sec > 0) return `${s}s`
  return '0m'
}

function formatAxisLabel(minutes) {
  const mins = Math.round(minutes)
  if (mins >= 60) {
    const h = mins / 60
    return Number.isInteger(h) ? `${h}h` : `${h.toFixed(1).replace(/\.0$/, '')}h`
  }
  return `${mins}m`
}

function shortDateLabel(dateStr) {
  const [y, m, d] = dateStr.split('-').map(Number)
  const dt = new Date(y, m - 1, d)
  return dt.toLocaleDateString(undefined, { month: 'short', day: 'numeric' })
}

function formatTimeRange(startIso, endIso) {
  try {
    const s = new Date(startIso)
    const e = new Date(endIso)
    const fmt = (d) => d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
    return `${fmt(s)} - ${fmt(e)}`
  } catch {
    return '-'
  }
}

function isLightColorHex(hex) {
  const rgb = hexToRgb(hex)
  return (0.299 * rgb.r + 0.587 * rgb.g + 0.114 * rgb.b) / 255 > 0.68
}

function applyAppearance(appearance) {
  if (!appearance) return
  const focusNeon = appearance.neonColor || '#f43f5e'
  const breakNeon = appearance.breakNeonColor || '#22c55e'
  const flowNeon = appearance.flowNeonColor || '#facc15'
  const accent = appearance.themeAccent || '#f43f5e'

  document.documentElement.style.setProperty('--focus-neon', focusNeon)
  document.documentElement.style.setProperty('--focus-ink', isLightColorHex(focusNeon) ? '#18181b' : '#ffffff')
  document.documentElement.style.setProperty('--break-neon', breakNeon)
  document.documentElement.style.setProperty('--break-ink', isLightColorHex(breakNeon) ? '#18181b' : '#ffffff')
  document.documentElement.style.setProperty('--flow-neon', flowNeon)
  document.documentElement.style.setProperty('--flow-ink', isLightColorHex(flowNeon) ? '#18181b' : '#ffffff')
  document.documentElement.style.setProperty('--accent', accent)
  const accentRgb = hexToRgb(accent)
  document.documentElement.style.setProperty('--accent-rgb', `${accentRgb.r}, ${accentRgb.g}, ${accentRgb.b}`)
  syncChartPaletteVars(accent)

  const focusPicker = document.getElementById('focus_color_picker')
  const breakPicker = document.getElementById('break_color_picker')
  const flowPicker = document.getElementById('flow_color_picker')
  if (focusPicker) focusPicker.value = focusNeon
  if (breakPicker) breakPicker.value = breakNeon
  if (flowPicker) flowPicker.value = flowNeon

  document.querySelectorAll('#focus_swatches .color-swatch').forEach((btn) => {
    btn.classList.toggle('active', btn.dataset.color.toLowerCase() === focusNeon.toLowerCase())
  })
  document.querySelectorAll('#break_swatches .color-swatch').forEach((btn) => {
    btn.classList.toggle('active', btn.dataset.color.toLowerCase() === breakNeon.toLowerCase())
  })
  document.querySelectorAll('#flow_swatches .color-swatch').forEach((btn) => {
    btn.classList.toggle('active', btn.dataset.color.toLowerCase() === flowNeon.toLowerCase())
  })
  document.querySelectorAll('#accent_swatches .accent-chip').forEach((btn) => {
    btn.classList.toggle('active', btn.dataset.color.toLowerCase() === accent.toLowerCase())
  })

  const soundEnabledChk = document.getElementById('sound_enabled_chk')
  const soundVolRange = document.getElementById('sound_volume_range')
  const soundVolLabel = document.getElementById('sound_volume_label')
  const preset = appearance.soundPreset || 'crystal'
  const volume = typeof appearance.soundVolume === 'number' ? appearance.soundVolume : 72

  if (soundEnabledChk) {
    soundEnabledChk.checked = appearance.soundEnabled !== false
  }
  if (soundVolRange) {
    soundVolRange.value = String(volume)
  }
  if (soundVolLabel) {
    soundVolLabel.textContent = `${volume}%`
  }
  document.querySelectorAll('#sound_preset_chips .accent-chip').forEach((btn) => {
    btn.classList.toggle('active', btn.dataset.preset === preset)
  })
}

function renderKpis(summary) {
  const streak = summary.currentStreak || 0
  document.getElementById('kpi_streak').textContent = `${streak} ${streak === 1 ? 'day' : 'days'}`
  document.getElementById('kpi_longest').textContent = `Longest: ${summary.longestStreak || 0} days`

  const todayTotal = Number(summary.today?.total_seconds || 0)
  const todayPomo = Number(summary.today?.pomodoro_seconds || 0)
  const todayUnlim = Number(summary.today?.unlimited_seconds || 0)
  document.getElementById('kpi_today').textContent = formatHuman(todayTotal)
  document.getElementById('kpi_today_split').textContent = `Pomo ${formatHuman(todayPomo)} • ∞ ${formatHuman(todayUnlim)}`

  const goalSec = Math.max(60, (summary.dailyGoalMinutes || 120) * 60)
  const goalPct = Math.min(100, Math.round((todayTotal / goalSec) * 100))
  document.getElementById('today_goal_bar').style.width = `${goalPct}%`

  const weekSec = Number(summary.weekSeconds || 0)
  document.getElementById('kpi_week').textContent = formatHuman(weekSec)
  document.getElementById('kpi_week_avg').textContent = `Avg: ${formatHuman(weekSec / 7)} / day`

  document.getElementById('kpi_alltime').textContent = formatHuman(summary.totalAllTimeSeconds || 0)
  document.getElementById('kpi_alltime_meta').textContent = `${summary.totalDaysStudied || 0} active days • ${summary.totalPomodoros || 0} pomodoros`

  document.getElementById('streak_summary_line').textContent =
    `Current streak: ${streak}d • Longest: ${summary.longestStreak || 0}d • Active days: ${summary.totalDaysStudied || 0}`

  document.getElementById('goal_input').value = summary.dailyGoalMinutes || 120
  document.getElementById('db_path').textContent = summary.dbPath || ''
}

function renderDailyChart(summary) {
  const canvas = document.getElementById('daily_chart')
  const wrap = document.getElementById('chart_wrap')
  const dpr = window.devicePixelRatio || 1
  const width = wrap.clientWidth
  const height = wrap.clientHeight
  if (width <= 0 || height <= 0) return

  canvas.width = width * dpr
  canvas.height = height * dpr
  const ctx = canvas.getContext('2d')
  ctx.scale(dpr, dpr)
  ctx.clearRect(0, 0, width, height)

  const accentColor = getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() || '#38bdf8'
  const palette = syncChartPaletteVars(accentColor)
  const series = summary.dailySeries || []
  const goalMinutes = Number(summary.dailyGoalMinutes) || 120
  const maxDataMinutes = series.reduce((mx, d) => Math.max(mx, d.total_seconds / 60), 0)
  const rawMax = Math.max(goalMinutes * 1.1, maxDataMinutes * 1.15, 30)

  let tickStep = 30
  if (rawMax <= 60) tickStep = 15
  else if (rawMax <= 180) tickStep = 30
  else if (rawMax <= 360) tickStep = 60
  else tickStep = 120

  const gridSteps = Math.max(3, Math.ceil(rawMax / tickStep))
  const maxMinutes = gridSteps * tickStep

  const padLeft = 42
  const padRight = 12
  const padTop = 10
  const padBottom = 24
  const plotW = width - padLeft - padRight
  const plotH = height - padTop - padBottom

  ctx.font = '11px "Plus Jakarta Sans", "Segoe UI", sans-serif'
  ctx.textAlign = 'right'
  ctx.textBaseline = 'middle'
  for (let i = 0; i <= gridSteps; i++) {
    const valMin = tickStep * i
    const y = padTop + plotH - (valMin / maxMinutes) * plotH
    ctx.strokeStyle = 'rgba(255, 255, 255, 0.06)'
    ctx.lineWidth = 1
    ctx.beginPath()
    ctx.moveTo(padLeft, y)
    ctx.lineTo(width - padRight, y)
    ctx.stroke()

    ctx.fillStyle = '#64748b'
    ctx.fillText(formatAxisLabel(valMin), padLeft - 6, y)
  }

  const goalY = padTop + plotH - (goalMinutes / maxMinutes) * plotH
  if (goalY >= padTop && goalY <= padTop + plotH) {
    ctx.save()
    ctx.setLineDash([5, 4])
    ctx.strokeStyle = 'rgba(34, 197, 94, 0.7)'
    ctx.lineWidth = 1.2
    ctx.beginPath()
    ctx.moveTo(padLeft, goalY)
    ctx.lineTo(width - padRight, goalY)
    ctx.stroke()
    ctx.restore()
  }

  chartBars = []
  const count = series.length || 1
  const slotW = plotW / count
  const barW = Math.max(6, Math.min(28, slotW * 0.62))
  const labelEvery = count > 20 ? 5 : count > 10 ? 2 : 1

  series.forEach((day, idx) => {
    const pomoMin = day.pomodoro_seconds / 60
    const unlimMin = day.unlimited_seconds / 60
    const totalMin = pomoMin + unlimMin

    const x = padLeft + idx * slotW + (slotW - barW) / 2
    const totalH = (totalMin / maxMinutes) * plotH
    const pomoH = (pomoMin / maxMinutes) * plotH
    const unlimH = (unlimMin / maxMinutes) * plotH
    const baseY = padTop + plotH
    const isToday = idx === count - 1
    const isHovered = idx === hoveredBarIndex
    const barRadius = Math.min(6, barW * 0.36)

    // Soft rounded track pillar
    ctx.save()
    traceTopRoundedRect(ctx, x, padTop, barW, plotH, barRadius)
    ctx.fillStyle = isHovered ? 'rgba(255, 255, 255, 0.045)' : 'rgba(255, 255, 255, 0.02)'
    ctx.fill()
    ctx.restore()

    if (totalH > 0.5) {
      const renderH = Math.max(4, totalH)
      const topY = baseY - renderH
      const hasPomo = pomoH > 0
      const hasUnlim = unlimH > 0
      const bothStacked = hasPomo && hasUnlim
      const pomoDrawH = bothStacked
        ? Math.max(3, Math.min(renderH - 3, pomoH))
        : (hasPomo ? renderH : 0)
      const unlimDrawH = bothStacked
        ? Math.max(3, renderH - pomoDrawH)
        : (hasUnlim ? renderH : 0)
      const splitY = baseY - pomoDrawH

      // Unified top-rounded bar silhouette with frosted gradient & subtle texture
      ctx.save()
      traceTopRoundedRect(ctx, x, topY, barW, renderH, barRadius)
      ctx.clip()

      if (hasPomo) {
        const pGrad = ctx.createLinearGradient(0, splitY, 0, baseY)
        pGrad.addColorStop(0, rgba(palette.pomo.top, isHovered ? 0.94 : 0.82))
        pGrad.addColorStop(1, rgba(palette.pomo.bottom, isHovered ? 0.74 : 0.54))
        ctx.fillStyle = pGrad
        ctx.fillRect(x, splitY, barW, pomoDrawH)
      }

      if (hasUnlim) {
        const uGrad = ctx.createLinearGradient(0, topY, 0, topY + unlimDrawH)
        uGrad.addColorStop(0, rgba(palette.unlim.top, isHovered ? 0.94 : 0.84))
        uGrad.addColorStop(1, rgba(palette.unlim.bottom, isHovered ? 0.74 : 0.54))
        ctx.fillStyle = uGrad
        ctx.fillRect(x, topY, barW, unlimDrawH)
      }

      // Subtle frosted diagonal micro-texture
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.045)'
      ctx.lineWidth = 1
      ctx.beginPath()
      for (let ty = topY - barW; ty < baseY + barW; ty += 6) {
        ctx.moveTo(x - 2, ty)
        ctx.lineTo(x + barW + 2, ty - barW)
      }
      ctx.stroke()

      // Soft inner top sheen
      const sheenGrad = ctx.createLinearGradient(0, topY, 0, topY + Math.min(8, renderH))
      sheenGrad.addColorStop(0, 'rgba(255, 255, 255, 0.24)')
      sheenGrad.addColorStop(1, 'rgba(255, 255, 255, 0)')
      ctx.fillStyle = sheenGrad
      ctx.fillRect(x, topY, barW, Math.min(8, renderH))
      ctx.restore()

      // Clean separator gap when stacked
      if (bothStacked) {
        ctx.fillStyle = '#0e131d'
        ctx.fillRect(x, splitY - 1, barW, 2)
      }

      // Draw TWO separate borders matching each color on hover
      if (isHovered) {
        ctx.save()
        ctx.lineWidth = 1.4
        if (bothStacked) {
          // Bottom Pomodoro segment gets its own border
          ctx.strokeStyle = rgba(palette.pomo.border, 0.95)
          ctx.strokeRect(x + 0.7, splitY + 1.2, Math.max(1, barW - 1.4), Math.max(1, pomoDrawH - 1.9))

          // Top Unlimited segment gets its own top-rounded border
          traceTopRoundedRect(ctx, x + 0.7, topY + 0.7, Math.max(1, barW - 1.4), Math.max(1, unlimDrawH - 1.9), Math.max(1, barRadius - 0.5))
          ctx.strokeStyle = rgba(palette.unlim.border, 0.95)
          ctx.stroke()
        } else if (hasPomo) {
          traceTopRoundedRect(ctx, x + 0.7, topY + 0.7, Math.max(1, barW - 1.4), Math.max(1, renderH - 1.4), Math.max(1, barRadius - 0.5))
          ctx.strokeStyle = rgba(palette.pomo.border, 0.95)
          ctx.stroke()
        } else if (hasUnlim) {
          traceTopRoundedRect(ctx, x + 0.7, topY + 0.7, Math.max(1, barW - 1.4), Math.max(1, renderH - 1.4), Math.max(1, barRadius - 0.5))
          ctx.strokeStyle = rgba(palette.unlim.border, 0.95)
          ctx.stroke()
        }
        ctx.restore()
      }
    }

    if (idx % labelEvery === 0 || isToday) {
      ctx.save()
      ctx.font = isToday ? '700 11px "Plus Jakarta Sans", "Segoe UI", sans-serif' : '500 11px "Plus Jakarta Sans", "Segoe UI", sans-serif'
      ctx.fillStyle = isToday ? '#f8fafc' : '#94a3b8'
      ctx.textAlign = 'center'
      ctx.textBaseline = 'top'
      ctx.fillText(shortDateLabel(day.date), x + barW / 2, baseY + 6)
      ctx.restore()
    }

    chartBars.push({ idx, x: padLeft + idx * slotW, w: slotW, day })
  })
}

function renderHeatmap(summary) {
  const grid = document.getElementById('heatmap_grid')
  const info = document.getElementById('heatmap_info')
  const titleEl = document.getElementById('heatmap_title')
  grid.innerHTML = ''

  const weeks = getDesiredHeatmapWeeks()
  const targetDays = weeks * 7
  const fullSeries = summary.heatmapSeries || []
  const series = fullSeries.length > targetDays ? fullSeries.slice(fullSeries.length - targetDays) : fullSeries
  const displayWeeks = Math.max(1, Math.round(series.length / 7))

  if (titleEl) {
    titleEl.textContent = `Study Streak Heatmap (${displayWeeks} Weeks)`
  }

  const goalSec = Math.max(60, (summary.dailyGoalMinutes || 120) * 60)
  const todayDate = summary.today?.date

  series.forEach((day) => {
    const cell = document.createElement('span')
    const sec = Number(day.total_seconds || 0)
    let lvl = 0
    if (sec > 0) {
      const ratio = sec / goalSec
      if (ratio >= 1) lvl = 4
      else if (ratio >= 0.6) lvl = 3
      else if (ratio >= 0.25) lvl = 2
      else lvl = 1
    }
    cell.className = `hm-cell lvl-${lvl}${day.date === todayDate ? ' today-cell' : ''}`
    cell.addEventListener('mouseenter', () => {
      info.textContent = `${shortDateLabel(day.date)} (${day.date}): ${formatHuman(sec)} — Pomo ${formatHuman(day.pomodoro_seconds)}, Unlimited ${formatHuman(day.unlimited_seconds)}`
    })
    grid.appendChild(cell)
  })
}

function renderSessions(summary) {
  const tbody = document.getElementById('sessions_tbody')
  const rows = summary.recentSessions || []
  document.getElementById('sessions_count_label').textContent = `${rows.length} shown`

  if (rows.length === 0) {
    tbody.innerHTML = '<tr><td colspan="4" class="empty-row">No study sessions recorded yet. Start a timer!</td></tr>'
    return
  }

  tbody.innerHTML = rows.map((r) => `
    <tr>
      <td>${shortDateLabel(r.date)}</td>
      <td><span class="mode-pill ${r.mode}">${r.mode === 'pomodoro' ? 'Pomodoro' : 'Unlimited'}</span></td>
      <td>${formatTimeRange(r.started_at, r.ended_at)}</td>
      <td class="num">${formatHuman(r.duration_seconds)}</td>
    </tr>
  `).join('')
}

function renderAll(summary) {
  currentSummary = summary
  if (summary.appearance) applyAppearance(summary.appearance)
  if (summary.activeTask) {
    currentActiveTask = summary.activeTask
    if (currentActiveTask.listId && !tasksLoadedOnce) {
      selectedTaskListId = currentActiveTask.listId
    }
    renderActiveFocusStrip()
  }
  renderKpis(summary)
  renderDailyChart(summary)
  renderHeatmap(summary)
  renderSessions(summary)
}

async function refreshSummary() {
  try {
    const weeks = getDesiredHeatmapWeeks()
    const summary = await window.pomotroAPI.getSummary(selectedDays, weeks * 7)
    renderAll(summary)
  } catch (err) {
    console.error('Failed to load study summary:', err)
  }
}

let resizeRefreshTimer = null
function handleWindowResize() {
  if (!currentSummary) return
  renderDailyChart(currentSummary)
  const desiredDays = getDesiredHeatmapWeeks() * 7
  const loadedDays = (currentSummary.heatmapSeries || []).length
  if (desiredDays > loadedDays) {
    if (resizeRefreshTimer) clearTimeout(resizeRefreshTimer)
    resizeRefreshTimer = setTimeout(() => {
      refreshSummary()
    }, 80)
  } else {
    renderHeatmap(currentSummary)
  }
}

window.addEventListener('resize', handleWindowResize)

function switchToPage(target) {
  document.querySelectorAll('.nav-tab').forEach((t) => {
    const active = t.dataset.page === target
    t.classList.toggle('active', active)
    t.setAttribute('aria-selected', active ? 'true' : 'false')
  })
  document.querySelectorAll('.page-view').forEach((page) => {
    page.classList.toggle('active', page.id === `page_${target}`)
  })
  if (target === 'overview' && currentSummary) {
    requestAnimationFrame(() => renderDailyChart(currentSummary))
  } else if (target === 'streak' && currentSummary) {
    requestAnimationFrame(() => handleWindowResize())
  } else if (target === 'tasks') {
    syncTasksViewState()
  }
}

// Page-by-page navigation
document.querySelectorAll('.nav-tab').forEach((tab) => {
  tab.addEventListener('click', () => switchToPage(tab.dataset.page))
})

// Chart tooltip interaction
const chartCanvas = document.getElementById('daily_chart')
const tooltip = document.getElementById('chart_tooltip')
const chartWrap = document.getElementById('chart_wrap')

chartCanvas.addEventListener('mousemove', (e) => {
  const rect = chartCanvas.getBoundingClientRect()
  const mx = e.clientX - rect.left
  const hit = chartBars.find((b) => mx >= b.x && mx <= b.x + b.w)
  if (!hit) {
    if (hoveredBarIndex !== -1) {
      hoveredBarIndex = -1
      if (currentSummary) renderDailyChart(currentSummary)
    }
    tooltip.hidden = true
    return
  }

  if (hoveredBarIndex !== hit.idx) {
    hoveredBarIndex = hit.idx
    if (currentSummary) renderDailyChart(currentSummary)
  }

  const d = hit.day
  tooltip.innerHTML = `
    <strong>${shortDateLabel(d.date)}</strong> (${d.date})<br>
    Total: <strong>${formatHuman(d.total_seconds)}</strong><br>
    Pomodoro: ${formatHuman(d.pomodoro_seconds)} • ∞: ${formatHuman(d.unlimited_seconds)}
  `
  tooltip.hidden = false

  const tipW = tooltip.offsetWidth
  const left = Math.min(chartWrap.clientWidth - tipW - 6, Math.max(6, mx - tipW / 2))
  tooltip.style.left = `${left}px`
  tooltip.style.top = '8px'
})

chartCanvas.addEventListener('mouseleave', () => {
  if (hoveredBarIndex !== -1) {
    hoveredBarIndex = -1
    if (currentSummary) renderDailyChart(currentSummary)
  }
  tooltip.hidden = true
})

document.querySelectorAll('.range-btn').forEach((btn) => {
  btn.addEventListener('click', () => {
    selectedDays = Number(btn.dataset.days) || 14
    document.querySelectorAll('.range-btn').forEach((b) => b.classList.toggle('active', b === btn))
    refreshSummary()
  })
})

function clampGoalMinutes(raw) {
  const digits = String(raw || '').replace(/[^0-9]/g, '')
  const parsed = Number(digits)
  if (!parsed) return 120
  return Math.max(5, Math.min(720, Math.round(parsed)))
}

let bannerTimer = null
function showStatus(message, isError = false) {
  const banner = document.getElementById('status_banner')
  banner.textContent = message
  banner.classList.toggle('error', isError)
  banner.hidden = false
  if (bannerTimer) clearTimeout(bannerTimer)
  bannerTimer = setTimeout(() => {
    banner.hidden = true
  }, 5000)
}

async function saveGoalValue(val) {
  const clean = clampGoalMinutes(val)
  const input = document.getElementById('goal_input')
  input.value = clean
  await window.pomotroAPI.setSetting('daily_goal_minutes', String(clean))
  showStatus(`Daily study goal updated to ${clean} minutes.`)
  refreshSummary()
}

document.getElementById('goal_dec_btn').addEventListener('click', () => {
  const next = Math.max(5, clampGoalMinutes(document.getElementById('goal_input').value) - 15)
  saveGoalValue(next)
})

document.getElementById('goal_inc_btn').addEventListener('click', () => {
  const next = Math.min(720, clampGoalMinutes(document.getElementById('goal_input').value) + 15)
  saveGoalValue(next)
})

document.getElementById('goal_input').addEventListener('keydown', (e) => {
  if (e.key === 'Enter') saveGoalValue(e.target.value)
})

document.getElementById('save_goal_btn').addEventListener('click', () => {
  saveGoalValue(document.getElementById('goal_input').value)
})

// Appearance controls
async function saveColorSetting(key, color) {
  await window.pomotroAPI.setSetting(key, color)
}

document.querySelectorAll('#focus_swatches .color-swatch').forEach((btn) => {
  btn.addEventListener('click', () => saveColorSetting('neon_color', btn.dataset.color))
})
document.getElementById('focus_color_picker').addEventListener('input', (e) => {
  saveColorSetting('neon_color', e.target.value)
})

document.querySelectorAll('#break_swatches .color-swatch').forEach((btn) => {
  btn.addEventListener('click', () => saveColorSetting('break_neon_color', btn.dataset.color))
})
document.getElementById('break_color_picker').addEventListener('input', (e) => {
  saveColorSetting('break_neon_color', e.target.value)
})

document.querySelectorAll('#flow_swatches .color-swatch').forEach((btn) => {
  btn.addEventListener('click', () => saveColorSetting('flow_neon_color', btn.dataset.color))
})
document.getElementById('flow_color_picker').addEventListener('input', (e) => {
  saveColorSetting('flow_neon_color', e.target.value)
})

document.querySelectorAll('#accent_swatches .accent-chip').forEach((btn) => {
  btn.addEventListener('click', () => saveColorSetting('theme_accent', btn.dataset.color))
})

document.getElementById('sound_enabled_chk').addEventListener('change', async (e) => {
  await window.pomotroAPI.setSetting('sound_enabled', e.target.checked ? 'true' : 'false')
})

document.querySelectorAll('#sound_preset_chips .accent-chip').forEach((btn) => {
  btn.addEventListener('click', async () => {
    const preset = btn.dataset.preset || 'crystal'
    await window.pomotroAPI.setSetting('sound_preset', preset)
    if (window.PomoSound) {
      const vol = Number(document.getElementById('sound_volume_range')?.value) || 72
      window.PomoSound.playPreview(preset, vol)
    }
  })
})

const soundVolEl = document.getElementById('sound_volume_range')
soundVolEl.addEventListener('input', (e) => {
  const val = Number(e.target.value) || 0
  const lbl = document.getElementById('sound_volume_label')
  if (lbl) lbl.textContent = `${val}%`
})
soundVolEl.addEventListener('change', async (e) => {
  const val = Number(e.target.value) || 0
  await window.pomotroAPI.setSetting('sound_volume', String(val))
})

document.getElementById('sound_test_btn').addEventListener('click', () => {
  if (!window.PomoSound) return
  const activePresetBtn = document.querySelector('#sound_preset_chips .accent-chip.active')
  const preset = activePresetBtn ? activePresetBtn.dataset.preset : 'crystal'
  const vol = Number(document.getElementById('sound_volume_range')?.value) || 72
  window.PomoSound.playPreview(preset, vol)
})

// Backup & Save Location controls
document.getElementById('export_btn').addEventListener('click', async () => {
  try {
    const res = await window.pomotroAPI.exportData()
    if (res && !res.canceled) {
      showStatus(`Exported ${res.daysCount} days and ${res.sessionsCount} sessions to ${res.filePath}`)
    }
  } catch (err) {
    showStatus(`Export failed: ${err.message}`, true)
  }
})

document.getElementById('import_btn').addEventListener('click', async () => {
  try {
    const res = await window.pomotroAPI.importData()
    if (res && !res.canceled) {
      showStatus(`Imported (${res.strategy}): ${res.sessionsImported} new sessions, ${res.sessionsUpdated} updated across ${res.daysAffected} days.`)
      refreshSummary()
    }
  } catch (err) {
    showStatus(`Import failed: ${err.message}`, true)
  }
})

document.getElementById('copy_db_path_btn').addEventListener('click', async () => {
  const dbPath = document.getElementById('db_path').textContent
  if (dbPath && navigator.clipboard) {
    await navigator.clipboard.writeText(dbPath)
    showStatus('Database path copied to clipboard.')
  }
})

document.getElementById('open_db_folder_btn').addEventListener('click', () => {
  window.pomotroAPI.openDbFolder()
})

document.getElementById('reset_pos_btn').addEventListener('click', () => {
  window.pomotroAPI.resetTimerPosition()
  showStatus('Floating timer snapped back to top-center.')
})

// Google Drive Cloud Sync controls
function formatDriveSyncTime(iso) {
  if (!iso) return 'Not synced yet'
  try {
    const dt = new Date(iso)
    return `Last synced: ${dt.toLocaleDateString(undefined, { month: 'short', day: 'numeric' })}, ${dt.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`
  } catch {
    return 'Synced'
  }
}

function renderDriveStatus(status) {
  if (!status) return
  latestDriveStatus = status
  const setupBox = document.getElementById('gdrive_setup_box')
  const connectedBox = document.getElementById('gdrive_connected_box')
  const accountLabel = document.getElementById('gdrive_account_label')
  const sub = document.getElementById('gdrive_sub')
  const meta = document.getElementById('gdrive_sync_meta')
  const autoWrap = document.getElementById('gdrive_autosync_wrap')
  const autoChk = document.getElementById('gdrive_autosync_chk')
  const syncBtn = document.getElementById('gdrive_sync_now_btn')

  if (setupBox) setupBox.hidden = Boolean(status.connected)
  if (connectedBox) connectedBox.hidden = !status.connected
  if (autoWrap) autoWrap.hidden = !status.connected

  if (accountLabel) {
    accountLabel.textContent = status.email || 'Connected to Google Drive'
  }

  if (syncBtn) {
    syncBtn.disabled = Boolean(status.syncing)
    syncBtn.textContent = status.syncing ? 'Syncing...' : 'Sync'
  }

  if (sub) {
    if (status.lastSyncError) {
      sub.textContent = `Sync notice: ${status.lastSyncError}`
    } else if (status.connected) {
      sub.textContent = `Synced folder: My Drive / ${status.folderName || 'Pomo Pomo'} / ${status.fileName || 'study.db'}`
    } else {
      sub.textContent = 'Sync your local study.db with My Drive / Pomo Pomo after every session'
    }
  }

  if (meta) {
    meta.textContent = status.syncing ? 'Syncing with Google Drive...' : formatDriveSyncTime(status.lastSyncAt)
  }
  if (autoChk) {
    autoChk.checked = status.autoSync !== false
  }

  // Update Streak & History quick sync strip (NO Disconnect button here)
  const streakEmail = document.getElementById('streak_gdrive_email')
  const streakMeta = document.getElementById('streak_gdrive_meta')
  const streakSyncBtn = document.getElementById('streak_gdrive_sync_btn')

  if (streakEmail) {
    streakEmail.hidden = !status.connected
    streakEmail.textContent = status.email || 'Connected'
  }
  if (streakMeta) {
    if (status.lastSyncError) {
      streakMeta.textContent = `Sync notice: ${status.lastSyncError}`
    } else if (status.connected) {
      streakMeta.textContent = status.syncing ? 'Syncing with Google Drive...' : formatDriveSyncTime(status.lastSyncAt)
    } else {
      streakMeta.textContent = 'Connect your account in Backup & Cloud to sync'
    }
  }
  if (streakSyncBtn) {
    streakSyncBtn.disabled = Boolean(status.connected && status.syncing)
    if (!status.connected) {
      streakSyncBtn.textContent = 'Connect'
    } else {
      streakSyncBtn.textContent = status.syncing ? 'Syncing...' : 'Sync'
    }
  }
  syncTasksViewState()
}

async function refreshDriveStatus() {
  if (!window.pomotroAPI || !window.pomotroAPI.getDriveStatus) return
  try {
    const status = await window.pomotroAPI.getDriveStatus()
    renderDriveStatus(status)
  } catch (err) {
    console.error('Failed to load Google Drive status:', err)
  }
}

document.getElementById('gdrive_connect_btn').addEventListener('click', async () => {
  const btn = document.getElementById('gdrive_connect_btn')
  btn.disabled = true
  btn.textContent = 'Choose account in browser...'
  try {
    const status = await window.pomotroAPI.connectDrive(null)
    renderDriveStatus(status)
    showStatus(`Connected to Google Drive${status.email ? ` (${status.email})` : ''}.`)
  } catch (err) {
    showStatus(`${err.message}`, true)
  } finally {
    btn.disabled = false
    btn.innerHTML = `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 10h-1.26A8 8 0 1 0 9 20h9a5 5 0 0 0 0-10z"/></svg> Connect to Google Drive`
  }
})

document.getElementById('gdrive_autosync_chk').addEventListener('change', async (e) => {
  const status = await window.pomotroAPI.setDriveAutoSync(Boolean(e.target.checked))
  renderDriveStatus(status)
  showStatus(e.target.checked ? 'Auto-sync after every session enabled.' : 'Auto-sync paused.')
})

async function triggerDriveSync(btnEl) {
  if (btnEl) btnEl.disabled = true
  try {
    const res = await window.pomotroAPI.syncDriveNow()
    if (res && res.skipped) {
      showStatus('Sync is already in progress.')
    } else {
      showStatus('Synced study.db to Google Drive.')
    }
    await refreshDriveStatus()
  } catch (err) {
    showStatus(`Google Drive sync failed: ${err.message}`, true)
  } finally {
    if (btnEl) btnEl.disabled = false
  }
}

document.getElementById('gdrive_sync_now_btn').addEventListener('click', () => {
  triggerDriveSync(document.getElementById('gdrive_sync_now_btn'))
})

document.getElementById('streak_gdrive_sync_btn').addEventListener('click', async () => {
  const streakEmail = document.getElementById('streak_gdrive_email')
  if (streakEmail && streakEmail.hidden) {
    switchToPage('backup')
    return
  }
  await triggerDriveSync(document.getElementById('streak_gdrive_sync_btn'))
})

document.getElementById('gdrive_restore_btn').addEventListener('click', async () => {
  const btn = document.getElementById('gdrive_restore_btn')
  btn.disabled = true
  try {
    const res = await window.pomotroAPI.restoreFromDrive()
    if (res && res.found === false) {
      showStatus('No study.db backup found in My Drive / Pomo Pomo yet.', true)
    } else if (res && !res.canceled) {
      showStatus(`Restored from Google Drive: ${res.sessionsImported} new sessions, ${res.sessionsUpdated} updated.`)
      refreshSummary()
    }
    await refreshDriveStatus()
  } catch (err) {
    showStatus(`Google Drive restore failed: ${err.message}`, true)
  } finally {
    btn.disabled = false
  }
})

document.getElementById('gdrive_disconnect_btn').addEventListener('click', async () => {
  const status = await window.pomotroAPI.disconnectDrive()
  renderDriveStatus(status)
  showStatus('Disconnected from Google Drive. Your local study.db stays saved on this laptop.')
})

if (window.pomotroAPI.onDriveStatusUpdated) {
  window.pomotroAPI.onDriveStatusUpdated((status) => {
    renderDriveStatus(status)
  })
}

window.pomotroAPI.onStudyDataUpdated((payload) => {
  if (payload && payload.appearance) {
    applyAppearance(payload.appearance)
  }
  refreshSummary()
})

const MAXIMIZE_SVG = `<rect x="5" y="5" width="14" height="14" rx="3"/>`
const RESTORE_SVG = `<path d="M8 5h10a1 1 0 0 1 1 1v10"/><rect x="5" y="8" width="11" height="11" rx="2"/>`

function updateMaxIcon(isMax) {
  const icon = document.getElementById('win_max_icon')
  const btn = document.getElementById('win_max_btn')
  const appWin = document.getElementById('app_win')
  const maxBool = Boolean(isMax)
  document.body.classList.toggle('maximized', maxBool)
  if (appWin) appWin.classList.toggle('maximized', maxBool)
  if (icon) icon.innerHTML = maxBool ? RESTORE_SVG : MAXIMIZE_SVG
  if (btn) btn.title = maxBool ? 'Restore' : 'Maximize'
  requestAnimationFrame(handleWindowResize)
}

document.getElementById('win_min_btn').addEventListener('click', () => window.pomotroAPI.minimizeStats())
document.getElementById('win_max_btn').addEventListener('click', async () => {
  updateMaxIcon(await window.pomotroAPI.toggleMaximizeStats())
})
document.getElementById('win_close_btn').addEventListener('click', () => window.pomotroAPI.closeStats())

// Top bar double-click to maximize/restore + smooth drag
const studioTitlebar = document.querySelector('.titlebar')
if (studioTitlebar) {
  let tbPointerDown = false
  let tbDragging = false
  let tbStartX = 0
  let tbStartY = 0

  studioTitlebar.addEventListener('dblclick', async (e) => {
    if (e.target.closest('.titlebar-controls')) return
    updateMaxIcon(await window.pomotroAPI.toggleMaximizeStats())
  })

  studioTitlebar.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || e.target.closest('.titlebar-controls')) return
    tbPointerDown = true
    tbDragging = false
    tbStartX = e.screenX
    tbStartY = e.screenY
    try {
      studioTitlebar.setPointerCapture(e.pointerId)
    } catch {
      // Ignore capture errors
    }
  })

  studioTitlebar.addEventListener('pointermove', (e) => {
    if (!tbPointerDown || tbDragging) return
    if (Math.hypot(e.screenX - tbStartX, e.screenY - tbStartY) >= 4) {
      tbDragging = true
      window.pomotroAPI.startStatsDrag()
    }
  })

  function stopTbDrag(e) {
    if (!tbPointerDown) return
    tbPointerDown = false
    if (tbDragging) {
      tbDragging = false
      window.pomotroAPI.endStatsDrag()
    }
    if (e && e.pointerId !== undefined) {
      try {
        if (studioTitlebar.hasPointerCapture(e.pointerId)) {
          studioTitlebar.releasePointerCapture(e.pointerId)
        }
      } catch {
        // Ignore release errors
      }
    }
  }

  studioTitlebar.addEventListener('pointerup', stopTbDrag)
  studioTitlebar.addEventListener('pointercancel', stopTbDrag)
  studioTitlebar.addEventListener('lostpointercapture', stopTbDrag)
}

window.pomotroAPI.onStatsMaximizedChanged(updateMaxIcon)
window.pomotroAPI.isStatsMaximized().then(updateMaxIcon).catch(() => {})

refreshSummary()
refreshDriveStatus()

// Google Tasks Controls
function renderActiveFocusStrip() {
  const strip = document.getElementById('active_focus_strip')
  const titleEl = document.getElementById('active_focus_title')
  if (!strip || !titleEl) return
  const hasActive = Boolean(currentActiveTask && currentActiveTask.id && currentActiveTask.title)
  strip.hidden = !hasActive
  titleEl.textContent = hasActive ? currentActiveTask.title : ''
}

function escapeHtml(str) {
  return String(str || '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
}

function formatDueDate(iso) {
  if (!iso) return ''
  try {
    const dt = new Date(iso)
    return `Due ${dt.toLocaleDateString(undefined, { month: 'short', day: 'numeric' })}`
  } catch {
    return ''
  }
}

function syncTasksViewState() {
  const connectPanel = document.getElementById('tasks_connect_panel')
  const workspacePanel = document.getElementById('tasks_workspace_panel')
  const titleEl = document.getElementById('tasks_connect_title')
  const subEl = document.getElementById('tasks_connect_sub')
  const btnEl = document.getElementById('tasks_connect_btn')
  if (!connectPanel || !workspacePanel) return

  const isConnected = Boolean(latestDriveStatus && latestDriveStatus.connected)
  const hasTasksScope = Boolean(latestDriveStatus && latestDriveStatus.tasksAuthorized)

  if (!isConnected || !hasTasksScope) {
    connectPanel.hidden = false
    workspacePanel.hidden = true
    if (isConnected && !hasTasksScope) {
      if (titleEl) titleEl.textContent = 'Reconnect for Google Tasks'
      if (subEl) subEl.textContent = 'Your Google Drive account is linked, but needs one-time permission for Google Tasks.'
      if (btnEl) btnEl.textContent = 'Reconnect Google Account'
    } else {
      if (titleEl) titleEl.textContent = 'Connect Google Tasks'
      if (subEl) subEl.textContent = 'Pick a task to study, check it off when finished, and sync updates directly back to your Google Tasks.'
      if (btnEl) btnEl.textContent = 'Connect Google Account'
    }
    return
  }

  connectPanel.hidden = true
  workspacePanel.hidden = false

  const tasksPageActive = document.getElementById('page_tasks')?.classList.contains('active')
  if (tasksPageActive && !tasksLoadedOnce) {
    loadGoogleTasksData()
  }
}

async function loadGoogleTasksData() {
  const listWrap = document.getElementById('tasks_list_wrap')
  const listSelect = document.getElementById('tasks_list_select')
  const showCompleted = Boolean(document.getElementById('tasks_show_completed_chk')?.checked)
  if (!listWrap || !listSelect) return

  listWrap.innerHTML = '<div class="tasks-empty">Loading Google Tasks...</div>'

  try {
    const lists = await window.pomotroAPI.getTaskLists()
    if (!Array.isArray(lists) || lists.length === 0) {
      listWrap.innerHTML = '<div class="tasks-empty">No task lists found on this Google account.</div>'
      return
    }

    if (!lists.some((l) => l.id === selectedTaskListId)) {
      selectedTaskListId = lists[0].id
    }

    listSelect.innerHTML = lists
      .map((l) => `<option value="${escapeHtml(l.id)}">${escapeHtml(l.title)}</option>`)
      .join('')
    listSelect.value = selectedTaskListId

    const tasks = await window.pomotroAPI.getTasks(selectedTaskListId, showCompleted)
    tasksLoadedOnce = true
    renderTasksList(tasks)
  } catch (err) {
    if (/permission|reconnect|scope/i.test(err.message)) {
      tasksLoadedOnce = false
      await refreshDriveStatus()
      showStatus(err.message, true)
    } else {
      listWrap.innerHTML = `<div class="tasks-empty">${escapeHtml(err.message)}</div>`
    }
  }
}

function renderTasksList(tasks) {
  const listWrap = document.getElementById('tasks_list_wrap')
  if (!listWrap) return

  if (!Array.isArray(tasks) || tasks.length === 0) {
    listWrap.innerHTML = '<div class="tasks-empty">No tasks in this list yet. Add one above!</div>'
    return
  }

  const ordered = [
    ...tasks.filter((t) => !t.completed),
    ...tasks.filter((t) => t.completed)
  ]

  listWrap.innerHTML = ordered.map((t) => {
    const isFocused = currentActiveTask && currentActiveTask.id === t.id && !t.completed
    const metaParts = [formatDueDate(t.due), t.notes].filter(Boolean)
    const metaText = metaParts.join(' • ')

    return `
      <div class="task-item ${t.completed ? 'is-completed' : ''} ${isFocused ? 'is-focused' : ''}" data-task-id="${escapeHtml(t.id)}">
        <div class="task-item-left">
          <input type="checkbox" class="task-check" ${t.completed ? 'checked' : ''} aria-label="Mark ${escapeHtml(t.title)} completed">
          <div class="task-text-wrap">
            <div class="task-title">${escapeHtml(t.title)}</div>
            ${metaText ? `<div class="task-meta">${escapeHtml(metaText)}</div>` : ''}
          </div>
        </div>
        ${!t.completed ? `<button type="button" class="task-focus-btn ${isFocused ? 'active' : ''}">${isFocused ? 'Focusing' : 'Focus'}</button>` : ''}
      </div>
    `
  }).join('')

  listWrap.querySelectorAll('.task-item').forEach((rowEl) => {
    const taskId = rowEl.dataset.taskId
    const taskObj = ordered.find((x) => x.id === taskId)
    if (!taskObj) return

    const chk = rowEl.querySelector('.task-check')
    if (chk) {
      chk.addEventListener('change', async () => {
        chk.disabled = true
        try {
          await window.pomotroAPI.toggleTaskStatus(selectedTaskListId, taskObj.id, chk.checked)
          if (chk.checked && currentActiveTask && currentActiveTask.id === taskObj.id) {
            currentActiveTask = { listId: selectedTaskListId, id: '', title: '' }
            renderActiveFocusStrip()
          }
          await loadGoogleTasksData()
        } catch (err) {
          chk.checked = !chk.checked
          showStatus(`Failed to update task: ${err.message}`, true)
        } finally {
          chk.disabled = false
        }
      })
    }

    const focusBtn = rowEl.querySelector('.task-focus-btn')
    if (focusBtn) {
      focusBtn.addEventListener('click', async () => {
        const already = currentActiveTask && currentActiveTask.id === taskObj.id
        const nextTask = already
          ? { listId: selectedTaskListId, id: '', title: '' }
          : { listId: selectedTaskListId, id: taskObj.id, title: taskObj.title }
        currentActiveTask = await window.pomotroAPI.setActiveTask(nextTask)
        renderActiveFocusStrip()
        renderTasksList(ordered)
        showStatus(nextTask.id ? `Active focus task: ${nextTask.title}` : 'Cleared active focus task.')
      })
    }
  })
}

document.getElementById('tasks_connect_btn')?.addEventListener('click', async () => {
  const btn = document.getElementById('tasks_connect_btn')
  btn.disabled = true
  const prevText = btn.textContent
  btn.textContent = 'Choose account in browser...'
  try {
    const status = await window.pomotroAPI.connectDrive(null)
    tasksLoadedOnce = false
    renderDriveStatus(status)
    showStatus(`Connected Google account${status.email ? ` (${status.email})` : ''}.`)
    await loadGoogleTasksData()
  } catch (err) {
    showStatus(err.message, true)
  } finally {
    btn.disabled = false
    btn.textContent = prevText
  }
})

document.getElementById('tasks_list_select')?.addEventListener('change', (e) => {
  selectedTaskListId = e.target.value || '@default'
  loadGoogleTasksData()
})

document.getElementById('tasks_show_completed_chk')?.addEventListener('change', () => {
  loadGoogleTasksData()
})

document.getElementById('tasks_refresh_btn')?.addEventListener('click', () => {
  loadGoogleTasksData()
})

async function handleCreateTask() {
  const input = document.getElementById('new_task_input')
  const btn = document.getElementById('add_task_btn')
  if (!input || !btn) return
  const title = input.value.trim()
  if (!title) return

  btn.disabled = true
  try {
    await window.pomotroAPI.createTask(selectedTaskListId, title)
    input.value = ''
    await loadGoogleTasksData()
  } catch (err) {
    showStatus(`Failed to add task: ${err.message}`, true)
  } finally {
    btn.disabled = false
  }
}

document.getElementById('add_task_btn')?.addEventListener('click', handleCreateTask)
document.getElementById('new_task_input')?.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') handleCreateTask()
})

document.getElementById('active_focus_done_btn')?.addEventListener('click', async () => {
  if (!currentActiveTask || !currentActiveTask.id) return
  try {
    await window.pomotroAPI.toggleTaskStatus(currentActiveTask.listId || selectedTaskListId, currentActiveTask.id, true)
    currentActiveTask = { listId: selectedTaskListId, id: '', title: '' }
    renderActiveFocusStrip()
    await loadGoogleTasksData()
    showStatus('Completed task synced to Google Tasks!')
  } catch (err) {
    showStatus(`Failed to complete task: ${err.message}`, true)
  }
})

document.getElementById('active_focus_clear_btn')?.addEventListener('click', async () => {
  currentActiveTask = await window.pomotroAPI.setActiveTask({ listId: selectedTaskListId, id: '', title: '' })
  renderActiveFocusStrip()
  await loadGoogleTasksData()
})
