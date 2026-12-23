import * as THREE from 'three';

// Hand-Crafted Songs of Conquest 2D Pixel-Art Battlefield Board, Twilight Courtyard Clearing
// & Crisp Pixel-Art Tactical Overlays (Crossed Swords, Arcane Selection Rune, Check Danger Sigil!)
// Entire 64-square 4-variant board + carved fortress rim + coordinates = 1 single draw call!

const cache = new Map();

function seededRand(seed) {
  let s = seed % 2147483647;
  if (s <= 0) s += 2147483646;
  return () => {
    s = (s * 16807) % 2147483647;
    return (s - 1) / 2147483646;
  };
}

function makeCanvas(w, h) {
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  const ctx = c.getContext('2d');
  ctx.imageSmoothingEnabled = false;
  return { c, ctx };
}

function toNearestTex(canvas, srgb = true) {
  const tex = new THREE.CanvasTexture(canvas);
  if (srgb) tex.colorSpace = THREE.SRGBColorSpace;
  tex.magFilter = THREE.NearestFilter;
  tex.minFilter = THREE.NearestFilter;
  tex.generateMipmaps = false;
  return tex;
}

// Realm-Specific Pixel-Art Palettes so ALL 5 Realms transform the entire 2D Pixel Board & Courtyard!
const REALM_2D_PALETTES = {
  conquest: {
    light: ['#e7d9b8', '#d7c39b', '#f2e6cb', '#bfa67a', '#8c7654', '#69553b'],
    dark:  ['#315148', '#253f38', '#41685c', '#1b2f2a', '#13221f', '#0c1614'],
    mossL: ['#5c9446', '#427034', '#85c25e', '#2d5026'],
    mossD: ['#3c8a64', '#265c44', '#5ec48c', '#1a3f30'],
    goldL: '#f4c553', goldLD: '#9c6e26',
    goldD: '#4df5d8', goldDD: '#1b8a78',
    rune:  'rgba(66, 245, 212, 0.34)', runeHi: 'rgba(204, 255, 245, 0.28)',
    rimA: '#2f2925', rimB: '#26211e', rimHi: '#594c3f', trimA: '#f2c152', trimB: '#c98e2c',
    turf: ['#1e382b', '#172d24', '#264533', '#11221c', '#2f543b'],
    voidBg: '#091213', flower: ['#ffd859', '#6ef5dc', '#ff7b89', '#fff4d4'],
    hasMoss: true,
  },
  celestial: {
    light: ['#d8ceb8', '#c7baa0', '#e8dec8', '#ab9d84', '#7a6e5b', '#4d443b'],
    dark:  ['#222c47', '#192138', '#314066', '#121829', '#0c101c', '#070a12'],
    mossL: ['#e8c66b', '#bfa04d', '#fff0b3', '#8c7030'],
    mossD: ['#5787d9', '#385ea3', '#8cb5ff', '#223a6b'],
    goldL: '#f7d168', goldLD: '#a67b26',
    goldD: '#ffd973', goldDD: '#8f651d',
    rune:  'rgba(247, 209, 104, 0.34)', runeHi: 'rgba(255, 245, 204, 0.30)',
    rimA: '#1d2233', rimB: '#151926', rimHi: '#424e73', trimA: '#f7d168', trimB: '#b88a2e',
    turf: ['#111626', '#0d1220', '#182038', '#0a0e1a', '#1e2845'],
    voidBg: '#060812', flower: ['#ffe48a', '#7eb6ff', '#ffffff', '#d4b2ff'],
    hasMoss: false,
  },
  cyber: {
    light: ['#1d2c4f', '#15223d', '#293e6e', '#0f182e', '#0a1021', '#050812'],
    dark:  ['#121126', '#0c0b1c', '#1d193b', '#080714', '#05040d', '#020208'],
    mossL: ['#00f5ff', '#00a8b8', '#9efcff', '#005e6b'],
    mossD: ['#ff2a85', '#b8145b', '#ff85b8', '#6b0a34'],
    goldL: '#00f5ff', goldLD: '#007a8a',
    goldD: '#ff2a85', goldDD: '#8a1248',
    rune:  'rgba(0, 245, 255, 0.42)', runeHi: 'rgba(255, 42, 133, 0.38)',
    rimA: '#141729', rimB: '#0d0f1c', rimHi: '#2a345c', trimA: '#00f5ff', trimB: '#ff2a85',
    turf: ['#090c1a', '#070914', '#10152b', '#050710', '#161b36'],
    voidBg: '#03040a', flower: ['#00f5ff', '#ff2a85', '#9d4edd', '#ffffff'],
    hasMoss: false,
  },
  arcane: {
    light: ['#8c7f73', '#73685e', '#a6988a', '#594f48', '#3d3530', '#241e1c'],
    dark:  ['#261c26', '#1c141c', '#362736', '#140e14', '#0d090d', '#080508'],
    mossL: ['#ff7b3b', '#c44518', '#ffc266', '#75230b'],
    mossD: ['#56cfe1', '#2c8a9e', '#a8f0fa', '#1a5361'],
    goldL: '#ff923b', goldLD: '#993d14',
    goldD: '#56cfe1', goldDD: '#247485',
    rune:  'rgba(255, 110, 46, 0.42)', runeHi: 'rgba(114, 239, 221, 0.35)',
    rimA: '#241b21', rimB: '#1a1318', rimHi: '#4a3640', trimA: '#ff7b3b', trimB: '#b53c14',
    turf: ['#181217', '#120d12', '#21181f', '#0d090d', '#2b1c1c'],
    voidBg: '#080508', flower: ['#ff6b2b', '#72efdd', '#ffd166', '#ff3b5c'],
    hasMoss: false,
  },
  walnut: {
    light: ['#ebd6b0', '#dcc296', '#f5e6c8', '#c4a778', '#997c52', '#6e5638'],
    dark:  ['#6e4429', '#59351e', '#825436', '#452815', '#301b0d', '#1f1007'],
    mossL: ['#c4a778', '#a6895c', '#e0c99e', '#806540'],
    mossD: ['#8a5c3c', '#6e452a', '#a67552', '#4a2c18'],
    goldL: '#e6b85c', goldLD: '#8f6424',
    goldD: '#d4a373', goldDD: '#6e4724',
    rune:  'rgba(224, 182, 120, 0.24)', runeHi: 'rgba(255, 232, 184, 0.18)',
    rimA: '#332014', rimB: '#26170e', rimHi: '#5e3c24', trimA: '#d4a373', trimB: '#8f6438',
    turf: ['#172b20', '#122219', '#1e3628', '#0d1a13', '#233d2e'],
    voidBg: '#09120e', flower: ['#e9c46a', '#f4a261', '#d4a373', '#fff4d4'],
    hasMoss: false,
  },
};

