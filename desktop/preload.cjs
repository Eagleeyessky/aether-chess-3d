const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('CrownbreakerNative', {
  openExternalUrl: (url) => ipcRenderer.send('cb:open-external', url),
});

contextBridge.exposeInMainWorld('CrownbreakerDesktop', {
  isDesktop: true,
  platform: process.platform,
  toggleFullscreen: () => ipcRenderer.send('cb:toggle-fullscreen'),
});
