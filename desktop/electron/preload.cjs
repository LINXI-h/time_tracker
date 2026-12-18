'use strict';
/** 预加载脚本：只向渲染进程暴露受控的 window.tt API。 */
const { contextBridge, ipcRenderer } = require('electron');

const listen = (channel) => (cb) => {
  const fn = (_e, payload) => cb(payload);
  ipcRenderer.on(channel, fn);
  return () => ipcRenderer.removeListener(channel, fn);
};

contextBridge.exposeInMainWorld('tt', {
  isElectron: true,
  invoke: (cmd, ...args) => ipcRenderer.invoke('tt:invoke', { cmd, args }),
  info: () => ipcRenderer.invoke('tt:info'),
  exportCsv: () => ipcRenderer.invoke('tt:export-csv'),
  pickAudio: () => ipcRenderer.invoke('tt:pick-audio'),
  readAudio: (p) => ipcRenderer.invoke('tt:read-audio', p),
  setAutostart: (enabled) => ipcRenderer.invoke('tt:set-autostart', enabled),
  setThemeChrome: (mode) => ipcRenderer.invoke('tt:set-theme', mode),
  setPrefs: (prefs) => ipcRenderer.invoke('tt:set-prefs', prefs),
  hideToTray: () => ipcRenderer.invoke('tt:hide-to-tray'),
  quit: () => ipcRenderer.invoke('tt:quit'),
  onStatus: listen('tt:status'),
  onEvent: listen('tt:event'),
  onNavigate: listen('tt:navigate'),
  onPreview: listen('tt:preview'),
  onThemePreview: listen('tt:set-theme-preview'),
  onFatal: listen('tt:fatal'),
});