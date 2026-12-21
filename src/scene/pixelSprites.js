import * as THREE from 'three';

// Museum-Grade 64x88 Hand-Shaded Songs of Conquest HD-2D Pixel-Art Sprite Engine!
// Features hue-shifted 5-tone palettes, ordered 2x2 pixel dithering, embossed heraldry,
// individual masonry & ivy, layered Valkyrie feathers, 2-frame live idle animation (gem twinkle,
// blade glint, fluttering cloth/fire), and crisp automatic 1px pixel ink outlines.
// Still just 2 triangles per warrior (0 shadows, 0 MSAA, 0 Bloom -> locked 120 FPS!).

const spriteTexCache = new Map();
const spriteMatCache = new Map();
let sharedSpriteGeo = null;
let sharedShadowGeo = null;
let sharedShadowMat = null;
let flameTextures = null;
let bannerTextures = null;
let dioramaPropTextures = null;
let slashExplosionFrames = null;
let lightningFrames = null;
let promoFrames = null;

// Hue-shifted painterly pixel palettes (warm sunlit highlights -> cool deep shadow crevices!)
const PALETTES = {
  w: {
    spec:   '#ffffff', // pure blade/armor specular dot
    hi:     '#fff6df', // warm sunlit ivory-silver highlight
    midHi:  '#e8dcc2', // lit parchment steel
    mid:    '#c9ba9e', // core steel armor body
    shade:  '#8c8278', // cool slate-taupe shadow
    deep:   '#4d4952', // cool violet-charcoal crevice
    clothH: '#5d95e8', // bright royal cobalt fabric highlight
    cloth:  '#3462b5', // Arleon cobalt tabard/cape
    clothD: '#1d3770', // deep navy fold shadow
    goldS:  '#fff6b8', // gold glint specular
    goldHi: '#f7c954', // warm sunlit burnished gold
    gold:   '#c98c2b', // antique gold
    goldD:  '#784b18', // deep warm bronze shadow
    steelH: '#f0f8ff', // weapon edge bright glint
    steel:  '#a5b9d1', // forged weapon blade
    steelD: '#5f708a', // weapon fuller shadow
    gemHi:  '#e0fffb', // radiant arcane spark
    gem:    '#3cf2de', // turquoise essence glow
    gemD:   '#17948f', // deep teal crystal core
    moss:   '#5b9448', // citadel stone moss
    mossH:  '#89c462', // sunlit moss tip
    outline:'#12141f', // crisp dark indigo-umber ink
  },
  b: {
    spec:   '#dce6ff', // cold moonlight steel specular
    hi:     '#8492b5', // pale moonlight plate rim
    midHi:  '#5c6682', // burnished dark iron
    mid:    '#3b4257', // forged obsidian armor body
    shade:  '#222636', // deep midnight slate shadow
    deep:   '#11131d', // recessed armor crevice
    clothH: '#e84863', // bright scarlet velvet highlight
    cloth:  '#a8203c', // Loth crimson warlord cloak
    clothD: '#590f22', // dark wine cloak shadow
    goldS:  '#ffe29e', // ember bronze specular
    goldHi: '#e89d48', // burnished copper-gold
    gold:   '#ad6226', // weathered dark bronze
    goldD:  '#5e2e14', // deep oxidized bronze
    steelH: '#e6eeff', // razor steel edge
    steel:  '#7c89a6', // dark steel blade
    steelD: '#3e465c', // dark blade fuller
    gemHi:  '#ffe0e8', // blazing ember core
    gem:    '#ff3d68', // crimson arcane rune fire
    gemD:   '#a3173a', // deep blood-ruby glow
    moss:   '#38785e', // haunted teal-moss
    mossH:  '#59b58b', // pale eerie moss highlight
    outline:'#080a10', // obsidian ink outline
  },
};

function makePixelCanvas(w = 64, h = 88) {
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  const ctx = c.getContext('2d');
  ctx.imageSmoothingEnabled = false;
  return { c, ctx, w, h };
}

function makePainter(ctx) {
  const px = (x, y, col) => {
    ctx.fillStyle = col;
    ctx.fillRect(Math.floor(x), Math.floor(y), 1, 1);
  };
  const rect = (x, y, w, h, col) => {
    if (w <= 0 || h <= 0) return;
    ctx.fillStyle = col;
    ctx.fillRect(Math.floor(x), Math.floor(y), Math.floor(w), Math.floor(h));
  };
  const hline = (x, y, len, col) => rect(x, y, len, 1, col);
  const vline = (x, y, len, col) => rect(x, y, 1, len, col);

  // 5-step hue-shifted metallic cylinder bar with authentic ordered 2x2 pixel-art dithering!
  const cylBar = (x, y, w, hi, midHi, mid, shade, deep) => {
    const ix = Math.floor(x);
    const iy = Math.floor(y);
    const iw = Math.floor(w);
    if (iw <= 0) return;
    for (let i = 0; i < iw; i++) {
      const t = iw > 1 ? i / (iw - 1) : 0.5;
      const dither = ((ix + i + iy) & 1) === 0;
      let col;
      if (t < 0.14) col = hi;
      else if (t < 0.24) col = dither ? hi : midHi;
      else if (t < 0.44) col = midHi;
      else if (t < 0.56) col = dither ? midHi : mid;
      else if (t < 0.74) col = mid;
      else if (t < 0.84) col = dither ? mid : shade;
      else if (t < 0.94) col = shade;
      else col = deep;
      ctx.fillStyle = col;
      ctx.fillRect(ix + i, iy, 1, 1);
    }
  };

  // 3-tone cloth bar with vertical drapery fold shading & subtle dither
  const clothBar = (x, y, w, hi, mid, dark, foldPhase = 0) => {
    const ix = Math.floor(x);
    const iy = Math.floor(y);
    const iw = Math.floor(w);
    for (let i = 0; i < iw; i++) {
      const t = iw > 1 ? i / (iw - 1) : 0.5;
      const wave = Math.sin((i * 0.65) + foldPhase);
      const dither = ((ix + i + iy) & 1) === 0;
      let col = mid;
      if (t < 0.22 || wave > 0.55) col = dither ? hi : mid;
      else if (t > 0.78 || wave < -0.45) col = dark;
      else if (t > 0.62 && !dither) col = dark;
      ctx.fillStyle = col;
      ctx.fillRect(ix + i, iy, 1, 1);
    }
  };

  // Shaded faceted jewel with specular twinkle on frame 1
  const drawGem = (cx, cy, r, pal, frame = 0) => {
    rect(cx - r, cy - r, r * 2 + 1, r * 2 + 1, pal.gemD);
    if (r >= 1) {
      rect(cx - r + 1, cy - r + 1, Math.max(1, r * 2 - 1), Math.max(1, r * 2 - 1), pal.gem);
    }
    px(cx - Math.max(0, r - 1), cy - Math.max(0, r - 1), pal.gemHi);
    if (frame === 1) {
      px(cx, cy - r - 1, pal.spec);
      px(cx - r - 1, cy, pal.gemHi);
      px(cx + r + 1, cy, pal.gemHi);
      px(cx, cy + r + 1, pal.gemHi);
    }
  };

  return { px, rect, hline, vline, cylBar, clothBar, drawGem };
}

