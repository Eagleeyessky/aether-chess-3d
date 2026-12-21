import * as THREE from 'three';

const textureCache = new Map();
let maxTextureAnisotropy = 8;

export function setMaxTextureAnisotropy(val) {
  maxTextureAnisotropy = Math.max(1, Math.min(16, Math.floor(val || 8)));
}

function seededRand(seed) {
  let s = seed % 2147483647;
  if (s <= 0) s += 2147483646;
  return () => {
    s = (s * 16807) % 2147483647;
    return (s - 1) / 2147483646;
  };
}

// Convert any grayscale height canvas into a true tangent-space RGB Normal Map via Sobel operator!
function heightCanvasToNormalTexture(heightCanvas, strength = 2.6, nearest = false) {
  const w = heightCanvas.width;
  const h = heightCanvas.height;
  const hctx = heightCanvas.getContext('2d');
  const src = hctx.getImageData(0, 0, w, h).data;

  const outCanvas = document.createElement('canvas');
  outCanvas.width = w;
  outCanvas.height = h;
  const octx = outCanvas.getContext('2d');
  const dstImg = octx.createImageData(w, h);
  const dst = dstImg.data;

  const sample = (x, y) => {
    const cx = (x + w) % w;
    const cy = (y + h) % h;
    return src[(cy * w + cx) * 4] / 255.0;
  };

  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const tl = sample(x - 1, y - 1);
      const t  = sample(x,     y - 1);
      const tr = sample(x + 1, y - 1);
      const l  = sample(x - 1, y);
      const r  = sample(x + 1, y);
      const bl = sample(x - 1, y + 1);
      const b  = sample(x,     y + 1);
      const br = sample(x + 1, y + 1);

      const dx = (tr + 2 * r + br) - (tl + 2 * l + bl);
      const dy = (bl + 2 * b + br) - (tl + 2 * t + tr);

      let nx = -dx * strength;
      let ny = -dy * strength;
      let nz = 1.0;
      const invLen = 1.0 / Math.hypot(nx, ny, nz);
      nx *= invLen;
      ny *= invLen;
      nz *= invLen;

      const idx = (y * w + x) * 4;
      dst[idx]     = Math.round((nx * 0.5 + 0.5) * 255);
      dst[idx + 1] = Math.round((ny * 0.5 + 0.5) * 255);
      dst[idx + 2] = Math.round((nz * 0.5 + 0.5) * 255);
      dst[idx + 3] = 255;
    }
  }
  octx.putImageData(dstImg, 0, 0);

  const tex = new THREE.CanvasTexture(outCanvas);
  if (nearest) {
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.generateMipmaps = false;
  } else {
    tex.anisotropy = Math.min(maxTextureAnisotropy, 8);
  }
  return tex;
}

