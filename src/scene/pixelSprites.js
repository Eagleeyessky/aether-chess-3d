import * as THREE from 'three';

// Hand-Crafted 32x44 Songs of Conquest-Style HD-2D Pixel-Art Warrior Sprites!
// Each piece is rendered on a crisp NearestFilter pixel grid with distinct armor shading,
// heraldic tabards, weapons, glowing essence runes, and an automatic 1px dark umber ink outline.
// In HD-2D mode, each warrior is just 1 quad (2 triangles) instead of ~8,000 3D triangles!

const spriteTexCache = new Map();
const spriteMatCache = new Map();
let sharedSpriteGeo = null;
let sharedShadowGeo = null;
let sharedShadowMat = null;
let flameTextures = null;

// Crisp pixel-art palettes (White = Arleon Ivory/Gold/Cobalt, Black = Loth Obsidian/Crimson/Emerald)
const PALETTES = {
  w: {
    hi:     '#fff7e6', // bright sunlit plate highlight
    mid:    '#ddd1b8', // ivory/steel armor body
    shade:  '#9d917a', // armored shadow tone
    deep:   '#5c5448', // recessed steel crevice
    cloth:  '#3566b8', // royal cobalt cloak/tabard
    clothD: '#1e3e7a', // cobalt shadow
    goldHi: '#ffe588', // sunlit burnished gold
    gold:   '#dba43b', // gold trim & crown
    goldD:  '#8f621c', // dark bronze shadow
    steelH: '#eef6ff', // weapon blade specular
    steel:  '#9eb2c9', // weapon blade body
    gem:    '#4df5e2', // glowing arcane essence
    gemHi:  '#d4fff9', // essence core sparkle
    outline:'#11141c', // deep warm ink outline
  },
  b: {
    hi:     '#737e99', // moonlight steel rim
    mid:    '#434b5e', // forged obsidian steel
    shade:  '#262b38', // dark iron plate
    deep:   '#141720', // shadowed armor core
    cloth:  '#b02845', // crimson warlord cloak
    clothD: '#661428', // deep crimson shadow
    goldHi: '#ffbd69', // ember copper/gold highlight
    gold:   '#c97732', // antique bronze trim
    goldD:  '#753d18', // dark bronze shadow
    steelH: '#d4dce8', // weapon edge glint
    steel:  '#6c7891', // dark steel weapon
    gem:    '#ff476e', // crimson/arcane ember glow
    gemHi:  '#ffd1dc', // bright ember core
    outline:'#090b10', // obsidian ink outline
  },
};

function makePixelCanvas(w = 32, h = 44) {
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  const ctx = c.getContext('2d');
  ctx.imageSmoothingEnabled = false;
  return { c, ctx, w, h };
}

// Helper for crisp integer pixel primitives
function makePainter(ctx) {
  const px = (x, y, col) => {
    ctx.fillStyle = col;
    ctx.fillRect(Math.floor(x), Math.floor(y), 1, 1);
  };
  const rect = (x, y, w, h, col) => {
    ctx.fillStyle = col;
    ctx.fillRect(Math.floor(x), Math.floor(y), Math.floor(w), Math.floor(h));
  };
  const hline = (x, y, len, col) => rect(x, y, len, 1, col);
  const vline = (x, y, len, col) => rect(x, y, 1, len, col);
  // 3-tone shaded horizontal bar (left highlight, center mid, right shade)
  const shadedBar = (x, y, w, hi, mid, shade) => {
    if (w <= 0) return;
    rect(x, y, w, 1, mid);
    if (w >= 2) px(x, y, hi);
    if (w >= 4) px(x + 1, y, hi);
    if (w >= 3) px(x + w - 1, y, shade);
    if (w >= 6) px(x + w - 2, y, shade);
  };
  return { px, rect, hline, vline, shadedBar };
}

// Automatically wrap every opaque sprite silhouette in a crisp 1px Songs of Conquest ink outline!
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
    return src[(y * w + x) * 4 + 3] > 20;
  };

  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const idx = (y * w + x) * 4;
      if (src[idx + 3] > 20) continue;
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

