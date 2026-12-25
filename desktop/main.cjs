const { app, BrowserWindow, ipcMain, shell } = require('electron');
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');

// Flagship Desktop GPU & High-Refresh WebGL2 Acceleration Flags
app.commandLine.appendSwitch('enable-gpu-rasterization');
app.commandLine.appendSwitch('enable-zero-copy');
app.commandLine.appendSwitch('ignore-gpu-blocklist');

const MIME_TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.mjs': 'application/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.ico': 'image/x-icon',
  '.json': 'application/json; charset=utf-8',
  '.webmanifest': 'application/manifest+json; charset=utf-8',
  '.woff2': 'font/woff2',
};

let mainWindow = null;
let localServer = null;
let serverUrl = null;

function getStateFile() {
  return path.join(app.getPath('userData'), 'window-state.json');
}

function loadWindowState() {
  try {
    const raw = fs.readFileSync(getStateFile(), 'utf8');
    const st = JSON.parse(raw);
    if (st && st.width >= 800 && st.height >= 540) return st;
  } catch {
    // Use defaults
  }
  return { width: 1440, height: 900, maximized: false };
}

function saveWindowState(win) {
  if (!win || win.isDestroyed()) return;
  try {
    const maximized = win.isMaximized();
    const bounds = maximized ? win.getNormalBounds() : win.getBounds();
    fs.writeFileSync(
      getStateFile(),
      JSON.stringify({ width: bounds.width, height: bounds.height, maximized }),
      'utf8'
    );
  } catch {
    // Ignore storage write errors
  }
}

function startLocalStaticServer(wwwDir) {
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      try {
        const reqUrl = new URL(req.url || '/', 'http://127.0.0.1');

        // Seamless Lichess OAuth2 PKCE Desktop Loopback Handler!
        if (reqUrl.searchParams.has('code') && mainWindow && !mainWindow.isDestroyed()) {
          const fullCallback = `${serverUrl}${reqUrl.pathname}${reqUrl.search}`;
          mainWindow.webContents.executeJavaScript(
            `window.__crownbreakerOAuthCallback && window.__crownbreakerOAuthCallback(${JSON.stringify(fullCallback)})`
          ).catch(() => {});
          if (mainWindow.isMinimized()) mainWindow.restore();
          mainWindow.focus();
          res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
          res.end(`<!DOCTYPE html><html><body style="background:#0a0c12;color:#ede9df;font-family:system-ui,sans-serif;display:flex;align-items:center;justify-content:center;height:100vh;margin:0;text-align:center;">
            <div style="border:1px solid #c99c52;border-radius:12px;padding:28px 36px;background:#141722;box-shadow:0 20px 50px rgba(0,0,0,0.6);">
              <h2 style="margin:0 0 8px;color:#f0c674;">Connected to Crownbreaker PC</h2>
              <p style="margin:0;color:#9da2b0;font-size:14px;">Lichess authentication succeeded. You may close this browser tab.</p>
            </div>
          </body></html>`);
          return;
        }

        let pathname = decodeURIComponent(reqUrl.pathname);
        if (pathname === '/' || pathname === '') pathname = '/index.html';

        const safePath = path.normalize(path.join(wwwDir, pathname));
        if (!safePath.startsWith(wwwDir)) {
          res.writeHead(403);
          res.end('Forbidden');
          return;
        }

        fs.readFile(safePath, (err, data) => {
          if (err) {
            res.writeHead(404);
            res.end('Not found');
            return;
          }
          const ext = path.extname(safePath).toLowerCase();
          res.writeHead(200, {
            'Content-Type': MIME_TYPES[ext] || 'application/octet-stream',
            'Cache-Control': 'no-cache',
          });
          res.end(data);
        });
      } catch {
        res.writeHead(500);
        res.end('Server error');
      }
    });

    server.on('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const addr = server.address();
      serverUrl = `http://127.0.0.1:${addr.port}`;
      resolve(server);
    });
  });
}

async function createMainWindow() {
  const wwwDir = path.join(__dirname, 'www');
  const iconPath = path.join(__dirname, 'icons', 'icon.ico');
  const pngFallback = path.join(__dirname, 'icons', 'icon-512.png');

  localServer = await startLocalStaticServer(wwwDir);
  const st = loadWindowState();

  mainWindow = new BrowserWindow({
    width: st.width,
    height: st.height,
    minWidth: 820,
    minHeight: 540,
    title: 'CROWNBREAKER — Pro 3D & HD-2D Chess War-Table',
    backgroundColor: '#0a0c12',
    icon: fs.existsSync(iconPath) ? iconPath : pngFallback,
    autoHideMenuBar: true,
    show: false,
    webPreferences: {
      preload: path.join(__dirname, 'preload.cjs'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      backgroundThrottling: false,
    },
  });

  mainWindow.setMenuBarVisibility(false);

  // Open all external links cleanly in the user's default system browser
  mainWindow.webContents.setWindowOpenHandler(({ url }) => {
    if (/^https?:\/\//i.test(url)) {
      shell.openExternal(url).catch(() => {});
    }
    return { action: 'deny' };
  });

  mainWindow.once('ready-to-show', () => {
    if (st.maximized) mainWindow.maximize();
    mainWindow.show();
  });

  mainWindow.on('close', () => saveWindowState(mainWindow));
  mainWindow.on('closed', () => {
    mainWindow = null;
  });

  await mainWindow.loadURL(serverUrl);
}

ipcMain.on('cb:open-external', (_ev, url) => {
  if (typeof url === 'string' && /^https?:\/\//i.test(url)) {
    shell.openExternal(url).catch(() => {});
  }
});

ipcMain.on('cb:toggle-fullscreen', () => {
  if (mainWindow && !mainWindow.isDestroyed()) {
    mainWindow.setFullScreen(!mainWindow.isFullScreen());
  }
});

// Single-instance desktop app lock
const gotLock = app.requestSingleInstanceLock();
if (!gotLock) {
  app.quit();
} else {
  app.on('second-instance', () => {
    if (mainWindow) {
      if (mainWindow.isMinimized()) mainWindow.restore();
      mainWindow.focus();
    }
  });

  app.whenReady().then(createMainWindow).catch((err) => {
    console.error('Failed to start Crownbreaker PC:', err);
    app.quit();
  });

  app.on('window-all-closed', () => {
    if (localServer) {
      try { localServer.close(); } catch { /* ignore */ }
    }
    app.quit();
  });
}
