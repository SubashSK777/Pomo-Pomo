const { app, BrowserWindow, screen, Tray, Menu, shell, ipcMain, dialog } = require('electron')
const fs = require('fs')
const path = require('path')
const { StudyDB, formatLocalDate } = require('./db')

let mainWindow = null
let statsWindow = null
let tray = null
let studyDb = null
let keepOnTopInterval = null
let savePosTimer = null

const WIDGET_WIDTH = 300
const WIDGET_HEIGHT = 36

const gotTheLock = app.requestSingleInstanceLock()
if (!gotTheLock) {
  app.quit()
} else {
  app.on('second-instance', () => {
    if (mainWindow && !mainWindow.isDestroyed()) {
      mainWindow.show()
      mainWindow.focus()
    }
  })
}

function broadcastStudyUpdate() {
  if (!studyDb) return
  const summary = studyDb.getSummary(14)
  const payload = {
    today: summary.today,
    currentStreak: summary.currentStreak,
    longestStreak: summary.longestStreak,
    dailyGoalMinutes: summary.dailyGoalMinutes,
    appearance: summary.appearance
  }
  if (mainWindow && !mainWindow.isDestroyed()) {
    mainWindow.webContents.send('study-data-updated', payload)
  }
  if (statsWindow && !statsWindow.isDestroyed()) {
    statsWindow.webContents.send('study-data-updated', payload)
  }
}

function getDefaultWidgetBounds(display) {
  const { x: areaX, y: areaY, width: screenWidth, height: screenHeight } = display.workArea
  return {
    x: Math.max(areaX, areaX + screenWidth - WIDGET_WIDTH),
    y: Math.max(areaY, areaY + screenHeight - WIDGET_HEIGHT)
  }
}

function getInitialWidgetBounds(display) {
  const defaults = getDefaultWidgetBounds(display)
  if (!studyDb) return defaults

  const savedX = Number(studyDb.getSetting('widget_x', ''))
  const savedY = Number(studyDb.getSetting('widget_y', ''))
  if (!Number.isFinite(savedX) || !Number.isFinite(savedY) || studyDb.getSetting('widget_x', '') === '') {
    return defaults
  }

  const displays = screen.getAllDisplays()
  const visibleOnSomeDisplay = displays.some((d) => {
    const b = d.workArea
    return savedX >= b.x - 40 && savedX <= b.x + b.width - 40 && savedY >= b.y && savedY <= b.y + b.height - 20
  })

  return visibleOnSomeDisplay ? { x: Math.round(savedX), y: Math.round(savedY) } : defaults
}

function resetWidgetPosition() {
  if (!mainWindow || mainWindow.isDestroyed()) return
  const primary = screen.getPrimaryDisplay()
  const { x, y } = getDefaultWidgetBounds(primary)
  mainWindow.setPosition(x, y)
  if (studyDb) {
    studyDb.setSetting('widget_x', String(x))
    studyDb.setSetting('widget_y', String(y))
  }
}

function createWindow(display) {
  const { x, y } = getInitialWidgetBounds(display)

  mainWindow = new BrowserWindow({
    width: WIDGET_WIDTH,
    height: WIDGET_HEIGHT,
    transparent: true,
    frame: false,
    resizable: false,
    alwaysOnTop: true,
    x,
    y,
    skipTaskbar: true,
    icon: path.join(__dirname, 'icon.png'),
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false
    }
  })

  mainWindow.loadFile(path.join(__dirname, 'template', 'index.html'))

  mainWindow.on('move', () => {
    if (!mainWindow || mainWindow.isDestroyed() || !studyDb) return
    if (savePosTimer) clearTimeout(savePosTimer)
    savePosTimer = setTimeout(() => {
      if (!mainWindow || mainWindow.isDestroyed() || !studyDb) return
      const [wx, wy] = mainWindow.getPosition()
      studyDb.setSetting('widget_x', String(wx))
      studyDb.setSetting('widget_y', String(wy))
    }, 300)
  })

  mainWindow.on('closed', () => {
    mainWindow = null
    if (keepOnTopInterval) {
      clearInterval(keepOnTopInterval)
      keepOnTopInterval = null
    }
    if (savePosTimer) {
      clearTimeout(savePosTimer)
      savePosTimer = null
    }
    if (statsWindow && !statsWindow.isDestroyed()) {
      statsWindow.close()
    }
  })

  const enforceAlwaysOnTop = () => {
    if (!mainWindow || mainWindow.isDestroyed()) return
    mainWindow.setAlwaysOnTop(true, 'screen-saver', 1)
    mainWindow.setVisibleOnAllWorkspaces(true, { visibleOnFullScreen: true })
    if (typeof mainWindow.moveTop === 'function') {
      mainWindow.moveTop()
    }
  }

  mainWindow.setFullScreenable(false)
  enforceAlwaysOnTop()
  mainWindow.on('blur', enforceAlwaysOnTop)
  mainWindow.on('show', enforceAlwaysOnTop)
  keepOnTopInterval = setInterval(enforceAlwaysOnTop, 1000)
}

