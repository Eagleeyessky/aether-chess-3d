import * as THREE from 'three';

const textureCache = new Map();

function seededRand(seed) {
  let s = seed % 2147483647;
  if (s <= 0) s += 2147483646;
  return () => {
    s = (s * 16807) % 2147483647;
    return (s - 1) / 2147483646;
  };
}

// Returns { map, bumpMap, roughnessMap } for sharp, tactile 512x512 PBR surfaces
export function createTileMaterialMaps(style, isLight) {
  const key = `pbr_${style}_${isLight ? 'L' : 'D'}`;
  if (textureCache.has(key)) return textureCache.get(key);

  // Hand-crafted 32x32 NearestFilter Pixel-Art Flagstones for Songs of Conquest HD-2D Realm!
  if (style === 'conquest') {
    const px = 32;
    const colCanvas = document.createElement('canvas');
    colCanvas.width = px;
    colCanvas.height = px;
    const ctx = colCanvas.getContext('2d');

    const bumpCanvas = document.createElement('canvas');
    bumpCanvas.width = px;
    bumpCanvas.height = px;
    const bctx = bumpCanvas.getContext('2d');

    const rand = seededRand(isLight ? 5511 : 7799);

    // Rich pixel-art fantasy stone palettes (sunlit limestone/sandstone vs. mossy emerald-slate)
    const pal = isLight
      ? ['#d9c79e', '#cbb486', '#e4d6b5', '#b59c70', '#8d7a58']
      : ['#2b433c', '#223631', '#355248', '#1a2926', '#466b5b'];
    const mossPal = isLight ? ['#5c8a47', '#436d37', '#79a85a'] : ['#3d7a5a', '#2d5c45', '#54a374'];
    const goldAccent = isLight ? '#d8a24a' : '#3ce6c6';

    // Fill pixelated flagstone mosaic
    for (let y = 0; y < px; y++) {
      for (let x = 0; x < px; x++) {
        const edge = x === 0 || y === 0 || x === px - 1 || y === px - 1;
        const innerBevel = x === 1 || y === 1 || x === px - 2 || y === px - 2;
        let col = pal[Math.floor(rand() * 3)];
        let h = 138 + Math.floor(rand() * 24);

        // Subtle stone brick seam running across middle
        if ((y === 15 && x > 3 && x < px - 4) || (x === 16 && y > 15 && y < px - 3)) {
          col = pal[4];
          h = 65;
        }
        if (edge) {
          col = isLight ? '#6f5c41' : '#111b19';
          h = 40;
        } else if (innerBevel) {
          col = (x === 1 || y === 1) ? pal[2] : pal[3];
          h = (x === 1 || y === 1) ? 195 : 95;
        }

        // Pixelated corner moss clusters (classic Songs of Conquest overgrown citadel charm!)
        const cornerDist = Math.min(x + y, (px - 1 - x) + (px - 1 - y));
        if (!edge && cornerDist < 6 && rand() < 0.45) {
          col = mossPal[Math.floor(rand() * mossPal.length)];
          h = 165;
        }

        // Tiny recessed arcane/gold corner studs
        if ((x === 3 || x === px - 4) && (y === 3 || y === px - 4)) {
          col = goldAccent;
          h = 225;
        }

        ctx.fillStyle = col;
        ctx.fillRect(x, y, 1, 1);

        bctx.fillStyle = `rgb(${h},${h},${h})`;
        bctx.fillRect(x, y, 1, 1);
      }
    }

    // Center subtle carved pixel diamond sigil on dark tiles
    if (!isLight) {
      ctx.fillStyle = 'rgba(60, 230, 198, 0.28)';
      for (let i = -4; i <= 4; i++) {
        const d = 4 - Math.abs(i);
        ctx.fillRect(16 + i, 16 - d, 1, 1);
        ctx.fillRect(16 + i, 16 + d, 1, 1);
      }
    }

    const map = new THREE.CanvasTexture(colCanvas);
    map.colorSpace = THREE.SRGBColorSpace;
    map.magFilter = THREE.NearestFilter;
    map.minFilter = THREE.NearestFilter;
    map.generateMipmaps = false;

    const bumpMap = new THREE.CanvasTexture(bumpCanvas);
    bumpMap.magFilter = THREE.NearestFilter;
    bumpMap.minFilter = THREE.NearestFilter;
    bumpMap.generateMipmaps = false;

    const pack = { map, bumpMap };
    textureCache.set(key, pack);
    return pack;
  }

  const size = 1024;
  const colCanvas = document.createElement('canvas');
  colCanvas.width = size;
  colCanvas.height = size;
  const ctx = colCanvas.getContext('2d');

  const bumpCanvas = document.createElement('canvas');
  bumpCanvas.width = size;
  bumpCanvas.height = size;
  const bctx = bumpCanvas.getContext('2d');

  const rand = seededRand(isLight ? 4242 : 8989);

  // Neutral mid-height bump base
  bctx.fillStyle = '#808080';
  bctx.fillRect(0, 0, size, size);

  if (style === 'marble') {
    ctx.fillStyle = isLight ? '#e8e0d2' : '#141928';
    ctx.fillRect(0, 0, size, size);

    // Mineral cloud strata
    for (let i = 0; i < 65; i++) {
      const x = rand() * size;
      const y = rand() * size;
      const r = 80 + rand() * 240;
      const grad = ctx.createRadialGradient(x, y, 6, x, y, r);
      const col = isLight
        ? `rgba(175, 162, 142, ${0.05 + rand() * 0.08})`
        : `rgba(48, 70, 118, ${0.06 + rand() * 0.09})`;
      grad.addColorStop(0, col);
      grad.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, size, size);
    }

    // Razor-crisp mineral fractures & gold veins (also carved into bump!)
    for (let v = 0; v < 11; v++) {
      ctx.beginPath();
      bctx.beginPath();
      let x = rand() * size;
      let y = 0;
      ctx.moveTo(x, y);
      bctx.moveTo(x, y);
      while (y < size) {
        y += 28 + rand() * 42;
        x += (rand() - 0.5) * 90;
        ctx.lineTo(x, y);
        bctx.lineTo(x, y);
      }
      const w = 1.6 + rand() * 3.4;
      ctx.strokeStyle = isLight
        ? `rgba(196, 160, 96, ${0.22 + rand() * 0.22})`
        : `rgba(228, 178, 72, ${0.18 + rand() * 0.24})`;
      ctx.lineWidth = w;
      ctx.stroke();

      bctx.strokeStyle = 'rgba(55, 55, 55, 0.55)';
      bctx.lineWidth = w + 1.5;
      bctx.stroke();
    }

    // Precision inset brass hairline frame
    ctx.strokeStyle = isLight ? 'rgba(180, 145, 82, 0.35)' : 'rgba(224, 178, 84, 0.28)';
    ctx.lineWidth = 5;
    ctx.strokeRect(36, 36, size - 72, size - 72);

    // Sharp beveled perimeter groove in bump
    bctx.strokeStyle = '#303030';
    bctx.lineWidth = 18;
    bctx.strokeRect(10, 10, size - 20, size - 20);
    bctx.strokeStyle = '#c8c8c8';
    bctx.lineWidth = 7;
    bctx.strokeRect(34, 34, size - 68, size - 68);
  } else if (style === 'holo') {
    ctx.fillStyle = isLight ? '#15203b' : '#080c18';
    ctx.fillRect(0, 0, size, size);

    const step = 128;
    ctx.strokeStyle = isLight ? 'rgba(0, 245, 255, 0.16)' : 'rgba(255, 42, 133, 0.14)';
    ctx.lineWidth = 2.5;
    bctx.strokeStyle = '#555555';
    bctx.lineWidth = 3;
    for (let i = step; i < size; i += step) {
      ctx.beginPath(); ctx.moveTo(i, 0); ctx.lineTo(i, size); ctx.stroke();
      ctx.beginPath(); ctx.moveTo(0, i); ctx.lineTo(size, i); ctx.stroke();
      bctx.beginPath(); bctx.moveTo(i, 0); bctx.lineTo(i, size); bctx.stroke();
      bctx.beginPath(); bctx.moveTo(0, i); bctx.lineTo(size, i); bctx.stroke();
    }

    const glow = isLight ? 'rgba(0, 245, 255, 0.82)' : 'rgba(255, 42, 133, 0.65)';
    ctx.strokeStyle = glow;
    ctx.lineWidth = 9;
    const c = 112;
    ctx.beginPath();
    ctx.moveTo(26, c); ctx.lineTo(26, 26); ctx.lineTo(c, 26);
    ctx.moveTo(size - c, 26); ctx.lineTo(size - 26, 26); ctx.lineTo(size - 26, c);
    ctx.moveTo(26, size - c); ctx.lineTo(26, size - 26); ctx.lineTo(c, size - 26);
    ctx.moveTo(size - c, size - 26); ctx.lineTo(size - 26, size - 26); ctx.lineTo(size - 26, size - c);
    ctx.stroke();

    bctx.strokeStyle = '#dcdcdc';
    bctx.lineWidth = 14;
    bctx.strokeRect(22, 22, size - 44, size - 44);
  } else if (style === 'rune') {
    ctx.fillStyle = isLight ? '#7c7368' : '#211a23';
    ctx.fillRect(0, 0, size, size);

    for (let i = 0; i < 1400; i++) {
      const x = rand() * size;
      const y = rand() * size;
      const s = 3 + rand() * 8;
      const bright = rand() > 0.5;
      ctx.fillStyle = bright ? `rgba(255,245,230,${0.05 + rand() * 0.09})` : `rgba(0,0,0,${0.08 + rand() * 0.14})`;
      ctx.fillRect(x, y, s, s);
      bctx.fillStyle = bright ? '#9e9e9e' : '#525252';
      bctx.fillRect(x, y, s, s);
    }

    const runeCol = isLight ? 'rgba(114, 239, 221, 0.36)' : 'rgba(255, 112, 46, 0.40)';
    ctx.strokeStyle = runeCol;
    ctx.lineWidth = 6;
    bctx.strokeStyle = '#333333';
    bctx.lineWidth = 10;

    const drawRune = (target) => {
      target.beginPath();
      target.moveTo(size / 2, 92);
      target.lineTo(size - 92, size / 2);
      target.lineTo(size / 2, size - 92);
      target.lineTo(92, size / 2);
      target.closePath();
      target.moveTo(size / 2, 180);
      target.lineTo(size / 2, size - 180);
      target.stroke();
    };
    drawRune(ctx);
    drawRune(bctx);

    bctx.strokeStyle = '#202020';
    bctx.lineWidth = 24;
    bctx.strokeRect(10, 10, size - 20, size - 20);
  } else {
    ctx.fillStyle = isLight ? '#e9d1a9' : '#643d23';
    ctx.fillRect(0, 0, size, size);

    for (let y = 0; y < size; y += 5) {
      const wave = Math.sin(y * 0.022 + (isLight ? 0 : 2.1)) * 28;
      ctx.strokeStyle = isLight
        ? `rgba(168, 122, 68, ${0.12 + rand() * 0.15})`
        : `rgba(32, 16, 8, ${0.18 + rand() * 0.22})`;
      ctx.lineWidth = 2.8 + rand() * 4.0;
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.bezierCurveTo(size * 0.33, y + wave, size * 0.66, y - wave, size, y);
      ctx.stroke();

      bctx.strokeStyle = rand() > 0.5 ? '#8e8e8e' : '#707070';
      bctx.lineWidth = 2.5;
      bctx.beginPath();
      bctx.moveTo(0, y);
      bctx.lineTo(size, y);
      bctx.stroke();
    }

    ctx.strokeStyle = isLight ? 'rgba(130, 88, 42, 0.28)' : 'rgba(220, 178, 118, 0.22)';
    ctx.lineWidth = 7;
    ctx.strokeRect(18, 18, size - 36, size - 36);
    bctx.strokeStyle = '#404040';
    bctx.lineWidth = 14;
    bctx.strokeRect(8, 8, size - 16, size - 16);
  }

  const map = new THREE.CanvasTexture(colCanvas);
  map.colorSpace = THREE.SRGBColorSpace;
  map.anisotropy = 16;

  const bumpMap = new THREE.CanvasTexture(bumpCanvas);
  bumpMap.anisotropy = 8;

  const pack = { map, bumpMap };
  textureCache.set(key, pack);
  return pack;
}