// Paint ONE individual 64x64 stone flagstone with 4 distinct artist variants per color!
function paintBoardTile(ctx, ox, oy, isLight, variant, seed, realm) {
  const rand = seededRand(seed);
  const pal = isLight ? realm.light : realm.dark;
  const mossPal = isLight ? realm.mossL : realm.mossD;
  const goldHi = isLight ? realm.goldL : realm.goldD;
  const goldD  = isLight ? realm.goldLD : realm.goldDD;

  for (let y = 0; y < 64; y++) {
    for (let x = 0; x < 64; x++) {
      const edge = x <= 1 || y <= 1 || x >= 62 || y >= 62;
      const bevel = x === 2 || y === 2 || x === 3 || y === 3 || x === 60 || y === 60 || x === 61 || y === 61;
      const dither = ((x + y) & 1) === 0;
      const rv = rand();

      let col = (x + y < 44) ? (rv > 0.35 ? pal[0] : pal[2])
              : (x + y > 84) ? (dither ? pal[1] : pal[3])
              : (rv > 0.5 ? pal[0] : pal[1]);

      if (rv < 0.055) col = pal[3];
      else if (rv > 0.955) col = pal[2];

      // 4 distinct hand-chiseled masonry slab patterns so adjacent tiles never look repetitive!
      let isMortar = false;
      let isMortarLip = false;
      if (variant === 0) {
        isMortar = (y === 31 && x > 5 && x < 58) || (x === 34 && y > 31 && y < 58) || (x === 22 && y > 5 && y < 31);
        isMortarLip = (y === 32 && x > 5 && x < 58) || (x === 35 && y > 32 && y < 58) || (x === 23 && y > 5 && y < 31);
      } else if (variant === 1) {
        isMortar = (y === 22 && x > 5 && x < 58) || (y === 44 && x > 5 && x < 58) || (x === 38 && y > 22 && y < 44);
        isMortarLip = (y === 23 && x > 5 && x < 58) || (y === 45 && x > 5 && x < 58);
      } else if (variant === 2) {
        isMortar = (x === 31 && y > 5 && y < 58) || (y === 36 && x > 5 && x < 31) || (y === 24 && x > 31 && x < 58);
        isMortarLip = (x === 32 && y > 5 && y < 58) || (y === 37 && x > 5 && x < 31);
      } else {
        // Diagonal cracked ancient temple flagstone!
        isMortar = (Math.abs(x - y) === 1 && x > 14 && x < 50 && ((x + y) % 5 !== 0));
        isMortarLip = (x - y === 2 && x > 14 && x < 50);
      }

      if (isMortar) col = pal[4];
      else if (isMortarLip) col = pal[2];

      if (edge) {
        col = pal[5];
      } else if (bevel) {
        const lit = (x <= 3 || y <= 3) && !(x >= 60 || y >= 60);
        col = lit ? pal[2] : pal[3];
      }

      // Lush creeping corner moss tufts (or subtle inlaid accents in non-moss realms)
      const cDist = Math.min(x + y, (63 - x) + y, x + (63 - y), (63 - x) + (63 - y));
      const mossReach = realm.hasMoss ? (variant === 1 || variant === 3 ? 15 : 11) : 6;
      if (!edge && cDist < mossReach && rv < (realm.hasMoss ? (0.64 - cDist * 0.036) : 0.25)) {
        col = mossPal[Math.floor(rand() * mossPal.length)];
      }

      // Inset carved double-hairline filigree frame + corner L-brackets!
      const inFrame = ((x === 9 || x === 54) && y >= 9 && y <= 54) || ((y === 9 || y === 54) && x >= 9 && x <= 54);
      if (inFrame && ((x + y) & 1) === 0) {
        col = isLight ? pal[3] : pal[2];
      }

      // Corner brass/arcane inset studs + mitered L-brackets
      const sx = x === 6 || x === 7 || x === 56 || x === 57;
      const sy = y === 6 || y === 7 || y === 56 || y === 57;
      if (sx && sy) {
        const tl = (x === 6 || x === 56) && (y === 6 || y === 56);
        col = tl ? goldHi : goldD;
      }

      ctx.fillStyle = col;
      ctx.fillRect(ox + x, oy + y, 1, 1);
    }
  }

  // Subtle Engraved Stone Rosette Center Inlay on Light Tiles (rich relief without competing with pieces!)
  if (isLight && (variant === 0 || variant === 2)) {
    for (let i = -7; i <= 7; i++) {
      const d = 7 - Math.abs(i);
      ctx.fillStyle = pal[3];
      ctx.fillRect(ox + 32 + i, oy + 32 - d, 1, 1);
      ctx.fillRect(ox + 32 + i, oy + 32 + d, 1, 1);
    }
    ctx.fillStyle = goldHi;
    ctx.fillRect(ox + 31, oy + 31, 2, 2);
  }

  // Tiny wildflower bloom pixel nestled in mossy corner on occasional light conquest tiles
  if (isLight && variant === 3 && realm.hasMoss) {
    ctx.fillStyle = '#ffe159';
    ctx.fillRect(ox + 8, oy + 54, 2, 2);
    ctx.fillStyle = '#ffffff';
    ctx.fillRect(ox + 8, oy + 54, 1, 1);
    ctx.fillStyle = '#5c9446';
    ctx.fillRect(ox + 7, oy + 56, 3, 2);
  }

  // Carved glowing arcane diamond / rune sigil on dark tiles
  if (!isLight) {
    const rOuter = variant % 2 === 0 ? 10 : 8;
    for (let i = -rOuter; i <= rOuter; i++) {
      const d = rOuter - Math.abs(i);
      ctx.fillStyle = realm.rune;
      ctx.fillRect(ox + 32 + i, oy + 32 - d, 1, 1);
      ctx.fillRect(ox + 32 + i, oy + 32 + d, 1, 1);
    }
    if (variant === 0 || variant === 2) {
      for (let i = -5; i <= 5; i++) {
        const d = 5 - Math.abs(i);
        ctx.fillStyle = realm.runeHi;
        ctx.fillRect(ox + 32 + i, oy + 32 - d, 1, 1);
        ctx.fillRect(ox + 32 + i, oy + 32 + d, 1, 1);
      }
    }
  }
}

