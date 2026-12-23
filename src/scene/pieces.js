import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';
import { createArmorMaps, createContactShadowTexture } from './textures.js';

// Museum-Grade Sculpted Dark-Fantasy Warrior Chess Miniatures
// Every piece uses high-resolution turned Staunton profiles + custom bezier-extruded armor,
// shields, curved weapons, feathered Valkyrie wings, gothic arches, and barded warhorse anatomy.
// All geometries are built once and cached globally for 4K clarity & locked 60-144 FPS performance.

const blueprintCache = new Map();

function smoothLathe(points, segments = 32) {
  const vecs = points.map(([x, y]) => new THREE.Vector2(x, y));
  const geo = new THREE.LatheGeometry(vecs, segments);
  geo.computeVertexNormals();
  return geo;
}

function extrudeCentered(shape, depth, bevelThickness = 0.018, bevelSize = 0.015, bevelSegments = 3, curveSegments = 18) {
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

// Reusable curved domed shoulder pauldron (smooth hemisphere shell)
function getPauldronGeo() {
  if (blueprintCache.has('_pauldron')) return blueprintCache.get('_pauldron');
  const geo = new THREE.SphereGeometry(0.115, 16, 12, 0, Math.PI * 2, 0, Math.PI * 0.56);
  geo.computeVertexNormals();
  blueprintCache.set('_pauldron', geo);
  return geo;
}

// ==================== PAWN: IRONCLAD HALBERDIER VANGUARD ====================
function getPawnBlueprint() {
  if (blueprintCache.has('p')) return blueprintCache.get('p');

  // Sculpted Staunton sentinel with stepped plinth, fluted greaves, articulated cuirass & sallet helm
  const body = smoothLathe([
    [0.0, 0.0],
    [0.335, 0.0],
    [0.34, 0.038],
    [0.305, 0.068],
    [0.318, 0.09],
    [0.265, 0.14],
    [0.25, 0.17],
    [0.215, 0.27], // layered armored tassets
    [0.148, 0.41], // cinched waist
    [0.172, 0.44], // armored belt ring
    [0.155, 0.47],
    [0.208, 0.59], // fluted breastplate
    [0.192, 0.66],
    [0.122, 0.70], // gorget collar
    [0.152, 0.735],
    [0.112, 0.76],
    [0.172, 0.85], // knightly sallet helm
    [0.168, 0.95],
    [0.115, 1.03],
    [0.045, 1.07],
    [0.0, 1.08],
  ], 32);

  // Curved heraldic heater shield with beveled rim
  const shieldShape = new THREE.Shape();
  shieldShape.moveTo(0, -0.26);
  shieldShape.bezierCurveTo(0.13, -0.17, 0.18, -0.02, 0.175, 0.17);
  shieldShape.quadraticCurveTo(0.085, 0.22, 0, 0.23);
  shieldShape.quadraticCurveTo(-0.085, 0.22, -0.175, 0.17);
  shieldShape.bezierCurveTo(-0.18, -0.02, -0.13, -0.17, 0, -0.26);
  const shieldGeo = extrudeCentered(shieldShape, 0.038, 0.016, 0.012, 3, 18);

  // Embossed heraldic cross + central diamond boss on shield face
  const crossVGeo = new THREE.BoxGeometry(0.036, 0.30, 0.024);
  const crossHGeo = new THREE.BoxGeometry(0.19, 0.036, 0.024);
  const shieldBossGeo = new THREE.OctahedronGeometry(0.042, 0);

  // Swept curved helmet crest plume + sallet rear neck-tail guard
  const plumeShape = new THREE.Shape();
  plumeShape.moveTo(-0.02, 0.0);
  plumeShape.quadraticCurveTo(0.12, 0.07, 0.10, 0.19);
  plumeShape.quadraticCurveTo(-0.03, 0.25, -0.18, 0.14);
  plumeShape.quadraticCurveTo(-0.13, 0.04, -0.02, 0.0);
  const plumeGeo = extrudeCentered(plumeShape, 0.026, 0.008, 0.008, 2, 16);
  plumeGeo.rotateY(Math.PI / 2);

  const neckTailShape = new THREE.Shape();
  neckTailShape.moveTo(-0.12, 0.0);
  neckTailShape.lineTo(0.12, 0.0);
  neckTailShape.quadraticCurveTo(0.14, -0.08, 0.09, -0.14);
  neckTailShape.quadraticCurveTo(0, -0.16, -0.09, -0.14);
  neckTailShape.quadraticCurveTo(-0.14, -0.08, -0.12, 0.0);
  const neckTailGeo = extrudeCentered(neckTailShape, 0.026, 0.006, 0.006, 2, 12);

  const visorGeo = new THREE.TorusGeometry(0.164, 0.016, 8, 20, Math.PI * 0.64);

  // Ornate Halberd Polearm + Curved Crescent Axe-Head, Spear Spike, Rear Fluke & Shaft Tassel
  const shaftGeo = new THREE.CylinderGeometry(0.016, 0.020, 1.24, 12);
  const gauntletGeo = new THREE.CylinderGeometry(0.036, 0.032, 0.11, 10);
  const axeShape = new THREE.Shape();
  axeShape.moveTo(0, -0.13);
  axeShape.quadraticCurveTo(0.15, -0.09, 0.17, 0.02);
  axeShape.quadraticCurveTo(0.14, 0.12, 0, 0.15);
  axeShape.lineTo(0.022, 0.31); // tall spear spike
  axeShape.lineTo(-0.028, 0.14);
  axeShape.lineTo(-0.11, 0.04); // rear armor-piercing fluke
  axeShape.lineTo(-0.022, -0.02);
  axeShape.closePath();
  const halberdHeadGeo = extrudeCentered(axeShape, 0.015, 0.005, 0.005, 2, 14);
  halberdHeadGeo.rotateY(Math.PI / 2);
  const tasselGeo = new THREE.ConeGeometry(0.036, 0.12, 8);

  const pauldron = getPauldronGeo();
  const beltRingGeo = new THREE.TorusGeometry(0.172, 0.018, 8, 24);
  const gorgetRingGeo = new THREE.TorusGeometry(0.148, 0.016, 8, 24);
  const rivetGeo = new THREE.SphereGeometry(0.022, 8, 8);

  const res = {
    height: 1.40,
    parts: [
      { geo: body, mat: 'body' },
      { geo: beltRingGeo, pos: [0, 0.44, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      { geo: gorgetRingGeo, pos: [0, 0.72, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      // Embossed heater shield with cross, center gem & 4 corner rivets
      { geo: shieldGeo, pos: [0, 0.46, 0.23], rot: [-0.14, 0, 0], mat: 'armor' },
      { geo: crossVGeo, pos: [0, 0.47, 0.256], rot: [-0.14, 0, 0], mat: 'accent' },
      { geo: crossHGeo, pos: [0, 0.50, 0.252], rot: [-0.14, 0, 0], mat: 'accent' },
      { geo: shieldBossGeo, pos: [0, 0.50, 0.268], scale: [1.0, 1.2, 0.7], mat: 'core' },
      { geo: rivetGeo, pos: [-0.115, 0.58, 0.238], mat: 'accent' },
      { geo: rivetGeo, pos: [0.115, 0.58, 0.238], mat: 'accent' },
      { geo: rivetGeo, pos: [-0.085, 0.35, 0.262], mat: 'accent' },
      { geo: rivetGeo, pos: [0.085, 0.35, 0.262], mat: 'accent' },
      // Layered twin shoulder pauldrons
      { geo: pauldron, pos: [-0.18, 0.62, 0], rot: [0, 0, 0.52], scale: [1.05, 0.92, 1.08], mat: 'armor' },
      { geo: pauldron, pos: [0.18, 0.62, 0], rot: [0, 0, -0.52], scale: [1.05, 0.92, 1.08], mat: 'armor' },
      { geo: pauldron, pos: [-0.20, 0.56, 0], rot: [0, 0, 0.72], scale: [0.82, 0.72, 0.88], mat: 'accent' },
      { geo: pauldron, pos: [0.20, 0.56, 0], rot: [0, 0, -0.72], scale: [0.82, 0.72, 0.88], mat: 'accent' },
      // Armored gauntlet gripping polearm
      { geo: gauntletGeo, pos: [0.225, 0.53, -0.01], rot: [0.12, 0, -0.25], mat: 'armor' },
      // Sallet helmet visor, rear neck-tail guard & swept plume
      { geo: visorGeo, pos: [0, 0.88, 0.012], rot: [Math.PI / 2, 0, Math.PI * 0.18], mat: 'core' },
      { geo: neckTailGeo, pos: [0, 0.84, -0.15], rot: [0.42, 0, 0], mat: 'armor' },
      { geo: plumeGeo, pos: [0, 0.99, -0.01], mat: 'accent' },
      // Halberd polearm, ferrule, tassel & crescent head
      { geo: shaftGeo, pos: [0.24, 0.64, -0.02], rot: [0.05, 0, -0.05], mat: 'accent' },
      { geo: rivetGeo, pos: [0.262, 1.07, 0.0], scale: [1.35, 0.9, 1.35], mat: 'accent' },
      { geo: tasselGeo, pos: [0.262, 0.99, 0.03], rot: [0.25, 0, 0], mat: 'accent' },
      { geo: halberdHeadGeo, pos: [0.27, 1.20, 0.01], rot: [0.05, 0, -0.05], mat: 'armor' },
    ],
  };
  blueprintCache.set('p', res);
  return res;
}

// ==================== ROOK: GOTHIC SIEGE CITADEL KEEP ====================
function getRookBlueprint() {
  if (blueprintCache.has('r')) return blueprintCache.get('r');

  const body = smoothLathe([
    [0.0, 0.0],
    [0.38, 0.0],
    [0.385, 0.042],
    [0.345, 0.078],
    [0.358, 0.105],
    [0.30, 0.165],
    [0.28, 0.22],
    [0.248, 0.36],
    [0.218, 0.64],
    [0.238, 0.74], // machicolation corbel flare
    [0.302, 0.84],
    [0.322, 0.88],
    [0.322, 1.03], // parapet wall
    [0.24, 1.03],
    [0.225, 0.92],
    [0.0, 0.92],
  ], 32);

  const parts = [{ geo: body, mat: 'body' }];

  // 4 Sculpted Corner Watch-Turret Pilasters with Conical Spire Caps!
  const turretShaftGeo = new THREE.CylinderGeometry(0.058, 0.072, 0.74, 10);
  const turretCapGeo = new THREE.ConeGeometry(0.072, 0.15, 10);
  const buttressShape = new THREE.Shape();
  buttressShape.moveTo(0, 0.08);
  buttressShape.lineTo(0.145, 0.08);
  buttressShape.quadraticCurveTo(0.115, 0.35, 0.055, 0.58);
  buttressShape.quadraticCurveTo(0.095, 0.74, 0.115, 0.80);
  buttressShape.lineTo(0, 0.80);
  buttressShape.closePath();
  const buttressGeo = extrudeCentered(buttressShape, 0.048, 0.010, 0.010, 2, 14);

  for (let i = 0; i < 4; i++) {
    const a = (i / 4) * Math.PI * 2 + Math.PI / 4;
    parts.push({
      geo: buttressGeo,
      pos: [Math.cos(a) * 0.215, 0.02, Math.sin(a) * 0.215],
      rot: [0, -a, 0],
      mat: 'armor',
    });
    parts.push({
      geo: turretShaftGeo,
      pos: [Math.cos(a) * 0.265, 0.50, Math.sin(a) * 0.265],
      mat: 'armor',
    });
    parts.push({
      geo: turretCapGeo,
      pos: [Math.cos(a) * 0.265, 0.945, Math.sin(a) * 0.265],
      mat: 'accent',
    });
  }

  // Sculpted Gothic Pointed Portcullis Archway & Iron Grate Bars on Front Face!
  const gateArchShape = new THREE.Shape();
  gateArchShape.moveTo(-0.105, 0);
  gateArchShape.lineTo(-0.105, 0.16);
  gateArchShape.quadraticCurveTo(-0.08, 0.26, 0, 0.31);
  gateArchShape.quadraticCurveTo(0.08, 0.26, 0.105, 0.16);
  gateArchShape.lineTo(0.105, 0);
  gateArchShape.closePath();
  const gateArchGeo = extrudeCentered(gateArchShape, 0.055, 0.008, 0.008, 2, 12);
  const grateBarGeo = new THREE.CylinderGeometry(0.009, 0.009, 0.22, 6);
  parts.push({ geo: gateArchGeo, pos: [0, 0.12, 0.245], mat: 'accent' });
  for (const gx of [-0.052, -0.018, 0.018, 0.052]) {
    parts.push({ geo: grateBarGeo, pos: [gx, 0.23, 0.278], mat: 'body' });
  }

  // 8 Beveled Stepped Gothic Crenellation Merlons
  const merlonShape = new THREE.Shape();
  merlonShape.moveTo(-0.062, 0);
  merlonShape.lineTo(0.062, 0);
  merlonShape.lineTo(0.052, 0.13);
  merlonShape.lineTo(0.022, 0.185);
  merlonShape.lineTo(-0.022, 0.185);
  merlonShape.lineTo(-0.052, 0.13);
  merlonShape.closePath();
  const merlonGeo = extrudeCentered(merlonShape, 0.066, 0.010, 0.009, 2, 8);

  for (let i = 0; i < 8; i++) {
    const a = (i / 8) * Math.PI * 2;
    parts.push({
      geo: merlonGeo,
      pos: [Math.cos(a) * 0.282, 1.02, Math.sin(a) * 0.282],
      rot: [0, -a + Math.PI / 2, 0],
      mat: i % 2 === 0 ? 'accent' : 'body',
    });
  }

  // Ornate Corbel Ring + Upper Parapet Fillet + Glowing Siege-Lantern inside 4 arched gothic ribs
  const midBandGeo = new THREE.TorusGeometry(0.242, 0.018, 8, 28);
  const ringGeo = new THREE.TorusGeometry(0.292, 0.024, 10, 32);
  const topRingGeo = new THREE.TorusGeometry(0.320, 0.018, 8, 32);
  parts.push({ geo: midBandGeo, pos: [0, 0.44, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' });
  parts.push({ geo: ringGeo, pos: [0, 0.86, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' });
  parts.push({ geo: topRingGeo, pos: [0, 1.01, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' });

  const brazierCore = new THREE.OctahedronGeometry(0.112, 0);
  parts.push({ geo: brazierCore, pos: [0, 1.10, 0], scale: [0.95, 1.5, 0.95], mat: 'core' });

  // 4 delicate curved cage arches crowning the citadel lantern + finial spire
  const cageCurve = new THREE.CatmullRomCurve3([
    new THREE.Vector3(0.22, 0.98, 0),
    new THREE.Vector3(0.20, 1.18, 0),
    new THREE.Vector3(0.06, 1.28, 0),
    new THREE.Vector3(0, 1.31, 0),
  ]);
  const cageGeo = new THREE.TubeGeometry(cageCurve, 10, 0.015, 6, false);
  for (let i = 0; i < 4; i++) {
    parts.push({ geo: cageGeo, rot: [0, (i / 4) * Math.PI * 2 + Math.PI / 4, 0], mat: 'accent' });
  }
  const lanternTipGeo = new THREE.ConeGeometry(0.036, 0.11, 8);
  parts.push({ geo: lanternTipGeo, pos: [0, 1.35, 0], mat: 'accent' });

  // Glowing recessed gothic lancet arrow-slits on 4 cardinal faces
  const slitGeo = new THREE.BoxGeometry(0.028, 0.21, 0.028);
  for (let i = 0; i < 4; i++) {
    const a = (i / 4) * Math.PI * 2;
    parts.push({
      geo: slitGeo,
      pos: [Math.cos(a) * 0.232, 0.62, Math.sin(a) * 0.232],
      rot: [0, -a, 0],
      mat: 'core',
    });
  }

  const res = { height: 1.38, parts };
  blueprintCache.set('r', res);
  return res;
}

// ==================== KNIGHT: IMPERIAL BARDED DESTRIER WAR-CHARGER ====================
function getKnightBlueprint() {
  if (blueprintCache.has('n')) return blueprintCache.get('n');

  const pedestal = smoothLathe([
    [0.0, 0.0],
    [0.365, 0.0],
    [0.37, 0.042],
    [0.33, 0.078],
    [0.34, 0.105],
    [0.28, 0.165],
    [0.26, 0.225],
    [0.225, 0.305],
    [0.245, 0.335],
    [0.0, 0.335],
  ], 32);

  // Noble anatomical warhorse torso, arched stallion neck & sculpted muzzle (poll ready for twin separate ears!)
  const horseShape = new THREE.Shape();
  horseShape.moveTo(-0.20, 0.31);
  horseShape.lineTo(0.20, 0.31);
  horseShape.bezierCurveTo(0.255, 0.46, 0.245, 0.64, 0.15, 0.76);
  horseShape.bezierCurveTo(0.21, 0.80, 0.28, 0.77, 0.335, 0.80);
  horseShape.bezierCurveTo(0.40, 0.82, 0.42, 0.90, 0.36, 0.96);
  horseShape.bezierCurveTo(0.27, 1.05, 0.19, 1.13, 0.11, 1.22);
  horseShape.quadraticCurveTo(0.04, 1.27, -0.03, 1.24);
  horseShape.bezierCurveTo(-0.17, 1.18, -0.26, 1.04, -0.285, 0.82);
  horseShape.bezierCurveTo(-0.295, 0.61, -0.25, 0.43, -0.20, 0.31);

  const horseGeo = extrudeCentered(horseShape, 0.18, 0.048, 0.036, 5, 24);
  horseGeo.rotateY(-Math.PI / 2);

  // Twin Sculpted Independently-Angled Alert Warhorse Ears (left & right!)
  const earGeo = new THREE.ConeGeometry(0.038, 0.21, 8);

  // Fitted Curved Chamfron Forehead Armor Plate + Cheek Guards
  const chamfronShape = new THREE.Shape();
  chamfronShape.moveTo(0.07, 1.21);
  chamfronShape.bezierCurveTo(0.17, 1.12, 0.27, 1.04, 0.36, 0.95);
  chamfronShape.lineTo(0.38, 0.98);
  chamfronShape.bezierCurveTo(0.28, 1.08, 0.18, 1.18, 0.08, 1.28);
  chamfronShape.closePath();
  const chamfronGeo = extrudeCentered(chamfronShape, 0.12, 0.016, 0.012, 3, 18);
  chamfronGeo.rotateY(-Math.PI / 2);

  // Articulated Steel Neck Crinet Armor Lames (4 overlapping curved rings down the stallion's neck!)
  const crinetGeo = new THREE.TorusGeometry(0.165, 0.022, 8, 20, Math.PI * 1.15);

  // Flowing Sculpted Serrated Mane Crest Fin
  const maneShape = new THREE.Shape();
  maneShape.moveTo(-0.04, 1.24);
  maneShape.bezierCurveTo(-0.19, 1.19, -0.31, 1.02, -0.34, 0.74);
  maneShape.quadraticCurveTo(-0.35, 0.52, -0.24, 0.36);
  maneShape.lineTo(-0.19, 0.44);
  maneShape.quadraticCurveTo(-0.26, 0.72, -0.20, 0.98);
  maneShape.quadraticCurveTo(-0.12, 1.14, -0.02, 1.20);
  maneShape.closePath();
  const maneGeo = extrudeCentered(maneShape, 0.048, 0.014, 0.012, 3, 20);
  maneGeo.rotateY(-Math.PI / 2);

  // Scalloped Peytral Armored Breastplate + Embossed Heraldic Chest Medallion
  const peytralGeo = new THREE.SphereGeometry(0.185, 16, 12, 0, Math.PI, 0, Math.PI * 0.68);
  peytralGeo.rotateX(0.35);
  const chestGemGeo = new THREE.OctahedronGeometry(0.052, 0);

  // Sweeping Bridle Reins (left & right curved gold-trimmed reins from muzzle bit to collar!)
  const reinCurveL = new THREE.CatmullRomCurve3([
    new THREE.Vector3(-0.13, 0.85, 0.25),
    new THREE.Vector3(-0.16, 0.72, 0.14),
    new THREE.Vector3(-0.17, 0.56, 0.02),
    new THREE.Vector3(-0.18, 0.38, -0.08),
  ]);
  const reinCurveR = new THREE.CatmullRomCurve3([
    new THREE.Vector3(0.13, 0.85, 0.25),
    new THREE.Vector3(0.16, 0.72, 0.14),
    new THREE.Vector3(0.17, 0.56, 0.02),
    new THREE.Vector3(0.18, 0.38, -0.08),
  ]);
  const reinGeoL = new THREE.TubeGeometry(reinCurveL, 12, 0.014, 6, false);
  const reinGeoR = new THREE.TubeGeometry(reinCurveR, 12, 0.014, 6, false);

  const eyeGeo = new THREE.SphereGeometry(0.034, 10, 10);
  const browGeo = new THREE.BoxGeometry(0.045, 0.022, 0.11);
  const bossGeo = new THREE.CylinderGeometry(0.038, 0.046, 0.024, 12);
  bossGeo.rotateZ(Math.PI / 2);
  const hornGeo = new THREE.ConeGeometry(0.036, 0.24, 8);
  const collarGeo = new THREE.TorusGeometry(0.242, 0.028, 10, 28);

  const res = {
    height: 1.48,
    parts: [
      { geo: pedestal, mat: 'body' },
      { geo: horseGeo, mat: 'body' },
      { geo: chamfronGeo, mat: 'armor' },
      { geo: maneGeo, mat: 'accent' },
      // Twin alert ears
      { geo: earGeo, pos: [-0.068, 1.32, 0.02], rot: [0.18, 0, 0.20], mat: 'body' },
      { geo: earGeo, pos: [0.068, 1.32, 0.02], rot: [0.18, 0, -0.20], mat: 'body' },
      // 4 Articulated neck crinet armor plates
      { geo: crinetGeo, pos: [0, 0.96, -0.08], rot: [1.15, 0, Math.PI * 0.92], mat: 'armor' },
      { geo: crinetGeo, pos: [0, 0.80, -0.10], rot: [1.32, 0, Math.PI * 0.92], mat: 'armor' },
      { geo: crinetGeo, pos: [0, 0.64, -0.08], rot: [1.45, 0, Math.PI * 0.92], mat: 'armor' },
      { geo: crinetGeo, pos: [0, 0.48, -0.04], rot: [1.55, 0, Math.PI * 0.92], mat: 'accent' },
      // Peytral chest armor & emblem
      { geo: collarGeo, pos: [0, 0.325, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      { geo: peytralGeo, pos: [0, 0.50, 0.135], scale: [1.08, 1.18, 0.88], mat: 'armor' },
      { geo: chestGemGeo, pos: [0, 0.52, 0.285], scale: [0.9, 1.25, 0.6], mat: 'core' },
      // Forehead war-spire, armored brows, glowing eyes, cheek bosses & sweeping reins
      { geo: hornGeo, pos: [0, 1.22, 0.20], rot: [0.85, 0, 0], mat: 'accent' },
      { geo: browGeo, pos: [-0.118, 1.07, 0.16], rot: [0.22, 0.15, -0.22], mat: 'accent' },
      { geo: browGeo, pos: [0.118, 1.07, 0.16], rot: [0.22, -0.15, 0.22], mat: 'accent' },
      { geo: eyeGeo, pos: [-0.122, 1.03, 0.16], scale: [0.7, 0.85, 1.3], mat: 'core' },
      { geo: eyeGeo, pos: [0.122, 1.03, 0.16], scale: [0.7, 0.85, 1.3], mat: 'core' },
      { geo: bossGeo, pos: [-0.132, 0.85, 0.25], mat: 'accent' },
      { geo: bossGeo, pos: [0.132, 0.85, 0.25], mat: 'accent' },
      { geo: reinGeoL, mat: 'accent' },
      { geo: reinGeoR, mat: 'accent' },
    ],
  };
  blueprintCache.set('n', res);
  return res;
}

// ==================== BISHOP: HIGH INQUISITOR / BATTLE-ARCANIST ====================
function getBishopBlueprint() {
  if (blueprintCache.has('b')) return blueprintCache.get('b');

  const body = smoothLathe([
    [0.0, 0.0],
    [0.365, 0.0],
    [0.37, 0.042],
    [0.335, 0.078],
    [0.345, 0.105],
    [0.28, 0.175],
    [0.245, 0.27],
    [0.17, 0.49],
    [0.14, 0.73],
    [0.175, 0.78],
    [0.24, 0.845], // grand sculpted mantle collar
    [0.145, 0.905],
    [0.135, 0.955],
    [0.188, 1.02], // mitre headband
    [0.0, 1.02],
  ], 32);

  // Twin-Peaked Curved Gothic Mitre with open center cleft
  const mitreHalfShape = new THREE.Shape();
  mitreHalfShape.moveTo(-0.16, 0.0);
  mitreHalfShape.bezierCurveTo(-0.20, 0.15, -0.16, 0.32, 0.0, 0.47);
  mitreHalfShape.bezierCurveTo(0.16, 0.32, 0.20, 0.15, 0.16, 0.0);
  mitreHalfShape.closePath();
  const mitreLeafGeo = extrudeCentered(mitreHalfShape, 0.048, 0.015, 0.012, 3, 20);

  // Flowing Liturgical Front Stole Sash + Sculpted Shoulder Shawl Mantle Wings
  const stoleGeo = new THREE.BoxGeometry(0.085, 0.66, 0.042);
  const shawlShape = new THREE.Shape();
  shawlShape.moveTo(0, 0.09);
  shawlShape.bezierCurveTo(0.15, 0.12, 0.25, 0.02, 0.26, -0.18);
  shawlShape.quadraticCurveTo(0.14, -0.11, 0.05, -0.24);
  shawlShape.lineTo(0, -0.05);
  shawlShape.closePath();
  const shawlGeo = extrudeCentered(shawlShape, 0.038, 0.012, 0.010, 3, 18);

  // Floating Arcane Teardrop Relic + Twin Orbital Halo Rings inside Mitre Cleft
  const relicGeo = new THREE.OctahedronGeometry(0.092, 1);
  const haloRingGeo = new THREE.TorusGeometry(0.115, 0.012, 8, 24);
  const chestGemGeo = new THREE.OctahedronGeometry(0.046, 0);

  // Grand Battle-Crosier Crescent Staff + Floating Mana Orb cradled inside!
  const staffShaft = new THREE.CylinderGeometry(0.016, 0.020, 1.38, 12);
  const staffCollar = new THREE.TorusGeometry(0.032, 0.012, 8, 16);
  const crosierShape = new THREE.Shape();
  crosierShape.absarc(0, 0, 0.125, -Math.PI * 0.38, Math.PI * 1.18, false);
  crosierShape.absarc(0.018, 0, 0.076, Math.PI * 1.18, -Math.PI * 0.38, true);
  crosierShape.closePath();
  const crosierHeadGeo = extrudeCentered(crosierShape, 0.024, 0.007, 0.007, 2, 20);
  const staffOrbGeo = new THREE.OctahedronGeometry(0.042, 0);

  const headbandGeo = new THREE.TorusGeometry(0.192, 0.024, 10, 28);
  const collarRingGeo = new THREE.TorusGeometry(0.235, 0.020, 10, 28);

  const res = {
    height: 1.60,
    parts: [
      { geo: body, mat: 'body' },
      { geo: collarRingGeo, pos: [0, 0.84, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      { geo: headbandGeo, pos: [0, 1.01, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      // Front liturgical stole & chest reliquary jewel
      { geo: stoleGeo, pos: [0, 0.49, 0.16], rot: [-0.14, 0, 0], mat: 'accent' },
      { geo: chestGemGeo, pos: [0, 0.78, 0.215], scale: [1.0, 1.35, 0.65], mat: 'core' },
      // Twin-peaked gothic mitre + floating relic + orbital arcane halo
      { geo: mitreLeafGeo, pos: [0, 1.01, 0.078], rot: [0.16, 0, 0], mat: 'body' },
      { geo: mitreLeafGeo, pos: [0, 1.01, -0.078], rot: [-0.16, 0, 0], mat: 'armor' },
      { geo: relicGeo, pos: [0, 1.27, 0], scale: [0.78, 1.52, 0.78], mat: 'core' },
      { geo: haloRingGeo, pos: [0, 1.27, 0], rot: [0.45, 0.35, 0], mat: 'accent' },
      // Sweeping shoulder shawl mantle wings
      { geo: shawlGeo, pos: [0.115, 0.81, -0.02], rot: [0, -0.28, 0], mat: 'armor' },
      { geo: shawlGeo, pos: [-0.115, 0.81, -0.02], rot: [0, Math.PI + 0.28, 0], mat: 'armor' },
      // Grand battle-crosier staff + collar + crescent head + floating mana crystal
      { geo: staffShaft, pos: [0.245, 0.70, 0.05], rot: [0.04, 0, -0.07], mat: 'accent' },
      { geo: staffCollar, pos: [0.278, 1.26, 0.07], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      { geo: crosierHeadGeo, pos: [0.305, 1.44, 0.075], rot: [0, 0.4, -0.07], mat: 'accent' },
      { geo: staffOrbGeo, pos: [0.305, 1.44, 0.075], scale: [0.9, 1.25, 0.9], mat: 'core' },
    ],
  };
  blueprintCache.set('b', res);
  return res;
}

// ==================== QUEEN: SOVEREIGN VALKYRIE EMPRESS ====================
function getQueenBlueprint() {
  if (blueprintCache.has('q')) return blueprintCache.get('q');

  const body = smoothLathe([
    [0.0, 0.0],
    [0.395, 0.0],
    [0.40, 0.048],
    [0.36, 0.088],
    [0.37, 0.115],
    [0.305, 0.185],
    [0.275, 0.29],
    [0.198, 0.52], // graceful armored waist
    [0.148, 0.78],
    [0.17, 0.88],
    [0.252, 0.98], // sculpted corset gorget
    [0.158, 1.07],
    [0.18, 1.20],
    [0.268, 1.36], // crown circlet flare
    [0.225, 1.40],
    [0.142, 1.32],
    [0.0, 1.33],
  ], 36);

  const parts = [{ geo: body, mat: 'body' }];

  // Sweeping DOUBLE-TIERED Multi-Feathered Valkyrie Wings (upper primary + lower secondary pinions!)
  const wingShape = new THREE.Shape();
  wingShape.moveTo(0, 0);
  wingShape.bezierCurveTo(0.11, 0.20, 0.26, 0.40, 0.38, 0.49);
  wingShape.quadraticCurveTo(0.27, 0.29, 0.31, 0.24);
  wingShape.quadraticCurveTo(0.20, 0.13, 0.24, 0.08);
  wingShape.quadraticCurveTo(0.13, 0.01, 0.16, -0.07);
  wingShape.quadraticCurveTo(0.06, -0.10, 0, -0.06);
  wingShape.closePath();
  const wingGeo = extrudeCentered(wingShape, 0.026, 0.008, 0.008, 2, 20);

  // Upper primary Valkyrie wings
  parts.push({ geo: wingGeo, pos: [0.125, 1.00, -0.105], rot: [-0.14, -0.45, 0.05], mat: 'armor' });
  parts.push({ geo: wingGeo, pos: [-0.125, 1.00, -0.105], rot: [-0.14, Math.PI + 0.45, -0.05], mat: 'armor' });
  // Lower secondary gilded feathered pinions
  parts.push({ geo: wingGeo, pos: [0.11, 0.84, -0.12], rot: [-0.18, -0.58, -0.32], scale: [0.76, 0.72, 0.85], mat: 'accent' });
  parts.push({ geo: wingGeo, pos: [-0.11, 0.84, -0.12], rot: [-0.18, Math.PI + 0.58, 0.32], scale: [0.76, 0.72, 0.85], mat: 'accent' });

  // Radiant Sovereign Runeblade / Scepter planted beside her flank!
  const bladeShape = new THREE.Shape();
  bladeShape.moveTo(0, -0.42);
  bladeShape.lineTo(0.036, -0.34);
  bladeShape.lineTo(0.028, 0.32);
  bladeShape.lineTo(0, 0.46);
  bladeShape.lineTo(-0.028, 0.32);
  bladeShape.lineTo(-0.036, -0.34);
  bladeShape.closePath();
  const runebladeGeo = extrudeCentered(bladeShape, 0.016, 0.005, 0.005, 2, 8);
  const guardGeo = new THREE.BoxGeometry(0.18, 0.028, 0.032);
  const hiltGeo = new THREE.CylinderGeometry(0.016, 0.018, 0.16, 8);
  const pommelGeo = new THREE.OctahedronGeometry(0.032, 0);
  parts.push({ geo: runebladeGeo, pos: [0.27, 0.62, 0.11], rot: [0.06, -0.3, -0.06], mat: 'core' });
  parts.push({ geo: guardGeo, pos: [0.29, 1.04, 0.12], rot: [0.06, -0.3, -0.06], mat: 'accent' });
  parts.push({ geo: hiltGeo, pos: [0.296, 1.13, 0.125], rot: [0.06, -0.3, -0.06], mat: 'armor' });
  parts.push({ geo: pommelGeo, pos: [0.302, 1.22, 0.13], mat: 'accent' });

  // Sculpted 8-Petal Curved Fleur-de-Lis Coronet Spires + 8 Jeweled Pearl-Orbs on Spire Tips!
  const petalShape = new THREE.Shape();
  petalShape.moveTo(-0.042, 0);
  petalShape.quadraticCurveTo(-0.028, 0.12, 0, 0.26);
  petalShape.quadraticCurveTo(0.028, 0.12, 0.042, 0);
  petalShape.closePath();
  const petalGeo = extrudeCentered(petalShape, 0.022, 0.006, 0.006, 2, 12);
  const pearlGeo = new THREE.SphereGeometry(0.026, 8, 8);

  for (let i = 0; i < 8; i++) {
    const a = (i / 8) * Math.PI * 2;
    parts.push({
      geo: petalGeo,
      pos: [Math.cos(a) * 0.23, 1.37, Math.sin(a) * 0.23],
      rot: [Math.sin(a) * 0.26, -a + Math.PI / 2, -Math.cos(a) * 0.26],
      mat: i % 2 === 0 ? 'accent' : 'armor',
    });
    parts.push({
      geo: pearlGeo,
      pos: [Math.cos(a) * 0.285, 1.62, Math.sin(a) * 0.285],
      mat: i % 2 === 0 ? 'core' : 'accent',
    });
  }

  // Ornate Girdle, Gorget Brooch Gem, Crown Circlet + Sovereign Star-Diamond Halo!
  const crownBand = new THREE.TorusGeometry(0.252, 0.025, 10, 32);
  const waistBand = new THREE.TorusGeometry(0.175, 0.022, 10, 28);
  const gorgetBand = new THREE.TorusGeometry(0.235, 0.018, 8, 28);
  const starCore = new THREE.OctahedronGeometry(0.118, 0);
  const broochGem = new THREE.OctahedronGeometry(0.048, 0);
  const haloGeo = new THREE.TorusGeometry(0.155, 0.014, 8, 24);

  parts.push({ geo: crownBand, pos: [0, 1.37, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' });
  parts.push({ geo: waistBand, pos: [0, 0.77, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' });
  parts.push({ geo: gorgetBand, pos: [0, 0.98, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' });
  parts.push({ geo: broochGem, pos: [0, 0.94, 0.245], scale: [0.95, 1.35, 0.6], mat: 'core' });
  parts.push({ geo: starCore, pos: [0, 1.60, 0], scale: [0.9, 1.52, 0.9], mat: 'core' });
  parts.push({ geo: haloGeo, pos: [0, 1.60, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' });

  const res = { height: 1.80, parts };
  blueprintCache.set('q', res);
  return res;
}

// ==================== KING: IMPERATOR SOVEREIGN WARLORD ====================
function getKingBlueprint() {
  if (blueprintCache.has('k')) return blueprintCache.get('k');

  const body = smoothLathe([
    [0.0, 0.0],
    [0.425, 0.0],
    [0.43, 0.052],
    [0.39, 0.098],
    [0.402, 0.125],
    [0.33, 0.205],
    [0.295, 0.31],
    [0.22, 0.58],
    [0.178, 0.90],
    [0.295, 1.02], // grand imperial collar
    [0.195, 1.12],
    [0.222, 1.28],
    [0.302, 1.46], // imperial diadem base
    [0.258, 1.54],
    [0.155, 1.59],
    [0.0, 1.61],
  ], 36);

  const parts = [{ geo: body, mat: 'body' }];

  // Curved Royal Armored Shoulder Pauldrons (4 cardinal contoured domes + embossed lion-boss studs!)
  const pauldron = getPauldronGeo();
  const studBoss = new THREE.OctahedronGeometry(0.042, 0);
  parts.push({ geo: pauldron, pos: [-0.255, 1.00, 0], rot: [0, 0, 0.62], scale: [1.4, 1.2, 1.3], mat: 'armor' });
  parts.push({ geo: pauldron, pos: [0.255, 1.00, 0], rot: [0, 0, -0.62], scale: [1.4, 1.2, 1.3], mat: 'armor' });
  parts.push({ geo: pauldron, pos: [0, 1.00, 0.225], rot: [0.58, 0, 0], scale: [1.18, 1.08, 1.12], mat: 'armor' });
  parts.push({ geo: pauldron, pos: [0, 1.00, -0.225], rot: [-0.58, 0, 0], scale: [1.18, 1.08, 1.12], mat: 'armor' });
  parts.push({ geo: studBoss, pos: [-0.355, 1.02, 0], scale: [0.7, 1.0, 1.0], mat: 'accent' });
  parts.push({ geo: studBoss, pos: [0.355, 1.02, 0], scale: [0.7, 1.0, 1.0], mat: 'accent' });

  // MAJESTIC TWO-HANDED IMPERIAL GREATSWORD PLANTED UPRIGHT BEFORE THE WARLORD!
  const gsBladeShape = new THREE.Shape();
  gsBladeShape.moveTo(0, 0.0);
  gsBladeShape.lineTo(0.056, 0.12);
  gsBladeShape.lineTo(0.064, 0.72);
  gsBladeShape.lineTo(-0.064, 0.72);
  gsBladeShape.lineTo(-0.056, 0.12);
  gsBladeShape.closePath();
  const gsBladeGeo = extrudeCentered(gsBladeShape, 0.022, 0.006, 0.006, 2, 8);
  const gsGuardShape = new THREE.Shape();
  gsGuardShape.moveTo(-0.22, -0.02);
  gsGuardShape.quadraticCurveTo(0, -0.055, 0.22, -0.02);
  gsGuardShape.lineTo(0.24, 0.045);
  gsGuardShape.quadraticCurveTo(0, 0.015, -0.24, 0.045);
  gsGuardShape.closePath();
  const gsGuardGeo = extrudeCentered(gsGuardShape, 0.036, 0.008, 0.008, 2, 12);
  const gsGripGeo = new THREE.CylinderGeometry(0.022, 0.026, 0.22, 10);
  const gsPommelGeo = new THREE.OctahedronGeometry(0.048, 0);
  const gsFullerGeo = new THREE.BoxGeometry(0.020, 0.56, 0.036);

  parts.push({ geo: gsBladeGeo, pos: [0, 0.08, 0.30], mat: 'armor' });
  parts.push({ geo: gsFullerGeo, pos: [0, 0.46, 0.30], mat: 'core' });
  parts.push({ geo: gsGuardGeo, pos: [0, 0.81, 0.30], mat: 'accent' });
  parts.push({ geo: gsGripGeo, pos: [0, 0.94, 0.30], mat: 'body' });
  parts.push({ geo: gsPommelGeo, pos: [0, 1.07, 0.30], scale: [1.0, 1.25, 0.85], mat: 'core' });

  // Glowing Greathelm Visor Eyes beneath Imperial Crown Diadem
  const kingVisorGeo = new THREE.TorusGeometry(0.215, 0.018, 8, 22, Math.PI * 0.58);
  parts.push({ geo: kingVisorGeo, pos: [0, 1.25, 0.015], rot: [Math.PI / 2, 0, Math.PI * 0.21], mat: 'core' });

  // Closed Imperial Arched Crown Ribs (4 sweeping curves meeting at the imperial orb!)
  for (let i = 0; i < 4; i++) {
    const a = (i / 4) * Math.PI * 2;
    const curve = new THREE.CatmullRomCurve3([
      new THREE.Vector3(Math.cos(a) * 0.27, 1.47, Math.sin(a) * 0.27),
      new THREE.Vector3(Math.cos(a) * 0.25, 1.65, Math.sin(a) * 0.25),
      new THREE.Vector3(Math.cos(a) * 0.08, 1.74, Math.sin(a) * 0.08),
      new THREE.Vector3(0, 1.75, 0),
    ]);
    const archGeo = new THREE.TubeGeometry(curve, 14, 0.024, 8, false);
    parts.push({ geo: archGeo, mat: 'accent' });
  }

  // Imperial Orb + Sculpted Flared Gothic Cross Pattée Finial
  const orbGeo = new THREE.SphereGeometry(0.086, 16, 16);
  const crossShape = new THREE.Shape();
  crossShape.moveTo(-0.034, -0.16);
  crossShape.lineTo(0.034, -0.16);
  crossShape.lineTo(0.024, -0.026);
  crossShape.lineTo(0.145, -0.046);
  crossShape.lineTo(0.145, 0.046);
  crossShape.lineTo(0.024, 0.026);
  crossShape.lineTo(0.048, 0.175);
  crossShape.lineTo(-0.048, 0.175);
  crossShape.lineTo(-0.024, 0.026);
  crossShape.lineTo(-0.145, 0.046);
  crossShape.lineTo(-0.145, -0.046);
  crossShape.lineTo(-0.024, -0.026);
  crossShape.closePath();
  const crossGeo = extrudeCentered(crossShape, 0.044, 0.010, 0.008, 2, 8);

  const heartGem = new THREE.OctahedronGeometry(0.058, 0);
  const collarRing = new THREE.TorusGeometry(0.285, 0.028, 10, 32);
  const crownCirclet = new THREE.TorusGeometry(0.29, 0.030, 10, 32);

  // Flowing Broad Royal Mantle War-Cape draped down the Imperator's back + 8 Jeweled Crown Studs
  const cloakShape = new THREE.Shape();
  cloakShape.moveTo(-0.21, 0.99);
  cloakShape.lineTo(0.21, 0.99);
  cloakShape.bezierCurveTo(0.30, 0.64, 0.34, 0.32, 0.36, 0.12);
  cloakShape.quadraticCurveTo(0, 0.04, -0.36, 0.12);
  cloakShape.bezierCurveTo(-0.34, 0.32, -0.30, 0.64, -0.21, 0.99);
  const cloakGeo = extrudeCentered(cloakShape, 0.036, 0.010, 0.008, 2, 16);
  parts.push({ geo: cloakGeo, pos: [0, 0, -0.24], rot: [0.18, 0, 0], mat: 'armor' });

  const crownStudGeo = new THREE.OctahedronGeometry(0.028, 0);
  for (let i = 0; i < 8; i++) {
    const a = (i / 8) * Math.PI * 2;
    parts.push({
      geo: crownStudGeo,
      pos: [Math.cos(a) * 0.305, 1.46, Math.sin(a) * 0.305],
      mat: i % 2 === 0 ? 'core' : 'accent',
    });
  }

  parts.push({ geo: collarRing, pos: [0, 1.02, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' });
  parts.push({ geo: crownCirclet, pos: [0, 1.46, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' });
  parts.push({ geo: orbGeo, pos: [0, 1.75, 0], mat: 'accent' });
  parts.push({ geo: crossGeo, pos: [0, 1.98, 0], mat: 'accent' });
  parts.push({ geo: heartGem, pos: [0, 1.98, 0], scale: [1.0, 1.0, 1.38], mat: 'core' });

  const res = { height: 2.18, parts };
  blueprintCache.set('k', res);
  return res;
}

export function getPieceBlueprint(type) {
  switch (type) {
    case 'p': return getPawnBlueprint();
    case 'r': return getRookBlueprint();
    case 'n': return getKnightBlueprint();
    case 'b': return getBishopBlueprint();
    case 'q': return getQueenBlueprint();
    case 'k': return getKingBlueprint();
    default: return getPawnBlueprint();
  }
}

export function createPieceMaterials(theme, { isMobile = false } = {}) {
  const { normalMap, roughnessMap } = createArmorMaps();

  // On mobile (Snapdragon 870 / Adreno 650), use fast MeshStandardMaterial (cuts PBR fragment ALU ~45% vs clearcoat!)
  // while keeping identical normalMap + roughnessMap forged-steel warrior detail!
  const MatCtor = isMobile ? THREE.MeshStandardMaterial : THREE.MeshPhysicalMaterial;
  const coat = (cc, ccr) => (isMobile ? {} : { clearcoat: cc, clearcoatRoughness: ccr });

  const whiteBody = new MatCtor({
    color: theme.whitePieceColor,
    emissive: theme.whitePieceEmissive,
    emissiveIntensity: 0.26,
    metalness: Math.min(0.72, theme.whitePieceMetalness + 0.12),
    roughness: Math.max(0.18, theme.whitePieceRoughness + 0.04),
    ...coat(0.55, 0.14),
    normalMap,
    normalScale: new THREE.Vector2(0.42, 0.42),
    roughnessMap,
  });

  const whiteArmor = new MatCtor({
    color: new THREE.Color(theme.whitePieceColor).lerp(new THREE.Color(theme.whitePieceAccent), 0.34),
    emissive: theme.whitePieceEmissive,
    emissiveIntensity: 0.30,
    metalness: 0.82,
    roughness: 0.22,
    ...coat(0.42, 0.16),
    normalMap,
    normalScale: new THREE.Vector2(0.55, 0.55),
    roughnessMap,
  });

  const whiteAccent = new MatCtor({
    color: theme.whitePieceAccent,
    emissive: theme.whitePieceAccent,
    emissiveIntensity: 0.45,
    metalness: 0.94,
    roughness: 0.16,
    ...coat(0.35, 0.12),
  });

  const whiteCore = new THREE.MeshStandardMaterial({
    color: 0xffffff,
    emissive: theme.whitePieceAccent,
    emissiveIntensity: 1.85,
    metalness: 0.2,
    roughness: 0.08,
  });

  const blackBody = new MatCtor({
    color: theme.blackPieceColor,
    emissive: theme.blackPieceEmissive,
    emissiveIntensity: 0.34,
    metalness: Math.min(0.86, theme.blackPieceMetalness + 0.12),
    roughness: Math.max(0.16, theme.blackPieceRoughness + 0.04),
    ...coat(0.62, 0.12),
    normalMap,
    normalScale: new THREE.Vector2(0.48, 0.48),
    roughnessMap,
  });

  const blackArmor = new MatCtor({
    color: new THREE.Color(theme.blackPieceColor).lerp(new THREE.Color(theme.blackPieceAccent), 0.28),
    emissive: theme.blackPieceEmissive,
    emissiveIntensity: 0.42,
    metalness: 0.88,
    roughness: 0.20,
    ...coat(0.45, 0.15),
    normalMap,
    normalScale: new THREE.Vector2(0.58, 0.58),
    roughnessMap,
  });

  const blackAccent = new MatCtor({
    color: theme.blackPieceAccent,
    emissive: theme.blackPieceAccent,
    emissiveIntensity: 0.65,
    metalness: 0.94,
    roughness: 0.15,
    ...coat(0.35, 0.12),
  });

  const blackCore = new THREE.MeshStandardMaterial({
    color: 0xffffff,
    emissive: theme.blackPieceAccent,
    emissiveIntensity: 1.95,
    metalness: 0.2,
    roughness: 0.08,
  });

  return {
    whiteBody, whiteArmor, whiteAccent, whiteCore,
    blackBody, blackArmor, blackAccent, blackCore,
  };
}

export function updatePieceMaterialsForTheme(mats, theme) {
  mats.whiteBody.color.setHex(theme.whitePieceColor);
  mats.whiteBody.emissive.setHex(theme.whitePieceEmissive);
  mats.whiteBody.metalness = Math.min(0.75, theme.whitePieceMetalness + 0.14);
  mats.whiteBody.roughness = Math.max(0.14, theme.whitePieceRoughness);

  mats.whiteArmor.color.setHex(theme.whitePieceColor).lerp(new THREE.Color(theme.whitePieceAccent), 0.32);
  mats.whiteArmor.emissive.setHex(theme.whitePieceEmissive);

  mats.whiteAccent.color.setHex(theme.whitePieceAccent);
  mats.whiteAccent.emissive.setHex(theme.whitePieceAccent);
  mats.whiteCore.emissive.setHex(theme.whitePieceAccent);

  mats.blackBody.color.setHex(theme.blackPieceColor);
  mats.blackBody.emissive.setHex(theme.blackPieceEmissive);
  mats.blackBody.metalness = Math.min(0.85, theme.blackPieceMetalness + 0.12);
  mats.blackBody.roughness = Math.max(0.14, theme.blackPieceRoughness);

  mats.blackArmor.color.setHex(theme.blackPieceColor).lerp(new THREE.Color(theme.blackPieceAccent), 0.26);
  mats.blackArmor.emissive.setHex(theme.blackPieceEmissive);

  mats.blackAccent.color.setHex(theme.blackPieceAccent);
  mats.blackAccent.emissive.setHex(theme.blackPieceAccent);
  mats.blackCore.emissive.setHex(theme.blackPieceAccent);
}

let sharedBaseRingGeo = null;
let sharedShadowGeo = null;
let sharedShadowMat = null;
const mergedBlueprintCache = new Map();

// Normalize attributes and merge all sub-part geometries that share the same material slot.
// Cuts per-warrior draw calls from 10-18 down to at most 4 (huge 120Hz win on Snapdragon 870 / Adreno 650!).
function getMergedBlueprint(type) {
  if (mergedBlueprintCache.has(type)) return mergedBlueprintCache.get(type);
  const raw = getPieceBlueprint(type);
  const buckets = { body: [], armor: [], accent: [], core: [] };
  const mat4 = new THREE.Matrix4();
  const euler = new THREE.Euler();
  const quat = new THREE.Quaternion();
  const pos = new THREE.Vector3();
  const scale = new THREE.Vector3();

  for (const part of raw.parts) {
    let g = part.geo.index ? part.geo.toNonIndexed() : part.geo.clone();
    if (!g.attributes.normal) g.computeVertexNormals();
    // Ensure consistent UV attribute so mergeGeometries succeeds across every Lathe/Extrude/Tube/Sphere part
    if (!g.attributes.uv) {
      const count = g.attributes.position.count;
      g.setAttribute('uv', new THREE.BufferAttribute(new Float32Array(count * 2), 2));
    }
    // Strip any extraneous attributes beyond position, normal, uv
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

  // Merge base filigree ring straight into the 'accent' slot too!
  if (!sharedBaseRingGeo) {
    sharedBaseRingGeo = new THREE.TorusGeometry(0.355, 0.018, 10, 32);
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

  // Also pre-merge a single 1-draw-call unified geometry for translucent Knight ghost afterimages!
  const allForGhost = mergedParts.map((p) => p.geo.clone());
  const ghostGeo = mergeGeometries(allForGhost, false);
  allForGhost.forEach((g) => g.dispose());

  const packed = { height: raw.height, ringScale, parts: mergedParts, ghostGeo };
  mergedBlueprintCache.set(type, packed);
  return packed;
}

export function preloadAllBlueprints() {
  for (const t of ['p', 'r', 'n', 'b', 'q', 'k']) {
    getMergedBlueprint(t);
  }
}

export function buildPieceMesh(type, color, materials, { includeShadow = true, castShadow = true, receiveShadow = true } = {}) {
  const group = new THREE.Group();
  const blueprint = getMergedBlueprint(type);

  const pickMat = (slot) => {
    if (color === 'w') {
      if (slot === 'core') return materials.whiteCore;
      if (slot === 'accent') return materials.whiteAccent;
      if (slot === 'armor') return materials.whiteArmor;
      return materials.whiteBody;
    } else {
      if (slot === 'core') return materials.blackCore;
      if (slot === 'accent') return materials.blackAccent;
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

  // Grounded Ambient-Occlusion Contact Shadow Disk so warriors sit with physical weight!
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
  const blueprint = getMergedBlueprint(type);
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
