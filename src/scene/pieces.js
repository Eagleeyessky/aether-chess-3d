import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';
import { createArmorMaps, createContactShadowTexture } from './textures.js';

// CROWNBREAKER v2.4 — Asymmetrical Historical 3D Warrior Miniatures
// WHITE (Western European Kingdom):
//   Pawn: Western European Infantry Soldier | Rook: European Stone Fortress Tower
//   Knight: Mounted Western Knight on Horse | Bishop: Western Priest / Cleric
//   Queen: Western Sovereign Queen          | King: Western Sovereign King
// BLACK (Ottoman / Steppe / Corsair Empire):
//   Pawn: Corsair Pirate                    | Rook: Scythed Armored War Chariot
//   Knight: Steppe Cossack Horseman         | Bishop: Hooded Dark Inquisitor
//   Queen: Steppe Empress Khatun (Boqta)    | King: Ottoman Sultan (Kavuk & Kilij)
// All 12 blueprints merge cleanly into <= 5 draw calls per piece (zero FPS loss at 120Hz!).

const blueprintCache = new Map();
const mergedBlueprintCache = new Map();

function smoothLathe(points, segments = 28) {
  const vecs = points.map(([x, y]) => new THREE.Vector2(x, y));
  const geo = new THREE.LatheGeometry(vecs, segments);
  geo.computeVertexNormals();
  return geo;
}

function extrudeCentered(shape, depth, bevelThickness = 0.015, bevelSize = 0.012, bevelSegments = 2, curveSegments = 14) {
  const geo = new THREE.ExtrudeGeometry(shape, {
    depth,
    bevelEnabled: true,
    bevelThickness,
    bevelSize,
    bevelSegments,
    curveSegments,
  });
  geo.translate(0, 0, -depth * 0.5);
  geo.computeVertexNormals();
  return geo;
}

function getPauldronGeo() {
  if (blueprintCache.has('_pauldron')) return blueprintCache.get('_pauldron');
  const geo = new THREE.SphereGeometry(0.11, 14, 10, 0, Math.PI * 2, 0, Math.PI * 0.56);
  geo.computeVertexNormals();
  blueprintCache.set('_pauldron', geo);
  return geo;
}

function getCurvedBladeGeo(length = 0.72, curve = 0.14, width = 0.042) {
  const key = `_blade_${length}_${curve}_${width}`;
  if (blueprintCache.has(key)) return blueprintCache.get(key);
  const s = new THREE.Shape();
  s.moveTo(-width * 0.45, 0);
  s.quadraticCurveTo(curve * 0.45 + width * 0.55, length * 0.52, curve + width * 0.12, length);
  s.quadraticCurveTo(curve * 0.25 - width * 0.48, length * 0.58, -width * 0.45, 0);
  const geo = extrudeCentered(s, 0.014, 0.004, 0.004, 1, 14);
  blueprintCache.set(key, geo);
  return geo;
}

// Reusable base plinth for mounted/chariot units
function getPlinthGeo(radius = 0.37) {
  const key = `_plinth_${radius}`;
  if (blueprintCache.has(key)) return blueprintCache.get(key);
  const geo = smoothLathe([
    [0.0, 0.0],
    [radius, 0.0],
    [radius + 0.006, 0.042],
    [radius - 0.03, 0.072],
    [radius - 0.018, 0.10],
    [radius - 0.055, 0.135],
    [0.0, 0.138],
  ], 28);
  blueprintCache.set(key, geo);
  return geo;
}

