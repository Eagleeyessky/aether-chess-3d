import * as THREE from 'three';

// ChivalryChess v2.6 — Articulated 4-Frame High-Detail Historical 64x88 HD-2D Pixel-Art Sprite Engine!
// Frames 0-1: Crisp idle breathing & glint | Frames 2-3: Active Walking / Running / Galloping / Rolling stride!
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
const spriteFrameMatCache = new Map();
let sharedSpriteGeo = null;
let sharedShadowGeo = null;
let sharedShadowMat = null;
let flameTextures = null;
let bannerTextures = null;
let dioramaPropTextures = null;
let slashExplosionFrames = null;
let lightningFrames = null;
let promoFrames = null;

// Rich, lively painterly Chivalry palettes (White = Agatha Knights Cobalt Blue & Silver-Gold | Black = Mason Order Blood-Crimson & Blackened Iron!)
const PALETTES = {
  w: {
    spec:   '#ffffff',
    hi:     '#e6ecf5', // gleaming Agatha silver-ivory plate (crisp contrast, never washed out!)
    midHi:  '#c8d4e6',
    mid:    '#99aac4',
    shade:  '#63738f',
    deep:   '#343f54',
    clothH: '#3e84f5', // vibrant Agatha Royal Cobalt Blue
    cloth:  '#184fb8',
    clothD: '#0d2c6e',
    goldS:  '#fff3ad',
    goldHi: '#f4c549',
    gold:   '#c98d24',
    goldD:  '#784c12',
    steelH: '#edf4ff',
    steel:  '#a5b8d1',
    steelD: '#566782',
    skinH:  '#f7cfb0',
    skin:   '#dfa883',
    skinD:  '#a87354',
    woodH:  '#b8824d',
    wood:   '#855730',
    woodD:  '#523319',
    furH:   '#f2e8d5',
    fur:    '#cbbba2',
    furD:   '#8a7c69',
    gemHi:  '#d6f4ff',
    gem:    '#38b6ff',
    gemD:   '#105e9c',
    moss:   '#5b9448',
    mossH:  '#89c462',
    outline:'#0d111c',
  },
  b: {
    spec:   '#ffe6e8',
    hi:     '#686e7d', // Mason blackened forged iron
    midHi:  '#464b59',
    mid:    '#2c303b',
    shade:  '#1a1c24',
    deep:   '#0c0d12',
    clothH: '#e62e3a', // ferocious Mason Order Blood-Crimson
    cloth:  '#a8121c',
    clothD: '#5e0810',
    goldS:  '#ffe29e',
    goldHi: '#e8983c',
    gold:   '#b56320',
    goldD:  '#612f0f',
    steelH: '#d8e2f2',
    steel:  '#788296',
    steelD: '#3c4252',
    skinH:  '#e8ba96',
    skin:   '#c48e68',
    skinD:  '#8a5a3c',
    woodH:  '#9c683c',
    wood:   '#6b4222',
    woodD:  '#3d2412',
    furH:   '#5c4236',
    fur:    '#3b2820',
    furD:   '#211511',
    gemHi:  '#ffd6da',
    gem:    '#ff2a3c',
    gemD:   '#940c1a',
    moss:   '#38785e',
    mossH:  '#59b58b',
    outline:'#06070c',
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

function drawStrideBoots(P, pal, cx, baseY, frame, bootCol, bootHi, bootDark) {
  if (frame < 2) {
    // Grounded idle armored/leather boots peeking cleanly atop plinth
    P.rect(cx - 8, baseY - 7, 5, 4, bootCol);
    P.vline(cx - 8, baseY - 7, 4, bootHi);
    P.rect(cx + 3, baseY - 7, 5, 4, bootDark);
    P.vline(cx + 3, baseY - 7, 4, bootCol);
    return;
  }
  const stride = frame === 2 ? -1 : 1;
  // Left boot striding forward/back with raised heel
  const lx = cx - 5 + stride * 6;
  const ly = baseY - (stride < 0 ? 8 : 6);
  P.rect(lx - 3, ly, 6, 5, bootCol);
  P.hline(lx - 3, ly, 6, bootHi);
  P.hline(lx - 3, ly + 4, 6, pal.outline);
  // Right boot counter-striding!
  const rx = cx + 4 - stride * 6;
  const ry = baseY - (stride > 0 ? 8 : 6);
  P.rect(rx - 3, ry, 6, 5, bootDark);
  P.hline(rx - 3, ry, 6, bootCol);
  P.hline(rx - 3, ry + 4, 6, pal.outline);
  // Subtle kicking dust puffs behind trailing boot
  const dx = cx - stride * 12;
  P.rect(dx, baseY - 4, 3, 2, pal.midHi);
  P.px(dx - stride * 2, baseY - 6, pal.hi);
}

// ==================== 1A. WHITE PAWN: WESTERN EUROPEAN INFANTRY SOLDIER ====================
function drawWhitePawn(P, pal, frame) {
  const cx = 31;
  const isMove = frame >= 2;
  const stride = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  const bob = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  drawPlinth(P, pal, cx, 84, 16);
  drawStrideBoots(P, pal, cx, 84, frame, pal.steel, pal.steelH, pal.steelD);

  // Royal cobalt gambeson tunic (lifts cleanly over striding boots!)
  for (let y = 65 + bob; y <= 76 + bob; y++) {
    const hw = 10 + Math.floor((y - (65 + bob)) * 0.24);
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.3 + stride * 0.5);
  }
  P.cylBar(cx - 11, 63 + bob, 22, pal.woodH, pal.wood, pal.wood, pal.woodD, pal.deep); // leather belt
  P.rect(cx - 2, 62 + bob, 4, 4, pal.goldHi);
  P.px(cx - 1, 63 + bob, pal.goldS);

  // Steel cuirass breastplate with vertical ridge & pauldrons
  for (let y = 47 + bob; y <= 62 + bob; y++) {
    P.cylBar(cx - 10, y, 20, pal.steelH, pal.steel, pal.steel, pal.steelD, pal.deep);
    if (y % 4 === 0) P.px(cx - 1, y, pal.spec);
  }
  P.cylBar(cx - 14, 48 + bob, 6, pal.steelH, pal.steel, pal.steelD, pal.deep, pal.deep);
  P.cylBar(cx + 8,  48 + bob, 6, pal.steel, pal.steelD, pal.steelD, pal.deep, pal.deep);
  P.hline(cx - 8, 47 + bob, 16, pal.goldHi); // steel gorget trim

  // Soldier face under Kettle Helmet!
  P.drawFace(cx, 37 + bob, pal, { beard: true });

  // Wide-brimmed European Kettle / Morion Infantry Helmet + brass rivets
  for (let y = 26 + bob; y <= 34 + bob; y++) {
    const hw = 6 + Math.min(5, y - (26 + bob));
    P.cylBar(cx - hw, y, hw * 2, pal.steelH, pal.steel, pal.steel, pal.steelD, pal.deep);
  }
  P.cylBar(cx - 16, 35 + bob, 32, pal.steelH, pal.steelH, pal.steel, pal.steelD, pal.deep);
  P.cylBar(cx - 17, 36 + bob, 34, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.px(cx - 10, 35 + bob, pal.goldS); P.px(cx, 35 + bob, pal.goldS); P.px(cx + 10, 35 + bob, pal.goldS);
  P.cylBar(cx - 2, 22 + bob, 4, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);

  // Heater Shield with bold gold cross (swings slightly in counter-stride!)
  const shY = bob - stride;
  for (let y = 51 + shY; y <= 72 + shY; y++) {
    const hw = y < 62 + shY ? 9 : Math.max(2, 9 - Math.floor((y - (61 + shY)) * 0.85));
    P.clothBar(cx - 11 - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0);
    P.px(cx - 11 - hw, y, pal.goldHi);
    P.px(cx - 12 + hw, y, pal.goldD);
  }
  P.rect(cx - 13, 53 + shY, 3, 16, pal.goldHi);
  P.rect(cx - 18, 58 + shY, 13, 3, pal.goldHi);
  P.px(cx - 12, 59 + shY, pal.spec);

  // Halberd Polearm (tilts forward & pumps while running!)
  const hx = cx + 16 + (isMove ? stride * 2 : 0);
  const hy = bob + (isMove ? -2 + stride : 0);
  P.vline(hx,     16 + hy, 62, pal.woodH);
  P.vline(hx + 1, 16 + hy, 62, pal.woodD);
  P.rect(hx - 1, 12 + hy, 4, 14, (frame === 1 || isMove) ? pal.spec : pal.steelH);
  for (let y = 20 + hy; y <= 34 + hy; y++) {
    const bw = 7 - Math.floor(Math.abs(y - (27 + hy)) * 0.65);
    P.rect(hx + 2, y, bw, 1, y < 27 + hy ? pal.steelH : pal.steel);
    P.px(hx + 2 + bw, y, (frame === 1 || isMove) ? pal.spec : pal.steelH);
  }
  P.rect(hx - 5, 25 + hy, 5, 3, pal.steelD);
  P.rect(hx - 2, 34 + hy, 4, 3, pal.clothH); // crimson/blue halberd tassel
}

// ==================== 1B. BLACK PAWN: AUTHENTIC CORSAIR PIRATE (Swept Tricorne, Skull, Hoop, Flintlock & Cutlass!) ====================
function drawBlackPawn(P, pal, frame) {
  const cx = 31;
  const isMove = frame >= 2;
  const stride = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  const bob = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  drawPlinth(P, pal, cx, 84, 16);
  drawStrideBoots(P, pal, cx, 84, frame, '#3b2416', '#694328', '#1f120b');

  // Wide-cuffed Pirate Sea-Boots tops & open dark Captain's Frock Coat tails
  for (let y = 63 + bob; y <= 76 + bob; y++) {
    const hw = 10 + Math.floor((y - (63 + bob)) * 0.28);
    P.cylBar(cx - hw, y, hw * 2, pal.midHi, pal.mid, pal.shade, pal.deep, pal.deep);
    // Open front coat split showing dark breeches & crimson coat lining!
    P.rect(cx - 4, y, 8, 1, y < 70 + bob ? pal.clothD : '#181a24');
    P.px(cx - 5, y, pal.gold);
    P.px(cx + 4, y, pal.goldD);
  }

  // Vivid crimson knotted waist sash + twin hanging tails + brass belt buckle!
  for (let y = 58 + bob; y <= 63 + bob; y++) {
    P.clothBar(cx - 11, y, 22, pal.clothH, pal.cloth, pal.clothD, 0.5 + stride * 0.6);
  }
  P.rect(cx - 13 - stride, 62 + bob, 5, 13, pal.cloth);
  P.rect(cx - 12 - stride, 62 + bob, 2, 12, pal.clothH);
  P.rect(cx - 3, 59 + bob, 6, 4, pal.goldHi);
  P.px(cx - 2, 60 + bob, pal.goldS);

  // Open Corsair Coat with Crimson Lapels over Cream Laced Sailor Shirt + Diagonal Leather Baldric!
  for (let y = 46 + bob; y <= 58 + bob; y++) {
    P.cylBar(cx - 10, y, 20, pal.midHi, pal.mid, pal.shade, pal.deep, pal.deep);
    // V-neck cream ruffled sailor shirt
    const vw = Math.max(2, 5 - Math.floor((y - (46 + bob)) * 0.35));
    P.rect(cx - vw, y, vw * 2, 1, y % 2 === 0 ? '#efe3cc' : '#cfbda0');
    // Crimson lapels & gold buttons
    P.rect(cx - vw - 2, y, 2, 1, pal.clothH);
    P.rect(cx + vw, y, 2, 1, pal.cloth);
    if (y === 49 + bob || y === 53 + bob) {
      P.px(cx - 7, y, pal.goldS);
      P.px(cx + 6, y, pal.goldHi);
    }
    // Diagonal leather baldric strap across chest!
    const bx = cx - 8 + Math.floor((y - (46 + bob)) * 1.3);
    if (bx >= cx - 9 && bx <= cx + 7) {
      P.rect(bx, y, 2, 1, pal.woodH);
      if (y === 52 + bob) P.rect(bx, y, 3, 2, pal.goldS);
    }
  }

  // Expressive Pirate Face with Diagonal Eyepatch, Beard, Gold Hoop Earring & Red Bandana!
  P.drawFace(cx, 36 + bob, pal, { beard: true, mustache: true, eyePatch: true });
  // Gleaming Gold Hoop Earring on left ear!
  P.rect(cx - 7, 40 + bob, 2, 3, pal.goldS);
  P.px(cx - 6, 42 + bob, pal.goldHi);
  // Red Bandana & trailing tails
  P.hline(cx - 8, 35 + bob, 16, pal.clothH);
  P.hline(cx - 8, 36 + bob, 16, pal.cloth);
  P.rect(cx - 11 - stride, 37 + bob, 3, 6, pal.cloth);
  P.px(cx - 10 - stride, 37 + bob, pal.clothH);

  // ICONIC SWEPT 3-CORNERED PIRATE TRICORNE HAT + GOLD EDGE + WHITE SKULL & CROSSBONES + CRIMSON PLUME!
  for (let y = 21 + bob; y <= 34 + bob; y++) {
    const t = y - (21 + bob);
    const hw = t < 5 ? 8 + t : t < 10 ? 13 + (t - 5) : 18 - Math.floor((t - 10) * 0.5);
    P.cylBar(cx - hw, y, hw * 2, pal.midHi, pal.mid, pal.shade, pal.deep, pal.deep);
  }
  // Sweeping curved gold tricorne rim piping
  P.hline(cx - 18, 29 + bob, 36, pal.goldHi);
  P.hline(cx - 16, 34 + bob, 32, pal.gold);
  P.hline(cx - 12, 22 + bob, 24, pal.goldD);
  // Crisp White Skull & Crossbones Emblem on Hat Front!
  P.px(cx - 4, 25 + bob, '#f5efe2'); P.px(cx + 4, 25 + bob, '#f5efe2');
  P.px(cx - 4, 31 + bob, '#f5efe2'); P.px(cx + 4, 31 + bob, '#f5efe2');
  P.rect(cx - 3, 25 + bob, 7, 5, '#ffffff');
  P.rect(cx - 2, 30 + bob, 5, 2, '#e6dcc8');
  P.px(cx - 2, 27 + bob, '#0e0e14'); P.px(cx + 2, 27 + bob, '#0e0e14');
  // Dramatic sweeping crimson ostrich plume!
  const fs = (frame === 1 || frame === 3) ? 2 : frame === 2 ? -1 : 0;
  P.rect(cx + 12 + fs, 13 + bob, 6, 13, pal.clothH);
  P.rect(cx + 15 + fs, 15 + bob, 5, 10, pal.cloth);
  P.rect(cx + 17 + fs, 11 + bob, 4, 5, pal.gemHi);

  // LEFT HAND: Aimed Brass-Bound Corsair Flintlock Pistol!
  const py = 50 + bob - stride;
  P.rect(cx - 15, py + 3, 5, 4, pal.cloth); // red cuff
  P.rect(cx - 19, py + 3, 4, 6, pal.woodH); // pistol grip
  P.px(cx - 19, py + 8, pal.goldS);         // brass buttcap
  P.rect(cx - 26, py + 1, 10, 3, pal.steelH); // steel barrel
  P.hline(cx - 26, py + 3, 9, pal.wood);      // wood stock
  P.px(cx - 17, py, pal.goldHi);              // flint hammer
  if (frame === 1 || isMove) P.px(cx - 27, py + 1, pal.goldS); // muzzle glint!

  // RIGHT HAND: Raised Gleaming Curved Corsair Cutlass Saber + Brass Basket Guard!
  const swLift = isMove ? (stride > 0 ? -4 : -2) : 0;
  for (let i = 0; i < 27; i++) {
    const bx = cx + 13 + Math.round(Math.sin(i * 0.14) * 5 + i * (isMove ? 0.34 : 0.25));
    const by = 52 + bob + swLift - i;
    P.rect(bx, by, 4, 2, (i > 17 && (frame === 1 || isMove)) ? pal.spec : pal.steelH);
    P.px(bx + 3, by, pal.steelD);
  }
  P.rect(cx + 10, 51 + bob + swLift, 7, 5, pal.goldHi);
  P.hline(cx + 10, 51 + bob + swLift, 7, pal.goldS);
}

// ==================== 2A. WHITE ROOK: EUROPEAN STONE FORTRESS TOWER ====================
function drawWhiteRook(P, pal, frame) {
  const cx = 32;
  const isMove = frame >= 2;
  const rumble = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  drawPlinth(P, pal, cx, 84, 19);

  // Main Ashlar Stone Tower Keep
  for (let y = 30 + rumble; y <= 79; y++) {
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
    for (let y = 32 + rumble; y <= 78; y++) {
      P.cylBar(tx - 4, y, 8, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    }
    for (let y = 18 + rumble; y <= 31 + rumble; y++) {
      const hw = Math.max(1, Math.floor((y - (17 + rumble)) * 0.42));
      P.clothBar(tx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0);
    }
    P.px(tx, 16 + rumble, pal.goldS);
  }
  // Battlement Parapet, Machicolation Corbels & 3 Merlons
  P.cylBar(cx - 15, 29 + rumble, 30, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  for (let bx = cx - 12; bx <= cx + 10; bx += 4) P.rect(bx, 31 + rumble, 2, 2, pal.shade);
  for (const mx of [cx - 12, cx - 3, cx + 6]) {
    for (let y = 21 + rumble; y <= 28 + rumble; y++) P.cylBar(mx, y, 6, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    P.hline(mx, 21 + rumble, 6, pal.goldS);
  }
  // Fluttering Royal Blue Pennant Atop Tower (snaps briskly while moving!)
  P.vline(cx, 5 + rumble, 21, pal.goldHi);
  const fWave = (frame === 1 || frame === 3) ? 1 : frame === 2 ? -1 : 0;
  P.rect(cx + 1, 6 + rumble + fWave, isMove ? 13 : 11, 7, pal.cloth);
  P.hline(cx + 1, 6 + rumble + fWave, isMove ? 12 : 10, pal.clothH);
  P.rect(cx + 4, 8 + rumble + fWave, 4, 3, pal.goldHi);

  // Recessed Portcullis Archway
  for (let y = 60 + rumble; y <= 79; y++) {
    const gw = y < 65 + rumble ? 3 + (y - (60 + rumble)) : 7;
    P.rect(cx - gw, y, gw * 2, 1, pal.deep);
  }
  for (let gx = cx - 4; gx <= cx + 4; gx += 4) P.vline(gx, 62 + rumble, 17 - rumble, pal.steel);
  P.hline(cx - 6, 68 + rumble, 12, pal.steelD);
  P.hline(cx - 6, 74 + rumble, 12, pal.steelD);
  P.rect(cx - 6, 42 + rumble, 3, 10, pal.deep); P.rect(cx - 5, 43 + rumble, 1, 8, pal.gem);
  P.rect(cx + 4, 42 + rumble, 3, 10, pal.deep); P.rect(cx + 5, 43 + rumble, 1, 8, pal.gem);

  if (isMove) {
    // Seismic march stone dust clouds around base
    P.rect(cx - 21, 79, 4, 3, pal.midHi);
    P.rect(cx + 18, 79, 4, 3, pal.midHi);
    P.px(cx - 22, 77, pal.hi);
    P.px(cx + 21, 77, pal.hi);
  }
}

// ==================== 2B. BLACK ROOK: SCYTHED ARMORED WAR CHARIOT ====================
function drawBlackRook(P, pal, frame) {
  const cx = 32;
  const isMove = frame >= 2;
  const bounce = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  const spokeShift = frame === 2 ? 2 : frame === 3 ? 4 : frame === 1 ? 1 : 0;
  drawPlinth(P, pal, cx, 84, 21);

  // Twin Massive Spoked Bronze-Rimmed Chariot Wheels (spokes visibly roll on frames 2 & 3!)
  for (const sx of [-1, 1]) {
    const wx = cx + sx * 19;
    const wy = 65;
    for (let dy = -14; dy <= 14; dy++) {
      const dx = Math.floor(Math.sqrt(Math.max(0, 196 - dy * dy)));
      P.rect(wx - 4, wy + dy, 8, 1, Math.abs(dy) > 10 ? pal.goldHi : pal.woodD);
      P.px(wx - 4, wy + dy, pal.goldS);
      P.px(wx + 3, wy + dy, pal.goldD);
      if (dx > 0 && ((dy + 20 + spokeShift) % 5 === 0)) P.hline(wx - 3, wy + dy, 6, pal.goldHi);
    }
    const scx = sx < 0 ? wx - 10 : wx + 4;
    P.rect(scx, wy - 2 + (isMove ? bounce : 0), 7, 4, (frame === 1 || isMove) ? pal.spec : pal.steelH);
    P.hline(scx, wy + 1 + (isMove ? bounce : 0), 7, pal.steelD);
  }

  // Heavy Bronze Axle & Armored Chariot War-Cab Breastwork
  P.cylBar(cx - 17, 63 + bounce, 34, pal.goldHi, pal.gold, pal.goldD, pal.deep, pal.deep);
  for (let y = 36 + bounce; y <= 68 + bounce; y++) {
    const hw = y < 44 + bounce ? 14 : y > 60 + bounce ? 15 : 13;
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    if (y === 36 + bounce || y === 37 + bounce || y === 58 + bounce) {
      P.cylBar(cx - hw, y, hw * 2, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
    }
  }
  for (let y = 40 + bounce; y <= 63 + bounce; y++) {
    const hw = y > 56 + bounce ? 9 - (y - (56 + bounce)) : 9;
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.2);
  }
  P.drawGem(cx, 49 + bounce, 3, pal, frame & 1);

  // Armored Charioteer Helm & Shoulders Peering Over Cab Rim!
  P.cylBar(cx - 9, 32 + bounce, 18, pal.clothH, pal.cloth, pal.clothD, pal.deep, pal.deep);
  P.cylBar(cx - 6, 25 + bounce, 12, pal.steelH, pal.steel, pal.steelD, pal.deep, pal.deep);
  P.hline(cx - 4, 30 + bounce, 8, pal.gem);
  P.rect(cx - 1, 20 + bounce, 3, 6, pal.goldHi);

  // Twin Tall Fluttering Crimson War-Standard Lances
  for (const sx of [-1, 1]) {
    const lx = cx + sx * 13;
    P.vline(lx, 7 + bounce, 32, pal.goldHi);
    P.rect(lx - 1, 4 + bounce, 3, 5, pal.steelH);
    const fw = (frame === 1 || frame === 3) ? 2 : frame === 2 ? -1 : 0;
    const fx = sx < 0 ? lx - 9 + fw : lx + 1 + fw;
    P.rect(fx, 11 + bounce, 8, 13, pal.cloth);
    P.hline(fx, 11 + bounce, 8, pal.clothH);
    P.hline(fx, 23 + bounce, 8, pal.goldHi);
  }
  if (isMove) {
    P.rect(cx - 24, 77, 4, 3, pal.midHi);
    P.rect(cx + 21, 77, 4, 3, pal.midHi);
  }
}

// ==================== 3A. WHITE KNIGHT: WESTERN MOUNTED KNIGHT (GALLOPING HORSE!) ====================
function drawWhiteKnight(P, pal, frame) {
  const cx = 31;
  const isMove = frame >= 2;
  const bob = frame === 2 ? -2 : frame === 3 ? 1 : 0;
  drawPlinth(P, pal, cx, 84, 19);

  // Articulated 4 Horse Legs — true extended vs tucked gallop animation on frames 2 & 3!
  if (frame === 2) {
    // Extended full-stretch gallop!
    P.rect(cx - 18, 63, 6, 13, pal.mid); P.vline(cx - 18, 63, 13, pal.hi);
    P.rect(cx - 10, 66, 4, 12, pal.shade);
    P.rect(cx + 9,  62, 5, 13, pal.mid); P.vline(cx + 9, 62, 13, pal.hi);
    P.rect(cx + 15, 58, 5, 12, pal.hi);
    P.rect(cx - 21, 76, 4, 2, pal.midHi); // hoof dust
  } else if (frame === 3) {
    // Gathered mid-stride tuck!
    P.rect(cx - 11, 65, 5, 13, pal.mid); P.vline(cx - 11, 65, 13, pal.hi);
    P.rect(cx - 4,  67, 4, 12, pal.shade);
    P.rect(cx + 3,  65, 5, 13, pal.mid); P.vline(cx + 3, 65, 13, pal.hi);
    P.rect(cx + 9,  64, 4, 12, pal.hi);
  } else {
    P.rect(cx - 14, 65, 5, 14, pal.mid); P.vline(cx - 14, 65, 14, pal.hi);
    P.rect(cx - 7,  67, 4, 12, pal.shade);
    P.rect(cx + 6,  65, 5, 14, pal.mid); P.vline(cx + 6, 65, 14, pal.hi);
    P.rect(cx + 12, 62 - (frame ? 2 : 0), 4, 13, pal.hi);
  }

  // Horse torso draped in Royal Cobalt & Gold Caparison + stirrup detail!
  for (let y = 50 + bob; y <= 68 + bob; y++) {
    const hw = y < 56 + bob ? 15 : 16;
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.4);
  }
  P.hline(cx - 16, 67 + bob, 32, pal.goldHi);
  P.hline(cx - 16, 68 + bob, 32, pal.goldD);
  P.rect(cx - 3, 60 + bob, 4, 4, pal.goldS); // stirrup

  // Horse arched neck & steel-armored chamfron head + golden bridle!
  const hn = isMove ? (frame === 2 ? -2 : 1) : 0;
  for (let y = 36 + bob + hn; y <= 52 + bob; y++) {
    P.cylBar(cx + 7, y, 10, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }
  P.cylBar(cx + 11, 32 + bob + hn, 12, pal.steelH, pal.steel, pal.steelD, pal.deep, pal.deep);
  P.hline(cx + 12, 34 + bob + hn, 10, pal.goldHi); // chamfron ridge
  P.rect(cx + 16, 36 + bob + hn, 9, 6, pal.midHi);
  P.hline(cx + 16, 39 + bob + hn, 8, pal.gold); // bridle
  P.px(cx + 17, 35 + bob + hn, pal.gemHi);
  P.rect(cx + 10, 28 + bob + hn, 3, 5, pal.hi);

  // MOUNTED WESTERN KNIGHT RIDER IN SADDLE!
  for (let y = 32 + bob; y <= 50 + bob; y++) {
    P.cylBar(cx - 8, y, 14, pal.steelH, pal.steel, pal.steel, pal.steelD, pal.deep);
  }
  for (let y = 38 + bob; y <= 55 + bob; y++) {
    const hw = y < 48 + bob ? 6 : Math.max(2, 6 - (y - (48 + bob)));
    P.clothBar(cx - 9 - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0);
  }
  P.rect(cx - 10, 40 + bob, 2, 12, pal.goldHi);
  P.rect(cx - 14, 44 + bob, 10, 2, pal.goldHi);

  // Rider Visored Greathelm + Flowing Cobalt Plume!
  for (let y = 19 + bob; y <= 31 + bob; y++) {
    P.cylBar(cx - 6, y, 11, pal.steelH, pal.steel, pal.steelD, pal.deep, pal.deep);
  }
  P.hline(cx - 2, 24 + bob, 7, pal.gem);
  P.hline(cx - 6, 19 + bob, 11, pal.goldHi);
  const pf = (frame === 1 || frame === 3) ? 1 : frame === 2 ? -1 : 0;
  P.rect(cx - 14 - (isMove ? 2 : 0), 17 + bob + pf, isMove ? 11 : 9, 5, pal.clothH);
  P.rect(cx - 17 - (isMove ? 3 : 0), 20 + bob + pf, 6, 6, pal.cloth);

  // Tall Tournament Lance (couches forward aggressively while galloping!)
  if (isMove) {
    for (let i = 0; i < 34; i++) {
      const lx = cx - 4 + i;
      const ly = 42 + bob - Math.floor(i * 0.45);
      P.rect(lx, ly, 2, 2, i > 29 ? pal.spec : pal.goldHi);
    }
    P.rect(cx + 14, 30 + bob + pf, 10, 6, pal.clothH);
    P.hline(cx + 14, 34 + bob + pf, 10, pal.goldHi);
  } else {
    P.vline(cx + 4, 5 + bob, 45, pal.goldHi);
    P.vline(cx + 5, 5 + bob, 45, pal.goldD);
    P.rect(cx + 3, 3 + bob, 3, 5, pal.spec);
    P.rect(cx - 6, 8 + bob + pf, 10, 6, pal.clothH);
    P.hline(cx - 6, 12 + bob + pf, 10, pal.goldHi);
  }
}

// ==================== 3B. BLACK KNIGHT: STEPPE COSSACK HORSEMAN (GALLOPING STEED!) ====================
function drawBlackKnight(P, pal, frame) {
  const cx = 31;
  const isMove = frame >= 2;
  const bob = frame === 2 ? -2 : frame === 3 ? 1 : 0;
  drawPlinth(P, pal, cx, 84, 19);

  // Articulated 4 Steppe Steed Legs — extended vs gathered gallop!
  if (frame === 2) {
    P.rect(cx - 18, 63, 6, 13, pal.shade);
    P.rect(cx - 10, 66, 4, 12, pal.deep);
    P.rect(cx + 9,  62, 5, 13, pal.shade);
    P.rect(cx + 15, 57, 5, 13, pal.midHi);
    P.rect(cx - 21, 76, 4, 2, pal.mid);
  } else if (frame === 3) {
    P.rect(cx - 11, 65, 5, 13, pal.shade);
    P.rect(cx - 4,  67, 4, 12, pal.deep);
    P.rect(cx + 3,  65, 5, 13, pal.shade);
    P.rect(cx + 9,  63, 4, 12, pal.midHi);
  } else {
    P.rect(cx - 14, 65, 5, 14, pal.shade);
    P.rect(cx - 6,  67, 4, 12, pal.deep);
    P.rect(cx + 7,  64, 5, 15, pal.shade);
    P.rect(cx + 13, 60 - (frame ? 2 : 0), 4, 14, pal.midHi);
  }

  // Dark horse torso + Crimson Steppe Saddlecloth
  for (let y = 51 + bob; y <= 66 + bob; y++) {
    P.cylBar(cx - 16, y, 31, pal.midHi, pal.mid, pal.shade, pal.deep, pal.deep);
  }
  for (let y = 49 + bob; y <= 61 + bob; y++) {
    P.clothBar(cx - 10, y, 18, pal.clothH, pal.cloth, pal.clothD, 0.3);
  }
  P.hline(cx - 10, 61 + bob, 18, pal.goldHi);

  // Steppe horse arched neck & wild mane + bridle
  const hn = isMove ? (frame === 2 ? -2 : 1) : 0;
  for (let y = 37 + bob + hn; y <= 52 + bob; y++) {
    P.cylBar(cx + 8, y, 9, pal.midHi, pal.mid, pal.shade, pal.deep, pal.deep);
  }
  P.cylBar(cx + 12, 33 + bob + hn, 11, pal.midHi, pal.mid, pal.shade, pal.deep, pal.deep);
  P.rect(cx + 17, 37 + bob + hn, 8, 5, pal.mid);
  P.hline(cx + 16, 39 + bob + hn, 8, pal.gold);
  P.px(cx + 18, 36 + bob + hn, pal.gemHi);
  P.rect(cx + 11, 29 + bob + hn, 3, 5, pal.midHi);

  // COSSACK HORSEMAN RIDER IN CRIMSON CHOKHA COAT!
  for (let y = 32 + bob; y <= 50 + bob; y++) {
    P.clothBar(cx - 9, y, 15, pal.clothH, pal.cloth, pal.clothD, 0.2);
  }
  for (let bx = cx - 6; bx <= cx + 3; bx += 2) {
    P.vline(bx, 35 + bob, 6, pal.goldHi);
  }
  P.hline(cx - 9, 46 + bob, 15, pal.gold);

  P.drawFace(cx - 2, 23 + bob, pal, { mustache: true });

  // ICONIC TALL CYLINDRICAL FUR PAPAKHA HAT + DROOPING CRIMSON CROWN!
  for (let y = 11 + bob; y <= 23 + bob; y++) {
    P.cylBar(cx - 9, y, 14, pal.furH, pal.fur, pal.fur, pal.furD, pal.deep);
    if (y % 2 === 0) P.px(cx - 7 + (y % 5), y, pal.furH);
  }
  const ff = (frame === 1 || frame === 3) ? 1 : frame === 2 ? -1 : 0;
  P.rect(cx - 13 - (isMove ? 2 : 0), 12 + bob + ff, 6, 8, pal.clothH);
  P.rect(cx - 14 - (isMove ? 3 : 0), 16 + bob + ff, 5, 5, pal.cloth);

  // RAISED GLEAMING CURVED SHASHKA SABER (slashes higher/forward on gallop!)
  const swX = isMove ? (frame === 2 ? 3 : -1) : 0;
  for (let i = 0; i < 24; i++) {
    const sx = cx + 6 + swX + Math.round(i * 0.65 - Math.sin(i * 0.14) * 3);
    const sy = 31 + bob - i;
    P.rect(sx, sy, 3, 2, ((frame === 1 || isMove) && i > 14) ? pal.spec : pal.steelH);
    P.px(sx + 2, sy + 1, pal.steelD);
  }
  P.rect(cx + 4 + swX, 30 + bob, 5, 4, pal.goldHi);
}

// ==================== 4A. WHITE BISHOP: WESTERN PRIEST / CLERIC ====================
function drawWhiteBishop(P, pal, frame) {
  const cx = 31;
  const isMove = frame >= 2;
  const stride = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  const bob = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  drawPlinth(P, pal, cx, 84, 17);
  drawStrideBoots(P, pal, cx, 84, frame, pal.wood, pal.woodH, pal.woodD);

  // Flowing White/Ivory Priestly Alb Vestments
  for (let y = 44 + bob; y <= 76 + bob; y++) {
    const hw = 10 + Math.floor((y - (44 + bob)) * 0.17);
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }
  for (let y = 44 + bob; y <= 75 + bob; y++) {
    P.clothBar(cx - 5, y, 10, pal.clothH, pal.cloth, pal.clothD, stride * 0.4);
    P.px(cx - 5, y, pal.goldHi);
    P.px(cx + 4, y, pal.gold);
  }
  P.rect(cx - 1, 50 + bob, 3, 12, pal.goldS);
  P.rect(cx - 4, 53 + bob, 9, 3, pal.goldS);

  // Sacred Scripture Book held at left
  P.rect(cx - 15, 53 + bob - stride, 8, 11, pal.gold);
  P.rect(cx - 14, 54 + bob - stride, 6, 9, pal.cloth);
  P.rect(cx - 12, 56 + bob - stride, 2, 5, pal.goldS);

  // Serene Priest Face + Mitre Trailing Lappets
  P.drawFace(cx, 34 + bob, pal, {});
  P.vline(cx - 9, 34 + bob, 10, pal.goldHi);
  P.vline(cx + 8, 34 + bob, 10, pal.gold);

  // ICONIC TALL CLEFT PAPAL / EPISCOPAL MITRE!
  P.cylBar(cx - 9, 32 + bob, 18, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  for (let y = 13 + bob; y <= 31 + bob; y++) {
    const hw = Math.max(1, Math.min(9, Math.floor((y - (11 + bob)) * 0.55)));
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }
  P.vline(cx, 15 + bob, 17, pal.goldHi);
  P.hline(cx - 4, 22 + bob, 9, pal.goldHi);
  P.drawGem(cx, 22 + bob, 1, pal, frame & 1);

  // Grand Golden Shepherd's Pastoral Crozier Staff (swings forward when marching!)
  const sx = cx + 16 + (isMove ? stride * 2 : 0);
  const sy = bob + (isMove ? -1 : 0);
  P.vline(sx,     18 + sy, 60, pal.goldHi);
  P.vline(sx + 1, 18 + sy, 60, pal.goldD);
  P.rect(sx - 4, 9 + sy, 10, 3, pal.goldS);
  P.rect(sx + 4, 11 + sy, 3, 7, pal.goldHi);
  P.rect(sx - 5, 11 + sy, 3, 6, pal.goldHi);
  P.rect(sx - 3, 15 + sy, 6, 3, pal.gold);
  P.drawGem(sx, 13 + sy, 1, pal, frame & 1);
}

// ==================== 4B. BLACK BISHOP: HOODED DARK INQUISITOR ====================
function drawBlackBishop(P, pal, frame) {
  const cx = 31;
  const isMove = frame >= 2;
  const stride = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  const bob = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  drawPlinth(P, pal, cx, 84, 17);
  drawStrideBoots(P, pal, cx, 84, frame, pal.steelD, pal.steel, pal.deep);

  for (let y = 42 + bob; y <= 76 + bob; y++) {
    const hw = 10 + Math.floor((y - (42 + bob)) * 0.18);
    P.cylBar(cx - hw, y, hw * 2, pal.midHi, pal.mid, pal.shade, pal.deep, pal.deep);
    if (y > 46 + bob) {
      P.rect(cx - 4, y, 8, 1, y % 2 === 0 ? pal.cloth : pal.clothD);
    }
  }
  P.rect(cx - 1, 49 + bob, 3, 14, pal.goldHi);
  P.rect(cx - 6, 53 + bob, 13, 3, pal.goldHi);

  for (let y = 33 + bob; y <= 44 + bob; y++) {
    const hw = 11 + Math.floor((44 + bob - y) * 0.3);
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0);
  }
  P.rect(cx - 6, 29 + bob, 12, 11, '#08080e');
  P.rect(cx - 4, 33 + bob, 3, 2, (frame === 1 || isMove) ? pal.spec : pal.gem);
  P.rect(cx + 2, 33 + bob, 3, 2, (frame === 1 || isMove) ? pal.spec : pal.gem);

  for (let y = 11 + bob; y <= 31 + bob; y++) {
    const hw = Math.max(1, Math.min(11, Math.floor((y - (10 + bob)) * 0.6)));
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0);
    if (y === 30 + bob) P.hline(cx - hw, y, hw * 2, pal.gold);
  }

  const sx = cx + 16 + (isMove ? stride * 2 : 0);
  const sy = bob + (isMove ? -1 : 0);
  P.vline(sx,     19 + sy, 59, pal.steel);
  P.vline(sx + 1, 19 + sy, 59, pal.steelD);
  P.rect(sx - 5, 16 + sy, 11, 3, pal.goldHi);
  P.rect(sx - 1, 6 + sy,  3, 12, pal.steelH);
  P.rect(sx - 4, 10 + sy, 9, 2,  pal.steelH);
  P.drawGem(sx, 14 + sy, 2, pal, frame & 1);
}

// ==================== 5A. WHITE QUEEN: WESTERN EUROPEAN QUEEN ====================
function drawWhiteQueen(P, pal, frame) {
  const cx = 32;
  const isMove = frame >= 2;
  const stride = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  const bob = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  drawPlinth(P, pal, cx, 84, 18);
  drawStrideBoots(P, pal, cx, 84, frame, pal.gold, pal.goldHi, pal.goldD);

  for (let y = 48 + bob; y <= 76 + bob; y++) {
    const hw = 9 + Math.floor((y - (48 + bob)) * 0.30);
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.3 + stride * 0.5);
    const iw = Math.max(3, Math.floor(hw * 0.42));
    P.cylBar(cx - iw, y, iw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }
  P.cylBar(cx - 10, 48 + bob, 20, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  for (let y = 39 + bob; y <= 47 + bob; y++) {
    P.cylBar(cx - 11, y, 22, pal.furH, pal.fur, pal.fur, pal.furD, pal.deep);
  }
  P.drawGem(cx, 44 + bob, 2, pal, frame & 1);

  P.rect(cx - 8, 27 + bob, 16, 13, pal.gold);
  P.rect(cx - 8, 28 + bob, 3, 12, pal.goldHi);
  P.drawFace(cx, 28 + bob, pal, {});

  P.cylBar(cx - 10, 24 + bob, 20, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - 9,  21 + bob, 18, pal.goldHi, pal.gold, pal.gold, pal.goldD, pal.deep);
  for (const [ox, h] of [[-9, 8], [-4, 11], [0, 14], [4, 11], [9, 8]]) {
    P.rect(cx + ox - 1, 21 + bob - h, 3, h, pal.goldHi);
    P.px(cx + ox, 20 + bob - h, pal.spec);
  }
  P.drawGem(cx, 22 + bob, 1, pal, frame & 1);

  const sx = cx + 16 + (isMove ? stride * 2 : 0);
  P.vline(sx, 18 + bob, 58, pal.goldHi);
  P.drawGem(sx, 16 + bob, 2, pal, frame & 1);
  P.rect(cx - 18, 49 + bob - stride, 7, 7, pal.goldHi);
  P.rect(cx - 16, 44 + bob - stride, 3, 5, pal.goldS);
  P.hline(cx - 17, 46 + bob - stride, 5, pal.goldS);
}

// ==================== 5B. BLACK QUEEN: KHATUN (STEPPE EMPRESS WITH BOQTA HEADDRESS!) ====================
function drawBlackQueen(P, pal, frame) {
  const cx = 32;
  const isMove = frame >= 2;
  const stride = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  const bob = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  drawPlinth(P, pal, cx, 84, 18);
  drawStrideBoots(P, pal, cx, 84, frame, pal.fur, pal.furH, pal.furD);

  for (let y = 44 + bob; y <= 76 + bob; y++) {
    const hw = 10 + Math.floor((y - (44 + bob)) * 0.25);
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.4 + stride * 0.5);
    if (y % 6 === 0) P.hline(cx - hw + 3, y, hw * 2 - 6, pal.gold);
    const lapX = cx - 4 + Math.floor((y - (44 + bob)) * 0.2);
    if (lapX < cx + hw - 2) P.rect(lapX, y, 2, 1, pal.goldHi);
  }
  P.cylBar(cx - 11, 52 + bob, 22, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx - 13, 41 + bob, 26, pal.furH, pal.fur, pal.fur, pal.furD, pal.deep);
  P.drawGem(cx, 46 + bob, 2, pal, frame & 1);

  P.drawFace(cx, 31 + bob, pal, {});
  P.vline(cx - 7, 32 + bob, 10, pal.goldS);
  P.vline(cx + 6, 32 + bob, 10, pal.goldHi);

  P.cylBar(cx - 8, 28 + bob, 16, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  for (let y = 13 + bob; y <= 27 + bob; y++) {
    const hw = y < 18 + bob ? 9 : 5 + Math.floor((27 + bob - y) * 0.25);
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0);
    P.px(cx - hw, y, pal.goldHi);
    P.px(cx + hw - 1, y, pal.gold);
  }
  P.cylBar(cx - 12, 12 + bob, 24, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.drawGem(cx, 13 + bob, 2, pal, frame & 1);
  const pf = (frame === 1 || frame === 3) ? 2 : frame === 2 ? -1 : 0;
  P.rect(cx - 2 + pf, 4 + bob, 5, 8, '#38e8c8');
  P.rect(cx - 1 + pf, 3 + bob, 3, 4, '#d9fff8');

  // Curved Steppe Empress Dao Scimitar with Phoenix Disc-Guard & Flowing Silk Tassel!
  const swLift = isMove ? (stride > 0 ? -3 : -1) : 0;
  for (let i = 0; i < 29; i++) {
    const bx = cx + 15 + (isMove ? stride : 0) + Math.round(Math.sin(i * 0.12) * 4);
    const by = 56 + bob + swLift - i;
    const bw = i > 18 ? 5 : 3;
    P.rect(bx, by, bw, 2, ((frame === 1 || isMove) && i > 17) ? pal.spec : pal.steelH);
    P.px(bx + bw - 1, by, pal.steelD);
  }
  P.rect(cx + 13 + (isMove ? stride : 0), 56 + bob + swLift, 7, 3, pal.goldS);
  P.rect(cx + 15 + (isMove ? stride : 0), 59 + bob + swLift, 3, 5, pal.clothH); // red silk sword tassel!
}

// ==================== 6A. WHITE KING: WESTERN EUROPEAN KING ====================
function drawWhiteKing(P, pal, frame) {
  const cx = 32;
  const isMove = frame >= 2;
  const stride = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  const bob = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  drawPlinth(P, pal, cx, 84, 20);
  drawStrideBoots(P, pal, cx, 84, frame, pal.steel, pal.steelH, pal.steelD);

  for (let y = 43 + bob; y <= 76 + bob; y++) {
    const hw = 13 + Math.floor((y - (43 + bob)) * 0.18);
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.25 + stride * 0.4);
    P.cylBar(cx - 10, y, 20, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
  }
  for (let y = 39 + bob; y <= 46 + bob; y++) {
    P.cylBar(cx - 16, y, 32, pal.furH, pal.fur, pal.fur, pal.furD, pal.deep);
    if (y === 42 + bob) {
      P.px(cx - 11, y, pal.deep); P.px(cx - 5, y, pal.deep); P.px(cx + 5, y, pal.deep); P.px(cx + 11, y, pal.deep);
    }
  }
  P.cylBar(cx - 17, 42 + bob, 7, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.cylBar(cx + 10, 42 + bob, 7, pal.goldHi, pal.gold, pal.goldD, pal.deep, pal.deep);

  P.drawFace(cx, 28 + bob, pal, { beard: true });

  P.cylBar(cx - 11, 24 + bob, 22, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  for (let y = 17 + bob; y <= 23 + bob; y++) {
    const hw = y < 20 + bob ? 8 : 10;
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0);
  }
  P.cylBar(cx - 9, 17 + bob, 18, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.vline(cx, 16 + bob, 9, pal.goldS);
  P.rect(cx - 3, 13 + bob, 6, 4, pal.goldHi);
  P.rect(cx - 2, 3 + bob,  4, 10, pal.goldHi);
  P.rect(cx - 6, 6 + bob,  12, 4, pal.goldHi);
  P.drawGem(cx, 7 + bob, 1, pal, frame & 1);

  // Two-Handed Tapered Gothic Greatsword with Arched Quillions, Parrying Lugs & Jewel Pommel!
  const swX = isMove ? cx + 15 + stride : cx;
  const swY = isMove ? 34 + bob : 50 + bob;
  for (let i = 0; i < 27; i++) {
    const bw = i > 21 ? Math.max(1, 6 - (i - 21)) : 6;
    const bx = swX - Math.floor(bw / 2);
    P.rect(bx, swY + i, bw, 1, pal.steel);
    P.px(bx, swY + i, pal.steelH);
    if (i > 2 && i < 21) P.px(swX, swY + i, (frame === 1 || isMove) ? pal.spec : pal.gemHi);
  }
  // Parrying lugs & sweeping golden crossguard quillions
  P.rect(swX - 5, swY + 4, 11, 2, pal.steelH);
  P.cylBar(swX - 10, swY - 3, 20, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  P.px(swX - 10, swY - 4, pal.goldS); P.px(swX + 9, swY - 4, pal.goldS);
  P.rect(swX - 2, swY - 9, 4, 6, pal.cloth);
  P.rect(swX - 3, swY - 12, 6, 4, pal.goldHi);
  P.px(swX, swY - 11, pal.gemHi);
}

// ==================== 6B. BLACK KING: OTTOMAN SULTAN (KAVUK TURBAN, KAFTAN & KILIJ!) ====================
function drawBlackKing(P, pal, frame) {
  const cx = 32;
  const isMove = frame >= 2;
  const stride = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  const bob = frame === 2 ? -1 : frame === 3 ? 1 : 0;
  drawPlinth(P, pal, cx, 84, 20);
  drawStrideBoots(P, pal, cx, 84, frame, pal.goldD, pal.gold, pal.deep);

  for (let y = 42 + bob; y <= 76 + bob; y++) {
    const hw = 13 + Math.floor((y - (42 + bob)) * 0.19);
    P.clothBar(cx - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.3 + stride * 0.4);
    P.rect(cx - 15, y, 4, 1, pal.fur);
    P.rect(cx + 11, y, 4, 1, pal.furD);
  }
  for (const fy of [47, 52, 57, 62, 67]) {
    P.cylBar(cx - 8, fy + bob, 16, pal.goldS, pal.goldHi, pal.gold, pal.goldD, pal.deep);
  }
  for (let y = 38 + bob; y <= 44 + bob; y++) {
    P.cylBar(cx - 15, y, 30, pal.furH, pal.fur, pal.fur, pal.furD, pal.deep);
  }

  P.drawFace(cx, 28 + bob, pal, { beard: true, mustache: true });

  for (let y = 13 + bob; y <= 28 + bob; y++) {
    const t = Math.abs(y - (20.5 + bob)) / 8.0;
    const hw = Math.max(7, Math.round(16 * Math.sqrt(Math.max(0.15, 1 - t * t * 0.72))));
    P.cylBar(cx - hw, y, hw * 2, pal.hi, pal.midHi, pal.mid, pal.shade, pal.deep);
    const w1 = cx - hw + ((y * 2) % Math.max(4, hw * 2 - 4));
    P.rect(w1, y, 4, 1, pal.goldHi);
    if (y === 19 + bob || y === 23 + bob) P.hline(cx - hw + 2, y, hw * 2 - 4, pal.clothH);
  }
  P.rect(cx - 5, 10 + bob, 10, 4, pal.clothH);
  P.drawGem(cx, 17 + bob, 3, pal, frame & 1);
  P.rect(cx - 4, 8 + bob, 8, 2, pal.goldS);
  P.px(cx - 4, 7 + bob, pal.goldS);
  P.px(cx + 3, 7 + bob, pal.goldS);
  const pf = (frame === 1 || frame === 3) ? 2 : frame === 2 ? -1 : 0;
  P.rect(cx - 1 + pf, 2 + bob, 4, 8, pal.spec);
  P.rect(cx + 1 + pf, 4 + bob, 3, 6, pal.goldS);

  // Authentic Flared-Tip Ottoman Yalman Kilij Scimitar + Sash Hançer Royal Dagger!
  P.rect(cx - 10, 56 + bob, 9, 3, pal.goldS); // jeweled sash Hançer dagger!
  P.px(cx - 11, 56 + bob, pal.gemHi);
  const swLift = isMove ? (stride > 0 ? -5 : -2) : 0;
  for (let i = 0; i < 33; i++) {
    const bx = cx + 14 + (isMove ? stride : 0) + Math.round(Math.sin(i * 0.12) * 5);
    const by = 66 + bob + swLift - i;
    const bw = i > 20 ? 6 : 4; // iconic widened Yalman double-edged tip!
    P.rect(bx, by, bw, 2, ((frame === 1 || isMove) && i > 18) ? pal.spec : pal.steelH);
    P.px(bx + bw - 1, by, pal.steelD);
  }
  P.rect(cx + 10 + (isMove ? stride : 0), 66 + bob + swLift, 11, 3, pal.goldS);
  P.px(cx + 15 + (isMove ? stride : 0), 67 + bob + swLift, pal.gem);
  P.rect(cx + 14 + (isMove ? stride : 0), 69 + bob + swLift, 3, 6, pal.cloth);
  P.rect(cx + 13 + (isMove ? stride : 0), 74 + bob + swLift, 4, 2, pal.goldHi);
}

export function getPixelPieceTexture(type, color, frame = 0) {
  const f = Math.max(0, Math.min(3, frame | 0));
  const key = `px64v4_${type}_${color}_${f}`;
  if (spriteTexCache.has(key)) return spriteTexCache.get(key);

  const { c, ctx } = makePixelCanvas(64, 88);
  const P = makePainter(ctx);
  const isW = color !== 'b';
  const pal = PALETTES[isW ? 'w' : 'b'];

  // 1. Live Billowing Agatha Royal Blue / Mason Blood-Crimson Cloak Silhouette behind humanoid & cavalry warriors!
  if (type !== 'r') {
    const windShift = f === 0 ? -1 : f === 1 ? 2 : f === 2 ? -3 : 3;
    const capeTopY = type === 'k' || type === 'q' ? 38 : type === 'b' ? 42 : type === 'n' ? 34 : 46;
    const capeBotY = type === 'n' ? 66 : 78;
    const baseHalfW = type === 'k' || type === 'q' ? 16 : type === 'n' ? 14 : 13;
    for (let y = capeTopY; y <= capeBotY; y++) {
      const hang = (y - capeTopY) / Math.max(1, capeBotY - capeTopY);
      const sway = Math.round(windShift * hang * hang + Math.sin(hang * 5.2 + f * 1.4) * 1.6 * hang);
      const hw = Math.round(baseHalfW + hang * 5);
      // Draw flowing cape edges peeking dynamically outside armor flanks!
      P.clothBar(32 - hw + sway, y, 5, pal.clothH, pal.cloth, pal.clothD, hang * 2.5 + f * 0.9);
      P.clothBar(32 + hw - 5 + sway, y, 5, pal.clothH, pal.cloth, pal.clothD, hang * 2.5 + f * 0.9);
      if (y >= capeBotY - 2) {
        // Agatha golden hem trim vs Mason spiked iron-bronze tattered hem!
        P.rect(32 - hw + sway, y, 5, 1, isW ? pal.goldHi : (y % 2 === 0 ? pal.gold : pal.deep));
        P.rect(32 + hw - 5 + sway, y, 5, 1, isW ? pal.goldHi : (y % 2 === 0 ? pal.gold : pal.deep));
      }
    }
  }

  switch (type) {
    case 'p': isW ? drawWhitePawn(P, pal, f)   : drawBlackPawn(P, pal, f);   break;
    case 'r': isW ? drawWhiteRook(P, pal, f)   : drawBlackRook(P, pal, f);   break;
    case 'n': isW ? drawWhiteKnight(P, pal, f) : drawBlackKnight(P, pal, f); break;
    case 'b': isW ? drawWhiteBishop(P, pal, f) : drawBlackBishop(P, pal, f); break;
    case 'q': isW ? drawWhiteQueen(P, pal, f)  : drawBlackQueen(P, pal, f);  break;
    case 'k': isW ? drawWhiteKing(P, pal, f)   : drawBlackKing(P, pal, f);   break;
    default:  isW ? drawWhitePawn(P, pal, f)   : drawBlackPawn(P, pal, f);   break;
  }

  // 2. Animated Glinting Steel & Gold Star-Sparkle across Weapons, Helms & Crowns!
  const glintSpots = {
    p: isW ? [[46, 20], [31, 30], [18, 48], [46, 26]] : [[48, 34], [32, 24], [14, 52], [49, 40]],
    r: isW ? [[24, 24], [40, 26], [32, 16], [28, 34]] : [[14, 58], [50, 58], [32, 28], [44, 38]],
    n: isW ? [[47, 18], [30, 22], [19, 44], [47, 26]] : [[48, 22], [30, 24], [46, 30], [22, 42]],
    b: isW ? [[47, 16], [32, 14], [45, 22], [28, 44]] : [[47, 14], [32, 28], [47, 22], [26, 42]],
    q: isW ? [[47, 16], [32, 12], [20, 46], [46, 24]] : [[47, 30], [32, 10], [49, 24], [22, 46]],
    k: isW ? [[46, 30], [32, 8],  [46, 44], [30, 22]] : [[48, 38], [32, 14], [49, 46], [34, 20]],
  };
  const spot = (glintSpots[type] || glintSpots.p)[f];
  if (spot) {
    const [gx, gy] = spot;
    P.px(gx, gy, '#ffffff');
    P.px(gx - 1, gy, pal.spec); P.px(gx + 1, gy, pal.spec);
    P.px(gx, gy - 1, pal.spec); P.px(gx, gy + 1, pal.spec);
    if (f === 1 || f === 3) {
      P.px(gx - 2, gy, pal.goldS); P.px(gx + 2, gy, pal.goldS);
      P.px(gx, gy - 2, pal.goldS); P.px(gx, gy + 2, pal.goldS);
    }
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

// Zero-GC per-frame stride switcher for actively moving HD-2D pieces (pass null to restore shared idle material!)
export function setPixelPieceAnimFrame(mesh, frameIdx) {
  if (!mesh || !mesh.userData || !mesh.userData.spriteMesh) return;
  const { type, color, spriteMesh } = mesh.userData;
  if (frameIdx === null || frameIdx === undefined) {
    const idleMat = spriteMatCache.get(`${type}_${color}`);
    if (idleMat && spriteMesh.material !== idleMat) spriteMesh.material = idleMat;
    return;
  }
  const f = Math.max(0, Math.min(3, frameIdx | 0));
  const fKey = `${type}_${color}_${f}`;
  let fMat = spriteFrameMatCache.get(fKey);
  if (!fMat) {
    fMat = new THREE.MeshBasicMaterial({
      map: getPixelPieceTexture(type, color, f),
      transparent: true,
      alphaTest: 0.45,
      side: THREE.DoubleSide,
    });
    spriteFrameMatCache.set(fKey, fMat);
  }
  if (spriteMesh.material !== fMat) spriteMesh.material = fMat;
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

  const makeCastleW = () => {
    const { c, ctx } = makePixelCanvas(64, 96);
    const P = makePainter(ctx);
    // Grand Western Stone Gatehouse Keep with Twin Turrets, Glowing Warm Windows & Cobalt Spires!
    for (let y = 34; y <= 90; y++) {
      P.cylBar(14, y, 36, '#b8b0a0', '#8c867a', '#635f59', '#3f3d3c', '#232226');
      if (y % 6 === 0) P.hline(15, y, 34, '#2d2b30');
    }
    // Twin Flanking Watch-Turrets
    for (const tx of [12, 52]) {
      for (let y = 36; y <= 90; y++) P.cylBar(tx - 7, y, 14, '#c7bfb0', '#968f82', '#6b665f', '#424040', '#232226');
      for (let y = 14; y <= 35; y++) {
        const hw = Math.max(1, Math.floor((y - 13) * 0.42));
        P.clothBar(tx - hw, y, hw * 2, '#5d96eb', '#2e5cb0', '#183063', 0);
      }
      P.vline(tx, 6, 9, '#f0be46');
      P.rect(tx + 1, 7, 7, 4, '#5d96eb');
    }
    // Central Cathedral Spire & Battlements
    for (let y = 8; y <= 33; y++) {
      const hw = Math.max(1, Math.floor((y - 7) * 0.48));
      P.clothBar(32 - hw, y, hw * 2, '#5d96eb', '#2e5cb0', '#183063', 0.3);
    }
    P.vline(32, 2, 7, '#fff2a6');
    for (const mx of [19, 27, 35, 43]) P.rect(mx, 30, 5, 5, '#b8b0a0');
    // Warm Amber Glowing Gothic Arch Windows & Iron Portcullis
    for (const wx of [22, 39]) {
      P.rect(wx, 46, 5, 11, '#221c18');
      P.rect(wx + 1, 47, 3, 9, '#ffbe4f');
      P.rect(wx + 2, 48, 1, 7, '#fff4b8');
    }
    for (let y = 68; y <= 90; y++) {
      const gw = y < 74 ? 4 + (y - 68) : 10;
      P.rect(32 - gw, y, gw * 2, 1, '#141318');
    }
    for (let gx = 25; gx <= 39; gx += 4) P.vline(gx, 70, 20, '#78869c');
    P.hline(23, 77, 18, '#586880');
    P.hline(23, 84, 18, '#586880');
    applyPixelOutline(c, '#0e1018');
    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.generateMipmaps = false;
    return tex;
  };

  const makeCastleB = () => {
    const { c, ctx } = makePixelCanvas(64, 96);
    const P = makePainter(ctx);
    // Grand Ottoman Multi-Dome Sultanate Palace with Twin Slender Minarets & Glowing Crimson Lanterns!
    for (let y = 44; y <= 90; y++) {
      P.cylBar(12, y, 40, '#8d8594', '#665e6e', '#46404f', '#2b2733', '#17151f');
      if (y % 7 === 0) P.hline(13, y, 38, '#23202b');
    }
    // Grand Imperial Ribbed Crimson-Gold Dome
    for (let y = 20; y <= 43; y++) {
      const t = (y - 20) / 23;
      const hw = Math.max(2, Math.round(Math.sin(t * Math.PI * 0.52) * 19));
      P.clothBar(32 - hw, y, hw * 2, '#eb4d68', '#ad1f3c', '#5e1022', 0.2);
      if (y === 42 || y === 43) P.hline(32 - hw, y, hw * 2, '#eba242');
    }
    P.vline(32, 9, 12, '#ffe69e');
    P.rect(29, 8, 7, 2, '#ffe69e'); P.px(29, 7, '#ffe69e'); P.px(35, 7, '#ffe69e');
    // Twin Slender Ottoman Pencil Minarets + Gold Şerefe Balconies
    for (const mx of [8, 56]) {
      for (let y = 22; y <= 90; y++) P.cylBar(mx - 4, y, 8, '#a098a8', '#756d7d', '#4f4859', '#302b38', '#17151f');
      P.rect(mx - 6, 36, 12, 3, '#eba242');
      P.rect(mx - 6, 54, 12, 3, '#eba242');
      for (let y = 8; y <= 21; y++) {
        const hw = Math.max(1, Math.floor((y - 7) * 0.34));
        P.clothBar(mx - hw, y, hw * 2, '#eb4d68', '#ad1f3c', '#5e1022', 0);
      }
      P.vline(mx, 3, 6, '#ffe69e');
    }
    // Ornate Ogee Palace Entrance Arch & Warm Golden Interior Glow
    for (let y = 64; y <= 90; y++) {
      const gw = y < 72 ? 3 + (y - 64) : 11;
      P.rect(32 - gw, y, gw * 2, 1, '#1a1018');
      if (y > 68 && gw > 4) P.rect(32 - gw + 3, y, (gw - 3) * 2, 1, y > 80 ? '#ff9d3b' : '#e05336');
    }
    for (const wx of [18, 42]) {
      P.rect(wx, 50, 4, 8, '#ffbe4f');
      P.rect(wx + 1, 51, 2, 6, '#fff4b8');
    }
    applyPixelOutline(c, '#0b0a12');
    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.generateMipmaps = false;
    return tex;
  };

  const makeTent = (isWhite) => {
    const { c, ctx } = makePixelCanvas(48, 64);
    const P = makePainter(ctx);
    const pal = isWhite ? PALETTES.w : PALETTES.b;
    // Canvas pavilion walls
    for (let y = 34; y <= 58; y++) {
      const hw = 14 + Math.floor((y - 34) * 0.14);
      for (let dx = -hw; dx <= hw; dx++) {
        const stripe = ((dx + 30) >> 2) & 1;
        P.px(24 + dx, y, stripe ? pal.hi : pal.cloth);
      }
    }
    // Tent doorway
    P.rect(20, 42, 8, 16, '#141218');
    P.rect(21, 44, 6, 14, '#36231a');
    P.rect(22, 48, 4, 5, '#ffbe4f'); // warm lantern inside tent!
    // Peaked conical / domed roof
    for (let y = 14; y <= 34; y++) {
      const t = (y - 14) / 20;
      const hw = isWhite ? Math.max(1, Math.round(t * 17)) : Math.max(2, Math.round(Math.sin(t * Math.PI * 0.55) * 17));
      P.clothBar(24 - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.2);
      if (y === 34) P.hline(24 - hw, y, hw * 2, pal.goldHi);
    }
    P.vline(24, 5, 10, pal.goldS);
    P.rect(25, 6, 8, 4, pal.clothH);
    applyPixelOutline(c, pal.outline);
    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.generateMipmaps = false;
    return tex;
  };

  const makeOak = () => {
    const { c, ctx } = makePixelCanvas(48, 64);
    const P = makePainter(ctx);
    for (let y = 38; y <= 59; y++) {
      const hw = y > 54 ? 5 : 3;
      P.cylBar(24 - hw, y, hw * 2, '#8c623d', '#634329', '#422b19', '#291a0f', '#170e09');
    }
    const clusters = [[24, 22, 13], [14, 28, 10], [34, 28, 10], [19, 16, 9], [29, 17, 9], [24, 32, 11]];
    for (const [cx, cy, r] of clusters) {
      for (let y = cy - r; y <= cy + r; y++) {
        for (let x = cx - r; x <= cx + r; x++) {
          const d = Math.hypot(x - cx, y - cy);
          if (d <= r) {
            const dither = ((x + y) & 1) === 0;
            let col;
            if (y < cy - r * 0.35 && x < cx + 2) col = dither ? '#a8d65e' : '#7cb84e';
            else if (y < cy + r * 0.15) col = dither ? '#6ca848' : '#4a823c';
            else col = dither ? '#2f5e36' : '#1d3d29';
            P.px(x, y, col);
          }
        }
      }
    }
    applyPixelOutline(c, '#0b1410');
    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.generateMipmaps = false;
    return tex;
  };

  const makeTrebuchet = () => {
    const { c, ctx } = makePixelCanvas(64, 76);
    const P = makePainter(ctx);
    // Heavy medieval timber base skids & iron wheels
    P.rect(8, 64, 48, 6, '#523319');
    P.rect(10, 65, 44, 2, '#855730');
    for (const wx of [15, 49]) {
      P.rect(wx - 4, 62, 8, 9, '#2a221c');
      P.rect(wx - 2, 64, 4, 5, '#b5843a');
    }
    // Twin angled A-frame timber trestle legs + iron axle boss
    for (let i = 0; i < 36; i++) {
      const y = 64 - i;
      const lx = Math.round(16 + i * 0.42);
      const rx = Math.round(48 - i * 0.42);
      P.rect(lx, y, 4, 2, '#6e4524'); P.px(lx, y, '#9c683c');
      P.rect(rx - 4, y, 4, 2, '#523319'); P.px(rx - 1, y, '#855730');
    }
    P.rect(28, 27, 8, 6, '#7a879e'); P.rect(30, 29, 4, 2, '#e6b84c');
    // Long angled throwing beam + heavy counterweight box + flaming fire-pot!
    for (let i = 0; i < 42; i++) {
      const bx = 10 + i;
      const by = Math.round(44 - i * 0.62);
      P.rect(bx, by, 3, 3, '#855730'); P.px(bx, by, '#b8824d');
    }
    // Hanging counterweight box
    P.rect(10, 44, 13, 14, '#3c2e28');
    P.rect(12, 46, 9, 10, '#5a463c');
    P.hline(10, 50, 13, '#b5843a');
    // Flaming siege projectile atop arm tip!
    P.rect(49, 12, 7, 7, '#ff6a2b');
    P.rect(50, 11, 5, 5, '#ffd452');
    P.rect(51, 13, 3, 2, '#ffffff');
    applyPixelOutline(c, '#0e0c0a');
    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter; tex.minFilter = THREE.NearestFilter; tex.generateMipmaps = false;
    return tex;
  };

  const makeCampfire = () => {
    const { c, ctx } = makePixelCanvas(36, 44);
    const P = makePainter(ctx);
    // Stone ring & crossed charred timber logs
    P.rect(6, 33, 24, 6, '#3a3c48');
    P.rect(8, 32, 20, 4, '#5a5f70');
    P.rect(9, 30, 18, 4, '#4d2d18');
    P.rect(12, 28, 12, 4, '#754626');
    // Blazing layered campfire flame & rising sparks
    for (let y = 12; y <= 31; y++) {
      const t = (y - 12) / 19;
      const hw = Math.max(1, Math.round(Math.sin(t * Math.PI * 0.85) * 9));
      P.rect(18 - hw, y, hw * 2, 1, t < 0.35 ? '#ff5924' : '#ff982b');
      if (hw > 3) P.rect(18 - (hw >> 1), y + 1, hw, 1, '#ffe46b');
      if (hw > 5 && y > 20) P.rect(16, y, 4, 1, '#ffffff');
    }
    P.px(13, 7, '#ffe46b'); P.px(22, 5, '#ff982b'); P.px(18, 3, '#ffffff');
    applyPixelOutline(c, '#140c08');
    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter; tex.minFilter = THREE.NearestFilter; tex.generateMipmaps = false;
    return tex;
  };

  const makeWatchtower = (isWhite) => {
    const { c, ctx } = makePixelCanvas(48, 88);
    const P = makePainter(ctx);
    const pal = isWhite ? PALETTES.w : PALETTES.b;
    for (let y = 32; y <= 82; y++) {
      const hw = 10 + Math.floor((y - 32) * 0.08);
      P.cylBar(24 - hw, y, hw * 2, '#969da8', '#707785', '#4c5261', '#2e323d', '#161821');
      if (y % 8 === 0) P.hline(24 - hw + 1, y, hw * 2 - 2, '#222530');
    }
    // Parapet crown & merlons
    P.rect(10, 27, 28, 6, '#626a7a');
    P.hline(10, 27, 28, pal.goldHi);
    // Pointed Agatha Blue / Mason Crimson Spire!
    for (let y = 8; y <= 26; y++) {
      const hw = Math.max(1, Math.round(((y - 8) / 18) * 14));
      P.clothBar(24 - hw, y, hw * 2, pal.clothH, pal.cloth, pal.clothD, 0.2);
    }
    P.vline(24, 2, 7, pal.goldS);
    P.rect(25, 3, 8, 4, pal.clothH);
    // Glowing amber archer slits
    P.rect(22, 42, 4, 10, '#ffbe4f'); P.rect(23, 43, 2, 8, '#fff4b8');
    P.rect(22, 60, 4, 8, '#ffbe4f');
    applyPixelOutline(c, pal.outline);
    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter; tex.minFilter = THREE.NearestFilter; tex.generateMipmaps = false;
    return tex;
  };

  const makeWeaponRack = () => {
    const { c, ctx } = makePixelCanvas(40, 48);
    const P = makePainter(ctx);
    // Timber A-frame rack
    P.rect(6, 40, 28, 3, '#523319');
    P.rect(8, 18, 3, 24, '#7a4d28');
    P.rect(29, 18, 3, 24, '#523319');
    P.rect(6, 20, 28, 3, '#8f5e34');
    // Upright glinting halberds & longswords!
    for (const wx of [13, 20, 27]) {
      P.vline(wx, 6, 34, '#9e6c3d');
      P.rect(wx - 2, 4, 5, 8, '#d4e2f5');
      P.px(wx, 5, '#ffffff');
    }
    // Leaning Agatha blue & Mason crimson heraldic shields!
    P.rect(9, 28, 9, 13, '#184fb8'); P.hline(10, 33, 7, '#f0be46'); P.vline(13, 29, 11, '#f0be46');
    P.rect(22, 28, 9, 13, '#a8121c'); P.rect(24, 31, 5, 7, '#181a24'); P.px(26, 34, '#e8983c');
    applyPixelOutline(c, '#0e1018');
    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter; tex.minFilter = THREE.NearestFilter; tex.generateMipmaps = false;
    return tex;
  };

  dioramaPropTextures = {
    runestone: makeRunestone(),
    pine: makePine(),
    castleW: makeCastleW(),
    castleB: makeCastleB(),
    tentW: makeTent(true),
    tentB: makeTent(false),
    oak: makeOak(),
    trebuchet: makeTrebuchet(),
    campfire: makeCampfire(),
    watchtowerW: makeWatchtower(true),
    watchtowerB: makeWatchtower(false),
    weaponRack: makeWeaponRack(),
  };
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