// Returns { map, normalMap, roughnessMap } for ultra-sharp 4K PBR surfaces
export function createTileMaterialMaps(style, isLight) {
  const key = `pbr2_${style}_${isLight ? 'L' : 'D'}`;
  if (textureCache.has(key)) return textureCache.get(key);

  // Hand-crafted 64x64 NearestFilter Songs of Conquest Pixel-Art Flagstones with rich masonry,
  // chiseled bevels, multi-tone stone dithering, corner moss tufts, brass rivets & glowing essence runes!
  if (style === 'conquest') {
    const px = 64;
    const colCanvas = document.createElement('canvas');
    colCanvas.width = px;
    colCanvas.height = px;
    const ctx = colCanvas.getContext('2d');

    const heightCanvas = document.createElement('canvas');
    heightCanvas.width = px;
    heightCanvas.height = px;
    const hctx = heightCanvas.getContext('2d');

    const roughCanvas = document.createElement('canvas');
    roughCanvas.width = px;
    roughCanvas.height = px;
    const rctx = roughCanvas.getContext('2d');

    const rand = seededRand(isLight ? 5511 : 7799);

    const pal = isLight
      ? ['#e4d6b5', '#d5c199', '#f0e4c8', '#bea67b', '#877252', '#6b573d']
      : ['#2f4c44', '#233c36', '#3d6156', '#1a2e29', '#12201d', '#0c1614'];
    const mossPal = isLight
      ? ['#5c9446', '#447336', '#82bd5c', '#2f5228']
      : ['#3c8561', '#285e46', '#5bbd86', '#1c4232'];
    const goldAccent = isLight ? '#ebb654' : '#42f5d4';
    const goldDark = isLight ? '#9c6e26' : '#1b8c7c';

    for (let y = 0; y < px; y++) {
      for (let x = 0; x < px; x++) {
        const edge = x <= 1 || y <= 1 || x >= px - 2 || y >= px - 2;
        const innerBevel = x === 2 || y === 2 || x === 3 || y === 3 || x === px - 3 || y === px - 3 || x === px - 4 || y === px - 4;
        const dither = ((x + y) & 1) === 0;
        const rVal = rand();

        // Warm top-left directional stone lighting with subtle ordered dithering
        let col = (x + y < px * 0.72) ? (rVal > 0.35 ? pal[0] : pal[2])
                : (x + y > px * 1.28) ? (dither ? pal[1] : pal[3])
                : (rVal > 0.5 ? pal[0] : pal[1]);
        let h = 148 + Math.floor(rVal * 26);
        let rough = 150 + Math.floor(rVal * 32);

        // Micro stone speckles & pitted limestone grain
        if (rVal < 0.06) {
          col = pal[3];
          h = 112;
        } else if (rVal > 0.95) {
          col = pal[2];
          h = 185;
        }

        // Hand-chiseled stepped flagstone mortar joints (asymmetric 3-slab layout!)
        const hCrack = (y === 31 || y === 32) && x > 5 && x < px - 6;
        const vCrack1 = (x === 34 || x === 35) && y > 32 && y < px - 5;
        const vCrack2 = (x === 22) && y > 5 && y < 31;
        if (hCrack || vCrack1 || vCrack2) {
          col = (y === 31 || x === 34 || x === 22) ? pal[4] : pal[2];
          h = (y === 31 || x === 34 || x === 22) ? 46 : 196;
          rough = 225;
        }

        // Deep chamfered outer slab border & sunlit inner bevel lip
        if (edge) {
          col = pal[5];
          h = 26;
          rough = 240;
        } else if (innerBevel) {
          const isLitLip = (x === 2 || y === 2 || x === 3 || y === 3) && !(x >= px - 3 || y >= px - 3);
          col = isLitLip ? pal[2] : pal[3];
          h = isLitLip ? 222 : 84;
          rough = 122;
        }

        // Lush layered emerald moss tufts creeping out from outer corners & mortar crevices
        const cornerDist = Math.min(
          x + y,
          (px - 1 - x) + y,
          x + (px - 1 - y),
          (px - 1 - x) + (px - 1 - y)
        );
        if (!edge && cornerDist < 13 && rVal < (0.62 - cornerDist * 0.038)) {
          col = mossPal[Math.floor(rand() * mossPal.length)];
          h = 186;
          rough = 235;
        } else if ((y === 30 || y === 33) && x > 10 && x < 24 && rVal < 0.28) {
          col = mossPal[Math.floor(rand() * 3)];
          h = 175;
        }

        // Inset engraved brass / arcane essence corner studs
        const atStudX = (x === 6 || x === 7 || x === px - 7 || x === px - 8);
        const atStudY = (y === 6 || y === 7 || y === px - 7 || y === px - 8);
        if (atStudX && atStudY) {
          const isTopLeftStud = (x === 6 || x === px - 8) && (y === 6 || y === px - 8);
          col = isTopLeftStud ? goldAccent : goldDark;
          h = 242;
          rough = 42;
        }

        // Fine inset border hairline frame
        if ((x === 9 || x === px - 10) && y >= 9 && y <= px - 10 || (y === 9 || y === px - 10) && x >= 9 && x <= px - 10) {
          if (((x + y) & 1) === 0) {
            col = isLight ? pal[3] : pal[2];
          }
        }

        ctx.fillStyle = col;
        ctx.fillRect(x, y, 1, 1);
        hctx.fillStyle = `rgb(${h},${h},${h})`;
        hctx.fillRect(x, y, 1, 1);
        rctx.fillStyle = `rgb(${rough},${rough},${rough})`;
        rctx.fillRect(x, y, 1, 1);
      }
    }

    // Intricate Carved Arcane Diamond Sigil on Dark Tiles (Songs of Conquest essence tiles!)
    if (!isLight) {
      for (let i = -9; i <= 9; i++) {
        const d = 9 - Math.abs(i);
        ctx.fillStyle = 'rgba(66, 245, 212, 0.30)';
        ctx.fillRect(32 + i, 32 - d, 1, 1);
        ctx.fillRect(32 + i, 32 + d, 1, 1);
        if (Math.abs(i) <= 5) {
          const d2 = 5 - Math.abs(i);
          ctx.fillStyle = 'rgba(195, 255, 245, 0.24)';
          ctx.fillRect(32 + i, 32 - d2, 1, 1);
          ctx.fillRect(32 + i, 32 + d2, 1, 1);
        }
        rctx.fillStyle = 'rgb(52,52,52)';
        rctx.fillRect(32 + i, 32 - d, 1, 1);
        rctx.fillRect(32 + i, 32 + d, 1, 1);
      }
    }

    const map = new THREE.CanvasTexture(colCanvas);
    map.colorSpace = THREE.SRGBColorSpace;
    map.magFilter = THREE.NearestFilter;
    map.minFilter = THREE.NearestFilter;
    map.generateMipmaps = false;

    const normalMap = heightCanvasToNormalTexture(heightCanvas, 2.2, true);
    const roughnessMap = new THREE.CanvasTexture(roughCanvas);
    roughnessMap.magFilter = THREE.NearestFilter;
    roughnessMap.minFilter = THREE.NearestFilter;
    roughnessMap.generateMipmaps = false;

    const pack = { map, normalMap, roughnessMap };
    textureCache.set(key, pack);
    return pack;
  }

  // 1024x1024 Ultra-Sharp Procedural PBR Maps for 4K Desktop / HiDPI
  const size = 1024;
  const colCanvas = document.createElement('canvas');
  colCanvas.width = size;
  colCanvas.height = size;
  const ctx = colCanvas.getContext('2d');

  const heightCanvas = document.createElement('canvas');
  heightCanvas.width = size;
  heightCanvas.height = size;
  const hctx = heightCanvas.getContext('2d');

  const roughCanvas = document.createElement('canvas');
  roughCanvas.width = size;
  roughCanvas.height = size;
  const rctx = roughCanvas.getContext('2d');

  const rand = seededRand(isLight ? 4242 : 8989);

  hctx.fillStyle = '#909090';
  hctx.fillRect(0, 0, size, size);
  rctx.fillStyle = isLight ? '#484848' : '#363636';
  rctx.fillRect(0, 0, size, size);

  if (style === 'marble') {
    ctx.fillStyle = isLight ? '#eae2d4' : '#131826';
    ctx.fillRect(0, 0, size, size);

    // Subtle stratified mineral marbling
    for (let i = 0; i < 75; i++) {
      const x = rand() * size;
      const y = rand() * size;
      const r = 70 + rand() * 230;
      const grad = ctx.createRadialGradient(x, y, 6, x, y, r);
      const col = isLight
        ? `rgba(176, 162, 140, ${0.05 + rand() * 0.08})`
        : `rgba(52, 74, 126, ${0.06 + rand() * 0.10})`;
      grad.addColorStop(0, col);
      grad.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, size, size);
    }

    // Fine crystalline stone speckles for 4K micro-texture
    for (let i = 0; i < 1600; i++) {
      const sx = rand() * size;
      const sy = rand() * size;
      const a = 0.04 + rand() * 0.07;
      ctx.fillStyle = rand() > 0.5 ? `rgba(255,255,255,${a})` : `rgba(0,0,0,${a})`;
      ctx.fillRect(sx, sy, 2, 2);
      const hv = rand() > 0.5 ? 152 : 136;
      hctx.fillStyle = `rgb(${hv},${hv},${hv})`;
      hctx.fillRect(sx, sy, 2, 2);
    }

    // Razor-sharp kintsugi gold / quartz mineral veins (carved into normal + gleaming in roughness!)
    for (let v = 0; v < 12; v++) {
      ctx.beginPath();
      hctx.beginPath();
      rctx.beginPath();
      let x = rand() * size;
      let y = 0;
      ctx.moveTo(x, y);
      hctx.moveTo(x, y);
      rctx.moveTo(x, y);
      while (y < size) {
        y += 24 + rand() * 38;
        x += (rand() - 0.5) * 86;
        ctx.lineTo(x, y);
        hctx.lineTo(x, y);
        rctx.lineTo(x, y);
      }
      const w = 1.4 + rand() * 3.0;
      ctx.strokeStyle = isLight
        ? `rgba(198, 160, 92, ${0.24 + rand() * 0.24})`
        : `rgba(232, 180, 74, ${0.22 + rand() * 0.26})`;
      ctx.lineWidth = w;
      ctx.stroke();

      hctx.strokeStyle = 'rgba(42, 42, 42, 0.72)';
      hctx.lineWidth = w + 1.5;
      hctx.stroke();

      rctx.strokeStyle = '#202020'; // metallic gleaming kintsugi vein
      rctx.lineWidth = w;
      rctx.stroke();
    }

    // Precision inset brass hairline inlay + corner miter rivets
    ctx.strokeStyle = isLight ? 'rgba(182, 146, 80, 0.42)' : 'rgba(228, 182, 86, 0.34)';
    ctx.lineWidth = 4;
    ctx.strokeRect(38, 38, size - 76, size - 76);

    hctx.strokeStyle = '#282828';
    hctx.lineWidth = 18;
    hctx.strokeRect(10, 10, size - 20, size - 20);
    hctx.strokeStyle = '#dcdcdc';
    hctx.lineWidth = 7;
    hctx.strokeRect(36, 36, size - 72, size - 72);

    rctx.strokeStyle = '#c0c0c0'; // matte outer bevel edge
    rctx.lineWidth = 18;
    rctx.strokeRect(10, 10, size - 20, size - 20);
  } else if (style === 'holo') {
    ctx.fillStyle = isLight ? '#141f3a' : '#070b16';
    ctx.fillRect(0, 0, size, size);
    rctx.fillStyle = isLight ? '#383838' : '#262626';
    rctx.fillRect(0, 0, size, size);

    const step = 128;
    ctx.strokeStyle = isLight ? 'rgba(0, 245, 255, 0.18)' : 'rgba(255, 42, 133, 0.16)';
    ctx.lineWidth = 2.5;
    hctx.strokeStyle = '#484848';
    hctx.lineWidth = 4;
    rctx.strokeStyle = '#909090';
    rctx.lineWidth = 4;
    for (let i = step; i < size; i += step) {
      ctx.beginPath(); ctx.moveTo(i, 0); ctx.lineTo(i, size); ctx.stroke();
      ctx.beginPath(); ctx.moveTo(0, i); ctx.lineTo(size, i); ctx.stroke();
      hctx.beginPath(); hctx.moveTo(i, 0); hctx.lineTo(i, size); hctx.stroke();
      hctx.beginPath(); hctx.moveTo(0, i); hctx.lineTo(size, i); hctx.stroke();
      rctx.beginPath(); rctx.moveTo(i, 0); rctx.lineTo(i, size); rctx.stroke();
      rctx.beginPath(); rctx.moveTo(0, i); rctx.lineTo(size, i); rctx.stroke();
    }

    const glow = isLight ? 'rgba(0, 245, 255, 0.85)' : 'rgba(255, 42, 133, 0.68)';
    ctx.strokeStyle = glow;
    ctx.lineWidth = 8;
    const c = 112;
    ctx.beginPath();
    ctx.moveTo(26, c); ctx.lineTo(26, 26); ctx.lineTo(c, 26);
    ctx.moveTo(size - c, 26); ctx.lineTo(size - 26, 26); ctx.lineTo(size - 26, c);
    ctx.moveTo(26, size - c); ctx.lineTo(26, size - 26); ctx.lineTo(c, size - 26);
    ctx.moveTo(size - c, size - 26); ctx.lineTo(size - 26, size - 26); ctx.lineTo(size - 26, size - c);
    ctx.stroke();

    hctx.strokeStyle = '#e5e5e5';
    hctx.lineWidth = 14;
    hctx.strokeRect(22, 22, size - 44, size - 44);
  } else if (style === 'rune') {
    ctx.fillStyle = isLight ? '#7e756a' : '#201922';
    ctx.fillRect(0, 0, size, size);
    rctx.fillStyle = '#a8a8a8';
    rctx.fillRect(0, 0, size, size);

    for (let i = 0; i < 2400; i++) {
      const x = rand() * size;
      const y = rand() * size;
      const s = 3 + rand() * 8;
      const bright = rand() > 0.5;
      ctx.fillStyle = bright ? `rgba(255,245,230,${0.05 + rand() * 0.09})` : `rgba(0,0,0,${0.08 + rand() * 0.14})`;
      ctx.fillRect(x, y, s, s);
      hctx.fillStyle = bright ? '#a8a8a8' : '#565656';
      hctx.fillRect(x, y, s, s);
      rctx.fillStyle = bright ? '#c8c8c8' : '#888888';
      rctx.fillRect(x, y, s, s);
    }

    const runeCol = isLight ? 'rgba(114, 239, 221, 0.42)' : 'rgba(255, 112, 46, 0.45)';
    ctx.strokeStyle = runeCol;
    ctx.lineWidth = 6;
    hctx.strokeStyle = '#252525';
    hctx.lineWidth = 12;
    rctx.strokeStyle = '#303030';
    rctx.lineWidth = 8;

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
    drawRune(hctx);
    drawRune(rctx);

    hctx.strokeStyle = '#181818';
    hctx.lineWidth = 24;
    hctx.strokeRect(10, 10, size - 20, size - 20);
  } else {
    // Museum Grandmaster Inlaid Walnut / Maple
    ctx.fillStyle = isLight ? '#ebd4ad' : '#633c22';
    ctx.fillRect(0, 0, size, size);
    rctx.fillStyle = isLight ? '#666666' : '#585858';
    rctx.fillRect(0, 0, size, size);

    for (let y = 0; y < size; y += 4) {
      const wave = Math.sin(y * 0.02 + (isLight ? 0 : 2.1)) * 28;
      ctx.strokeStyle = isLight
        ? `rgba(165, 118, 64, ${0.12 + rand() * 0.16})`
        : `rgba(28, 14, 6, ${0.18 + rand() * 0.24})`;
      ctx.lineWidth = 2.4 + rand() * 3.6;
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.bezierCurveTo(size * 0.33, y + wave, size * 0.66, y - wave, size, y);
      ctx.stroke();

      const hv = rand() > 0.5 ? 156 : 124;
      hctx.strokeStyle = `rgb(${hv},${hv},${hv})`;
      hctx.lineWidth = 2.5;
      hctx.beginPath();
      hctx.moveTo(0, y);
      hctx.lineTo(size, y);
      hctx.stroke();
    }

    ctx.strokeStyle = isLight ? 'rgba(130, 88, 42, 0.34)' : 'rgba(224, 182, 120, 0.28)';
    ctx.lineWidth = 7;
    ctx.strokeRect(20, 20, size - 40, size - 40);
    hctx.strokeStyle = '#383838';
    hctx.lineWidth = 14;
    hctx.strokeRect(8, 8, size - 16, size - 16);
  }

  const map = new THREE.CanvasTexture(colCanvas);
  map.colorSpace = THREE.SRGBColorSpace;
  map.anisotropy = maxTextureAnisotropy;

  const normalMap = heightCanvasToNormalTexture(heightCanvas, 2.5, false);
  const roughnessMap = new THREE.CanvasTexture(roughCanvas);
  roughnessMap.anisotropy = Math.min(maxTextureAnisotropy, 8);

  const pack = { map, normalMap, roughnessMap };
  textureCache.set(key, pack);
  return pack;
}

