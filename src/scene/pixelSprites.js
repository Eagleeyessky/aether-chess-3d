import * as THREE from 'three';

// CROWNBREAKER v2.4 — Lively Asymmetrical Historical 64x88 HD-2D Pixel-Art Sprite Engine!
// WHITE (Western European Kingdom):
//   Pawn: Western Infantry Soldier | Rook: European Stone Fortress Tower
//   Knight: Mounted Western Knight | Bishop: Western Priest / Cleric
//   Queen: Western European Queen  | King: Western Sovereign King
// BLACK (Ottoman / Steppe / Corsair Empire):
//   Pawn: Corsair Pirate           | Rook: Scythed Armored War Chariot
//   Knight: Steppe Cossack         | Bishop: Hooded Dark Inquisitor
//   Queen: Steppe Empress Khatun   | King: Ottoman Sultan (Kavuk & Kilij)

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

// Rich, lively painterly palettes (zero blown-out white glare — warm ivory, steel, royal cobalt vs obsidian, crimson, gold!)
const PALETTES = {
  w: {
    spec:   '#fffdf5',
    hi:     '#ede1c8', // warm parchment ivory (never blinding white!)
    midHi:  '#d4c3a3',
    mid:    '#b09f82',
    shade:  '#7a6e60',
    deep:   '#464147',
    clothH: '#5d96eb', // lively royal cobalt
    cloth:  '#2e5cb0',
    clothD: '#1a366e',
    goldS:  '#fff2a6',
    goldHi: '#f0be46',
    gold:   '#c28624',
    goldD:  '#754a14',
    steelH: '#e6f0fa',
    steel:  '#9eb2c9',
    steelD: '#586880',
    skinH:  '#f7cfb0',
    skin:   '#dfa883',
    skinD:  '#a87354',
    woodH:  '#b8824d',
    wood:   '#855730',
    woodD:  '#523319',
    furH:   '#f2e8d5',
    fur:    '#cbbba2',
    furD:   '#8a7c69',
    gemHi:  '#d6fffb',
    gem:    '#32e0cf',
    gemD:   '#14827e',
    moss:   '#5b9448',
    mossH:  '#89c462',
    outline:'#11131d',
  },
  b: {
    spec:   '#e6eeff',
    hi:     '#7c89ab',
    midHi:  '#545e78',
    mid:    '#363d52',
    shade:  '#202433',
    deep:   '#10121c',
    clothH: '#eb4d68', // vibrant imperial crimson
    cloth:  '#ad1f3c',
    clothD: '#611024',
    goldS:  '#ffe69e',
    goldHi: '#eba242',
    gold:   '#b56a24',
    goldD:  '#633312',
    steelH: '#e0ebff',
    steel:  '#8694b0',
    steelD: '#444d63',
    skinH:  '#e8ba96',
    skin:   '#c48e68',
    skinD:  '#8a5a3c',
    woodH:  '#9c683c',
    wood:   '#6b4222',
    woodD:  '#3d2412',
    furH:   '#6e5242',
    fur:    '#4a342a',
    furD:   '#291c17',
    gemHi:  '#ffe0ea',
    gem:    '#ff3d68',
    gemD:   '#9e1637',
    moss:   '#38785e',
    mossH:  '#59b58b',
    outline:'#070910',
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

  const cylBar = (x, y, w, hi, midHi, mid, shade, deep) => {
    const ix = Math.floor(x);
    const iy = Math.floor(y);
    const iw = Math.floor(w);
    if (iw <= 0) return;
    for (let i = 0; i < iw; i++) {
      const t = iw > 1 ? i / (iw - 1) : 0.5;
      const dither = ((ix + i + iy) & 1) === 0;
      let col;
      if (t < 0.16) col = hi;
      else if (t < 0.28) col = dither ? hi : midHi;
      else if (t < 0.48) col = midHi;
      else if (t < 0.60) col = dither ? midHi : mid;
      else if (t < 0.78) col = mid;
      else if (t < 0.88) col = dither ? mid : shade;
      else if (t < 0.95) col = shade;
      else col = deep;
      ctx.fillStyle = col;
      ctx.fillRect(ix + i, iy, 1, 1);
    }
  };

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

  const drawGem = (cx, cy, r, pal, frame = 0) => {
    rect(cx - r, cy - r, r * 2 + 1, r * 2 + 1, pal.gemD);
    if (r >= 1) rect(cx - r + 1, cy - r + 1, Math.max(1, r * 2 - 1), Math.max(1, r * 2 - 1), pal.gem);
    px(cx - Math.max(0, r - 1), cy - Math.max(0, r - 1), pal.gemHi);
    if (frame === 1) {
      px(cx, cy - r - 1, pal.spec);
      px(cx - r - 1, cy, pal.gemHi);
      px(cx + r + 1, cy, pal.gemHi);
    }
  };

  const drawFace = (cx, yTop, pal, { beard = false, mustache = false, eyePatch = false } = {}) => {
    rect(cx - 5, yTop, 10, 9, pal.skin);
    rect(cx - 5, yTop, 3, 8, pal.skinH);
    rect(cx + 3, yTop, 2, 9, pal.skinD);
    // Expressive eyes
    px(cx - 2, yTop + 3, '#17151c');
    px(cx + 2, yTop + 3, '#17151c');
    if (eyePatch) {
      rect(cx + 1, yTop + 2, 3, 3, '#111118');
      hline(cx - 5, yTop + 2, 10, '#181822');
    }
    if (mustache) {
      rect(cx - 4, yTop + 6, 8, 2, pal.furD);
      px(cx - 5, yTop + 7, pal.fur);
      px(cx + 4, yTop + 7, pal.fur);
    }
    if (beard) {
      rect(cx - 5, yTop + 6, 10, 4, pal.fur);
      rect(cx - 3, yTop + 9, 6, 3, pal.furD);
      hline(cx - 2, yTop + 6, 4, pal.furH);
    }
  };

  return { px, rect, hline, vline, cylBar, clothBar, drawGem, drawFace };
}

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

function drawPlinth(P, pal, cx, baseY, halfW) {
  P.cylBar(cx - halfW,     baseY,     halfW * 2,     pal.mid, pal.shade, pal.shade, pal.deep, pal.deep);
  P.cylBar(cx - halfW,     baseY - 1, halfW * 2,     pal.hi,  pal.midHi, pal.mid,   pal.shade, pal.deep);
  P.cylBar(cx - halfW + 1, baseY - 2, halfW * 2 - 2, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - halfW + 2, baseY - 3, halfW * 2 - 4, pal.hi,  pal.midHi, pal.mid,   pal.shade, pal.deep);
  P.cylBar(cx - halfW + 4, baseY - 4, halfW * 2 - 8, pal.midHi, pal.mid, pal.shade, pal.deep,  pal.deep);
}

// ==================== 1A. WHITE PAWN: WESTERN EUROPEAN INFANTRY SOLDIER ====================
function drawWhitePawn(P, pal, frame) {
  const cx = 31;
  drawPlinth(P, pal, cx, 84, 16);

  // Armored boots & royal cobalt gambeson tunic
  for (let y = 66; y <= 79; y++) {
    const hw = 10 + Math.floor((y - 66) * 0.25);
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.3);
  }
  P.cylBar(cx - 11, 64, 22, pal.woodH, pal.wood, pal.wood, pal.woodD, pal.deep); // leather belt
  P.rect(cx - 2, 63, 4, 4, pal.goldHi);

  // Steel cuirass breastplate & pauldrons
  for (let y = 47; y <= 63; y++) {
    P.cylBar(cx - 10, y, 20, pal.steelH, pal.steel, pal.steel, pal.steelD, pal.deep);
  }
  P.cylBar(cx - 14, 48, 6, pal.steelH, pal.steel, pal.steelD, pal.deep, pal.deep);
  P.cylBar(cx + 8,  48, 6, pal.steel, pal.steelD, pal.steelD, pal.deep, pal.deep);

  // Soldier face under Kettle Helmet!
  P.drawFace(cx, 37, pal, { beard: true });

  // Wide-brimmed European Kettle / Morion Infantry Helmet
  for (let y = 26; y <= 34; y++) {
    const hw = 6 + Math.min(5, y - 26);
    P.cylBar(cx - hw, y, hw * 2, pal.steelH, pal.steel, pal.steel, pal.steelD, pal.deep);
  }
  // Wide sloped kettle brim!
  P.cylBar(cx - 16, 35, 32, pal.steelH, pal.steelH, pal.steel, pal.steelD, pal.deep);
  P.cylBar(cx - 17, 36, 34, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - 2, 22, 4, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep); // crest comb

  // Heater Shield with bold gold cross (left side)
  for (let y = 51; y <= 73; y++) {
    const hw = y < 63 ? 9 : Math.max(2, 9 - Math.floor((y - 62) * 0.85));
    P.clothBar(cx - 11 - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0);
    P.px(cx - 11 - hw, y, pal.goldHi);
    P.px(cx - 12 + hw, y, pal.goldD);
  }
  P.rect(cx - 13, 53, 3, 17, pal.goldHi);
  P.rect(cx - 18, 58, 13, 3, pal.goldHi);
  P.px(cx - 12, 59, pal.spec);

  // Upright Halberd Polearm (right side, blade glints on frame 1!)
  const hx = cx + 16;
  P.vline(hx,     16, 65, pal.woodH);
  P.vline(hx + 1, 16, 65, pal.woodD);
  P.rect(hx - 1, 12, 4, 14, frame ? pal.spec : pal.steelH); // spear spike
  for (let y = 20; y <= 34; y++) {
    const bw = 7 - Math.floor(Math.abs(y - 27) * 0.65);
    P.rect(hx + 2, y, bw, 1, y < 27 ? pal.steelH : pal.steel);
    P.px(hx + 2 + bw, y, frame ? pal.spec : pal.steelH);
  }
  P.rect(hx - 5, 25, 5, 3, pal.steelD); // rear fluke
}

