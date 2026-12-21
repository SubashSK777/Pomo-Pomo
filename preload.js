const { contextBridge, ipcRenderer } = require('electron')

contextBridge.exposeInMainWorld('pomotroAPI', {
  recordProgress: (payload) => ipcRenderer.invoke('study:record-progress', payload),
  flushSync: (payload) => ipcRenderer.sendSync('study:flush-sync', payload),
  getTodayStats: () => ipcRenderer.invoke('study:get-today'),
  getSummary: (days, heatmapDays) => ipcRenderer.invoke('study:get-summary', { days, heatmapDays }),
  setSetting: (key, value) => ipcRenderer.invoke('study:set-setting', { key, value }),
  getSetting: (key, fallback) => ipcRenderer.invoke('study:get-setting', { key, fallback }),
  toggleStatsWindow: () => ipcRenderer.invoke('ui:toggle-stats'),
  openStatsWindow: () => ipcRenderer.invoke('ui:open-stats'),
  resetTimerPosition: () => ipcRenderer.invoke('ui:reset-position'),
  startWidgetDrag: () => ipcRenderer.send('widget:drag-start'),
  endWidgetDrag: () => ipcRenderer.send('widget:drag-end'),
  isCursorInsideWidget: () => ipcRenderer.invoke('widget:is-cursor-inside'),
  openDbFolder: () => ipcRenderer.invoke('shell:open-db-folder'),
  exportData: () => ipcRenderer.invoke('study:export-data'),
  importData: () => ipcRenderer.invoke('study:import-data'),
  quitApp: () => ipcRenderer.invoke('app:quit'),
  minimizeStats: () => ipcRenderer.invoke('stats:minimize'),
  toggleMaximizeStats: () => ipcRenderer.invoke('stats:toggle-maximize'),
  closeStats: () => ipcRenderer.invoke('stats:close'),
  isStatsMaximized: () => ipcRenderer.invoke('stats:is-maximized'),
  startStatsDrag: () => ipcRenderer.send('stats:drag-start'),
  endStatsDrag: () => ipcRenderer.send('stats:drag-end'),
  onStatsMaximizedChanged: (callback) => {
    const handler = (_event, isMax) => callback(isMax)
    ipcRenderer.on('stats-window-maximized', handler)
    return () => ipcRenderer.removeListener('stats-window-maximized', handler)
  },
  onStudyDataUpdated: (callback) => {
    const handler = (_event, data) => callback(data)
    ipcRenderer.on('study-data-updated', handler)
    return () => ipcRenderer.removeListener('study-data-updated', handler)
  },
  getDriveStatus: () => ipcRenderer.invoke('gdrive:get-status'),
  saveDriveCredentials: (creds) => ipcRenderer.invoke('gdrive:save-credentials', creds),
  connectDrive: (creds) => ipcRenderer.invoke('gdrive:connect', creds),
  disconnectDrive: () => ipcRenderer.invoke('gdrive:disconnect'),
  setDriveAutoSync: (enabled) => ipcRenderer.invoke('gdrive:set-auto-sync', enabled),
  syncDriveNow: () => ipcRenderer.invoke('gdrive:sync-up'),
  restoreFromDrive: () => ipcRenderer.invoke('gdrive:restore'),
  openDriveConsole: () => ipcRenderer.invoke('gdrive:open-console'),
  openDriveFolder: () => ipcRenderer.invoke('gdrive:open-drive-folder'),
  onDriveStatusUpdated: (callback) => {
    const handler = (_event, status) => callback(status)
    ipcRenderer.on('gdrive-status-updated', handler)
    return () => ipcRenderer.removeListener('gdrive-status-updated', handler)
  },
  getTaskLists: () => ipcRenderer.invoke('gtasks:list-lists'),
  getTasks: (listId, showCompleted = true) => ipcRenderer.invoke('gtasks:list-tasks', { listId, showCompleted }),
  createTask: (listId, title, notes = '') => ipcRenderer.invoke('gtasks:create-task', { listId, title, notes }),
  toggleTaskStatus: (listId, taskId, completed) => ipcRenderer.invoke('gtasks:toggle-task', { listId, taskId, completed }),
  setActiveTask: (task) => ipcRenderer.invoke('gtasks:set-active', task || {})
})
