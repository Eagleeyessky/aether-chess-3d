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

  // 512x512 on Android/Mobile (4x faster boot, >4x native density per square!) & 1024x1024 on Desktop
  const isMob = typeof navigator !== 'undefined' && /Android|iPhone|iPad|iPod/i.test(navigator.userAgent);
  const size = isMob ? 512 : 1024;
  const sc = size / 1024;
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
  rctx.fillStyle = isLight ? '#5a5a5a' : '#3a3a3a';
  rctx.fillRect(0, 0, size, size);

  if (style === 'marble') {
    ctx.fillStyle = isLight ? '#e4d8c2' : '#202b44';
    ctx.fillRect(0, 0, size, size);

    // Rich stratified mineral marbling + soft architectural vignette depth
    for (let i = 0; i < 85; i++) {
      const x = rand() * size;
      const y = rand() * size;
      const r = (50 + rand() * 220) * sc;
      const grad = ctx.createRadialGradient(x, y, 4 * sc, x, y, r);
      const col = isLight
        ? `rgba(148, 130, 102, ${0.08 + rand() * 0.11})`
        : `rgba(74, 106, 174, ${0.10 + rand() * 0.12})`;
      grad.addColorStop(0, col);
      grad.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, size, size);
    }

    // Fine crystalline stone grain + micro-relief speckles (2x denser)
    for (let i = 0; i < 2200; i++) {
      const sx = rand() * size;
      const sy = rand() * size;
      const a = 0.05 + rand() * 0.09;
      ctx.fillStyle = rand() > 0.5 ? `rgba(255,250,240,${a})` : `rgba(18,14,10,${a})`;
      ctx.fillRect(sx, sy, 2 * sc, 2 * sc);
      const hv = rand() > 0.5 ? 168 : 122;
      hctx.fillStyle = `rgb(${hv},${hv},${hv})`;
      hctx.fillRect(sx, sy, 2 * sc, 2 * sc);
    }

    // Kintsugi gold / quartz mineral veins carved into normal + gleaming in roughness (2x richer)
    for (let v = 0; v < 18; v++) {
      ctx.beginPath();
      hctx.beginPath();
      rctx.beginPath();
      let x = rand() * size;
      let y = 0;
      ctx.moveTo(x, y);
      hctx.moveTo(x, y);
      rctx.moveTo(x, y);
      while (y < size) {
        y += (18 + rand() * 32) * sc;
        x += (rand() - 0.5) * 82 * sc;
        ctx.lineTo(x, y);
        hctx.lineTo(x, y);
        rctx.lineTo(x, y);
      }
      const w = (1.4 + rand() * 2.6) * sc;
      ctx.strokeStyle = isLight
        ? `rgba(186, 144, 72, ${0.30 + rand() * 0.25})`
        : `rgba(242, 192, 82, ${0.28 + rand() * 0.28})`;
      ctx.lineWidth = w;
      ctx.stroke();

      hctx.strokeStyle = 'rgba(32, 32, 32, 0.82)';
      hctx.lineWidth = w + 1.6 * sc;
      hctx.stroke();

      rctx.strokeStyle = '#181818';
      rctx.lineWidth = w;
      rctx.stroke();
    }

    // Triple Precision Inset Brass Filigree Frame + Carved Gothic Corner Medallions & 8-Point Rosette!
    const f1 = 30 * sc;
    const f2 = 54 * sc;
    const f3 = 72 * sc;
    ctx.strokeStyle = isLight ? 'rgba(164, 124, 52, 0.68)' : 'rgba(236, 190, 88, 0.58)';
    ctx.lineWidth = 5 * sc;
    ctx.strokeRect(f1, f1, size - f1 * 2, size - f1 * 2);
    ctx.strokeStyle = isLight ? 'rgba(136, 102, 46, 0.42)' : 'rgba(196, 160, 86, 0.36)';
    ctx.lineWidth = 2.8 * sc;
    ctx.strokeRect(f2, f2, size - f2 * 2, size - f2 * 2);
    ctx.strokeStyle = isLight ? 'rgba(136, 102, 46, 0.24)' : 'rgba(140, 174, 232, 0.24)';
    ctx.lineWidth = 1.8 * sc;
    ctx.strokeRect(f3, f3, size - f3 * 2, size - f3 * 2);

    // Engraved Gold Beading Rivet Dots along all 4 square borders!
    ctx.fillStyle = isLight ? 'rgba(176, 134, 58, 0.62)' : 'rgba(242, 196, 92, 0.58)';
    for (let k = 1; k <= 7; k++) {
      const p = f1 + ((size - f1 * 2) * k) / 8;
      for (const [bx, by] of [[p, 42 * sc], [p, size - 42 * sc], [42 * sc, p], [size - 42 * sc, p]]) {
        ctx.beginPath(); ctx.arc(bx, by, 3.6 * sc, 0, Math.PI * 2); ctx.fill();
      }
    }

    // 4 Carved Gothic Corner Heraldic Fleur/Diamond Rosettes
    const cOff = 62 * sc;
    const cRad = 18 * sc;
    ctx.fillStyle = isLight ? 'rgba(172, 132, 58, 0.65)' : 'rgba(238, 192, 90, 0.62)';
    for (const [cx, cy] of [[cOff, cOff], [size - cOff, cOff], [cOff, size - cOff], [size - cOff, size - cOff]]) {
      ctx.beginPath();
      ctx.moveTo(cx, cy - cRad); ctx.lineTo(cx + cRad * 0.42, cy - cRad * 0.42);
      ctx.lineTo(cx + cRad, cy); ctx.lineTo(cx + cRad * 0.42, cy + cRad * 0.42);
      ctx.lineTo(cx, cy + cRad); ctx.lineTo(cx - cRad * 0.42, cy + cRad * 0.42);
      ctx.lineTo(cx - cRad, cy); ctx.lineTo(cx - cRad * 0.42, cy - cRad * 0.42);
      ctx.closePath();
      ctx.fill();
    }

    // Crisp Engraved 8-Point Central Compass Star & Concentric Filigree Ring
    const mid = size * 0.5;
    const mr = 112 * sc;
    ctx.strokeStyle = isLight ? 'rgba(156, 120, 60, 0.30)' : 'rgba(232, 188, 92, 0.34)';
    ctx.lineWidth = 3.2 * sc;
    ctx.beginPath(); ctx.arc(mid, mid, mr * 0.72, 0, Math.PI * 2); ctx.stroke();
    ctx.beginPath();
    for (let s = 0; s < 8; s++) {
      const a = (s / 8) * Math.PI * 2;
      const rad = s % 2 === 0 ? mr : mr * 0.68;
      ctx.moveTo(mid, mid);
      ctx.lineTo(mid + Math.cos(a) * rad, mid + Math.sin(a) * rad);
    }
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(mid, mid - mr); ctx.lineTo(mid + mr, mid);
    ctx.lineTo(mid, mid + mr); ctx.lineTo(mid - mr, mid);
    ctx.closePath();
    ctx.stroke();

    hctx.strokeStyle = '#1d1d1d';
    hctx.lineWidth = 22 * sc;
    hctx.strokeRect(10 * sc, 10 * sc, size - 20 * sc, size - 20 * sc);
    hctx.strokeStyle = '#ececec';
    hctx.lineWidth = 8 * sc;
    hctx.strokeRect(f1, f1, size - f1 * 2, size - f1 * 2);
    hctx.strokeStyle = '#404040';
    hctx.lineWidth = 5 * sc;
    hctx.strokeRect(f2, f2, size - f2 * 2, size - f2 * 2);
    hctx.strokeStyle = '#dcdcdc';
    hctx.lineWidth = 4 * sc;
    hctx.beginPath(); hctx.arc(mid, mid, mr * 0.72, 0, Math.PI * 2); hctx.stroke();

    rctx.strokeStyle = '#c8c8c8';
    rctx.lineWidth = 18 * sc;
    rctx.strokeRect(10 * sc, 10 * sc, size - 20 * sc, size - 20 * sc);
    rctx.strokeStyle = '#181818';
    rctx.lineWidth = 6 * sc;
    rctx.strokeRect(f1, f1, size - f1 * 2, size - f1 * 2);
  } else if (style === 'holo') {
    ctx.fillStyle = isLight ? '#141f3a' : '#070b16';
    ctx.fillRect(0, 0, size, size);
    rctx.fillStyle = isLight ? '#383838' : '#262626';
    rctx.fillRect(0, 0, size, size);

    const step = 128 * sc;
    ctx.strokeStyle = isLight ? 'rgba(0, 245, 255, 0.20)' : 'rgba(255, 42, 133, 0.18)';
    ctx.lineWidth = 2.5 * sc;
    hctx.strokeStyle = '#484848';
    hctx.lineWidth = 4 * sc;
    rctx.strokeStyle = '#909090';
    rctx.lineWidth = 4 * sc;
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
    ctx.lineWidth = 8 * sc;
    const c = 112 * sc;
    const pad = 26 * sc;
    ctx.beginPath();
    ctx.moveTo(pad, c); ctx.lineTo(pad, pad); ctx.lineTo(c, pad);
    ctx.moveTo(size - c, pad); ctx.lineTo(size - pad, pad); ctx.lineTo(size - pad, c);
    ctx.moveTo(pad, size - c); ctx.lineTo(pad, size - pad); ctx.lineTo(c, size - pad);
    ctx.moveTo(size - c, size - pad); ctx.lineTo(size - pad, size - pad); ctx.lineTo(size - pad, size - c);
    ctx.stroke();

    hctx.strokeStyle = '#e5e5e5';
    hctx.lineWidth = 14 * sc;
    hctx.strokeRect(22 * sc, 22 * sc, size - 44 * sc, size - 44 * sc);
  } else if (style === 'rune') {
    ctx.fillStyle = isLight ? '#7e756a' : '#201922';
    ctx.fillRect(0, 0, size, size);
    rctx.fillStyle = '#a8a8a8';
    rctx.fillRect(0, 0, size, size);

    for (let i = 0; i < 1800; i++) {
      const x = rand() * size;
      const y = rand() * size;
      const s = (3 + rand() * 8) * sc;
      const bright = rand() > 0.5;
      ctx.fillStyle = bright ? `rgba(255,245,230,${0.05 + rand() * 0.09})` : `rgba(0,0,0,${0.08 + rand() * 0.14})`;
      ctx.fillRect(x, y, s, s);
      hctx.fillStyle = bright ? '#a8a8a8' : '#565656';
      hctx.fillRect(x, y, s, s);
      rctx.fillStyle = bright ? '#c8c8c8' : '#888888';
      rctx.fillRect(x, y, s, s);
    }

    const runeCol = isLight ? 'rgba(114, 239, 221, 0.44)' : 'rgba(255, 112, 46, 0.48)';
    ctx.strokeStyle = runeCol;
    ctx.lineWidth = 6 * sc;
    hctx.strokeStyle = '#252525';
    hctx.lineWidth = 12 * sc;
    rctx.strokeStyle = '#303030';
    rctx.lineWidth = 8 * sc;

    const rPad = 92 * sc;
    const rMid = 180 * sc;
    const drawRune = (target) => {
      target.beginPath();
      target.moveTo(size / 2, rPad);
      target.lineTo(size - rPad, size / 2);
      target.lineTo(size / 2, size - rPad);
      target.lineTo(rPad, size / 2);
      target.closePath();
      target.moveTo(size / 2, rMid);
      target.lineTo(size / 2, size - rMid);
      target.moveTo(rMid, size / 2);
      target.lineTo(size - rMid, size / 2);
      target.stroke();
    };
    drawRune(ctx);
    drawRune(hctx);
    drawRune(rctx);

    hctx.strokeStyle = '#181818';
    hctx.lineWidth = 24 * sc;
    hctx.strokeRect(10 * sc, 10 * sc, size - 20 * sc, size - 20 * sc);
  } else {
    // Museum Grandmaster Inlaid Walnut / Maple with Double Marquetry Pinstripe & Corner Flourishes
    ctx.fillStyle = isLight ? '#d8be96' : '#5e381f';
    ctx.fillRect(0, 0, size, size);
    rctx.fillStyle = isLight ? '#6a6a6a' : '#585858';
    rctx.fillRect(0, 0, size, size);

    for (let y = 0; y < size; y += 4 * sc) {
      const wave = Math.sin(y * (0.02 / sc) + (isLight ? 0 : 2.1)) * 28 * sc;
      ctx.strokeStyle = isLight
        ? `rgba(148, 102, 52, ${0.14 + rand() * 0.16})`
        : `rgba(24, 12, 5, ${0.20 + rand() * 0.24})`;
      ctx.lineWidth = (2.4 + rand() * 3.6) * sc;
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.bezierCurveTo(size * 0.33, y + wave, size * 0.66, y - wave, size, y);
      ctx.stroke();

      const hv = rand() > 0.5 ? 156 : 124;
      hctx.strokeStyle = `rgb(${hv},${hv},${hv})`;
      hctx.lineWidth = 2.5 * sc;
      hctx.beginPath();
      hctx.moveTo(0, y);
      hctx.lineTo(size, y);
      hctx.stroke();
    }

    // Double marquetry inlay border
    ctx.strokeStyle = isLight ? 'rgba(116, 74, 34, 0.45)' : 'rgba(224, 182, 120, 0.36)';
    ctx.lineWidth = 7 * sc;
    ctx.strokeRect(22 * sc, 22 * sc, size - 44 * sc, size - 44 * sc);
    ctx.strokeStyle = isLight ? 'rgba(166, 118, 60, 0.32)' : 'rgba(242, 206, 146, 0.24)';
    ctx.lineWidth = 3 * sc;
    ctx.strokeRect(46 * sc, 46 * sc, size - 92 * sc, size - 92 * sc);

    hctx.strokeStyle = '#383838';
    hctx.lineWidth = 14 * sc;
    hctx.strokeRect(8 * sc, 8 * sc, size - 16 * sc, size - 16 * sc);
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

// Brushed Damascus, Hammered Relief & Engraved Filigree Normal + Roughness + Brocade Cloth Pack for 3D Warriors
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
  rctx.fillStyle = '#525252';
  rctx.fillRect(0, 0, size, size);

  // Fine directional brushed forged-steel grain
  for (let y = 0; y < size; y += 2) {
    const v = 112 + Math.floor(rand() * 32);
    hctx.fillStyle = `rgb(${v},${v},${v})`;
    hctx.fillRect(0, y, size, 1);
    const rv = 56 + Math.floor(rand() * 44);
    rctx.fillStyle = `rgb(${rv},${rv},${rv})`;
    rctx.fillRect(0, y, size, 2);
  }

  // Hammered micro-dimples for hand-forged museum miniature feel
  for (let i = 0; i < 420; i++) {
    const dx = rand() * size;
    const dy = rand() * size;
    const dr = 3 + rand() * 7;
    const g = hctx.createRadialGradient(dx, dy, 0.5, dx, dy, dr);
    const bright = rand() > 0.45 ? 'rgba(195,195,195,0.22)' : 'rgba(62,62,62,0.24)';
    g.addColorStop(0, bright);
    g.addColorStop(1, 'rgba(128,128,128,0)');
    hctx.fillStyle = g;
    hctx.fillRect(dx - dr, dy - dr, dr * 2, dr * 2);
  }

  // Damascus wave striations + subtle engraved Gothic diamond filigree lattice
  hctx.strokeStyle = 'rgba(186,186,186,0.34)';
  hctx.lineWidth = 2.2;
  for (let i = -size; i < size * 2; i += 20) {
    hctx.beginPath();
    hctx.moveTo(i, 0);
    hctx.bezierCurveTo(i + 40, size * 0.33, i - 30, size * 0.66, i + 50, size);
    hctx.stroke();
  }
  hctx.strokeStyle = 'rgba(54,54,54,0.30)';
  hctx.lineWidth = 1.6;
  const step = 64;
  for (let i = -size; i < size * 2; i += step) {
    hctx.beginPath(); hctx.moveTo(i, 0); hctx.lineTo(i + size, size); hctx.stroke();
    hctx.beginPath(); hctx.moveTo(i + size, 0); hctx.lineTo(i, size); hctx.stroke();
  }

  // Subtle embossed plate rivet dots at filigree intersections
  for (let y = 0; y < size; y += step) {
    for (let x = 0; x < size; x += step) {
      hctx.fillStyle = 'rgba(225,225,225,0.45)';
      hctx.beginPath();
      hctx.arc(x, y, 3.2, 0, Math.PI * 2);
      hctx.fill();
    }
  }

  const normalMap = heightCanvasToNormalTexture(heightCanvas, 2.25, false);
  normalMap.wrapS = THREE.RepeatWrapping;
  normalMap.wrapT = THREE.RepeatWrapping;
  normalMap.repeat.set(3, 3);

  const roughnessMap = new THREE.CanvasTexture(roughCanvas);
  roughnessMap.wrapS = THREE.RepeatWrapping;
  roughnessMap.wrapT = THREE.RepeatWrapping;
  roughnessMap.repeat.set(3, 3);

  // Woven Royal Brocade / Velvet Normal Map for warrior capes, tabards, kaftans & gowns!
  const bSize = 256;
  const bCanvas = document.createElement('canvas');
  bCanvas.width = bSize;
  bCanvas.height = bSize;
  const bctx = bCanvas.getContext('2d');
  bctx.fillStyle = '#808080';
  bctx.fillRect(0, 0, bSize, bSize);
  for (let y = 0; y < bSize; y += 4) {
    for (let x = 0; x < bSize; x += 4) {
      const weave = (((x >> 2) + (y >> 2)) & 1) ? 168 : 92;
      bctx.fillStyle = `rgb(${weave},${weave},${weave})`;
      bctx.fillRect(x, y, 3, 3);
    }
  }
  bctx.strokeStyle = 'rgba(215,215,215,0.42)';
  bctx.lineWidth = 2;
  for (let i = -bSize; i < bSize * 2; i += 32) {
    bctx.beginPath(); bctx.moveTo(i, 0); bctx.lineTo(i + bSize, bSize); bctx.stroke();
    bctx.beginPath(); bctx.moveTo(i + bSize, 0); bctx.lineTo(i, bSize); bctx.stroke();
  }
  const clothNormalMap = heightCanvasToNormalTexture(bCanvas, 1.75, false);
  clothNormalMap.wrapS = THREE.RepeatWrapping;
  clothNormalMap.wrapT = THREE.RepeatWrapping;
  clothNormalMap.repeat.set(4, 4);

  const pack = { normalMap, roughnessMap, clothNormalMap };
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

// Ornate Radial Gilded Compass-Mosaic Texture for the Upper Imperial Council Terrace Floor
export function createPlazaFloorTexture(themeId = 'celestial') {
  const key = `plaza_floor_${themeId}`;
  if (textureCache.has(key)) return textureCache.get(key);
  const size = 512;
  const c = document.createElement('canvas');
  c.width = size;
  c.height = size;
  const ctx = c.getContext('2d');
  const cx = size / 2;
  const cy = size / 2;

  const palettes = {
    celestial: { base: '#7d7668', stone: '#9a9282', mortar: '#4b453c', gold: '#ebc154', glow: 'rgba(255,214,132,0.28)' },
    cyber:     { base: '#0c0d1f', stone: '#161b3a', mortar: '#060712', gold: '#00e8ff', glow: 'rgba(255,42,133,0.24)' },
    arcane:    { base: '#2b1d24', stone: '#3f2b34', mortar: '#160d12', gold: '#ff8a42', glow: 'rgba(114,239,221,0.24)' },
    conquest:  { base: '#304438', stone: '#425c4c', mortar: '#1a261f', gold: '#e8bc58', glow: 'rgba(110,245,212,0.24)' },
    walnut:    { base: '#3d2f24', stone: '#544032', mortar: '#211812', gold: '#e0b05c', glow: 'rgba(255,218,142,0.24)' },
  };
  const pal = palettes[themeId] || palettes.celestial;

  ctx.fillStyle = pal.base;
  ctx.fillRect(0, 0, size, size);

  // Radial concentric stone paving rings
  const rings = [248, 224, 196, 166, 134, 102];
  for (let r = 0; r < rings.length; r++) {
    ctx.beginPath();
    ctx.arc(cx, cy, rings[r], 0, Math.PI * 2);
    ctx.fillStyle = r % 2 === 0 ? pal.stone : pal.base;
    ctx.fill();
    ctx.strokeStyle = pal.mortar;
    ctx.lineWidth = 3;
    ctx.stroke();
  }

  // Radial ashlar paving joints
  ctx.strokeStyle = pal.mortar;
  ctx.lineWidth = 2.2;
  for (let i = 0; i < 32; i++) {
    const a = (i / 32) * Math.PI * 2;
    const rStart = i % 2 === 0 ? 102 : 166;
    ctx.beginPath();
    ctx.moveTo(cx + Math.cos(a) * rStart, cy + Math.sin(a) * rStart);
    ctx.lineTo(cx + Math.cos(a) * 248, cy + Math.sin(a) * 248);
    ctx.stroke();
  }

  // Soft arcane glow ring & double gilded inlaid compass borders
  const grad = ctx.createRadialGradient(cx, cy, 110, cx, cy, 245);
  grad.addColorStop(0, 'rgba(0,0,0,0)');
  grad.addColorStop(0.55, pal.glow);
  grad.addColorStop(1, 'rgba(0,0,0,0)');
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, size, size);

  ctx.strokeStyle = pal.gold;
  ctx.lineWidth = 4;
  ctx.beginPath(); ctx.arc(cx, cy, 236, 0, Math.PI * 2); ctx.stroke();
  ctx.lineWidth = 2;
  ctx.beginPath(); ctx.arc(cx, cy, 222, 0, Math.PI * 2); ctx.stroke();
  ctx.beginPath(); ctx.arc(cx, cy, 168, 0, Math.PI * 2); ctx.stroke();

  // 16-point gilded heraldic compass spikes radiating across the courtyard
  ctx.fillStyle = pal.gold;
  for (let i = 0; i < 16; i++) {
    const a = (i / 16) * Math.PI * 2;
    const major = i % 2 === 0;
    const rIn = major ? 168 : 196;
    const rOut = major ? 234 : 220;
    const halfW = major ? 0.045 : 0.025;
    ctx.beginPath();
    ctx.moveTo(cx + Math.cos(a) * rOut, cy + Math.sin(a) * rOut);
    ctx.lineTo(cx + Math.cos(a + halfW) * rIn, cy + Math.sin(a + halfW) * rIn);
    ctx.lineTo(cx + Math.cos(a - halfW) * rIn, cy + Math.sin(a - halfW) * rIn);
    ctx.closePath();
    ctx.globalAlpha = major ? 0.65 : 0.35;
    ctx.fill();
  }
  ctx.globalAlpha = 1.0;

  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.anisotropy = Math.min(maxTextureAnisotropy, 4);
  textureCache.set(key, tex);
  return tex;
}

