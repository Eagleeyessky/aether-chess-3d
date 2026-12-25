import fs from 'node:fs';
import path from 'node:path';

// Stage freshly bundled offline web assets (www/) & bespoke Windows ICO/PNG icons into desktop/
const root = process.cwd();
const wwwSrc = path.join(root, 'www');
const desktopDir = path.join(root, 'desktop');
const wwwDst = path.join(desktopDir, 'www');
const iconsDst = path.join(desktopDir, 'icons');

if (!fs.existsSync(wwwSrc)) {
  console.error('www/ not found! Run `npm run prepare:www` first.');
  process.exit(1);
}

// Sync version from root package.json into desktop/package.json
const rootPkg = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8'));
const deskPkgPath = path.join(desktopDir, 'package.json');
const deskPkg = JSON.parse(fs.readFileSync(deskPkgPath, 'utf8'));
deskPkg.version = rootPkg.version;
fs.writeFileSync(deskPkgPath, JSON.stringify(deskPkg, null, 2) + '\n', 'utf8');

// Copy www/ cleanly into desktop/www/
fs.rmSync(wwwDst, { recursive: true, force: true });
fs.cpSync(wwwSrc, wwwDst, { recursive: true });

// Copy Windows icons into desktop/icons/
fs.rmSync(iconsDst, { recursive: true, force: true });
fs.mkdirSync(iconsDst, { recursive: true });
for (const fname of ['icon.ico', 'icon-512.png', 'icon-192.png', 'icon.svg']) {
  const s = path.join(root, 'icons', fname);
  if (fs.existsSync(s)) fs.copyFileSync(s, path.join(iconsDst, fname));
}

console.log(`Prepared desktop/ for Crownbreaker PC v${rootPkg.version} (www + icons staged).`);
