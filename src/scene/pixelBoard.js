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

// Paint ONE individual 64x64 stone flagstone with 4 distinct artist variants per color!
function paintBoardTile(ctx, ox, oy, isLight, variant, seed) {
  const rand = seededRand(seed);
  const pal = isLight
    ? ['#e7d9b8', '#d7c39b', '#f2e6cb', '#bfa67a', '#8c7654', '#69553b']
    : ['#315148', '#253f38', '#41685c', '#1b2f2a', '#13221f', '#0c1614'];
  const mossPal = isLight
    ? ['#5c9446', '#427034', '#85c25e', '#2d5026']
    : ['#3c8a64', '#265c44', '#5ec48c', '#1a3f30'];
  const goldHi = isLight ? '#f4c553' : '#4df5d8';
  const goldD  = isLight ? '#9c6e26' : '#1b8a78';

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

      // Lush creeping corner moss tufts (stronger on variants 1 & 3)
      const cDist = Math.min(x + y, (63 - x) + y, x + (63 - y), (63 - x) + (63 - y));
      const mossReach = variant === 1 || variant === 3 ? 15 : 11;
      if (!edge && cDist < mossReach && rv < (0.64 - cDist * 0.036)) {
        col = mossPal[Math.floor(rand() * mossPal.length)];
      }

      // Corner brass/arcane inset studs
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

  // Tiny wildflower bloom pixel nestled in mossy corner on occasional light tiles
  if (isLight && variant === 3) {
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
      ctx.fillStyle = 'rgba(66, 245, 212, 0.32)';
      ctx.fillRect(ox + 32 + i, oy + 32 - d, 1, 1);
      ctx.fillRect(ox + 32 + i, oy + 32 + d, 1, 1);
    }
    if (variant === 0 || variant === 2) {
      for (let i = -5; i <= 5; i++) {
        const d = 5 - Math.abs(i);
        ctx.fillStyle = 'rgba(204, 255, 245, 0.26)';
        ctx.fillRect(ox + 32 + i, oy + 32 - d, 1, 1);
        ctx.fillRect(ox + 32 + i, oy + 32 + d, 1, 1);
      }
    }
  }
}