// Full 640x640 Hand-Crafted 2D Pixel-Art Chessboard + Carved Stone Fortress Frame & Inlaid Coordinates!
// Adapts seamlessly to ALL 5 Realms! Mapped to 10.0 x 10.0 world units (exact 64px per square!).
export function createPixel2DBoardTexture(themeId = 'conquest') {
  const realm = REALM_2D_PALETTES[themeId] || REALM_2D_PALETTES.conquest;
  const key = `px2d_board_${themeId}`;
  if (cache.has(key)) return cache.get(key);

  const S = 640;
  const B = 64; // 64px carved medieval parapet rim on all 4 sides
  const { c, ctx } = makeCanvas(S, S);
  const rand = seededRand(80801);

  // 1. Paint Carved Ashlar Stone / Frame Border Rim (64px wide around entire 8x8 grid!)
  for (let y = 0; y < S; y++) {
    for (let x = 0; x < S; x++) {
      const inBoard = x >= B && x < S - B && y >= B && y < S - B;
      if (inBoard) continue;

      const outerEdge = x <= 2 || y <= 2 || x >= S - 3 || y >= S - 3;
      const outerBevel = x <= 6 || y <= 6 || x >= S - 7 || y >= S - 7;
      const innerRim = x >= B - 5 && x < S - B + 5 && y >= B - 5 && y < S - B + 5;
      const dither = ((x + y) & 1) === 0;
      const rv = rand();

      let col = dither ? realm.rimA : realm.rimB;
      if (rv < 0.08) col = '#141214';
      else if (rv > 0.92) col = realm.rimHi;

      // Carved stone block seams around the perimeter
      if (x % 32 === 0 || y % 32 === 0) col = '#110f10';
      else if (x % 32 === 1 || y % 32 === 1) col = realm.rimHi;

      // Outer dark iron shadow & lit bevel edge
      if (outerEdge) col = '#0a090a';
      else if (outerBevel) {
        const lit = x <= 6 || y <= 6;
        col = lit ? realm.rimHi : '#151214';
      }

      // Ornate gilded / neon inner trim frame cradling the 64 flagstones!
      if (innerRim) {
        const goldLine = x === B - 3 || x === B - 2 || x === S - B + 1 || x === S - B + 2 ||
                         y === B - 3 || y === B - 2 || y === S - B + 1 || y === S - B + 2;
        col = goldLine ? (dither ? realm.trimA : realm.trimB) : '#121010';
      }

      // Moss tufts creeping onto stone fortress border in Conquest realm
      if (realm.hasMoss && !outerEdge && !innerRim && (x < 18 || x > S - 19 || y < 18 || y > S - 19) && rv < 0.14) {
        col = rv < 0.05 ? '#7cb856' : rv < 0.10 ? '#4a7d3c' : '#2e542c';
      }

      ctx.fillStyle = col;
      ctx.fillRect(x, y, 1, 1);
    }
  }

  // 2. Sculpted Corner Bastion Iron-and-Gold Clasps (4 corners of the stone rim!)
  const cornerPts = [[6, 6], [S - 58, 6], [6, S - 58], [S - 58, S - 58]];
  for (const [cx, cy] of cornerPts) {
    ctx.fillStyle = '#141114';
    ctx.fillRect(cx, cy, 52, 52);
    ctx.fillStyle = realm.rimA;
    ctx.fillRect(cx + 3, cy + 3, 46, 46);
    ctx.fillStyle = realm.trimB;
    ctx.fillRect(cx + 3, cy + 3, 46, 3);
    ctx.fillRect(cx + 3, cy + 46, 46, 3);
    ctx.fillRect(cx + 3, cy + 3, 3, 46);
    ctx.fillRect(cx + 46, cy + 3, 3, 46);
    ctx.fillStyle = realm.trimA;
    ctx.fillRect(cx + 3, cy + 3, 46, 1);
    ctx.fillRect(cx + 3, cy + 3, 1, 46);
    for (const [rx, ry] of [[8, 8], [40, 8], [8, 40], [40, 40]]) {
      ctx.fillStyle = realm.trimA;
      ctx.fillRect(cx + rx, cy + ry, 4, 4);
      ctx.fillStyle = realm.rimB;
      ctx.fillRect(cx + rx + 2, cy + ry + 2, 2, 2);
    }
  }

  // 3. Pre-bake the 8 rich tile variants (4 Light + 4 Dark) once and stamp across all 64 squares (8x faster on Android!)
  const tileVariants = { L: [], D: [] };
  for (let v = 0; v < 4; v++) {
    const lc = makeCanvas(64, 64);
    paintBoardTile(lc.ctx, 0, 0, true, v, 1100 + v * 313, realm);
    tileVariants.L.push(lc.c);

    const dc = makeCanvas(64, 64);
    paintBoardTile(dc.ctx, 0, 0, false, v, 2200 + v * 419, realm);
    tileVariants.D.push(dc.c);
  }
  for (let rankIdx = 0; rankIdx < 8; rankIdx++) {
    for (let fileIdx = 0; fileIdx < 8; fileIdx++) {
      const chessRank = 7 - rankIdx;
      const isLight = (fileIdx + chessRank) % 2 === 1;
      const variant = (fileIdx * 3 + chessRank * 5 + (isLight ? 1 : 2)) % 4;
      const stamp = isLight ? tileVariants.L[variant] : tileVariants.D[variant];
      ctx.drawImage(stamp, B + fileIdx * 64, B + rankIdx * 64);
    }
  }

  // 4. Crisp Engraved Pixel Coordinate Plaques inlaid straight into the Rim (A-H & 1-8!)
  const files = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'];
  const ranks = ['8', '7', '6', '5', '4', '3', '2', '1'];
  ctx.font = 'bold 20px monospace';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';

  const drawPlaque = (px, py, label) => {
    ctx.fillStyle = '#141214';
    ctx.fillRect(px - 14, py - 13, 28, 26);
    ctx.fillStyle = realm.trimB;
    ctx.fillRect(px - 13, py - 12, 26, 1);
    ctx.fillRect(px - 13, py + 11, 26, 1);
    ctx.fillStyle = realm.trimA;
    ctx.fillText(label, px, py + 1);
  };

  for (let i = 0; i < 8; i++) {
    const pos = B + i * 64 + 32;
    drawPlaque(pos, S - 32, files[i]);
    drawPlaque(pos, 32,     files[i]);
    drawPlaque(32,     pos, ranks[i]);
    drawPlaque(S - 32, pos, ranks[i]);
  }

  const tex = toNearestTex(c, true);
  cache.set(key, tex);
  return tex;
}

