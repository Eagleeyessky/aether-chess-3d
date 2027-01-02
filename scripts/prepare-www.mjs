import fs from 'node:fs';
import path from 'node:path';
import { build } from 'esbuild';

const root = process.cwd();
const outDir = path.join(root, 'www');

// 1. Reset www/
fs.rmSync(outDir, { recursive: true, force: true });
fs.mkdirSync(outDir, { recursive: true });

// 2. Copy static shell files (index.html, styles.css, manifest, icons)
for (const file of ['index.html', 'styles.css', 'manifest.webmanifest']) {
  const src = path.join(root, file);
  if (fs.existsSync(src)) {
    fs.copyFileSync(src, path.join(outDir, file));
  }
}
const iconsSrc = path.join(root, 'icons');
if (fs.existsSync(iconsSrc)) {
  const iconsDst = path.join(outDir, 'icons');
  fs.mkdirSync(iconsDst, { recursive: true });
  for (const fname of ['icon.svg', 'icon-192.png', 'icon-512.png']) {
    const fpath = path.join(iconsSrc, fname);
    if (fs.existsSync(fpath)) fs.copyFileSync(fpath, path.join(iconsDst, fname));
  }
}

// 3. Bundle src/main.js + Three.js + chess.js into ONE universal Android-WebView-safe IIFE bundle!
// Eliminates <script type="importmap"> & ES module loading issues on all Android 13+ / OEM WebViews
// AND tree-shakes unused Three.js addons for a super fast, lean APK.
const result = await build({
  entryPoints: [path.join(root, 'src', 'main.js')],
  bundle: true,
  format: 'iife',
  target: ['es2020', 'chrome80'],
  minify: true,
  sourcemap: false,
  define: { __CHIVALRYCHESS_BUNDLED__: 'true' },
  outfile: path.join(outDir, 'app.bundle.js'),
  metafile: true,
});

// 3b. Bundle dedicated Off-Thread 0x88 AI Web Worker (classic IIFE — zero main-thread stutter at 120Hz!)
await build({
  entryPoints: [path.join(root, 'src', 'chess', 'aiWorker.js')],
  bundle: true,
  format: 'iife',
  target: ['es2020', 'chrome80'],
  minify: true,
  sourcemap: false,
  outfile: path.join(outDir, 'ai.worker.js'),
});

const outBytes = fs.statSync(path.join(outDir, 'app.bundle.js')).size;
const workerBytes = fs.statSync(path.join(outDir, 'ai.worker.js')).size;
console.log(`Bundled universal Android WebView bundle: www/app.bundle.js (${(outBytes / 1024).toFixed(1)} KB) + www/ai.worker.js (${(workerBytes / 1024).toFixed(1)} KB)`);

// 4. Rewrite www/index.html to load ./app.bundle.js directly (no importmap, no remote CDN needed)
const indexPath = path.join(outDir, 'index.html');
let html = fs.readFileSync(indexPath, 'utf8');

// Remove importmap block
html = html.replace(/<script type="importmap">[\s\S]*?<\/script>\s*/i, '');

// Replace ES module script with bundled IIFE + clean fatal-error fallback banner for WebView diagnostics
const errorGuard = `<script>
    window.addEventListener('error', function(e) {
      if (document.getElementById('wv-err')) return;
      var d = document.createElement('div');
      d.id = 'wv-err';
      d.style.cssText = 'position:fixed;bottom:8px;left:8px;right:8px;z-index:99999;background:#2b1215;color:#ffd2d2;border:1px solid #d4534f;padding:10px;font:12px monospace;border-radius:6px;';
      d.textContent = 'WebView Error: ' + (e.message || 'Unknown');
      document.body && document.body.appendChild(d);
    });
  </script>
  <script defer src="./app.bundle.js"></script>`;

html = html.replace(/<script type="module" src="\.\/src\/main\.js"><\/script>/i, errorGuard);
fs.writeFileSync(indexPath, html, 'utf8');
console.log('Updated www/index.html for universal single-bundle Android WebView execution.');