function openStatsWindow() {
  if (statsWindow && !statsWindow.isDestroyed()) {
    if (statsWindow.isMinimized()) statsWindow.restore()
    statsWindow.show()
    statsWindow.focus()
    return
  }

  const display = screen.getPrimaryDisplay()
  const { width: screenWidth, height: screenHeight } = display.workAreaSize
  const width = Math.min(720, Math.max(620, screenWidth - 40))
  const height = Math.min(560, Math.max(500, screenHeight - 60))
  const x = Math.max(16, Math.round((screenWidth - width) / 2))
  const y = Math.max(16, Math.round((screenHeight - height) / 2))

  statsWindow = new BrowserWindow({
    width,
    height,
    minWidth: 600,
    minHeight: 490,
    x,
    y,
    frame: false,
    title: 'Pomo Pomo — Study Streak & Analytics',
    icon: path.join(__dirname, 'icon.png'),
    backgroundColor: '#0f131a',
    autoHideMenuBar: true,
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false
    }
  })

  statsWindow.loadFile(path.join(__dirname, 'template', 'stats.html'))

  statsWindow.on('maximize', () => {
    if (statsWindow && !statsWindow.isDestroyed()) {
      statsWindow.webContents.send('stats-window-maximized', true)
    }
  })

  statsWindow.on('unmaximize', () => {
    if (statsWindow && !statsWindow.isDestroyed()) {
      statsWindow.webContents.send('stats-window-maximized', false)
    }
  })

  statsWindow.on('closed', () => {
    statsWindow = null
  })
}

function toggleStatsWindow() {
  if (statsWindow && !statsWindow.isDestroyed() && statsWindow.isVisible()) {
    statsWindow.close()
  } else {
    openStatsWindow()
  }
}

function createTray() {
  const iconPath = path.join(__dirname, 'icon.png')
  tray = new Tray(iconPath)

  const contextMenu = Menu.buildFromTemplate([
    {
      label: 'Study Streak & Analytics',
      click: () => openStatsWindow()
    },
    {
      label: 'Reset Timer Position',
      click: () => resetWidgetPosition()
    },
    { type: 'separator' },
    {
      label: 'Export Study Data...',
      click: () => exportDataDialog()
    },
    {
      label: 'Import Study Data...',
      click: () => importDataDialog()
    },
    {
      label: 'Open Database Location',
      click: () => {
        if (studyDb) shell.showItemInFolder(studyDb.dbPath)
      }
    },
    { type: 'separator' },
    {
      label: 'Exit Pomo Pomo',
      click: () => {
        app.quit()
      }
    }
  ])

  tray.setToolTip('Pomo Pomo — Focus & Study Tracker')
  tray.setContextMenu(contextMenu)
  tray.on('double-click', () => openStatsWindow())
}

function registerIpc() {
  ipcMain.handle('study:record-progress', (_event, payload) => {
    const res = studyDb.recordProgress(payload || {})
    broadcastStudyUpdate()
    return res
  })

  ipcMain.on('study:flush-sync', (event, payload) => {
    try {
      const res = studyDb.recordProgress(payload || {})
      broadcastStudyUpdate()
      event.returnValue = res
    } catch (err) {
      event.returnValue = { error: err.message }
    }
  })

  ipcMain.handle('study:get-today', () => {
    const summary = studyDb.getSummary(14)
    return {
      today: summary.today,
      currentStreak: summary.currentStreak,
      longestStreak: summary.longestStreak,
      dailyGoalMinutes: summary.dailyGoalMinutes,
      lastMode: summary.lastMode,
      appearance: summary.appearance
    }
  })

  ipcMain.handle('study:get-summary', (_event, payload) => {
    if (payload && typeof payload === 'object') {
      return studyDb.getSummary(payload.days, payload.heatmapDays)
    }
    return studyDb.getSummary(payload)
  })

  ipcMain.handle('study:set-setting', (_event, { key, value }) => {
    studyDb.setSetting(key, value)
    broadcastStudyUpdate()
    return true
  })

  ipcMain.handle('study:get-setting', (_event, { key, fallback }) => {
    return studyDb.getSetting(key, fallback)
  })

  ipcMain.handle('ui:toggle-stats', () => {
    toggleStatsWindow()
    return true
  })

  ipcMain.handle('ui:open-stats', () => {
    openStatsWindow()
    return true
  })

  ipcMain.handle('ui:reset-position', () => {
    resetWidgetPosition()
    return true
  })

  ipcMain.handle('shell:open-db-folder', () => {
    if (studyDb) shell.showItemInFolder(studyDb.dbPath)
    return true
  })

  ipcMain.handle('study:export-data', async () => {
    return exportDataDialog()
  })

  ipcMain.handle('study:import-data', async () => {
    return importDataDialog()
  })

  ipcMain.handle('app:quit', () => {
    app.quit()
  })

  ipcMain.handle('stats:minimize', () => {
    if (statsWindow && !statsWindow.isDestroyed()) statsWindow.minimize()
  })

  ipcMain.handle('stats:toggle-maximize', () => {
    if (!statsWindow || statsWindow.isDestroyed()) return false
    if (statsWindow.isMaximized()) {
      statsWindow.unmaximize()
      return false
    }
    statsWindow.maximize()
    return true
  })

  ipcMain.handle('stats:close', () => {
    if (statsWindow && !statsWindow.isDestroyed()) statsWindow.close()
  })

  ipcMain.handle('stats:is-maximized', () => {
    return Boolean(statsWindow && !statsWindow.isDestroyed() && statsWindow.isMaximized())
  })
}