// Draw common stepped pedestal plinth so every piece sits firmly on its tile
function drawPlinth(P, pal, cx, baseY, halfW) {
  P.shadedBar(cx - halfW, baseY, halfW * 2, pal.hi, pal.mid, pal.shade);
  P.shadedBar(cx - halfW, baseY - 1, halfW * 2, pal.hi, pal.mid, pal.shade);
  P.shadedBar(cx - halfW + 1, baseY - 2, halfW * 2 - 2, pal.goldHi, pal.gold, pal.goldD);
  P.shadedBar(cx - halfW + 2, baseY - 3, halfW * 2 - 4, pal.hi, pal.mid, pal.deep);
}

// ==================== 1. PAWN: IRONCLAD HALBERDIER SENTINEL ====================
function drawPawn(P, pal) {
  const cx = 16;
  drawPlinth(P, pal, cx, 41, 8);

  // Armored boots & tabard skirt
  P.shadedBar(cx - 5, 37, 10, pal.hi, pal.mid, pal.shade);
  P.shadedBar(cx - 5, 36, 10, pal.cloth, pal.cloth, pal.clothD);
  P.shadedBar(cx - 4, 35, 8, pal.cloth, pal.cloth, pal.clothD);
  P.shadedBar(cx - 4, 34, 8, pal.goldHi, pal.gold, pal.goldD); // belt

  // Cuirass torso + domed pauldrons
  for (let y = 26; y <= 33; y++) {
    P.shadedBar(cx - 5, y, 10, pal.hi, pal.mid, pal.shade);
  }
  // Left & Right shoulder pauldrons
  P.rect(cx - 7, 26, 3, 4, pal.gold);
  P.px(cx - 7, 26, pal.goldHi);
  P.rect(cx + 4, 26, 3, 4, pal.goldD);
  P.px(cx + 4, 26, pal.gold);

  // Knightly Sallet Helmet + crest plume + glowing visor slit
  for (let y = 17; y <= 24; y++) {
    const hw = y === 17 ? 3 : y === 18 ? 4 : 5;
    P.shadedBar(cx - hw, y, hw * 2, pal.hi, pal.mid, pal.shade);
  }
  // Crest plume atop helm
  P.rect(cx - 1, 14, 3, 3, pal.gold);
  P.px(cx - 1, 14, pal.goldHi);
  P.px(cx - 2, 15, pal.cloth);
  // Glowing visor slit
  P.hline(cx - 3, 21, 6, pal.deep);
  P.hline(cx - 2, 21, 4, pal.gem);
  P.px(cx - 1, 21, pal.gemHi);

  // Heraldic Heater Shield on left front
  for (let y = 28; y <= 36; y++) {
    const sw = y < 33 ? 6 : y === 33 ? 5 : y === 34 ? 4 : y === 35 ? 3 : 2;
    const sx = cx - 7 + Math.floor((6 - sw) / 2);
    P.shadedBar(sx, y, sw, pal.goldHi, pal.cloth, pal.clothD);
  }
  P.vline(cx - 5, 29, 6, pal.goldHi);
  P.hline(cx - 6, 31, 4, pal.goldHi);
  P.px(cx - 5, 31, pal.gem);

  // Tall Halberd Polearm on right side
  P.vline(cx + 7, 13, 27, pal.goldD);
  P.vline(cx + 6, 14, 25, pal.gold);
  // Curved Halberd axe head + spear spike
  P.vline(cx + 7, 8, 6, pal.steelH);
  P.rect(cx + 8, 12, 3, 5, pal.steel);
  P.vline(cx + 10, 13, 3, pal.steelH);
  P.px(cx + 5, 14, pal.steel); // rear armor fluke
}

