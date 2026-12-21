const crypto = require('crypto')
const fs = require('fs')
const http = require('http')
const https = require('https')
const path = require('path')
const { safeStorage, shell } = require('electron')

const DRIVE_SCOPE = 'https://www.googleapis.com/auth/drive.file https://www.googleapis.com/auth/tasks https://www.googleapis.com/auth/userinfo.email'
const FOLDER_NAME = 'Pomo Pomo'
const REMOTE_FILE_NAME = 'study.db'
const TASKS_API_BASE = 'https://tasks.googleapis.com/tasks/v1'

function base64Url(buf) {
  return Buffer.from(buf).toString('base64').replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '')
}

function escapeDriveQuery(val) {
  return String(val || '').replace(/\\/g, '\\\\').replace(/'/g, "\\'")
}

function httpsRequest(urlString, options = {}, bodyBuffer = null, timeoutMs = 20000) {
  return new Promise((resolve, reject) => {
    const parsed = new URL(urlString)
    const req = https.request(
      {
        hostname: parsed.hostname,
        port: parsed.port || 443,
        path: parsed.pathname + parsed.search,
        method: options.method || 'GET',
        headers: options.headers || {}
      },
      (res) => {
        const chunks = []
        res.on('data', (chunk) => chunks.push(chunk))
        res.on('end', () => {
          const buffer = Buffer.concat(chunks)
          resolve({
            status: res.statusCode || 0,
            headers: res.headers,
            buffer,
            text: () => buffer.toString('utf8')
          })
        })
      }
    )

    req.setTimeout(timeoutMs, () => {
      req.destroy(new Error('Request timed out'))
    })
    req.on('error', reject)

    if (bodyBuffer) {
      req.write(bodyBuffer)
    }
    req.end()
  })
}

async function postForm(urlString, params) {
  const body = new URLSearchParams(params).toString()
  const res = await httpsRequest(
    urlString,
    {
      method: 'POST',
      headers: {
        'Content-Type': 'application/x-www-form-urlencoded',
        'Content-Length': Buffer.byteLength(body)
      }
    },
    Buffer.from(body, 'utf8')
  )

  let json = null
  try {
    json = JSON.parse(res.text())
  } catch {
    json = null
  }
  return { status: res.status, json, raw: res.text() }
}

function renderOAuthCallbackHtml(success, detail) {
  const title = success ? 'Google Connected' : 'Connection Failed'
  const accent = success ? '#22c55e' : '#f43f5e'
  const safeDetail = String(detail || '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')

  return `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <title>Pomo Pomo — ${title}</title>
  <style>
    body {
      margin: 0;
      min-height: 100vh;
      display: grid;
      place-items: center;
      background: #0d1118;
      color: #f8fafc;
      font-family: 'Segoe UI', system-ui, sans-serif;
    }
    .card {
      max-width: 420px;
      padding: 28px 32px;
      border-radius: 14px;
      background: #141a25;
      border: 1px solid rgba(255,255,255,0.12);
      text-align: center;
      box-shadow: 0 18px 40px rgba(0,0,0,0.45);
    }
    .badge {
      display: inline-block;
      padding: 4px 12px;
      border-radius: 999px;
      font-size: 12px;
      font-weight: 700;
      color: ${accent};
      background: rgba(255,255,255,0.06);
      border: 1px solid ${accent};
      margin-bottom: 12px;
    }
    h1 { font-size: 20px; margin: 0 0 8px; }
    p { font-size: 13.5px; color: #94a3b8; margin: 0; line-height: 1.5; }
  </style>
</head>
<body>
  <div class="card">
    <div class="badge">${success ? 'CONNECTED' : 'ERROR'}</div>
    <h1>${title}</h1>
    <p>${safeDetail}</p>
  </div>
</body>
</html>`
}

class GoogleDriveSync {
  constructor({ userDataDir, bundledConfigPath = null }) {
    this.authFilePath = path.join(userDataDir, 'gdrive-auth.dat')
    this.bundledConfigPath = bundledConfigPath
    this.state = this._loadState()
    this.syncInFlight = false
  }

  _readBundledCredentials() {
    if (!this.bundledConfigPath || !fs.existsSync(this.bundledConfigPath)) {
      return { clientId: '', clientSecret: '' }
    }
    try {
      const parsed = JSON.parse(fs.readFileSync(this.bundledConfigPath, 'utf8'))
      return {
        clientId: String(parsed.clientId || parsed.client_id || '').trim(),
        clientSecret: String(parsed.clientSecret || parsed.client_secret || '').trim()
      }
    } catch {
      return { clientId: '', clientSecret: '' }
    }
  }

  _defaultState() {
    return {
      clientId: '',
      clientSecret: '',
      accessToken: '',
      refreshToken: '',
      expiresAt: 0,
      email: '',
      folderId: '',
      fileId: '',
      autoSync: true,
      grantedScope: '',
      lastSyncAt: null,
      lastSyncError: ''
    }
  }

  _loadState() {
    const base = this._defaultState()
    if (!fs.existsSync(this.authFilePath)) {
      return base
    }
    try {
      const raw = fs.readFileSync(this.authFilePath, 'utf8')
      const wrapper = JSON.parse(raw)
      let jsonStr = ''
      if (wrapper && wrapper.encrypted && wrapper.data && safeStorage.isEncryptionAvailable()) {
        jsonStr = safeStorage.decryptString(Buffer.from(wrapper.data, 'base64'))
      } else if (wrapper && wrapper.data) {
        jsonStr = Buffer.from(wrapper.data, 'base64').toString('utf8')
      } else {
        return { ...base, ...wrapper }
      }
      return { ...base, ...JSON.parse(jsonStr) }
    } catch {
      return base
    }
  }

  _saveState() {
    const dir = path.dirname(this.authFilePath)
    if (!fs.existsSync(dir)) {
      fs.mkdirSync(dir, { recursive: true })
    }
    const payload = JSON.stringify(this.state)
    let wrapper
    if (safeStorage.isEncryptionAvailable()) {
      wrapper = {
        encrypted: true,
        data: safeStorage.encryptString(payload).toString('base64')
      }
    } else {
      wrapper = {
        encrypted: false,
        data: Buffer.from(payload, 'utf8').toString('base64')
      }
    }
    const tmp = `${this.authFilePath}.tmp`
    fs.writeFileSync(tmp, JSON.stringify(wrapper), 'utf8')
    fs.renameSync(tmp, this.authFilePath)
  }

  _getEffectiveCredentials() {
    const bundled = this._readBundledCredentials()
    return {
      clientId: this.state.clientId || bundled.clientId || process.env.POMO_GDRIVE_CLIENT_ID || '',
      clientSecret: this.state.clientSecret || bundled.clientSecret || process.env.POMO_GDRIVE_CLIENT_SECRET || '',
      isBundled: Boolean(bundled.clientId || process.env.POMO_GDRIVE_CLIENT_ID)
    }
  }

  isConnected() {
    return Boolean(this.state.refreshToken)
  }

  getStatus() {
    const creds = this._getEffectiveCredentials()
    const masked = creds.clientId
      ? (creds.clientId.length > 22
          ? `${creds.clientId.slice(0, 12)}...${creds.clientId.slice(-10)}`
          : creds.clientId)
      : ''

    return {
      connected: this.isConnected(),
      tasksAuthorized: this._hasTasksScope(),
      email: this.state.email || '',
      hasClientId: Boolean(creds.clientId),
      clientIdMasked: masked,
      isBundledClient: creds.isBundled,
      autoSync: this.state.autoSync !== false,
      lastSyncAt: this.state.lastSyncAt || null,
      lastSyncError: this.state.lastSyncError || '',
      syncing: this.syncInFlight,
      folderId: this.state.folderId || '',
      folderName: FOLDER_NAME,
      fileName: REMOTE_FILE_NAME
    }
  }

  saveCredentials({ clientId = '', clientSecret = '' }) {
    this.state.clientId = String(clientId || '').trim()
    this.state.clientSecret = String(clientSecret || '').trim()
    this._saveState()
    return this.getStatus()
  }

  setAutoSync(enabled) {
    this.state.autoSync = Boolean(enabled)
    this._saveState()
    return this.getStatus()
  }

  disconnect() {
    this.state.accessToken = ''
    this.state.refreshToken = ''
    this.state.expiresAt = 0
    this.state.email = ''
    this.state.folderId = ''
    this.state.fileId = ''
    this.state.grantedScope = ''
    this.state.lastSyncError = ''
    this._saveState()
    return this.getStatus()
  }

  async connect(overrideCreds = null) {
    if (overrideCreds && typeof overrideCreds === 'object' && overrideCreds.clientId) {
      this.saveCredentials(overrideCreds)
    }

    const { clientId, clientSecret } = this._getEffectiveCredentials()
    if (!clientId) {
      throw new Error('Google Drive OAuth credentials are not configured in gdrive-oauth.json yet.')
    }

    const codeVerifier = base64Url(crypto.randomBytes(32))
    const codeChallenge = base64Url(crypto.createHash('sha256').update(codeVerifier).digest())
    const expectedState = base64Url(crypto.randomBytes(16))

    const authCode = await new Promise((resolve, reject) => {
      let settled = false
      const server = http.createServer((req, res) => {
        try {
          const reqUrl = new URL(req.url, 'http://127.0.0.1')
          if (reqUrl.pathname !== '/oauth2callback') {
            res.writeHead(404)
            res.end('Not found')
            return
          }

          const err = reqUrl.searchParams.get('error')
          const state = reqUrl.searchParams.get('state')
          const code = reqUrl.searchParams.get('code')

          if (err) {
            const html = renderOAuthCallbackHtml(false, `Google sign-in was cancelled or denied (${err}).`)
            res.writeHead(400, { 'Content-Type': 'text/html; charset=utf-8' })
            res.end(html)
            if (!settled) {
              settled = true
              clearTimeout(timer)
              server.close()
              reject(new Error(`Google authorization failed: ${err}`))
            }
            return
          }

          if (!code || state !== expectedState) {
            const html = renderOAuthCallbackHtml(false, 'Invalid authorization state. Please try connecting again.')
            res.writeHead(400, { 'Content-Type': 'text/html; charset=utf-8' })
            res.end(html)
            if (!settled) {
              settled = true
              clearTimeout(timer)
              server.close()
              reject(new Error('Invalid OAuth state received.'))
            }
            return
          }

          const html = renderOAuthCallbackHtml(
            true,
            'Pomo Pomo now has access to its "Pomo Pomo" folder in your Google Drive. You can close this tab and return to the app.'
          )
          res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' })
          res.end(html)

          if (!settled) {
            settled = true
            clearTimeout(timer)
            server.close()
            resolve({ code, redirectUri })
          }
        } catch (err) {
          res.writeHead(500)
          res.end('Internal error')
          if (!settled) {
            settled = true
            clearTimeout(timer)
            server.close()
            reject(err)
          }
        }
      })

      let redirectUri = ''
      const timer = setTimeout(() => {
        if (!settled) {
          settled = true
          server.close()
          reject(new Error('Google sign-in timed out after 3 minutes.'))
        }
      }, 180000)

      server.on('error', (err) => {
        if (!settled) {
          settled = true
          clearTimeout(timer)
          reject(err)
        }
      })

      server.listen(0, '127.0.0.1', () => {
        const addr = server.address()
        redirectUri = `http://127.0.0.1:${addr.port}/oauth2callback`
        const authUrl = new URL('https://accounts.google.com/o/oauth2/v2/auth')
        authUrl.searchParams.set('client_id', clientId)
        authUrl.searchParams.set('redirect_uri', redirectUri)
        authUrl.searchParams.set('response_type', 'code')
        authUrl.searchParams.set('scope', DRIVE_SCOPE)
        authUrl.searchParams.set('access_type', 'offline')
        authUrl.searchParams.set('prompt', 'select_account consent')
        authUrl.searchParams.set('code_challenge', codeChallenge)
        authUrl.searchParams.set('code_challenge_method', 'S256')
        authUrl.searchParams.set('state', expectedState)
        shell.openExternal(authUrl.toString())
      })
    })

    const tokenParams = {
      code: authCode.code,
      client_id: clientId,
      redirect_uri: authCode.redirectUri,
      grant_type: 'authorization_code',
      code_verifier: codeVerifier
    }
    if (clientSecret) {
      tokenParams.client_secret = clientSecret
    }

    const tokenRes = await postForm('https://oauth2.googleapis.com/token', tokenParams)
    if (tokenRes.status < 200 || tokenRes.status >= 300 || !tokenRes.json || !tokenRes.json.access_token) {
      const msg = (tokenRes.json && (tokenRes.json.error_description || tokenRes.json.error)) || 'Failed to exchange authorization code.'
      throw new Error(msg)
    }

    this.state.accessToken = tokenRes.json.access_token
    if (tokenRes.json.refresh_token) {
      this.state.refreshToken = tokenRes.json.refresh_token
    }
    if (tokenRes.json.scope) {
      this.state.grantedScope = String(tokenRes.json.scope)
    } else {
      this.state.grantedScope = DRIVE_SCOPE
    }
    this.state.expiresAt = Date.now() + Math.max(60, Number(tokenRes.json.expires_in || 3600) - 60) * 1000
    this.state.lastSyncError = ''

    try {
      const infoRes = await httpsRequest('https://www.googleapis.com/oauth2/v2/userinfo', {
        method: 'GET',
        headers: { Authorization: `Bearer ${this.state.accessToken}` }
      })
      if (infoRes.status >= 200 && infoRes.status < 300) {
        const info = JSON.parse(infoRes.text())
        if (info && info.email) this.state.email = String(info.email)
      }
    } catch {
      // Optional user email fetch
    }

    this._saveState()
    return this.getStatus()
  }

  async getValidAccessToken() {
    if (!this.state.refreshToken) {
      throw new Error('Google Drive is not connected.')
    }
    if (this.state.accessToken && Date.now() < Number(this.state.expiresAt || 0)) {
      return this.state.accessToken
    }

    const { clientId, clientSecret } = this._getEffectiveCredentials()
    if (!clientId) {
      throw new Error('Missing Google OAuth Client ID.')
    }

    const params = {
      client_id: clientId,
      refresh_token: this.state.refreshToken,
      grant_type: 'refresh_token'
    }
    if (clientSecret) {
      params.client_secret = clientSecret
    }

    const res = await postForm('https://oauth2.googleapis.com/token', params)
    if (res.status < 200 || res.status >= 300 || !res.json || !res.json.access_token) {
      const errCode = res.json && res.json.error
      if (errCode === 'invalid_grant') {
        this.disconnect()
        throw new Error('Google Drive authorization expired or was revoked. Please reconnect.')
      }
      const msg = (res.json && (res.json.error_description || errCode)) || 'Failed to refresh Google Drive access token.'
      throw new Error(msg)
    }

    this.state.accessToken = res.json.access_token
    this.state.expiresAt = Date.now() + Math.max(60, Number(res.json.expires_in || 3600) - 60) * 1000
    this._saveState()
    return this.state.accessToken
  }

  async _driveJson(urlString, accessToken, options = {}, bodyObj = null) {
    const headers = {
      Authorization: `Bearer ${accessToken}`,
      ...(options.headers || {})
    }
    let bodyBuffer = null
    if (bodyObj !== null) {
      const jsonText = JSON.stringify(bodyObj)
      bodyBuffer = Buffer.from(jsonText, 'utf8')
      headers['Content-Type'] = 'application/json; charset=utf-8'
      headers['Content-Length'] = bodyBuffer.length
    }
    const res = await httpsRequest(urlString, { method: options.method || 'GET', headers }, bodyBuffer)
    let json = null
    try {
      json = JSON.parse(res.text())
    } catch {
      json = null
    }
    return { status: res.status, json, raw: res.text() }
  }

  async ensureAppFolder(accessToken) {
    if (this.state.folderId) {
      const verify = await this._driveJson(
        `https://www.googleapis.com/drive/v3/files/${encodeURIComponent(this.state.folderId)}?fields=id,name,trashed`,
        accessToken
      )
      if (verify.status === 200 && verify.json && !verify.json.trashed) {
        return this.state.folderId
      }
      this.state.folderId = ''
      this.state.fileId = ''
    }

    const q = `name = '${escapeDriveQuery(FOLDER_NAME)}' and mimeType = 'application/vnd.google-apps.folder' and trashed = false`
    const listUrl = `https://www.googleapis.com/drive/v3/files?q=${encodeURIComponent(q)}&fields=files(id,name)&spaces=drive&pageSize=1`
    const listRes = await this._driveJson(listUrl, accessToken)
    if (listRes.status === 200 && listRes.json && Array.isArray(listRes.json.files) && listRes.json.files.length > 0) {
      this.state.folderId = listRes.json.files[0].id
      this._saveState()
      return this.state.folderId
    }

    const createRes = await this._driveJson(
      'https://www.googleapis.com/drive/v3/files?fields=id,name',
      accessToken,
      { method: 'POST' },
      { name: FOLDER_NAME, mimeType: 'application/vnd.google-apps.folder' }
    )
    if (createRes.status < 200 || createRes.status >= 300 || !createRes.json || !createRes.json.id) {
      const msg = (createRes.json && createRes.json.error && createRes.json.error.message) || 'Could not create "Pomo Pomo" folder in Google Drive.'
      throw new Error(msg)
    }

    this.state.folderId = createRes.json.id
    this._saveState()
    return this.state.folderId
  }

  async findRemoteDbFile(accessToken, folderId) {
    if (this.state.fileId) {
      const verify = await this._driveJson(
        `https://www.googleapis.com/drive/v3/files/${encodeURIComponent(this.state.fileId)}?fields=id,name,trashed,modifiedTime,size`,
        accessToken
      )
      if (verify.status === 200 && verify.json && !verify.json.trashed) {
        return verify.json
      }
      this.state.fileId = ''
    }

    const q = `name = '${escapeDriveQuery(REMOTE_FILE_NAME)}' and '${escapeDriveQuery(folderId)}' in parents and trashed = false`
    const listUrl = `https://www.googleapis.com/drive/v3/files?q=${encodeURIComponent(q)}&fields=files(id,name,modifiedTime,size)&spaces=drive&orderBy=modifiedTime desc&pageSize=1`
    const listRes = await this._driveJson(listUrl, accessToken)
    if (listRes.status === 200 && listRes.json && Array.isArray(listRes.json.files) && listRes.json.files.length > 0) {
      this.state.fileId = listRes.json.files[0].id
      this._saveState()
      return listRes.json.files[0]
    }
    return null
  }

  async syncUp(localDbPath) {
    if (!fs.existsSync(localDbPath)) {
      throw new Error('Local study.db file does not exist yet.')
    }
    if (this.syncInFlight) {
      return { skipped: true }
    }
    this.syncInFlight = true
    try {
      const token = await this.getValidAccessToken()
      const folderId = await this.ensureAppFolder(token)
      const existing = await this.findRemoteDbFile(token, folderId)
      const dbBytes = fs.readFileSync(localDbPath)

      const boundary = `pomo_pomo_${crypto.randomBytes(12).toString('hex')}`
      const metadata = existing
        ? { name: REMOTE_FILE_NAME }
        : { name: REMOTE_FILE_NAME, parents: [folderId] }

      const preamble = Buffer.from(
        `--${boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n${JSON.stringify(metadata)}\r\n--${boundary}\r\nContent-Type: application/x-sqlite3\r\n\r\n`,
        'utf8'
      )
      const closing = Buffer.from(`\r\n--${boundary}--\r\n`, 'utf8')
      const multipartBody = Buffer.concat([preamble, dbBytes, closing])

      const uploadUrl = existing
        ? `https://www.googleapis.com/upload/drive/v3/files/${encodeURIComponent(existing.id)}?uploadType=multipart&fields=id,name,modifiedTime,size`
        : 'https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart&fields=id,name,modifiedTime,size'

      const res = await httpsRequest(
        uploadUrl,
        {
          method: existing ? 'PATCH' : 'POST',
          headers: {
            Authorization: `Bearer ${token}`,
            'Content-Type': `multipart/related; boundary=${boundary}`,
            'Content-Length': multipartBody.length
          }
        },
        multipartBody,
        30000
      )

      let json = null
      try {
        json = JSON.parse(res.text())
      } catch {
        json = null
      }

      if (res.status < 200 || res.status >= 300 || !json || !json.id) {
        const msg = (json && json.error && json.error.message) || `Google Drive upload failed (HTTP ${res.status}).`
        throw new Error(msg)
      }

      this.state.fileId = json.id
      this.state.lastSyncAt = new Date().toISOString()
      this.state.lastSyncError = ''
      this._saveState()

      return {
        skipped: false,
        fileId: json.id,
        folderId,
        modifiedTime: json.modifiedTime,
        size: dbBytes.length,
        lastSyncAt: this.state.lastSyncAt
      }
    } catch (err) {
      this.state.lastSyncError = err.message
      this._saveState()
      throw err
    } finally {
      this.syncInFlight = false
    }
  }

  async syncDown(tempTargetPath) {
    if (this.syncInFlight) {
      return { skipped: true }
    }
    this.syncInFlight = true
    try {
      const token = await this.getValidAccessToken()
      const folderId = await this.ensureAppFolder(token)
      const remoteFile = await this.findRemoteDbFile(token, folderId)
      if (!remoteFile || !remoteFile.id) {
        return { found: false }
      }

      const res = await httpsRequest(
        `https://www.googleapis.com/drive/v3/files/${encodeURIComponent(remoteFile.id)}?alt=media`,
        {
          method: 'GET',
          headers: { Authorization: `Bearer ${token}` }
        },
        null,
        30000
      )

      if (res.status < 200 || res.status >= 300) {
        throw new Error(`Failed to download study.db from Google Drive (HTTP ${res.status}).`)
      }

      const header = res.buffer.slice(0, 16).toString('utf8')
      if (!header.startsWith('SQLite format 3')) {
        throw new Error('Downloaded file from Google Drive is not a valid SQLite database.')
      }

      fs.mkdirSync(path.dirname(tempTargetPath), { recursive: true })
      fs.writeFileSync(tempTargetPath, res.buffer)

      this.state.lastSyncAt = new Date().toISOString()
      this.state.lastSyncError = ''
      this._saveState()

      return {
        found: true,
        filePath: tempTargetPath,
        fileId: remoteFile.id,
        modifiedTime: remoteFile.modifiedTime,
        size: res.buffer.length,
        lastSyncAt: this.state.lastSyncAt
      }
    } catch (err) {
      this.state.lastSyncError = err.message
      this._saveState()
      throw err
    } finally {
      this.syncInFlight = false
    }
  }

  _hasTasksScope() {
    if (!this.isConnected()) return false
    const scope = String(this.state.grantedScope || '')
    if (!scope) return true
    return scope.includes('https://www.googleapis.com/auth/tasks')
  }

  async _tasksRequest(pathSuffix, options = {}, bodyObj = null) {
    const token = await this.getValidAccessToken()
    const url = `${TASKS_API_BASE}${pathSuffix}`
    const res = await this._driveJson(url, token, options, bodyObj)
    if (res.status >= 200 && res.status < 300) {
      return res.json || {}
    }

    const msg = (res.json && res.json.error && res.json.error.message) || `Google Tasks HTTP ${res.status}`
    if (res.status === 403 && /scope|permission|insufficient/i.test(msg)) {
      this.state.grantedScope = 'https://www.googleapis.com/auth/drive.file'
      this._saveState()
      throw new Error('Google Tasks permission is missing on this connection. Click Reconnect to authorize Tasks.')
    }
    throw new Error(msg)
  }

  async getTaskLists() {
    const data = await this._tasksRequest('/users/@me/lists?maxResults=50')
    return Array.isArray(data.items)
      ? data.items.map((item) => ({ id: item.id, title: item.title || 'Untitled List' }))
      : []
  }

  async getTasks(taskListId = '@default', showCompleted = true) {
    const listId = taskListId || '@default'
    const qs = new URLSearchParams({
      showCompleted: showCompleted ? 'true' : 'false',
      showHidden: 'false',
      maxResults: '100'
    })
    const data = await this._tasksRequest(`/lists/${encodeURIComponent(listId)}/tasks?${qs.toString()}`)
    const items = Array.isArray(data.items) ? data.items : []
    return items
      .filter((t) => t && t.title && !t.deleted)
      .map((t) => ({
        id: t.id,
        title: t.title,
        notes: t.notes || '',
        status: t.status || 'needsAction',
        completed: t.status === 'completed',
        due: t.due || '',
        updated: t.updated || ''
      }))
  }

  async createTask(taskListId = '@default', { title = '', notes = '' } = {}) {
    const cleanTitle = String(title || '').trim()
    if (!cleanTitle) {
      throw new Error('Task title cannot be empty.')
    }
    const listId = taskListId || '@default'
    const body = { title: cleanTitle }
    if (notes && String(notes).trim()) {
      body.notes = String(notes).trim()
    }
    const t = await this._tasksRequest(
      `/lists/${encodeURIComponent(listId)}/tasks`,
      { method: 'POST' },
      body
    )
    return {
      id: t.id,
      title: t.title,
      notes: t.notes || '',
      status: t.status || 'needsAction',
      completed: t.status === 'completed',
      due: t.due || '',
      updated: t.updated || ''
    }
  }

  async updateTaskStatus(taskListId = '@default', taskId, completed) {
    if (!taskId) throw new Error('Missing task id.')
    const listId = taskListId || '@default'
    const body = completed
      ? { status: 'completed', completed: new Date().toISOString() }
      : { status: 'needsAction', completed: null }

    const t = await this._tasksRequest(
      `/lists/${encodeURIComponent(listId)}/tasks/${encodeURIComponent(taskId)}`,
      { method: 'PATCH' },
      body
    )
    return {
      id: t.id,
      title: t.title,
      notes: t.notes || '',
      status: t.status || (completed ? 'completed' : 'needsAction'),
      completed: t.status === 'completed',
      due: t.due || '',
      updated: t.updated || ''
    }
  }
}

module.exports = { GoogleDriveSync }
