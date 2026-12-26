const CACHE_NAME = 'chivalry-chess-v4.2';
const SHELL_ASSETS = [
  './',
  './index.html',
  './styles.css',
  './manifest.webmanifest',
  './icons/icon.svg',
  './icons/icon-192.png',
  './src/main.js',
  './src/config/themes.js',
  './src/config/classicGames.js',
  './src/config/puzzles.js',
  './src/audio/soundEngine.js',
  './src/chess/engine.js',
  './src/chess/aiWorker.js',
  './src/lichess/api.js',
  './src/scene/textures.js',
  './src/scene/pieces.js',
  './src/scene/pixelPass.js',
  './src/scene/pixelSprites.js',
  './src/scene/pixelBoard.js',
  './src/scene/lichessSprites.js',
  './src/scene/vfx.js',
  './src/scene/chessScene.js',
  './src/ui/uiController.js',
];

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(CACHE_NAME).then((cache) => cache.addAll(SHELL_ASSETS)).then(() => self.skipWaiting())
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter((k) => k !== CACHE_NAME).map((k) => caches.delete(k)))
    ).then(() => self.clients.claim())
  );
});

self.addEventListener('fetch', (event) => {
  const url = new URL(event.request.url);
  // Never intercept live Lichess API or streaming requests
  if (url.hostname.includes('lichess.org') || url.hostname.includes('lichess.ovh')) {
    return;
  }
  event.respondWith(
    fetch(event.request)
      .then((resp) => {
        if (resp.ok && event.request.method === 'GET') {
          const copy = resp.clone();
          caches.open(CACHE_NAME).then((cache) => cache.put(event.request, copy));
        }
        return resp;
      })
      .catch(() => caches.match(event.request))
  );
});
