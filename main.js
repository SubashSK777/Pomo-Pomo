const { app, BrowserWindow, screen, Tray, Menu, shell, ipcMain, dialog } = require('electron')
const fs = require('fs')
const path = require('path')
const { StudyDB, formatLocalDate } = require('./db')
const { GoogleDriveSync } = require('./gdrive')

let mainWindow = null
let statsWindow = null
let tray = null
let studyDb = null
let driveSync = null
let keepOnTopInterval = null
let savePosTimer = null
let hasPendingDriveUpload = false
let driveSyncTimer = null
let quitSyncStarted = false
let backendReadyPromise = null

function getUnpackedIconPath(fileName) {
  const normal = path.join(__dirname, fileName)
  if (!app.isPackaged) return normal
  const unpacked = normal.replace(/app\.asar([\\/])/i, 'app.asar.unpacked$1')
  return fs.existsSync(unpacked) ? unpacked : normal
}

async function ensureBackendReady() {
  if (backendReadyPromise) {
    await backendReadyPromise
  }
}

const WIDGET_WIDTH = 368
const WIDGET_HEIGHT = 48
let dragInterval = null

function stopCursorDrag() {
  if (dragInterval) {
    clearInterval(dragInterval)
    dragInterval = null
  }
}

function startCursorDrag(win, fixedSize = null) {
  if (!win || win.isDestroyed()) return
  stopCursorDrag()
  const startCursor = screen.getCursorScreenPoint()
  const startBounds = win.getBounds()
  const w = fixedSize ? fixedSize.width : startBounds.width
  const h = fixedSize ? fixedSize.height : startBounds.height
  let lastX = startBounds.x
  let lastY = startBounds.y

  dragInterval = setInterval(() => {
    if (!win || win.isDestroyed()) {
      stopCursorDrag()
      return
    }
    const cur = screen.getCursorScreenPoint()
    const nextX = Math.round(startBounds.x + (cur.x - startCursor.x))
    const nextY = Math.round(startBounds.y + (cur.y - startCursor.y))
    if (nextX !== lastX || nextY !== lastY) {
      lastX = nextX
      lastY = nextY
      win.setBounds({ x: nextX, y: nextY, width: w, height: h })
    }
  }, 12)
}