// Lush Hand-Painted 768x768 Theme-Reactive 2D Courtyard Clearing, Moat Stream, Stone Plaza & Battlefield Surround!
export function createPixelCourtyardTexture(themeId = 'conquest') {
  const realm = REALM_2D_PALETTES[themeId] || REALM_2D_PALETTES.conquest;
  const key = `px2d_courtyard_v2_${themeId}`;
  if (cache.has(key)) return cache.get(key);

  const S = 768;
  const { c, ctx } = makeCanvas(S, S);
  const rand = seededRand(44119);
  const half = S * 0.5;
  const waterPal = themeId === 'cyber'
    ? ['#091e3a', '#0f365e', '#1a5c8a', '#00e5ff']
    : themeId === 'arcane'
      ? ['#2a141c', '#451d24', '#7a2c24', '#ff7b3b']
      : themeId === 'walnut'
        ? ['#132428', '#1b353b', '#264a52', '#7cb3bd']
        : ['#102930', '#183f47', '#235963', '#66d4cf'];

  // 1. Realm Courtyard Turf, Outer Winding Moat Stream & Radial Horizon Vignette
  const grassPal = realm.turf;
  for (let y = 0; y < S; y += 2) {
    for (let x = 0; x < S; x += 2) {
      const dx = (x - half) / half;
      const dy = (y - half) / half;
      const dist = Math.hypot(dx, dy);
      const ang = Math.atan2(dy, dx);
      const rv = rand();
      const dither = (((x >> 1) + (y >> 1)) & 1) === 0;

      // Winding outer castle moat ring at dist ~0.62..0.72 (bridged on North & South approaches!)
      const moatWave = Math.sin(ang * 4 + 0.6) * 0.025;
      const moatDist = Math.abs(dist - (0.67 + moatWave));
      const onCauseway = Math.abs(dx) < 0.14;

      let col;
      if (dist > 0.94) {
        col = realm.voidBg;
      } else if (dist > 0.82) {
        col = dither ? grassPal[3] : realm.voidBg;
      } else if (!onCauseway && moatDist < 0.052) {
        // Shimmering pixelated castle moat stream + sandy/stone bank lip!
        if (moatDist > 0.042) col = realm.rimHi;
        else if (rv > 0.92 && ((x + y) % 6 === 0)) col = waterPal[3];
        else col = moatDist < 0.022 ? waterPal[0] : (dither ? waterPal[1] : waterPal[2]);
      } else if (dist > 0.56) {
        col = rv > 0.45 ? grassPal[1] : grassPal[3];
      } else {
        col = grassPal[Math.floor(rv * grassPal.length)];
      }

      ctx.fillStyle = col;
      ctx.fillRect(x, y, 2, 2);
    }
  }

  // 2. Carved Flagstone Courtyard Plaza Apron framing the 10x10 War-Table!
  const apronMin = 176;
  const apronMax = S - 176;
  for (let y = apronMin; y < apronMax; y += 16) {
    for (let x = apronMin; x < apronMax; x += 16) {
      if (x > 214 && x < S - 230 && y > 214 && y < S - 230) continue;
      const checker = (((x + y) >> 4) & 1) === 0;
      ctx.fillStyle = '#0d0d10';
      ctx.fillRect(x, y, 16, 16);
      ctx.fillStyle = checker ? realm.rimA : realm.rimB;
      ctx.fillRect(x + 1, y + 1, 14, 14);
      ctx.fillStyle = realm.rimHi;
      ctx.fillRect(x + 1, y + 1, 14, 1);
      ctx.fillRect(x + 1, y + 1, 1, 14);
    }
  }
  // Ornate gilded courtyard outer molding + 4 corner compass-rose stone medallions!
  ctx.strokeStyle = realm.trimB;
  ctx.lineWidth = 3;
  ctx.strokeRect(apronMin - 2, apronMin - 2, apronMax - apronMin + 4, apronMax - apronMin + 4);
  for (const [mx, my] of [[156, 156], [S - 156, 156], [156, S - 156], [S - 156, S - 156]]) {
    ctx.fillStyle = '#111014';
    ctx.fillRect(mx - 18, my - 18, 36, 36);
    ctx.fillStyle = realm.rimA;
    ctx.fillRect(mx - 15, my - 15, 30, 30);
    ctx.fillStyle = realm.trimA;
    ctx.fillRect(mx - 14, my - 1, 28, 2);
    ctx.fillRect(mx - 1, my - 14, 2, 28);
    ctx.fillStyle = realm.goldD;
    ctx.fillRect(mx - 5, my - 5, 10, 10);
  }

  // Deep pixel drop-shadow right beneath the 10x10 stone board platform
  ctx.fillStyle = 'rgba(0, 0, 0, 0.62)';
  ctx.fillRect(216, 216, 340, 340);

  // 3. Monumental Cobblestone Causeway Bridges & Battlement Parapets (North & South Approaches!)
  for (let y = 32; y < S - 32; y += 8) {
    if (y > 206 && y < S - 206) continue;
    // Battlement stone bridge walls flanking the causeway
    ctx.fillStyle = '#100f12';
    ctx.fillRect(326, y, 14, 8);
    ctx.fillRect(428, y, 14, 8);
    ctx.fillStyle = (y % 16 === 0) ? realm.rimHi : realm.rimA;
    ctx.fillRect(328, y + 1, 10, 6);
    ctx.fillRect(430, y + 1, 10, 6);
    if (y % 32 === 0) {
      ctx.fillStyle = realm.trimA;
      ctx.fillRect(330, y + 2, 6, 4);
      ctx.fillRect(432, y + 2, 6, 4);
    }
    // Cobblestone bridge road paving
    for (let x = 344; x < 424; x += 12) {
      const jitterX = Math.floor((rand() - 0.5) * 4);
      const stoneW = 9 + Math.floor(rand() * 3);
      const stoneH = 5 + Math.floor(rand() * 2);
      ctx.fillStyle = realm.rimB;
      ctx.fillRect(x + jitterX, y, stoneW + 1, stoneH + 1);
      ctx.fillStyle = rand() > 0.5 ? realm.rimHi : realm.rimA;
      ctx.fillRect(x + jitterX, y, stoneW, stoneH);
      ctx.fillStyle = realm.trimB;
      ctx.fillRect(x + jitterX, y, stoneW, 1);
    }
  }

  // 4. Carved West & East Stone Fallen-Spoils Trays flanking the board (exact world x = ±5.18!)
  for (const tx of [188, 540]) {
    ctx.fillStyle = '#0d0c0e';
    ctx.fillRect(tx, 258, 40, 252);
    ctx.fillStyle = realm.rimA;
    ctx.fillRect(tx + 3, 261, 34, 246);
    ctx.fillStyle = realm.trimA;
    ctx.fillRect(tx + 3, 261, 34, 3);
    ctx.fillRect(tx + 3, 504, 34, 3);
    ctx.fillRect(tx === 188 ? tx + 3 : tx + 34, 261, 3, 246);
    for (let sy = 285; sy < 498; sy += 30) {
      ctx.fillStyle = realm.rimB;
      ctx.fillRect(tx + 6, sy, 28, 2);
    }
  }

  // 5. Lush Grass Tufts, Wildflowers, Stepping Stones & Scattered Embers across the Clearing!
  const flowers = realm.flower;
  for (let i = 0; i < 360; i++) {
    const fx = 64 + Math.floor(rand() * (S - 128));
    const fy = 64 + Math.floor(rand() * (S - 128));
    if (fx > 168 && fx < S - 168 && fy > 168 && fy < S - 168) continue;
    if (fx > 322 && fx < 446) continue;
    const dist = Math.hypot((fx - half) / half, (fy - half) / half);
    if (dist > 0.80 || Math.abs(dist - 0.67) < 0.075) continue;

    if (realm.hasMoss) {
      ctx.fillStyle = '#3f7344';
      ctx.fillRect(fx, fy, 2, 5);
      ctx.fillStyle = '#6eb558';
      ctx.fillRect(fx - 2, fy + 1, 2, 4);
      ctx.fillRect(fx + 2, fy + 1, 2, 3);
    } else {
      ctx.fillStyle = realm.rimHi;
      ctx.fillRect(fx, fy, 3, 3);
    }

    if (rand() < 0.34) {
      ctx.fillStyle = flowers[Math.floor(rand() * flowers.length)];
      ctx.fillRect(fx, fy - 1, 3, 3);
    }
  }

  const tex = toNearestTex(c, true);
  cache.set(key, tex);
  return tex;
}