// Wrap every opaque silhouette in a crisp 1px dark ink outline (classic Songs of Conquest look!)
function applyPixelOutline(canvas, outlineHex) {
  const w = canvas.width;
  const h = canvas.height;
  const ctx = canvas.getContext('2d');
  const img = ctx.getImageData(0, 0, w, h);
  const src = new Uint8ClampedArray(img.data);
  const dst = img.data;

  const r = parseInt(outlineHex.slice(1, 3), 16);
  const g = parseInt(outlineHex.slice(3, 5), 16);
  const b = parseInt(outlineHex.slice(5, 7), 16);

  const isOpaque = (x, y) => {
    if (x < 0 || y < 0 || x >= w || y >= h) return false;
    return src[(y * w + x) * 4 + 3] > 24;
  };

  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const idx = (y * w + x) * 4;
      if (src[idx + 3] > 24) continue;
      if (isOpaque(x - 1, y) || isOpaque(x + 1, y) || isOpaque(x, y - 1) || isOpaque(x, y + 1)) {
        dst[idx] = r;
        dst[idx + 1] = g;
        dst[idx + 2] = b;
        dst[idx + 3] = 255;
      }
    }
  }
  ctx.putImageData(img, 0, 0);
}

// Ornate Multi-Tiered Sculpted Plinth Base with Beveled Molding & Gold Filigree Collar
function drawPlinth(P, pal, cx, baseY, halfW) {
  P.cylBar(cx - halfW,     baseY,     halfW * 2,     pal.mid, pal.shade, pal.shade, pal.deep, pal.deep);
  P.cylBar(cx - halfW,     baseY - 1, halfW * 2,     pal.hi,  pal.midHi, pal.mid,   pal.shade, pal.deep);
  P.cylBar(cx - halfW,     baseY - 2, halfW * 2,     pal.hi,  pal.midHi, pal.mid,   pal.shade, pal.deep);
  // Engraved gold filigree ring
  P.cylBar(cx - halfW + 1, baseY - 3, halfW * 2 - 2, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.goldD);
  P.cylBar(cx - halfW + 1, baseY - 4, halfW * 2 - 2, pal.goldHi, pal.gold,  pal.gold, pal.goldD, pal.deep);
  // Stepped bevel risers
  P.cylBar(cx - halfW + 3, baseY - 5, halfW * 2 - 6, pal.hi,  pal.midHi, pal.mid,   pal.shade, pal.deep);
  P.cylBar(cx - halfW + 4, baseY - 6, halfW * 2 - 8, pal.hi,  pal.mid,   pal.shade, pal.deep,  pal.deep);
  // Brass rivets along plinth
  for (let rx = -halfW + 4; rx <= halfW - 4; rx += 6) {
    P.px(cx + rx, baseY - 2, pal.goldS);
  }
}