const gotTheLock = app.requestSingleInstanceLock()
if (!gotTheLock) {
  app.quit()
} else {
  app.on('second-instance', () => {
    if (mainWindow && !mainWindow.isDestroyed()) {
      const wasVisible = mainWindow.isVisible()
      mainWindow.show()
      mainWindow.focus()
      if (wasVisible) {
        openStatsWindow()
      }
    } else {
      openStatsWindow()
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
    appearance: summary.appearance,
    activeTask: summary.activeTask
  }
  if (mainWindow && !mainWindow.isDestroyed()) {
    mainWindow.webContents.send('study-data-updated', payload)
  }
  if (statsWindow && !statsWindow.isDestroyed()) {
    statsWindow.webContents.send('study-data-updated', payload)
  }
}

function broadcastDriveStatus() {
  if (!driveSync) return
  const status = driveSync.getStatus()
  if (statsWindow && !statsWindow.isDestroyed()) {
    statsWindow.webContents.send('gdrive-status-updated', status)
  }
}

async function runDriveUpload() {
  if (!studyDb || !driveSync || !driveSync.isConnected()) return null
  if (driveSync.syncInFlight) return { skipped: true }
  studyDb.save()
  hasPendingDriveUpload = false
  broadcastDriveStatus()
  try {
    const res = await driveSync.syncUp(studyDb.dbPath)
    broadcastDriveStatus()
    return res
  } catch (err) {
    hasPendingDriveUpload = true
    broadcastDriveStatus()
    throw err
  }
}

function scheduleDriveAutoSync() {
  hasPendingDriveUpload = true
  if (!driveSync || !driveSync.isConnected() || !driveSync.getStatus().autoSync) return
  if (driveSyncTimer) clearTimeout(driveSyncTimer)
  driveSyncTimer = setTimeout(() => {
    driveSyncTimer = null
    runDriveUpload().catch((err) => {
      console.error('Google Drive auto-sync failed:', err.message)
    })
  }, 600)
}

async function syncFromDriveWithPrompt() {
  if (!driveSync || !driveSync.isConnected()) {
    throw new Error('Google Drive is not connected.')
  }
  const parentWin = (statsWindow && !statsWindow.isDestroyed()) ? statsWindow : mainWindow
  const tempPath = path.join(app.getPath('temp'), `pomo-pomo-drive-${Date.now()}.db`)
  try {
    broadcastDriveStatus()
    const dl = await driveSync.syncDown(tempPath)
    broadcastDriveStatus()
    if (!dl || !dl.found) {
      return { found: false }
    }

    const choice = await dialog.showMessageBox(parentWin, {
      type: 'question',
      title: 'Restore from Google Drive',
      message: 'How should the Google Drive database be applied?',
      detail: 'Merge adds missing sessions and preserves local history. Replace overwrites local study history with the Google Drive copy (a local backup is saved first).',
      buttons: ['Merge', 'Replace', 'Cancel'],
      defaultId: 0,
      cancelId: 2
    })

    if (choice.response === 2) {
      return { canceled: true }
    }

    const strategy = choice.response === 1 ? 'replace' : 'merge'
    const result = studyDb.importFromFile(tempPath, strategy)
    broadcastStudyUpdate()
    broadcastDriveStatus()
    return { canceled: false, found: true, ...result }
  } finally {
    if (fs.existsSync(tempPath)) {
      fs.unlinkSync(tempPath)
    }
  }
}

async function startupCloudMerge() {
  if (!driveSync || !driveSync.isConnected() || !driveSync.getStatus().autoSync) return
  const tempPath = path.join(app.getPath('temp'), `pomo-pomo-startup-${Date.now()}.db`)
  try {
    const dl = await driveSync.syncDown(tempPath)
    if (dl && dl.found) {
      const merged = studyDb.importFromFile(tempPath, 'merge')
      if (merged.sessionsImported > 0 || merged.sessionsUpdated > 0) {
        broadcastStudyUpdate()
      }
    }
    broadcastDriveStatus()
  } catch (err) {
    console.error('Startup Google Drive sync skipped:', err.message)
    broadcastDriveStatus()
  } finally {
    if (fs.existsSync(tempPath)) {
      try { fs.unlinkSync(tempPath) } catch {}
    }
  }
}

function getDefaultWidgetBounds(display) {
  const { x: areaX, y: areaY, width: screenWidth } = display.workArea
  return {
    x: Math.round(areaX + (screenWidth - WIDGET_WIDTH) / 2),
    y: Math.round(areaY + 10)
  }
}

function getInitialWidgetBounds(display) {
  const defaults = getDefaultWidgetBounds(display)
  if (!studyDb) return defaults

  // Migrate legacy corner coordinates once to the centered slim placement
  if (!studyDb.getSetting('widget_top_center_v120', '')) {
    studyDb.setSetting('widget_top_center_v120', '1')
    studyDb.setSetting('widget_x', String(defaults.x))
    studyDb.setSetting('widget_y', String(defaults.y))
    return defaults
  }

  const savedX = Number(studyDb.getSetting('widget_x', ''))
  const savedY = Number(studyDb.getSetting('widget_y', ''))
  if (!Number.isFinite(savedX) || !Number.isFinite(savedY) || studyDb.getSetting('widget_x', '') === '') {
    return defaults
  }

  const displays = screen.getAllDisplays()
  const matchingDisplay = displays.find((d) => {
    const b = d.workArea
    return savedX + WIDGET_WIDTH / 2 >= b.x && savedX + WIDGET_WIDTH / 2 <= b.x + b.width &&
      savedY >= b.y - 8 && savedY <= b.y + b.height
  })

  if (!matchingDisplay) return defaults

  const b = matchingDisplay.workArea
  const clampedX = Math.max(b.x + 8, Math.min(b.x + b.width - WIDGET_WIDTH - 8, Math.round(savedX)))
  const clampedY = Math.max(b.y + 6, Math.min(b.y + b.height - WIDGET_HEIGHT - 6, Math.round(savedY)))
  return { x: clampedX, y: clampedY }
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
    thickFrame: false,
    hasShadow: false,
    roundedCorners: false,
    backgroundColor: '#00000000',
    resizable: false,
    alwaysOnTop: true,
    x,
    y,
    skipTaskbar: true,
    icon: getUnpackedIconPath('icon.png'),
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
    if (dragInterval) {
      clearInterval(dragInterval)
      dragInterval = null
    }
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
  const width = Math.min(848, Math.max(720, screenWidth - 40))
  const height = Math.min(640, Math.max(570, screenHeight - 50))
  const x = Math.max(16, Math.round((screenWidth - width) / 2))
  const y = Math.max(16, Math.round((screenHeight - height) / 2))

  statsWindow = new BrowserWindow({
    width,
    height,
    minWidth: 720,
    minHeight: 570,
    x,
    y,
    transparent: true,
    frame: false,
    thickFrame: false,
    hasShadow: false,
    title: 'Pomo Pomo — Focus Studio',
    icon: getUnpackedIconPath('icon.png'),
    backgroundColor: '#00000000',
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
  const iconPath = getUnpackedIconPath('icon.png')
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
  tray.on('click', () => toggleStatsWindow())
  tray.on('double-click', () => openStatsWindow())
}

function registerIpc() {
  ipcMain.handle('study:record-progress', async (_event, payload) => {
    await ensureBackendReady()
    const p = payload || {}
    const res = studyDb.recordProgress(p)
    broadcastStudyUpdate()
    if ((Number(p.deltaSeconds) || 0) > 0 || p.completedPomodoro) {
      hasPendingDriveUpload = true
    }
    if (p.completedPomodoro || p.sessionEnded) {
      scheduleDriveAutoSync()
    }
    return res
  })

  ipcMain.on('study:flush-sync', (event, payload) => {
    if (!studyDb) {
      event.returnValue = { skipped: true }
      return
    }
    try {
      const p = payload || {}
      const res = studyDb.recordProgress(p)
      broadcastStudyUpdate()
      if ((Number(p.deltaSeconds) || 0) > 0 || p.completedPomodoro) {
        hasPendingDriveUpload = true
      }
      event.returnValue = res
    } catch (err) {
      event.returnValue = { error: err.message }
    }
  })

  ipcMain.handle('study:get-today', async () => {
    await ensureBackendReady()
    const summary = studyDb.getSummary(14)
    return {
      today: summary.today,
      currentStreak: summary.currentStreak,
      longestStreak: summary.longestStreak,
      dailyGoalMinutes: summary.dailyGoalMinutes,
      lastMode: summary.lastMode,
      appearance: summary.appearance,
      activeTask: summary.activeTask
    }
  })

  ipcMain.handle('study:get-summary', async (_event, payload) => {
    await ensureBackendReady()
    if (payload && typeof payload === 'object') {
      return studyDb.getSummary(payload.days, payload.heatmapDays)
    }
    return studyDb.getSummary(payload)
  })

  ipcMain.handle('study:set-setting', async (_event, { key, value }) => {
    await ensureBackendReady()
    studyDb.setSetting(key, value)
    broadcastStudyUpdate()
    return true
  })

  ipcMain.handle('study:get-setting', async (_event, { key, fallback }) => {
    await ensureBackendReady()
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

  ipcMain.on('widget:drag-start', () => {
    startCursorDrag(mainWindow, { width: WIDGET_WIDTH, height: WIDGET_HEIGHT })
  })

  ipcMain.on('widget:drag-end', () => {
    stopCursorDrag()
    if (mainWindow && !mainWindow.isDestroyed() && studyDb) {
      const b = mainWindow.getBounds()
      studyDb.setSetting('widget_x', String(b.x))
      studyDb.setSetting('widget_y', String(b.y))
    }
  })

  ipcMain.on('stats:drag-start', () => {
    if (!statsWindow || statsWindow.isDestroyed() || statsWindow.isMaximized()) return
    startCursorDrag(statsWindow)
  })

  ipcMain.on('stats:drag-end', () => {
    stopCursorDrag()
  })

  ipcMain.handle('widget:is-cursor-inside', () => {
    if (!mainWindow || mainWindow.isDestroyed()) return false
    const cursor = screen.getCursorScreenPoint()
    const b = mainWindow.getBounds()
    return cursor.x >= b.x && cursor.x <= b.x + b.width && cursor.y >= b.y && cursor.y <= b.y + b.height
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

  ipcMain.handle('gdrive:get-status', async () => {
    await ensureBackendReady()
    return driveSync.getStatus()
  })

  ipcMain.handle('gdrive:save-credentials', async (_event, creds) => {
    await ensureBackendReady()
    const status = driveSync.saveCredentials(creds || {})
    broadcastDriveStatus()
    return status
  })

  ipcMain.handle('gdrive:connect', async (_event, creds) => {
    await ensureBackendReady()
    const status = await driveSync.connect(creds || null)
    broadcastDriveStatus()
    return status
  })

  ipcMain.handle('gdrive:disconnect', async () => {
    await ensureBackendReady()
    const status = driveSync.disconnect()
    broadcastDriveStatus()
    return status
  })

  ipcMain.handle('gdrive:set-auto-sync', async (_event, enabled) => {
    await ensureBackendReady()
    const status = driveSync.setAutoSync(enabled)
    broadcastDriveStatus()
    return status
  })

  ipcMain.handle('gdrive:sync-up', async () => {
    await ensureBackendReady()
    return runDriveUpload()
  })

  ipcMain.handle('gdrive:restore', async () => {
    await ensureBackendReady()
    return syncFromDriveWithPrompt()
  })

  ipcMain.handle('gdrive:open-console', () => {
    shell.openExternal('https://console.cloud.google.com/apis/credentials')
    return true
  })

  ipcMain.handle('gdrive:open-drive-folder', async () => {
    await ensureBackendReady()
    const st = driveSync.getStatus()
    const url = st.folderId
      ? `https://drive.google.com/drive/folders/${encodeURIComponent(st.folderId)}`
      : 'https://drive.google.com'
    shell.openExternal(url)
    return true
  })

  ipcMain.handle('gtasks:list-lists', async () => {
    await ensureBackendReady()
    return driveSync.getTaskLists()
  })

  ipcMain.handle('gtasks:list-tasks', async (_event, payload = {}) => {
    await ensureBackendReady()
    return driveSync.getTasks(payload.listId || '@default', payload.showCompleted !== false)
  })

  ipcMain.handle('gtasks:create-task', async (_event, payload = {}) => {
    await ensureBackendReady()
    return driveSync.createTask(payload.listId || '@default', {
      title: payload.title || '',
      notes: payload.notes || ''
    })
  })

  ipcMain.handle('gtasks:toggle-task', async (_event, payload = {}) => {
    await ensureBackendReady()
    const updated = await driveSync.updateTaskStatus(
      payload.listId || '@default',
      payload.taskId,
      Boolean(payload.completed)
    )
    if (Boolean(payload.completed) && studyDb.getSetting('active_task_id', '') === payload.taskId) {
      studyDb.setSetting('active_task_id', '')
      studyDb.setSetting('active_task_title', '')
      broadcastStudyUpdate()
    }
    return updated
  })

  ipcMain.handle('gtasks:set-active', async (_event, payload = {}) => {
    await ensureBackendReady()
    studyDb.setSetting('active_task_list_id', String(payload.listId || '@default'))
    studyDb.setSetting('active_task_id', String(payload.id || ''))
    studyDb.setSetting('active_task_title', String(payload.title || ''))
    broadcastStudyUpdate()
    return {
      listId: studyDb.getSetting('active_task_list_id', '@default'),
      id: studyDb.getSetting('active_task_id', ''),
      title: studyDb.getSetting('active_task_title', '')
    }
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

async function initBackend(primaryDisplay) {
  const dbPath = resolveDatabasePath()
  migrateLegacyDatabase(dbPath)

  const db = new StudyDB(dbPath)
  await db.init()
  studyDb = db

  driveSync = new GoogleDriveSync({
    userDataDir: app.getPath('userData'),
    bundledConfigPath: path.join(__dirname, 'gdrive-oauth.json')
  })

  if (mainWindow && !mainWindow.isDestroyed()) {
    const savedBounds = getInitialWidgetBounds(primaryDisplay)
    const curBounds = mainWindow.getBounds()
    if (savedBounds.x !== curBounds.x || savedBounds.y !== curBounds.y) {
      mainWindow.setBounds({ x: savedBounds.x, y: savedBounds.y, width: WIDGET_WIDTH, height: WIDGET_HEIGHT })
    }
  }

  broadcastStudyUpdate()
  broadcastDriveStatus()
  startupCloudMerge()
}

app.whenReady().then(() => {
  app.setName('Pomo Pomo')
  const primaryDisplay = screen.getPrimaryDisplay()
  registerIpc()
  backendReadyPromise = initBackend(primaryDisplay).catch((err) => {
    console.error('Failed to initialize backend:', err)
  })
  createWindow(primaryDisplay)
  createTray()
})

app.on('before-quit', (event) => {
  if (driveSyncTimer) {
    clearTimeout(driveSyncTimer)
    driveSyncTimer = null
  }
  if (!quitSyncStarted && hasPendingDriveUpload && driveSync && driveSync.isConnected() && driveSync.getStatus().autoSync) {
    event.preventDefault()
    quitSyncStarted = true
    Promise.race([
      runDriveUpload().catch(() => null),
      new Promise((resolve) => setTimeout(resolve, 4000))
    ]).finally(() => {
      app.quit()
    })
  }
})