// Flickering Pixel-Dithered Warm Torchlight Glow Pool cast beneath the 4 Corner Braziers!
export function getPixelTorchGlowTexture() {
  if (cache.has('px_torch_glow')) return cache.get('px_torch_glow');
  const S = 32;
  const { c, ctx } = makeCanvas(S, S);
  for (let y = 0; y < S; y++) {
    for (let x = 0; x < S; x++) {
      const d = Math.hypot((x - 15.5) / 15.5, (y - 15.5) / 15.5);
      const dither = ((x + y) & 1) === 0;
      if (d < 0.35) {
        ctx.fillStyle = 'rgba(255, 200, 95, 0.45)';
        ctx.fillRect(x, y, 1, 1);
      } else if (d < 0.65 && (d < 0.5 || dither)) {
        ctx.fillStyle = 'rgba(255, 145, 50, 0.28)';
        ctx.fillRect(x, y, 1, 1);
      } else if (d < 0.92 && dither) {
        ctx.fillStyle = 'rgba(220, 95, 30, 0.14)';
        ctx.fillRect(x, y, 1, 1);
      }
    }
  }
  const tex = toNearestTex(c, true);
  cache.set('px_torch_glow', tex);
  return tex;
}

// ==================== HAND-CRAFTED PIXEL-ART TACTICAL OVERLAY SPRITES ====================