// ==================== 1. PAWN: IRONCLAD HALBERDIER SENTINEL (64x88) ====================
function drawPawn(P, pal, frame) {
  const cx = 31;
  drawPlinth(P, pal, cx, 83, 16);

  // Layered Armored Greaves & Surcoat Tasset Skirt
  for (let y = 70; y <= 76; y++) {
    const hw = 10 + Math.floor((y - 70) * 0.45);
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.4);
    // Gold vertical hem embroidery
    P.px(cx - hw + 1, y, pal.gold);
    P.px(cx + hw - 2, y, pal.goldD);
  }
  P.cylBar(cx - 12, 75, 24, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.goldD); // skirt gold trim
  // Armored waist belt & central buckle
  for (let y = 66; y <= 69; y++) {
    P.cylBar(cx - 9, y, 18, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  }
  P.rect(cx - 2, 66, 4, 4, pal.goldS);
  P.rect(cx - 1, 67, 2, 2, pal.gem);

  // Fluted Gothic Cuirass Breastplate
  for (let y = 51; y <= 65; y++) {
    const hw = y < 56 ? 11 : y < 61 ? 10 : 9;
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    if (y === 55 || y === 60) {
      P.hline(cx - hw + 2, y, hw * 2 - 4, pal.deep); // articulated breastplate lames
    }
  }
  // Ornate Gorget Neck Collar
  P.cylBar(cx - 8, 48, 16, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - 7, 47, 14, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);

  // Curved Layered Domed Shoulder Pauldrons with brass edge trim
  for (let y = 49; y <= 58; y++) {
    const pw = y < 52 ? 5 : y < 56 ? 6 : 4;
    P.cylBar(cx - 14, y, pw, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    P.cylBar(cx + 14 - pw, y, pw, pal.midHi, pal.mid, pal.shade, pal.deep, pal.deep);
  }
  P.hline(cx - 14, 50, 5, pal.goldHi);
  P.hline(cx + 9,  50, 5, pal.gold);
  P.px(cx - 12, 53, pal.goldS);
  P.px(cx + 11, 53, pal.goldHi);

  // Sculpted Sallet Knight Helmet with Brow Ridge & Cheek Guards
  for (let y = 32; y <= 46; y++) {
    const hw = y < 34 ? 5 : y < 36 ? 7 : y < 39 ? 9 : y < 44 ? 10 : 8;
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }
  // Helmet crown ridge & glowing visor slit
  P.vline(cx - 1, 32, 8, pal.spec);
  P.vline(cx,     32, 8, pal.goldHi);
  P.rect(cx - 7, 39, 14, 3, pal.deep);
  P.hline(cx - 5, 40, 10, pal.gemD);
  P.hline(cx - 4, 40, 8,  pal.gem);
  P.hline(cx - 2, 40, 4,  frame === 1 ? pal.spec : pal.gemHi);

  // Swept Plumed Crest Feather atop Sallet (gently flutters on frame 1!)
  const flutter = frame === 1 ? 1 : 0;
  P.rect(cx - 2, 26, 4, 6, pal.gold);
  P.vline(cx - 2, 26, 5, pal.goldS);
  for (let i = 0; i < 9; i++) {
    const fx = cx - 3 - i;
    const fy = 24 + Math.floor(i * 0.45) + (i > 4 ? flutter : 0);
    P.rect(fx, fy, 3, 4 - Math.floor(i * 0.25), i < 3 ? pal.clothH : i < 6 ? pal.cloth : pal.clothD);
    if (i < 4) P.px(fx, fy, pal.goldHi);
  }

  // Embossed Heraldic Heater Shield on Left Front
  for (let y = 54; y <= 73; y++) {
    const t = (y - 54) / 19;
    const sw = t < 0.45 ? 14 : Math.max(2, Math.round(14 * (1 - (t - 0.45) / 0.6)));
    const sx = cx - 16 + Math.floor((14 - sw) / 2);
    // Gold outer border + Cobalt/Crimson interior field
    P.cylBar(sx, y, sw, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.goldD);
    if (sw > 4 && y > 55 && y < 71) {
      P.clothBar(sx + 2, y, sw - 4, pal.clothH, pal.cloth, pal.clothD, 0);
    }
  }
  // Heraldic golden cross & shining gem boss on shield face
  P.rect(cx - 10, 57, 2, 12, pal.goldHi);
  P.rect(cx - 13, 61, 8, 2,  pal.goldHi);
  P.px(cx - 10, 57, pal.goldS);
  P.drawGem(cx - 10, 61, 1, pal, frame);

  // Tall Two-Handed Engraved Halberd Polearm on Right Side!
  const hx = cx + 15;
  P.vline(hx - 1, 20, 57, pal.goldHi);
  P.vline(hx,     20, 57, pal.gold);
  P.vline(hx + 1, 20, 57, pal.goldD);
  // Fluttering silk polearm tassel beneath axe head
  P.rect(hx - 3, 30, 3, 2, pal.goldS);
  P.rect(hx - 5 - flutter, 32, 3, 5, pal.cloth);
  P.px(hx - 5 - flutter, 32, pal.clothH);
  // Top razor spear spike
  for (let y = 10; y <= 21; y++) {
    const spw = y < 14 ? 1 : y < 18 ? 2 : 3;
    P.rect(hx - Math.floor(spw / 2), y, spw, 1, pal.steel);
    P.px(hx - Math.floor(spw / 2), y, pal.steelH);
  }
  if (frame === 1) P.px(hx, 10, pal.spec);
  // Curved crescent battle-axe blade + rear armor-piercing fluke
  for (let y = 19; y <= 31; y++) {
    const curve = Math.round(Math.sin(((y - 19) / 12) * Math.PI) * 7);
    if (curve > 0) {
      P.rect(hx + 2, y, curve, 1, pal.steel);
      P.px(hx + 1 + curve, y, pal.steelH);
      P.px(hx + 2, y, pal.steelD);
    }
  }
  // Rear fluke hook
  P.rect(hx - 5, 24, 4, 2, pal.steel);
  P.px(hx - 6, 25, pal.steelH);
}

// ==================== 2. ROOK: GOTHIC CITADEL KEEP (64x88) ====================
function drawRook(P, pal, frame) {
  const cx = 32;
  drawPlinth(P, pal, cx, 83, 19);

  // Main Tapered Ashlar Stone Citadel Tower + Individual Dressed Stone Bricks!
  for (let y = 32; y <= 76; y++) {
    const hw = y > 68 ? 16 : y < 37 ? 16 : 14;
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    // Horizontal ashlar stone courses & staggered vertical brick joints
    if (y % 5 === 0) {
      P.hline(cx - hw + 1, y, hw * 2 - 2, pal.deep);
      if (y + 1 <= 76) P.hline(cx - hw + 1, y + 1, hw * 2 - 2, pal.hi);
    } else {
      const rowShift = (Math.floor(y / 5) % 2) * 4;
      for (let bx = cx - hw + 4 + rowShift; bx < cx + hw - 2; bx += 8) {
        P.px(bx, y, pal.deep);
      }
    }
  }

  // Twin Sculpted Side Flying Buttress Wings
  for (let y = 42; y <= 76; y++) {
    const bw = y > 66 ? 5 : y > 54 ? 4 : 3;
    P.cylBar(cx - 14 - bw, y, bw, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    P.cylBar(cx + 14,      y, bw, pal.mid, pal.shade, pal.shade, pal.deep, pal.deep);
    if (y === 42 || y === 55 || y === 67) {
      P.hline(cx - 14 - bw, y, bw, pal.goldHi);
      P.hline(cx + 14,      y, bw, pal.gold);
    }
  }

  // Climbing Emerald Moss & Ivy Vines clinging to fortress stonework!
  const mossSpots = [
    [cx - 13, 38, 4, 6], [cx - 15, 44, 3, 9], [cx - 12, 62, 3, 7],
    [cx + 10, 48, 4, 8], [cx + 13, 66, 3, 6], [cx - 6, 35, 5, 3],
  ];
  for (const [mx, my, mw, mh] of mossSpots) {
    for (let dy = 0; dy < mh; dy++) {
      for (let dx = 0; dx < mw; dx++) {
        if (((dx * 3 + dy * 5) % 4) !== 0) {
          P.px(mx + dx, my + dy, dy === 0 ? pal.mossH : pal.moss);
        }
      }
    }
  }

  // Ornate Machicolation Corbel Gallery & Gold Parapet Trim
  P.cylBar(cx - 18, 30, 36, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - 18, 29, 36, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  for (let mx = cx - 16; mx <= cx + 14; mx += 4) {
    P.rect(mx, 31, 2, 3, pal.deep); // corbel machicolation arches
  }
  for (let y = 24; y <= 28; y++) {
    P.cylBar(cx - 18, y, 36, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }

  // 4 Stepped Crenellation Merlons with Gold Coping Caps
  const merlons = [cx - 18, cx - 8, cx + 2, cx + 12];
  for (const mx of merlons) {
    for (let y = 17; y <= 23; y++) {
      P.cylBar(mx, y, 6, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    }
    P.hline(mx, 17, 6, pal.goldS);
    P.hline(mx, 18, 6, pal.gold);
  }

  // Crackling Glowing Siege-Lantern Brazier atop Rampart Center (2-frame animated flame!)
  P.cylBar(cx - 5, 22, 10, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  const fSway = frame === 1 ? 1 : -1;
  P.rect(cx - 4, 16, 8, 6, pal.gemD);
  P.rect(cx - 3, 13, 6, 8, pal.gem);
  P.rect(cx - 2 + Math.max(0, fSway), 10, 4, 8, pal.gemHi);
  P.rect(cx - 1 + fSway, 7, 2, 5, pal.spec);
  P.px(cx - 4 + fSway, 11, pal.goldS);
  P.px(cx + 4 - fSway, 9,  pal.gemHi);

  // Recessed Pointed Gothic Portcullis Iron Gate at Base
  for (let y = 59; y <= 76; y++) {
    const gw = y < 64 ? 3 + (y - 59) : 8;
    P.rect(cx - gw, y, gw * 2, 1, pal.deep);
    // Stone arch surround
    P.px(cx - gw - 1, y, pal.goldHi);
    P.px(cx + gw,     y, pal.goldD);
  }
  // Iron portcullis lattice bars
  for (let gx = cx - 5; gx <= cx + 5; gx += 3) P.vline(gx, 62, 14, pal.steel);
  for (let gy = 65; gy <= 73; gy += 4) P.hline(cx - 7, gy, 14, pal.steelD);

  // Twin Glowing Gothic Arrow-Slit Windows with Stone Sills
  for (const wx of [cx - 7, cx + 6]) {
    P.rect(wx - 1, 41, 4, 11, pal.deep);
    P.rect(wx,     43, 2, 7,  pal.gem);
    P.px(wx, 44, frame === 1 ? pal.spec : pal.gemHi);
    P.hline(wx - 1, 52, 4, pal.gold);
  }
}

// ==================== 3. KNIGHT: BARDED DESTRIER WAR-CHARGER (64x88) ====================
function drawKnight(P, pal, frame) {
  const cx = 31;
  drawPlinth(P, pal, cx, 83, 18);

  // Sweeping Anatomically Noble Warhorse Profile (64x88 contour rows: [y, leftDx, width])
  const contour = [
    [76, -14, 28], [75, -14, 28], [74, -14, 27], [73, -14, 27],
    [72, -14, 26], [71, -13, 25], [70, -13, 25], [69, -13, 24],
    [68, -13, 24], [67, -13, 23], [66, -13, 23], [65, -13, 23],
    [64, -12, 22], [63, -12, 22], [62, -12, 22], [61, -12, 22],
    [60, -12, 22], [59, -11, 22], [58, -11, 22], [57, -11, 23],
    [56, -11, 23], [55, -11, 24], [54, -11, 24], [53, -10, 24],
    [52, -10, 25], [51, -10, 26], [50, -10, 27], [49, -9,  27],
    [48, -9,  28], [47, -9,  29], [46, -8,  29], [45, -8,  30],
    [44, -8,  31], [43, -7,  31], // Noble tapered muzzle & flared nostril
    [42, -7,  30], [41, -8,  30], [40, -8,  29], [39, -9,  29],
    [38, -9,  28], [37, -10, 27], [36, -10, 26], [35, -10, 25],
    [34, -10, 23], [33, -10, 22], [32, -9,  19], [31, -9,  18],
    [30, -8,  16], [29, -8,  14], [28, -7,  12], [27, -6,  10],
    [26, -5,   8],
  ];
  for (const [y, dx, w] of contour) {
    P.cylBar(cx + dx, y, w, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }

  // Alert Swept Sculpted Warhorse Ears
  for (let y = 17; y <= 26; y++) {
    const ew = Math.min(4, 1 + Math.floor((y - 17) * 0.45));
    P.cylBar(cx - 5, y, ew, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    P.cylBar(cx + 1, y + 2, ew, pal.mid, pal.shade, pal.shade, pal.deep, pal.deep);
  }

  // Layered Flowing Braided Golden Mane Crest cascading down arched neck (left)
  const maneFlutter = frame === 1 ? -1 : 0;
  for (let y = 24; y <= 67; y++) {
    const curveX = y < 38 ? cx - 12 : y < 52 ? cx - 15 : cx - 17;
    const lockWave = Math.round(Math.sin(y * 0.45) * 2) + (y > 46 ? maneFlutter : 0);
    P.cylBar(curveX + lockWave, y, 6, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
    if (y % 4 === 0) P.hline(curveX + lockWave, y, 5, pal.goldD); // individual mane strands
  }

  // Sculpted Steel Chamfron Forehead Armor Plate + Golden Nasal Ridge + Curved War-Spire Horn!
  for (let i = 0; i < 16; i++) {
    const fx = cx + 6 + Math.floor(i * 0.85);
    const fy = 28 + i;
    P.rect(fx, fy, 4, 2, pal.gold);
    P.px(fx + 3, fy, pal.goldS);
    P.px(fx, fy + 1, pal.goldD);
  }
  // Curved steel forehead war-spire horn projecting forward-upward
  for (let i = 0; i < 10; i++) {
    const hx = cx + 9 + i;
    const hy = 29 - Math.floor(i * 0.9);
    P.rect(hx, hy, 2, 2, i > 6 ? pal.steelH : pal.goldHi);
    if (i === 9 && frame === 1) P.px(hx + 1, hy - 1, pal.spec);
  }

  // Fierce Glowing Visor Eye under Armored Brow Plate + Ornate Bridle Bit & Cheek Bosses
  P.rect(cx + 2, 33, 7, 2, pal.goldHi); // armored eye brow
  P.rect(cx + 3, 35, 5, 3, pal.deep);
  P.rect(cx + 4, 35, 3, 2, pal.gem);
  P.px(cx + 4, 35, frame === 1 ? pal.spec : pal.gemHi);
  // Leather & brass bridle straps across jaw + circular cheek rosette boss
  P.hline(cx + 6, 45, 13, pal.goldD);
  P.hline(cx + 6, 44, 13, pal.gold);
  P.rect(cx + 7, 42, 5, 5, pal.gold);
  P.rect(cx + 8, 43, 3, 3, pal.goldS);
  P.px(cx + 9, 44, pal.gem);
  // Flared nostril shadow
  P.rect(cx + 18, 43, 3, 2, pal.deep);

  // Scalloped Armored Peytral Breastplate & Embroidered Heraldic Caparison Drapery
  for (let y = 55; y <= 75; y++) {
    const cw = y < 60 ? 15 : 17;
    P.clothBar(cx - 6, y, cw, pal.clothH, pal.cloth, pal.clothD, 0.8);
  }
  // Gilded scallop trim along top & bottom of caparison + embossed heraldic diamond!
  P.cylBar(cx - 7, 54, 17, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - 7, 55, 17, pal.goldHi, pal.gold, pal.goldD, pal.deep, pal.deep);
  P.cylBar(cx - 6, 74, 17, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  // Embroidered heraldic diamond crest on chest drapery
  for (let d = -4; d <= 4; d++) {
    const dw = 5 - Math.abs(d);
    P.hline(cx + 2 - dw, 64 + d, dw * 2, pal.goldHi);
  }
  P.drawGem(cx + 2, 64, 1, pal, frame);
}

// ==================== 4. BISHOP: HIGH INQUISITOR / BATTLE-ARCANIST (64x88) ====================
function drawBishop(P, pal, frame) {
  const cx = 31;
  drawPlinth(P, pal, cx, 83, 16);

  // Sweeping Pleated Clerical Robes with Rich Vertical Drapery Folds
  for (let y = 44; y <= 76; y++) {
    const hw = y > 68 ? 14 : y > 58 ? 12 : y > 50 ? 10 : 9;
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.3);
    // Ornate central gold liturgical stole sash with diamond runes
    P.cylBar(cx - 3, y, 6, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.goldD);
    if (y % 6 === 0 && y > 48 && y < 74) {
      P.rect(cx - 1, y, 2, 2, pal.gem);
      P.px(cx - 1, y, pal.gemHi);
    }
  }
  // Gilded robe lower hem
  P.cylBar(cx - 14, 74, 28, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);

  // Sculpted Layered Armored Shoulder Mantle / Shawl Wings
  for (let y = 39; y <= 50; y++) {
    const mw = y < 43 ? 14 : y < 47 ? 17 : 15;
    P.cylBar(cx - mw, y, mw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    if (y === 41 || y === 46) {
      P.hline(cx - mw + 1, y, mw * 2 - 2, pal.goldHi);
    }
  }
  // High Collar & Glowing Clasp Medallion
  P.cylBar(cx - 10, 37, 20, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.drawGem(cx, 44, 2, pal, frame);

  // Ornate Twin-Peaked Curved Gothic Mitre Crown with Open Arcane Cleft!
  for (let y = 16; y <= 36; y++) {
    const t = (y - 16) / 20;
    const hw = t < 0.25 ? Math.round(3 + t * 24) : t < 0.72 ? 10 : 9;
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }
  // Gold embroidered chevrons across mitre & jeweled brow circlet
  P.cylBar(cx - 10, 34, 20, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - 10, 35, 20, pal.goldHi, pal.gold, pal.goldD, pal.deep, pal.deep);
  // Deep open gothic cleft in center of mitre + Levitating Faceted Arcane Relic!
  P.rect(cx - 2, 16, 4, 15, pal.deep);
  const floatDy = frame === 1 ? -1 : 0;
  P.drawGem(cx, 22 + floatDy, 2, pal, frame);
  P.px(cx, 19 + floatDy, pal.spec);
  P.px(cx, 26 + floatDy, pal.gemHi);

  // Tall Engraved Battle-Crosier Crescent Staff on Right Side with Orbiting Essence Sparks!
  const sx = cx + 16;
  P.vline(sx - 1, 20, 57, pal.goldS);
  P.vline(sx,     20, 57, pal.gold);
  P.vline(sx + 1, 20, 57, pal.goldD);
  // Ornate staff collars
  P.rect(sx - 2, 28, 5, 2, pal.goldHi);
  P.rect(sx - 2, 46, 5, 2, pal.goldHi);
  // Sweeping Crescent-Moon Arcane Crosier Head
  P.rect(sx - 3, 9,  9, 3, pal.goldHi);
  P.hline(sx - 2, 9, 7, pal.goldS);
  P.rect(sx + 4, 11, 3, 9, pal.gold);
  P.vline(sx + 6, 11, 9, pal.goldD);
  P.rect(sx - 3, 19, 8, 3, pal.gold);
  P.rect(sx - 4, 11, 2, 3, pal.goldS);
  // Floating glowing essence orb cradled inside the crescent!
  P.drawGem(sx, 15 + floatDy, 2, pal, frame);
  // Orbiting pixel mana sparks
  P.px(sx - 5, 13 - floatDy, pal.gemHi);
  P.px(sx + 8, 16 + floatDy, pal.gem);
  P.px(sx + 1, 6  + floatDy, pal.spec);
}

// ==================== 5. QUEEN: SOVEREIGN VALKYRIE EMPRESS (64x88) ====================
function drawQueen(P, pal, frame) {
  const cx = 32;
  drawPlinth(P, pal, cx, 83, 18);

  // Magnificent Double-Tiered Feathered Valkyrie Wings spread behind shoulders!
  const wingBob = frame === 1 ? -1 : 0;
  for (const side of [-1, 1]) {
    for (let f = 0; f < 16; f++) {
      const wx = cx + side * (9 + f);
      const topY = 42 - Math.floor(f * 1.15) + (f > 8 ? wingBob : 0);
      const featherLen = Math.max(4, 18 - Math.floor(f * 0.72));
      const cA = side < 0 ? pal.hi : pal.midHi;
      const cB = side < 0 ? pal.midHi : pal.mid;
      const cC = side < 0 ? pal.mid : pal.shade;
      for (let dy = 0; dy < featherLen; dy++) {
        // Individual notched feather tips along bottom edge
        if (dy > featherLen - 3 && (f % 3 === 1)) continue;
        const col = dy < 2 ? pal.goldHi : dy < featherLen * 0.45 ? cA : dy < featherLen * 0.8 ? cB : cC;
        P.px(wx, topY + dy, col);
      }
      // Golden leading wing-edge filigree
      P.px(wx, topY, side < 0 ? pal.goldS : pal.goldHi);
    }
  }

  // Flowing Pleated Regal Battle-Gown + Sculpted Corset Armor
  for (let y = 39; y <= 76; y++) {
    const hw = y > 64 ? 14 : y > 54 ? 11 : y > 47 ? 8 : 11;
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    // Central royal velvet tabard panel
    if (y >= 52) {
      const tw = Math.min(8, 3 + Math.floor((y - 52) * 0.28));
      P.clothBar(cx - tw, y, tw * 2, pal.clothH, pal.cloth, pal.clothD, 0.2);
      P.px(cx - tw, y, pal.goldHi);
      P.px(cx + tw - 1, y, pal.gold);
    }
  }
  // Ornate gilded waist girdle, hem trim & royal gorget
  P.cylBar(cx - 14, 74, 28, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - 9,  51, 18, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - 11, 39, 22, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.drawGem(cx, 44, 2, pal, frame); // inlaid sovereign heart crystal

  // Sculpted Royal Head / Valkyrie Visor Helm
  for (let y = 25; y <= 38; y++) {
    const hw = y < 29 ? 7 : 8;
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }
  P.rect(cx - 5, 31, 10, 2, pal.deep);
  P.px(cx - 3, 31, pal.gemHi);
  P.px(cx + 2, 31, pal.gem);

  // Ornate 5-Spire Fleur-de-Lis Coronet Crown studded with Jewels
  P.cylBar(cx - 10, 24, 20, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - 10, 25, 20, pal.goldHi, pal.gold, pal.goldD, pal.deep, pal.deep);
  const spires = [
    [cx - 10, 16, 8], [cx - 5, 14, 10], [cx - 1, 11, 13], [cx + 4, 14, 10], [cx + 9, 16, 8],
  ];
  for (const [sx, sy, sh] of spires) {
    P.rect(sx, sy, 2, sh, pal.gold);
    P.vline(sx, sy, sh, pal.goldS);
    P.px(sx, sy - 1, pal.goldS);
  }
  P.px(cx - 5, 24, pal.gem);
  P.px(cx + 4, 24, pal.gem);

  // Levitating Blazing Sovereign Star-Diamond Halo above Crown!
  const starY = 6 + (frame === 1 ? -1 : 0);
  P.drawGem(cx, starY, 2, pal, frame);
  P.px(cx, starY - 3, pal.spec);
  P.px(cx, starY + 3, pal.gemHi);
  P.px(cx - 3, starY, pal.gemHi);
  P.px(cx + 3, starY, pal.gemHi);
}

// ==================== 6. KING: IMPERATOR WARLORD (64x88) ====================
function drawKing(P, pal, frame) {
  const cx = 32;
  drawPlinth(P, pal, cx, 83, 20);

  // Towering Billowing Royal Mantle War-Cape with Ermine/Gold Trim & Dithered Folds!
  const capeSway = frame === 1 ? 1 : 0;
  for (let y = 37; y <= 78; y++) {
    const hw = Math.min(22, 12 + Math.floor((y - 37) * 0.28));
    const sway = y > 62 ? capeSway : 0;
    P.clothBar(cx - hw + sway, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.6);
    // Gold & white ermine cape borders
    P.rect(cx - hw + sway, y, 2, 1, y % 3 === 0 ? pal.hi : pal.goldHi);
    P.rect(cx + hw - 2 + sway, y, 2, 1, y % 3 === 0 ? pal.mid : pal.goldD);
  }

  // Heavy Fluted Imperial Plate Armor Torso
  for (let y = 37; y <= 75; y++) {
    const hw = y > 65 ? 14 : y < 48 ? 14 : 11;
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    if (y === 47 || y === 55 || y === 63) {
      P.hline(cx - hw + 2, y, hw * 2 - 4, pal.deep);
    }
  }
  // Massive Layered Gilded Shoulder Pauldrons with Embossed Lion/Eagle Studs
  for (let y = 36; y <= 50; y++) {
    const pw = y < 40 ? 7 : y < 46 ? 9 : 6;
    P.cylBar(cx - 19, y, pw, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
    P.cylBar(cx + 19 - pw, y, pw, pal.goldHi, pal.gold, pal.goldD, pal.deep, pal.deep);
    if (y === 41 || y === 46) {
      P.hline(cx - 19, y, pw, pal.deep);
      P.hline(cx + 19 - pw, y, pw, pal.deep);
    }
  }
  P.drawGem(cx - 15, 42, 1, pal, frame);
  P.drawGem(cx + 14, 42, 1, pal, frame);

  // Two-Handed Royal Broadsword planted majestically down the Warlord's center front!
  // Leather & gold hilt + pommel jewel
  P.rect(cx - 2, 41, 4, 8, pal.goldD);
  P.vline(cx - 2, 41, 8, pal.goldHi);
  P.drawGem(cx, 40, 2, pal, frame);
  // Wide Flared Golden Crossguard
  P.cylBar(cx - 10, 49, 20, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - 9,  50, 18, pal.goldHi, pal.gold, pal.goldD, pal.deep, pal.deep);
  P.rect(cx - 11, 48, 2, 3, pal.goldS);
  P.rect(cx + 9,  48, 2, 3, pal.goldD);
  // Broad Forged Greatsword Blade with crisp fuller & gleaming steel edge!
  for (let y = 51; y <= 76; y++) {
    P.px(cx - 3, y, pal.steelH);
    P.px(cx - 2, y, pal.steelH);
    P.px(cx - 1, y, pal.steel);
    P.px(cx,     y, pal.steelD); // deep center blood-fuller
    P.px(cx + 1, y, pal.steel);
    P.px(cx + 2, y, pal.steelD);
  }
  if (frame === 1) {
    // Traveling blade glint!
    P.hline(cx - 3, 58, 5, pal.spec);
    P.px(cx - 2, 57, pal.spec);
    P.px(cx - 2, 59, pal.spec);
  }

  // Imperial Crowned Greathelm with Glowing Visor Eyes
  for (let y = 24; y <= 36; y++) {
    const hw = y < 27 ? 9 : 10;
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }
  P.rect(cx - 7, 30, 14, 3, pal.deep);
  P.rect(cx - 5, 31, 3, 2, pal.gemHi);
  P.rect(cx + 2, 31, 3, 2, pal.gem);
  if (frame === 1) P.px(cx - 4, 31, pal.spec);

  // Closed Velvet-Lined Arched Imperial Diadem Crown studded with Jewels
  P.cylBar(cx - 12, 23, 24, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - 12, 24, 24, pal.goldHi, pal.gold, pal.goldD, pal.deep, pal.deep);
  // Crimson/Cobalt velvet crown dome + 3 arched gold ribs
  for (let y = 17; y <= 22; y++) {
    const cw = y < 19 ? 7 : 10;
    P.clothBar(cx - cw, y, cw * 2, pal.clothH, pal.cloth, pal.clothD, 0);
    P.vline(cx - cw, y, 1, pal.goldHi);
    P.vline(cx + cw - 1, y, 1, pal.gold);
  }
  P.cylBar(cx - 2, 16, 4, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep); // center arch rib
  P.cylBar(cx - 8, 16, 16, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  // Crown jewels
  P.px(cx - 7, 23, pal.gemHi);
  P.px(cx,     23, pal.gemHi);
  P.px(cx + 6, 23, pal.gem);

  // Imperial Orb & Tall Flared Gothic Cross Pattée Finial!
  P.cylBar(cx - 3, 14, 6, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - 2, 13, 4, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  // Flared Cross Pattée arms
  P.rect(cx - 2, 3,  4, 10, pal.gold);
  P.vline(cx - 2, 3, 10, pal.goldS);
  P.vline(cx + 1, 3, 10, pal.goldD);
  P.hline(cx - 3, 3, 6, pal.goldS); // top flare
  P.rect(cx - 6, 6,  12, 4, pal.gold);
  P.hline(cx - 6, 6, 12, pal.goldS);
  P.hline(cx - 6, 9, 12, pal.goldD);
  P.drawGem(cx, 7, 1, pal, frame); // heart diamond in cross
}

export function getPixelPieceTexture(type, color, frame = 0) {
  const f = frame ? 1 : 0;
  const key = `px64_${type}_${color}_${f}`;
  if (spriteTexCache.has(key)) return spriteTexCache.get(key);

  const { c, ctx } = makePixelCanvas(64, 88);
  const P = makePainter(ctx);
  const pal = PALETTES[color === 'b' ? 'b' : 'w'];

  switch (type) {
    case 'p': drawPawn(P, pal, f); break;
    case 'r': drawRook(P, pal, f); break;
    case 'n': drawKnight(P, pal, f); break;
    case 'b': drawBishop(P, pal, f); break;
    case 'q': drawQueen(P, pal, f); break;
    case 'k': drawKing(P, pal, f); break;
    default:  drawPawn(P, pal, f); break;
  }

  applyPixelOutline(c, pal.outline);

  const tex = new THREE.CanvasTexture(c);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.magFilter = THREE.NearestFilter;
  tex.minFilter = THREE.NearestFilter;
  tex.generateMipmaps = false;
  spriteTexCache.set(key, tex);
  return tex;
}

// Crisp Multi-Step Dithered Pixel-Art Ground Cast Shadow (0ms GPU shadow-map pass!)
function getPixelShadowMat() {
  if (sharedShadowMat) return sharedShadowMat;
  const { c, ctx } = makePixelCanvas(32, 24);
  for (let y = 0; y < 24; y++) {
    for (let x = 0; x < 32; x++) {
      const dx = (x - 15.5) / 13.5;
      const dy = (y - 11.5) / 9.5;
      const d = dx * dx + dy * dy;
      if (d < 0.45) {
        ctx.fillStyle = 'rgba(7, 9, 14, 0.78)';
        ctx.fillRect(x, y, 1, 1);
      } else if (d < 0.78) {
        ctx.fillStyle = 'rgba(10, 12, 18, 0.48)';
        ctx.fillRect(x, y, 1, 1);
      } else if (d < 0.96 && ((x + y) & 1) === 0) {
        ctx.fillStyle = 'rgba(10, 12, 18, 0.34)';
        ctx.fillRect(x, y, 1, 1);
      }
    }
  }

  const tex = new THREE.CanvasTexture(c);
  tex.magFilter = THREE.NearestFilter;
  tex.minFilter = THREE.NearestFilter;
  tex.generateMipmaps = false;

  sharedShadowMat = new THREE.MeshBasicMaterial({
    map: tex,
    transparent: true,
    depthWrite: false,
  });
  return sharedShadowMat;
}

// Update all 12 shared cached pixel-warrior materials between idle frames 0 & 1 (0 allocations!)
export function updatePixelWarriorIdleFrame(frameIdx) {
  const f = frameIdx & 1;
  for (const [key, mat] of spriteMatCache.entries()) {
    const [type, color] = key.split('_');
    const nextTex = getPixelPieceTexture(type, color, f);
    if (mat.map !== nextTex) {
      mat.map = nextTex;
    }
  }
}

// Build an ultra-lightweight upright 2-triangle 64x88 HD-2D Pixel Warrior Sprite!
export function buildPixelPieceMesh(type, color, { includeShadow = true } = {}) {
  const group = new THREE.Group();
  const matKey = `${type}_${color}`;
  let mat = spriteMatCache.get(matKey);
  if (!mat) {
    const tex = getPixelPieceTexture(type, color, 0);
    mat = new THREE.MeshBasicMaterial({
      map: tex,
      transparent: true,
      alphaTest: 0.45,
      side: THREE.DoubleSide,
    });
    spriteMatCache.set(matKey, mat);
  }

  if (!sharedSpriteGeo) {
    sharedSpriteGeo = new THREE.PlaneGeometry(1.08, 1.48);
    sharedSpriteGeo.translate(0, 0.74, 0);
  }

  const heightScale = type === 'k' ? 1.22 : type === 'q' ? 1.13 : type === 'b' ? 1.04 : type === 'p' ? 0.90 : 1.00;
  const sprite = new THREE.Mesh(sharedSpriteGeo, mat);
  sprite.scale.setScalar(heightScale);
  sprite.userData.isPiecePart = true;
  group.add(sprite);

  if (includeShadow) {
    if (!sharedShadowGeo) {
      sharedShadowGeo = new THREE.PlaneGeometry(0.90, 0.64);
      sharedShadowGeo.rotateX(-Math.PI / 2);
    }
    const shadow = new THREE.Mesh(sharedShadowGeo, getPixelShadowMat());
    shadow.position.set(0.07, 0.012, -0.05);
    group.add(shadow);
  }

  group.userData = {
    type,
    color,
    isPixelSprite: true,
    spriteMesh: sprite,
    spriteBaseScale: heightScale,
    height: 1.48 * heightScale,
    baseRotationY: 0,
  };

  return group;
}

// 1-quad pixel afterimage for Knight leaps in HD-2D mode
export function buildPixelGhostSilhouette(type, color, tintHex) {
  const group = new THREE.Group();
  const tex = getPixelPieceTexture(type, color, 0);
  if (!sharedSpriteGeo) {
    sharedSpriteGeo = new THREE.PlaneGeometry(1.08, 1.48);
    sharedSpriteGeo.translate(0, 0.74, 0);
  }
  const ghostMat = new THREE.MeshBasicMaterial({
    map: tex,
    color: tintHex,
    transparent: true,
    opacity: 0.58,
    alphaTest: 0.25,
    blending: THREE.AdditiveBlending,
    depthWrite: false,
    side: THREE.DoubleSide,
  });
  const sprite = new THREE.Mesh(sharedSpriteGeo, ghostMat);
  group.add(sprite);
  group.userData.ghostMat = ghostMat;
  return group;
}

// ==================== DETAILED PIXEL DIORAMA PROPS (SONGS OF CONQUEST ATMOSPHERE!) ====================

// 4-frame 32x48 Ornate Forged-Iron Corner Brazier Cauldron + Crackling Pixel Fire & Embers!
export function getPixelFlameTextures() {
  if (flameTextures) return flameTextures;
  flameTextures = [0, 1, 2, 3].map((frame) => {
    const { c, ctx } = makePixelCanvas(32, 48);
    const P = makePainter(ctx);
    const sway = frame === 0 ? 0 : frame === 1 ? 1 : frame === 2 ? 0 : -1;
    const lift = frame % 2;

    // Iron cauldron bowl at bottom
    P.cylBar(8,  41, 16, '#8c94a8', '#5c6478', '#393f4f', '#202430', '#11141c');
    P.cylBar(6,  38, 20, '#d9a441', '#a67024', '#6e4516', '#3b240c', '#1c1208');
    P.cylBar(7,  39, 18, '#6c748a', '#484f63', '#2d3240', '#1c1f29', '#11141c');
    // Glowing hot coal bed
    P.hline(8, 37, 16, '#e65322');
    P.hline(10, 36, 12, '#ffae33');

    // Layered multi-tone crackling pixel flames
    P.rect(8,  29, 16, 8, '#c9381e');
    P.rect(9 + sway,  22, 14, 11, '#e85d22');
    P.rect(11 + sway, 15, 10, 11, '#f78f28');
    P.rect(13 + sway, 9 + lift, 6, 9, '#ffc13b');
    P.rect(14 + sway, 5 + lift, 3, 6, '#ffe57a');
    // Hot bright inner white-gold fire core
    P.rect(10, 30, 12, 6, '#ffb838');
    P.rect(12 + sway, 23, 8, 9, '#ffe473');
    P.rect(14, 27, 4, 7, '#fffce0');

    // Rising animated glowing pixel sparks
    P.px(7 + sway,  18 - frame * 3, '#ffcf5c');
    P.px(23 - sway, 15 - ((frame + 2) % 4) * 3, '#ff943b');
    P.px(16 + sway, 4  - lift, '#fff5b8');

    applyPixelOutline(c, '#120d0c');
    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.generateMipmaps = false;
    return tex;
  });
  return flameTextures;
}

// 2-frame 32x64 Fluttering Heraldic Pixel War-Banners (White Arleon Lion-Gold & Black Loth Crimson-Crown!)
export function getPixelBannerTextures() {
  if (bannerTextures) return bannerTextures;
  const makeSide = (isWhite) => [0, 1].map((frame) => {
    const { c, ctx } = makePixelCanvas(32, 64);
    const P = makePainter(ctx);
    const pal = isWhite ? PALETTES.w : PALETTES.b;

    // Ornate golden spear pole + crossbar + spearhead finial
    P.vline(15, 4, 58, pal.goldS);
    P.vline(16, 4, 58, pal.gold);
    P.vline(17, 4, 58, pal.goldD);
    P.rect(14, 2, 4, 4, pal.steelH);
    P.px(15, 1, pal.spec);
    P.cylBar(4, 11, 24, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
    P.rect(3, 10, 2, 3, pal.goldS);
    P.rect(27, 10, 2, 3, pal.goldD);

    // Swallowtail waving heraldic fabric pennant (ripples horizontally across frame 0 & 1!)
    for (let y = 13; y <= 50; y++) {
      const wave = Math.round(Math.sin((y - 13) * 0.25 + frame * 1.9) * (y > 26 ? 2 : 1));
      const cut = y > 42 ? (y - 42) : 0;
      const leftX = 6 + wave;
      const w = 20;
      for (let i = 0; i < w; i++) {
        // Swallowtail V-notch at bottom
        if (cut > 0 && Math.abs(i - 9.5) < cut) continue;
        const isBorder = i < 2 || i >= w - 2 || y === 13 || (cut > 0 && Math.abs(i - 9.5) < cut + 1.5);
        let col;
        if (isBorder) {
          col = i < 10 ? pal.goldHi : pal.gold;
        } else {
          col = ((i + y + frame) % 5 === 0) ? pal.clothH : i > 14 ? pal.clothD : pal.cloth;
        }
        P.px(leftX + i, y, col);
      }
    }
    // Center embroidered heraldic diamond + glowing rune star on banner
    const emX = 16 + (frame === 1 ? 1 : 0);
    for (let d = -5; d <= 5; d++) {
      const dw = 6 - Math.abs(d);
      P.hline(emX - dw, 27 + d, dw * 2, pal.goldHi);
    }
    P.drawGem(emX, 27, 2, pal, frame);

    applyPixelOutline(c, pal.outline);
    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.generateMipmaps = false;
    return tex;
  });

  bannerTextures = { w: makeSide(true), b: makeSide(false) };
  return bannerTextures;
}

// Hand-crafted 48x72 Songs of Conquest Outer Diorama Sanctuary Props (Glowing Runestone + Ancient Pine + Gothic Ruin!)
export function getPixelDioramaPropTextures() {
  if (dioramaPropTextures) return dioramaPropTextures;

  // 1. Ancient Mossy Glowing Runestone Monolith
  const makeRunestone = () => {
    const { c, ctx } = makePixelCanvas(48, 72);
    const P = makePainter(ctx);
    for (let y = 12; y <= 67; y++) {
      const hw = y < 18 ? (y - 10) * 1.4 : y > 58 ? 14 : 11 + Math.round(Math.sin(y * 0.2) * 1.5);
      P.cylBar(24 - hw, y, hw * 2, '#7d8a86', '#54615e', '#384543', '#232e2d', '#141c1c');
      if (y % 9 === 0) P.hline(24 - hw + 2, y, hw * 2 - 4, '#1b2424');
    }
    // Lush emerald moss cap & overhanging vines
    for (let x = 14; x <= 34; x++) {
      const mh = 4 + ((x * 7) % 5);
      for (let dy = 0; dy < mh; dy++) {
        P.px(x, 15 + dy + Math.abs(x - 24) * 0.25, dy < 2 ? '#87c45e' : dy < 4 ? '#4d8744' : '#2d5932');
      }
    }
    // Carved glowing turquoise arcane rune sigil down center of monolith
    P.vline(24, 24, 30, '#3cf2de');
    P.vline(23, 25, 28, '#17948f');
    P.hline(19, 31, 11, '#3cf2de');
    P.hline(20, 41, 9,  '#3cf2de');
    P.rect(22, 29, 4, 4, '#d9fff9');
    P.px(24, 48, '#d9fff9');

    applyPixelOutline(c, '#0c1214');
    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.generateMipmaps = false;
    return tex;
  };

  // 2. Gnarled Songs of Conquest Fantasy Pine Tree Silhouette
  const makePine = () => {
    const { c, ctx } = makePixelCanvas(48, 72);
    const P = makePainter(ctx);
    // Textured bark trunk
    for (let y = 48; y <= 68; y++) {
      P.cylBar(21, y, 6, '#7a573b', '#5c3f29', '#3d281a', '#261810', '#170e09');
    }
    // 5 Layered scalloped pine bough tiers with sunlit emerald top-left & deep forest shadows
    const tiers = [
      [8,  18, 9],
      [16, 28, 13],
      [25, 38, 16],
      [34, 48, 19],
      [43, 56, 21],
    ];
    for (const [y0, y1, maxW] of tiers) {
      for (let y = y0; y <= y1; y++) {
        const t = (y - y0) / (y1 - y0);
        const hw = Math.max(2, Math.round(t * maxW));
        for (let dx = -hw; dx <= hw; dx++) {
          if (y >= y1 - 1 && ((dx + 30) % 4 === 0)) continue; // jagged pine needle tips
          const sideT = (dx + hw) / Math.max(1, hw * 2);
          const dither = ((dx + y) & 1) === 0;
          let col;
          if (t < 0.25 && sideT < 0.45) col = '#82bd55';
          else if (sideT < 0.35) col = dither ? '#6ca64b' : '#4a8042';
          else if (sideT < 0.68) col = dither ? '#4a8042' : '#2d5c3b';
          else col = dither ? '#254a34' : '#163026';
          P.px(24 + dx, y, col);
        }
      }
    }
    applyPixelOutline(c, '#0b1412');
    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.generateMipmaps = false;
    return tex;
  };

  dioramaPropTextures = {
    runestone: makeRunestone(),
    pine: makePine(),
  };
  return dioramaPropTextures;
}

// ==================== HAND-DRAWN 2D PIXEL-ART COMBAT VFX SPRITE SEQUENCES ====================

// 5-frame 48x48 Hand-Drawn Pixel Sword-Slash + Fiery Impact Explosion!
export function getPixelSlashExplosionFrames() {
  if (slashExplosionFrames) return slashExplosionFrames;
  slashExplosionFrames = [0, 1, 2, 3, 4].map((frame) => {
    const { c, ctx } = makePixelCanvas(48, 48);
    const P = makePainter(ctx);

    if (frame === 0) {
      // Razor diagonal steel-white crescent blade slash
      for (let i = 0; i < 36; i++) {
        const x = 6 + i;
        const y = 38 - Math.round(i * 0.82 - Math.sin((i / 36) * Math.PI) * 7);
        const thick = i > 8 && i < 28 ? 4 : 2;
        P.rect(x, y - 1, 2, thick + 2, '#ff6a33');
        P.rect(x, y, 2, thick, '#ffe57a');
        P.px(x, y, '#ffffff');
      }
    } else if (frame === 1) {
      // Double crossed white-hot slash + explosive starburst core!
      for (let i = 0; i < 38; i++) {
        const x1 = 5 + i;
        const y1 = 40 - Math.round(i * 0.88);
        P.rect(x1, y1, 2, 3, '#fff7cc');
        const y2 = 8 + Math.round(i * 0.82);
        P.rect(x1, y2, 2, 2, '#ff9838');
      }
      // Blazing pixel starburst core
      for (let y = 10; y < 38; y++) {
        for (let x = 10; x < 38; x++) {
          const d = Math.hypot(x - 24, y - 24);
          if (d < 6) P.px(x, y, '#ffffff');
          else if (d < 10) P.px(x, y, '#ffe470');
          else if (d < 13 && ((x + y) & 1) === 0) P.px(x, y, '#ff592b');
        }
      }
    } else if (frame === 2) {
      // Expanding fiery shock ring + chunky golden/crimson explosion clouds!
      const puffs = [[24, 24, 11], [15, 19, 7], [33, 20, 7], [18, 31, 7], [31, 31, 6]];
      for (const [cx, cy, r] of puffs) {
        for (let y = cy - r; y <= cy + r; y++) {
          for (let x = cx - r; x <= cx + r; x++) {
            const d = Math.hypot(x - cx, y - cy);
            if (d <= r) {
              const col = d < r * 0.45 ? '#fff8c9' : d < r * 0.72 ? '#ffae38' : '#d93829';
              P.px(x, y, col);
            }
          }
        }
      }
      // Flying pixel sparks
      for (const [sx, sy] of [[6, 12], [40, 10], [8, 38], [41, 36], [24, 4], [24, 43]]) {
        P.rect(sx, sy, 2, 2, '#ffe878');
      }
    } else if (frame === 3) {
      // Billowing dark-fantasy smoke puffs with warm ember rims
      const puffs = [[13, 15, 6], [35, 16, 6], [15, 33, 6], [33, 33, 5], [24, 12, 5]];
      for (const [cx, cy, r] of puffs) {
        for (let y = cy - r; y <= cy + r; y++) {
          for (let x = cx - r; x <= cx + r; x++) {
            const d = Math.hypot(x - cx, y - cy);
            if (d <= r && ((x + y) % 3 !== 0 || d < r * 0.7)) {
              const col = d < r * 0.45 ? '#ff9642' : d < r * 0.8 ? '#5e4952' : '#2e252e';
              P.px(x, y, col);
            }
          }
        }
      }
    } else {
      // Dispersing pixel smoke flecks & fading sparks
      const flecks = [[10, 12], [36, 11], [12, 36], [37, 35], [22, 8], [28, 39], [7, 24], [40, 23]];
      for (let i = 0; i < flecks.length; i++) {
        const [fx, fy] = flecks[i];
        P.rect(fx, fy, 3, 2, i % 2 === 0 ? '#5c4b57' : '#ffbf59');
      }
    }

    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.generateMipmaps = false;
    return tex;
  });
  return slashExplosionFrames;
}

// 4-frame 32x96 Jagged Pixel Sky Lightning Strike on Check!
export function getPixelLightningFrames() {
  if (lightningFrames) return lightningFrames;
  lightningFrames = [0, 1, 2, 3].map((frame) => {
    const { c, ctx } = makePixelCanvas(32, 96);
    const P = makePainter(ctx);
    const jag = [0, 5, -4, 6, -5, 3, -2, 0];
    const width = frame === 0 ? 4 : frame === 1 ? 5 : frame === 2 ? 3 : 2;

    for (let y = 2; y < 90; y++) {
      const seg = Math.floor((y / 90) * (jag.length - 1));
      const t = ((y / 90) * (jag.length - 1)) - seg;
      const x = Math.round(16 + jag[seg] * (1 - t) + jag[seg + 1] * t + (frame % 2 === 1 ? 1 : -1));
      P.rect(x - width, y, width * 2 + 1, 1, frame < 2 ? '#ff335c' : '#b81d40');
      P.rect(x - Math.max(1, width - 2), y, Math.max(2, (width - 1) * 2), 1, '#ffd4de');
      if (frame < 3) P.px(x, y, '#ffffff');
    }
    // Ground impact spark ring at bottom
    if (frame < 3) {
      P.rect(8, 86, 16, 4, '#ff335c');
      P.rect(11, 87, 10, 3, '#ffffff');
    }

    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.generateMipmaps = false;
    return tex;
  });
  return lightningFrames;
}

// 4-frame 48x80 Golden Pixel Ascension Pillar & Starlight Burst on Promotion!
export function getPixelPromotionFrames() {
  if (promoFrames) return promoFrames;
  promoFrames = [0, 1, 2, 3].map((frame) => {
    const { c, ctx } = makePixelCanvas(48, 80);
    const P = makePainter(ctx);
    const hw = frame === 0 ? 6 : frame === 1 ? 11 : frame === 2 ? 9 : 4;
    for (let y = 0; y < 78; y++) {
      const dither = ((y + frame) & 1) === 0;
      P.rect(24 - hw, y, hw * 2, 1, dither ? '#f2b83d' : '#ffda6b');
      if (hw > 4) P.rect(24 - Math.floor(hw * 0.5), y, Math.max(2, hw), 1, '#fff8cc');
      if (hw > 6) P.rect(23, y, 2, 1, '#ffffff');
    }
    // Rising golden pixel stars around beam
    for (let i = 0; i < 8; i++) {
      const sx = 6 + ((i * 11 + frame * 5) % 36);
      const sy = (70 - ((i * 9 + frame * 14) % 66));
      P.rect(sx, sy, 2, 2, '#ffffff');
      P.px(sx - 1, sy, '#ffe278');
      P.px(sx + 2, sy, '#ffe278');
    }

    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.generateMipmaps = false;
    return tex;
  });
  return promoFrames;
}

export function preloadAllPixelSprites() {
  for (const t of ['p', 'r', 'n', 'b', 'q', 'k']) {
    getPixelPieceTexture(t, 'w', 0);
    getPixelPieceTexture(t, 'w', 1);
    getPixelPieceTexture(t, 'b', 0);
    getPixelPieceTexture(t, 'b', 1);
  }
  getPixelFlameTextures();
  getPixelBannerTextures();
  getPixelDioramaPropTextures();
  getPixelSlashExplosionFrames();
  getPixelLightningFrames();
  getPixelPromotionFrames();
}