// Full 640x640 Hand-Crafted 2D Pixel-Art Chessboard + Carved Stone Fortress Frame & Inlaid Coordinates!
// Mapped to 10.0 x 10.0 world units: interior 8x8 playing grid = exact [-4..+4] (64px per square!).
export function createPixel2DBoardTexture(themeId = 'conquest') {
  const key = `px2d_board_${themeId}`;
  if (cache.has(key)) return cache.get(key);

  const S = 640;
  const B = 64; // 64px carved medieval parapet rim on all 4 sides
  const { c, ctx } = makeCanvas(S, S);
  const rand = seededRand(80801);

  // 1. Paint Carved Medieval Ashlar Stone Border Rim (64px wide around entire 8x8 grid!)
  for (let y = 0; y < S; y++) {
    for (let x = 0; x < S; x++) {
      const inBoard = x >= B && x < S - B && y >= B && y < S - B;
      if (inBoard) continue;

      const outerEdge = x <= 2 || y <= 2 || x >= S - 3 || y >= S - 3;
      const outerBevel = x <= 6 || y <= 6 || x >= S - 7 || y >= S - 7;
      const innerRim = x >= B - 5 && x < S - B + 5 && y >= B - 5 && y < S - B + 5;
      const dither = ((x + y) & 1) === 0;
      const rv = rand();

      let col = dither ? '#2f2925' : '#26211e';
      if (rv < 0.08) col = '#1d1917';
      else if (rv > 0.92) col = '#3f3731';

      // Carved stone block seams around the perimeter
      if (x % 32 === 0 || y % 32 === 0) col = '#171412';
      else if (x % 32 === 1 || y % 32 === 1) col = '#4a4038';

      // Outer dark iron shadow & lit bevel edge
      if (outerEdge) col = '#0d0b0a';
      else if (outerBevel) {
        const lit = x <= 6 || y <= 6;
        col = lit ? '#594c3f' : '#1b1714';
      }

      // Ornate gilded inner trim frame cradling the 64 flagstones!
      if (innerRim) {
        const goldLine = x === B - 3 || x === B - 2 || x === S - B + 1 || x === S - B + 2 ||
                         y === B - 3 || y === B - 2 || y === S - B + 1 || y === S - B + 2;
        col = goldLine ? (dither ? '#f2c152' : '#c98e2c') : '#14110f';
      }

      // Moss tufts creeping onto the stone fortress border
      if (!outerEdge && !innerRim && (x < 18 || x > S - 19 || y < 18 || y > S - 19) && rv < 0.14) {
        col = rv < 0.05 ? '#7cb856' : rv < 0.10 ? '#4a7d3c' : '#2e542c';
      }

      ctx.fillStyle = col;
      ctx.fillRect(x, y, 1, 1);
    }
  }

  // 2. Sculpted Corner Bastion Iron-and-Gold Clasps (4 corners of the stone rim!)
  const cornerPts = [[6, 6], [S - 58, 6], [6, S - 58], [S - 58, S - 58]];
  for (const [cx, cy] of cornerPts) {
    ctx.fillStyle = '#181412';
    ctx.fillRect(cx, cy, 52, 52);
    ctx.fillStyle = '#3b332c';
    ctx.fillRect(cx + 3, cy + 3, 46, 46);
    // Gold bastion trim frame & embossed iron rivets
    ctx.fillStyle = '#d99e36';
    ctx.fillRect(cx + 3, cy + 3, 46, 3);
    ctx.fillRect(cx + 3, cy + 46, 46, 3);
    ctx.fillRect(cx + 3, cy + 3, 3, 46);
    ctx.fillRect(cx + 46, cy + 3, 3, 46);
    ctx.fillStyle = '#ffe285';
    ctx.fillRect(cx + 3, cy + 3, 46, 1);
    ctx.fillRect(cx + 3, cy + 3, 1, 46);
    // Corner rivets
    for (const [rx, ry] of [[8, 8], [40, 8], [8, 40], [40, 40]]) {
      ctx.fillStyle = '#ffe285';
      ctx.fillRect(cx + rx, cy + ry, 4, 4);
      ctx.fillStyle = '#754815';
      ctx.fillRect(cx + rx + 2, cy + ry + 2, 2, 2);
    }
  }

  // 3. Paint all 64 Individually Varied Hand-Crafted 64x64 Flagstones!
  for (let rankIdx = 0; rankIdx < 8; rankIdx++) {
    for (let fileIdx = 0; fileIdx < 8; fileIdx++) {
      // Top row of canvas = rank 8 (chess rank 7), bottom row = rank 1 (chess rank 0)
      const chessRank = 7 - rankIdx;
      const isLight = (fileIdx + chessRank) % 2 === 1;
      const variant = (fileIdx * 3 + chessRank * 5 + (isLight ? 1 : 2)) % 4;
      const tileSeed = 1000 + fileIdx * 97 + chessRank * 313;
      paintBoardTile(ctx, B + fileIdx * 64, B + rankIdx * 64, isLight, variant, tileSeed);
    }
  }

  // 4. Crisp Engraved Pixel Coordinate Plaques inlaid straight into the Stone Rim (A-H & 1-8!)
  const files = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'];
  const ranks = ['8', '7', '6', '5', '4', '3', '2', '1'];
  ctx.font = 'bold 20px monospace';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';

  const drawPlaque = (px, py, label) => {
    ctx.fillStyle = '#181412';
    ctx.fillRect(px - 14, py - 13, 28, 26);
    ctx.fillStyle = '#c99030';
    ctx.fillRect(px - 13, py - 12, 26, 1);
    ctx.fillRect(px - 13, py + 11, 26, 1);
    ctx.fillStyle = '#f5d076';
    ctx.fillText(label, px, py + 1);
  };

  for (let i = 0; i < 8; i++) {
    const pos = B + i * 64 + 32;
    drawPlaque(pos, S - 32, files[i]); // South files A-H
    drawPlaque(pos, 32,     files[i]); // North files A-H
    drawPlaque(32,     pos, ranks[i]); // West ranks 8-1
    drawPlaque(S - 32, pos, ranks[i]); // East ranks 8-1
  }

  const tex = toNearestTex(c, true);
  cache.set(key, tex);
  return tex;
}

