function setText(id, text) {
  const el = document.getElementById(id)
  if (el) el.textContent = text
}

function formatTimer(totalSeconds) {
  const sec = Math.max(0, Math.floor(totalSeconds))
  const hours = Math.floor(sec / 3600)
  const minutes = Math.floor((sec % 3600) / 60)
  const remSeconds = sec % 60

  const mm = String(minutes).padStart(2, '0')
  const ss = String(remSeconds).padStart(2, '0')

  if (hours > 0) {
    return `${hours}:${mm}:${ss}`
  }
  return `${mm}:${ss}`
}

function formatDurationShort(totalSeconds) {
  const sec = Math.max(0, Math.floor(totalSeconds))
  const h = Math.floor(sec / 3600)
  const m = Math.floor((sec % 3600) / 60)
  const s = sec % 60

  if (h > 0) {
    return m > 0 ? `${h}h ${m}m` : `${h}h`
  }
  if (m > 0) {
    return `${m}m`
  }
  if (sec > 0) {
    return `${s}s`
  }
  return '0m'
}