// ==================== 2. ROOK: GOTHIC CITADEL KEEP ====================
function drawRook(P, pal) {
  const cx = 16;
  drawPlinth(P, pal, cx, 41, 10);

  // Tapered chiseled stone tower walls + buttresses
  for (let y = 18; y <= 37; y++) {
    const hw = y > 32 ? 8 : y < 22 ? 8 : 7;
    P.shadedBar(cx - hw, y, hw * 2, pal.hi, pal.mid, pal.shade);
    // Horizontal stone masonry courses
    if (y % 4 === 0) {
      P.hline(cx - hw + 1, y, hw * 2 - 2, pal.deep);
    }
  }
  // Corbel trim band beneath battlements
  P.shadedBar(cx - 9, 17, 18, pal.goldHi, pal.gold, pal.goldD);
  P.shadedBar(cx - 9, 16, 18, pal.hi, pal.mid, pal.shade);

  // 3 Stepped Gothic Crenellation Merlons
  const merlons = [cx - 9, cx - 2, cx + 5];
  for (const mx of merlons) {
    P.rect(mx, 12, 4, 4, pal.mid);
    P.vline(mx, 12, 4, pal.hi);
    P.vline(mx + 3, 12, 4, pal.shade);
    P.hline(mx, 12, 4, pal.goldHi);
  }

  // Glowing Citadel Brazier Flame perched on rampart center
  P.rect(cx - 2, 10, 4, 2, pal.gem);
  P.rect(cx - 1, 8, 2, 3, pal.gemHi);
  P.px(cx, 7, pal.goldHi);

  // Arched Gothic Iron Portcullis Gate + Glowing Arrow Slit
  P.rect(cx - 3, 31, 6, 7, pal.deep);
  P.hline(cx - 2, 30, 4, pal.deep);
  P.vline(cx - 1, 31, 6, pal.goldD);
  P.vline(cx + 1, 31, 6, pal.goldD);
  P.hline(cx - 2, 33, 4, pal.goldD);

  // Glowing arcane arrow slit window
  P.rect(cx - 1, 22, 2, 5, pal.deep);
  P.vline(cx, 23, 3, pal.gem);
  P.px(cx, 23, pal.gemHi);
}

// ==================== 3. KNIGHT: BARDED DESTRIER WAR-CHARGER ====================
function drawKnight(P, pal) {
  const cx = 16;
  drawPlinth(P, pal, cx, 41, 9);

  // Armored chest & muscular arched stallion neck
  const rows = [
    [37, -7, 14],
    [36, -7, 14],
    [35, -7, 13],
    [34, -7, 13],
    [33, -6, 12],
    [32, -6, 12],
    [31, -6, 11],
    [30, -6, 11],
    [29, -5, 11],
    [28, -5, 11],
    [27, -5, 12],
    [26, -5, 13],
    [25, -4, 13],
    [24, -4, 14],
    [23, -3, 14],
    [22, -3, 15], // jawline & muzzle
    [21, -3, 15],
    [20, -4, 14],
    [19, -4, 12],
    [18, -4, 10],
    [17, -4, 8],
    [16, -3, 6],
    [15, -2, 4],
  ];
  for (const [y, dx, w] of rows) {
    P.shadedBar(cx + dx, y, w, pal.hi, pal.mid, pal.shade);
  }

  // Flowing sculpted golden mane along back of arched neck (left)
  for (let y = 14; y <= 33; y++) {
    const mx = y < 20 ? cx - 5 : y < 27 ? cx - 7 : cx - 8;
    P.rect(mx, y, 3, 2, pal.gold);
    P.px(mx, y, pal.goldHi);
    P.px(mx + 2, y + 1, pal.goldD);
  }

  // Alert swept warhorse ears
  P.rect(cx - 2, 11, 2, 4, pal.mid);
  P.px(cx - 2, 11, pal.hi);
  P.rect(cx + 1, 12, 2, 3, pal.shade);

  // Fitted Chamfron Forehead Armor Plate + War-Spire Horn
  P.vline(cx + 4, 16, 4, pal.goldHi);
  P.vline(cx + 5, 17, 5, pal.gold);
  P.vline(cx + 6, 18, 5, pal.goldD);
  // Horn spire projecting forward-up
  P.px(cx + 6, 15, pal.goldHi);
  P.px(cx + 7, 14, pal.goldHi);
  P.px(cx + 8, 13, pal.steelH);

  // Fierce Glowing Visor Eye + Bridle Cheek-Boss + Armored Peytral Chestplate
  P.rect(cx + 2, 19, 2, 2, pal.gem);
  P.px(cx + 2, 19, pal.gemHi);
  P.rect(cx + 7, 23, 2, 2, pal.goldHi); // nostril/bridle stud
  // Heraldic caparison chest plate
  for (let y = 29; y <= 36; y++) {
    P.shadedBar(cx - 2, y, 7, pal.cloth, pal.cloth, pal.clothD);
  }
  P.hline(cx - 2, 29, 7, pal.goldHi);
  P.vline(cx + 1, 30, 6, pal.gold);
}