// ============================================================================
// 1A. WHITE PAWN: WESTERN EUROPEAN INFANTRY SOLDIER (Kettle Helm, Shield & Halberd)
// ============================================================================
function getWhitePawnBlueprint() {
  if (blueprintCache.has('p_w')) return blueprintCache.get('p_w');

  const body = smoothLathe([
    [0.0, 0.0], [0.33, 0.0], [0.335, 0.04], [0.295, 0.07], [0.305, 0.095],
    [0.24, 0.15], [0.22, 0.26], [0.15, 0.40], [0.175, 0.44], [0.16, 0.47],
    [0.205, 0.60], [0.185, 0.67], [0.115, 0.72], [0.118, 0.84], [0.095, 0.90], [0.0, 0.91],
  ], 26);

  // Iconic wide-brimmed European kettle / morion infantry helmet!
  const helmDome = new THREE.SphereGeometry(0.155, 18, 12, 0, Math.PI * 2, 0, Math.PI * 0.58);
  const helmBrim = new THREE.CylinderGeometry(0.16, 0.245, 0.055, 22, 1, false);
  const helmCrest = new THREE.BoxGeometry(0.026, 0.09, 0.26);

  // Heraldic heater shield + embossed gold cross
  const shieldShape = new THREE.Shape();
  shieldShape.moveTo(0, -0.24);
  shieldShape.bezierCurveTo(0.13, -0.15, 0.17, -0.02, 0.165, 0.16);
  shieldShape.quadraticCurveTo(0.08, 0.21, 0, 0.22);
  shieldShape.quadraticCurveTo(-0.08, 0.21, -0.165, 0.16);
  shieldShape.bezierCurveTo(-0.17, -0.02, -0.13, -0.15, 0, -0.24);
  const shieldGeo = extrudeCentered(shieldShape, 0.036, 0.012, 0.010, 2, 14);
  const crossV = new THREE.BoxGeometry(0.036, 0.28, 0.024);
  const crossH = new THREE.BoxGeometry(0.19, 0.036, 0.024);

  // Royal blue infantry tabard front & back skirt
  const tabardGeo = new THREE.BoxGeometry(0.22, 0.34, 0.26);

  // European Halberd polearm
  const shaftGeo = new THREE.CylinderGeometry(0.015, 0.019, 1.24, 10);
  const axeShape = new THREE.Shape();
  axeShape.moveTo(0, -0.11);
  axeShape.quadraticCurveTo(0.14, -0.07, 0.15, 0.02);
  axeShape.quadraticCurveTo(0.12, 0.10, 0, 0.13);
  axeShape.lineTo(0.02, 0.29);
  axeShape.lineTo(-0.025, 0.12);
  axeShape.lineTo(-0.10, 0.03);
  axeShape.lineTo(-0.02, -0.02);
  axeShape.closePath();
  const halberdGeo = extrudeCentered(axeShape, 0.014, 0.004, 0.004, 1, 10);
  halberdGeo.rotateY(Math.PI / 2);

  const pauldron = getPauldronGeo();
  const belt = new THREE.TorusGeometry(0.17, 0.018, 8, 22);
  const boss = new THREE.OctahedronGeometry(0.038, 0);

  const res = {
    height: 1.38,
    parts: [
      { geo: body, mat: 'body' },
      { geo: tabardGeo, pos: [0, 0.31, 0], mat: 'cloth' },
      { geo: belt, pos: [0, 0.44, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      // Kettle helmet dome + wide sloped brim + ridge comb
      { geo: helmDome, pos: [0, 0.85, 0], mat: 'armor' },
      { geo: helmBrim, pos: [0, 0.86, 0], mat: 'armor' },
      { geo: helmCrest, pos: [0, 0.99, 0], mat: 'accent' },
      // Layered pauldrons
      { geo: pauldron, pos: [-0.18, 0.62, 0], rot: [0, 0, 0.52], mat: 'armor' },
      { geo: pauldron, pos: [0.18, 0.62, 0], rot: [0, 0, -0.52], mat: 'armor' },
      // Embossed cross heater shield
      { geo: shieldGeo, pos: [-0.05, 0.46, 0.22], rot: [-0.12, -0.22, 0], mat: 'armor' },
      { geo: crossV, pos: [-0.055, 0.47, 0.244], rot: [-0.12, -0.22, 0], mat: 'accent' },
      { geo: crossH, pos: [-0.055, 0.50, 0.242], rot: [-0.12, -0.22, 0], mat: 'accent' },
      { geo: boss, pos: [-0.055, 0.50, 0.256], mat: 'core' },
      // Upright halberd
      { geo: shaftGeo, pos: [0.23, 0.64, 0.02], rot: [0.04, 0, -0.05], mat: 'accent' },
      { geo: halberdGeo, pos: [0.26, 1.18, 0.04], rot: [0.04, 0, -0.05], mat: 'armor' },
    ],
  };
  blueprintCache.set('p_w', res);
  return res;
}

// ============================================================================
// 1B. BLACK PAWN: CORSAIR PIRATE (Tricorne Hat, Crimson Sash, Buckler & Cutlass!)
// ============================================================================
function getBlackPawnBlueprint() {
  if (blueprintCache.has('p_b')) return blueprintCache.get('p_b');

  const body = smoothLathe([
    [0.0, 0.0], [0.33, 0.0], [0.335, 0.04], [0.295, 0.07], [0.305, 0.095],
    [0.24, 0.15], [0.22, 0.28], [0.155, 0.42], [0.185, 0.46], [0.165, 0.49],
    [0.21, 0.62], [0.175, 0.69], [0.11, 0.74], [0.128, 0.84], [0.095, 0.91], [0.0, 0.92],
  ], 26);

  // Iconic 3-cornered Tricorne Pirate Hat!
  const hatCrown = new THREE.CylinderGeometry(0.115, 0.14, 0.15, 16);
  const brimFlap = new THREE.BoxGeometry(0.32, 0.11, 0.032);
  const hatTrim = new THREE.TorusGeometry(0.15, 0.015, 8, 18);
  const hatBadge = new THREE.OctahedronGeometry(0.042, 0);
  const hatFeather = new THREE.ConeGeometry(0.038, 0.24, 8);

  // Crimson waist sash + trailing sash tail + open pirate coat lapels
  const sashRing = new THREE.TorusGeometry(0.18, 0.034, 10, 22);
  const sashTail = new THREE.BoxGeometry(0.075, 0.26, 0.032);
  const coatSkirt = new THREE.CylinderGeometry(0.19, 0.26, 0.30, 16, 1, false, -Math.PI * 0.8, Math.PI * 1.6);
  const bandana = new THREE.TorusGeometry(0.125, 0.022, 8, 18);

  // Studded pirate buckler shield
  const buckler = new THREE.CylinderGeometry(0.16, 0.16, 0.035, 18);
  const bucklerBoss = new THREE.SphereGeometry(0.055, 10, 8);

  // Raised curved Corsair Cutlass Saber + hand-guard basket
  const cutlass = getCurvedBladeGeo(0.62, 0.15, 0.052);
  const grip = new THREE.CylinderGeometry(0.018, 0.020, 0.15, 8);
  const guard = new THREE.TorusGeometry(0.052, 0.013, 8, 14, Math.PI * 1.25);

  const res = {
    height: 1.36,
    parts: [
      { geo: body, mat: 'body' },
      { geo: coatSkirt, pos: [0, 0.29, 0], rot: [0, Math.PI, 0], mat: 'cloth' },
      { geo: sashRing, pos: [0, 0.45, 0], rot: [Math.PI / 2, 0, 0], mat: 'cloth' },
      { geo: sashTail, pos: [-0.15, 0.31, 0.08], rot: [0.1, 0.3, -0.25], mat: 'cloth' },
      { geo: bandana, pos: [0, 0.86, 0], rot: [Math.PI / 2 + 0.12, 0, 0], mat: 'cloth' },
      // Tricorne pirate hat (3 upturned flaps at 120 deg intervals + plume + emblem)
      { geo: hatCrown, pos: [0, 0.94, 0], mat: 'body' },
      { geo: brimFlap, pos: [0, 0.92, 0.145], rot: [0.22, 0, 0], mat: 'armor' },
      { geo: brimFlap, pos: [-0.135, 0.92, -0.075], rot: [0.22, -Math.PI * 2 / 3, 0], mat: 'armor' },
      { geo: brimFlap, pos: [0.135, 0.92, -0.075], rot: [0.22, Math.PI * 2 / 3, 0], mat: 'armor' },
      { geo: hatTrim, pos: [0, 0.90, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      { geo: hatBadge, pos: [0, 0.95, 0.17], mat: 'core' },
      { geo: hatFeather, pos: [0.14, 1.07, -0.04], rot: [-0.25, 0, -0.45], mat: 'cloth' },
      // Round studded pirate buckler
      { geo: buckler, pos: [-0.21, 0.50, 0.10], rot: [Math.PI / 2, 0, 0.45], mat: 'armor' },
      { geo: bucklerBoss, pos: [-0.23, 0.50, 0.12], mat: 'accent' },
      // Raised curved cutlass saber
      { geo: grip, pos: [0.22, 0.55, 0.08], rot: [0.35, 0, -0.32], mat: 'accent' },
      { geo: guard, pos: [0.23, 0.58, 0.11], rot: [0.35, 0.4, -0.32], mat: 'accent' },
      { geo: cutlass, pos: [0.24, 0.62, 0.10], rot: [0.25, 0.25, -0.36], mat: 'armor' },
    ],
  };
  blueprintCache.set('p_b', res);
  return res;
}

// ============================================================================
// 2A. WHITE ROOK: EUROPEAN STONE FORTRESS TOWER (Corner Turrets, Portcullis & Merlons)
// ============================================================================
function getWhiteRookBlueprint() {
  if (blueprintCache.has('r_w')) return blueprintCache.get('r_w');

  const body = smoothLathe([
    [0.0, 0.0], [0.375, 0.0], [0.38, 0.042], [0.34, 0.078], [0.35, 0.105],
    [0.31, 0.17], [0.265, 0.24], [0.245, 0.52], [0.235, 0.80],
    [0.275, 0.87], [0.318, 0.93], [0.33, 1.02], [0.318, 1.09],
    [0.23, 1.09], [0.22, 0.97], [0.0, 0.97],
  ], 28);

  const buttressShape = new THREE.Shape();
  buttressShape.moveTo(0, 0);
  buttressShape.lineTo(0.11, 0);
  buttressShape.quadraticCurveTo(0.085, 0.34, 0.035, 0.68);
  buttressShape.lineTo(0, 0.68);
  buttressShape.closePath();
  const buttressGeo = extrudeCentered(buttressShape, 0.058, 0.01, 0.01, 2, 10);

  const merlonGeo = new THREE.BoxGeometry(0.125, 0.16, 0.088);
  const merlonCap = new THREE.BoxGeometry(0.145, 0.032, 0.102);
  const turretShaft = new THREE.CylinderGeometry(0.068, 0.078, 0.86, 12);
  const turretRoof = new THREE.ConeGeometry(0.086, 0.20, 12);
  const portcullisArch = new THREE.TorusGeometry(0.105, 0.022, 8, 14, Math.PI);
  const gateBar = new THREE.CylinderGeometry(0.010, 0.010, 0.24, 6);
  const slitGeo = new THREE.BoxGeometry(0.04, 0.20, 0.05);
  const ringGeo = new THREE.TorusGeometry(0.28, 0.018, 8, 28);
  const bannerPole = new THREE.CylinderGeometry(0.012, 0.014, 0.42, 8);
  const bannerFlag = new THREE.BoxGeometry(0.22, 0.14, 0.018);

  const parts = [
    { geo: body, mat: 'body' },
    { geo: ringGeo, pos: [0, 0.88, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: ringGeo, pos: [0, 0.24, 0], rot: [Math.PI / 2, 0, 0], scale: [1.05, 1.05, 1], mat: 'accent' },
    // Front Gothic portcullis gate
    { geo: portcullisArch, pos: [0, 0.28, 0.25], mat: 'accent' },
    { geo: gateBar, pos: [-0.06, 0.22, 0.252], mat: 'armor' },
    { geo: gateBar, pos: [0.0, 0.23, 0.254], mat: 'armor' },
    { geo: gateBar, pos: [0.06, 0.22, 0.252], mat: 'armor' },
    // Royal blue tower pennant atop keep
    { geo: bannerPole, pos: [0, 1.24, 0], mat: 'accent' },
    { geo: bannerFlag, pos: [0.11, 1.36, 0], rot: [0, 0.18, 0], mat: 'cloth' },
  ];

  // 4 corner watch-turrets with royal blue conical spires!
  for (let i = 0; i < 4; i++) {
    const a = (i / 4) * Math.PI * 2 + Math.PI / 4;
    const tx = Math.cos(a) * 0.255;
    const tz = Math.sin(a) * 0.255;
    parts.push({ geo: turretShaft, pos: [tx, 0.56, tz], mat: 'armor' });
    parts.push({ geo: turretRoof, pos: [tx, 1.09, tz], mat: 'cloth' });
  }
  for (let i = 0; i < 4; i++) {
    const a = (i / 4) * Math.PI * 2;
    parts.push({ geo: buttressGeo, pos: [Math.cos(a) * 0.225, 0.16, Math.sin(a) * 0.225], rot: [0, -a, 0], mat: 'armor' });
    parts.push({ geo: slitGeo, pos: [Math.cos(a) * 0.24, 0.58, Math.sin(a) * 0.24], rot: [0, -a + Math.PI / 2, 0], mat: 'core' });
  }
  for (let i = 0; i < 8; i++) {
    const a = (i / 8) * Math.PI * 2;
    parts.push({ geo: merlonGeo, pos: [Math.cos(a) * 0.275, 1.15, Math.sin(a) * 0.275], rot: [0, -a + Math.PI / 2, 0], mat: 'body' });
    parts.push({ geo: merlonCap, pos: [Math.cos(a) * 0.275, 1.24, Math.sin(a) * 0.275], rot: [0, -a + Math.PI / 2, 0], mat: 'accent' });
  }

  const res = { height: 1.50, parts };
  blueprintCache.set('r_w', res);
  return res;
}

// ============================================================================
// 2B. BLACK ROOK: ARMORED WAR CHARIOT (Spoked Scythed Wheels, Curved Cab & War Banners!)
// ============================================================================
function getBlackRookBlueprint() {
  if (blueprintCache.has('r_b')) return blueprintCache.get('r_b');

  const plinth = getPlinthGeo(0.375);

  // Twin large spoked bronze-rimmed chariot wheels (left & right!)
  const wheelRim = new THREE.TorusGeometry(0.28, 0.034, 10, 24);
  const wheelHub = new THREE.CylinderGeometry(0.065, 0.065, 0.14, 12);
  wheelHub.rotateZ(Math.PI / 2);
  const spoke = new THREE.CylinderGeometry(0.015, 0.015, 0.54, 6);
  const scythe = new THREE.ConeGeometry(0.036, 0.18, 6);
  const axle = new THREE.CylinderGeometry(0.038, 0.038, 0.72, 10);
  axle.rotateZ(Math.PI / 2);

  // Curved U-shaped armored War-Chariot breastwork cab + floor deck
  const deck = new THREE.BoxGeometry(0.46, 0.06, 0.56);
  const cabWall = new THREE.CylinderGeometry(0.24, 0.22, 0.56, 18, 1, false, -Math.PI * 0.62, Math.PI * 1.24);
  const cabTrim = new THREE.TorusGeometry(0.245, 0.024, 8, 22, Math.PI * 1.24);
  const cabCloth = new THREE.BoxGeometry(0.48, 0.34, 0.06);

  // Front armored chariot prow emblem & twin draft-pole lances
  const draftPole = new THREE.CylinderGeometry(0.018, 0.022, 0.42, 8);
  const yokeBar = new THREE.BoxGeometry(0.36, 0.035, 0.04);
  const prowGem = new THREE.OctahedronGeometry(0.065, 0);

  // Twin tall imperial crimson war-banners + armored charioteer shield-post
  const spearShaft = new THREE.CylinderGeometry(0.015, 0.018, 1.05, 8);
  const spearTip = new THREE.ConeGeometry(0.042, 0.16, 6);
  const pennant = new THREE.BoxGeometry(0.024, 0.34, 0.22);

  const parts = [
    { geo: plinth, mat: 'body' },
    { geo: axle, pos: [0, 0.42, -0.02], mat: 'armor' },
    { geo: deck, pos: [0, 0.46, 0.0], mat: 'body' },
    // Curved front & side chariot breastwork facing +Z (toward enemy)
    { geo: cabWall, pos: [0, 0.74, 0.02], rot: [0, 0, 0], mat: 'armor' },
    { geo: cabTrim, pos: [0, 1.02, 0.02], rot: [Math.PI / 2, 0, -Math.PI * 0.12], mat: 'accent' },
    { geo: cabCloth, pos: [0, 0.68, 0.24], mat: 'cloth' },
    { geo: prowGem, pos: [0, 0.78, 0.28], mat: 'core' },
    // Twin forward war-poles & yoke
    { geo: draftPole, pos: [-0.12, 0.44, 0.34], rot: [Math.PI / 2 - 0.15, 0, 0], mat: 'accent' },
    { geo: draftPole, pos: [0.12, 0.44, 0.34], rot: [Math.PI / 2 - 0.15, 0, 0], mat: 'accent' },
    { geo: yokeBar, pos: [0, 0.48, 0.50], mat: 'accent' },
    // Twin tall crimson war-standard lances rising behind chariot cab
    { geo: spearShaft, pos: [-0.21, 0.96, -0.18], rot: [-0.14, 0, 0.08], mat: 'accent' },
    { geo: spearTip, pos: [-0.24, 1.52, -0.25], rot: [-0.14, 0, 0.08], mat: 'armor' },
    { geo: pennant, pos: [-0.24, 1.24, -0.32], rot: [-0.14, 0, 0.08], mat: 'cloth' },
    { geo: spearShaft, pos: [0.21, 0.96, -0.18], rot: [-0.14, 0, -0.08], mat: 'accent' },
    { geo: spearTip, pos: [0.24, 1.52, -0.25], rot: [-0.14, 0, -0.08], mat: 'armor' },
    { geo: pennant, pos: [0.24, 1.24, -0.32], rot: [-0.14, 0, -0.08], mat: 'cloth' },
  ];

  // Left & right spoked wheels with lethal bronze axle scythes!
  for (const sx of [-1, 1]) {
    const wx = sx * 0.30;
    parts.push({ geo: wheelRim, pos: [wx, 0.42, -0.02], rot: [0, Math.PI / 2, 0], mat: 'accent' });
    parts.push({ geo: wheelHub, pos: [wx, 0.42, -0.02], mat: 'armor' });
    parts.push({ geo: scythe, pos: [wx + sx * 0.11, 0.42, -0.02], rot: [0, 0, -sx * Math.PI / 2], mat: 'armor' });
    for (let k = 0; k < 4; k++) {
      parts.push({ geo: spoke, pos: [wx, 0.42, -0.02], rot: [(k / 4) * Math.PI, 0, 0], mat: 'accent' });
    }
  }

  const res = { height: 1.56, parts };
  blueprintCache.set('r_b', res);
  return res;
}

// Shared helper: sculpted warhorse body + legs + arched neck + head for BOTH mounted riders!
function buildHorseParts({ caparison = true } = {}) {
  const plinth = getPlinthGeo(0.37);
  const barrel = new THREE.CapsuleGeometry(0.15, 0.34, 8, 14);
  barrel.rotateX(Math.PI / 2);
  const leg = new THREE.CylinderGeometry(0.042, 0.032, 0.36, 8);
  const neck = new THREE.CylinderGeometry(0.085, 0.125, 0.38, 12);
  const head = new THREE.BoxGeometry(0.13, 0.15, 0.29);
  const ear = new THREE.ConeGeometry(0.026, 0.095, 6);
  const tail = new THREE.ConeGeometry(0.055, 0.30, 8);
  const caparisonCloth = new THREE.BoxGeometry(0.33, 0.25, 0.56);
  const saddle = new THREE.BoxGeometry(0.22, 0.08, 0.22);

  const parts = [
    { geo: plinth, mat: 'body' },
    // 4 legs planted on plinth (front leg slightly raised/charging!)
    { geo: leg, pos: [-0.095, 0.30, 0.18], rot: [-0.28, 0, 0], mat: 'body' },
    { geo: leg, pos: [0.095, 0.31, 0.16], rot: [0.18, 0, 0], mat: 'body' },
    { geo: leg, pos: [-0.095, 0.29, -0.18], rot: [0.16, 0, 0], mat: 'body' },
    { geo: leg, pos: [0.095, 0.29, -0.18], rot: [0.16, 0, 0], mat: 'body' },
    // Horse torso, arched neck, head, ears & tail
    { geo: barrel, pos: [0, 0.50, 0.0], mat: 'body' },
    { geo: neck, pos: [0, 0.72, 0.21], rot: [0.42, 0, 0], mat: 'body' },
    { geo: head, pos: [0, 0.88, 0.33], rot: [0.38, 0, 0], mat: caparison ? 'armor' : 'body' },
    { geo: ear, pos: [-0.045, 0.99, 0.25], rot: [0.15, 0, 0.18], mat: 'body' },
    { geo: ear, pos: [0.045, 0.99, 0.25], rot: [0.15, 0, -0.18], mat: 'body' },
    { geo: tail, pos: [0, 0.42, -0.32], rot: [0.45, 0, 0], mat: 'armor' },
    { geo: saddle, pos: [0, 0.65, -0.02], mat: 'accent' },
  ];
  if (caparison) {
    parts.push({ geo: caparisonCloth, pos: [0, 0.48, 0.02], mat: 'cloth' });
  }
  return parts;
}

// ============================================================================
// 3A. WHITE KNIGHT: WESTERN MOUNTED KNIGHT (Man on Horse with Lance, Shield & Greathelm!)
// ============================================================================
function getWhiteKnightBlueprint() {
  if (blueprintCache.has('n_w')) return blueprintCache.get('n_w');

  const parts = buildHorseParts({ caparison: true });

  // Armored Western Knight Rider seated firmly in the saddle!
  const riderTorso = new THREE.CylinderGeometry(0.115, 0.10, 0.34, 14);
  const riderHead = new THREE.CylinderGeometry(0.088, 0.096, 0.17, 14);
  const helmCrown = new THREE.SphereGeometry(0.09, 12, 8, 0, Math.PI * 2, 0, Math.PI * 0.55);
  const visorBar = new THREE.BoxGeometry(0.14, 0.025, 0.04);
  const plume = new THREE.ConeGeometry(0.045, 0.22, 8);
  const pauldron = getPauldronGeo();

  // Couched jousting lance with pennon flag + heater shield
  const lance = new THREE.CylinderGeometry(0.010, 0.028, 1.32, 10);
  const lanceGuard = new THREE.ConeGeometry(0.068, 0.14, 10);
  const lanceFlag = new THREE.BoxGeometry(0.016, 0.14, 0.24);
  const shield = new THREE.BoxGeometry(0.036, 0.32, 0.22);
  const shieldCross = new THREE.BoxGeometry(0.044, 0.22, 0.04);

  parts.push(
    { geo: riderTorso, pos: [0, 0.85, -0.02], mat: 'armor' },
    { geo: pauldron, pos: [-0.125, 0.98, -0.02], rot: [0, 0, 0.48], scale: [0.75, 0.72, 0.78], mat: 'armor' },
    { geo: pauldron, pos: [0.125, 0.98, -0.02], rot: [0, 0, -0.48], scale: [0.75, 0.72, 0.78], mat: 'armor' },
    // Greathelm + visor slit + flowing royal plume
    { geo: riderHead, pos: [0, 1.11, -0.01], mat: 'armor' },
    { geo: helmCrown, pos: [0, 1.19, -0.01], mat: 'accent' },
    { geo: visorBar, pos: [0, 1.12, 0.075], mat: 'core' },
    { geo: plume, pos: [0, 1.24, -0.10], rot: [-0.95, 0, 0], mat: 'cloth' },
    // Left heater shield with gold cross
    { geo: shield, pos: [-0.16, 0.86, 0.05], rot: [0, 0.22, 0], mat: 'cloth' },
    { geo: shieldCross, pos: [-0.17, 0.86, 0.05], rot: [0, 0.22, 0], mat: 'accent' },
    // Right upright/angled tournament lance + royal pennon!
    { geo: lance, pos: [0.19, 1.05, 0.16], rot: [0.42, 0, -0.05], mat: 'accent' },
    { geo: lanceGuard, pos: [0.18, 0.78, 0.03], rot: [0.42, 0, -0.05], mat: 'armor' },
    { geo: lanceFlag, pos: [0.20, 1.44, 0.34], rot: [0.42, 0, -0.05], mat: 'cloth' },
  );

  const res = { height: 1.56, parts };
  blueprintCache.set('n_w', res);
  return res;
}

// ============================================================================
// 3B. BLACK KNIGHT: STEPPE COSSACK HORSEMAN (Fur Papakha Hat, Chokha & Raised Shashka Saber!)
// ============================================================================
function getBlackKnightBlueprint() {
  if (blueprintCache.has('n_b')) return blueprintCache.get('n_b');

  const parts = buildHorseParts({ caparison: false });

  // Crimson steppe saddlecloth
  const saddleCloth = new THREE.BoxGeometry(0.32, 0.18, 0.36);

  // Cossack Rider in belted Chokha coat + chest bandolier cartridge bars
  const riderTorso = new THREE.CylinderGeometry(0.11, 0.115, 0.35, 14);
  const riderBelt = new THREE.TorusGeometry(0.112, 0.018, 8, 18);
  const bandolier = new THREE.BoxGeometry(0.18, 0.075, 0.035);
  const riderHead = new THREE.SphereGeometry(0.088, 12, 10);
  const mustache = new THREE.BoxGeometry(0.11, 0.022, 0.035);

  // Iconic tall cylindrical Cossack Fur Papakha Hat + drooping crimson cloth tail!
  const papakha = new THREE.CylinderGeometry(0.105, 0.098, 0.20, 16);
  const papakhaTop = new THREE.ConeGeometry(0.088, 0.16, 12);
  const cloak = new THREE.BoxGeometry(0.24, 0.36, 0.045);

  // Raised curved Cossack Shashka Saber held high for a cavalry charge!
  const saber = getCurvedBladeGeo(0.68, 0.16, 0.046);
  const hilt = new THREE.CylinderGeometry(0.018, 0.020, 0.14, 8);
  const arm = new THREE.CylinderGeometry(0.036, 0.032, 0.24, 8);

  parts.push(
    { geo: saddleCloth, pos: [0, 0.56, -0.02], mat: 'cloth' },
    { geo: riderTorso, pos: [0, 0.85, -0.03], mat: 'cloth' },
    { geo: riderBelt, pos: [0, 0.74, -0.03], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: bandolier, pos: [0, 0.90, 0.085], mat: 'accent' },
    { geo: cloak, pos: [0, 0.82, -0.16], rot: [0.28, 0, 0], mat: 'armor' },
    // Cossack head, mustache & tall Fur Papakha with drooping crimson crown!
    { geo: riderHead, pos: [0, 1.09, -0.02], mat: 'body' },
    { geo: mustache, pos: [0, 1.06, 0.068], mat: 'accent' },
    { geo: papakha, pos: [0, 1.22, -0.02], mat: 'armor' },
    { geo: papakhaTop, pos: [0.04, 1.32, -0.06], rot: [-0.55, 0, -0.42], mat: 'cloth' },
    // Raised arm & gleaming curved Shashka saber!
    { geo: arm, pos: [0.16, 1.02, 0.02], rot: [0.25, 0, -0.65], mat: 'cloth' },
    { geo: hilt, pos: [0.24, 1.12, 0.05], rot: [0.15, 0, -0.35], mat: 'accent' },
    { geo: saber, pos: [0.26, 1.17, 0.06], rot: [0.12, 0.2, -0.30], mat: 'armor' },
  );

  const res = { height: 1.62, parts };
  blueprintCache.set('n_b', res);
  return res;
}

// ============================================================================
// 4A. WHITE BISHOP: WESTERN PRIEST / CLERIC (Mitre, Stole Cross, Book & Pastoral Crozier!)
// ============================================================================
function getWhiteBishopBlueprint() {
  if (blueprintCache.has('b_w')) return blueprintCache.get('b_w');

  // Tall flowing priestly alb & chasuble robe
  const body = smoothLathe([
    [0.0, 0.0], [0.355, 0.0], [0.36, 0.04], [0.32, 0.07], [0.33, 0.095],
    [0.275, 0.16], [0.24, 0.34], [0.195, 0.56], [0.215, 0.74], [0.175, 0.84],
    [0.115, 0.90], [0.125, 1.02], [0.09, 1.09], [0.0, 1.10],
  ], 28);

  // Iconic tall cleft Episcopal/Papal Mitre (front & back peak!)
  const mitreShape = new THREE.Shape();
  mitreShape.moveTo(-0.15, 0);
  mitreShape.quadraticCurveTo(-0.17, 0.22, 0, 0.44);
  mitreShape.quadraticCurveTo(0.17, 0.22, 0.15, 0);
  mitreShape.closePath();
  const mitrePeak = extrudeCentered(mitreShape, 0.068, 0.012, 0.010, 2, 14);
  const mitreBand = new THREE.TorusGeometry(0.145, 0.020, 8, 22);

  // Royal blue & gold liturgical stole sash + golden chest cross
  const stole = new THREE.BoxGeometry(0.14, 0.66, 0.036);
  const crossV = new THREE.BoxGeometry(0.034, 0.22, 0.03);
  const crossH = new THREE.BoxGeometry(0.14, 0.034, 0.03);
  const book = new THREE.BoxGeometry(0.15, 0.19, 0.055);
  const collar = new THREE.TorusGeometry(0.175, 0.026, 8, 22);

  // Grand golden shepherd's Pastoral Crozier (curved spiral hook staff!)
  const staff = new THREE.CylinderGeometry(0.015, 0.019, 1.48, 10);
  const hook = new THREE.TorusGeometry(0.095, 0.020, 8, 18, Math.PI * 1.45);
  const gem = new THREE.OctahedronGeometry(0.048, 0);

  const res = {
    height: 1.66,
    parts: [
      { geo: body, mat: 'body' },
      { geo: collar, pos: [0, 0.85, 0], rot: [Math.PI / 2, 0, 0], mat: 'cloth' },
      { geo: stole, pos: [0, 0.48, 0.19], rot: [-0.08, 0, 0], mat: 'cloth' },
      { geo: crossV, pos: [0, 0.68, 0.215], mat: 'accent' },
      { geo: crossH, pos: [0, 0.72, 0.215], mat: 'accent' },
      // Sacred Scripture book held on left
      { geo: book, pos: [-0.18, 0.62, 0.14], rot: [0.22, 0.45, 0.12], mat: 'accent' },
      // Tall cleft Mitre (front & rear peaks with clear cleft!)
      { geo: mitreBand, pos: [0, 1.07, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      { geo: mitrePeak, pos: [0, 1.08, 0.055], rot: [0.14, 0, 0], mat: 'body' },
      { geo: mitrePeak, pos: [0, 1.08, -0.055], rot: [-0.14, 0, 0], mat: 'cloth' },
      { geo: gem, pos: [0, 1.24, 0.11], mat: 'core' },
      // Shepherd's golden Pastoral Crozier staff
      { geo: staff, pos: [0.24, 0.78, 0.02], rot: [0.04, 0, -0.05], mat: 'accent' },
      { geo: hook, pos: [0.27, 1.56, 0.04], rot: [0, 0.35, -0.25], mat: 'accent' },
      { geo: gem, pos: [0.27, 1.56, 0.04], scale: [0.85, 0.85, 0.85], mat: 'core' },
    ],
  };
  blueprintCache.set('b_w', res);
  return res;
}

// ============================================================================
// 4B. BLACK BISHOP: DARK INQUISITOR (Pointed Hooded Cowl, High Collar & Spiked Staff!)
// ============================================================================
function getBlackBishopBlueprint() {
  if (blueprintCache.has('b_b')) return blueprintCache.get('b_b');

  // Tall austere hooded inquisitor robe
  const body = smoothLathe([
    [0.0, 0.0], [0.355, 0.0], [0.36, 0.04], [0.32, 0.07], [0.33, 0.095],
    [0.275, 0.16], [0.24, 0.38], [0.19, 0.60], [0.23, 0.80], [0.19, 0.90],
    [0.12, 0.96], [0.125, 1.06], [0.08, 1.13], [0.0, 1.14],
  ], 26);

  // Iconic menacing deep Pointed Inquisitor Hood & wide high collar mantle!
  const hoodCone = new THREE.ConeGeometry(0.21, 0.48, 16);
  const hoodBrim = new THREE.CylinderGeometry(0.21, 0.25, 0.05, 18);
  const highCollar = new THREE.CylinderGeometry(0.25, 0.18, 0.22, 16, 1, false, Math.PI * 0.3, Math.PI * 1.4);
  const eyeGlow = new THREE.SphereGeometry(0.026, 8, 8);
  const maskPlate = new THREE.BoxGeometry(0.11, 0.14, 0.04);

  // Crimson inquisitor mantle & iron chain sash
  const mantle = new THREE.BoxGeometry(0.32, 0.62, 0.06);
  const ironCrossV = new THREE.BoxGeometry(0.036, 0.26, 0.032);
  const ironCrossH = new THREE.BoxGeometry(0.18, 0.036, 0.032);

  // Tall iron-spiked Inquisitorial Censer-Staff topped with glowing ruby flame!
  const staff = new THREE.CylinderGeometry(0.017, 0.020, 1.54, 10);
  const staffCrown = new THREE.TorusGeometry(0.09, 0.018, 8, 14);
  const staffSpike = new THREE.ConeGeometry(0.032, 0.18, 6);
  const ruby = new THREE.OctahedronGeometry(0.056, 0);

  const res = {
    height: 1.70,
    parts: [
      { geo: body, mat: 'body' },
      { geo: mantle, pos: [0, 0.50, -0.17], rot: [0.14, 0, 0], mat: 'cloth' },
      { geo: highCollar, pos: [0, 0.94, -0.02], mat: 'cloth' },
      // Iron inquisitor cross across chest
      { geo: ironCrossV, pos: [0, 0.66, 0.20], mat: 'accent' },
      { geo: ironCrossH, pos: [0, 0.70, 0.20], mat: 'accent' },
      // Deep hooded cowl + wide inquisitor brim + eerie mask with glowing eyes!
      { geo: hoodBrim, pos: [0, 1.07, 0], mat: 'armor' },
      { geo: hoodCone, pos: [0, 1.32, -0.03], rot: [-0.14, 0, 0], mat: 'cloth' },
      { geo: maskPlate, pos: [0, 1.00, 0.105], mat: 'armor' },
      { geo: eyeGlow, pos: [-0.036, 1.02, 0.128], mat: 'core' },
      { geo: eyeGlow, pos: [0.036, 1.02, 0.128], mat: 'core' },
      // Spiked Inquisitorial Staff + glowing brazier core
      { geo: staff, pos: [0.24, 0.80, 0.02], rot: [0.04, 0, -0.05], mat: 'armor' },
      { geo: staffCrown, pos: [0.28, 1.54, 0.05], mat: 'accent' },
      { geo: staffSpike, pos: [0.28, 1.69, 0.05], mat: 'armor' },
      { geo: ruby, pos: [0.28, 1.54, 0.05], mat: 'core' },
    ],
  };
  blueprintCache.set('b_b', res);
  return res;
}

// ============================================================================
// 5A. WHITE QUEEN: WESTERN EUROPEAN QUEEN (Fleur-de-Lis Crown, Royal Gown, Scepter & Orb!)
// ============================================================================
function getWhiteQueenBlueprint() {
  if (blueprintCache.has('q_w')) return blueprintCache.get('q_w');

  // Elegant sculpted royal European gown silhouette
  const body = smoothLathe([
    [0.0, 0.0], [0.39, 0.0], [0.395, 0.045], [0.35, 0.08], [0.36, 0.11],
    [0.32, 0.22], [0.27, 0.45], [0.16, 0.72], [0.185, 0.77], [0.165, 0.80],
    [0.215, 0.96], [0.19, 1.05], [0.11, 1.12], [0.135, 1.24], [0.11, 1.32], [0.0, 1.34],
  ], 30);

  // Sweeping royal cobalt velvet mantle cape & corseted bodice panel
  const cape = new THREE.CylinderGeometry(0.20, 0.37, 0.92, 16, 1, false, Math.PI * 0.45, Math.PI * 1.1);
  const ruff = new THREE.TorusGeometry(0.155, 0.028, 8, 22);
  const waistBand = new THREE.TorusGeometry(0.175, 0.022, 8, 24);
  const crownBand = new THREE.TorusGeometry(0.145, 0.022, 8, 24);
  const spire = new THREE.ConeGeometry(0.036, 0.22, 6);
  const pearl = new THREE.SphereGeometry(0.028, 10, 8);
  const brooch = new THREE.OctahedronGeometry(0.052, 0);

  // Sovereign Scepter (right) & Royal Globus Cruciger Orb (left)
  const scepter = new THREE.CylinderGeometry(0.015, 0.019, 1.28, 10);
  const scepterGem = new THREE.OctahedronGeometry(0.056, 0);
  const orb = new THREE.SphereGeometry(0.072, 12, 10);
  const orbCross = new THREE.BoxGeometry(0.022, 0.09, 0.022);

  const parts = [
    { geo: body, mat: 'body' },
    { geo: cape, pos: [0, 0.56, -0.02], mat: 'cloth' },
    { geo: waistBand, pos: [0, 0.77, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: ruff, pos: [0, 1.11, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: brooch, pos: [0, 0.96, 0.215], mat: 'core' },
    // Crown band + 8-point Fleur-de-Lis spires topped with pearls
    { geo: crownBand, pos: [0, 1.33, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: brooch, pos: [0, 1.54, 0], scale: [1.1, 1.4, 1.1], mat: 'core' },
    // Sovereign Scepter & Royal Orb
    { geo: scepter, pos: [0.27, 0.72, 0.05], rot: [0.05, 0, -0.08], mat: 'accent' },
    { geo: scepterGem, pos: [0.32, 1.40, 0.08], mat: 'core' },
    { geo: orb, pos: [-0.22, 0.86, 0.14], mat: 'accent' },
    { geo: orbCross, pos: [-0.22, 0.96, 0.14], mat: 'accent' },
  ];

  for (let i = 0; i < 8; i++) {
    const a = (i / 8) * Math.PI * 2;
    parts.push({
      geo: spire,
      pos: [Math.cos(a) * 0.145, 1.44, Math.sin(a) * 0.145],
      rot: [Math.sin(a) * 0.28, 0, -Math.cos(a) * 0.28],
      mat: 'accent',
    });
    parts.push({
      geo: pearl,
      pos: [Math.cos(a) * 0.175, 1.55, Math.sin(a) * 0.175],
      mat: 'body',
    });
  }

  const res = { height: 1.72, parts };
  blueprintCache.set('q_w', res);
  return res;
}

// ============================================================================
// 5B. BLACK QUEEN: KHATUN (Steppe Empress — Tall Boqta Headdress, Deel Robe & Saber!)
// ============================================================================
function getBlackQueenBlueprint() {
  if (blueprintCache.has('q_b')) return blueprintCache.get('q_b');

  // Sweeping imperial Steppe Deel brocade robe
  const body = smoothLathe([
    [0.0, 0.0], [0.39, 0.0], [0.395, 0.045], [0.35, 0.08], [0.36, 0.11],
    [0.32, 0.22], [0.27, 0.48], [0.18, 0.74], [0.20, 0.79], [0.185, 0.83],
    [0.24, 0.98], [0.20, 1.07], [0.115, 1.13], [0.132, 1.24], [0.10, 1.31], [0.0, 1.32],
  ], 30);

  // Broad fur-trimmed crimson imperial Deel coat & gold-embossed shoulder mantle
  const deelMantle = new THREE.CylinderGeometry(0.24, 0.36, 0.84, 16, 1, false, Math.PI * 0.35, Math.PI * 1.3);
  const sash = new THREE.TorusGeometry(0.20, 0.028, 8, 22);
  const shoulderPlaque = getPauldronGeo();

  // UNMISTAKABLE TALL STEPPE EMPRESS BOQTA (BOGTAG) HEADDRESS!
  // Base crown ring -> tall flared column -> wide ornate winged fan capital -> peacock feather plume!
  const boqtaBase = new THREE.TorusGeometry(0.135, 0.024, 8, 20);
  const boqtaShaft = new THREE.CylinderGeometry(0.115, 0.072, 0.34, 16);
  const boqtaCap = new THREE.BoxGeometry(0.28, 0.095, 0.14);
  const boqtaPlume = new THREE.ConeGeometry(0.055, 0.26, 8);
  const pearlStrand = new THREE.CylinderGeometry(0.014, 0.014, 0.24, 6);
  const gem = new THREE.OctahedronGeometry(0.055, 0);

  // Curved Imperial Steppe Saber-Scepter
  const saber = getCurvedBladeGeo(0.76, 0.16, 0.048);
  const hilt = new THREE.CylinderGeometry(0.018, 0.022, 0.18, 8);

  const res = {
    height: 1.92,
    parts: [
      { geo: body, mat: 'body' },
      { geo: deelMantle, pos: [0, 0.56, 0], mat: 'cloth' },
      { geo: sash, pos: [0, 0.78, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      { geo: shoulderPlaque, pos: [-0.21, 0.98, 0], rot: [0, 0, 0.45], scale: [1.0, 0.82, 1.0], mat: 'accent' },
      { geo: shoulderPlaque, pos: [0.21, 0.98, 0], rot: [0, 0, -0.45], scale: [1.0, 0.82, 1.0], mat: 'accent' },
      { geo: gem, pos: [0, 0.95, 0.22], mat: 'core' },
      // Iconic Tall Boqta Imperial Headdress + hanging pearl tassels + plume!
      { geo: boqtaBase, pos: [0, 1.30, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      { geo: boqtaShaft, pos: [0, 1.48, 0], mat: 'cloth' },
      { geo: boqtaCap, pos: [0, 1.66, 0], mat: 'accent' },
      { geo: gem, pos: [0, 1.66, 0.08], mat: 'core' },
      { geo: boqtaPlume, pos: [0, 1.82, -0.02], rot: [-0.18, 0, 0], mat: 'core' },
      { geo: pearlStrand, pos: [-0.13, 1.18, 0.04], mat: 'accent' },
      { geo: pearlStrand, pos: [0.13, 1.18, 0.04], mat: 'accent' },
      // Imperial Curved Saber held at her flank
      { geo: hilt, pos: [0.26, 0.72, 0.08], rot: [0.12, 0, -0.14], mat: 'accent' },
      { geo: saber, pos: [0.28, 0.80, 0.09], rot: [0.10, 0.22, -0.14], mat: 'armor' },
    ],
  };
  blueprintCache.set('q_b', res);
  return res;
}

// ============================================================================
// 6A. WHITE KING: WESTERN EUROPEAN KING (Closed Arched Crown, Cross Pattée & Broadsword!)
// ============================================================================
function getWhiteKingBlueprint() {
  if (blueprintCache.has('k_w')) return blueprintCache.get('k_w');

  const body = smoothLathe([
    [0.0, 0.0], [0.415, 0.0], [0.42, 0.048], [0.375, 0.085], [0.388, 0.12],
    [0.325, 0.20], [0.275, 0.44], [0.215, 0.70], [0.245, 0.76], [0.225, 0.80],
    [0.29, 1.02], [0.265, 1.14], [0.16, 1.22], [0.165, 1.38], [0.145, 1.46], [0.0, 1.48],
  ], 30);

  // Billowing royal cobalt mantle cape
  const cape = new THREE.CylinderGeometry(0.26, 0.40, 1.06, 16, 1, false, Math.PI * 0.42, Math.PI * 1.16);
  const pauldron = getPauldronGeo();
  const belt = new THREE.TorusGeometry(0.24, 0.025, 8, 24);
  const crownBand = new THREE.TorusGeometry(0.185, 0.028, 10, 26);
  const arch = new THREE.TorusGeometry(0.175, 0.020, 8, 18, Math.PI);
  const orb = new THREE.SphereGeometry(0.068, 12, 10);
  const crossV = new THREE.BoxGeometry(0.056, 0.26, 0.044);
  const crossH = new THREE.BoxGeometry(0.22, 0.056, 0.044);
  const visor = new THREE.TorusGeometry(0.162, 0.018, 8, 18, Math.PI * 0.62);

  // Two-handed European Broadsword planted upright in front!
  const blade = new THREE.BoxGeometry(0.072, 0.82, 0.024);
  const fuller = new THREE.BoxGeometry(0.024, 0.68, 0.032);
  const guard = new THREE.BoxGeometry(0.32, 0.042, 0.045);
  const grip = new THREE.CylinderGeometry(0.022, 0.024, 0.20, 8);
  const pommel = new THREE.OctahedronGeometry(0.048, 0);

  const parts = [
    { geo: body, mat: 'body' },
    { geo: cape, pos: [0, 0.62, -0.02], mat: 'cloth' },
    { geo: belt, pos: [0, 0.76, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: visor, pos: [0, 1.32, 0.012], rot: [Math.PI / 2, 0, Math.PI * 0.19], mat: 'core' },
    // Armored royal pauldrons
    { geo: pauldron, pos: [-0.27, 1.10, 0], rot: [0, 0, 0.42], scale: [1.3, 1.05, 1.25], mat: 'armor' },
    { geo: pauldron, pos: [0.27, 1.10, 0], rot: [0, 0, -0.42], scale: [1.3, 1.05, 1.25], mat: 'armor' },
    // Closed Imperial Crown + Orb + Cross Pattée
    { geo: crownBand, pos: [0, 1.46, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: arch, pos: [0, 1.47, 0], rot: [0, 0, 0], mat: 'accent' },
    { geo: arch, pos: [0, 1.47, 0], rot: [0, Math.PI / 2, 0], mat: 'accent' },
    { geo: orb, pos: [0, 1.66, 0], mat: 'core' },
    { geo: crossV, pos: [0, 1.84, 0], mat: 'accent' },
    { geo: crossH, pos: [0, 1.87, 0], mat: 'accent' },
    // Majestic Planted Broadsword
    { geo: blade, pos: [0, 0.50, 0.30], mat: 'armor' },
    { geo: fuller, pos: [0, 0.54, 0.304], mat: 'core' },
    { geo: guard, pos: [0, 0.92, 0.30], mat: 'accent' },
    { geo: grip, pos: [0, 1.03, 0.30], mat: 'cloth' },
    { geo: pommel, pos: [0, 1.15, 0.30], mat: 'accent' },
  ];

  const res = { height: 2.02, parts };
  blueprintCache.set('k_w', res);
  return res;
}

// ============================================================================
// 6B. BLACK KING: OTTOMAN SULTAN (Grand Layered Kavuk Turban, Sorguç Plume, Kaftan & Kilij!)
// ============================================================================
function getBlackKingBlueprint() {
  if (blueprintCache.has('k_b')) return blueprintCache.get('k_b');

  // Broad majestic imperial Ottoman Kaftan silhouette
  const body = smoothLathe([
    [0.0, 0.0], [0.415, 0.0], [0.42, 0.048], [0.375, 0.085], [0.388, 0.12],
    [0.34, 0.22], [0.295, 0.48], [0.255, 0.74], [0.275, 0.80], [0.255, 0.85],
    [0.305, 1.05], [0.27, 1.16], [0.155, 1.22], [0.145, 1.34], [0.12, 1.40], [0.0, 1.41],
  ], 30);

  // Wide crimson Ottoman imperial Kaftan robe + fur shawl collar + horizontal gold frog-clasp bars!
  const kaftan = new THREE.CylinderGeometry(0.28, 0.41, 1.04, 18, 1, false, -Math.PI * 0.65, Math.PI * 1.3);
  const furCollar = new THREE.TorusGeometry(0.22, 0.052, 10, 24);
  const frogBar = new THREE.BoxGeometry(0.22, 0.030, 0.04);
  const sash = new THREE.TorusGeometry(0.27, 0.036, 10, 24);
  const beard = new THREE.ConeGeometry(0.088, 0.15, 10);

  // MASSIVE ICONIC LAYERED OTTOMAN KAVUK TURBAN + GOLD BANDS + JEWELED SORGUÇ PLUME & CRESCENT!
  const turbanLower = new THREE.SphereGeometry(0.245, 20, 14);
  const turbanUpper = new THREE.SphereGeometry(0.215, 20, 14);
  const turbanWrap = new THREE.TorusGeometry(0.225, 0.032, 10, 24);
  const turbanCap = new THREE.ConeGeometry(0.11, 0.18, 14);
  const aigretteGem = new THREE.OctahedronGeometry(0.068, 0);
  const aigrettePlume = new THREE.ConeGeometry(0.062, 0.34, 8);
  const crescent = new THREE.TorusGeometry(0.078, 0.018, 8, 16, Math.PI * 1.35);

  // Curved Jeweled Ottoman Kilij Scimitar angled across his right flank!
  const kilij = getCurvedBladeGeo(0.92, 0.22, 0.058);
  const hilt = new THREE.CylinderGeometry(0.022, 0.024, 0.18, 8);
  const guard = new THREE.BoxGeometry(0.24, 0.036, 0.04);

  const parts = [
    { geo: body, mat: 'body' },
    { geo: kaftan, pos: [0, 0.60, 0], rot: [0, Math.PI, 0], mat: 'cloth' },
    { geo: sash, pos: [0, 0.78, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: furCollar, pos: [0, 1.15, 0], rot: [Math.PI / 2, 0, 0], mat: 'armor' },
    // 4 horizontal Ottoman gold frog-clasp braid bars on chest!
    { geo: frogBar, pos: [0, 1.06, 0.27], mat: 'accent' },
    { geo: frogBar, pos: [0, 0.98, 0.28], mat: 'accent' },
    { geo: frogBar, pos: [0, 0.90, 0.27], mat: 'accent' },
    { geo: frogBar, pos: [0, 0.82, 0.26], mat: 'accent' },
    // Royal Sultan beard
    { geo: beard, pos: [0, 1.24, 0.11], rot: [Math.PI, 0, 0], mat: 'armor' },
    // Grand Layered Ottoman Kavuk Turban (unmistakable silhouette!)
    { geo: turbanLower, pos: [0, 1.50, 0], scale: [1.14, 0.86, 1.14], mat: 'body' },
    { geo: turbanUpper, pos: [0, 1.66, 0], scale: [1.05, 0.82, 1.05], mat: 'cloth' },
    { geo: turbanWrap, pos: [0, 1.52, 0], rot: [Math.PI / 2 + 0.24, 0, 0.12], mat: 'accent' },
    { geo: turbanWrap, pos: [0, 1.58, 0], rot: [Math.PI / 2 - 0.24, 0, -0.12], mat: 'accent' },
    { geo: turbanCap, pos: [0, 1.82, 0], mat: 'accent' },
    // Blazing Sorguç Imperial Jewel, Crescent & Tall Sweeping Plume!
    { geo: aigretteGem, pos: [0, 1.58, 0.27], mat: 'core' },
    { geo: crescent, pos: [0, 1.72, 0.24], rot: [0, 0, -0.45], mat: 'accent' },
    { geo: aigrettePlume, pos: [0, 1.88, 0.20], rot: [-0.24, 0, 0], mat: 'core' },
    // Curved Ottoman Kilij Scimitar
    { geo: hilt, pos: [0.30, 0.72, 0.14], rot: [0.18, 0, -0.22], mat: 'accent' },
    { geo: guard, pos: [0.32, 0.82, 0.16], rot: [0.18, 0.3, -0.22], mat: 'accent' },
    { geo: kilij, pos: [0.32, 0.84, 0.16], rot: [0.15, 0.28, -0.22], mat: 'armor' },
  ];

  const res = { height: 2.06, parts };
  blueprintCache.set('k_b', res);
  return res;
}

function getPieceBlueprint(type, color = 'w') {
  const isW = color === 'w';
  switch (type) {
    case 'p': return isW ? getWhitePawnBlueprint() : getBlackPawnBlueprint();
    case 'r': return isW ? getWhiteRookBlueprint() : getBlackRookBlueprint();
    case 'n': return isW ? getWhiteKnightBlueprint() : getBlackKnightBlueprint();
    case 'b': return isW ? getWhiteBishopBlueprint() : getBlackBishopBlueprint();
    case 'q': return isW ? getWhiteQueenBlueprint() : getBlackQueenBlueprint();
    case 'k': return isW ? getWhiteKingBlueprint() : getBlackKingBlueprint();
    default:  return isW ? getWhitePawnBlueprint() : getBlackPawnBlueprint();
  }
}

// Create high-contrast 5-slot material sets (Body, Forged Armor, Faction Cloth, Antique Gold, Core Gem)
// Tuned so White pieces have rich museum sculptural relief with ZERO whiteout glare!
export function createPieceMaterials(theme, { isMobile = false } = {}) {
  const armorMaps = createArmorMaps();
  const MatCtor = isMobile ? THREE.MeshStandardMaterial : THREE.MeshPhysicalMaterial;
  const stdOnly = (extra) => (isMobile ? {} : extra);

  const whiteBody = new MatCtor({
    color: theme.whitePieceColor,
    emissive: theme.whitePieceEmissive,
    emissiveIntensity: 0.12,
    metalness: theme.whitePieceMetalness,
    roughness: Math.max(0.36, theme.whitePieceRoughness),
    normalMap: armorMaps.normalMap,
    normalScale: new THREE.Vector2(0.55, 0.55),
    roughnessMap: armorMaps.roughnessMap,
    ...stdOnly({ clearcoat: 0.18, clearcoatRoughness: 0.34 }),
  });

  // Brushed steel plate for Western European helmets, shields, swords & armor (creates crisp contrast against ivory!)
  const whiteArmor = new MatCtor({
    color: 0x9aa6b8,
    emissive: 0x090c12,
    emissiveIntensity: 0.14,
    metalness: 0.72,
    roughness: 0.28,
    normalMap: armorMaps.normalMap,
    normalScale: new THREE.Vector2(0.75, 0.75),
    ...stdOnly({ clearcoat: 0.25, clearcoatRoughness: 0.24 }),
  });

  // Royal Western Cobalt cloth/velvet for tabards, capes, priestly stoles & horse caparisons!
  const whiteCloth = new THREE.MeshStandardMaterial({
    color: theme.whiteClothColor || 0x264e91,
    emissive: 0x071226,
    emissiveIntensity: 0.18,
    metalness: 0.06,
    roughness: 0.80,
  });

  const whiteAccent = new THREE.MeshStandardMaterial({
    color: theme.whitePieceAccent,
    emissive: theme.whitePieceAccent,
    emissiveIntensity: 0.14,
    metalness: 0.86,
    roughness: 0.24,
  });

  const whiteCore = new THREE.MeshStandardMaterial({
    color: 0x45d4e0,
    emissive: theme.whitePieceAccent,
    emissiveIntensity: 0.72,
    metalness: 0.18,
    roughness: 0.16,
  });

  const blackBody = new MatCtor({
    color: theme.blackPieceColor,
    emissive: theme.blackPieceEmissive,
    emissiveIntensity: 0.28,
    metalness: theme.blackPieceMetalness,
    roughness: Math.max(0.28, theme.blackPieceRoughness),
    normalMap: armorMaps.normalMap,
    normalScale: new THREE.Vector2(0.65, 0.65),
    roughnessMap: armorMaps.roughnessMap,
    ...stdOnly({ clearcoat: 0.28, clearcoatRoughness: 0.24 }),
  });

  // Dark gunmetal Damascus steel for Corsair blades, Inquisitor iron, Chariot armor & Cossack fur/steel
  const blackArmor = new MatCtor({
    color: 0x4b5469,
    emissive: theme.blackPieceEmissive,
    emissiveIntensity: 0.22,
    metalness: 0.76,
    roughness: 0.24,
    normalMap: armorMaps.normalMap,
    normalScale: new THREE.Vector2(0.85, 0.85),
    ...stdOnly({ clearcoat: 0.32, clearcoatRoughness: 0.20 }),
  });

  // Imperial Ottoman/Corsair Crimson velvet for Kaftans, Khatun Boqta, Cossack Chokha & Inquisitor Cloak!
  const blackCloth = new THREE.MeshStandardMaterial({
    color: theme.blackClothColor || 0x8e1e33,
    emissive: 0x1e060b,
    emissiveIntensity: 0.26,
    metalness: 0.08,
    roughness: 0.78,
  });

  const blackAccent = new THREE.MeshStandardMaterial({
    color: 0xd9963b,
    emissive: 0x6b3f10,
    emissiveIntensity: 0.24,
    metalness: 0.88,
    roughness: 0.24,
  });

  const blackCore = new THREE.MeshStandardMaterial({
    color: 0xff4d6d,
    emissive: theme.blackPieceAccent,
    emissiveIntensity: 0.85,
    metalness: 0.18,
    roughness: 0.16,
  });

  return {
    whiteBody, whiteArmor, whiteCloth, whiteAccent, whiteCore,
    blackBody, blackArmor, blackCloth, blackAccent, blackCore,
  };
}

export function updatePieceMaterialsForTheme(mats, theme) {
  mats.whiteBody.color.setHex(theme.whitePieceColor);
  mats.whiteBody.emissive.setHex(theme.whitePieceEmissive);
  mats.whiteBody.metalness = theme.whitePieceMetalness;
  mats.whiteBody.roughness = Math.max(0.36, theme.whitePieceRoughness);

  mats.whiteCloth.color.setHex(theme.whiteClothColor || 0x264e91);
  mats.whiteAccent.color.setHex(theme.whitePieceAccent);
  mats.whiteAccent.emissive.setHex(theme.whitePieceAccent);
  mats.whiteCore.emissive.setHex(theme.whitePieceAccent);

  mats.blackBody.color.setHex(theme.blackPieceColor);
  mats.blackBody.emissive.setHex(theme.blackPieceEmissive);
  mats.blackBody.metalness = theme.blackPieceMetalness;
  mats.blackBody.roughness = Math.max(0.28, theme.blackPieceRoughness);

  mats.blackArmor.emissive.setHex(theme.blackPieceEmissive);
  mats.blackCloth.color.setHex(theme.blackClothColor || 0x8e1e33);
  mats.blackCore.emissive.setHex(theme.blackPieceAccent);
}

let sharedBaseRingGeo = null;
let sharedShadowGeo = null;
let sharedShadowMat = null;

// Merge sub-parts per material slot -> at most 5 draw calls per asymmetrical historical miniature!
function getMergedBlueprint(type, color = 'w') {
  const key = `${type}_${color}`;
  if (mergedBlueprintCache.has(key)) return mergedBlueprintCache.get(key);
  const raw = getPieceBlueprint(type, color);
  const buckets = { body: [], armor: [], cloth: [], accent: [], core: [] };
  const mat4 = new THREE.Matrix4();
  const euler = new THREE.Euler();
  const quat = new THREE.Quaternion();
  const pos = new THREE.Vector3();
  const scale = new THREE.Vector3();

  for (const part of raw.parts) {
    const g = part.geo.index ? part.geo.toNonIndexed() : part.geo.clone();
    if (!g.attributes.normal) g.computeVertexNormals();
    if (!g.attributes.uv) {
      g.setAttribute('uv', new THREE.BufferAttribute(new Float32Array(g.attributes.position.count * 2), 2));
    }
    for (const attrName of Object.keys(g.attributes)) {
      if (attrName !== 'position' && attrName !== 'normal' && attrName !== 'uv') {
        g.deleteAttribute(attrName);
      }
    }

    pos.set(part.pos ? part.pos[0] : 0, part.pos ? part.pos[1] : 0, part.pos ? part.pos[2] : 0);
    euler.set(part.rot ? part.rot[0] : 0, part.rot ? part.rot[1] : 0, part.rot ? part.rot[2] : 0);
    quat.setFromEuler(euler);
    scale.set(part.scale ? part.scale[0] : 1, part.scale ? part.scale[1] : 1, part.scale ? part.scale[2] : 1);
    mat4.compose(pos, quat, scale);
    g.applyMatrix4(mat4);

    const slot = buckets[part.mat] ? part.mat : 'body';
    buckets[slot].push(g);
  }

  // Merge base filigree ring straight into the 'accent' slot
  if (!sharedBaseRingGeo) {
    sharedBaseRingGeo = new THREE.TorusGeometry(0.355, 0.018, 10, 30);
    sharedBaseRingGeo.rotateX(Math.PI / 2);
  }
  const ringScale = type === 'p' ? 0.93 : type === 'k' ? 1.15 : type === 'q' ? 1.09 : 1.02;
  const ringClone = sharedBaseRingGeo.index ? sharedBaseRingGeo.toNonIndexed() : sharedBaseRingGeo.clone();
  pos.set(0, 0.022, 0);
  quat.identity();
  scale.set(ringScale, 1, ringScale);
  mat4.compose(pos, quat, scale);
  ringClone.applyMatrix4(mat4);
  buckets.accent.push(ringClone);

  const mergedParts = [];
  for (const [slot, list] of Object.entries(buckets)) {
    if (list.length === 0) continue;
    const merged = mergeGeometries(list, false);
    list.forEach((g) => g.dispose());
    if (merged) {
      merged.computeBoundingSphere();
      mergedParts.push({ geo: merged, mat: slot });
    }
  }

  const allForGhost = mergedParts.map((p) => p.geo.clone());
  const ghostGeo = mergeGeometries(allForGhost, false);
  allForGhost.forEach((g) => g.dispose());

  const packed = { height: raw.height, ringScale, parts: mergedParts, ghostGeo };
  mergedBlueprintCache.set(key, packed);
  return packed;
}

export function preloadAllBlueprints() {
  for (const c of ['w', 'b']) {
    for (const t of ['p', 'r', 'n', 'b', 'q', 'k']) {
      getMergedBlueprint(t, c);
    }
  }
}

export function buildPieceMesh(type, color, materials, { includeShadow = true, castShadow = true, receiveShadow = true } = {}) {
  const group = new THREE.Group();
  const blueprint = getMergedBlueprint(type, color);

  const pickMat = (slot) => {
    if (color === 'w') {
      if (slot === 'core') return materials.whiteCore;
      if (slot === 'accent') return materials.whiteAccent;
      if (slot === 'cloth') return materials.whiteCloth;
      if (slot === 'armor') return materials.whiteArmor;
      return materials.whiteBody;
    } else {
      if (slot === 'core') return materials.blackCore;
      if (slot === 'accent') return materials.blackAccent;
      if (slot === 'cloth') return materials.blackCloth;
      if (slot === 'armor') return materials.blackArmor;
      return materials.blackBody;
    }
  };

  for (const part of blueprint.parts) {
    const mesh = new THREE.Mesh(part.geo, pickMat(part.mat));
    mesh.castShadow = castShadow;
    mesh.receiveShadow = receiveShadow;
    mesh.userData.isPiecePart = true;
    group.add(mesh);
  }

  if (includeShadow) {
    if (!sharedShadowGeo) {
      sharedShadowGeo = new THREE.PlaneGeometry(0.92, 0.92);
      sharedShadowGeo.rotateX(-Math.PI / 2);
      sharedShadowMat = new THREE.MeshBasicMaterial({
        map: createContactShadowTexture(),
        transparent: true,
        opacity: 0.72,
        depthWrite: false,
      });
    }
    const contactShadow = new THREE.Mesh(sharedShadowGeo, sharedShadowMat);
    contactShadow.position.y = 0.006;
    contactShadow.scale.setScalar(blueprint.ringScale);
    group.add(contactShadow);
  }

  // Face across the battlefield toward the opposing army
  group.rotation.y = color === 'w' ? Math.PI : 0;

  group.userData = {
    type,
    color,
    height: blueprint.height,
    baseRotationY: group.rotation.y,
  };

  return group;
}

export function buildGhostSilhouette(type, color, tintHex) {
  const group = new THREE.Group();
  const blueprint = getMergedBlueprint(type, color);
  const ghostMat = new THREE.MeshBasicMaterial({
    color: tintHex,
    transparent: true,
    opacity: 0.45,
    blending: THREE.AdditiveBlending,
    depthWrite: false,
  });

  if (blueprint.ghostGeo) {
    const mesh = new THREE.Mesh(blueprint.ghostGeo, ghostMat);
    group.add(mesh);
  }
  group.rotation.y = color === 'w' ? Math.PI : 0;
  group.userData.ghostMat = ghostMat;
  return group;
}