// Brushed Damascus & Engraved Steel Armor Normal + Roughness Map Pack for Warrior Pieces
export function createArmorMaps() {
  if (textureCache.has('armor_pbr')) return textureCache.get('armor_pbr');
  const size = 512;
  const heightCanvas = document.createElement('canvas');
  heightCanvas.width = size;
  heightCanvas.height = size;
  const hctx = heightCanvas.getContext('2d');

  const roughCanvas = document.createElement('canvas');
  roughCanvas.width = size;
  roughCanvas.height = size;
  const rctx = roughCanvas.getContext('2d');

  const rand = seededRand(9901);

  hctx.fillStyle = '#808080';
  hctx.fillRect(0, 0, size, size);
  rctx.fillStyle = '#505050';
  rctx.fillRect(0, 0, size, size);

  // Fine directional brushed forged-steel grain
  for (let y = 0; y < size; y += 2) {
    const v = 114 + Math.floor(rand() * 28);
    hctx.fillStyle = `rgb(${v},${v},${v})`;
    hctx.fillRect(0, y, size, 1);
    const rv = 58 + Math.floor(rand() * 44);
    rctx.fillStyle = `rgb(${rv},${rv},${rv})`;
    rctx.fillRect(0, y, size, 2);
  }

  // Subtle Damascus wave striations & hammered micro-dimples
  hctx.strokeStyle = 'rgba(176,176,176,0.28)';
  hctx.lineWidth = 2;
  for (let i = -size; i < size * 2; i += 22) {
    hctx.beginPath();
    hctx.moveTo(i, 0);
    hctx.bezierCurveTo(i + 40, size * 0.33, i - 30, size * 0.66, i + 50, size);
    hctx.stroke();
  }

  const normalMap = heightCanvasToNormalTexture(heightCanvas, 1.85, false);
  normalMap.wrapS = THREE.RepeatWrapping;
  normalMap.wrapT = THREE.RepeatWrapping;
  normalMap.repeat.set(3, 3);

  const roughnessMap = new THREE.CanvasTexture(roughCanvas);
  roughnessMap.wrapS = THREE.RepeatWrapping;
  roughnessMap.wrapT = THREE.RepeatWrapping;
  roughnessMap.repeat.set(3, 3);

  const pack = { normalMap, roughnessMap };
  textureCache.set('armor_pbr', pack);
  return pack;
}