// Lush Hand-Painted 512x512 Songs of Conquest Twilight Courtyard Clearing & Cobblestone Battlefield Surround!
// Mapped to 24.0 x 24.0 world units beneath the 10x10 stone board (replaces empty black void with living world!).
export function createPixelCourtyardTexture() {
  const key = 'px2d_courtyard';
  if (cache.has(key)) return cache.get(key);

  const S = 512;
  const { c, ctx } = makeCanvas(S, S);
  const rand = seededRand(44119);

  // 1. Lush Twilight Forest Meadow Turf with Radial Vignette & Pixel Grass Blades
  const grassPal = ['#1e382b', '#172d24', '#264533', '#11221c', '#2f543b'];
  for (let y = 0; y < S; y += 2) {
    for (let x = 0; x < S; x += 2) {
      const dx = (x - S * 0.5) / (S * 0.5);
      const dy = (y - S * 0.5) / (S * 0.5);
      const dist = Math.hypot(dx, dy);
      const rv = rand();
      const dither = (((x >> 1) + (y >> 1)) & 1) === 0;

      let col;
      if (dist > 0.92) col = '#091213';
      else if (dist > 0.78) col = dither ? '#0f1d1b' : '#091213';
      else if (dist > 0.60) col = rv > 0.45 ? '#152721' : '#101f1b';
      else col = grassPal[Math.floor(rv * grassPal.length)];

      ctx.fillStyle = col;
      ctx.fillRect(x, y, 2, 2);
    }
  }

  // 2. Cobblestone Battlefield Approaches leading into North & South Board Gates!
  for (let y = 24; y < S - 24; y += 6) {
    if (y > 140 && y < 372) continue; // covered by stone board center
    for (let x = 224; x < 288; x += 10) {
      const jitterX = Math.floor((rand() - 0.5) * 4);
      const stoneW = 7 + Math.floor(rand() * 3);
      const stoneH = 4 + Math.floor(rand() * 2);
      ctx.fillStyle = '#181e1c';
      ctx.fillRect(x + jitterX, y, stoneW + 1, stoneH + 1);
      ctx.fillStyle = rand() > 0.5 ? '#585c54' : '#434a45';
      ctx.fillRect(x + jitterX, y, stoneW, stoneH);
      ctx.fillStyle = '#7b8072';
      ctx.fillRect(x + jitterX, y, stoneW, 1);
    }
  }

  // 3. Carved West & East Stone Fallen-Spoils Trays flanking the board (exact world x = ±5.18!)
  // World 24.0 -> 512px => 21.33 px per unit. Board edge ±5.0 -> 256 ± 106.7 = [149, 363].
  // Spoils trays at x = ±5.22 -> center 256 ± 112 => [128..156] and [356..384], z ∈ [-3.8..+3.8] => [174..338]
  for (const tx of [126, 360]) {
    ctx.fillStyle = '#12100f';
    ctx.fillRect(tx, 172, 26, 168);
    ctx.fillStyle = '#2d2723';
    ctx.fillRect(tx + 2, 174, 22, 164);
    ctx.fillStyle = '#c28b30';
    ctx.fillRect(tx + 2, 174, 22, 2);
    ctx.fillRect(tx + 2, 336, 22, 2);
    ctx.fillRect(tx === 126 ? tx + 2 : tx + 22, 174, 2, 164);
    for (let sy = 190; sy < 332; sy += 20) {
      ctx.fillStyle = '#1c1816';
      ctx.fillRect(tx + 4, sy, 18, 1);
    }
  }

  // 4. Pixel Grass Tufts, Fallen Mossy Pebbles & Tiny Wildflower Clusters across the Clearing!
  const flowers = ['#ffd859', '#6ef5dc', '#ff7b89', '#fff4d4'];
  for (let i = 0; i < 240; i++) {
    const fx = 52 + Math.floor(rand() * (S - 104));
    const fy = 52 + Math.floor(rand() * (S - 104));
    if (fx > 120 && fx < 392 && fy > 136 && fy < 376) continue;
    const dist = Math.hypot((fx - 256) / 256, (fy - 256) / 256);
    if (dist > 0.78) continue;

    // Lush pixel grass blade tuft
    ctx.fillStyle = '#3f7344';
    ctx.fillRect(fx, fy, 2, 4);
    ctx.fillStyle = '#6eb558';
    ctx.fillRect(fx - 2, fy + 1, 2, 3);
    ctx.fillRect(fx + 2, fy + 1, 2, 2);

    // Occasional blooming golden/turquoise wildflower pixel!
    if (rand() < 0.28) {
      ctx.fillStyle = flowers[Math.floor(rand() * flowers.length)];
      ctx.fillRect(fx, fy - 1, 2, 2);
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