async function exportDataDialog() {
  const parentWin = (statsWindow && !statsWindow.isDestroyed()) ? statsWindow : mainWindow
  const defaultName = `pomo-pomo-backup-${formatLocalDate(new Date())}.json`
  const { canceled, filePath } = await dialog.showSaveDialog(parentWin, {
    title: 'Export Pomo Pomo Study Data',
    defaultPath: path.join(app.getPath('documents'), defaultName),
    filters: [
      { name: 'Pomo Pomo JSON Backup', extensions: ['json'] },
      { name: 'SQLite Database', extensions: ['db'] }
    ]
  })
  if (canceled || !filePath) {
    return { canceled: true }
  }
  const result = studyDb.exportToFile(filePath)
  return { canceled: false, ...result }
}

async function importDataDialog() {
  const parentWin = (statsWindow && !statsWindow.isDestroyed()) ? statsWindow : mainWindow
  const { canceled, filePaths } = await dialog.showOpenDialog(parentWin, {
    title: 'Import Pomo Pomo Study Data',
    defaultPath: app.getPath('documents'),
    properties: ['openFile'],
    filters: [
      { name: 'Pomo Pomo Backup or SQLite DB', extensions: ['json', 'db'] }
    ]
  })
  if (canceled || !filePaths || filePaths.length === 0) {
    return { canceled: true }
  }

  const filePath = filePaths[0]
  const choice = await dialog.showMessageBox(parentWin, {
    type: 'question',
    title: 'Import Mode',
    message: 'How should the selected file be imported?',
    detail: `File: ${filePath}\n\nMerge adds missing sessions and preserves your existing history. Replace overwrites current study history (a backup is saved automatically).`,
    buttons: ['Merge', 'Replace', 'Cancel'],
    defaultId: 0,
    cancelId: 2
  })

  if (choice.response === 2) {
    return { canceled: true }
  }

  const strategy = choice.response === 1 ? 'replace' : 'merge'
  const result = studyDb.importFromFile(filePath, strategy)
  broadcastStudyUpdate()
  return { canceled: false, filePath, ...result }
}

function readConfiguredDbDir() {
  try {
    const configPath = app.isPackaged
      ? path.join(process.resourcesPath, 'db-location.txt')
      : path.join(__dirname, 'db-location.txt')
    if (!fs.existsSync(configPath)) return ''
    const buf = fs.readFileSync(configPath)
    let raw
    if (buf.length >= 2 && buf[0] === 0xff && buf[1] === 0xfe) {
      raw = buf.slice(2).toString('utf16le')
    } else {
      raw = buf.toString('utf8')
    }
    return raw.replace(/\0/g, '').trim().replace(/^"+|"+$/g, '')
  } catch {
    return ''
  }
}

function resolveDatabasePath() {
  const configuredDir = readConfiguredDbDir()
  if (configuredDir) {
    return path.join(configuredDir, 'study.db')
  }
  return path.join(app.getPath('userData'), 'study.db')
}

function migrateLegacyDatabase(targetDbPath) {
  if (fs.existsSync(targetDbPath)) return
  const appDataDir = app.getPath('appData')
  const candidates = [
    path.join(app.getPath('userData'), 'study.db'),
    path.join(appDataDir, 'pomo-pomo', 'study.db'),
    path.join(appDataDir, 'pomotro', 'study.db')
  ]
  for (const candidate of candidates) {
    if (path.resolve(candidate).toLowerCase() === path.resolve(targetDbPath).toLowerCase()) {
      continue
    }
    if (fs.existsSync(candidate)) {
      fs.mkdirSync(path.dirname(targetDbPath), { recursive: true })
      fs.copyFileSync(candidate, targetDbPath)
      return
    }
  }
}

app.whenReady().then(async () => {
  app.setName('Pomo Pomo')
  const dbPath = resolveDatabasePath()
  migrateLegacyDatabase(dbPath)

  studyDb = new StudyDB(dbPath)
  await studyDb.init()

  registerIpc()
  const primaryDisplay = screen.getPrimaryDisplay()
  createWindow(primaryDisplay)
  createTray()
})
