// main.js of an Electron app. NOT RUN: Electron is not installed on the machine that wrote this guide.
const { app, BrowserWindow, protocol, net } = require('electron');
const path = require('node:path');
const { pathToFileURL } = require('node:url');

protocol.registerSchemesAsPrivileged([{ scheme: 'app', privileges: { standard: true, secure: true } }]);
app.whenReady().then(() => {
  // Serve the built folder (index.html, the bundle, nxt.wasm) from app://chart/ instead of file://.
  protocol.handle('app', (request) => net.fetch(pathToFileURL(path.join(__dirname, 'dist', new URL(request.url).pathname)).href));
  new BrowserWindow({ width: 1100, height: 700 }).loadURL('app://chart/index.html');
});
