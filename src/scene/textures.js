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

  // Hand-crafted 32x32 NearestFilter Pixel-Art Flagstones with TRUE pixel Normal & Roughness maps (Songs of Conquest!)
  if (style === 'conquest') {
    const px = 32;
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
      ? ['#dfd0ab', '#ceb88c', '#eadcc0', '#b79e72', '#867150']
      : ['#2d4740', '#223833', '#39594f', '#192a26', '#4a7060'];
    const mossPal = isLight ? ['#5c8f46', '#426e35', '#7cb35b'] : ['#3d805e', '#2b5e46', '#56ad7b'];
    const goldAccent = isLight ? '#e4ae4f' : '#40f2d0';

    for (let y = 0; y < px; y++) {
      for (let x = 0; x < px; x++) {
        const edge = x === 0 || y === 0 || x === px - 1 || y === px - 1;
        const innerBevel = x === 1 || y === 1 || x === px - 2 || y === px - 2;
        let col = pal[Math.floor(rand() * 3)];
        let h = 148 + Math.floor(rand() * 24);
        let rough = 152 + Math.floor(rand() * 28);

        // Chiseled flagstone joint cracks
        if ((y === 15 && x > 3 && x < px - 4) || (x === 16 && y > 15 && y < px - 3)) {
          col = pal[4];
          h = 52;
          rough = 225;
        }
        if (edge) {
          col = isLight ? '#6b573d' : '#0f1917';
          h = 28;
          rough = 235;
        } else if (innerBevel) {
          col = (x === 1 || y === 1) ? pal[2] : pal[3];
          h = (x === 1 || y === 1) ? 215 : 88;
          rough = 128;
        }

        const cornerDist = Math.min(x + y, (px - 1 - x) + (px - 1 - y));
        if (!edge && cornerDist < 6 && rand() < 0.48) {
          col = mossPal[Math.floor(rand() * mossPal.length)];
          h = 178;
          rough = 240;
        }

        // Recessed gold / arcane essence corner rivets (shiny low roughness!)
        if ((x === 3 || x === px - 4) && (y === 3 || y === px - 4)) {
          col = goldAccent;
          h = 240;
          rough = 48;
        }

        ctx.fillStyle = col;
        ctx.fillRect(x, y, 1, 1);
        hctx.fillStyle = `rgb(${h},${h},${h})`;
        hctx.fillRect(x, y, 1, 1);
        rctx.fillStyle = `rgb(${rough},${rough},${rough})`;
        rctx.fillRect(x, y, 1, 1);
      }
    }

    if (!isLight) {
      ctx.fillStyle = 'rgba(64, 242, 208, 0.34)';
      for (let i = -4; i <= 4; i++) {
        const d = 4 - Math.abs(i);
        ctx.fillRect(16 + i, 16 - d, 1, 1);
        ctx.fillRect(16 + i, 16 + d, 1, 1);
        rctx.fillStyle = 'rgb(60,60,60)';
        rctx.fillRect(16 + i, 16 - d, 1, 1);
        rctx.fillRect(16 + i, 16 + d, 1, 1);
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