// 1. Rotating Golden Pixel Magic Selection Rune Circle (32x32)
export function getPixelSelectionRuneTexture() {
  if (cache.has('px_ov_sel')) return cache.get('px_ov_sel');
  const S = 32;
  const { c, ctx } = makeCanvas(S, S);
  for (let y = 0; y < S; y++) {
    for (let x = 0; x < S; x++) {
      const d = Math.hypot(x - 15.5, y - 15.5);
      if (d >= 12.2 && d <= 14.5) {
        ctx.fillStyle = d > 13.6 ? '#fff2a6' : '#f2b83d';
        ctx.fillRect(x, y, 1, 1);
      } else if (d >= 8.2 && d <= 9.6 && ((x + y) & 1) === 0) {
        ctx.fillStyle = '#ffe37d';
        ctx.fillRect(x, y, 1, 1);
      }
    }
  }
  // 4 cardinal compass rune ticks
  ctx.fillStyle = '#ffffff';
  ctx.fillRect(15, 0, 2, 4);
  ctx.fillRect(15, 28, 2, 4);
  ctx.fillRect(0, 15, 4, 2);
  ctx.fillRect(28, 15, 4, 2);
  const tex = toNearestTex(c, true);
  cache.set('px_ov_sel', tex);
  return tex;
}

// 2. Crisp Pixel-Art Emerald Diamond Gem for Legal Quiet Moves (24x24)
export function getPixelLegalGemTexture() {
  if (cache.has('px_ov_legal')) return cache.get('px_ov_legal');
  const S = 24;
  const { c, ctx } = makeCanvas(S, S);
  for (let y = 0; y < S; y++) {
    for (let x = 0; x < S; x++) {
      const m = Math.abs(x - 11.5) + Math.abs(y - 11.5);
      if (m <= 7.5) {
        ctx.fillStyle = m > 6.0 ? '#0d2624' : m > 4.2 ? '#23bfa3' : m > 2.2 ? '#5cf7dc' : '#ffffff';
        ctx.fillRect(x, y, 1, 1);
      }
    }
  }
  const tex = toNearestTex(c, true);
  cache.set('px_ov_legal', tex);
  return tex;
}