// Soft Grounded Ambient-Occlusion Contact Shadow under every chess warrior
export function createContactShadowTexture() {
  if (textureCache.has('contact_shadow')) return textureCache.get('contact_shadow');
  const size = 128;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');
  const grad = ctx.createRadialGradient(size / 2, size / 2, size * 0.14, size / 2, size / 2, size * 0.5);
  grad.addColorStop(0, 'rgba(0, 0, 0, 0.72)');
  grad.addColorStop(0.55, 'rgba(0, 0, 0, 0.38)');
  grad.addColorStop(1, 'rgba(0, 0, 0, 0)');
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, size, size);

  const tex = new THREE.CanvasTexture(canvas);
  textureCache.set('contact_shadow', tex);
  return tex;
}

// Crisp Floating 3D Move Classification Badge Texture (!! Brilliant, ! Great, ? Mistake, ?? Blunder, BOOK, EP!)
export function createMoveBadgeTexture(symbol, bgHex = '#26c2a3', fgHex = '#ffffff') {
  const key = `badge_${symbol}_${bgHex}_${fgHex}`;
  if (textureCache.has(key)) return textureCache.get(key);
  const size = 256;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');

  // Outer crisp halo ring
  ctx.beginPath();
  ctx.arc(size / 2, size / 2, 108, 0, Math.PI * 2);
  ctx.fillStyle = bgHex;
  ctx.fill();
  ctx.lineWidth = 14;
  ctx.strokeStyle = 'rgba(255,255,255,0.92)';
  ctx.stroke();

  // Inner subtle highlight
  ctx.beginPath();
  ctx.arc(size / 2, size / 2, 92, 0, Math.PI * 2);
  ctx.strokeStyle = 'rgba(0,0,0,0.22)';
  ctx.lineWidth = 5;
  ctx.stroke();

  const fontSize = symbol.length >= 4 ? 66 : symbol.length === 3 ? 78 : 112;
  ctx.font = `800 ${fontSize}px "Plus Jakarta Sans", "Inter", system-ui, sans-serif`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = fgHex;
  ctx.shadowColor = 'rgba(0,0,0,0.45)';
  ctx.shadowBlur = 10;
  ctx.fillText(symbol, size / 2, size / 2 + 4);

  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  textureCache.set(key, tex);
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
  const size = 256;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');
  ctx.clearRect(0, 0, size, size);
  ctx.font = '700 132px "IBM Plex Mono", "Cinzel", system-ui, sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = colorHex;
  ctx.shadowColor = 'rgba(0,0,0,0.75)';
  ctx.shadowBlur = 12;
  ctx.fillText(label, size / 2, size / 2);

  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.anisotropy = Math.min(maxTextureAnisotropy, 8);
  textureCache.set(key, tex);
  return tex;
}

// Single 4x4 Glyph Atlas containing A-H & 1-8 so all 32 board coordinates render in 1 single draw call!
export function createCoordAtlasTexture(colorHex = '#e6c278') {
  const key = `coord_atlas_${colorHex}`;
  if (textureCache.has(key)) return textureCache.get(key);
  const size = 1024;
  const cell = size / 4;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');
  ctx.clearRect(0, 0, size, size);
  ctx.font = '700 132px "IBM Plex Mono", "Cinzel", system-ui, sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = colorHex;
  ctx.shadowColor = 'rgba(0,0,0,0.78)';
  ctx.shadowBlur = 12;

  const glyphs = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', '1', '2', '3', '4', '5', '6', '7', '8'];
  for (let i = 0; i < 16; i++) {
    const col = i % 4;
    const row = Math.floor(i / 4);
    ctx.fillText(glyphs[i], col * cell + cell * 0.5, row * cell + cell * 0.5);
  }

  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.anisotropy = Math.min(maxTextureAnisotropy, 8);
  textureCache.set(key, tex);
  return tex;
}
