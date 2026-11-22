const { ipcRenderer } = require('electron')

// Content scripts and the website run in different JavaScript worlds. A narrowly
// scoped structured message bridge avoids exposing Node or generic IPC methods.
window.addEventListener('message', async (event) => {
  if (event.source !== window) return
  if (event.data?.type === 'bosshelper-verification-required') {
    await ipcRenderer.invoke('boss:verification-required', { message: event.data?.message })
    return
  }
  if (event.data?.type === 'bosshelper-focus-verification') {
    await ipcRenderer.invoke('boss:focus-verification')
    return
  }
  if (event.data?.type !== 'bosshelper-save-pdf') return
  const detail = event.data
  const result = await ipcRenderer.invoke('resume:save-pdf', {
    html: detail.html,
    fileName: detail.fileName,
  })
  window.postMessage({ type: 'bosshelper-pdf-result', requestId: detail.requestId, result }, '*')
})