// ==================== 4. BISHOP: HIGH INQUISITOR / BATTLE-ARCANIST ====================
function drawBishop(P, pal) {
  const cx = 16;
  drawPlinth(P, pal, cx, 41, 8);

  // Sweeping clerical vestment robes
  for (let y = 24; y <= 37; y++) {
    const hw = y > 33 ? 7 : y > 28 ? 6 : 5;
    P.shadedBar(cx - hw, y, hw * 2, pal.cloth, pal.cloth, pal.clothD);
    // Central gold stole sash
    P.rect(cx - 1, y, 2, 1, pal.gold);
    if (y % 3 === 0) P.px(cx - 1, y, pal.goldHi);
  }

  // Sculpted armored mantle shoulders
  P.shadedBar(cx - 8, 22, 16, pal.hi, pal.mid, pal.shade);
  P.shadedBar(cx - 7, 21, 14, pal.goldHi, pal.gold, pal.goldD);
  P.shadedBar(cx - 6, 23, 12, pal.hi, pal.mid, pal.shade);

  // Twin-Peaked Gothic Mitre Hat with open arcane cleft!
  for (let y = 10; y <= 20; y++) {
    const hw = y > 16 ? 5 : y > 13 ? 4 : y > 10 ? 3 : 2;
    P.shadedBar(cx - hw, y, hw * 2, pal.hi, pal.mid, pal.shade);
  }
  // Dark cleft slit & glowing floating teardrop relic inside mitre
  P.vline(cx, 10, 6, pal.deep);
  P.rect(cx - 1, 12, 2, 3, pal.gem);
  P.px(cx - 1, 12, pal.gemHi);
  // Gold mitre headband
  P.shadedBar(cx - 5, 19, 10, pal.goldHi, pal.gold, pal.goldD);

  // Curved Battle-Crosier Arcane Staff on right side
  P.vline(cx + 8, 12, 28, pal.goldD);
  P.vline(cx + 7, 13, 27, pal.gold);
  // Glowing crescent staff head
  P.rect(cx + 6, 7, 4, 2, pal.goldHi);
  P.rect(cx + 9, 8, 2, 4, pal.gold);
  P.rect(cx + 6, 11, 4, 2, pal.gold);
  P.rect(cx + 7, 9, 2, 2, pal.gem);
  P.px(cx + 7, 9, pal.gemHi);
}

// ==================== 5. QUEEN: SOVEREIGN VALKYRIE EMPRESS ====================
function drawQueen(P, pal) {
  const cx = 16;
  drawPlinth(P, pal, cx, 41, 9);

  // Sweeping Multi-Feathered Valkyrie Wings behind shoulders!
  for (let side of [-1, 1]) {
    const c1 = side < 0 ? pal.hi : pal.mid;
    const c2 = side < 0 ? pal.mid : pal.shade;
    for (let i = 0; i < 9; i++) {
      const wx = cx + side * (5 + i);
      const wy = 22 - Math.floor(i * 0.9);
      P.rect(wx, wy, 2, 7 - Math.floor(i * 0.45), i % 2 === 0 ? c1 : c2);
      P.px(wx, wy, pal.goldHi);
    }
  }

  // Regal Armored Gown & Corset
  for (let y = 20; y <= 37; y++) {
    const hw = y > 32 ? 7 : y > 26 ? 5 : y > 23 ? 4 : 6;
    P.shadedBar(cx - hw, y, hw * 2, pal.hi, pal.mid, pal.shade);
    if (y > 26) {
      P.shadedBar(cx - 2, y, 4, pal.cloth, pal.cloth, pal.clothD);
    }
  }
  // Golden girdle & royal collar
  P.shadedBar(cx - 5, 26, 10, pal.goldHi, pal.gold, pal.goldD);
  P.shadedBar(cx - 6, 20, 12, pal.goldHi, pal.gold, pal.goldD);

  // Sovereign Head + 5-Spire Fleur-de-Lis Coronet Crown
  for (let y = 13; y <= 19; y++) {
    P.shadedBar(cx - 4, y, 8, pal.hi, pal.mid, pal.shade);
  }
  P.shadedBar(cx - 5, 13, 10, pal.goldHi, pal.gold, pal.goldD);
  // 5 Crown spires
  P.vline(cx - 5, 9, 4, pal.goldHi);
  P.vline(cx - 2, 8, 5, pal.goldHi);
  P.vline(cx,     6, 7, pal.goldHi);
  P.vline(cx + 2, 8, 5, pal.gold);
  P.vline(cx + 5, 9, 4, pal.goldD);

  // Radiant Sovereign Star-Diamond floating atop crown + chest jewel
  P.rect(cx - 1, 4, 2, 3, pal.gem);
  P.px(cx - 1, 5, pal.gemHi);
  P.rect(cx - 1, 22, 2, 2, pal.gem);
  P.px(cx - 1, 22, pal.gemHi);
}

