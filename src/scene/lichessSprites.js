import * as THREE from 'three';

// ChivalryChess v2.9 — Ultra-Crisp 256x256 High-DPI Grandmaster Staunton Vector Piece Set for Lichess Mode!
// Anti-aliased smooth Bézier silhouettes with warm studio directional gradients, refined inner engraving,
// and soft contact drop shadow so Lichess Tournament Mode looks razor-sharp at 2K/4K & 120Hz!

const texCache = new Map();
const matCache = new Map();
let sharedPlaneGeo = null;

function makePieceCanvas(type, color) {
  const S = 256;
  const c = document.createElement('canvas');
  c.width = S;
  c.height = S;
  const ctx = c.getContext('2d');
  ctx.imageSmoothingEnabled = true;

  const isW = color !== 'b';

  // Studio Grandmaster Palette (Warm Ivory-Champagne vs Rich Obsidian-Graphite with Antique Gold/Silver accents)
  const mainGrad = ctx.createLinearGradient(56, 36, 206, 224);
  if (isW) {
    mainGrad.addColorStop(0.0, '#fffdf7');
    mainGrad.addColorStop(0.45, '#f2e8d4');
    mainGrad.addColorStop(0.82, '#d9c8a8');
    mainGrad.addColorStop(1.0, '#bda783');
  } else {
    mainGrad.addColorStop(0.0, '#5a6378');
    mainGrad.addColorStop(0.32, '#343b4a');
    mainGrad.addColorStop(0.75, '#1d212b');
    mainGrad.addColorStop(1.0, '#101218');
  }

  const hiStroke = isW ? 'rgba(255, 255, 255, 0.85)' : 'rgba(205, 218, 245, 0.45)';
  const innerLine = isW ? '#42392f' : '#d8c398';
  const outline = isW ? '#1d1a16' : '#090b10';
  const accentFill = isW ? '#d4a64a' : '#d69e44';

  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';

  // Soft studio contact drop shadow underneath pedestal
  ctx.save();
  const shGrad = ctx.createRadialGradient(128, 226, 10, 128, 226, 86);
  shGrad.addColorStop(0, 'rgba(0, 0, 0, 0.42)');
  shGrad.addColorStop(0.65, 'rgba(0, 0, 0, 0.16)');
  shGrad.addColorStop(1, 'rgba(0, 0, 0, 0)');
  ctx.fillStyle = shGrad;
  ctx.beginPath();
  ctx.ellipse(128, 226, 84, 18, 0, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();

  const fillAndStroke = (lineWidth = 6.2) => {
    ctx.fillStyle = mainGrad;
    ctx.fill();
    ctx.lineWidth = lineWidth;
    ctx.strokeStyle = outline;
    ctx.stroke();
  };

  const drawBasePedestal = (yBot = 224, halfW = 76) => {
    ctx.beginPath();
    ctx.moveTo(128 - halfW, yBot);
    ctx.quadraticCurveTo(128, yBot + 8, 128 + halfW, yBot);
    ctx.lineTo(128 + halfW - 6, yBot - 20);
    ctx.quadraticCurveTo(128, yBot - 14, 128 - halfW + 6, yBot - 20);
    ctx.closePath();
    fillAndStroke(6);

    // Subtle specular base band
    ctx.beginPath();
    ctx.moveTo(128 - halfW + 10, yBot - 10);
    ctx.quadraticCurveTo(128, yBot - 4, 128 + halfW - 10, yBot - 10);
    ctx.strokeStyle = innerLine;
    ctx.lineWidth = 2.8;
    ctx.stroke();
  };

  if (type === 'p') {
    // Classic Tournament Staunton Pawn — balanced spherical finial, crisp collar, sweeping stem!
    ctx.beginPath();
    ctx.moveTo(64, 222);
    ctx.quadraticCurveTo(128, 230, 192, 222);
    ctx.bezierCurveTo(186, 194, 162, 178, 152, 158);
    ctx.bezierCurveTo(146, 144, 145, 130, 150, 118);
    ctx.lineTo(106, 118);
    ctx.bezierCurveTo(111, 130, 110, 144, 104, 158);
    ctx.bezierCurveTo(94, 178, 70, 194, 64, 222);
    ctx.closePath();
    fillAndStroke(6.5);

    // Sculpted collar ring
    ctx.beginPath();
    ctx.ellipse(128, 118, 34, 10, 0, 0, Math.PI * 2);
    fillAndStroke(5.5);

    // Crown sphere
    ctx.beginPath();
    ctx.arc(128, 82, 33, 0, Math.PI * 2);
    fillAndStroke(6.5);

    // Crisp rim highlight on sphere & stem
    ctx.beginPath();
    ctx.arc(118, 72, 13, Math.PI * 1.05, Math.PI * 1.65);
    ctx.strokeStyle = hiStroke;
    ctx.lineWidth = 5;
    ctx.stroke();

    ctx.beginPath();
    ctx.moveTo(80, 206);
    ctx.quadraticCurveTo(128, 214, 176, 206);
    ctx.strokeStyle = innerLine;
    ctx.lineWidth = 3;
    ctx.stroke();
  } else if (type === 'r') {
    // Grandmaster Rook — crisp crenellations, beveled parapet, tapered fortress shaft!
    ctx.beginPath();
    ctx.moveTo(58, 222);
    ctx.lineTo(198, 222);
    ctx.lineTo(190, 196);
    ctx.lineTo(174, 184);
    ctx.lineTo(168, 108);
    ctx.lineTo(186, 92);
    ctx.lineTo(186, 52);
    ctx.lineTo(162, 52);
    ctx.lineTo(162, 70);
    ctx.lineTo(142, 70);
    ctx.lineTo(142, 52);
    ctx.lineTo(114, 52);
    ctx.lineTo(114, 70);
    ctx.lineTo(94, 70);
    ctx.lineTo(94, 52);
    ctx.lineTo(70, 52);
    ctx.lineTo(70, 92);
    ctx.lineTo(88, 108);
    ctx.lineTo(82, 184);
    ctx.lineTo(66, 196);
    ctx.closePath();
    fillAndStroke(6.5);

    // Architectural masonry horizontal bands
    ctx.strokeStyle = innerLine;
    ctx.lineWidth = 3.2;
    for (const [x1, x2, y] of [[74, 182, 92], [88, 168, 108], [82, 174, 184], [68, 188, 198]]) {
      ctx.beginPath();
      ctx.moveTo(x1, y);
      ctx.lineTo(x2, y);
      ctx.stroke();
    }
    // Subtle vertical light sheen
    ctx.beginPath();
    ctx.moveTo(98, 118);
    ctx.lineTo(94, 174);
    ctx.strokeStyle = hiStroke;
    ctx.lineWidth = 5.5;
    ctx.stroke();
  } else if (type === 'n') {
    // Sculpted Staunton Warhorse Knight — dramatic arched neck, carved mane, expressive eye & bridle!
    drawBasePedestal(224, 74);

    ctx.beginPath();
    ctx.moveTo(74, 206);
    ctx.bezierCurveTo(72, 166, 98, 146, 110, 128);
    ctx.bezierCurveTo(96, 132, 76, 144, 62, 140);
    ctx.bezierCurveTo(50, 136, 48, 120, 58, 110);
    ctx.bezierCurveTo(70, 94, 86, 76, 102, 58);
    // Pointed ears
    ctx.lineTo(106, 36);
    ctx.lineTo(124, 50);
    ctx.lineTo(138, 34);
    ctx.lineTo(146, 52);
    // Sweeping crested mane down back of neck
    ctx.bezierCurveTo(186, 68, 202, 118, 194, 168);
    ctx.bezierCurveTo(190, 184, 186, 196, 184, 206);
    ctx.closePath();
    fillAndStroke(6.5);

    // Mane contour wave line
    ctx.beginPath();
    ctx.moveTo(144, 64);
    ctx.bezierCurveTo(176, 86, 184, 132, 172, 192);
    ctx.strokeStyle = innerLine;
    ctx.lineWidth = 3.5;
    ctx.stroke();

    // Sculpted eye & nostril
    ctx.fillStyle = innerLine;
    ctx.beginPath();
    ctx.ellipse(98, 86, 6.5, 4.5, -0.3, 0, Math.PI * 2);
    ctx.fill();
    ctx.beginPath();
    ctx.arc(68, 123, 3.8, 0, Math.PI * 2);
    ctx.fill();

    // Jawline & brow highlight
    ctx.beginPath();
    ctx.moveTo(86, 108);
    ctx.quadraticCurveTo(116, 114, 132, 96);
    ctx.strokeStyle = innerLine;
    ctx.lineWidth = 2.8;
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(76, 96);
    ctx.quadraticCurveTo(94, 72, 112, 58);
    ctx.strokeStyle = hiStroke;
    ctx.lineWidth = 4.5;
    ctx.stroke();
  } else if (type === 'b') {
    // Classic Staunton Mitre Bishop — sculpted cleft dome, finial orb, crossed stole & ribbons!
    drawBasePedestal(224, 74);

    // Tapered stem + flowing ribbons
    ctx.beginPath();
    ctx.moveTo(82, 206);
    ctx.bezierCurveTo(96, 176, 104, 160, 104, 146);
    ctx.lineTo(152, 146);
    ctx.bezierCurveTo(152, 160, 160, 176, 174, 206);
    ctx.closePath();
    fillAndStroke(6);

    // Mitre collar
    ctx.beginPath();
    ctx.ellipse(128, 146, 36, 10, 0, 0, Math.PI * 2);
    fillAndStroke(5.5);

    // Iconic cleft Bishop Mitre head
    ctx.beginPath();
    ctx.moveTo(96, 140);
    ctx.bezierCurveTo(78, 110, 92, 66, 128, 48);
    ctx.bezierCurveTo(164, 66, 178, 110, 160, 140);
    ctx.closePath();
    fillAndStroke(6.5);

    // Mitre diagonal slash + cross engraving
    ctx.beginPath();
    ctx.moveTo(148, 72);
    ctx.lineTo(126, 98);
    ctx.strokeStyle = outline;
    ctx.lineWidth = 6.5;
    ctx.stroke();

    ctx.strokeStyle = innerLine;
    ctx.lineWidth = 4.2;
    ctx.beginPath();
    ctx.moveTo(128, 96);
    ctx.lineTo(128, 126);
    ctx.moveTo(114, 110);
    ctx.lineTo(142, 110);
    ctx.stroke();

    // Top finial pearl
    ctx.beginPath();
    ctx.arc(128, 37, 13, 0, Math.PI * 2);
    fillAndStroke(5.5);

    // Highlight sheen
    ctx.beginPath();
    ctx.moveTo(100, 112);
    ctx.quadraticCurveTo(102, 82, 118, 66);
    ctx.strokeStyle = hiStroke;
    ctx.lineWidth = 4.5;
    ctx.stroke();
  } else if (type === 'q') {
    // Sovereign Grandmaster Queen — 5-spire imperial coronet with pearl finials & graceful waist!
    drawBasePedestal(224, 78);

    // Sweeping 5-pointed Queen Crown Body
    ctx.beginPath();
    ctx.moveTo(74, 204);
    ctx.lineTo(52, 86);
    ctx.lineTo(94, 134);
    ctx.lineTo(90, 66);
    ctx.lineTo(116, 124);
    ctx.lineTo(128, 56);
    ctx.lineTo(140, 124);
    ctx.lineTo(166, 66);
    ctx.lineTo(162, 134);
    ctx.lineTo(204, 86);
    ctx.lineTo(182, 204);
    ctx.closePath();
    fillAndStroke(6.5);

    // 5 Crown Finial Pearls
    const tips = [[52, 76], [90, 56], [128, 46], [166, 56], [204, 76]];
    for (const [tx, ty] of tips) {
      ctx.beginPath();
      ctx.arc(tx, ty, 11, 0, Math.PI * 2);
      fillAndStroke(5);
    }

    // Jeweled coronet bands
    ctx.strokeStyle = innerLine;
    ctx.lineWidth = 3.5;
    ctx.beginPath();
    ctx.moveTo(76, 174);
    ctx.quadraticCurveTo(128, 186, 180, 174);
    ctx.moveTo(74, 190);
    ctx.quadraticCurveTo(128, 202, 182, 190);
    ctx.stroke();

    // Central crown jewel diamond
    ctx.fillStyle = accentFill;
    ctx.beginPath();
    ctx.moveTo(128, 142);
    ctx.lineTo(138, 154);
    ctx.lineTo(128, 166);
    ctx.lineTo(118, 154);
    ctx.closePath();
    ctx.fill();
    ctx.strokeStyle = outline;
    ctx.lineWidth = 2.5;
    ctx.stroke();
  } else if (type === 'k') {
    // Sovereign Grandmaster King — bold Imperial Cross, twin arched crown lobes & stately pedestal!
    drawBasePedestal(224, 80);

    // Imperial Cross Finial
    ctx.beginPath();
    ctx.moveTo(120, 74);
    ctx.lineTo(120, 46);
    ctx.lineTo(100, 46);
    ctx.lineTo(100, 32);
    ctx.lineTo(120, 32);
    ctx.lineTo(120, 16);
    ctx.lineTo(136, 16);
    ctx.lineTo(136, 32);
    ctx.lineTo(156, 32);
    ctx.lineTo(156, 46);
    ctx.lineTo(136, 46);
    ctx.lineTo(136, 74);
    ctx.closePath();
    ctx.fillStyle = isW ? mainGrad : accentFill;
    ctx.fill();
    ctx.lineWidth = 5.5;
    ctx.strokeStyle = outline;
    ctx.stroke();

    // Twin Regal Arched Crown Lobes + Central Shield
    ctx.beginPath();
    ctx.moveTo(72, 204);
    ctx.bezierCurveTo(46, 152, 46, 94, 88, 86);
    ctx.bezierCurveTo(108, 82, 122, 96, 128, 114);
    ctx.bezierCurveTo(134, 96, 148, 82, 168, 86);
    ctx.bezierCurveTo(210, 94, 210, 152, 184, 204);
    ctx.closePath();
    fillAndStroke(6.5);

    // Central crown arch lobe
    ctx.beginPath();
    ctx.moveTo(110, 166);
    ctx.bezierCurveTo(104, 110, 112, 74, 128, 70);
    ctx.bezierCurveTo(144, 74, 152, 110, 146, 166);
    ctx.closePath();
    fillAndStroke(5.5);

    // Band curves & center emblem
    ctx.strokeStyle = innerLine;
    ctx.lineWidth = 3.5;
    ctx.beginPath();
    ctx.moveTo(74, 174);
    ctx.quadraticCurveTo(128, 188, 182, 174);
    ctx.moveTo(72, 190);
    ctx.quadraticCurveTo(128, 204, 184, 190);
    ctx.stroke();

    ctx.beginPath();
    ctx.moveTo(72, 116);
    ctx.quadraticCurveTo(68, 144, 84, 168);
    ctx.strokeStyle = hiStroke;
    ctx.lineWidth = 4.5;
    ctx.stroke();
  }

  return c;
}

export function getLichessPieceTexture(type, color) {
  const key = `li256_${type}_${color}`;
  if (texCache.has(key)) return texCache.get(key);
  const canvas = makePieceCanvas(type, color);
  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.anisotropy = 8;
  tex.generateMipmaps = true;
  tex.minFilter = THREE.LinearMipmapLinearFilter;
  tex.magFilter = THREE.LinearFilter;
  tex.needsUpdate = true;
  texCache.set(key, tex);
  return tex;
}

export function buildLichessPieceMesh(type, color) {
  const group = new THREE.Group();
  const key = `${type}_${color}`;
  let mat = matCache.get(key);
  if (!mat) {
    mat = new THREE.MeshBasicMaterial({
      map: getLichessPieceTexture(type, color),
      transparent: true,
      alphaTest: 0.04,
      depthWrite: false,
    });
    matCache.set(key, mat);
  }

  if (!sharedPlaneGeo) {
    sharedPlaneGeo = new THREE.PlaneGeometry(0.92, 0.92);
    sharedPlaneGeo.rotateX(-Math.PI / 2);
  }

  const sprite = new THREE.Mesh(sharedPlaneGeo, mat);
  sprite.position.y = 0.045;
  sprite.renderOrder = 6;
  sprite.userData.isPiecePart = true;
  group.add(sprite);

  group.userData = {
    type,
    color,
    isLichessSprite: true,
    spriteMesh: sprite,
    height: 0.35,
    baseRotationY: 0,
  };
  return group;
}
