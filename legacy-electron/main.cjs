const { app, BrowserWindow, dialog, shell, session, Menu, ipcMain } = require('electron')
const path = require('node:path')
const fs = require('node:fs')

const START_URL = 'https://www.zhipin.com/web/geek/job-recommend'
const PARTITION = 'persist:boss-helper'
const AI_PARTITION = 'persist:boss-helper-ai'
let aiConsoleWindow = null
let mainWindow = null
let isQuitting = false

function runtimeLog(event, detail = '') {
  try {
    const directory = app.getPath('logs')
    fs.mkdirSync(directory, { recursive: true })
    fs.appendFileSync(path.join(directory, 'boss-helper-runtime.log'), `${new Date().toISOString()} [${event}] ${detail}\n`)
  } catch (error) {
    console.error('Unable to write runtime log', error)
  }
}

// Keep Chromium's process footprint predictable for this single-site desktop app.
// The extension background page, the Boss page and GPU/network services still remain isolated.
app.commandLine.appendSwitch('process-per-site')
app.commandLine.appendSwitch('renderer-process-limit', '4')
app.commandLine.appendSwitch('js-flags', '--max-old-space-size=384')
app.commandLine.appendSwitch('disable-features', 'BackForwardCache,SpareRendererForSitePerProcess')

function extensionPath() {
  return app.isPackaged
    ? path.join(process.resourcesPath, 'extension')
    : path.join(app.getAppPath(), '..', '.output', 'chrome-mv2')
}

function appIconPath() {
  return app.isPackaged
    ? path.join(process.resourcesPath, 'extension', 'icons', '256.png')
    : path.join(app.getAppPath(), '..', 'public', 'icons', '256.png')
}

function isBossUrl(rawUrl) {
  try {
    const url = new URL(rawUrl)
    return url.protocol === 'https:' &&
      (url.hostname === 'zhipin.com' || url.hostname.endsWith('.zhipin.com'))
  } catch {
    return false
  }
}

function isTrustedAiConsoleUrl(rawUrl) {
  try {
    const url = new URL(rawUrl)
    return url.protocol === 'https:' &&
      (url.hostname === 'volcengine.com' || url.hostname.endsWith('.volcengine.com') ||
        url.hostname === 'deepseek.com' || url.hostname.endsWith('.deepseek.com') ||
        url.hostname === 'xiaomimimo.com' || url.hostname.endsWith('.xiaomimimo.com') ||
        url.hostname === 'xiaomi.com' || url.hostname.endsWith('.xiaomi.com') ||
        url.hostname === 'amap.com' || url.hostname.endsWith('.amap.com'))
  } catch {
    return false
  }
}

function openAiConsole(parent, url) {
  if (aiConsoleWindow && !aiConsoleWindow.isDestroyed()) {
    aiConsoleWindow.show()
    aiConsoleWindow.focus()
    void aiConsoleWindow.loadURL(url)
    return
  }

  const aiSession = session.fromPartition(AI_PARTITION)
  aiSession.setUserAgent(aiSession.getUserAgent().replace(/\sElectron\/[^\s]+/, ''))
  aiConsoleWindow = new BrowserWindow({
    parent,
    width: 1180,
    height: 820,
    minWidth: 900,
    minHeight: 640,
    title: 'AI 模型登录与配置',
    icon: appIconPath(),
    show: false,
    backgroundColor: '#ffffff',
    autoHideMenuBar: true,
    webPreferences: {
      partition: AI_PARTITION,
      nodeIntegration: false,
      contextIsolation: true,
      sandbox: true,
      webSecurity: true,
      backgroundThrottling: false,
      spellcheck: false,
    },
  })
  aiConsoleWindow.setMenu(null)
  aiConsoleWindow.once('ready-to-show', () => aiConsoleWindow?.show())
  aiConsoleWindow.on('closed', () => { aiConsoleWindow = null })
  aiConsoleWindow.webContents.on('did-fail-load', (_event, code, description, failedUrl, isMainFrame) => {
    if (!isMainFrame || code === -3) return
    void dialog.showMessageBox(parent, {
      type: 'error',
      title: 'AI 平台页面加载失败',
      message: description,
      detail: `${failedUrl}\n错误代码：${code}`,
    })
  })
  aiConsoleWindow.webContents.setWindowOpenHandler(({ url: nextUrl }) => {
    if (isTrustedAiConsoleUrl(nextUrl)) {
      void aiConsoleWindow?.loadURL(nextUrl)
    } else {
      void shell.openExternal(nextUrl)
    }
    return { action: 'deny' }
  })
  void aiConsoleWindow.loadURL(url)
}