// ==================== 6. KING: IMPERATOR WARLORD ====================
function drawKing(P, pal) {
  const cx = 16;
  drawPlinth(P, pal, cx, 41, 10);

  // Flowing Royal Mantle Cape behind broad silhouette
  for (let y = 21; y <= 38; y++) {
    const hw = Math.min(11, 6 + Math.floor((y - 20) * 0.32));
    P.shadedBar(cx - hw, y, hw * 2, pal.cloth, pal.cloth, pal.clothD);
  }

  // Heavy Imperial Plate Armor Torso + Broad Domed Pauldrons
  for (let y = 20; y <= 37; y++) {
    const hw = y > 32 ? 7 : y < 25 ? 7 : 6;
    P.shadedBar(cx - hw, y, hw * 2, pal.hi, pal.mid, pal.shade);
  }
  // Massive gilded shoulder pauldrons
  P.rect(cx - 10, 20, 4, 6, pal.gold);
  P.vline(cx - 10, 20, 5, pal.goldHi);
  P.rect(cx + 6, 20, 4, 6, pal.goldD);
  P.vline(cx + 6, 20, 5, pal.gold);

  // Planted Greatsword down the Warlord's center front!
  P.shadedBar(cx - 4, 25, 8, pal.goldHi, pal.gold, pal.goldD); // crossguard
  P.vline(cx - 1, 26, 12, pal.steelH);
  P.vline(cx,     26, 12, pal.steel);
  P.vline(cx + 1, 26, 12, pal.shade);
  P.rect(cx - 1, 22, 2, 3, pal.goldD); // hilt
  P.px(cx, 25, pal.gem); // pommel/guard gem

  // Imperial Helm + Closed Arched Crown + Glowing Cross Pattée Finial!
  for (let y = 13; y <= 19; y++) {
    P.shadedBar(cx - 5, y, 10, pal.hi, pal.mid, pal.shade);
  }
  // Glowing sovereign eyes behind crown visor
  P.hline(cx - 3, 17, 6, pal.deep);
  P.px(cx - 2, 17, pal.gemHi);
  P.px(cx + 1, 17, pal.gem);

  // Ornate Crown Circlet + Closed Arches
  P.shadedBar(cx - 6, 12, 12, pal.goldHi, pal.gold, pal.goldD);
  P.shadedBar(cx - 5, 11, 10, pal.cloth, pal.cloth, pal.clothD);
  P.shadedBar(cx - 4, 10, 8, pal.goldHi, pal.gold, pal.goldD);
  P.px(cx - 3, 12, pal.gem);
  P.px(cx + 2, 12, pal.gem);

  // Tall Flared Gothic Cross Pattée topping the Crown!
  P.rect(cx - 1, 3, 2, 7, pal.goldHi);
  P.rect(cx - 3, 5, 6, 2, pal.goldHi);
  P.vline(cx + 1, 3, 7, pal.goldD);
  P.px(cx, 5, pal.gemHi); // cross heart jewel
}