// 3. Iconic Pixel-Art Crimson Crossed-Swords Target Marker for Capturable Enemies (32x32)!
export function getPixelCaptureSwordsTexture() {
  if (cache.has('px_ov_cap')) return cache.get('px_ov_cap');
  const S = 32;
  const { c, ctx } = makeCanvas(S, S);

  // Pulsing crimson outer corner brackets
  ctx.fillStyle = '#ff3858';
  const brackets = [
    [1, 1, 8, 2], [1, 1, 2, 8],
    [23, 1, 8, 2], [29, 1, 2, 8],
    [1, 29, 8, 2], [1, 23, 2, 8],
    [23, 29, 8, 2], [29, 23, 2, 8],
  ];
  for (const [bx, by, bw, bh] of brackets) ctx.fillRect(bx, by, bw, bh);

  // Two crisp pixel-art crossed steel swords in center!
  for (let i = 6; i <= 25; i++) {
    // Sword 1 (\)
    ctx.fillStyle = '#140c10';
    ctx.fillRect(i - 1, i - 1, 3, 3);
    ctx.fillStyle = i < 12 ? '#ffffff' : i < 21 ? '#ffd8dc' : '#f2b83d';
    ctx.fillRect(i, i, 2, 2);
    // Sword 2 (/)
    const rx = 31 - i;
    ctx.fillStyle = '#140c10';
    ctx.fillRect(rx - 1, i - 1, 3, 3);
    ctx.fillStyle = i < 12 ? '#ffffff' : i < 21 ? '#ffd8dc' : '#f2b83d';
    ctx.fillRect(rx, i, 2, 2);
  }
  // Golden crossguards near lower handles
  ctx.fillStyle = '#ffd159';
  ctx.fillRect(19, 23, 5, 2);
  ctx.fillRect(8,  23, 5, 2);

  const tex = toNearestTex(c, true);
  cache.set('px_ov_cap', tex);
  return tex;
}

// 4. Crisp Golden 4-Corner Pixel Brackets for Last Move Highlight (32x32)
export function getPixelLastMoveTexture() {
  if (cache.has('px_ov_last')) return cache.get('px_ov_last');
  const S = 32;
  const { c, ctx } = makeCanvas(S, S);
  ctx.fillStyle = 'rgba(245, 198, 76, 0.22)';
  ctx.fillRect(2, 2, 28, 28);
  ctx.fillStyle = '#ffd86b';
  const corners = [
    [1, 1, 7, 2], [1, 1, 2, 7],
    [24, 1, 7, 2], [29, 1, 2, 7],
    [1, 29, 7, 2], [1, 24, 2, 7],
    [24, 29, 7, 2], [29, 24, 2, 7],
  ];
  for (const [bx, by, bw, bh] of corners) ctx.fillRect(bx, by, bw, bh);
  const tex = toNearestTex(c, true);
  cache.set('px_ov_last', tex);
  return tex;
}

// 5. Fierce Pulsing Crimson Pixel Danger Sigil for Check (32x32)
export function getPixelCheckSigilTexture() {
  if (cache.has('px_ov_check')) return cache.get('px_ov_check');
  const S = 32;
  const { c, ctx } = makeCanvas(S, S);
  for (let y = 0; y < S; y++) {
    for (let x = 0; x < S; x++) {
      const d = Math.hypot(x - 15.5, y - 15.5);
      if (d >= 11.5 && d <= 15.0) {
        ctx.fillStyle = d > 13.8 ? '#ff99a8' : '#ff2244';
        ctx.fillRect(x, y, 1, 1);
      } else if (d < 11.5 && ((x + y) & 3) === 0) {
        ctx.fillStyle = 'rgba(255, 34, 68, 0.32)';
        ctx.fillRect(x, y, 1, 1);
      }
    }
  }
  const tex = toNearestTex(c, true);
  cache.set('px_ov_check', tex);
  return tex;
}

// ==================== ULTRA-CRISP TOURNAMENT LICHESS BOARD & OVERLAYS ====================
// Native 1024x1024 clean Lichess-style squares (exact 8.0 x 8.0 world mapping, ZERO rim waste!)
// with razor-sharp in-square corner coordinates (1-8 / a-h) adapting to board orientation & realm!
const LICHESS_PALETTES = {
  celestial: { light: '#e8e0cf', dark: '#5e7391', border: '#262d3d' },
  conquest:  { light: '#f0d9b5', dark: '#b58863', border: '#4a3828' }, // iconic classic Lichess Brown!
  walnut:    { light: '#f0d9b5', dark: '#b58863', border: '#4a3828' },
  arcane:    { light: '#dee3e6', dark: '#7b8a99', border: '#2c333b' }, // crisp Lichess Slate/Blue!
  cyber:     { light: '#d8e3dc', dark: '#5f8769', border: '#25382a' }, // tournament Lichess Green!
};