// Brushed Damascus / Engraved Armor Micro-Bump Texture for Warrior Pieces
export function createArmorBumpTexture() {
  if (textureCache.has('armor_bump')) return textureCache.get('armor_bump');
  const size = 256;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');
  const rand = seededRand(9901);

  ctx.fillStyle = '#808080';
  ctx.fillRect(0, 0, size, size);

  // Subtle brushed forged steel grain
  for (let y = 0; y < size; y += 2) {
    const v = 116 + Math.floor(rand() * 24);
    ctx.fillStyle = `rgb(${v},${v},${v})`;
    ctx.fillRect(0, y, size, 1);
  }
  // Fine diagonal forged ridges
  ctx.strokeStyle = 'rgba(165,165,165,0.22)';
  ctx.lineWidth = 1.5;
  for (let i = -size; i < size * 2; i += 16) {
    ctx.beginPath();
    ctx.moveTo(i, 0);
    ctx.lineTo(i + size * 0.4, size);
    ctx.stroke();
  }

  const tex = new THREE.CanvasTexture(canvas);
  tex.wrapS = THREE.RepeatWrapping;
  tex.wrapT = THREE.RepeatWrapping;
  tex.repeat.set(3, 3);
  textureCache.set('armor_bump', tex);
  return tex;
}