// ==================== 1B. BLACK PAWN: CORSAIR PIRATE (Tricorne, Sash & Cutlass!) ====================
function drawBlackPawn(P, pal, frame) {
  const cx = 31;
  drawPlinth(P, pal, cx, 84, 16);

  // Pirate boots & dark flared corsair coat
  for (let y = 64; y <= 79; y++) {
    const hw = 10 + Math.floor((y - 64) * 0.28);
    P.cylBar(cx - hw, y, hw * 2, pal.midHi, pal.mid, pal.shade, pal.deep, pal.deep);
  }
  // Vivid crimson waist sash + hanging sash tail + gold buckle!
  for (let y = 59; y <= 64; y++) {
    P.clothBar(cx - 11, y, 22, pal.clothH, pal.cloth, pal.clothD, 0.5);
  }
  P.rect(cx - 12, 64, 5, 11, pal.cloth);
  P.rect(cx - 11, 64, 2, 10, pal.clothH);
  P.rect(cx - 3, 60, 6, 4, pal.goldHi);

  // Open corsair vest over white/tan shirt
  for (let y = 47; y <= 59; y++) {
    P.cylBar(cx - 10, y, 20, pal.midHi, pal.mid, pal.shade, pal.deep, pal.deep);
    P.rect(cx - 4, y, 8, 1, y % 2 === 0 ? '#d9cbb2' : '#baa88c'); // open pirate shirt!
  }

  // Expressive Pirate Face with Eye-Patch & Red Bandana!
  P.drawFace(cx, 37, pal, { beard: true, eyePatch: true });
  P.hline(cx - 7, 36, 14, pal.clothH);
  P.hline(cx - 7, 37, 14, pal.cloth);

  // Iconic Wide 3-Cornered Tricorne Pirate Hat + Gold Trim + Skull/Ruby Badge + Waving Feather!
  for (let y = 24; y <= 35; y++) {
    const hw = y < 29 ? 9 + (y - 24) : 17;
    P.cylBar(cx - hw, y, hw * 2, pal.midHi, pal.mid, pal.shade, pal.deep, pal.deep);
  }
  P.hline(cx - 17, 29, 34, pal.goldHi);
  P.hline(cx - 16, 35, 32, pal.gold);
  // White skull emblem on front of tricorne!
  P.rect(cx - 2, 28, 5, 4, '#f2ede0');
  P.px(cx - 1, 30, '#121218');
  P.px(cx + 1, 30, '#121218');
  // Waving crimson pirate feather plume!
  const fs = frame ? 2 : 0;
  P.rect(cx + 12 + fs, 16, 5, 12, pal.clothH);
  P.rect(cx + 14 + fs, 19, 4, 9, pal.cloth);

  // Round Studded Buckler Shield (left)
  for (let y = 52; y <= 68; y++) {
    const dy = y - 60;
    const hw = Math.floor(Math.sqrt(Math.max(0, 64 - dy * dy)));
    P.cylBar(cx - 13 - hw, y, hw * 2, pal.woodH, pal.wood, pal.woodD, pal.deep, pal.deep);
    P.px(cx - 13 - hw, y, pal.goldHi);
    P.px(cx - 14 + hw, y, pal.goldD);
  }
  P.rect(cx - 15, 58, 4, 4, pal.goldS);

  // Raised Gleaming Curved Corsair Cutlass Saber (right!)
  for (let i = 0; i < 26; i++) {
    const bx = cx + 13 + Math.round(Math.sin(i * 0.14) * 5 + i * 0.25);
    const by = 52 - i;
    P.rect(bx, by, 4, 2, i > 18 && frame ? pal.spec : pal.steelH);
    P.px(bx + 3, by, pal.steelD);
  }
  P.rect(cx + 11, 52, 6, 4, pal.goldHi); // brass basket hilt
}