export function getPixelPieceTexture(type, color) {
  const key = `px_piece_${type}_${color}`;
  if (spriteTexCache.has(key)) return spriteTexCache.get(key);

  const { c, ctx } = makePixelCanvas(32, 44);
  const P = makePainter(ctx);
  const pal = PALETTES[color === 'b' ? 'b' : 'w'];

  switch (type) {
    case 'p': drawPawn(P, pal); break;
    case 'r': drawRook(P, pal); break;
    case 'n': drawKnight(P, pal); break;
    case 'b': drawBishop(P, pal); break;
    case 'q': drawQueen(P, pal); break;
    case 'k': drawKing(P, pal); break;
    default:  drawPawn(P, pal); break;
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

// Crisp Pixel-Art Oval Cast Shadow Texture (zero GPU shadow-map pass needed in HD-2D!)
function getPixelShadowMat() {
  if (sharedShadowMat) return sharedShadowMat;
  const { c, ctx } = makePixelCanvas(16, 16);
  ctx.fillStyle = 'rgba(10, 12, 18, 0.58)';
  ctx.fillRect(3, 4, 10, 8);
  ctx.fillRect(2, 5, 12, 6);
  ctx.fillRect(4, 3, 8, 10);
  ctx.fillStyle = 'rgba(6, 8, 14, 0.78)';
  ctx.fillRect(4, 5, 8, 6);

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

// Build an ultra-lightweight upright 2-triangle HD-2D Pixel Warrior Sprite (12 cached shared materials!)
export function buildPixelPieceMesh(type, color, { includeShadow = true } = {}) {
  const group = new THREE.Group();
  const matKey = `${type}_${color}`;
  let mat = spriteMatCache.get(matKey);
  if (!mat) {
    const tex = getPixelPieceTexture(type, color);
    mat = new THREE.MeshBasicMaterial({
      map: tex,
      transparent: true,
      alphaTest: 0.45,
      side: THREE.DoubleSide,
    });
    spriteMatCache.set(matKey, mat);
  }

  if (!sharedSpriteGeo) {
    // Anchor bottom center at y = 0 so scale/breathing/bobbing pivots cleanly at the boots!
    sharedSpriteGeo = new THREE.PlaneGeometry(1.02, 1.40);
    sharedSpriteGeo.translate(0, 0.70, 0);
  }

  const heightScale = type === 'k' ? 1.18 : type === 'q' ? 1.10 : type === 'b' ? 1.02 : type === 'p' ? 0.88 : 0.98;
  const sprite = new THREE.Mesh(sharedSpriteGeo, mat);
  sprite.scale.setScalar(heightScale);
  sprite.userData.isPiecePart = true;
  group.add(sprite);

  if (includeShadow) {
    if (!sharedShadowGeo) {
      sharedShadowGeo = new THREE.PlaneGeometry(0.84, 0.58);
      sharedShadowGeo.rotateX(-Math.PI / 2);
    }
    const shadow = new THREE.Mesh(sharedShadowGeo, getPixelShadowMat());
    shadow.position.set(0.06, 0.012, -0.04);
    group.add(shadow);
  }

  group.userData = {
    type,
    color,
    isPixelSprite: true,
    spriteMesh: sprite,
    spriteBaseScale: heightScale,
    height: 1.4 * heightScale,
    baseRotationY: 0,
  };

  return group;
}

// 1-quad pixel afterimage for Knight barrel-leaps in HD-2D mode
export function buildPixelGhostSilhouette(type, color, tintHex) {
  const group = new THREE.Group();
  const tex = getPixelPieceTexture(type, color);
  if (!sharedSpriteGeo) {
    sharedSpriteGeo = new THREE.PlaneGeometry(1.02, 1.40);
    sharedSpriteGeo.translate(0, 0.70, 0);
  }
  const ghostMat = new THREE.MeshBasicMaterial({
    map: tex,
    color: tintHex,
    transparent: true,
    opacity: 0.55,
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

// 3-frame hand-crafted 16x24 Animated Pixel Torch Flame Sprites for Songs of Conquest corner braziers!
export function getPixelFlameTextures() {
  if (flameTextures) return flameTextures;
  flameTextures = [0, 1, 2].map((frame) => {
    const { c, ctx } = makePixelCanvas(16, 24);
    const P = makePainter(ctx);
    const sway = frame === 0 ? 0 : frame === 1 ? 1 : -1;

    // Outer deep orange-crimson flame envelope
    P.rect(4, 15, 8, 6, '#d94826');
    P.rect(5 + sway, 10, 6, 6, '#e86825');
    P.rect(6 + sway, 6, 4, 5, '#f2902e');
    P.rect(7 + sway, 3 + (frame === 1 ? 1 : 0), 2, 4, '#ffba3b');
    // Inner glowing golden core
    P.rect(5, 16, 6, 4, '#ffbd3d');
    P.rect(6 + sway, 12, 4, 5, '#ffe678');
    P.rect(7, 15, 2, 4, '#fffbe0');
    // Floating pixel ember sparks
    P.px(4 - sway, 5 + frame, '#ffd15c');
    P.px(11 + sway, 7 - frame, '#ff8d3b');

    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace;
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.generateMipmaps = false;
    return tex;
  });
  return flameTextures;
}

export function preloadAllPixelSprites() {
  for (const t of ['p', 'r', 'n', 'b', 'q', 'k']) {
    getPixelPieceTexture(t, 'w');
    getPixelPieceTexture(t, 'b');
  }
  getPixelFlameTextures();
}