async function loadBossHelper(ses) {
  const unpackedPath = extensionPath()
  const manifestPath = path.join(unpackedPath, 'manifest.json')
  for (let attempt = 1; attempt <= 4; attempt++) {
    if (fs.existsSync(manifestPath)) {
      try {
        return await ses.extensions.loadExtension(unpackedPath, { allowFileAccess: false })
      } catch (error) {
        runtimeLog('extension-load-failed', `attempt=${attempt} ${String(error)}`)
      }
    }
    if (attempt < 4) await new Promise((resolve) => setTimeout(resolve, 750))
  }
  throw new Error(`未找到或无法加载桌面版扩展：${manifestPath}\n请等待热更新完成后重试`)
}

function createApplicationMenu(window) {
  return Menu.buildFromTemplate([
    {
      label: 'BossHelper',
      submenu: [
        { label: '返回职位页', accelerator: 'CmdOrCtrl+Shift+H', click: () => window.loadURL(START_URL) },
        { type: 'separator' },
        { role: 'reload', label: '刷新' },
        { role: 'forceReload', label: '强制刷新' },
        { role: 'toggleDevTools', label: '开发者工具' },
        { type: 'separator' },
        { role: 'quit', label: '退出' },
      ],
    },
    { role: 'editMenu', label: '编辑' },
    { role: 'zoomMenu', label: '显示' },
  ])
}

function focusBossVerificationWindow() {
  const window = mainWindow ?? BrowserWindow.getAllWindows()[0]
  if (!window || window.isDestroyed()) return false
  if (window.isMinimized()) window.restore()
  window.show()
  window.focus()
  window.flashFrame(true)
  window.setAlwaysOnTop(true, 'floating')
  setTimeout(() => {
    if (window.isDestroyed()) return
    window.setAlwaysOnTop(false)
    window.flashFrame(false)
  }, 1800)
  return true
}

ipcMain.handle('boss:verification-required', (_event, payload = {}) => {
  runtimeLog('human-verification-required', String(payload.message || ''))
  return { success: focusBossVerificationWindow() }
})

ipcMain.handle('boss:focus-verification', () => ({
  success: focusBossVerificationWindow(),
}))

ipcMain.handle('resume:save-pdf', async (event, payload = {}) => {
  const parent = BrowserWindow.fromWebContents(event.sender)
  const html = typeof payload.html === 'string' ? payload.html : ''
  const fileName = typeof payload.fileName === 'string' ? payload.fileName : '定制简历.pdf'
  if (!html) return { success: false, error: '没有可生成的简历内容' }
  const pdfWindow = new BrowserWindow({
    show: false,
    webPreferences: { nodeIntegration: false, contextIsolation: true, sandbox: true },
  })
  try {
    await pdfWindow.loadURL(`data:text/html;charset=utf-8,${encodeURIComponent(html)}`)
    const pdf = await pdfWindow.webContents.printToPDF({
      printBackground: true,
      pageSize: 'A4',
      margins: { top: 0.55, bottom: 0.55, left: 0.55, right: 0.55 },
    })
    const selected = await dialog.showSaveDialog(parent, {
      title: '保存定制 PDF 简历',
      defaultPath: fileName,
      filters: [{ name: 'PDF 文档', extensions: ['pdf'] }],
    })
    if (selected.canceled || !selected.filePath) return { success: false, canceled: true }
    await fs.promises.writeFile(selected.filePath, pdf)
    return { success: true, filePath: selected.filePath }
  } catch (error) {
    return { success: false, error: error instanceof Error ? error.message : String(error) }
  } finally {
    if (!pdfWindow.isDestroyed()) pdfWindow.destroy()
  }
})