// Seamless Soft High-Altitude Twilight Cloud Belt Texture for 360° 3D Sky Ring
export function createSkyCloudTexture() {
  if (textureCache.has('sky_clouds')) return textureCache.get('sky_clouds');
  const w = 512;
  const h = 128;
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  const ctx = c.getContext('2d');
  ctx.clearRect(0, 0, w, h);

  const rand = seededRand(7474);
  for (let i = 0; i < 42; i++) {
    const x = rand() * w;
    const y = 26 + rand() * (h - 52);
    const rx = 28 + rand() * 58;
    const ry = 10 + rand() * 20;
    const alpha = 0.08 + rand() * 0.14;
    for (const ox of [0, -w, w]) {
      ctx.save();
      ctx.translate(x + ox, y);
      ctx.scale(1, ry / rx);
      const g = ctx.createRadialGradient(0, 0, rx * 0.1, 0, 0, rx);
      g.addColorStop(0, `rgba(255, 248, 236, ${alpha})`);
      g.addColorStop(0.55, `rgba(210, 224, 248, ${alpha * 0.45})`);
      g.addColorStop(1, 'rgba(210, 224, 248, 0)');
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(0, 0, rx, 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();
    }
  }

  const tex = new THREE.CanvasTexture(c);
  tex.wrapS = THREE.RepeatWrapping;
  tex.wrapT = THREE.ClampToEdgeWrapping;
  tex.repeat.set(3, 1);
  textureCache.set('sky_clouds', tex);
  return tex;
}

// Chivalry-Inspired Faction Cloak Fabric Texture (White = Agatha Knights Blue/Gold | Black = Mason Order Crimson/Iron)
export function createCloakTexture(faction = 'agatha') {
  const key = `cloak_tex_${faction}`;
  if (textureCache.has(key)) return textureCache.get(key);
  const w = 256;
  const h = 256;
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  const ctx = c.getContext('2d');

  if (faction === 'agatha') {
    // Agatha Knights: Rich Royal Cobalt Blue woven wool with golden lion-cross crest & triple gold hem border
    const grad = ctx.createLinearGradient(0, 0, 0, h);
    grad.addColorStop(0, '#10347a');
    grad.addColorStop(0.45, '#1b55bd');
    grad.addColorStop(0.85, '#154296');
    grad.addColorStop(1, '#0e2c68');
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, w, h);

    // Subtle woven medieval twill cross-hatch
    ctx.strokeStyle = 'rgba(255,255,255,0.045)';
    ctx.lineWidth = 1;
    for (let y = 0; y < h; y += 6) {
      ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(w, y); ctx.stroke();
    }
    for (let x = 0; x < w; x += 8) {
      ctx.beginPath(); ctx.moveTo(x, 0); ctx.lineTo(x, h); ctx.stroke();
    }

    // Center Agatha Golden Cross-and-Crown heraldic embroidery on the cloak back!
    ctx.fillStyle = 'rgba(240, 194, 72, 0.88)';
    ctx.fillRect(w * 0.5 - 11, 52, 22, 118);
    ctx.fillRect(w * 0.5 - 48, 86, 96, 22);
    // Crisp white inner cross inlay (Agatha blue/white/gold triad!)
    ctx.fillStyle = 'rgba(240, 245, 255, 0.78)';
    ctx.fillRect(w * 0.5 - 5, 58, 10, 106);
    ctx.fillRect(w * 0.5 - 42, 92, 84, 10);
    // Golden heraldic lozenge center & side gold edging
    ctx.fillStyle = '#f5ca5c';
    ctx.beginPath();
    ctx.moveTo(w * 0.5, 80); ctx.lineTo(w * 0.5 + 17, 97);
    ctx.lineTo(w * 0.5, 114); ctx.lineTo(w * 0.5 - 17, 97);
    ctx.closePath(); ctx.fill();

    // Triple-stitched Golden Hem & Side Trim Borders (v=0 is bottom hem, y=h in Canvas!)
    ctx.fillStyle = '#e5b23e';
    ctx.fillRect(0, 0, 14, h);
    ctx.fillRect(w - 14, 0, 14, h);
    ctx.fillRect(0, h - 24, w, 14);
    ctx.fillStyle = '#fff0b3';
    ctx.fillRect(0, h - 28, w, 3);
    ctx.fillRect(0, h - 8, w, 4);
  } else {
    // Mason Order: Brutal Blood-Crimson & Blackened Charcoal split war-cloak with Iron Eagle chevron & spiked bronze hem!
    const grad = ctx.createLinearGradient(0, 0, 0, h);
    grad.addColorStop(0, '#5a090f');
    grad.addColorStop(0.45, '#ad141e');
    grad.addColorStop(0.84, '#7d0d16');
    grad.addColorStop(1, '#2a080c');
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, w, h);

    // Dark obsidian side flanks & vertical battle-weathered slashes
    ctx.fillStyle = 'rgba(14, 15, 20, 0.72)';
    ctx.fillRect(0, 0, 34, h);
    ctx.fillRect(w - 34, 0, 34, h);

    // Coarse battle-wool weave + charcoal soot weathering
    ctx.strokeStyle = 'rgba(0,0,0,0.16)';
    ctx.lineWidth = 1.5;
    for (let y = 0; y < h; y += 5) {
      ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(w, y); ctx.stroke();
    }

    // Mason Order Black-and-Bronze Stylized War-Eagle / Jagged Talon Emblem!
    ctx.fillStyle = '#121318';
    ctx.beginPath();
    ctx.moveTo(w * 0.5, 48);
    ctx.lineTo(w * 0.5 + 18, 72);
    ctx.lineTo(w * 0.5 + 70, 62);
    ctx.lineTo(w * 0.5 + 54, 102);
    ctx.lineTo(w * 0.5 + 22, 114);
    ctx.lineTo(w * 0.5 + 32, 166);
    ctx.lineTo(w * 0.5, 146);
    ctx.lineTo(w * 0.5 - 32, 166);
    ctx.lineTo(w * 0.5 - 22, 114);
    ctx.lineTo(w * 0.5 - 54, 102);
    ctx.lineTo(w * 0.5 - 70, 62);
    ctx.lineTo(w * 0.5 - 18, 72);
    ctx.closePath();
    ctx.fill();
    ctx.strokeStyle = '#df8a38';
    ctx.lineWidth = 4;
    ctx.stroke();

    // Glowing crimson-bronze jagged sawtooth war-border along hem!
    ctx.fillStyle = '#14161c';
    ctx.fillRect(0, h - 30, w, 30);
    ctx.fillStyle = '#d47c2e';
    for (let x = 0; x < w; x += 24) {
      ctx.beginPath();
      ctx.moveTo(x, h - 28);
      ctx.lineTo(x + 12, h - 42);
      ctx.lineTo(x + 24, h - 28);
      ctx.closePath();
      ctx.fill();
    }
    ctx.fillRect(28, 0, 7, h);
    ctx.fillRect(w - 35, 0, 7, h);
  }

  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.anisotropy = Math.min(maxTextureAnisotropy, 4);
  textureCache.set(key, tex);
  return tex;
}

