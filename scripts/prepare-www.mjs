import fs from 'node:fs';
import path from 'node:path';

const root = process.cwd();
const outDir = path.join(root, 'www');

// 1. Reset www/
fs.rmSync(outDir, { recursive: true, force: true });
fs.mkdirSync(outDir, { recursive: true });

// 2. Copy static web app files
for (const file of ['index.html', 'styles.css', 'manifest.webmanifest', 'sw.js']) {
  const src = path.join(root, file);
  if (fs.existsSync(src)) {
    fs.copyFileSync(src, path.join(outDir, file));
  }
}
for (const dir of ['src', 'icons']) {
  const src = path.join(root, dir);
  if (fs.existsSync(src)) {
    fs.cpSync(src, path.join(outDir, dir), { recursive: true });
  }
}

// 3. Bundle Three.js & chess.js into www/vendor/ so the APK works 100% offline with zero CDN latency!
const threeDir = path.join(root, 'node_modules', 'three');
const chessDir = path.join(root, 'node_modules', 'chess.js');

let bundledThree = false;
let bundledChessPath = null;

if (fs.existsSync(path.join(threeDir, 'build', 'three.module.js'))) {
  const vThree = path.join(outDir, 'vendor', 'three');
  fs.mkdirSync(path.join(vThree, 'build'), { recursive: true });
  fs.copyFileSync(
    path.join(threeDir, 'build', 'three.module.js'),
    path.join(vThree, 'build', 'three.module.js')
  );
  if (fs.existsSync(path.join(threeDir, 'build', 'three.core.js'))) {
    fs.copyFileSync(
      path.join(threeDir, 'build', 'three.core.js'),
      path.join(vThree, 'build', 'three.core.js')
    );
  }
  fs.cpSync(path.join(threeDir, 'examples', 'jsm'), path.join(vThree, 'jsm'), { recursive: true });
  bundledThree = true;
  console.log('Bundled local Three.js into www/vendor/three');
}

if (fs.existsSync(path.join(chessDir, 'package.json'))) {
  const pkg = JSON.parse(fs.readFileSync(path.join(chessDir, 'package.json'), 'utf8'));
  const candidates = [
    pkg.exports?.['.']?.import,
    pkg.module,
    'dist/esm/chess.js',
    'dist/chess.js',
  ].filter(Boolean);

  for (const rel of candidates) {
    const cleanRel = typeof rel === 'string' ? rel.replace(/^\.\//, '') : null;
    if (!cleanRel) continue;
    const full = path.join(chessDir, cleanRel);
    if (fs.existsSync(full)) {
      const vChess = path.join(outDir, 'vendor', 'chess');
      fs.mkdirSync(vChess, { recursive: true });
      fs.copyFileSync(full, path.join(vChess, 'chess.js'));
      bundledChessPath = './vendor/chess/chess.js';
      console.log(`Bundled local chess.js (${cleanRel}) into www/vendor/chess/chess.js`);
      break;
    }
  }
}

// 4. Rewrite importmap in www/index.html to use bundled local vendor modules when present
if (bundledThree || bundledChessPath) {
  const indexPath = path.join(outDir, 'index.html');
  let html = fs.readFileSync(indexPath, 'utf8');
  const imports = {
    three: bundledThree
      ? './vendor/three/build/three.module.js'
      : 'https://cdn.jsdelivr.net/npm/three@0.170.0/build/three.module.js',
    'three/addons/': bundledThree
      ? './vendor/three/jsm/'
      : 'https://cdn.jsdelivr.net/npm/three@0.170.0/examples/jsm/',
    'chess.js': bundledChessPath || 'https://cdn.jsdelivr.net/npm/chess.js@1.0.0-beta.8/+esm',
  };

  const replacement = `<script type="importmap">\n    ${JSON.stringify({ imports }, null, 2)}\n  </script>`;
  html = html.replace(/<script type="importmap">[\s\S]*?<\/script>/, replacement);
  fs.writeFileSync(indexPath, html, 'utf8');
  console.log('Updated www/index.html importmap for offline APK bundle.');
}
