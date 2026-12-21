;(function initPomoSound(global) {
  let audioCtx = null

  function getContext() {
    if (!audioCtx) {
      const Ctx = global.AudioContext || global.webkitAudioContext
      if (Ctx) audioCtx = new Ctx()
    }
    if (audioCtx && audioCtx.state === 'suspended') {
      audioCtx.resume().catch(() => {})
    }
    return audioCtx
  }

  function scheduleTone(ctx, { freq, type = 'sine', start, duration, gainPeak, masterGain }) {
    const osc = ctx.createOscillator()
    const filter = ctx.createBiquadFilter()
    const env = ctx.createGain()

    osc.type = type
    osc.frequency.setValueAtTime(freq, start)

    filter.type = 'lowpass'
    filter.frequency.setValueAtTime(Math.min(7200, freq * 3.5), start)

    const peak = Math.max(0.0001, gainPeak * masterGain)
    env.gain.setValueAtTime(0.0001, start)
    env.gain.linearRampToValueAtTime(peak, start + 0.014)
    env.gain.exponentialRampToValueAtTime(0.0001, start + duration)

    osc.connect(filter)
    filter.connect(env)
    env.connect(ctx.destination)

    osc.start(start)
    osc.stop(start + duration + 0.04)
  }

  function playChime(preset = 'crystal', volume = 72, phase = 'focus') {
    const ctx = getContext()
    if (!ctx) return

    const normVol = Math.max(0, Math.min(100, Number(volume) || 0)) / 100
    if (normVol <= 0.001) return
    const masterGain = Math.pow(normVol, 1.45) * 0.34
    const now = ctx.currentTime + 0.01

    if (preset === 'bell') {
      const notes = phase === 'break'
        ? [{ freq: 587.33, offset: 0, dur: 1.0 }, { freq: 880, offset: 0.24, dur: 1.25 }]
        : [{ freq: 528, offset: 0, dur: 1.35 }]

      for (const n of notes) {
        const t = now + n.offset
        scheduleTone(ctx, { freq: n.freq, type: 'sine', start: t, duration: n.dur, gainPeak: 0.9, masterGain })
        scheduleTone(ctx, { freq: n.freq * 2, type: 'sine', start: t, duration: n.dur * 0.65, gainPeak: 0.24, masterGain })
        scheduleTone(ctx, { freq: n.freq * 3, type: 'triangle', start: t, duration: n.dur * 0.35, gainPeak: 0.08, masterGain })
      }
      return
    }

    if (preset === 'zen') {
      const notes = phase === 'break'
        ? [523.25, 783.99, 1046.5]
        : [440, 554.37, 659.25]

      notes.forEach((freq, idx) => {
        const t = now + idx * 0.13
        scheduleTone(ctx, { freq, type: 'triangle', start: t, duration: 0.72, gainPeak: 0.55, masterGain })
        scheduleTone(ctx, { freq, type: 'sine', start: t, duration: 0.85, gainPeak: 0.45, masterGain })
      })
      return
    }

    // Default: 'crystal' — airy shimmering chime
    const notes = phase === 'break'
      ? [783.99, 1174.66]
      : [659.25, 987.77, 1318.51]

    notes.forEach((freq, idx) => {
      const t = now + idx * 0.11
      scheduleTone(ctx, { freq, type: 'sine', start: t, duration: 0.95, gainPeak: 0.72, masterGain })
      scheduleTone(ctx, { freq: freq * 2, type: 'sine', start: t, duration: 0.55, gainPeak: 0.18, masterGain })
    })
  }

  global.PomoSound = {
    playTimerEnd(preset, volume, phase) {
      playChime(preset, volume, phase)
    },
    playPreview(preset, volume) {
      playChime(preset, volume, 'focus')
    }
  }
})(window)