// Tall Heraldic 3D Courtyard War-Banner Texture (Agatha Blue-Gold Lion & Cross vs Mason Red-Black War-Eagle)
export function createFactionBannerTexture(faction = 'agatha') {
  const key = `banner_tex_${faction}`;
  if (textureCache.has(key)) return textureCache.get(key);
  const w = 256;
  const h = 512;
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  const ctx = c.getContext('2d');

  if (faction === 'agatha') {
    // Agatha Knights Royal Blue & Crisp Ivory Quartered War-Standard!
    ctx.fillStyle = '#15469e';
    ctx.fillRect(0, 0, w, h);
    ctx.fillStyle = '#e7edf6';
    ctx.fillRect(w * 0.5, 0, w * 0.5, h * 0.44);
    ctx.fillRect(0, h * 0.44, w * 0.5, h * 0.56);

    // Rich vertical shade & weave
    const shade = ctx.createLinearGradient(0, 0, w, 0);
    shade.addColorStop(0, 'rgba(0,0,0,0.28)');
    shade.addColorStop(0.5, 'rgba(255,255,255,0.08)');
    shade.addColorStop(1, 'rgba(0,0,0,0.28)');
    ctx.fillStyle = shade;
    ctx.fillRect(0, 0, w, h);

    // Bold Golden Agatha Cross dividing the standard
    ctx.fillStyle = '#e6b53f';
    ctx.fillRect(w * 0.5 - 16, 0, 32, h);
    ctx.fillRect(0, h * 0.44 - 16, w, 32);

    // Central Royal Blue & Gold Shield Medallion with Crowned Cross
    ctx.beginPath();
    ctx.arc(w * 0.5, h * 0.44, 62, 0, Math.PI * 2);
    ctx.fillStyle = '#10357a';
    ctx.fill();
    ctx.lineWidth = 10;
    ctx.strokeStyle = '#f2c652';
    ctx.stroke();

    // Stylized Golden Lion-Crown Emblem inside Medallion
    ctx.fillStyle = '#ffe182';
    ctx.beginPath();
    ctx.moveTo(w * 0.5 - 30, h * 0.44 + 16);
    ctx.lineTo(w * 0.5 - 36, h * 0.44 - 14);
    ctx.lineTo(w * 0.5 - 14, h * 0.44 - 2);
    ctx.lineTo(w * 0.5,      h * 0.44 - 30);
    ctx.lineTo(w * 0.5 + 14, h * 0.44 - 2);
    ctx.lineTo(w * 0.5 + 36, h * 0.44 - 14);
    ctx.lineTo(w * 0.5 + 30, h * 0.44 + 16);
    ctx.closePath();
    ctx.fill();
    ctx.fillRect(w * 0.5 - 32, h * 0.44 + 20, 64, 12);

    // Gold border trim
    ctx.strokeStyle = '#e6b53f';
    ctx.lineWidth = 14;
    ctx.strokeRect(7, 7, w - 14, h - 14);
  } else {
    // Mason Order Blood-Red & Obsidian Black War-Standard!
    ctx.fillStyle = '#14161d';
    ctx.fillRect(0, 0, w, h);
    ctx.fillStyle = '#a8121c';
    ctx.beginPath();
    ctx.moveTo(26, 20);
    ctx.lineTo(w - 26, 20);
    ctx.lineTo(w - 26, h * 0.78);
    ctx.lineTo(w * 0.5, h - 22);
    ctx.lineTo(26, h * 0.78);
    ctx.closePath();
    ctx.fill();

    // Bold Black Chevron Slash & Iron Border
    ctx.fillStyle = '#111319';
    ctx.beginPath();
    ctx.moveTo(0, h * 0.24);
    ctx.lineTo(w * 0.5, h * 0.42);
    ctx.lineTo(w, h * 0.24);
    ctx.lineTo(w, h * 0.34);
    ctx.lineTo(w * 0.5, h * 0.52);
    ctx.lineTo(0, h * 0.34);
    ctx.closePath();
    ctx.fill();

    // Ferocious Mason Spread War-Eagle & Iron Horns in Blood-Gold & Obsidian!
    ctx.fillStyle = '#0e1015';
    ctx.beginPath();
    ctx.moveTo(w * 0.5, h * 0.28);
    ctx.lineTo(w * 0.5 + 24, h * 0.36);
    ctx.lineTo(w * 0.5 + 94, h * 0.32);
    ctx.lineTo(w * 0.5 + 78, h * 0.48);
    ctx.lineTo(w * 0.5 + 32, h * 0.53);
    ctx.lineTo(w * 0.5 + 48, h * 0.68);
    ctx.lineTo(w * 0.5,      h * 0.61);
    ctx.lineTo(w * 0.5 - 48, h * 0.68);
    ctx.lineTo(w * 0.5 - 32, h * 0.53);
    ctx.lineTo(w * 0.5 - 78, h * 0.48);
    ctx.lineTo(w * 0.5 - 94, h * 0.32);
    ctx.lineTo(w * 0.5 - 24, h * 0.36);
    ctx.closePath();
    ctx.fill();
    ctx.strokeStyle = '#df8a36';
    ctx.lineWidth = 7;
    ctx.stroke();

    // Glowing Crimson Core Eye on Mason Eagle
    ctx.fillStyle = '#ff3848';
    ctx.beginPath();
    ctx.arc(w * 0.5, h * 0.44, 12, 0, Math.PI * 2);
    ctx.fill();

    // Forged Iron-Bronze perimeter trim
    ctx.strokeStyle = '#c8772e';
    ctx.lineWidth = 12;
    ctx.strokeRect(6, 6, w - 12, h - 12);
  }

  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.anisotropy = Math.min(maxTextureAnisotropy, 4);
  textureCache.set(key, tex);
  return tex;
}
