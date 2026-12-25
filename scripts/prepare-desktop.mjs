import fs from 'node:fs';
import path from 'node:path';

// Stage freshly bundled offline web assets (www/) into desktop-rs/www/ and sync Cargo.toml version
const root = process.cwd();
const wwwSrc = path.join(root, 'www');
const rustDir = path.join(root, 'desktop-rs');
const wwwDst = path.join(rustDir, 'www');

if (!fs.existsSync(wwwSrc)) {
  console.error('www/ not found! Run `npm run prepare:www` first.');
  process.exit(1);
}

// Sync version from root package.json into desktop-rs/Cargo.toml
const rootPkg = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8'));
const cargoPath = path.join(rustDir, 'Cargo.toml');
const cargoToml = fs.readFileSync(cargoPath, 'utf8');
const updatedCargo = cargoToml.replace(/^version\s*=\s*"[^"]+"/m, `version = "${rootPkg.version}"`);
fs.writeFileSync(cargoPath, updatedCargo, 'utf8');

// Copy www/ cleanly into desktop-rs/www/ for rust-embed binary packaging
fs.rmSync(wwwDst, { recursive: true, force: true });
fs.cpSync(wwwSrc, wwwDst, { recursive: true });

console.log(`Prepared desktop-rs/ for Chivalry Chess Native Rust PC v${rootPkg.version} (www staged for rust-embed).`);