async function createWindow() {
  const ses = session.fromPartition(PARTITION)

  // Avoid advertising Electron in the UA; some login providers reject embedded clients solely by UA.
  ses.setUserAgent(ses.getUserAgent().replace(/\sElectron\/[^\s]+/, ''))
  ses.setPermissionRequestHandler((_webContents, permission, callback) => {
    callback(permission === 'notifications' || permission === 'clipboard-sanitized-write')
  })

  const extension = await loadBossHelper(ses)
  console.log(`BossHelper extension loaded: ${extension.id} (${extension.version})`)

  const window = new BrowserWindow({
    width: 1440,
    height: 920,
    minWidth: 1024,
    minHeight: 680,
    title: 'BossHelper',
    icon: appIconPath(),
    show: false,
    autoHideMenuBar: false,
    webPreferences: {
      partition: PARTITION,
      preload: path.join(__dirname, 'preload.cjs'),
      nodeIntegration: false,
      contextIsolation: true,
      sandbox: true,
      webSecurity: true,
      backgroundThrottling: true,
      spellcheck: false,
    },
  })
  mainWindow = window
  let recoveringInitialLoad = false

  Menu.setApplicationMenu(createApplicationMenu(window))
  window.once('ready-to-show', () => window.show())
  window.webContents.on('did-finish-load', () => { recoveringInitialLoad = false })
  let rendererRecoveryCount = 0
  window.webContents.on('render-process-gone', (_event, details) => {
    runtimeLog('renderer-process-gone', JSON.stringify(details))
    if (details.reason === 'clean-exit' || rendererRecoveryCount >= 2 || window.isDestroyed()) return
    rendererRecoveryCount++
    setTimeout(() => { if (!window.isDestroyed()) void window.reload() }, 1200)
  })
  window.on('unresponsive', () => runtimeLog('window-unresponsive', window.webContents.getURL()))
  window.on('close', (event) => {
    if (!isQuitting && recoveringInitialLoad) {
      event.preventDefault()
      runtimeLog('prevented-close-during-load-recovery', window.webContents.getURL())
      if (!window.isDestroyed()) window.show()
    }
  })
  window.on('closed', () => {
    runtimeLog('main-window-closed')
    if (mainWindow === window) mainWindow = null
  })

  window.webContents.setWindowOpenHandler(({ url }) => {
    // Reuse the existing renderer instead of creating extra BrowserWindows and processes.
    if (isBossUrl(url)) {
      void window.loadURL(url)
      return { action: 'deny' }
    }
    if (isTrustedAiConsoleUrl(url)) {
      openAiConsole(window, url)
      return { action: 'deny' }
    }
    void shell.openExternal(url)
    return { action: 'deny' }
  })

  window.webContents.on('will-navigate', (event, url) => {
    if (!isBossUrl(url)) {
      event.preventDefault()
      void shell.openExternal(url)
    }
  })

  window.webContents.on('did-fail-load', (_event, code, description, failedUrl, isMainFrame) => {
    if (!isMainFrame || code === -3) return
    console.error('Boss page failed to load', { code, description, failedUrl })
  })

  try {
    await window.loadURL(START_URL)
  } catch (error) {
    // BOSS may replace the initial navigation with its security verification page.
    // Electron reports the cancelled first navigation as ERR_ABORTED even though the
    // renderer is still healthy, so it must not be treated as an application crash.
    runtimeLog('initial-page-load-failed', String(error))
    if (error?.code !== 'ERR_ABORTED' && error?.errno !== -3) {
      recoveringInitialLoad = true
      void dialog.showMessageBox(window, {
        type: 'warning',
        title: 'BOSS 页面暂时无法加载',
        message: '程序仍会保持运行，请检查网络后点击菜单中的“刷新”。',
        detail: error instanceof Error ? error.message : String(error),
      })
      setTimeout(() => {
        if (window.isDestroyed()) return
        void window.loadURL(START_URL).catch((retryError) => {
          runtimeLog('initial-page-retry-failed', String(retryError))
        })
      }, 5000)
    }
    if (!window.isDestroyed()) window.show()
  }
}

app.setName('BossHelper')
app.on('before-quit', () => { isQuitting = true })
process.on('uncaughtExceptionMonitor', (error) => runtimeLog('uncaught-exception', error.stack || error.message))
process.on('unhandledRejection', (reason) => runtimeLog('unhandled-rejection', String(reason)))

const gotLock = app.requestSingleInstanceLock()
if (!gotLock) {
  app.quit()
} else {
  app.on('second-instance', () => {
    const window = mainWindow ?? BrowserWindow.getAllWindows()[0]
    if (!window) return
    if (window.isMinimized()) window.restore()
    window.show()
    window.focus()
  })

  app.whenReady().then(createWindow).catch((error) => {
    console.error(error)
    dialog.showErrorBox('BossHelper 启动失败', error instanceof Error ? error.message : String(error))
    app.quit()
  })
}

app.on('window-all-closed', () => {
  if (process.platform !== 'darwin') app.quit()
})

app.on('activate', () => {
  if (!mainWindow || mainWindow.isDestroyed()) {
    createWindow().catch((error) => dialog.showErrorBox('BossHelper 启动失败', String(error)))
  }
})