export function createParticleSprite() {
  if (textureCache.has('spark_sprite')) return textureCache.get('spark_sprite');
  const size = 128;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');
  const grad = ctx.createRadialGradient(size / 2, size / 2, 1, size / 2, size / 2, size / 2);
  grad.addColorStop(0, 'rgba(255, 255, 255, 1)');
  grad.addColorStop(0.2, 'rgba(255, 250, 232, 0.92)');
  grad.addColorStop(0.55, 'rgba(255, 210, 145, 0.25)');
  grad.addColorStop(1, 'rgba(0, 0, 0, 0)');
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, size, size);

  const tex = new THREE.CanvasTexture(canvas);
  textureCache.set('spark_sprite', tex);
  return tex;
}

export function createPixelSparkSprite() {
  if (textureCache.has('pixel_spark_sprite')) return textureCache.get('pixel_spark_sprite');
  const size = 16;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');
  ctx.clearRect(0, 0, size, size);

  // Crisp pixel-art glowing essence diamond
  ctx.fillStyle = 'rgba(255, 210, 140, 0.35)';
  ctx.fillRect(4, 2, 8, 12);
  ctx.fillRect(2, 4, 12, 8);
  ctx.fillStyle = 'rgba(255, 245, 210, 0.85)';
  ctx.fillRect(5, 4, 6, 8);
  ctx.fillRect(4, 5, 8, 6);
  ctx.fillStyle = '#ffffff';
  ctx.fillRect(6, 6, 4, 4);

  const tex = new THREE.CanvasTexture(canvas);
  tex.magFilter = THREE.NearestFilter;
  tex.minFilter = THREE.NearestFilter;
  tex.generateMipmaps = false;
  textureCache.set('pixel_spark_sprite', tex);
  return tex;
}

export function createCoordTexture(label, colorHex = '#e6c278') {
  const key = `coord_${label}_${colorHex}`;
  if (textureCache.has(key)) return textureCache.get(key);
  const size = 128;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');
  ctx.clearRect(0, 0, size, size);
  ctx.font = '800 66px "Cinzel", "Inter", system-ui, sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = colorHex;
  ctx.shadowColor = colorHex;
  ctx.shadowBlur = 12;
  ctx.fillText(label, size / 2, size / 2);

  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  textureCache.set(key, tex);
  return tex;
}