export function createLichessBoardTexture(themeId = 'conquest', orientation = 'w', showCoords = true) {
  const pal = LICHESS_PALETTES[themeId] || LICHESS_PALETTES.conquest;
  const orient = orientation === 'b' ? 'b' : 'w';
  const key = `lichess_board_${themeId}_${orient}_${showCoords ? 1 : 0}`;
  if (cache.has(key)) return cache.get(key);

  const S = 1024;
  const sq = S / 8; // exact 128px per square!
  const c = document.createElement('canvas');
  c.width = S;
  c.height = S;
  const ctx = c.getContext('2d');
  ctx.imageSmoothingEnabled = true;

  for (let r = 0; r < 8; r++) {
    for (let f = 0; f < 8; f++) {
      // r=0 is world z=-3.5 (rank 8), f=0 is world x=-3.5 (file a)
      const chessRank = 7 - r;
      const isLight = (f + chessRank) % 2 === 1;
      const x = f * sq;
      const y = r * sq;
      ctx.fillStyle = isLight ? pal.light : pal.dark;
      ctx.fillRect(x, y, sq, sq);

      // Subtle paper/matte micro-gradient for luxury tournament clarity (zero distracting grain!)
      ctx.fillStyle = isLight ? 'rgba(255,255,255,0.06)' : 'rgba(0,0,0,0.05)';
      ctx.fillRect(x, y, sq, 2);
      ctx.fillRect(x, y, 2, sq);
    }
  }

  // Crisp in-square Lichess corner coordinates (adapt cleanly to White or Black orientation!)
  if (showCoords) {
    const files = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'];
    const ranks = ['8', '7', '6', '5', '4', '3', '2', '1'];
    ctx.font = '700 22px system-ui, -apple-system, sans-serif';
    const isFlipped = orient === 'b';

    for (let i = 0; i < 8; i++) {
      // Rank numbers along viewer's left edge
      const rankFile = isFlipped ? 7 : 0;
      const rankRow = i;
      const isLightRankSq = (rankFile + (7 - rankRow)) % 2 === 1;
      ctx.save();
      const rx = rankFile * sq + (isFlipped ? sq - 14 : 14);
      const ry = rankRow * sq + (isFlipped ? sq - 20 : 22);
      ctx.translate(rx, ry);
      if (isFlipped) ctx.rotate(Math.PI);
      ctx.fillStyle = isLightRankSq ? pal.dark : pal.light;
      ctx.textAlign = 'left';
      ctx.textBaseline = 'middle';
      ctx.fillText(ranks[rankRow], -6, 0);
      ctx.restore();

      // File letters along viewer's bottom edge
      const fileRow = isFlipped ? 0 : 7;
      const fileCol = i;
      const isLightFileSq = (fileCol + (7 - fileRow)) % 2 === 1;
      ctx.save();
      const fx = fileCol * sq + (isFlipped ? 16 : sq - 16);
      const fy = fileRow * sq + (isFlipped ? 20 : sq - 18);
      ctx.translate(fx, fy);
      if (isFlipped) ctx.rotate(Math.PI);
      ctx.fillStyle = isLightFileSq ? pal.dark : pal.light;
      ctx.textAlign = 'right';
      ctx.textBaseline = 'middle';
      ctx.fillText(files[fileCol], 6, 0);
      ctx.restore();
    }
  }

  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.anisotropy = 8;
  tex.needsUpdate = true;
  cache.set(key, tex);
  return tex;
}

// Crisp Lichess-style Legal Move Dot (translucent centered circle)
export function getLichessLegalDotTexture() {
  if (cache.has('li_ov_dot')) return cache.get('li_ov_dot');
  const S = 128;
  const c = document.createElement('canvas');
  c.width = S;
  c.height = S;
  const ctx = c.getContext('2d');
  ctx.fillStyle = 'rgba(20, 85, 30, 0.48)';
  ctx.beginPath();
  ctx.arc(64, 64, 18, 0, Math.PI * 2);
  ctx.fill();
  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  cache.set('li_ov_dot', tex);
  return tex;
}

// Crisp Lichess-style Capture Corner Triangles (4 clean corner wedges framing a capturable enemy!)
export function getLichessCaptureCornersTexture() {
  if (cache.has('li_ov_cap')) return cache.get('li_ov_cap');
  const S = 128;
  const c = document.createElement('canvas');
  c.width = S;
  c.height = S;
  const ctx = c.getContext('2d');
  ctx.fillStyle = 'rgba(20, 85, 30, 0.56)';
  const d = 26;
  const corners = [
    [[0, 0], [d, 0], [0, d]],
    [[S, 0], [S - d, 0], [S, d]],
    [[0, S], [d, S], [0, S - d]],
    [[S, S], [S - d, S], [S, S - d]],
  ];
  for (const [[x1, y1], [x2, y2], [x3, y3]] of corners) {
    ctx.beginPath();
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
    ctx.lineTo(x3, y3);
    ctx.closePath();
    ctx.fill();
  }
  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  cache.set('li_ov_cap', tex);
  return tex;
}

// Crisp Lichess-style Soft Radial Red King-in-Check Glow!
export function getLichessCheckGlowTexture() {
  if (cache.has('li_ov_check')) return cache.get('li_ov_check');
  const S = 128;
  const c = document.createElement('canvas');
  c.width = S;
  c.height = S;
  const ctx = c.getContext('2d');
  const grad = ctx.createRadialGradient(64, 64, 6, 64, 64, 62);
  grad.addColorStop(0.0, 'rgba(255, 0, 0, 0.92)');
  grad.addColorStop(0.45, 'rgba(235, 0, 0, 0.72)');
  grad.addColorStop(0.82, 'rgba(170, 0, 0, 0.25)');
  grad.addColorStop(1.0, 'rgba(150, 0, 0, 0.0)');
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, S, S);
  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  cache.set('li_ov_check', tex);
  return tex;
}

export function preloadAllPixelBoardAssets() {
  createPixel2DBoardTexture('conquest');
  createPixelCourtyardTexture();
  getPixelTorchGlowTexture();
  getPixelSelectionRuneTexture();
  getPixelLegalGemTexture();
  getPixelCaptureSwordsTexture();
  getPixelLastMoveTexture();
  getPixelCheckSigilTexture();
}