// ==================== 2A. WHITE ROOK: EUROPEAN STONE FORTRESS TOWER ====================
function drawWhiteRook(P, pal, frame) {
  const cx = 32;
  drawPlinth(P, pal, cx, 84, 19);

  // Main Ashlar Stone Tower Keep
  for (let y = 30; y <= 79; y++) {
    const hw = y > 70 ? 15 : 13;
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    if (y % 6 === 0) P.hline(cx - hw + 1, y, hw * 2 - 2, pal.deep);
    else {
      const sh = (Math.floor(y / 6) % 2) * 4;
      for (let bx = cx - hw + 4 + sh; bx < cx + hw - 2; bx += 8) P.px(bx, y, pal.deep);
    }
  }
  // Twin Flanking Corner Turrets with Royal Cobalt Conical Spires!
  for (const sx of [-1, 1]) {
    const tx = cx + sx * 16;
    for (let y = 32; y <= 78; y++) {
      P.cylBar(tx - 4, y, 8, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    }
    for (let y = 18; y <= 31; y++) {
      const hw = Math.max(1, Math.floor((y - 17) * 0.42));
      P.clothBar(tx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0);
    }
    P.px(tx, 16, pal.goldS);
  }
  // Battlement Parapet & 3 Merlons
  P.cylBar(cx - 15, 29, 30, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  for (const mx of [cx - 12, cx - 3, cx + 6]) {
    for (let y = 21; y <= 28; y++) P.cylBar(mx, y, 6, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    P.hline(mx, 21, 6, pal.goldS);
  }
  // Fluttering Royal Blue Pennant Atop Tower!
  P.vline(cx, 5, 21, pal.goldHi);
  const fWave = frame ? 1 : 0;
  P.rect(cx + 1, 6 + fWave, 11, 7, pal.cloth);
  P.hline(cx + 1, 6 + fWave, 10, pal.clothH);
  P.rect(cx + 4, 8 + fWave, 4, 3, pal.goldHi);

  // Recessed Portcullis Archway
  for (let y = 60; y <= 79; y++) {
    const gw = y < 65 ? 3 + (y - 60) : 7;
    P.rect(cx - gw, y, gw * 2, 1, pal.deep);
  }
  for (let gx = cx - 4; gx <= cx + 4; gx += 4) P.vline(gx, 62, 17, pal.steel);
  P.hline(cx - 6, 68, 12, pal.steelD);
  P.hline(cx - 6, 74, 12, pal.steelD);
  // Glowing Arrow Slits
  P.rect(cx - 6, 42, 3, 10, pal.deep); P.rect(cx - 5, 43, 1, 8, pal.gem);
  P.rect(cx + 4, 42, 3, 10, pal.deep); P.rect(cx + 5, 43, 1, 8, pal.gem);
}

// ==================== 2B. BLACK ROOK: SCYTHED ARMORED WAR CHARIOT ====================
function drawBlackRook(P, pal, frame) {
  const cx = 32;
  drawPlinth(P, pal, cx, 84, 21);

  // Twin Massive Spoked Bronze-Rimmed Chariot Wheels (Left & Right!)
  for (const sx of [-1, 1]) {
    const wx = cx + sx * 19;
    const wy = 65;
    for (let dy = -14; dy <= 14; dy++) {
      const dx = Math.floor(Math.sqrt(Math.max(0, 196 - dy * dy)));
      P.rect(wx - 4, wy + dy, 8, 1, Math.abs(dy) > 10 ? pal.goldHi : pal.woodD);
      P.px(wx - 4, wy + dy, pal.goldS);
      P.px(wx + 3, wy + dy, pal.goldD);
      if (dx > 0 && dy % 5 === 0) P.hline(wx - 3, wy + dy, 6, pal.goldHi);
    }
    // Protruding Steel Axle Scythe Blade!
    const scx = sx < 0 ? wx - 10 : wx + 4;
    P.rect(scx, wy - 2, 7, 4, frame ? pal.spec : pal.steelH);
    P.hline(scx, wy + 1, 7, pal.steelD);
  }

  // Heavy Bronze Axle & Armored Chariot War-Cab Breastwork
  P.cylBar(cx - 17, 63, 34, pal.goldHi, pal.gold, pal.goldD, pal.deep, pal.deep);
  for (let y = 36; y <= 68; y++) {
    const hw = y < 44 ? 14 : y > 60 ? 15 : 13;
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    if (y === 36 || y === 37 || y === 58) P.cylBar(cx - hw, y, hw * 2, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  }
  // Imperial Crimson Draped Shield Apron + Blazing Ruby Emblem!
  for (let y = 40; y <= 63; y++) {
    const hw = y > 56 ? 9 - (y - 56) : 9;
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.2);
  }
  P.drawGem(cx, 49, 3, pal, frame);

  // Armored Charioteer Helm Peering Over Cab Rim!
  P.cylBar(cx - 6, 26, 12, pal.steelH, pal.steel, pal.steelD, pal.deep, pal.deep);
  P.hline(cx - 4, 31, 8, pal.gem);
  P.rect(cx - 1, 21, 3, 6, pal.goldHi);

  // Twin Tall Fluttering Crimson War-Standard Lances Rising Behind Cab!
  for (const sx of [-1, 1]) {
    const lx = cx + sx * 13;
    P.vline(lx, 7, 32, pal.goldHi);
    P.rect(lx - 1, 4, 3, 5, pal.steelH);
    const fw = frame ? 1 : 0;
    const fx = sx < 0 ? lx - 9 + fw : lx + 1 + fw;
    P.rect(fx, 11, 8, 13, pal.cloth);
    P.hline(fx, 11, 8, pal.clothH);
    P.hline(fx, 23, 8, pal.goldHi);
  }
}

// ==================== 3A. WHITE KNIGHT: WESTERN MOUNTED KNIGHT (MAN ON HORSE!) ====================
function drawWhiteKnight(P, pal, frame) {
  const cx = 31;
  drawPlinth(P, pal, cx, 84, 19);

  // Proud Armored Ivory Warhorse (4 legs, arched neck, royal blue barding!)
  // Rear & front legs
  P.rect(cx - 14, 65, 5, 14, pal.mid); P.vline(cx - 14, 65, 14, pal.hi);
  P.rect(cx - 7,  67, 4, 12, pal.shade);
  P.rect(cx + 6,  65, 5, 14, pal.mid); P.vline(cx + 6, 65, 14, pal.hi);
  P.rect(cx + 12, 62 - (frame ? 2 : 0), 4, 13, pal.hi); // prancing foreleg!

  // Horse torso draped in Royal Cobalt & Gold Caparison!
  for (let y = 50; y <= 68; y++) {
    const hw = y < 56 ? 15 : 16;
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.4);
  }
  P.hline(cx - 16, 67, 32, pal.goldHi);
  P.hline(cx - 16, 68, 32, pal.goldD);

  // Horse arched neck & steel-armored chamfron head (facing right!)
  for (let y = 36; y <= 52; y++) {
    P.cylBar(cx + 7, y, 10, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }
  P.cylBar(cx + 11, 32, 12, pal.steelH, pal.steel, pal.steelD, pal.deep, pal.deep); // armored horse head
  P.rect(cx + 16, 36, 9, 6, pal.midHi); // muzzle
  P.px(cx + 17, 35, pal.gemHi); // horse eye
  P.rect(cx + 10, 28, 3, 5, pal.hi); // horse ear

  // MOUNTED WESTERN KNIGHT RIDER IN SADDLE!
  // Rider steel torso & cobalt cloak
  for (let y = 32; y <= 50; y++) {
    P.cylBar(cx - 8, y, 14, pal.steelH, pal.steel, pal.steel, pal.steelD, pal.deep);
  }
  // Rider heraldic heater shield with gold cross
  for (let y = 38; y <= 55; y++) {
    const hw = y < 48 ? 6 : Math.max(2, 6 - (y - 48));
    P.clothBar(cx - 9 - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0);
  }
  P.rect(cx - 10, 40, 2, 12, pal.goldHi);
  P.rect(cx - 14, 44, 10, 2, pal.goldHi);

  // Rider Visored Greathelm + Flowing Cobalt Plume!
  for (let y = 19; y <= 31; y++) {
    P.cylBar(cx - 6, y, 11, pal.steelH, pal.steel, pal.steelD, pal.deep, pal.deep);
  }
  P.hline(cx - 2, 24, 7, pal.gem); // glowing visor
  P.hline(cx - 6, 19, 11, pal.goldHi); // helm crown
  const pf = frame ? 1 : 0;
  P.rect(cx - 14, 17 + pf, 9, 5, pal.clothH);
  P.rect(cx - 17, 20 + pf, 6, 6, pal.cloth);

  // Tall Couched Tournament Lance with Royal Pennon Flag!
  P.vline(cx + 4, 5, 45, pal.goldHi);
  P.vline(cx + 5, 5, 45, pal.goldD);
  P.rect(cx + 3, 3, 3, 5, pal.spec); // lance point
  P.rect(cx - 6, 8 + pf, 10, 6, pal.clothH);
  P.hline(cx - 6, 12 + pf, 10, pal.goldHi);
}

// ==================== 3B. BLACK KNIGHT: STEPPE COSSACK HORSEMAN ====================
function drawBlackKnight(P, pal, frame) {
  const cx = 31;
  drawPlinth(P, pal, cx, 84, 19);

  // Agile Dark Steppe Steed (charging legs + crimson saddlecloth!)
  P.rect(cx - 14, 65, 5, 14, pal.shade);
  P.rect(cx - 6,  67, 4, 12, pal.deep);
  P.rect(cx + 7,  64, 5, 15, pal.shade);
  P.rect(cx + 13, 60 - (frame ? 2 : 0), 4, 14, pal.midHi); // galloping foreleg!

  // Dark horse torso + Crimson Steppe Saddlecloth
  for (let y = 51; y <= 66; y++) {
    P.cylBar(cx - 16, y, 31, pal.midHi, pal.mid, pal.shade, pal.deep, pal.deep);
  }
  for (let y = 49; y <= 61; y++) {
    P.clothBar(cx - 10, y, 18, pal.clothH, pal.cloth, pal.clothD, 0.3);
  }
  P.hline(cx - 10, 61, 18, pal.goldHi);

  // Steppe horse arched neck & wild mane (facing right!)
  for (let y = 37; y <= 52; y++) {
    P.cylBar(cx + 8, y, 9, pal.midHi, pal.mid, pal.shade, pal.deep, pal.deep);
  }
  P.cylBar(cx + 12, 33, 11, pal.midHi, pal.mid, pal.shade, pal.deep, pal.deep);
  P.rect(cx + 17, 37, 8, 5, pal.mid);
  P.px(cx + 18, 36, pal.gemHi); // fiery steed eye
  P.rect(cx + 11, 29, 3, 5, pal.midHi); // ear

  // COSSACK HORSEMAN RIDER IN CRIMSON CHOKHA COAT!
  for (let y = 32; y <= 50; y++) {
    P.clothBar(cx - 9, y, 15, pal.clothH, pal.cloth, pal.clothD, 0.2);
  }
  // Gold Cossack chest bandolier cartridge rows!
  for (let bx = cx - 6; bx <= cx + 3; bx += 2) {
    P.vline(bx, 35, 6, pal.goldHi);
  }
  P.hline(cx - 9, 46, 15, pal.gold);

  // Cossack Mustachioed Face!
  P.drawFace(cx - 2, 23, pal, { mustache: true });

  // ICONIC TALL CYLINDRICAL FUR PAPAKHA HAT + DROOPING CRIMSON CROWN!
  for (let y = 11; y <= 23; y++) {
    P.cylBar(cx - 9, y, 14, pal.furH, pal.fur, pal.fur, pal.furD, pal.deep);
    if (y % 2 === 0) P.px(cx - 7 + (y % 5), y, pal.furH); // shaggy fur texture
  }
  const ff = frame ? 1 : 0;
  P.rect(cx - 13, 12 + ff, 6, 8, pal.clothH); // drooping crimson papakha cloth tail!
  P.rect(cx - 14, 16 + ff, 5, 5, pal.cloth);

  // RAISED GLEAMING CURVED SHASHKA SABER HELD HIGH!
  for (let i = 0; i < 24; i++) {
    const sx = cx + 6 + Math.round(i * 0.65 - Math.sin(i * 0.14) * 3);
    const sy = 31 - i;
    P.rect(sx, sy, 3, 2, frame && i > 14 ? pal.spec : pal.steelH);
    P.px(sx + 2, sy + 1, pal.steelD);
  }
  P.rect(cx + 4, 30, 5, 4, pal.goldHi);
}

// ==================== 4A. WHITE BISHOP: WESTERN PRIEST / CLERIC ====================
function drawWhiteBishop(P, pal, frame) {
  const cx = 31;
  drawPlinth(P, pal, cx, 84, 17);

  // Flowing White/Ivory Priestly Alb Vestments
  for (let y = 44; y <= 79; y++) {
    const hw = 10 + Math.floor((y - 44) * 0.17);
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }
  // Royal Cobalt Liturgical Stole Sash down front + Gold Trim & Radiant Cross!
  for (let y = 44; y <= 78; y++) {
    P.clothBar(cx - 5, y, 10, pal.clothH, pal.cloth, pal.clothD, 0);
    P.px(cx - 5, y, pal.goldHi);
    P.px(cx + 4, y, pal.gold);
  }
  P.rect(cx - 1, 50, 3, 12, pal.goldS);
  P.rect(cx - 4, 53, 9, 3, pal.goldS);

  // Sacred Scripture Book held at left
  P.rect(cx - 15, 53, 8, 11, pal.gold);
  P.rect(cx - 14, 54, 6, 9, pal.cloth);
  P.rect(cx - 12, 56, 2, 5, pal.goldS);

  // Serene Priest Face
  P.drawFace(cx, 34, pal, {});

  // ICONIC TALL CLEFT PAPAL / EPISCOPAL MITRE!
  P.cylBar(cx - 9, 32, 18, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  for (let y = 13; y <= 31; y++) {
    const hw = Math.max(1, Math.min(9, Math.floor((y - 11) * 0.55)));
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }
  P.vline(cx, 15, 17, pal.goldHi); // golden vertical mitre orphrey
  P.hline(cx - 4, 22, 9, pal.goldHi);
  P.drawGem(cx, 22, 1, pal, frame);

  // Grand Golden Shepherd's Pastoral Crozier Staff (curved spiral hook on right!)
  const sx = cx + 16;
  P.vline(sx,     18, 62, pal.goldHi);
  P.vline(sx + 1, 18, 62, pal.goldD);
  // Spiral shepherd crook top
  P.rect(sx - 4, 9, 10, 3, pal.goldS);
  P.rect(sx + 4, 11, 3, 7, pal.goldHi);
  P.rect(sx - 5, 11, 3, 6, pal.goldHi);
  P.rect(sx - 3, 15, 6, 3, pal.gold);
  P.drawGem(sx, 13, 1, pal, frame);
}

// ==================== 4B. BLACK BISHOP: HOODED DARK INQUISITOR ====================
function drawBlackBishop(P, pal, frame) {
  const cx = 31;
  drawPlinth(P, pal, cx, 84, 17);

  // Tall Sweeping Dark Inquisitor Robe + Crimson Mantle Lining
  for (let y = 42; y <= 79; y++) {
    const hw = 10 + Math.floor((y - 42) * 0.18);
    P.cylBar(cx - hw, y, hw * 2, pal.midHi, pal.mid, pal.shade, pal.deep, pal.deep);
    if (y > 46) {
      P.rect(cx - 4, y, 8, 1, y % 2 === 0 ? pal.cloth : pal.clothD);
    }
  }
  // Austere Iron/Gold Inquisitor Cross on Chest
  P.rect(cx - 1, 49, 3, 14, pal.goldHi);
  P.rect(cx - 6, 53, 13, 3, pal.goldHi);

  // High Upturned Crimson Inquisitor Collar + Deep Pointed Hooded Cowl!
  for (let y = 33; y <= 44; y++) {
    const hw = 11 + Math.floor((44 - y) * 0.3);
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0);
  }
  // Shadowed Face Inside Hood with Twin Piercing Glowing Crimson Eyes!
  P.rect(cx - 6, 29, 12, 11, '#08080e');
  P.rect(cx - 4, 33, 3, 2, frame ? pal.spec : pal.gem);
  P.rect(cx + 2, 33, 3, 2, frame ? pal.spec : pal.gem);

  // Towering Pointed Hooded Inquisitor Cowl
  for (let y = 11; y <= 31; y++) {
    const hw = Math.max(1, Math.min(11, Math.floor((y - 10) * 0.6)));
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0);
    if (y === 30) P.hline(cx - hw, y, hw * 2, pal.gold);
  }

  // Tall Iron-Spiked Inquisitorial Censer-Staff with Burning Ruby Brazier!
  const sx = cx + 16;
  P.vline(sx,     19, 61, pal.steel);
  P.vline(sx + 1, 19, 61, pal.steelD);
  P.rect(sx - 5, 16, 11, 3, pal.goldHi);
  P.rect(sx - 1, 6,  3, 12, pal.steelH); // iron cross spike
  P.rect(sx - 4, 10, 9, 2,  pal.steelH);
  P.drawGem(sx, 14, 2, pal, frame); // blazing censer ember!
}

// ==================== 5A. WHITE QUEEN: WESTERN EUROPEAN QUEEN ====================
function drawWhiteQueen(P, pal, frame) {
  const cx = 32;
  drawPlinth(P, pal, cx, 84, 18);

  // Sweeping Royal Cobalt Velvet Gown + Ivory/Ermine Center Panel
  for (let y = 48; y <= 79; y++) {
    const hw = 9 + Math.floor((y - 48) * 0.30);
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.3);
    const iw = Math.max(3, Math.floor(hw * 0.42));
    P.cylBar(cx - iw, y, iw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }
  P.cylBar(cx - 10, 48, 20, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep); // golden girdle
  // Royal Ermine Mantle Collar & Sapphire Brooch
  for (let y = 39; y <= 47; y++) {
    P.cylBar(cx - 11, y, 22, pal.furH, pal.fur, pal.fur, pal.furD, pal.deep);
  }
  P.drawGem(cx, 44, 2, pal, frame);

  // Regal Queen Face + Flowing Golden Hair
  P.rect(cx - 8, 27, 16, 13, pal.gold); // golden hair framing face
  P.rect(cx - 8, 28, 3, 12, pal.goldHi);
  P.drawFace(cx, 28, pal, {});

  // Tall Gleaming 5-Point Western Fleur-de-Lis Crown with Pearls!
  P.cylBar(cx - 10, 24, 20, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - 9,  21, 18, pal.goldHi, pal.gold, pal.gold, pal.goldD, pal.deep);
  for (const [ox, h] of [[-9, 8], [-4, 11], [0, 14], [4, 11], [9, 8]]) {
    P.rect(cx + ox - 1, 21 - h, 3, h, pal.goldHi);
    P.px(cx + ox, 20 - h, pal.spec); // pearl tip!
  }
  P.drawGem(cx, 22, 1, pal, frame);

  // Sovereign Scepter (right) & Royal Globus Cruciger Orb (left)
  P.vline(cx + 16, 18, 60, pal.goldHi);
  P.drawGem(cx + 16, 16, 2, pal, frame);
  P.rect(cx - 18, 49, 7, 7, pal.goldHi);
  P.rect(cx - 16, 44, 3, 5, pal.goldS);
  P.hline(cx - 17, 46, 5, pal.goldS);
}

// ==================== 5B. BLACK QUEEN: KHATUN (STEPPE EMPRESS WITH BOQTA HEADDRESS!) ====================
function drawBlackQueen(P, pal, frame) {
  const cx = 32;
  drawPlinth(P, pal, cx, 84, 18);

  // Imperial Fur-Trimmed Crimson Deel Brocade Robe
  for (let y = 44; y <= 79; y++) {
    const hw = 10 + Math.floor((y - 44) * 0.25);
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.4);
    if (y % 6 === 0) P.hline(cx - hw + 3, y, hw * 2 - 6, pal.gold); // brocade gold weave
    // Diagonal steppe deel lapel trim
    const lapX = cx - 4 + Math.floor((y - 44) * 0.2);
    if (lapX < cx + hw - 2) P.rect(lapX, y, 2, 1, pal.goldHi);
  }
  // Broad Jeweled Steppe Belt & Fur Shoulder Mantle
  P.cylBar(cx - 11, 52, 22, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - 13, 41, 26, pal.furH, pal.fur, pal.fur, pal.furD, pal.deep);
  P.drawGem(cx, 46, 2, pal, frame);

  // Regal Khatun Face + Hanging Gold Pearl Ear-Strands
  P.drawFace(cx, 31, pal, {});
  P.vline(cx - 7, 32, 10, pal.goldS);
  P.vline(cx + 6, 32, 10, pal.goldHi);

  // ICONIC TOWERING MONGOL/STEPPE BOQTA (BOGTAG) IMPERIAL HEADDRESS!
  P.cylBar(cx - 8, 28, 16, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  for (let y = 13; y <= 27; y++) {
    const hw = y < 18 ? 9 : 5 + Math.floor((27 - y) * 0.25);
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0);
    P.px(cx - hw, y, pal.goldHi);
    P.px(cx + hw - 1, y, pal.gold);
  }
  // Ornate Winged Gold Boqta Capital + Sweeping Turquoise/Emerald Peacock Plume!
  P.cylBar(cx - 12, 12, 24, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.drawGem(cx, 13, 2, pal, frame);
  const pf = frame ? 2 : 0;
  P.rect(cx - 2 + pf, 4, 5, 8, '#38e8c8');
  P.rect(cx - 1 + pf, 3, 3, 4, '#d9fff8');

  // Curved Imperial Steppe Saber (right)
  for (let i = 0; i < 28; i++) {
    const bx = cx + 15 + Math.round(Math.sin(i * 0.12) * 3);
    const by = 56 - i;
    P.rect(bx, by, 3, 2, frame && i > 18 ? pal.spec : pal.steelH);
  }
  P.rect(cx + 14, 56, 5, 3, pal.goldHi);
}

// ==================== 6A. WHITE KING: WESTERN EUROPEAN KING ====================
function drawWhiteKing(P, pal, frame) {
  const cx = 32;
  drawPlinth(P, pal, cx, 84, 20);

  // Billowing Royal Cobalt Cloak + Ermine Trim + Gilded Armor
  for (let y = 43; y <= 79; y++) {
    const hw = 13 + Math.floor((y - 43) * 0.18);
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.25);
    P.cylBar(cx - 10, y, 20, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }
  // Broad Ermine Shoulder Mantle & Gold Pauldrons
  for (let y = 39; y <= 46; y++) {
    P.cylBar(cx - 16, y, 32, pal.furH, pal.fur, pal.fur, pal.furD, pal.deep);
  }
  P.cylBar(cx - 17, 42, 7, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx + 10, 42, 7, pal.goldHi, pal.gold, pal.goldD, pal.deep, pal.deep);

  // Noble Bearded Western King Face
  P.drawFace(cx, 28, pal, { beard: true });

  // Closed Imperial Golden Crown + Royal Blue Velvet Cap + Orb & Large Cross Pattée!
  P.cylBar(cx - 11, 24, 22, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  for (let y = 17; y <= 23; y++) {
    const hw = y < 20 ? 8 : 10;
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0);
  }
  P.cylBar(cx - 9, 17, 18, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.vline(cx, 16, 9, pal.goldS);
  // Orb & Large Golden Cross Pattée
  P.rect(cx - 3, 13, 6, 4, pal.goldHi);
  P.rect(cx - 2, 3,  4, 10, pal.goldHi);
  P.rect(cx - 6, 6,  12, 4, pal.goldHi);
  P.drawGem(cx, 7, 1, pal, frame);

  // Majestic Planted Two-Handed Broadsword Front & Center!
  P.rect(cx - 3, 50, 6, 28, pal.steel);
  P.vline(cx - 3, 50, 28, pal.steelH);
  P.vline(cx,     52, 24, frame ? pal.spec : pal.gemHi);
  P.cylBar(cx - 10, 47, 20, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep); // crossguard
  P.rect(cx - 2, 41, 4, 6, pal.cloth);
  P.rect(cx - 3, 39, 6, 3, pal.goldS);
}

// ==================== 6B. BLACK KING: OTTOMAN SULTAN (KAVUK TURBAN, KAFTAN & KILIJ!) ====================
function drawBlackKing(P, pal, frame) {
  const cx = 32;
  drawPlinth(P, pal, cx, 84, 20);

  // Wide Imperial Ottoman Crimson Kaftan + Dark Fur Lining + Horizontal Gold Frog-Clasps!
  for (let y = 42; y <= 79; y++) {
    const hw = 13 + Math.floor((y - 42) * 0.19);
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.3);
    // Dark fur central border edging
    P.rect(cx - 15, y, 4, 1, pal.fur);
    P.rect(cx + 11, y, 4, 1, pal.furD);
  }
  // 5 Horizontal Ottoman Gold Frog-Clasp Braid Bars Across Chest!
  for (const fy of [47, 52, 57, 62, 67]) {
    P.cylBar(cx - 8, fy, 16, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  }
  // Fur imperial collar shawl
  for (let y = 38; y <= 44; y++) {
    P.cylBar(cx - 15, y, 30, pal.furH, pal.fur, pal.fur, pal.furD, pal.deep);
  }

  // Proud Bearded Ottoman Sultan Face!
  P.drawFace(cx, 28, pal, { beard: true, mustache: true });

  // MASSIVE ICONIC LAYERED OTTOMAN KAVUK IMPERIAL TURBAN!
  for (let y = 13; y <= 28; y++) {
    const t = Math.abs(y - 20.5) / 8.0;
    const hw = Math.max(7, Math.round(16 * Math.sqrt(Math.max(0.15, 1 - t * t * 0.72))));
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    // Diagonal crossed gold silk turban wraps!
    const w1 = cx - hw + ((y * 2) % Math.max(4, hw * 2 - 4));
    P.rect(w1, y, 4, 1, pal.goldHi);
    if (y === 19 || y === 23) P.hline(cx - hw + 2, y, hw * 2 - 4, pal.clothH);
  }
  // Top crimson taj cap of Kavuk + Golden Crescent + Blazing Sorguç Aigrette & Tall Feather Plume!
  P.rect(cx - 5, 10, 10, 4, pal.clothH);
  P.drawGem(cx, 17, 3, pal, frame);
  // Golden Ottoman Crescent above jewel
  P.rect(cx - 4, 8, 8, 2, pal.goldS);
  P.px(cx - 4, 7, pal.goldS);
  P.px(cx + 3, 7, pal.goldS);
  // Sweeping imperial white/gold Sorguç feather plume!
  const pf = frame ? 2 : 0;
  P.rect(cx - 1 + pf, 2, 4, 8, pal.spec);
  P.rect(cx + 1 + pf, 4, 3, 6, pal.goldS);

  // Gleaming Curved Ottoman Kilij Scimitar on Right Flank!
  for (let i = 0; i < 32; i++) {
    const bx = cx + 14 + Math.round(Math.sin(i * 0.12) * 5);
    const by = 66 - i;
    P.rect(bx, by, 4, 2, frame && i > 20 ? pal.spec : pal.steelH);
    P.px(bx + 3, by, pal.steelD);
  }
  P.rect(cx + 11, 66, 9, 3, pal.goldS); // scimitar crossguard
  P.rect(cx + 14, 69, 3, 6, pal.gold);
}

export function getPixelPieceTexture(type, color, frame = 0) {
  const f = frame ? 1 : 0;
  const key = `px64v2_${type}_${color}_${f}`;
  if (spriteTexCache.has(key)) return spriteTexCache.get(key);

  const { c, ctx } = makePixelCanvas(64, 88);
  const P = makePainter(ctx);
  const isW = color !== 'b';
  const pal = PALETTES[isW ? 'w' : 'b'];

  switch (type) {
    case 'p': isW ? drawWhitePawn(P, pal, f)   : drawBlackPawn(P, pal, f);   break;
    case 'r': isW ? drawWhiteRook(P, pal, f)   : drawBlackRook(P, pal, f);   break;
    case 'n': isW ? drawWhiteKnight(P, pal, f) : drawBlackKnight(P, pal, f); break;
    case 'b': isW ? drawWhiteBishop(P, pal, f) : drawBlackBishop(P, pal, f); break;
    case 'q': isW ? drawWhiteQueen(P, pal, f)  : drawBlackQueen(P, pal, f);  break;
    case 'k': isW ? drawWhiteKing(P, pal, f)   : drawBlackKing(P, pal, f);   break;
    default:  isW ? drawWhitePawn(P, pal, f)   : drawBlackPawn(P, pal, f);   break;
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

  const heightScale = type === 'k' ? 1.22 : type === 'q' ? 1.14 : type === 'b' ? 1.05 : type === 'p' ? 0.92 : 1.04;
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

// ==================== DETAILED PIXEL DIORAMA PROPS ====================

export function getPixelFlameTextures() {
  if (flameTextures) return flameTextures;
  flameTextures = [0, 1, 2, 3].map((frame) => {
    const { c, ctx } = makePixelCanvas(32, 48);
    const P = makePainter(ctx);
    const sway = frame === 0 ? 0 : frame === 1 ? 1 : frame === 2 ? 0 : -1;
    const lift = frame % 2;

    P.cylBar(8,  41, 16, '#8c94a8', '#5c6478', '#393f4f', '#202430', '#11141c');
    P.cylBar(6,  38, 20, '#d9a441', '#a67024', '#6e4516', '#3b240c', '#1c1208');
    P.cylBar(7,  39, 18, '#6c748a', '#484f63', '#2d3240', '#1c1f29', '#11141c');
    P.hline(8, 37, 16, '#e65322');
    P.hline(10, 36, 12, '#ffae33');

    P.rect(8,  29, 16, 8, '#c9381e');
    P.rect(9 + sway,  22, 14, 11, '#e85d22');
    P.rect(11 + sway, 15, 10, 11, '#f78f28');
    P.rect(13 + sway, 9 + lift, 6, 9, '#ffc13b');
    P.rect(14 + sway, 5 + lift, 3, 6, '#ffe57a');
    P.rect(10, 30, 12, 6, '#ffb838');
    P.rect(12 + sway, 23, 8, 9, '#ffe473');
    P.rect(14, 27, 4, 7, '#fffce0');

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

export function getPixelBannerTextures() {
  if (bannerTextures) return bannerTextures;
  const makeSide = (isWhite) => [0, 1].map((frame) => {
    const { c, ctx } = makePixelCanvas(32, 64);
    const P = makePainter(ctx);
    const pal = isWhite ? PALETTES.w : PALETTES.b;

    P.vline(15, 4, 58, pal.goldS);
    P.vline(16, 4, 58, pal.gold);
    P.vline(17, 4, 58, pal.goldD);
    P.rect(14, 2, 4, 4, pal.steelH);
    P.px(15, 1, pal.spec);
    P.cylBar(4, 11, 24, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
    P.rect(3, 10, 2, 3, pal.goldS);
    P.rect(27, 10, 2, 3, pal.goldD);

    for (let y = 13; y <= 50; y++) {
      const wave = Math.round(Math.sin((y - 13) * 0.25 + frame * 1.9) * (y > 26 ? 2 : 1));
      const cut = y > 42 ? (y - 42) : 0;
      const leftX = 6 + wave;
      const w = 20;
      for (let i = 0; i < w; i++) {
        if (cut > 0 && Math.abs(i - 9.5) < cut) continue;
        const isBorder = i < 2 || i >= w - 2 || y === 13 || (cut > 0 && Math.abs(i - 9.5) < cut + 1.5);
        let col;
        if (isBorder) col = i < 10 ? pal.goldHi : pal.gold;
        else col = ((i + y + frame) % 5 === 0) ? pal.clothH : i > 14 ? pal.clothD : pal.cloth;
        P.px(leftX + i, y, col);
      }
    }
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

export function getPixelDioramaPropTextures() {
  if (dioramaPropTextures) return dioramaPropTextures;

  const makeRunestone = () => {
    const { c, ctx } = makePixelCanvas(48, 72);
    const P = makePainter(ctx);
    for (let y = 12; y <= 67; y++) {
      const hw = y < 18 ? (y - 10) * 1.4 : y > 58 ? 14 : 11 + Math.round(Math.sin(y * 0.2) * 1.5);
      P.cylBar(24 - hw, y, hw * 2, '#7d8a86', '#54615e', '#384543', '#232e2d', '#141c1c');
      if (y % 9 === 0) P.hline(24 - hw + 2, y, hw * 2 - 4, '#1b2424');
    }
    for (let x = 14; x <= 34; x++) {
      const mh = 4 + ((x * 7) % 5);
      for (let dy = 0; dy < mh; dy++) {
        P.px(x, 15 + dy + Math.abs(x - 24) * 0.25, dy < 2 ? '#87c45e' : dy < 4 ? '#4d8744' : '#2d5932');
      }
    }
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

  const makePine = () => {
    const { c, ctx } = makePixelCanvas(48, 72);
    const P = makePainter(ctx);
    for (let y = 48; y <= 68; y++) {
      P.cylBar(21, y, 6, '#7a573b', '#5c3f29', '#3d281a', '#261810', '#170e09');
    }
    const tiers = [[8, 18, 9], [16, 28, 13], [25, 38, 16], [34, 48, 19], [43, 56, 21]];
    for (const [y0, y1, maxW] of tiers) {
      for (let y = y0; y <= y1; y++) {
        const t = (y - y0) / (y1 - y0);
        const hw = Math.max(2, Math.round(t * maxW));
        for (let dx = -hw; dx <= hw; dx++) {
          if (y >= y1 - 1 && ((dx + 30) % 4 === 0)) continue;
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

  dioramaPropTextures = { runestone: makeRunestone(), pine: makePine() };
  return dioramaPropTextures;
}

// ==================== HAND-DRAWN 2D PIXEL-ART COMBAT VFX ====================

export function getPixelSlashExplosionFrames() {
  if (slashExplosionFrames) return slashExplosionFrames;
  slashExplosionFrames = [0, 1, 2, 3, 4].map((frame) => {
    const { c, ctx } = makePixelCanvas(48, 48);
    const P = makePainter(ctx);

    if (frame === 0) {
      for (let i = 0; i < 36; i++) {
        const x = 6 + i;
        const y = 38 - Math.round(i * 0.82 - Math.sin((i / 36) * Math.PI) * 7);
        const thick = i > 8 && i < 28 ? 4 : 2;
        P.rect(x, y - 1, 2, thick + 2, '#ff6a33');
        P.rect(x, y, 2, thick, '#ffe57a');
        P.px(x, y, '#ffffff');
      }
    } else if (frame === 1) {
      for (let i = 0; i < 38; i++) {
        const x1 = 5 + i;
        P.rect(x1, 40 - Math.round(i * 0.88), 2, 3, '#fff7cc');
        P.rect(x1, 8 + Math.round(i * 0.82), 2, 2, '#ff9838');
      }
      for (let y = 10; y < 38; y++) {
        for (let x = 10; x < 38; x++) {
          const d = Math.hypot(x - 24, y - 24);
          if (d < 6) P.px(x, y, '#ffffff');
          else if (d < 10) P.px(x, y, '#ffe470');
          else if (d < 13 && ((x + y) & 1) === 0) P.px(x, y, '#ff592b');
        }
      }
    } else if (frame === 2) {
      const puffs = [[24, 24, 11], [15, 19, 7], [33, 20, 7], [18, 31, 7], [31, 31, 6]];
      for (const [cx, cy, r] of puffs) {
        for (let y = cy - r; y <= cy + r; y++) {
          for (let x = cx - r; x <= cx + r; x++) {
            const d = Math.hypot(x - cx, y - cy);
            if (d <= r) P.px(x, y, d < r * 0.45 ? '#fff8c9' : d < r * 0.72 ? '#ffae38' : '#d93829');
          }
        }
      }
      for (const [sx, sy] of [[6, 12], [40, 10], [8, 38], [41, 36], [24, 4], [24, 43]]) P.rect(sx, sy, 2, 2, '#ffe878');
    } else if (frame === 3) {
      const puffs = [[13, 15, 6], [35, 16, 6], [15, 33, 6], [33, 33, 5], [24, 12, 5]];
      for (const [cx, cy, r] of puffs) {
        for (let y = cy - r; y <= cy + r; y++) {
          for (let x = cx - r; x <= cx + r; x++) {
            const d = Math.hypot(x - cx, y - cy);
            if (d <= r && ((x + y) % 3 !== 0 || d < r * 0.7)) {
              P.px(x, y, d < r * 0.45 ? '#ff9642' : d < r * 0.8 ? '#5e4952' : '#2e252e');
            }
          }
        }
      }
    } else {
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
