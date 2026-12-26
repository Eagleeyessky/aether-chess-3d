import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';
import { createArmorMaps, createContactShadowTexture, createCloakTexture } from './textures.js';

// CHIVALRY CHESS v4.1 — Torn Banner-Inspired AGATHA KNIGHTS (White) vs MASON ORDER (Black)!
// Every warrior features articulated limbs/weapons + real-time GPU wind-billowing flowing cloaks!
// WHITE (AGATHA KNIGHTS — Royal Cobalt Blue, Polished Silver-Ivory Steel & Lion Gold):
//   Pawn: Agatha Man-at-Arms Infantry | Rook: Agatha Stone Fortress Bastion
//   Knight: Agatha Mounted Knight     | Bishop: Agatha Templar Battle-Cleric
//   Queen: Agatha Sovereign Queen     | King: Agatha High King (Greatsword & Lion Crown)
// BLACK (MASON ORDER — Blackened Forged Iron, Blood-Crimson & Spiked War-Bronze):
//   Pawn: Mason Raider / Corsair      | Rook: Mason Scythed Iron War-Chariot
//   Knight: Mason Dread Cavalry       | Bishop: Mason Dark Inquisitor
//   Queen: Mason Dread Empress Khatun | King: Mason Dread Warlord Sultan (Spiked Plate & Kilij)

const blueprintCache = new Map();
const mergedBlueprintCache = new Map();
let mobileLodEnabled = false;

// Shared zero-CPU GPU Wind Uniform driving ALL 32 warrior cloaks & courtyard banners simultaneously at 120 FPS!
const sharedWindUniforms = {
  uCloakTime: { value: 0 },
};

export function updateCloakWindTime(elapsed) {
  sharedWindUniforms.uCloakTime.value = elapsed;
}

// Patch any MeshStandardMaterial / MeshPhysicalMaterial with real-time multi-octave GPU cloth billowing!
// Works identically on BOTH GPU-instanced idle warriors (#ifdef USE_INSTANCING) AND moving articulated warriors!
export function patchWindClothMaterial(mat, ampScale = 1.0) {
  const amp = Number(ampScale).toFixed(3);
  mat.customProgramCacheKey = () => `chivalry_wind_cloth_${amp}`;
  mat.onBeforeCompile = (shader) => {
    shader.uniforms.uCloakTime = sharedWindUniforms.uCloakTime;
    shader.vertexShader =
      `uniform float uCloakTime;\n` +
      shader.vertexShader.replace(
        '#include <begin_vertex>',
        `#include <begin_vertex>
        {
          float hang = pow(clamp(1.0 - uv.y, 0.0, 1.0), 1.32);
          #ifdef USE_INSTANCING
            vec3 wOrigin = (modelMatrix * instanceMatrix * vec4(0.0, 0.0, 0.0, 1.0)).xyz;
          #else
            vec3 wOrigin = (modelMatrix * vec4(0.0, 0.0, 0.0, 1.0)).xyz;
          #endif
          float phase = wOrigin.x * 1.45 + wOrigin.z * 1.85;
          float t = uCloakTime;
          float gust = 0.72 + 0.38 * sin(t * 1.45 + wOrigin.x * 0.42 + wOrigin.z * 0.36);
          float w1 = sin(t * 4.5 - hang * 5.4 + phase) * 0.115;
          float w2 = sin(t * 8.2 - hang * 9.0 + position.x * 10.5 + phase * 1.7) * 0.042;
          float swayX = cos(t * 3.1 - hang * 4.0 + phase * 1.3) * 0.058;
          float amp = ${amp};
          transformed.z -= (0.042 * gust + (w1 + w2) * gust) * hang * amp;
          transformed.x += swayX * gust * hang * amp;
          transformed.y += abs(w1) * 0.028 * hang * amp;
        }`
      );
  };
  return mat;
}

// GPU Traveling Specular Glint + Fresnel Metallic Rim Shader for Forged Steel Plate, Gold Trim & Blades!
// Works identically across BOTH GPU-instanced idle warriors & articulated moving pieces at ~0ms CPU cost!
export function patchGlintingMetalMaterial(mat, {
  rimColor = 0xc8e4ff,
  glintColor = 0xffffff,
  rimStrength = 0.42,
  glintStrength = 0.65,
  glintPower = 26.0,
  key = 'metal',
} = {}) {
  const rc = new THREE.Color(rimColor);
  const gc = new THREE.Color(glintColor);
  const rStr = Number(rimStrength).toFixed(3);
  const gStr = Number(glintStrength).toFixed(3);
  const gPow = Number(glintPower).toFixed(2);
  const rcVec = `vec3(${rc.r.toFixed(3)}, ${rc.g.toFixed(3)}, ${rc.b.toFixed(3)})`;
  const gcVec = `vec3(${gc.r.toFixed(3)}, ${gc.g.toFixed(3)}, ${gc.b.toFixed(3)})`;

  mat.customProgramCacheKey = () => `chivalry_glint_${key}`;
  mat.onBeforeCompile = (shader) => {
    shader.uniforms.uCloakTime = sharedWindUniforms.uCloakTime;
    shader.vertexShader =
      `varying vec3 vGlintWPos;\n` +
      shader.vertexShader.replace(
        '#include <begin_vertex>',
        `#include <begin_vertex>
        #ifdef USE_INSTANCING
          vGlintWPos = (modelMatrix * instanceMatrix * vec4(transformed, 1.0)).xyz;
        #else
          vGlintWPos = (modelMatrix * vec4(transformed, 1.0)).xyz;
        #endif`
      );
    shader.fragmentShader =
      `uniform float uCloakTime;\nvarying vec3 vGlintWPos;\n` +
      shader.fragmentShader.replace(
        '#include <emissivemap_fragment>',
        `#include <emissivemap_fragment>
        {
          vec3 gN = normalize(normal);
          vec3 gV = normalize(vViewPosition);
          float fres = pow(1.0 - clamp(abs(dot(gN, gV)), 0.0, 1.0), 2.8);
          float band = sin(uCloakTime * 1.85 + vGlintWPos.y * 5.8 + vGlintWPos.x * 2.3 + vGlintWPos.z * 2.1);
          float glint = pow(max(0.0, band), ${gPow});
          float sparkle = pow(max(0.0, dot(reflect(-gV, gN), normalize(vec3(0.45, 0.82, 0.35)))), 14.0) * 0.45;
          totalEmissiveRadiance += ${rcVec} * (fres * ${rStr}) + ${gcVec} * ((glint + sparkle) * ${gStr});
        }`
      );
  };
  return mat;
}

// High-subdivision sculpted flowing medieval cape geometry (origin [0,0,0] pinned at shoulder clasp, hangs to -len!)
// uv.y = 1 at top collar (0% displacement), uv.y = 0 at bottom hem (100% billowing wind physics!)
function getFlowingCloakGeo(topW = 0.24, botW = 0.44, len = 0.68, curveDepth = 0.09, tattered = false) {
  const key = `_cloak_${topW}_${botW}_${len}_${curveDepth}_${tattered ? 1 : 0}_${mobileLodEnabled ? 1 : 0}`;
  if (blueprintCache.has(key)) return blueprintCache.get(key);

  const segX = mobileLodEnabled ? 6 : 8;
  const segY = mobileLodEnabled ? 7 : 10;
  const geo = new THREE.PlaneGeometry(1, 1, segX, segY);
  const pos = geo.attributes.position;
  const uv = geo.attributes.uv;

  for (let i = 0; i < pos.count; i++) {
    const u = uv.getX(i); // 0..1 left-to-right
    const v = uv.getY(i); // 1 = top shoulder, 0 = bottom hem
    const hang = 1.0 - v; // 0 at top -> 1 at hem
    const nx = (u - 0.5) * 2.0; // -1..1

    // Graceful trapezoidal flare from pauldrons to wide royal hem
    const halfW = (topW + (botW - topW) * Math.pow(hang, 0.85)) * 0.5;
    const x = nx * halfW;

    // Optional battle-tattered jagged Mason hem notches along lower edge!
    let extraLen = 0;
    if (tattered && hang > 0.72) {
      const notch = Math.sin(u * Math.PI * 5.0) * 0.045 - Math.abs(nx) * 0.03;
      extraLen = notch * ((hang - 0.72) / 0.28);
    } else if (!tattered && hang > 0.75) {
      // Noble rounded royal Agatha mantle sweep (slightly longer in center)
      extraLen = (1.0 - nx * nx) * 0.042 * ((hang - 0.75) / 0.25);
    }

    const y = -(hang * len + extraLen);

    // Wrap naturally around shoulders at top & drape outward behind the warrior (-Z = back)
    const archZ = (1.0 - nx * nx) * (-curveDepth * (0.55 + hang * 0.65));
    const drapeBack = -hang * (0.065 + len * 0.14);
    const foldRipple = Math.cos(nx * Math.PI * 2.0) * 0.014 * hang;
    const z = archZ + drapeBack + foldRipple;

    pos.setXYZ(i, x, y, z);
  }
  geo.computeVertexNormals();
  blueprintCache.set(key, geo);
  return geo;
}

export function setPieceDetailLevel(isMobile) {
  mobileLodEnabled = !!isMobile;
}

function smoothLathe(points, segments = 26) {
  const segs = mobileLodEnabled ? Math.max(12, Math.round(segments * 0.58)) : segments;
  const vecs = points.map(([x, y]) => new THREE.Vector2(x, y));
  const geo = new THREE.LatheGeometry(vecs, segs);
  geo.computeVertexNormals();
  return geo;
}

function extrudeCentered(shape, depth, bevelThickness = 0.014, bevelSize = 0.011, bevelSegments = 2, curveSegments = 12) {
  const bSegs = mobileLodEnabled ? 1 : bevelSegments;
  const cSegs = mobileLodEnabled ? Math.max(6, Math.round(curveSegments * 0.6)) : curveSegments;
  const geo = new THREE.ExtrudeGeometry(shape, {
    depth,
    bevelEnabled: true,
    bevelThickness,
    bevelSize,
    bevelSegments: bSegs,
    curveSegments: cSegs,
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

// Broad-bellied clipped-point Corsair Cutlass blade (wider near sweeping tip with wicked false-edge!)
function getCutlassBladeGeo(length = 0.70) {
  const key = `_cutlass_${length}`;
  if (blueprintCache.has(key)) return blueprintCache.get(key);
  const s = new THREE.Shape();
  s.moveTo(-0.022, 0);
  s.quadraticCurveTo(0.036, length * 0.45, 0.135, length * 0.78);
  s.quadraticCurveTo(0.185, length * 0.90, 0.145, length); // razor clipped tip
  s.lineTo(0.085, length * 0.87); // wicked clipped false-edge notch
  s.quadraticCurveTo(0.005, length * 0.52, -0.028, 0);
  s.closePath();
  const geo = extrudeCentered(s, 0.014, 0.005, 0.004, 1, 14);
  blueprintCache.set(key, geo);
  return geo;
}

// Authentic Ottoman Imperial Kilij blade with dramatic flared double-edged Yalman tip swell!
function getKilijBladeGeo(length = 0.96) {
  const key = `_kilij_${length}`;
  if (blueprintCache.has(key)) return blueprintCache.get(key);
  const s = new THREE.Shape();
  s.moveTo(-0.024, 0);
  s.quadraticCurveTo(0.030, length * 0.42, 0.145, length * 0.68);
  s.quadraticCurveTo(0.245, length * 0.84, 0.235, length); // sweeping scimitar tip
  s.quadraticCurveTo(0.165, length * 0.92, 0.095, length * 0.72); // iconic flared Yalman step!
  s.lineTo(0.115, length * 0.68);
  s.quadraticCurveTo(0.012, length * 0.45, -0.028, 0);
  s.closePath();
  const geo = extrudeCentered(s, 0.015, 0.005, 0.004, 1, 16);
  blueprintCache.set(key, geo);
  return geo;
}

// Tapered diamond-pointed Gothic Two-Handed Greatsword blade with ricasso & parrying lugs!
function getGreatswordBladeGeo(length = 0.94) {
  const key = `_greatsword_${length}`;
  if (blueprintCache.has(key)) return blueprintCache.get(key);
  const s = new THREE.Shape();
  s.moveTo(-0.028, 0);
  s.lineTo(0.028, 0);
  s.lineTo(0.032, length * 0.14);
  s.lineTo(0.068, length * 0.17); // right parrying lug
  s.lineTo(0.044, length * 0.21);
  s.lineTo(0.030, length * 0.84);
  s.lineTo(0.0, length); // sharp tapered diamond tip
  s.lineTo(-0.030, length * 0.84);
  s.lineTo(-0.044, length * 0.21);
  s.lineTo(-0.068, length * 0.17); // left parrying lug
  s.lineTo(-0.032, length * 0.14);
  s.closePath();
  const geo = extrudeCentered(s, 0.016, 0.006, 0.005, 2, 8);
  blueprintCache.set(key, geo);
  return geo;
}

// Sculpted Swallowtail Heraldic War-Pennant with pole-pinned UVs (uv.y=1 at mast, 0 at tail for live GPU wind flutter!)
function getSwallowtailFlagGeo(w = 0.28, h = 0.15) {
  const key = `_swallowflag_${w}_${h}`;
  if (blueprintCache.has(key)) return blueprintCache.get(key);
  const s = new THREE.Shape();
  s.moveTo(0, -h * 0.5);
  s.lineTo(w, -h * 0.45);
  s.lineTo(w * 0.72, 0);
  s.lineTo(w, h * 0.45);
  s.lineTo(0, h * 0.5);
  s.closePath();
  const geo = extrudeCentered(s, 0.014, 0.003, 0.003, 1, 6);
  const pos = geo.attributes.position;
  const uv = geo.attributes.uv;
  if (pos && uv) {
    for (let i = 0; i < pos.count; i++) {
      const u = THREE.MathUtils.clamp((pos.getY(i) / Math.max(0.01, h)) + 0.5, 0, 1);
      const v = 1.0 - THREE.MathUtils.clamp(pos.getX(i) / Math.max(0.01, w), 0, 1);
      uv.setXY(i, u, v);
    }
    uv.needsUpdate = true;
  }
  blueprintCache.set(key, geo);
  return geo;
}

// Sculpted 3D Helical Papal Crozier Spiral Volute!
function getSpiralCrozierGeo() {
  if (blueprintCache.has('_crozier_spiral')) return blueprintCache.get('_crozier_spiral');
  const pts = [];
  for (let i = 0; i <= 20; i++) {
    const t = i / 20;
    const ang = -Math.PI * 0.5 + t * Math.PI * 2.15;
    const r = 0.125 * (1 - t * 0.62);
    pts.push(new THREE.Vector3(Math.cos(ang) * r, 0.11 + Math.sin(ang) * r, 0));
  }
  const curve = new THREE.CatmullRomCurve3(pts);
  const geo = new THREE.TubeGeometry(curve, 24, 0.019, 8, false);
  geo.computeVertexNormals();
  blueprintCache.set('_crozier_spiral', geo);
  return geo;
}

// Reusable sculpted double-tiered pedestal plinth with recessed flute & bevel (crisp contact silhouette!)
function getPlinthGeo(radius = 0.36, height = 0.12) {
  const key = `_plinth29_${radius}_${height}`;
  if (blueprintCache.has(key)) return blueprintCache.get(key);
  const geo = smoothLathe([
    [0.0, 0.0],
    [radius, 0.0],
    [radius + 0.010, height * 0.24],
    [radius - 0.014, height * 0.42],
    [radius - 0.036, height * 0.56],
    [radius - 0.016, height * 0.74],
    [radius - 0.026, height * 0.88],
    [radius - 0.058, height],
    [0.0, height + 0.003],
  ], 28);
  blueprintCache.set(key, geo);
  return geo;
}

// Reusable sculpted humanoid head (jawline + brow + nose ridge) so faces pop distinctly from helmets & armor!
function makeSculptedHeadParts(yCenter = 0.82, scale = 1.0) {
  const cranium = new THREE.SphereGeometry(0.098 * scale, 14, 12);
  const jaw = new THREE.CylinderGeometry(0.072 * scale, 0.056 * scale, 0.08 * scale, 12);
  const nose = new THREE.ConeGeometry(0.018 * scale, 0.042 * scale, 6);
  const brow = new THREE.BoxGeometry(0.112 * scale, 0.022 * scale, 0.042 * scale);
  return [
    { geo: cranium, pos: [0, yCenter + 0.02 * scale, 0], mat: 'skin' },
    { geo: jaw,     pos: [0, yCenter - 0.045 * scale, 0.012 * scale], mat: 'skin' },
    { geo: brow,    pos: [0, yCenter + 0.038 * scale, 0.076 * scale], mat: 'skin' },
    { geo: nose,    pos: [0, yCenter + 0.005 * scale, 0.098 * scale], rot: [Math.PI * 0.44, 0, 0], mat: 'skin' },
  ];
}

// Reusable articulated booted leg (pivoted at hip [0,0,0], hanging down to -len)
function makeLegJointParts(len = 0.24, bootMat = 'armor', thighMat = 'body', cuffMat = 'accent') {
  const thigh = new THREE.CylinderGeometry(0.054, 0.046, len * 0.52, 10);
  const shin = new THREE.CylinderGeometry(0.046, 0.042, len * 0.48, 10);
  const knee = new THREE.SphereGeometry(0.050, 8, 6);
  const foot = new THREE.BoxGeometry(0.084, 0.052, 0.152);
  const cuff = new THREE.CylinderGeometry(0.058, 0.048, len * 0.16, 10);
  return [
    { geo: thigh, pos: [0, -len * 0.26, 0], mat: thighMat },
    { geo: knee,  pos: [0, -len * 0.49, 0.014], mat: cuffMat },
    { geo: shin,  pos: [0, -len * 0.74, 0], mat: bootMat },
    { geo: cuff,  pos: [0, -len * 0.54, 0], mat: cuffMat },
    { geo: foot,  pos: [0, -len + 0.026, 0.036], mat: bootMat },
  ];
}

// ============================================================================
// 1A. WHITE PAWN: WESTERN EUROPEAN INFANTRY SOLDIER (Morion Kettle Helm, Plate Cuirass, Tassets & Halberd!)
// ============================================================================
function getWhitePawnBlueprint() {
  if (blueprintCache.has('p_w')) return blueprintCache.get('p_w');

  const plinth = getPlinthGeo(0.335, 0.11);
  // Sculpted armored chest cuirass + waist (distinct from head!)
  const torso = smoothLathe([
    [0.0, 0.31], [0.165, 0.32], [0.158, 0.42], [0.184, 0.46], [0.162, 0.49],
    [0.215, 0.62], [0.192, 0.70], [0.112, 0.75], [0.0, 0.76],
  ], 24);

  // Fluted steel chest ridge + layered thigh tassets + gorget + brass rivets
  const chestRidge = new THREE.BoxGeometry(0.032, 0.20, 0.042);
  const tasset = new THREE.BoxGeometry(0.115, 0.115, 0.032);
  const rondel = new THREE.CylinderGeometry(0.046, 0.046, 0.020, 10);
  rondel.rotateX(Math.PI / 2);

  // Iconic wide-brimmed European Morion / Kettle helmet + curved comb + rivets + chinstrap
  const helmDome = new THREE.SphereGeometry(0.148, 18, 12, 0, Math.PI * 2, 0, Math.PI * 0.56);
  const helmBrim = new THREE.CylinderGeometry(0.152, 0.252, 0.058, 22, 1, false);
  const helmCrestShape = new THREE.Shape();
  helmCrestShape.moveTo(-0.14, 0);
  helmCrestShape.quadraticCurveTo(0, 0.145, 0.14, 0);
  helmCrestShape.lineTo(0.10, -0.02);
  helmCrestShape.lineTo(-0.10, -0.02);
  helmCrestShape.closePath();
  const helmCrest = extrudeCentered(helmCrestShape, 0.022, 0.005, 0.004, 1, 12);
  helmCrest.rotateY(Math.PI / 2);
  const helmBand = new THREE.TorusGeometry(0.154, 0.015, 8, 22);
  const chinStrap = new THREE.TorusGeometry(0.098, 0.012, 6, 14, Math.PI);
  const beard = new THREE.ConeGeometry(0.056, 0.088, 8);

  // Split royal blue infantry tabard front/back + layered Gothic faulds + leather belt & hip scabbard
  const tabardFront = new THREE.BoxGeometry(0.165, 0.24, 0.036);
  const tabardBack = new THREE.BoxGeometry(0.175, 0.24, 0.036);
  const fauldRing = new THREE.TorusGeometry(0.184, 0.015, 6, 18);
  const nasalBar = new THREE.BoxGeometry(0.018, 0.11, 0.022);
  const hipScabbard = new THREE.CylinderGeometry(0.018, 0.011, 0.34, 6);
  const pauldronStud = new THREE.SphereGeometry(0.016, 6, 6);
  const belt = new THREE.TorusGeometry(0.174, 0.021, 8, 22);
  const buckle = new THREE.BoxGeometry(0.058, 0.054, 0.038);
  const pouch = new THREE.BoxGeometry(0.072, 0.078, 0.054);
  const gorget = new THREE.TorusGeometry(0.128, 0.026, 8, 18);

  // Heraldic heater shield + embossed gold cross + rim studding (attached to shieldArm!)
  const shieldShape = new THREE.Shape();
  shieldShape.moveTo(0, -0.235);
  shieldShape.bezierCurveTo(0.13, -0.15, 0.17, -0.02, 0.165, 0.16);
  shieldShape.quadraticCurveTo(0.085, 0.21, 0, 0.22);
  shieldShape.quadraticCurveTo(-0.085, 0.21, -0.165, 0.16);
  shieldShape.bezierCurveTo(-0.17, -0.02, -0.13, -0.15, 0, -0.235);
  const shieldGeo = extrudeCentered(shieldShape, 0.036, 0.013, 0.011, 2, 14);
  const crossV = new THREE.BoxGeometry(0.036, 0.28, 0.028);
  const crossH = new THREE.BoxGeometry(0.195, 0.036, 0.028);
  const boss = new THREE.OctahedronGeometry(0.038, 0);

  // European Halberd polearm + forged steel socket + ferrule + rear armor-piercer beak + braided tassel (weaponArm!)
  const armSleeve = new THREE.CylinderGeometry(0.044, 0.038, 0.24, 10);
  const gauntlet = new THREE.SphereGeometry(0.044, 8, 8);
  const shaftGeo = new THREE.CylinderGeometry(0.015, 0.019, 1.28, 8);
  const shaftFerrule = new THREE.ConeGeometry(0.022, 0.08, 6);
  const socketCollar = new THREE.CylinderGeometry(0.028, 0.024, 0.12, 8);
  const tassel = new THREE.ConeGeometry(0.038, 0.115, 8);
  const axeShape = new THREE.Shape();
  axeShape.moveTo(0, -0.125);
  axeShape.quadraticCurveTo(0.165, -0.095, 0.18, 0.015);
  axeShape.quadraticCurveTo(0.14, 0.115, 0.018, 0.145);
  axeShape.lineTo(0.026, 0.36); // tall diamond thrusting pike!
  axeShape.lineTo(0, 0.40);
  axeShape.lineTo(-0.026, 0.34);
  axeShape.lineTo(-0.022, 0.13);
  axeShape.quadraticCurveTo(-0.125, 0.08, -0.155, -0.01); // wicked curved rear armor-piercer fluke!
  axeShape.quadraticCurveTo(-0.075, 0.01, -0.022, -0.04);
  axeShape.closePath();
  const halberdGeo = extrudeCentered(axeShape, 0.015, 0.005, 0.004, 1, 12);
  halberdGeo.rotateY(-Math.PI / 2);

  const pauldron = getPauldronGeo();
  const agathaCloak = getFlowingCloakGeo(0.24, 0.38, 0.44, 0.07, false);
  const chestCrossH = new THREE.BoxGeometry(0.11, 0.024, 0.032);

  const res = {
    height: 1.42,
    rigType: 'humanoid',
    parts: [
      { geo: plinth, mat: 'body' },
      { geo: torso, mat: 'armor' },
      { geo: chestRidge, pos: [0, 0.59, 0.19], rot: [-0.08, 0, 0], mat: 'accent' },
      { geo: chestCrossH, pos: [0, 0.62, 0.198], rot: [-0.08, 0, 0], mat: 'accent' },
      { geo: tabardFront, pos: [0, 0.35, 0.15], rot: [-0.08, 0, 0], mat: 'cloth' },
      { geo: tabardBack,  pos: [0, 0.35, -0.15], rot: [0.08, 0, 0], mat: 'cloth' },
      { geo: tasset, pos: [-0.12, 0.38, 0.12], rot: [-0.14, -0.35, 0.08], mat: 'armor' },
      { geo: tasset, pos: [ 0.12, 0.38, 0.12], rot: [-0.14,  0.35, -0.08], mat: 'armor' },
      { geo: rondel, pos: [-0.14, 0.65, 0.12], mat: 'accent' },
      { geo: rondel, pos: [ 0.14, 0.65, 0.12], mat: 'accent' },
      { geo: belt, pos: [0, 0.45, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      { geo: buckle, pos: [0, 0.45, 0.184], mat: 'accent' },
      { geo: pouch, pos: [-0.165, 0.41, -0.06], mat: 'body' },
      { geo: gorget, pos: [0, 0.72, 0], rot: [Math.PI / 2, 0, 0], mat: 'armor' },
      // Sculpted soldier face & beard
      ...makeSculptedHeadParts(0.825, 0.96),
      { geo: beard, pos: [0, 0.76, 0.095], rot: [Math.PI, 0, 0], mat: 'armor' },
      // Morion/Kettle helmet dome + wide sloped brim + gilded band + swept comb + chinstrap
      { geo: helmDome, pos: [0, 0.875, 0], mat: 'armor' },
      { geo: helmBrim, pos: [0, 0.88, 0], mat: 'armor' },
      { geo: helmBand, pos: [0, 0.90, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      { geo: helmCrest, pos: [0, 1.00, 0], mat: 'accent' },
      { geo: nasalBar, pos: [0, 0.855, 0.128], mat: 'accent' },
      { geo: chinStrap, pos: [0, 0.81, 0.02], rot: [Math.PI, 0, 0], mat: 'accent' },
      // Layered Gothic waist faulds (2 tiers!), helmet comb rivets, chest cross-gem & left-hip broadsword scabbard
      { geo: fauldRing, pos: [0, 0.40, 0], rot: [Math.PI / 2, 0, 0], mat: 'armor' },
      { geo: fauldRing, pos: [0, 0.35, 0], rot: [Math.PI / 2, 0, 0], scale: [1.06, 1.06, 1], mat: 'accent' },
      { geo: new THREE.SphereGeometry(0.022, 8, 6), pos: [0, 1.02, 0.14], mat: 'accent' },
      { geo: new THREE.SphereGeometry(0.022, 8, 6), pos: [0, 1.02, -0.14], mat: 'accent' },
      { geo: new THREE.BoxGeometry(0.022, 0.14, 0.022), pos: [0, 0.59, 0.202], mat: 'core' },
      { geo: hipScabbard, pos: [-0.18, 0.36, -0.02], rot: [0.58, 0.12, 0.32], mat: 'accent' },
      // Studded Gothic Pauldrons
      { geo: pauldron, pos: [-0.19, 0.64, 0], rot: [0, 0, 0.52], mat: 'armor' },
      { geo: pauldron, pos: [0.19, 0.64, 0], rot: [0, 0, -0.52], mat: 'armor' },
      { geo: pauldronStud, pos: [-0.24, 0.69, 0.04], mat: 'accent' },
      { geo: pauldronStud, pos: [ 0.24, 0.69, 0.04], mat: 'accent' },
    ],
    rigJoints: [
      { name: 'legL', pivot: [-0.082, 0.34, 0], parts: makeLegJointParts(0.23, 'armor', 'cloth', 'accent') },
      { name: 'legR', pivot: [ 0.082, 0.34, 0], parts: makeLegJointParts(0.23, 'armor', 'cloth', 'accent') },
      { name: 'cloak', pivot: [0, 0.69, -0.14], parts: [{ geo: agathaCloak, pos: [0, 0, 0], mat: 'cloak' }] },
      {
        name: 'shieldArm',
        pivot: [-0.185, 0.61, 0.02],
        parts: [
          { geo: armSleeve, pos: [-0.02, -0.10, 0.08], rot: [0.65, 0, 0.18], mat: 'cloth' },
          { geo: shieldGeo, pos: [0.06, -0.14, 0.215], rot: [-0.12, -0.22, 0], mat: 'cloth' },
          { geo: crossV,    pos: [0.055, -0.13, 0.238], rot: [-0.12, -0.22, 0], mat: 'accent' },
          { geo: crossH,    pos: [0.055, -0.10, 0.236], rot: [-0.12, -0.22, 0], mat: 'accent' },
          { geo: boss,      pos: [0.055, -0.10, 0.252], mat: 'core' },
        ],
      },
      {
        name: 'weaponArm',
        pivot: [0.185, 0.61, 0.02],
        parts: [
          { geo: armSleeve,    pos: [0.03, -0.10, 0.06], rot: [0.55, 0, -0.15], mat: 'cloth' },
          { geo: gauntlet,     pos: [0.05, -0.16, 0.12], mat: 'armor' },
          { geo: shaftGeo,     pos: [0.06, 0.06, 0.06], rot: [0.06, 0, -0.05], mat: 'accent' },
          { geo: shaftFerrule, pos: [0.03, -0.58, 0.02], rot: [Math.PI + 0.06, 0, -0.05], mat: 'armor' },
          { geo: socketCollar, pos: [0.085, 0.50, 0.085], rot: [0.06, 0, -0.05], mat: 'accent' },
          { geo: halberdGeo,   pos: [0.09, 0.61, 0.09], rot: [0.06, 0, -0.05], mat: 'blade' },
          { geo: new THREE.BoxGeometry(0.014, 0.32, 0.022), pos: [0.09, 0.72, 0.09], rot: [0.06, 0, -0.05], mat: 'accent' },
          { geo: tassel,       pos: [0.08, 0.44, 0.08], mat: 'cloth' },
        ],
      },
    ],
  };
  blueprintCache.set('p_w', res);
  return res;
}

// ============================================================================
// 1B. BLACK PAWN: AUTHENTIC CORSAIR PIRATE (Swept Tricorne, Skull Emblem, Eyepatch, Hoop, Flintlock & Cutlass!)
// ============================================================================
function getBlackPawnBlueprint() {
  if (blueprintCache.has('p_b')) return blueprintCache.get('p_b');

  const plinth = getPlinthGeo(0.335, 0.11);

  // Sculpted open Corsair Captain's Frock Coat + laced inner shirt chest + flared coat skirts!
  const chestBody = smoothLathe([
    [0.0, 0.34], [0.155, 0.35], [0.148, 0.46], [0.162, 0.50],
    [0.195, 0.64], [0.175, 0.72], [0.098, 0.76], [0.0, 0.76],
  ], 22);
  // Open front flared captain's coat tails (open V at front so laced shirt & waist sash read cleanly!)
  const coatSkirt = new THREE.CylinderGeometry(0.168, 0.245, 0.28, 16, 1, false, Math.PI * 0.22, Math.PI * 1.56);
  const coatLapelL = new THREE.BoxGeometry(0.062, 0.22, 0.042);
  const coatLapelR = new THREE.BoxGeometry(0.062, 0.22, 0.042);
  const coatCollar = new THREE.CylinderGeometry(0.145, 0.168, 0.075, 16, 1, false, Math.PI * 0.35, Math.PI * 1.3);
  const shirtV = new THREE.BoxGeometry(0.11, 0.20, 0.035);
  const brassButton = new THREE.SphereGeometry(0.016, 6, 6);

  // Diagonal pirate leather baldric strap across chest + powder pouches + captain epaulettes + crimson knotted waist sash!
  const baldric = new THREE.TorusGeometry(0.192, 0.022, 8, 22);
  const ammoPouch = new THREE.BoxGeometry(0.052, 0.058, 0.036);
  const epaulette = new THREE.BoxGeometry(0.115, 0.028, 0.072);
  const beltKnife = new THREE.ConeGeometry(0.018, 0.16, 4);
  const sashRing = new THREE.TorusGeometry(0.176, 0.036, 10, 22);
  const sashKnot = new THREE.SphereGeometry(0.048, 10, 8);
  const sashTailA = new THREE.BoxGeometry(0.068, 0.24, 0.028);
  const sashTailB = new THREE.BoxGeometry(0.056, 0.19, 0.024);
  const beltBuckle = new THREE.BoxGeometry(0.062, 0.054, 0.042);

  // Pirate Head: distinct sculpted face + diagonal eyepatch strap + eyepatch + gold hoop earring + goatee/mustache + bandana!
  const bandanaWrap = new THREE.TorusGeometry(0.108, 0.025, 8, 18);
  const bandanaTailL = new THREE.ConeGeometry(0.026, 0.15, 6);
  const bandanaTailR = new THREE.ConeGeometry(0.022, 0.12, 6);
  const eyePatch = new THREE.SphereGeometry(0.030, 8, 6);
  const patchStrap = new THREE.TorusGeometry(0.104, 0.008, 6, 18);
  const hoopEarring = new THREE.TorusGeometry(0.028, 0.007, 6, 12);
  const mustache = new THREE.BoxGeometry(0.115, 0.024, 0.036);
  const goatee = new THREE.ConeGeometry(0.042, 0.095, 8);

  // PROPERLY SCULPTED CURVED CORSAIR TRICORNE HAT (smooth rounded crown + curved 3-point upturned brim + gold trim + skull-crossbones + plume!)
  const hatCrown = new THREE.SphereGeometry(0.128, 18, 12, 0, Math.PI * 2, 0, Math.PI * 0.62);
  const tricorneShape = new THREE.Shape();
  // Smooth organic 3-lobed cocked tricorne silhouette (front prow point + left & right swept wings!)
  tricorneShape.moveTo(0, 0.245);
  tricorneShape.bezierCurveTo(0.10, 0.18, 0.24, 0.04, 0.255, -0.14);
  tricorneShape.bezierCurveTo(0.16, -0.19, -0.16, -0.19, -0.255, -0.14);
  tricorneShape.bezierCurveTo(-0.24, 0.04, -0.10, 0.18, 0, 0.245);
  const tricorneBrim = extrudeCentered(tricorneShape, 0.028, 0.010, 0.008, 2, 16);
  tricorneBrim.rotateX(Math.PI / 2);

  // Turned-up cocked tricorne side walls (curved torus-arc ribbons hugging the 3 cocked edges!)
  const brimCockWall = new THREE.CylinderGeometry(0.165, 0.195, 0.085, 22, 1, true);
  const hatGoldBand = new THREE.TorusGeometry(0.132, 0.015, 8, 20);
  // Crisp sculpted Skull & Crossbones badge on front cock of Tricorne!
  const skullHead = new THREE.SphereGeometry(0.034, 10, 8);
  const skullJaw = new THREE.BoxGeometry(0.032, 0.024, 0.026);
  const crossBone = new THREE.CylinderGeometry(0.009, 0.009, 0.115, 6);
  // Sweeping curved crimson ostrich feather plume (2-segment arc!)
  const plumeBase = new THREE.ConeGeometry(0.042, 0.20, 8);
  const plumeTip = new THREE.ConeGeometry(0.032, 0.15, 8);

  // Left Arm (shieldArm): Sculpted Brass-Bound Flared-Muzzle Flintlock Pistol (unmistakably Corsair Pirate!)
  const sleeve = new THREE.CylinderGeometry(0.046, 0.042, 0.22, 10);
  const coatCuff = new THREE.CylinderGeometry(0.056, 0.048, 0.068, 10);
  const hand = new THREE.SphereGeometry(0.038, 8, 8);
  const pistolStock = new THREE.BoxGeometry(0.036, 0.062, 0.175);
  const pistolHandle = new THREE.CylinderGeometry(0.021, 0.029, 0.12, 8);
  const pistolButt = new THREE.SphereGeometry(0.033, 8, 6);
  const pistolBarrel = new THREE.CylinderGeometry(0.015, 0.021, 0.28, 8);
  const pistolMuzzle = new THREE.CylinderGeometry(0.026, 0.016, 0.045, 8);
  const pistolBand = new THREE.TorusGeometry(0.022, 0.006, 6, 12);
  const pistolRamrod = new THREE.CylinderGeometry(0.005, 0.005, 0.24, 6);
  const pistolFlint = new THREE.BoxGeometry(0.016, 0.046, 0.034);
  const triggerGuard = new THREE.TorusGeometry(0.024, 0.005, 6, 10, Math.PI);

  // Right Arm (weaponArm): Broad-Bellied Clipped-Point Corsair Cutlass with Ribbed Brass Cage Basket Guard!
  const cutlass = getCutlassBladeGeo(0.72);
  const grip = new THREE.CylinderGeometry(0.018, 0.022, 0.15, 8);
  const pommel = new THREE.SphereGeometry(0.030, 8, 6);
  const guardCup = new THREE.SphereGeometry(0.058, 12, 8, 0, Math.PI * 2, 0, Math.PI * 0.56);
  const knuckleBow = new THREE.TorusGeometry(0.068, 0.011, 8, 14, Math.PI * 1.18);
  const sideGuardBar = new THREE.TorusGeometry(0.062, 0.009, 6, 12, Math.PI * 1.05);
  const rearQuillon = new THREE.ConeGeometry(0.014, 0.065, 6);
  const masonCloak = getFlowingCloakGeo(0.24, 0.40, 0.46, 0.07, true);
  const masonShoulderSpike = new THREE.ConeGeometry(0.020, 0.095, 4);

  const res = {
    height: 1.44,
    rigType: 'humanoid',
    parts: [
      { geo: plinth, mat: 'body' },
      { geo: chestBody, mat: 'body' },
      { geo: shirtV, pos: [0, 0.60, 0.158], rot: [-0.08, 0, 0], mat: 'skin' },
      { geo: coatSkirt, pos: [0, 0.36, -0.01], mat: 'body' },
      { geo: coatCollar, pos: [0, 0.74, -0.01], mat: 'cloth' },
      { geo: coatLapelL, pos: [-0.088, 0.60, 0.165], rot: [-0.08, -0.25, 0.14], mat: 'cloth' },
      { geo: coatLapelR, pos: [ 0.088, 0.60, 0.165], rot: [-0.08,  0.25, -0.14], mat: 'cloth' },
      { geo: masonShoulderSpike, pos: [-0.215, 0.77, 0], rot: [0, 0,  0.42], mat: 'blade' },
      { geo: masonShoulderSpike, pos: [ 0.215, 0.77, 0], rot: [0, 0, -0.42], mat: 'blade' },
      // Layered studded iron brigandine chest bands + crimson core belt jewel
      { geo: new THREE.TorusGeometry(0.168, 0.014, 6, 18), pos: [0, 0.54, 0], rot: [Math.PI / 2, 0, 0], mat: 'armor' },
      { geo: new THREE.TorusGeometry(0.182, 0.013, 6, 18), pos: [0, 0.62, 0], rot: [Math.PI / 2, 0, 0], mat: 'armor' },
      { geo: new THREE.OctahedronGeometry(0.036, 0), pos: [0, 0.47, 0.20], mat: 'core' },
      { geo: brassButton, pos: [-0.092, 0.64, 0.192], mat: 'accent' },
      { geo: brassButton, pos: [-0.086, 0.56, 0.188], mat: 'accent' },
      { geo: brassButton, pos: [ 0.092, 0.64, 0.192], mat: 'accent' },
      { geo: brassButton, pos: [ 0.086, 0.56, 0.188], mat: 'accent' },
      // Diagonal chest baldric + powder pouches + captain shoulder epaulettes + crimson knotted sash + belt dirk!
      { geo: baldric, pos: [0, 0.59, 0.01], rot: [0.32, 0.12, 0.68], mat: 'accent' },
      { geo: ammoPouch, pos: [-0.07, 0.64, 0.185], rot: [0, -0.18, 0.68], mat: 'armor' },
      { geo: ammoPouch, pos: [ 0.04, 0.55, 0.192], rot: [0,  0.12, 0.68], mat: 'armor' },
      { geo: epaulette, pos: [-0.195, 0.725, 0], rot: [0, 0,  0.22], mat: 'accent' },
      { geo: epaulette, pos: [ 0.195, 0.725, 0], rot: [0, 0, -0.22], mat: 'accent' },
      { geo: beltKnife, pos: [0.135, 0.44, 0.155], rot: [0.35, 0, -0.65], mat: 'blade' },
      { geo: sashRing, pos: [0, 0.47, 0], rot: [Math.PI / 2, 0, 0], mat: 'cloth' },
      { geo: beltBuckle, pos: [0, 0.47, 0.182], mat: 'accent' },
      { geo: sashKnot, pos: [-0.155, 0.45, 0.07], mat: 'cloth' },
      { geo: sashTailA, pos: [-0.165, 0.33, 0.07], rot: [0.08, 0.25, -0.18], mat: 'cloth' },
      { geo: sashTailB, pos: [-0.125, 0.35, 0.11], rot: [0.12, 0.15, -0.10], mat: 'cloth' },
      // Sculpted Pirate Face + Eyepatch + Diagonal Strap + Gold Hoop Earring + Beard + Bandana!
      ...makeSculptedHeadParts(0.835, 1.0),
      { geo: eyePatch, pos: [0.044, 0.855, 0.092], scale: [1.0, 0.85, 0.6], mat: 'body' },
      { geo: patchStrap, pos: [0, 0.865, 0], rot: [Math.PI / 2 + 0.32, 0.22, -0.26], mat: 'body' },
      { geo: hoopEarring, pos: [-0.104, 0.815, 0.005], rot: [0, Math.PI / 2, 0], mat: 'accent' },
      { geo: mustache, pos: [0, 0.805, 0.092], mat: 'armor' },
      { geo: goatee, pos: [0, 0.745, 0.086], rot: [Math.PI, 0, 0], mat: 'armor' },
      { geo: bandanaWrap, pos: [0, 0.895, 0], rot: [Math.PI / 2 + 0.10, 0, 0], mat: 'cloth' },
      { geo: bandanaTailL, pos: [-0.11, 0.825, -0.095], rot: [0.42, 0, 0.45], mat: 'cloth' },
      { geo: bandanaTailR, pos: [-0.07, 0.81, -0.11], rot: [0.55, 0, 0.22], mat: 'cloth' },
      // Swept Sculpted Corsair Tricorne Hat + Gold Rim Band + Skull & Crossbones + Ostrich Plume!
      { geo: hatCrown, pos: [0, 0.925, -0.005], scale: [1.05, 1.12, 1.08], mat: 'body' },
      { geo: tricorneBrim, pos: [0, 0.942, 0.015], rot: [-0.08, 0, 0], mat: 'body' },
      { geo: brimCockWall, pos: [0, 0.98, -0.005], mat: 'armor' },
      { geo: hatGoldBand, pos: [0, 0.948, 0], rot: [Math.PI / 2 - 0.06, 0, 0], mat: 'accent' },
      // Crisp Skull & Crossbones emblem front-and-center on the Tricorne!
      { geo: crossBone, pos: [0, 1.005, 0.168], rot: [0, 0,  0.82], mat: 'skin' },
      { geo: crossBone, pos: [0, 1.005, 0.168], rot: [0, 0, -0.82], mat: 'skin' },
      { geo: skullHead, pos: [0, 1.022, 0.178], mat: 'skin' },
      { geo: skullJaw,  pos: [0, 0.992, 0.175], mat: 'skin' },
      // Sweeping Crimson Ostrich Plume
      { geo: plumeBase, pos: [0.155, 1.08, -0.02], rot: [-0.20, 0, -0.45], mat: 'cloth' },
      { geo: plumeTip,  pos: [0.225, 1.18, -0.07], rot: [-0.45, 0, -0.92], mat: 'core' },
    ],
    rigJoints: [
      { name: 'legL', pivot: [-0.082, 0.34, 0], parts: makeLegJointParts(0.23, 'armor', 'body', 'accent') },
      { name: 'legR', pivot: [ 0.082, 0.34, 0], parts: makeLegJointParts(0.23, 'armor', 'body', 'accent') },
      { name: 'cloak', pivot: [0, 0.70, -0.14], parts: [{ geo: masonCloak, pos: [0, 0, 0], mat: 'cloak' }] },
      {
        name: 'shieldArm',
        pivot: [-0.185, 0.62, 0.02],
        parts: [
          { geo: sleeve,       pos: [-0.02, -0.06, 0.08], rot: [0.95, 0, 0.16], mat: 'body' },
          { geo: coatCuff,     pos: [-0.03, -0.09, 0.17], rot: [1.15, 0, 0.14], mat: 'cloth' },
          { geo: hand,         pos: [-0.03, -0.09, 0.22], mat: 'skin' },
          // Aimed Brass-Bound Flared-Muzzle Corsair Flintlock Pistol!
          { geo: pistolHandle, pos: [-0.03, -0.125, 0.215], rot: [-0.45, 0, 0], mat: 'accent' },
          { geo: pistolButt,   pos: [-0.03, -0.178, 0.185], mat: 'accent' },
          { geo: pistolStock,  pos: [-0.03, -0.065, 0.295], mat: 'body' },
          { geo: pistolBarrel, pos: [-0.03, -0.038, 0.37], rot: [Math.PI / 2, 0, 0], mat: 'blade' },
          { geo: pistolMuzzle, pos: [-0.03, -0.038, 0.51], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
          { geo: pistolBand,   pos: [-0.03, -0.044, 0.33], mat: 'accent' },
          { geo: pistolBand,   pos: [-0.03, -0.044, 0.43], mat: 'accent' },
          { geo: pistolRamrod, pos: [-0.03, -0.065, 0.39], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
          { geo: pistolFlint,  pos: [-0.01, -0.022, 0.255], rot: [-0.35, 0, 0], mat: 'accent' },
          { geo: triggerGuard, pos: [-0.03, -0.095, 0.265], rot: [Math.PI, Math.PI / 2, 0], mat: 'accent' },
        ],
      },
      {
        name: 'weaponArm',
        pivot: [0.185, 0.62, 0.02],
        parts: [
          { geo: sleeve,       pos: [0.03, -0.05, 0.07], rot: [0.72, 0, -0.25], mat: 'body' },
          { geo: coatCuff,     pos: [0.05, -0.06, 0.14], rot: [0.72, 0, -0.25], mat: 'cloth' },
          { geo: hand,         pos: [0.06, -0.04, 0.17], mat: 'skin' },
          { geo: grip,         pos: [0.06, -0.02, 0.18], rot: [0.35, 0, -0.26], mat: 'cloth' },
          { geo: pommel,       pos: [0.04, -0.095, 0.155], mat: 'core' },
          { geo: guardCup,     pos: [0.07,  0.046, 0.205], rot: [Math.PI + 0.35, 0, -0.26], mat: 'accent' },
          { geo: knuckleBow,   pos: [0.07, -0.012, 0.215], rot: [0.35, 0.45, -0.26], mat: 'accent' },
          { geo: sideGuardBar, pos: [0.085, -0.01, 0.21], rot: [0.35, 1.05, -0.26], mat: 'accent' },
          { geo: rearQuillon,  pos: [0.055,  0.035, 0.16], rot: [-1.1, 0, 0.2], mat: 'accent' },
          { geo: cutlass,      pos: [0.08,  0.06, 0.20], rot: [0.22, 0.28, -0.30], mat: 'blade' },
        ],
      },
    ],
  };
  blueprintCache.set('p_b', res);
  return res;
}

// ============================================================================
// 2A. WHITE ROOK: EUROPEAN STONE FORTRESS TOWER (Machicolations, Turrets & Waving Pennant!)
// ============================================================================
function getWhiteRookBlueprint() {
  if (blueprintCache.has('r_w')) return blueprintCache.get('r_w');

  const body = smoothLathe([
    [0.0, 0.0], [0.378, 0.0], [0.382, 0.042], [0.34, 0.078], [0.352, 0.108],
    [0.312, 0.17], [0.268, 0.24], [0.248, 0.52], [0.238, 0.80],
    [0.278, 0.87], [0.322, 0.93], [0.335, 1.02], [0.322, 1.09],
    [0.232, 1.09], [0.222, 0.97], [0.0, 0.97],
  ], 28);

  const buttressShape = new THREE.Shape();
  buttressShape.moveTo(0, 0);
  buttressShape.lineTo(0.115, 0);
  buttressShape.quadraticCurveTo(0.088, 0.34, 0.038, 0.68);
  buttressShape.lineTo(0, 0.68);
  buttressShape.closePath();
  const buttressGeo = extrudeCentered(buttressShape, 0.060, 0.01, 0.01, 2, 10);

  const merlonGeo = new THREE.BoxGeometry(0.126, 0.165, 0.090);
  const merlonCap = new THREE.BoxGeometry(0.148, 0.032, 0.104);
  const corbel = new THREE.BoxGeometry(0.055, 0.10, 0.085);
  const turretShaft = new THREE.CylinderGeometry(0.070, 0.080, 0.88, 12);
  const turretRoof = new THREE.ConeGeometry(0.090, 0.22, 12);
  const turretFinial = new THREE.SphereGeometry(0.026, 8, 6);
  const portcullisArch = new THREE.TorusGeometry(0.108, 0.024, 8, 14, Math.PI);
  const keystone = new THREE.BoxGeometry(0.045, 0.062, 0.052);
  const gateBar = new THREE.CylinderGeometry(0.010, 0.010, 0.24, 6);
  const gateCross = new THREE.BoxGeometry(0.17, 0.018, 0.018);
  const slitGeo = new THREE.BoxGeometry(0.042, 0.21, 0.05);
  const ringGeo = new THREE.TorusGeometry(0.285, 0.019, 8, 28);
  const bannerPole = new THREE.CylinderGeometry(0.013, 0.015, 0.48, 8);
  const poleTip = new THREE.ConeGeometry(0.026, 0.095, 4);
  const bannerFlag = getSwallowtailFlagGeo(0.30, 0.16);
  const flagCrossH = new THREE.BoxGeometry(0.18, 0.026, 0.024);
  const flagCrossV = new THREE.BoxGeometry(0.026, 0.12, 0.024);
  const cannonBarrel = new THREE.CylinderGeometry(0.024, 0.034, 0.24, 10);
  cannonBarrel.rotateX(Math.PI / 2);
  const gateSpike = new THREE.ConeGeometry(0.014, 0.055, 6);
  const wallShield = new THREE.BoxGeometry(0.115, 0.145, 0.028);
  const shieldTrim = new THREE.BoxGeometry(0.024, 0.11, 0.034);

  const parts = [
    { geo: body, mat: 'body' },
    { geo: ringGeo, pos: [0, 0.88, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: ringGeo, pos: [0, 0.24, 0], rot: [Math.PI / 2, 0, 0], scale: [1.06, 1.06, 1], mat: 'accent' },
    // Front Gothic portcullis gate + keystone + crossbars
    { geo: portcullisArch, pos: [0, 0.28, 0.252], mat: 'accent' },
    { geo: keystone, pos: [0, 0.39, 0.256], mat: 'accent' },
    { geo: gateBar, pos: [-0.06, 0.22, 0.252], mat: 'armor' },
    { geo: gateBar, pos: [0.0, 0.23, 0.255], mat: 'armor' },
    { geo: gateBar, pos: [0.06, 0.22, 0.252], mat: 'armor' },
    { geo: gateCross, pos: [0, 0.19, 0.254], mat: 'armor' },
    { geo: gateCross, pos: [0, 0.27, 0.254], mat: 'armor' },
    { geo: gateSpike, pos: [-0.06, 0.11, 0.252], rot: [Math.PI, 0, 0], mat: 'blade' },
    { geo: gateSpike, pos: [ 0.0,  0.11, 0.255], rot: [Math.PI, 0, 0], mat: 'blade' },
    { geo: gateSpike, pos: [ 0.06, 0.11, 0.252], rot: [Math.PI, 0, 0], mat: 'blade' },
    // Defensive bronze culverin siege cannons peeking out of upper battlement embrasures + crossed gilded halberds above portcullis!
    { geo: cannonBarrel, pos: [-0.11, 1.07, 0.29], mat: 'accent' },
    { geo: cannonBarrel, pos: [ 0.11, 1.07, 0.29], mat: 'accent' },
    { geo: new THREE.CylinderGeometry(0.010, 0.010, 0.34, 6), pos: [0, 0.48, 0.265], rot: [0, 0,  0.72], mat: 'blade' },
    { geo: new THREE.CylinderGeometry(0.010, 0.010, 0.34, 6), pos: [0, 0.48, 0.265], rot: [0, 0, -0.72], mat: 'blade' },
    { geo: new THREE.OctahedronGeometry(0.052, 0), pos: [0, 1.06, 0], mat: 'core' },
    // Fixed central spear-flagpole atop keep
    { geo: bannerPole, pos: [0, 1.26, 0], mat: 'accent' },
    { geo: poleTip, pos: [0, 1.54, 0], mat: 'blade' },
  ];

  // 4 corner watch-turrets with royal blue conical spires, machicolated rings & golden finials
  const turretCollar = new THREE.TorusGeometry(0.082, 0.015, 6, 14);
  for (let i = 0; i < 4; i++) {
    const a = (i / 4) * Math.PI * 2 + Math.PI / 4;
    const tx = Math.cos(a) * 0.258;
    const tz = Math.sin(a) * 0.258;
    parts.push({ geo: turretShaft, pos: [tx, 0.56, tz], mat: 'armor' });
    parts.push({ geo: turretCollar, pos: [tx, 0.96, tz], rot: [Math.PI / 2, 0, 0], mat: 'accent' });
    parts.push({ geo: turretRoof, pos: [tx, 1.10, tz], mat: 'cloth' });
    parts.push({ geo: turretFinial, pos: [tx, 1.22, tz], mat: 'accent' });
  }
  // 4 stone flying buttresses + glowing embrasure arrow slits + mounted royal heraldic shields & hanging tapestries!
  const wallTapestry = new THREE.BoxGeometry(0.125, 0.34, 0.022);
  for (let i = 0; i < 4; i++) {
    const a = (i / 4) * Math.PI * 2;
    parts.push({ geo: buttressGeo, pos: [Math.cos(a) * 0.228, 0.16, Math.sin(a) * 0.228], rot: [0, -a, 0], mat: 'armor' });
    parts.push({ geo: slitGeo, pos: [Math.cos(a) * 0.244, 0.58, Math.sin(a) * 0.244], rot: [0, -a + Math.PI / 2, 0], mat: 'core' });
    const sa = a + Math.PI / 4;
    parts.push({ geo: wallShield, pos: [Math.cos(sa) * 0.305, 0.99, Math.sin(sa) * 0.305], rot: [0, -sa + Math.PI / 2, 0], mat: 'cloth' });
    parts.push({ geo: shieldTrim, pos: [Math.cos(sa) * 0.312, 0.99, Math.sin(sa) * 0.312], rot: [0, -sa + Math.PI / 2, 0], mat: 'accent' });
    parts.push({ geo: wallTapestry, pos: [Math.cos(a) * 0.262, 0.66, Math.sin(a) * 0.262], rot: [0, -a + Math.PI / 2, 0], mat: 'cloth' });
  }
  // 8 crenellated merlons + stone machicolation corbels underneath parapet!
  for (let i = 0; i < 8; i++) {
    const a = (i / 8) * Math.PI * 2;
    parts.push({ geo: merlonGeo, pos: [Math.cos(a) * 0.278, 1.15, Math.sin(a) * 0.278], rot: [0, -a + Math.PI / 2, 0], mat: 'body' });
    parts.push({ geo: merlonCap, pos: [Math.cos(a) * 0.278, 1.245, Math.sin(a) * 0.278], rot: [0, -a + Math.PI / 2, 0], mat: 'accent' });
    parts.push({ geo: corbel, pos: [Math.cos(a) * 0.292, 0.85, Math.sin(a) * 0.292], rot: [0, -a + Math.PI / 2, 0], mat: 'armor' });
  }

  const res = {
    height: 1.52,
    rigType: 'tower',
    parts,
    rigJoints: [
      {
        name: 'pennant',
        pivot: [0, 1.38, 0],
        parts: [
          { geo: bannerFlag, pos: [0.0, 0, 0], mat: 'cloak' },
          { geo: flagCrossH, pos: [0.11, 0, 0], mat: 'accent' },
          { geo: flagCrossV, pos: [0.09, 0, 0], mat: 'accent' },
        ],
      },
    ],
  };
  blueprintCache.set('r_w', res);
  return res;
}

// ============================================================================
// 2B. BLACK ROOK: SCYTHED ARMORED WAR CHARIOT (Rolling Spoked Wheels + Armored Charioteer!)
// ============================================================================
function getBlackRookBlueprint() {
  if (blueprintCache.has('r_b')) return blueprintCache.get('r_b');

  const plinth = getPlinthGeo(0.375, 0.115);

  // Rolling spoked bronze-rimmed wheel parts (pivoted at hub [0,0,0]!)
  const wheelRim = new THREE.TorusGeometry(0.28, 0.035, 10, 24);
  const wheelHub = new THREE.CylinderGeometry(0.068, 0.068, 0.14, 12);
  wheelHub.rotateZ(Math.PI / 2);
  const spoke = new THREE.CylinderGeometry(0.016, 0.016, 0.54, 6);
  const hubScythe = getCurvedBladeGeo(0.24, 0.08, 0.036);
  const axle = new THREE.CylinderGeometry(0.040, 0.040, 0.72, 10);
  axle.rotateZ(Math.PI / 2);

  // Curved U-shaped armored War-Chariot breastwork cab + armored charioteer standing inside!
  const deck = new THREE.BoxGeometry(0.46, 0.065, 0.56);
  const cabWall = new THREE.CylinderGeometry(0.245, 0.225, 0.54, 18, 1, false, -Math.PI * 0.62, Math.PI * 1.24);
  const cabTrim = new THREE.TorusGeometry(0.25, 0.025, 8, 22, Math.PI * 1.24);
  const cabCloth = new THREE.BoxGeometry(0.46, 0.34, 0.06);
  const prowCrescent = new THREE.TorusGeometry(0.088, 0.018, 8, 16, Math.PI * 1.35);
  const prowSpike = new THREE.ConeGeometry(0.055, 0.18, 6);
  const prowGem = new THREE.OctahedronGeometry(0.065, 0);
  const cabStud = new THREE.SphereGeometry(0.022, 6, 6);

  // Armored Charioteer visible inside cab (torso + gilded scale pauldrons + flowing Mason cloak + horned/crested helm!)
  const driverTorso = new THREE.CylinderGeometry(0.108, 0.114, 0.28, 12);
  const driverPauldron = getPauldronGeo();
  const driverCape = getFlowingCloakGeo(0.22, 0.34, 0.42, 0.06, true);
  const prowTusk = new THREE.ConeGeometry(0.028, 0.19, 6);
  const cabRib = new THREE.BoxGeometry(0.026, 0.50, 0.042);
  const driverHelm = new THREE.SphereGeometry(0.098, 12, 10, 0, Math.PI * 2, 0, Math.PI * 0.62);
  const driverFace = new THREE.SphereGeometry(0.078, 10, 8);
  const driverSpike = new THREE.ConeGeometry(0.036, 0.16, 8);
  const driverVisor = new THREE.BoxGeometry(0.115, 0.024, 0.042);

  // Forward war-poles & yoke
  const draftPole = new THREE.CylinderGeometry(0.019, 0.023, 0.44, 8);
  const yokeBar = new THREE.BoxGeometry(0.38, 0.038, 0.044);

  // Twin imperial Ottoman Tugh war-standards (swallowtail crimson pennants + gold crescent finials!)
  const spearShaft = new THREE.CylinderGeometry(0.015, 0.018, 0.98, 8);
  const spearTip = new THREE.ConeGeometry(0.036, 0.17, 4);
  const standardCrescent = new THREE.TorusGeometry(0.048, 0.012, 6, 14, Math.PI * 1.35);
  const pennant = getSwallowtailFlagGeo(0.26, 0.20);
  // Charioteer raised Crescent Battle-Axe!
  const driverAxeShaft = new THREE.CylinderGeometry(0.013, 0.015, 0.58, 8);
  const driverAxeCollar = new THREE.CylinderGeometry(0.024, 0.020, 0.07, 8);
  const driverAxeBlade = getCurvedBladeGeo(0.22, 0.09, 0.055);

  const makeWheelParts = (sx) => {
    const wp = [
      { geo: wheelRim, pos: [0, 0, 0], rot: [0, Math.PI / 2, 0], mat: 'accent' },
      { geo: wheelHub, pos: [0, 0, 0], mat: 'armor' },
      { geo: hubScythe, pos: [sx * 0.075, 0, 0], rot: [0, 0, -sx * Math.PI / 2], mat: 'blade' },
      { geo: hubScythe, pos: [sx * 0.075, 0, 0], rot: [Math.PI, 0, -sx * Math.PI / 2], mat: 'blade' },
    ];
    for (let k = 0; k < 4; k++) {
      wp.push({ geo: spoke, pos: [0, 0, 0], rot: [(k / 4) * Math.PI, 0, 0], mat: 'accent' });
    }
    const rimSpike = new THREE.ConeGeometry(0.022, 0.09, 4);
    for (let s = 0; s < 6; s++) {
      const a = (s / 6) * Math.PI * 2;
      wp.push({ geo: rimSpike, pos: [0, Math.cos(a) * 0.325, Math.sin(a) * 0.325], rot: [a, 0, 0], mat: 'blade' });
    }
    return wp;
  };

  const parts = [
    { geo: plinth, mat: 'body' },
    { geo: axle, pos: [0, 0.42, -0.02], mat: 'armor' },
    { geo: deck, pos: [0, 0.46, 0.0], mat: 'body' },
    { geo: cabWall, pos: [0, 0.73, 0.02], mat: 'armor' },
    { geo: cabTrim, pos: [0, 1.00, 0.02], rot: [Math.PI / 2, 0, -Math.PI * 0.12], mat: 'accent' },
    { geo: cabCloth, pos: [0, 0.68, 0.245], mat: 'cloth' },
    { geo: prowGem, pos: [0, 0.78, 0.285], mat: 'core' },
    { geo: prowCrescent, pos: [0, 0.90, 0.295], rot: [0, 0, -Math.PI * 0.18], mat: 'accent' },
    { geo: cabStud, pos: [-0.15, 0.78, 0.26], mat: 'accent' },
    { geo: cabStud, pos: [ 0.15, 0.78, 0.26], mat: 'accent' },
    { geo: cabStud, pos: [-0.15, 0.60, 0.26], mat: 'accent' },
    { geo: cabStud, pos: [ 0.15, 0.60, 0.26], mat: 'accent' },
    { geo: prowSpike, pos: [0, 0.56, 0.34], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: prowTusk,  pos: [-0.14, 0.56, 0.32], rot: [Math.PI / 2 - 0.18, 0.24, 0], mat: 'blade' },
    { geo: prowTusk,  pos: [ 0.14, 0.56, 0.32], rot: [Math.PI / 2 - 0.18, -0.24, 0], mat: 'blade' },
    { geo: cabRib,    pos: [-0.19, 0.74, 0.22], rot: [0, 0.35, 0], mat: 'accent' },
    { geo: cabRib,    pos: [ 0.19, 0.74, 0.22], rot: [0, -0.35, 0], mat: 'accent' },
    // Armored Charioteer standing ready inside cab with gilded pauldrons, flowing Mason cloak & raised Crescent War-Axe!
    { geo: driverTorso,    pos: [0, 0.96, -0.04], mat: 'cloth' },
    { geo: driverCape,     pos: [0, 1.07, -0.15], rot: [0.14, 0, 0], mat: 'cloak' },
    { geo: driverPauldron, pos: [-0.125, 1.06, -0.04], rot: [0, 0,  0.48], scale: [0.75, 0.7, 0.75], mat: 'accent' },
    { geo: driverPauldron, pos: [ 0.125, 1.06, -0.04], rot: [0, 0, -0.48], scale: [0.75, 0.7, 0.75], mat: 'accent' },
    { geo: driverFace,  pos: [0, 1.155, -0.035], mat: 'skin' },
    { geo: driverHelm,  pos: [0, 1.185, -0.04], mat: 'armor' },
    { geo: driverSpike, pos: [0, 1.325, -0.04], mat: 'accent' },
    { geo: driverVisor, pos: [0, 1.175, 0.05], mat: 'core' },
    { geo: driverAxeShaft,  pos: [0.15, 1.18, 0.04], rot: [0.18, 0, -0.22], mat: 'accent' },
    { geo: driverAxeCollar, pos: [0.19, 1.37, 0.08], rot: [0.18, 0, -0.22], mat: 'accent' },
    { geo: driverAxeBlade,  pos: [0.19, 1.38, 0.08], rot: [0.18, Math.PI / 2, -0.28], mat: 'blade' },
    // Twin forward war-poles & yoke
    { geo: draftPole, pos: [-0.12, 0.44, 0.35], rot: [Math.PI / 2 - 0.15, 0, 0], mat: 'accent' },
    { geo: draftPole, pos: [0.12, 0.44, 0.35], rot: [Math.PI / 2 - 0.15, 0, 0], mat: 'accent' },
    { geo: yokeBar, pos: [0, 0.48, 0.52], mat: 'accent' },
  ];

  const res = {
    height: 1.56,
    rigType: 'chariot',
    parts,
    rigJoints: [
      { name: 'wheelL', pivot: [-0.30, 0.42, -0.02], parts: makeWheelParts(-1) },
      { name: 'wheelR', pivot: [ 0.30, 0.42, -0.02], parts: makeWheelParts(1) },
      {
        name: 'standards',
        pivot: [0, 0.65, -0.16],
        parts: [
          { geo: spearShaft,       pos: [-0.21, 0.35, -0.02], rot: [-0.14, 0, 0.08], mat: 'accent' },
          { geo: spearTip,         pos: [-0.25, 0.89, -0.09], rot: [-0.14, 0, 0.08], mat: 'blade' },
          { geo: standardCrescent, pos: [-0.24, 0.78, -0.08], rot: [0, 0, -0.2], mat: 'accent' },
          { geo: pennant,          pos: [-0.23, 0.62, -0.07], rot: [-0.14, Math.PI / 2, 0.08], mat: 'cloak' },
          { geo: spearShaft,       pos: [ 0.21, 0.35, -0.02], rot: [-0.14, 0, -0.08], mat: 'accent' },
          { geo: spearTip,         pos: [ 0.25, 0.89, -0.09], rot: [-0.14, 0, -0.08], mat: 'blade' },
          { geo: standardCrescent, pos: [ 0.24, 0.78, -0.08], rot: [0, 0,  0.2], mat: 'accent' },
          { geo: pennant,          pos: [ 0.23, 0.62, -0.07], rot: [-0.14, Math.PI / 2, -0.08], mat: 'cloak' },
        ],
      },
    ],
  };
  blueprintCache.set('r_b', res);
  return res;
}

// Shared helper: sculpted warhorse static body + 4 articulated horse legs + articulated neck/head!
function buildHorseRig({ caparison = true } = {}) {
  const plinth = getPlinthGeo(0.37, 0.115);
  const barrel = new THREE.CapsuleGeometry(0.152, 0.35, 8, 14);
  barrel.rotateX(Math.PI / 2);
  const tail = new THREE.ConeGeometry(0.058, 0.32, 8);
  const caparisonCloth = new THREE.BoxGeometry(0.34, 0.25, 0.56);
  const caparisonTrim = new THREE.BoxGeometry(0.35, 0.032, 0.57);
  const saddle = new THREE.BoxGeometry(0.22, 0.08, 0.24);
  const stirrup = new THREE.TorusGeometry(0.032, 0.008, 6, 10);

  // Articulated horse leg (upper leg + knee + cannon bone + hoof, pivoted at hip [0,0,0]!)
  const upperLeg = new THREE.CylinderGeometry(0.046, 0.036, 0.18, 8);
  const lowerLeg = new THREE.CylinderGeometry(0.034, 0.028, 0.17, 8);
  const hoof = new THREE.CylinderGeometry(0.034, 0.040, 0.045, 8);
  const makeHorseLeg = () => [
    { geo: upperLeg, pos: [0, -0.09, 0], mat: 'body' },
    { geo: lowerLeg, pos: [0, -0.25, 0], mat: 'body' },
    { geo: hoof,     pos: [0, -0.34, 0.006], mat: 'armor' },
  ];

  // Articulated horse neck + head + sculpted muzzle + ears + bridle/chamfron + mane crest!
  const neck = new THREE.CylinderGeometry(0.088, 0.132, 0.39, 12);
  const head = new THREE.BoxGeometry(0.132, 0.148, 0.24);
  const muzzle = new THREE.CylinderGeometry(0.048, 0.064, 0.125, 10);
  muzzle.rotateX(Math.PI / 2);
  const chamfron = new THREE.BoxGeometry(0.142, 0.046, 0.23);
  const bridle = new THREE.TorusGeometry(0.068, 0.012, 6, 14);
  const rein = new THREE.CylinderGeometry(0.008, 0.008, 0.28, 6);
  const mane = new THREE.BoxGeometry(0.044, 0.35, 0.092);
  const ear = new THREE.ConeGeometry(0.026, 0.098, 6);
  const peytral = new THREE.SphereGeometry(0.165, 14, 10, 0, Math.PI * 2, 0, Math.PI * 0.52);

  const staticParts = [
    { geo: plinth, mat: 'body' },
    { geo: barrel, pos: [0, 0.50, 0.0], mat: 'body' },
    { geo: tail, pos: [0, 0.41, -0.33], rot: [0.48, 0, 0], mat: 'armor' },
    { geo: saddle, pos: [0, 0.65, -0.02], mat: 'accent' },
    { geo: stirrup, pos: [-0.16, 0.44, -0.01], rot: [0, Math.PI / 2, 0], mat: 'accent' },
    { geo: stirrup, pos: [ 0.16, 0.44, -0.01], rot: [0, Math.PI / 2, 0], mat: 'accent' },
  ];
  if (caparison) {
    staticParts.push(
      { geo: caparisonCloth, pos: [0, 0.48, 0.02], mat: 'cloth' },
      { geo: caparisonTrim,  pos: [0, 0.36, 0.02], mat: 'accent' },
      { geo: peytral,        pos: [0, 0.52, 0.23], rot: [Math.PI / 2, 0, 0], mat: 'armor' }
    );
  }

  const rigJoints = [
    { name: 'legFL', pivot: [-0.098, 0.46,  0.17], parts: makeHorseLeg() },
    { name: 'legFR', pivot: [ 0.098, 0.46,  0.17], parts: makeHorseLeg() },
    { name: 'legBL', pivot: [-0.098, 0.46, -0.17], parts: makeHorseLeg() },
    { name: 'legBR', pivot: [ 0.098, 0.46, -0.17], parts: makeHorseLeg() },
    {
      name: 'horseHead',
      pivot: [0, 0.55, 0.14],
      parts: [
        { geo: neck, pos: [0, 0.17, 0.07], rot: [0.42, 0, 0], mat: 'body' },
        // Overlapping armored horse crinet neck plates!
        { geo: new THREE.TorusGeometry(0.112, 0.018, 6, 14), pos: [0, 0.10, 0.05], rot: [Math.PI / 2 + 0.42, 0, 0], mat: 'armor' },
        { geo: new THREE.TorusGeometry(0.102, 0.017, 6, 14), pos: [0, 0.17, 0.08], rot: [Math.PI / 2 + 0.42, 0, 0], mat: 'armor' },
        { geo: new THREE.TorusGeometry(0.092, 0.016, 6, 14), pos: [0, 0.24, 0.11], rot: [Math.PI / 2 + 0.42, 0, 0], mat: 'accent' },
        { geo: mane, pos: [0, 0.20, 0.00], rot: [0.42, 0, 0], mat: 'armor' },
        { geo: head, pos: [0, 0.33, 0.175], rot: [0.38, 0, 0], mat: caparison ? 'armor' : 'body' },
        { geo: muzzle, pos: [0, 0.285, 0.305], rot: [0.38, 0, 0], mat: 'body' },
        { geo: chamfron, pos: [0, 0.38, 0.195], rot: [0.38, 0, 0], mat: 'accent' },
        { geo: new THREE.ConeGeometry(0.022, 0.11, 4), pos: [0, 0.44, 0.24], rot: [0.75, 0, 0], mat: 'blade' },
        { geo: bridle, pos: [0, 0.295, 0.295], rot: [0.42, 0, 0], mat: 'accent' },
        { geo: rein, pos: [-0.07, 0.22, 0.14], rot: [1.18, 0.15, 0], mat: 'accent' },
        { geo: rein, pos: [ 0.07, 0.22, 0.14], rot: [1.18, -0.15, 0], mat: 'accent' },
        { geo: ear, pos: [-0.045, 0.44, 0.11], rot: [0.15, 0, 0.18], mat: 'body' },
        { geo: ear, pos: [ 0.045, 0.44, 0.11], rot: [0.15, 0, -0.18], mat: 'body' },
      ],
    },
  ];

  return { staticParts, rigJoints };
}

// ============================================================================
// 3A. WHITE KNIGHT: WESTERN MOUNTED KNIGHT (Galloping Horse + Couched Tournament Lance!)
// ============================================================================
function getWhiteKnightBlueprint() {
  if (blueprintCache.has('n_w')) return blueprintCache.get('n_w');

  const { staticParts: parts, rigJoints } = buildHorseRig({ caparison: true });

  const riderTorso = new THREE.CylinderGeometry(0.118, 0.102, 0.34, 14);
  const riderHead = new THREE.CylinderGeometry(0.088, 0.096, 0.17, 14);
  const helmCrown = new THREE.SphereGeometry(0.092, 12, 8, 0, Math.PI * 2, 0, Math.PI * 0.55);
  const visorBar = new THREE.BoxGeometry(0.14, 0.025, 0.042);
  const plume = new THREE.ConeGeometry(0.048, 0.24, 8);
  const pauldron = getPauldronGeo();
  const riderArm = new THREE.CylinderGeometry(0.036, 0.032, 0.20, 8);

  // Sculpted Gothic Tournament Jousting Lance + flared bell Vamplate + razor steel coronel tip + swallowtail pennon!
  const lance = new THREE.CylinderGeometry(0.011, 0.032, 1.24, 10);
  const lanceTip = new THREE.ConeGeometry(0.024, 0.22, 4);
  const lanceGuard = smoothLathe([
    [0.024, 0.0], [0.082, 0.02], [0.064, 0.09], [0.034, 0.16], [0.022, 0.18],
  ], 16);
  const lanceButt = new THREE.SphereGeometry(0.036, 8, 6);
  const lanceFlag = getSwallowtailFlagGeo(0.28, 0.14);
  const shield = new THREE.BoxGeometry(0.036, 0.33, 0.23);
  const shieldCrossV = new THREE.BoxGeometry(0.044, 0.23, 0.04);
  const shieldCrossH = new THREE.BoxGeometry(0.044, 0.04, 0.16);
  const helmWing = new THREE.ConeGeometry(0.032, 0.18, 4);
  const knightCape = getFlowingCloakGeo(0.24, 0.42, 0.56, 0.08, false);
  const croupBarding = new THREE.SphereGeometry(0.168, 12, 8, 0, Math.PI * 2, 0, Math.PI * 0.52);

  parts.push(
    { geo: croupBarding, pos: [0, 0.54, -0.22], rot: [-Math.PI / 2, 0, 0], mat: 'armor' },
    { geo: riderTorso, pos: [0, 0.85, -0.02], mat: 'armor' },
    { geo: pauldron, pos: [-0.128, 0.98, -0.02], rot: [0, 0, 0.48], scale: [0.76, 0.72, 0.78], mat: 'armor' },
    { geo: pauldron, pos: [ 0.128, 0.98, -0.02], rot: [0, 0, -0.48], scale: [0.76, 0.72, 0.78], mat: 'armor' },
    { geo: riderHead, pos: [0, 1.11, -0.01], mat: 'armor' },
    { geo: helmCrown, pos: [0, 1.19, -0.01], mat: 'accent' },
    { geo: helmWing, pos: [-0.115, 1.24, -0.03], rot: [-0.25, 0,  0.55], mat: 'accent' },
    { geo: helmWing, pos: [ 0.115, 1.24, -0.03], rot: [-0.25, 0, -0.55], mat: 'accent' },
    { geo: visorBar, pos: [0, 1.12, 0.075], mat: 'core' },
    { geo: plume, pos: [0, 1.24, -0.10], rot: [-0.95, 0, 0], mat: 'cloth' },
    // Left heraldic heater shield with full gold cross
    { geo: shield, pos: [-0.165, 0.86, 0.05], rot: [0, 0.22, 0], mat: 'cloth' },
    { geo: shieldCrossV, pos: [-0.175, 0.86, 0.05], rot: [0, 0.22, 0], mat: 'accent' },
    { geo: shieldCrossH, pos: [-0.175, 0.88, 0.05], rot: [0, 0.22, 0], mat: 'accent' },
  );

  // Articulated flowing Agatha knight cloak streaming behind saddle + right lance arm!
  rigJoints.push({
    name: 'cloak',
    pivot: [0, 0.99, -0.12],
    parts: [{ geo: knightCape, pos: [0, 0, 0], rot: [0.22, 0, 0], mat: 'cloak' }],
  });
  rigJoints.push({
    name: 'weaponArm',
    pivot: [0.15, 0.94, 0.0],
    parts: [
      { geo: riderArm,   pos: [0.02, -0.08, 0.06], rot: [0.65, 0, -0.12], mat: 'armor' },
      { geo: lance,      pos: [0.04, 0.14, 0.18], rot: [0.42, 0, -0.05], mat: 'accent' },
      { geo: lanceTip,   pos: [0.072, 0.77, 0.45], rot: [0.42, 0, -0.05], mat: 'blade' },
      { geo: lanceGuard, pos: [0.025, -0.18, 0.03], rot: [0.42, 0, -0.05], mat: 'blade' },
      { geo: lanceButt,  pos: [0.012, -0.44, -0.08], mat: 'accent' },
      { geo: lanceFlag,  pos: [0.06, 0.56, 0.36], rot: [0.42, Math.PI / 2, -0.05], mat: 'cloak' },
    ],
  });

  const res = { height: 1.58, rigType: 'cavalry', parts, rigJoints };
  blueprintCache.set('n_w', res);
  return res;
}

// ============================================================================
// 3B. BLACK KNIGHT: STEPPE COSSACK HORSEMAN (Galloping Steed, Gazyr Tubes, Papakha & Shashka!)
// ============================================================================
function getBlackKnightBlueprint() {
  if (blueprintCache.has('n_b')) return blueprintCache.get('n_b');

  const { staticParts: parts, rigJoints } = buildHorseRig({ caparison: false });

  const saddleCloth = new THREE.BoxGeometry(0.33, 0.19, 0.38);
  const saddleTrim = new THREE.BoxGeometry(0.34, 0.028, 0.39);
  const riderTorso = new THREE.CylinderGeometry(0.112, 0.116, 0.35, 14);
  const riderBelt = new THREE.TorusGeometry(0.114, 0.019, 8, 18);
  const gazyrTube = new THREE.CylinderGeometry(0.010, 0.010, 0.075, 6);
  const riderHead = new THREE.SphereGeometry(0.088, 12, 10);
  const mustache = new THREE.BoxGeometry(0.12, 0.024, 0.036);
  const papakha = new THREE.CylinderGeometry(0.108, 0.100, 0.21, 16);
  const papakhaTop = new THREE.ConeGeometry(0.090, 0.17, 12);
  const cloak = getFlowingCloakGeo(0.25, 0.44, 0.56, 0.08, true);
  const masonHorn = new THREE.ConeGeometry(0.024, 0.15, 5);

  // Authentic Cossack Shashka Cavalry Saber (signature guardless split-ear brass pommel + gleaming Damascus curve!)
  const saber = getCurvedBladeGeo(0.76, 0.19, 0.050);
  const hilt = new THREE.CylinderGeometry(0.017, 0.021, 0.155, 8);
  const shashkaEar = new THREE.BoxGeometry(0.044, 0.032, 0.022);
  const scabbard = new THREE.CylinderGeometry(0.022, 0.016, 0.52, 8);
  const quiver = new THREE.CylinderGeometry(0.042, 0.028, 0.34, 8);
  const arrowFletch = new THREE.ConeGeometry(0.016, 0.08, 4);
  const kindjal = new THREE.ConeGeometry(0.022, 0.18, 4);
  const chestTassel = new THREE.ConeGeometry(0.035, 0.12, 6);
  const arm = new THREE.CylinderGeometry(0.036, 0.032, 0.24, 8);

  parts.push(
    { geo: saddleCloth, pos: [0, 0.56, -0.02], mat: 'cloth' },
    { geo: saddleTrim,  pos: [0, 0.47, -0.02], mat: 'accent' },
    { geo: chestTassel, pos: [0, 0.44,  0.29], rot: [Math.PI, 0, 0], mat: 'accent' },
    { geo: riderTorso, pos: [0, 0.85, -0.03], mat: 'cloth' },
    { geo: riderBelt, pos: [0, 0.74, -0.03], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: kindjal,   pos: [0.02, 0.69, 0.11], rot: [Math.PI, 0, 0.32], mat: 'blade' },
    { geo: masonHorn, pos: [-0.11, 1.28, -0.01], rot: [0.18, 0,  0.55], mat: 'blade' },
    { geo: masonHorn, pos: [ 0.11, 1.28, -0.01], rot: [0.18, 0, -0.55], mat: 'blade' },
    { geo: quiver, pos: [-0.12, 0.86, -0.18], rot: [0.28, 0, 0.38], mat: 'accent' },
    { geo: arrowFletch, pos: [-0.17, 1.05, -0.14], rot: [0.28, 0, 0.38], mat: 'core' },
    { geo: arrowFletch, pos: [-0.14, 1.06, -0.16], rot: [0.28, 0, 0.38], mat: 'cloth' },
    { geo: scabbard, pos: [-0.14, 0.72, -0.12], rot: [0.75, 0.25, 0.38], mat: 'accent' },
    // Cossack head (sculpted skin!), swooping mustache & tall shaggy Fur Papakha with drooping crimson crown!
    { geo: riderHead, pos: [0, 1.09, -0.02], mat: 'skin' },
    { geo: mustache, pos: [0, 1.06, 0.070], mat: 'armor' },
    { geo: papakha, pos: [0, 1.225, -0.02], mat: 'armor' },
    { geo: papakhaTop, pos: [0.045, 1.33, -0.06], rot: [-0.55, 0, -0.42], mat: 'cloth' },
  );
  // 8 Individual sculpted silvered Gazyr cartridge tubes across Cossack Chokha chest!
  for (const gx of [-0.074, -0.052, -0.030, -0.010, 0.010, 0.030, 0.052, 0.074]) {
    parts.push({ geo: gazyrTube, pos: [gx, 0.90, 0.090], mat: 'accent' });
  }

  // Articulated flowing Mason tattered crimson cavalry cloak + right saber arm!
  rigJoints.push({
    name: 'cloak',
    pivot: [0, 0.99, -0.12],
    parts: [{ geo: cloak, pos: [0, 0, 0], rot: [0.22, 0, 0], mat: 'cloak' }],
  });
  rigJoints.push({
    name: 'weaponArm',
    pivot: [0.13, 0.96, -0.01],
    parts: [
      { geo: arm,        pos: [0.04, 0.06, 0.03], rot: [0.25, 0, -0.62], mat: 'cloth' },
      { geo: hilt,       pos: [0.11, 0.16, 0.06], rot: [0.15, 0, -0.35], mat: 'accent' },
      { geo: shashkaEar, pos: [0.085, 0.09, 0.045], rot: [0.15, 0.3, -0.35], mat: 'accent' },
      { geo: saber,      pos: [0.13, 0.21, 0.07], rot: [0.12, 0.2, -0.30], mat: 'blade' },
    ],
  });

  const res = { height: 1.64, rigType: 'cavalry', parts, rigJoints };
  blueprintCache.set('n_b', res);
  return res;
}

// ============================================================================
// 4A. WHITE BISHOP: WESTERN PRIEST / CLERIC (Mitre Lappets, Gospel, Boots & Pastoral Crozier!)
// ============================================================================
function getWhiteBishopBlueprint() {
  if (blueprintCache.has('b_w')) return blueprintCache.get('b_w');

  const plinth = getPlinthGeo(0.35, 0.11);
  // Flowing priestly chasuble & alb (distinct sculpted face above collar!)
  const body = smoothLathe([
    [0.0, 0.28], [0.255, 0.29], [0.228, 0.44], [0.198, 0.58], [0.225, 0.76], [0.18, 0.87],
    [0.112, 0.92], [0.0, 0.93],
  ], 26);

  const mitreShape = new THREE.Shape();
  mitreShape.moveTo(-0.15, 0);
  mitreShape.quadraticCurveTo(-0.17, 0.22, 0, 0.45);
  mitreShape.quadraticCurveTo(0.17, 0.22, 0.15, 0);
  mitreShape.closePath();
  const mitrePeak = extrudeCentered(mitreShape, 0.068, 0.012, 0.010, 2, 14);
  const mitreBand = new THREE.TorusGeometry(0.146, 0.021, 8, 22);
  const lappet = new THREE.BoxGeometry(0.042, 0.28, 0.016);

  const stole = new THREE.BoxGeometry(0.14, 0.52, 0.036);
  const hemBand = new THREE.TorusGeometry(0.248, 0.018, 6, 22);
  const copeMorse = new THREE.OctahedronGeometry(0.044, 0);
  const mitreFinialV = new THREE.BoxGeometry(0.020, 0.11, 0.020);
  const mitreFinialH = new THREE.BoxGeometry(0.072, 0.020, 0.020);
  const crossV = new THREE.BoxGeometry(0.034, 0.22, 0.032);
  const crossH = new THREE.BoxGeometry(0.14, 0.034, 0.032);
  const collar = new THREE.TorusGeometry(0.178, 0.028, 8, 22);
  const sleeve = new THREE.CylinderGeometry(0.050, 0.044, 0.24, 10);

  const book = new THREE.BoxGeometry(0.155, 0.20, 0.058);
  const bookCross = new THREE.BoxGeometry(0.026, 0.10, 0.066);

  // Sculpted Baroque/Gothic Spiral Pastoral Crozier + lantern-node collar + flowing sudarium ribbon + inner jewel cross!
  const staff = new THREE.CylinderGeometry(0.015, 0.019, 1.48, 10);
  const crozierNode = new THREE.OctahedronGeometry(0.044, 0);
  const crozierSpiral = getSpiralCrozierGeo();
  const crozierCrossV = new THREE.BoxGeometry(0.018, 0.09, 0.018);
  const crozierCrossH = new THREE.BoxGeometry(0.068, 0.018, 0.018);
  const sudarium = getSwallowtailFlagGeo(0.16, 0.085);
  const gem = new THREE.OctahedronGeometry(0.048, 0);
  const priestCloak = getFlowingCloakGeo(0.28, 0.48, 0.62, 0.09, false);

  const res = {
    height: 1.68,
    rigType: 'humanoid',
    parts: [
      { geo: plinth, mat: 'body' },
      { geo: body, mat: 'body' },
      { geo: collar, pos: [0, 0.86, 0], rot: [Math.PI / 2, 0, 0], mat: 'cloth' },
      { geo: copeMorse, pos: [0, 0.84, 0.188], mat: 'accent' },
      { geo: hemBand, pos: [0, 0.33, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      { geo: stole, pos: [0, 0.56, 0.19], rot: [-0.08, 0, 0], mat: 'cloth' },
      { geo: crossV, pos: [0, 0.69, 0.215], mat: 'accent' },
      { geo: crossH, pos: [0, 0.73, 0.215], mat: 'accent' },
      ...makeSculptedHeadParts(0.99, 0.96),
      // Tall cleft Papal/Episcopal Mitre + trailing rear silk lappets + gilded cross finial!
      { geo: mitreBand, pos: [0, 1.08, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      { geo: mitrePeak, pos: [0, 1.09, 0.056], rot: [0.14, 0, 0], mat: 'body' },
      { geo: mitrePeak, pos: [0, 1.09, -0.056], rot: [-0.14, 0, 0], mat: 'cloth' },
      { geo: mitreFinialV, pos: [0, 1.56, 0.095], mat: 'accent' },
      { geo: mitreFinialH, pos: [0, 1.58, 0.095], mat: 'accent' },
      { geo: lappet, pos: [-0.055, 0.94, -0.145], rot: [0.16, 0, -0.08], mat: 'accent' },
      { geo: lappet, pos: [ 0.055, 0.94, -0.145], rot: [0.16, 0,  0.08], mat: 'accent' },
      { geo: gem, pos: [0, 1.25, 0.112], mat: 'core' },
    ],
    rigJoints: [
      { name: 'legL', pivot: [-0.085, 0.34, 0], parts: makeLegJointParts(0.23, 'armor', 'body', 'accent') },
      { name: 'legR', pivot: [ 0.085, 0.34, 0], parts: makeLegJointParts(0.23, 'armor', 'body', 'accent') },
      { name: 'cloak', pivot: [0, 0.86, -0.15], parts: [{ geo: priestCloak, pos: [0, 0, 0], mat: 'cloak' }] },
      {
        name: 'shieldArm',
        pivot: [-0.18, 0.74, 0.02],
        parts: [
          { geo: sleeve, pos: [-0.02, -0.08, 0.07], rot: [0.65, 0, 0.16], mat: 'body' },
          { geo: book, pos: [0.0, -0.11, 0.14], rot: [0.22, 0.45, 0.12], mat: 'accent' },
          { geo: bookCross, pos: [0.0, -0.11, 0.145], rot: [0.22, 0.45, 0.12], mat: 'cloth' },
        ],
      },
      {
        name: 'weaponArm',
        pivot: [0.18, 0.74, 0.02],
        parts: [
          { geo: sleeve,        pos: [0.03, -0.08, 0.06], rot: [0.55, 0, -0.15], mat: 'body' },
          { geo: staff,         pos: [0.06, 0.04, 0.04], rot: [0.04, 0, -0.05], mat: 'accent' },
          { geo: crozierNode,   pos: [0.09, 0.72, 0.065], mat: 'accent' },
          { geo: sudarium,      pos: [0.09, 0.69, 0.065], rot: [0, 0.25, -1.25], mat: 'cloth' },
          { geo: crozierSpiral, pos: [0.095, 0.73, 0.07], rot: [0, 0.35, -0.05], mat: 'accent' },
          { geo: crozierCrossV, pos: [0.095, 0.84, 0.07], rot: [0, 0.35, 0], mat: 'core' },
          { geo: crozierCrossH, pos: [0.095, 0.85, 0.07], rot: [0, 0.35, 0], mat: 'core' },
        ],
      },
    ],
  };
  blueprintCache.set('b_w', res);
  return res;
}

// ============================================================================
// 4B. BLACK BISHOP: DARK INQUISITOR (Hooded Cowl, Iron Mask, Chains & Spiked Brazier Staff!)
// ============================================================================
function getBlackBishopBlueprint() {
  if (blueprintCache.has('b_b')) return blueprintCache.get('b_b');

  const plinth = getPlinthGeo(0.35, 0.11);
  const body = smoothLathe([
    [0.0, 0.28], [0.25, 0.29], [0.225, 0.46], [0.19, 0.62], [0.23, 0.81], [0.19, 0.91],
    [0.12, 0.97], [0.125, 1.07], [0.08, 1.14], [0.0, 1.15],
  ], 24);

  const hoodCone = new THREE.ConeGeometry(0.215, 0.49, 16);
  const hoodBrim = new THREE.CylinderGeometry(0.215, 0.255, 0.052, 18);
  const highCollar = new THREE.CylinderGeometry(0.255, 0.185, 0.23, 16, 1, false, Math.PI * 0.3, Math.PI * 1.4);
  const eyeGlow = new THREE.SphereGeometry(0.027, 8, 8);
  const maskPlate = new THREE.BoxGeometry(0.115, 0.145, 0.042);

  const mantle = getFlowingCloakGeo(0.30, 0.50, 0.66, 0.09, true);
  const chainSash = new THREE.TorusGeometry(0.20, 0.020, 8, 20);
  const ironCrossV = new THREE.BoxGeometry(0.036, 0.26, 0.032);
  const ironCrossH = new THREE.BoxGeometry(0.185, 0.036, 0.032);
  const inqPauldron = getPauldronGeo();
  const inqSpike = new THREE.ConeGeometry(0.022, 0.12, 4);
  const ironHalo = new THREE.TorusGeometry(0.24, 0.015, 6, 16, Math.PI * 1.25);
  const sleeve = new THREE.CylinderGeometry(0.048, 0.042, 0.24, 10);

  // Gothic Iron-and-Brass Inquisitor Censer-Halberd Staff (barbed cage + twin crescent blades + piercing finial spike!)
  const staff = new THREE.CylinderGeometry(0.017, 0.020, 1.54, 10);
  const staffCollar = new THREE.CylinderGeometry(0.042, 0.026, 0.09, 8);
  const staffCrown = new THREE.TorusGeometry(0.098, 0.018, 8, 14);
  const staffCage = new THREE.TorusGeometry(0.098, 0.014, 6, 14);
  const sideBlade = getCurvedBladeGeo(0.24, 0.075, 0.044);
  const staffSpike = new THREE.ConeGeometry(0.032, 0.25, 4);
  const ruby = new THREE.OctahedronGeometry(0.062, 0);

  const res = {
    height: 1.72,
    rigType: 'humanoid',
    parts: [
      { geo: plinth, mat: 'body' },
      { geo: body, mat: 'body' },
      { geo: highCollar, pos: [0, 0.95, -0.02], mat: 'cloth' },
      { geo: chainSash, pos: [0, 0.52, 0], rot: [Math.PI / 2 + 0.18, 0, 0], mat: 'accent' },
      { geo: inqPauldron, pos: [-0.22, 0.84, 0], rot: [0, 0,  0.42], scale: [1.05, 0.9, 1.05], mat: 'armor' },
      { geo: inqPauldron, pos: [ 0.22, 0.84, 0], rot: [0, 0, -0.42], scale: [1.05, 0.9, 1.05], mat: 'armor' },
      { geo: inqSpike, pos: [-0.26, 0.95, 0], rot: [0, 0,  0.38], mat: 'blade' },
      { geo: inqSpike, pos: [ 0.26, 0.95, 0], rot: [0, 0, -0.38], mat: 'blade' },
      { geo: ironHalo, pos: [0, 1.10, -0.10], rot: [0.18, 0, -0.38], mat: 'accent' },
      { geo: ironCrossV, pos: [0, 0.67, 0.205], mat: 'accent' },
      { geo: ironCrossH, pos: [0, 0.71, 0.205], mat: 'accent' },
      // Deep hooded cowl + wide inquisitor brim + iron mask + glowing crimson eyes!
      { geo: hoodBrim, pos: [0, 1.08, 0], mat: 'armor' },
      { geo: hoodCone, pos: [0, 1.33, -0.03], rot: [-0.14, 0, 0], mat: 'cloth' },
      { geo: maskPlate, pos: [0, 1.01, 0.106], mat: 'armor' },
      { geo: eyeGlow, pos: [-0.036, 1.03, 0.130], mat: 'core' },
      { geo: eyeGlow, pos: [ 0.036, 1.03, 0.130], mat: 'core' },
    ],
    rigJoints: [
      { name: 'legL', pivot: [-0.085, 0.34, 0], parts: makeLegJointParts(0.23, 'armor', 'body', 'cloth') },
      { name: 'legR', pivot: [ 0.085, 0.34, 0], parts: makeLegJointParts(0.23, 'armor', 'body', 'cloth') },
      { name: 'cloak', pivot: [0, 0.91, -0.15], parts: [{ geo: mantle, pos: [0, 0, 0], mat: 'cloak' }] },
      {
        name: 'shieldArm',
        pivot: [-0.18, 0.76, 0.02],
        parts: [
          { geo: sleeve, pos: [-0.02, -0.08, 0.07], rot: [0.62, 0, 0.16], mat: 'cloth' },
          { geo: new THREE.BoxGeometry(0.145, 0.195, 0.056), pos: [-0.01, -0.10, 0.15], rot: [0.24, 0.42, 0.10], mat: 'armor' },
          { geo: new THREE.BoxGeometry(0.028, 0.125, 0.066), pos: [-0.01, -0.10, 0.155], rot: [0.24, 0.42, 0.10], mat: 'accent' },
        ],
      },
      {
        name: 'weaponArm',
        pivot: [0.18, 0.76, 0.02],
        parts: [
          { geo: sleeve,      pos: [0.03, -0.08, 0.06], rot: [0.55, 0, -0.15], mat: 'cloth' },
          { geo: staff,       pos: [0.06, 0.05, 0.04], rot: [0.04, 0, -0.05], mat: 'armor' },
          { geo: staffCollar, pos: [0.095, 0.68, 0.065], mat: 'accent' },
          { geo: staffCrown,  pos: [0.10, 0.80, 0.07], mat: 'accent' },
          { geo: staffCage,   pos: [0.10, 0.80, 0.07], rot: [0, Math.PI / 2, 0], mat: 'accent' },
          { geo: sideBlade,   pos: [0.16, 0.72, 0.07], rot: [0, 0, -0.25], mat: 'blade' },
          { geo: sideBlade,   pos: [0.04, 0.72, 0.07], rot: [0, Math.PI, -0.25], mat: 'blade' },
          { geo: staffSpike,  pos: [0.10, 1.00, 0.07], mat: 'blade' },
          { geo: ruby,        pos: [0.10, 0.80, 0.07], mat: 'core' },
        ],
      },
    ],
  };
  blueprintCache.set('b_b', res);
  return res;
}

// ============================================================================
// 5A. WHITE QUEEN: WESTERN EUROPEAN QUEEN (Fleur-de-Lis Crown, Veil, Gown, Scepter & Orb!)
// ============================================================================
function getWhiteQueenBlueprint() {
  if (blueprintCache.has('q_w')) return blueprintCache.get('q_w');

  const plinth = getPlinthGeo(0.385, 0.115);
  const body = smoothLathe([
    [0.0, 0.28], [0.305, 0.30], [0.27, 0.48], [0.16, 0.72], [0.188, 0.77], [0.165, 0.80],
    [0.218, 0.96], [0.192, 1.05], [0.105, 1.13], [0.0, 1.14],
  ], 28);

  const cape = getFlowingCloakGeo(0.32, 0.58, 0.84, 0.11, false);
  const veil = new THREE.CylinderGeometry(0.12, 0.21, 0.36, 12, 1, false, Math.PI * 0.55, Math.PI * 0.9);
  const ruff = new THREE.TorusGeometry(0.158, 0.028, 8, 22);
  const stomacher = new THREE.ConeGeometry(0.105, 0.34, 6);
  const crownArch = new THREE.TorusGeometry(0.138, 0.015, 6, 16, Math.PI);
  const hairCurl = new THREE.CylinderGeometry(0.032, 0.024, 0.19, 8);
  const waistBand = new THREE.TorusGeometry(0.178, 0.023, 8, 24);
  const crownBand = new THREE.TorusGeometry(0.146, 0.022, 8, 24);
  const spire = new THREE.ConeGeometry(0.036, 0.22, 6);
  const pearl = new THREE.SphereGeometry(0.028, 10, 8);
  const brooch = new THREE.OctahedronGeometry(0.052, 0);
  const sleeve = new THREE.CylinderGeometry(0.044, 0.038, 0.24, 10);

  // Sculpted Imperial Fleur-de-Lis Scepter + Banded Jeweled Sovereign Orb (Globus Cruciger)!
  const scepter = new THREE.CylinderGeometry(0.015, 0.020, 1.30, 10);
  const scepterCollar = new THREE.TorusGeometry(0.036, 0.011, 8, 16);
  const fleurPetal = new THREE.ConeGeometry(0.026, 0.13, 6);
  const scepterGem = new THREE.OctahedronGeometry(0.062, 0);
  const orb = new THREE.SphereGeometry(0.076, 14, 10);
  const orbBand = new THREE.TorusGeometry(0.078, 0.010, 6, 18);
  const orbCrossV = new THREE.BoxGeometry(0.022, 0.105, 0.022);
  const orbCrossH = new THREE.BoxGeometry(0.075, 0.022, 0.022);

  const parts = [
    { geo: plinth, mat: 'body' },
    { geo: body, mat: 'body' },
    { geo: veil, pos: [0, 1.15, -0.05], mat: 'body' },
    { geo: waistBand, pos: [0, 0.77, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: ruff, pos: [0, 1.11, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: stomacher, pos: [0, 0.88, 0.165], rot: [Math.PI, 0, 0], mat: 'cloth' },
    { geo: brooch, pos: [0, 0.96, 0.215], mat: 'core' },
    ...makeSculptedHeadParts(1.22, 0.98),
    { geo: hairCurl, pos: [-0.098, 1.19, 0.01], rot: [0, 0, 0.18], mat: 'accent' },
    { geo: hairCurl, pos: [ 0.098, 1.19, 0.01], rot: [0, 0, -0.18], mat: 'accent' },
    { geo: crownBand, pos: [0, 1.33, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: crownArch, pos: [0, 1.35, 0], mat: 'accent' },
    { geo: crownArch, pos: [0, 1.35, 0], rot: [0, Math.PI / 2, 0], mat: 'accent' },
    { geo: brooch, pos: [0, 1.54, 0], scale: [1.1, 1.4, 1.1], mat: 'core' },
  ];

  for (let i = 0; i < 8; i++) {
    const a = (i / 8) * Math.PI * 2;
    parts.push({
      geo: spire,
      pos: [Math.cos(a) * 0.146, 1.44, Math.sin(a) * 0.146],
      rot: [Math.sin(a) * 0.28, 0, -Math.cos(a) * 0.28],
      mat: 'accent',
    });
    parts.push({
      geo: pearl,
      pos: [Math.cos(a) * 0.176, 1.55, Math.sin(a) * 0.176],
      mat: 'body',
    });
  }

  const res = {
    height: 1.74,
    rigType: 'humanoid',
    parts,
    rigJoints: [
      { name: 'legL', pivot: [-0.09, 0.34, 0], parts: makeLegJointParts(0.23, 'accent', 'body', 'accent') },
      { name: 'legR', pivot: [ 0.09, 0.34, 0], parts: makeLegJointParts(0.23, 'accent', 'body', 'accent') },
      { name: 'cloak', pivot: [0, 1.07, -0.15], parts: [{ geo: cape, pos: [0, 0, 0], mat: 'cloak' }] },
      {
        name: 'shieldArm',
        pivot: [-0.19, 0.95, 0.02],
        parts: [
          { geo: sleeve,    pos: [-0.02, -0.07, 0.07], rot: [0.65, 0, 0.15], mat: 'cloth' },
          { geo: orb,       pos: [-0.03, -0.09, 0.14], mat: 'cloth' },
          { geo: orbBand,   pos: [-0.03, -0.09, 0.14], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
          { geo: orbBand,   pos: [-0.03, -0.09, 0.14], mat: 'accent' },
          { geo: orbCrossV, pos: [-0.03,  0.02, 0.14], mat: 'accent' },
          { geo: orbCrossH, pos: [-0.03,  0.04, 0.14], mat: 'accent' },
        ],
      },
      {
        name: 'weaponArm',
        pivot: [0.19, 0.95, 0.02],
        parts: [
          { geo: sleeve,        pos: [0.03, -0.07, 0.05], rot: [0.55, 0, -0.15], mat: 'cloth' },
          { geo: scepter,       pos: [0.08, -0.20, 0.05], rot: [0.05, 0, -0.08], mat: 'accent' },
          { geo: scepterCollar, pos: [0.125, 0.39, 0.075], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
          { geo: fleurPetal,    pos: [0.085, 0.46, 0.075], rot: [0, 0,  0.52], mat: 'accent' },
          { geo: fleurPetal,    pos: [0.170, 0.46, 0.075], rot: [0, 0, -0.52], mat: 'accent' },
          { geo: fleurPetal,    pos: [0.130, 0.56, 0.080], mat: 'accent' },
          { geo: scepterGem,    pos: [0.130, 0.47, 0.080], mat: 'core' },
        ],
      },
    ],
  };
  blueprintCache.set('q_w', res);
  return res;
}

// ============================================================================
// 5B. BLACK QUEEN: KHATUN (Steppe Empress — Tall Boqta Headdress, Fur Deel & Saber!)
// ============================================================================
function getBlackQueenBlueprint() {
  if (blueprintCache.has('q_b')) return blueprintCache.get('q_b');

  const plinth = getPlinthGeo(0.385, 0.115);
  const body = smoothLathe([
    [0.0, 0.28], [0.305, 0.30], [0.275, 0.49], [0.182, 0.74], [0.205, 0.79], [0.188, 0.83],
    [0.242, 0.98], [0.202, 1.07], [0.108, 1.14], [0.0, 1.15],
  ], 28);

  const deelMantle = getFlowingCloakGeo(0.34, 0.58, 0.84, 0.11, true);
  const furCollar = new THREE.TorusGeometry(0.185, 0.042, 8, 22);
  const masonCrownSpike = new THREE.ConeGeometry(0.024, 0.16, 4);
  const sash = new THREE.TorusGeometry(0.202, 0.028, 8, 22);
  const shoulderPlaque = getPauldronGeo();
  const sleeve = new THREE.CylinderGeometry(0.046, 0.040, 0.24, 10);

  // Towering Mongol/Steppe Empress Boqta (Bogtag) Headdress + pearl strands + peacock plume!
  const boqtaBase = new THREE.TorusGeometry(0.138, 0.025, 8, 20);
  const boqtaShaft = new THREE.CylinderGeometry(0.118, 0.074, 0.35, 16);
  const boqtaCap = new THREE.BoxGeometry(0.30, 0.098, 0.145);
  const boqtaPlume = new THREE.ConeGeometry(0.058, 0.28, 8);
  const torqueCollar = new THREE.TorusGeometry(0.155, 0.022, 8, 20);
  const toliDisc = new THREE.CylinderGeometry(0.055, 0.055, 0.018, 12);
  toliDisc.rotateX(Math.PI / 2);
  const shiiragBraid = new THREE.CylinderGeometry(0.028, 0.020, 0.34, 8);
  const pearlStrand = new THREE.CylinderGeometry(0.014, 0.014, 0.26, 6);
  const pearlBead = new THREE.SphereGeometry(0.024, 8, 6);
  const gem = new THREE.OctahedronGeometry(0.056, 0);

  // Imperial Steppe Dao Scimitar (broad curved blade + flared phoenix disc-guard + silk tassel!) + Jeweled Mongol Buckler!
  const saber = getCutlassBladeGeo(0.84);
  const hilt = new THREE.CylinderGeometry(0.018, 0.022, 0.18, 8);
  const daoDisc = new THREE.CylinderGeometry(0.068, 0.062, 0.020, 14);
  const daoTassel = new THREE.ConeGeometry(0.032, 0.14, 8);
  const buckler = new THREE.CylinderGeometry(0.155, 0.155, 0.028, 18);
  const bucklerRim = new THREE.TorusGeometry(0.156, 0.014, 8, 18);
  const bucklerGem = new THREE.OctahedronGeometry(0.044, 0);

  const res = {
    height: 1.94,
    rigType: 'humanoid',
    parts: [
      { geo: plinth, mat: 'body' },
      { geo: body, mat: 'body' },
      { geo: furCollar, pos: [0, 1.08, 0], rot: [Math.PI / 2, 0, 0], mat: 'armor' },
      { geo: masonCrownSpike, pos: [-0.15, 1.72, 0], rot: [0, 0,  0.42], mat: 'blade' },
      { geo: masonCrownSpike, pos: [ 0.15, 1.72, 0], rot: [0, 0, -0.42], mat: 'blade' },
      { geo: torqueCollar, pos: [0, 1.05, 0.02], rot: [Math.PI / 2 + 0.18, 0, 0], mat: 'accent' },
      { geo: sash, pos: [0, 0.78, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      { geo: toliDisc, pos: [-0.095, 0.78, 0.195], rot: [0, -0.35, 0], mat: 'accent' },
      { geo: toliDisc, pos: [ 0.095, 0.78, 0.195], rot: [0,  0.35, 0], mat: 'accent' },
      { geo: shiiragBraid, pos: [-0.145, 0.94, 0.11], rot: [0.15, 0,  0.14], mat: 'cloth' },
      { geo: shiiragBraid, pos: [ 0.145, 0.94, 0.11], rot: [0.15, 0, -0.14], mat: 'cloth' },
      { geo: shoulderPlaque, pos: [-0.215, 0.98, 0], rot: [0, 0, 0.45], scale: [1.0, 0.82, 1.0], mat: 'accent' },
      { geo: shoulderPlaque, pos: [ 0.215, 0.98, 0], rot: [0, 0, -0.45], scale: [1.0, 0.82, 1.0], mat: 'accent' },
      { geo: gem, pos: [0, 0.95, 0.225], mat: 'core' },
      ...makeSculptedHeadParts(1.215, 0.98),
      // Iconic Tall Boqta Imperial Headdress + pearl strands + peacock plume
      { geo: boqtaBase, pos: [0, 1.30, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
      { geo: boqtaShaft, pos: [0, 1.48, 0], mat: 'cloth' },
      { geo: boqtaCap, pos: [0, 1.67, 0], mat: 'accent' },
      { geo: gem, pos: [0, 1.67, 0.085], mat: 'core' },
      { geo: boqtaPlume, pos: [0, 1.84, -0.02], rot: [-0.18, 0, 0], mat: 'core' },
      { geo: pearlStrand, pos: [-0.135, 1.18, 0.04], mat: 'accent' },
      { geo: pearlStrand, pos: [ 0.135, 1.18, 0.04], mat: 'accent' },
      { geo: pearlBead, pos: [-0.135, 1.05, 0.04], mat: 'core' },
      { geo: pearlBead, pos: [ 0.135, 1.05, 0.04], mat: 'core' },
    ],
    rigJoints: [
      { name: 'legL', pivot: [-0.09, 0.34, 0], parts: makeLegJointParts(0.23, 'armor', 'cloth', 'accent') },
      { name: 'legR', pivot: [ 0.09, 0.34, 0], parts: makeLegJointParts(0.23, 'armor', 'cloth', 'accent') },
      { name: 'cloak', pivot: [0, 1.07, -0.16], parts: [{ geo: deelMantle, pos: [0, 0, 0], mat: 'cloak' }] },
      {
        name: 'shieldArm',
        pivot: [-0.21, 0.95, 0.02],
        parts: [
          { geo: sleeve,     pos: [-0.03, -0.09, 0.06], rot: [0.52, 0, 0.18], mat: 'cloth' },
          { geo: buckler,    pos: [-0.05, -0.11, 0.14], rot: [Math.PI / 2, 0, 0.42], mat: 'armor' },
          { geo: bucklerRim, pos: [-0.05, -0.11, 0.14], rot: [0, 0.42, 0], mat: 'accent' },
          { geo: bucklerGem, pos: [-0.06, -0.11, 0.16], mat: 'core' },
        ],
      },
      {
        name: 'weaponArm',
        pivot: [0.21, 0.95, 0.02],
        parts: [
          { geo: sleeve,    pos: [0.03, -0.10, 0.05], rot: [0.45, 0, -0.18], mat: 'cloth' },
          { geo: hilt,      pos: [0.05, -0.22, 0.08], rot: [0.14, 0, -0.14], mat: 'accent' },
          { geo: daoTassel, pos: [0.035, -0.35, 0.07], rot: [Math.PI, 0, 0.12], mat: 'cloth' },
          { geo: daoDisc,   pos: [0.065, -0.13, 0.092], rot: [0.14, 0, -0.14], mat: 'accent' },
          { geo: saber,     pos: [0.07, -0.12, 0.095], rot: [0.12, 0.22, -0.14], mat: 'blade' },
        ],
      },
    ],
  };
  blueprintCache.set('q_b', res);
  return res;
}

// ============================================================================
// 6A. WHITE KING: WESTERN EUROPEAN KING (Closed Crown, Ermine Mantle & Swinging Broadsword!)
// ============================================================================
function getWhiteKingBlueprint() {
  if (blueprintCache.has('k_w')) return blueprintCache.get('k_w');

  const plinth = getPlinthGeo(0.415, 0.125);
  const body = smoothLathe([
    [0.0, 0.30], [0.295, 0.32], [0.27, 0.48], [0.218, 0.70], [0.248, 0.76], [0.228, 0.80],
    [0.295, 1.02], [0.27, 1.14], [0.145, 1.22], [0.0, 1.23],
  ], 28);

  const cape = getFlowingCloakGeo(0.38, 0.66, 0.96, 0.12, false);
  const ermineMantle = new THREE.TorusGeometry(0.245, 0.052, 10, 24);
  const pauldron = getPauldronGeo();
  const belt = new THREE.TorusGeometry(0.242, 0.026, 8, 24);
  const crownBand = new THREE.TorusGeometry(0.186, 0.028, 10, 26);
  const crownFleuron = new THREE.ConeGeometry(0.032, 0.14, 5);
  const crownPearl = new THREE.SphereGeometry(0.022, 8, 6);
  const collarOfOffice = new THREE.TorusGeometry(0.228, 0.022, 8, 22);
  const chestSun = new THREE.OctahedronGeometry(0.068, 0);
  const kingScabbard = new THREE.CylinderGeometry(0.022, 0.014, 0.48, 8);
  const arch = new THREE.TorusGeometry(0.176, 0.020, 8, 18, Math.PI);
  const orb = new THREE.SphereGeometry(0.070, 12, 10);
  const crossV = new THREE.BoxGeometry(0.056, 0.27, 0.044);
  const crossH = new THREE.BoxGeometry(0.225, 0.056, 0.044);
  const visor = new THREE.TorusGeometry(0.162, 0.018, 8, 18, Math.PI * 0.62);
  const beard = new THREE.ConeGeometry(0.088, 0.15, 10);
  const sleeve = new THREE.CylinderGeometry(0.052, 0.044, 0.26, 10);

  // Legendary Tapered Gothic Two-Handed Claymore Greatsword (diamond tip, parrying lugs, sweeping arched quillions & wheel pommel!)
  const blade = getGreatswordBladeGeo(0.96);
  const fuller = new THREE.BoxGeometry(0.016, 0.62, 0.030);
  const guardArch = new THREE.TorusGeometry(0.18, 0.020, 8, 18, Math.PI * 0.72);
  const quillonTip = new THREE.OctahedronGeometry(0.032, 0);
  const grip = new THREE.CylinderGeometry(0.020, 0.024, 0.22, 8);
  const pommel = new THREE.CylinderGeometry(0.052, 0.052, 0.028, 12);
  pommel.rotateX(Math.PI / 2);
  const pommelGem = new THREE.OctahedronGeometry(0.028, 0);

  const parts = [
    { geo: plinth, mat: 'body' },
    { geo: body, mat: 'body' },
    { geo: ermineMantle, pos: [0, 1.15, 0], rot: [Math.PI / 2, 0, 0], mat: 'body' },
    { geo: collarOfOffice, pos: [0, 1.05, 0.03], rot: [Math.PI / 2 + 0.28, 0, 0], mat: 'accent' },
    { geo: new THREE.TorusGeometry(0.256, 0.018, 8, 24), pos: [0, 0.88, 0], rot: [Math.PI / 2, 0, 0], mat: 'armor' },
    { geo: new THREE.TorusGeometry(0.244, 0.018, 8, 24), pos: [0, 0.64, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: new THREE.BoxGeometry(0.042, 0.26, 0.036), pos: [0, 0.93, 0.258], mat: 'accent' },
    { geo: new THREE.BoxGeometry(0.19, 0.038, 0.036), pos: [0, 0.96, 0.258], mat: 'accent' },
    { geo: chestSun, pos: [0, 0.96, 0.275], mat: 'core' },
    { geo: belt, pos: [0, 0.76, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: kingScabbard, pos: [-0.26, 0.56, -0.02], rot: [0.55, 0.12, 0.36], mat: 'accent' },
    ...makeSculptedHeadParts(1.33, 1.12),
    { geo: visor, pos: [0, 1.34, 0.015], rot: [Math.PI / 2, 0, Math.PI * 0.19], mat: 'core' },
    { geo: beard, pos: [0, 1.24, 0.125], rot: [Math.PI, 0, 0], mat: 'accent' },
    // Armored royal lion-ridge pauldrons
    { geo: pauldron, pos: [-0.275, 1.10, 0], rot: [0, 0, 0.42], scale: [1.32, 1.06, 1.26], mat: 'armor' },
    { geo: pauldron, pos: [ 0.275, 1.10, 0], rot: [0, 0, -0.42], scale: [1.32, 1.06, 1.26], mat: 'armor' },
    // Closed Imperial Crown + Orb + Cross Pattée
    { geo: crownBand, pos: [0, 1.46, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    { geo: arch, pos: [0, 1.47, 0], rot: [0, 0, 0], mat: 'accent' },
    { geo: arch, pos: [0, 1.47, 0], rot: [0, Math.PI / 2, 0], mat: 'accent' },
    { geo: orb, pos: [0, 1.66, 0], mat: 'core' },
    { geo: crossV, pos: [0, 1.84, 0], mat: 'accent' },
    { geo: crossH, pos: [0, 1.87, 0], mat: 'accent' },
  ];
  // 8 Sculpted Imperial Crown Fleurons & Pearl Diadem around the Sovereign Crown!
  for (let i = 0; i < 8; i++) {
    const a = (i / 8) * Math.PI * 2;
    parts.push({
      geo: crownFleuron,
      pos: [Math.cos(a) * 0.184, 1.54, Math.sin(a) * 0.184],
      rot: [Math.sin(a) * 0.22, 0, -Math.cos(a) * 0.22],
      mat: 'accent',
    });
    parts.push({
      geo: crownPearl,
      pos: [Math.cos(a) * 0.205, 1.61, Math.sin(a) * 0.205],
      mat: 'body',
    });
  }

  const res = {
    height: 2.04,
    rigType: 'humanoid',
    parts,
    rigJoints: [
      { name: 'legL', pivot: [-0.105, 0.36, 0], parts: makeLegJointParts(0.24, 'armor', 'cloth', 'accent') },
      { name: 'legR', pivot: [ 0.105, 0.36, 0], parts: makeLegJointParts(0.24, 'armor', 'cloth', 'accent') },
      { name: 'cloak', pivot: [0, 1.16, -0.18], parts: [{ geo: cape, pos: [0, 0, 0], mat: 'cloak' }] },
      {
        name: 'weaponArm',
        pivot: [0.24, 1.04, 0.04],
        parts: [
          { geo: sleeve,     pos: [0.03, -0.10, 0.07], rot: [0.48, 0, -0.18], mat: 'armor' },
          { geo: grip,       pos: [0.05, -0.18, 0.16], rot: [0.12, 0, -0.08], mat: 'cloth' },
          { geo: pommel,     pos: [0.038, -0.31, 0.14], rot: [0.12, 0.2, -0.08], mat: 'accent' },
          { geo: pommelGem,  pos: [0.038, -0.31, 0.158], mat: 'core' },
          { geo: guardArch,  pos: [0.068, 0.105, 0.185], rot: [0.12, 0.2, Math.PI * 1.14], mat: 'accent' },
          { geo: quillonTip, pos: [-0.095, -0.015, 0.17], mat: 'accent' },
          { geo: quillonTip, pos: [ 0.231, -0.018, 0.20], mat: 'accent' },
          { geo: blade,      pos: [0.064, -0.06, 0.175], rot: [0.12, 0.2, -0.08], mat: 'blade' },
          { geo: fuller,     pos: [0.088, 0.34, 0.222], rot: [0.12, 0.2, -0.08], mat: 'core' },
        ],
      },
    ],
  };
  blueprintCache.set('k_w', res);
  return res;
}

// ============================================================================
// 6B. BLACK KING: OTTOMAN SULTAN (Grand Kavuk Turban, Sorguç Plume, Kaftan & Swinging Kilij!)
// ============================================================================
function getBlackKingBlueprint() {
  if (blueprintCache.has('k_b')) return blueprintCache.get('k_b');

  const plinth = getPlinthGeo(0.415, 0.125);
  const body = smoothLathe([
    [0.0, 0.30], [0.305, 0.32], [0.288, 0.50], [0.258, 0.74], [0.278, 0.80], [0.258, 0.85],
    [0.308, 1.05], [0.272, 1.16], [0.145, 1.22], [0.0, 1.23],
  ], 28);

  const kaftan = new THREE.CylinderGeometry(0.28, 0.39, 0.94, 18, 1, false, -Math.PI * 0.65, Math.PI * 1.3);
  const masonKingCloak = getFlowingCloakGeo(0.40, 0.68, 0.98, 0.12, true);
  const warlordSpike = new THREE.ConeGeometry(0.032, 0.18, 4);
  const furCollar = new THREE.TorusGeometry(0.225, 0.054, 10, 24);
  const frogBar = new THREE.BoxGeometry(0.225, 0.032, 0.042);
  const sash = new THREE.TorusGeometry(0.272, 0.036, 10, 24);
  const beard = new THREE.ConeGeometry(0.090, 0.155, 10);
  const sleeve = new THREE.CylinderGeometry(0.052, 0.044, 0.26, 10);

  // Massive Iconic Layered Ottoman Kavuk Turban + Gold Silk Wraps + Crescent Sorguç Plume!
  const turbanLower = new THREE.SphereGeometry(0.248, 20, 14);
  const turbanUpper = new THREE.SphereGeometry(0.218, 20, 14);
  const turbanWrap = new THREE.TorusGeometry(0.228, 0.033, 10, 24);
  const turbanCap = new THREE.ConeGeometry(0.112, 0.185, 14);
  const aigretteGem = new THREE.OctahedronGeometry(0.070, 0);
  const aigrettePlume = new THREE.ConeGeometry(0.064, 0.35, 8);
  const sidePlume = new THREE.ConeGeometry(0.044, 0.24, 6);
  const kaftanTrim = new THREE.BoxGeometry(0.044, 0.78, 0.045);
  const sultanShoulder = getPauldronGeo();
  const crescent = new THREE.TorusGeometry(0.080, 0.019, 8, 16, Math.PI * 1.35);

  // Authentic Ottoman Imperial Kilij (flared Yalman tip!) + S-curved gilded crossguard + hooked Karabela pommel + Sash Hançer Dagger!
  const kilij = getKilijBladeGeo(0.98);
  const hilt = new THREE.CylinderGeometry(0.020, 0.023, 0.19, 8);
  const karabelaHook = new THREE.SphereGeometry(0.034, 8, 6);
  const guard = new THREE.BoxGeometry(0.28, 0.032, 0.042);
  const guardTip = new THREE.SphereGeometry(0.026, 8, 6);
  const guardGem = new THREE.OctahedronGeometry(0.034, 0);
  const hancerSheath = getCurvedBladeGeo(0.28, 0.075, 0.042);
  const hancerHilt = new THREE.CylinderGeometry(0.018, 0.022, 0.09, 8);

  const parts = [
    { geo: plinth, mat: 'body' },
    { geo: body, mat: 'body' },
    { geo: kaftan, pos: [0, 0.66, 0], rot: [0, Math.PI, 0], mat: 'cloth' },
    { geo: sash, pos: [0, 0.78, 0], rot: [Math.PI / 2, 0, 0], mat: 'accent' },
    // Jeweled curved Ottoman Hançer royal dagger tucked prominently into the Sultan's gold sash!
    { geo: hancerSheath, pos: [-0.10, 0.74, 0.285], rot: [0, 0, -1.25], mat: 'accent' },
    { geo: hancerHilt,   pos: [-0.14, 0.79, 0.292], rot: [0, 0,  0.32], mat: 'core' },
    { geo: furCollar, pos: [0, 1.15, 0], rot: [Math.PI / 2, 0, 0], mat: 'armor' },
    { geo: sultanShoulder, pos: [-0.265, 1.07, 0], rot: [0, 0,  0.42], scale: [1.15, 0.95, 1.15], mat: 'accent' },
    { geo: sultanShoulder, pos: [ 0.265, 1.07, 0], rot: [0, 0, -0.42], scale: [1.15, 0.95, 1.15], mat: 'accent' },
    { geo: warlordSpike, pos: [-0.31, 1.20, 0], rot: [0, 0,  0.48], mat: 'blade' },
    { geo: warlordSpike, pos: [ 0.31, 1.20, 0], rot: [0, 0, -0.48], mat: 'blade' },
    { geo: warlordSpike, pos: [-0.21, 1.72, 0.04], rot: [0.15, 0,  0.58], scale: [0.95, 1.25, 0.95], mat: 'blade' },
    { geo: warlordSpike, pos: [ 0.21, 1.72, 0.04], rot: [0.15, 0, -0.58], scale: [0.95, 1.25, 0.95], mat: 'blade' },
    { geo: kaftanTrim, pos: [-0.14, 0.68, 0.268], rot: [-0.06, -0.25, 0], mat: 'accent' },
    { geo: kaftanTrim, pos: [ 0.14, 0.68, 0.268], rot: [-0.06,  0.25, 0], mat: 'accent' },
    // 4 horizontal Ottoman gold frog-clasp braid bars
    { geo: frogBar, pos: [0, 1.06, 0.275], mat: 'accent' },
    { geo: frogBar, pos: [0, 0.98, 0.285], mat: 'accent' },
    { geo: frogBar, pos: [0, 0.90, 0.275], mat: 'accent' },
    { geo: frogBar, pos: [0, 0.82, 0.265], mat: 'accent' },
    ...makeSculptedHeadParts(1.315, 1.12),
    { geo: beard, pos: [0, 1.235, 0.118], rot: [Math.PI, 0, 0], mat: 'armor' },
    // Grand Layered Ottoman Kavuk Turban
    { geo: turbanLower, pos: [0, 1.50, 0], scale: [1.14, 0.86, 1.14], mat: 'body' },
    { geo: turbanUpper, pos: [0, 1.66, 0], scale: [1.05, 0.82, 1.05], mat: 'cloth' },
    { geo: turbanWrap, pos: [0, 1.52, 0], rot: [Math.PI / 2 + 0.24, 0, 0.12], mat: 'accent' },
    { geo: turbanWrap, pos: [0, 1.58, 0], rot: [Math.PI / 2 - 0.24, 0, -0.12], mat: 'accent' },
    { geo: turbanCap, pos: [0, 1.82, 0], mat: 'accent' },
    { geo: aigretteGem, pos: [0, 1.58, 0.275], mat: 'core' },
    { geo: crescent, pos: [0, 1.72, 0.245], rot: [0, 0, -0.45], mat: 'accent' },
    { geo: aigrettePlume, pos: [0, 1.89, 0.20], rot: [-0.24, 0, 0], mat: 'core' },
    { geo: sidePlume, pos: [-0.08, 1.82, 0.20], rot: [-0.22, 0,  0.28], mat: 'accent' },
    { geo: sidePlume, pos: [ 0.08, 1.82, 0.20], rot: [-0.22, 0, -0.28], mat: 'accent' },
  ];

  const res = {
    height: 2.08,
    rigType: 'humanoid',
    parts,
    rigJoints: [
      { name: 'legL', pivot: [-0.105, 0.36, 0], parts: makeLegJointParts(0.24, 'armor', 'cloth', 'accent') },
      { name: 'legR', pivot: [ 0.105, 0.36, 0], parts: makeLegJointParts(0.24, 'armor', 'cloth', 'accent') },
      { name: 'cloak', pivot: [0, 1.16, -0.19], parts: [{ geo: masonKingCloak, pos: [0, 0, 0], mat: 'cloak' }] },
      {
        name: 'weaponArm',
        pivot: [0.24, 1.02, 0.04],
        parts: [
          { geo: sleeve,       pos: [0.03, -0.10, 0.07], rot: [0.48, 0, -0.18], mat: 'cloth' },
          { geo: hilt,         pos: [0.06, -0.26, 0.12], rot: [0.18, 0, -0.20], mat: 'cloth' },
          { geo: karabelaHook, pos: [0.03, -0.35, 0.10], mat: 'accent' },
          { geo: guard,        pos: [0.08, -0.16, 0.14], rot: [0.18, 0.3, -0.20], mat: 'accent' },
          { geo: guardTip,     pos: [-0.04, -0.18, 0.10], mat: 'accent' },
          { geo: guardTip,     pos: [ 0.20, -0.14, 0.18], mat: 'accent' },
          { geo: guardGem,     pos: [0.08, -0.16, 0.168], mat: 'core' },
          { geo: kilij,        pos: [0.08, -0.15, 0.14], rot: [0.15, 0.28, -0.20], mat: 'blade' },
          { geo: new THREE.BoxGeometry(0.015, 0.56, 0.026), pos: [0.15, 0.28, 0.18], rot: [0.15, 0.28, -0.34], mat: 'core' },
        ],
      },
    ],
  };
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
export function createPieceMaterials(theme, { isMobile = false } = {}) {
  const armorMaps = createArmorMaps();
  const MatCtor = isMobile ? THREE.MeshStandardMaterial : THREE.MeshPhysicalMaterial;
  const stdOnly = (extra) => (isMobile ? {} : extra);

  const whiteBody = new MatCtor({
    color: theme.whitePieceColor,
    emissive: theme.whitePieceEmissive,
    emissiveIntensity: 0.10,
    metalness: theme.whitePieceMetalness,
    roughness: Math.max(0.34, theme.whitePieceRoughness),
    normalMap: armorMaps.normalMap,
    normalScale: new THREE.Vector2(0.72, 0.72),
    ...(isMobile ? {} : { roughnessMap: armorMaps.roughnessMap }),
    ...stdOnly({ clearcoat: 0.22, clearcoatRoughness: 0.30 }),
  });

  const whiteArmor = patchGlintingMetalMaterial(new MatCtor({
    color: 0xc8d4e6,
    emissive: 0x0c1424,
    emissiveIntensity: 0.20,
    metalness: 0.88,
    roughness: 0.19,
    normalMap: armorMaps.normalMap,
    normalScale: new THREE.Vector2(1.05, 1.05),
    ...stdOnly({ clearcoat: 0.38, clearcoatRoughness: 0.16 }),
  }), { rimColor: 0x9ed4ff, glintColor: 0xffffff, rimStrength: 0.42, glintStrength: 0.58, glintPower: 28.0, key: 'w_armor' });

  const whiteCloth = new THREE.MeshStandardMaterial({
    color: theme.whiteClothColor || 0x174eb5,
    emissive: 0x07183c,
    emissiveIntensity: 0.24,
    metalness: 0.10,
    roughness: 0.70,
    normalMap: armorMaps.clothNormalMap,
    normalScale: new THREE.Vector2(0.55, 0.55),
  });

  // Agatha Knights GPU Wind-Animated Flowing Royal Blue & Gold Cloak Material!
  const whiteCloak = patchWindClothMaterial(
    new THREE.MeshStandardMaterial({
      color: 0xffffff,
      map: createCloakTexture('agatha'),
      emissive: 0x0b2254,
      emissiveIntensity: 0.28,
      metalness: 0.14,
      roughness: 0.64,
      normalMap: armorMaps.clothNormalMap,
      normalScale: new THREE.Vector2(0.55, 0.55),
      side: THREE.DoubleSide,
    }),
    1.0
  );

  const whiteAccent = patchGlintingMetalMaterial(new THREE.MeshStandardMaterial({
    color: theme.whitePieceAccent,
    emissive: theme.whitePieceAccent,
    emissiveIntensity: 0.18,
    metalness: 0.90,
    roughness: 0.20,
  }), { rimColor: 0xffe494, glintColor: 0xfff8d6, rimStrength: 0.38, glintStrength: 0.54, glintPower: 26.0, key: 'w_gold' });

  const whiteCore = new THREE.MeshStandardMaterial({
    color: 0x5ae6f2,
    emissive: theme.whitePieceAccent,
    emissiveIntensity: 0.82,
    metalness: 0.20,
    roughness: 0.14,
  });

  const whiteSkin = new THREE.MeshStandardMaterial({
    color: 0xe6c3a5,
    emissive: 0x24140c,
    emissiveIntensity: 0.10,
    metalness: 0.04,
    roughness: 0.62,
  });

  // Mirror-Forged Steel Blade Material (razor specular gleam + live traveling sword glint!)
  const whiteBlade = patchGlintingMetalMaterial(new MatCtor({
    color: 0xe6f0ff,
    emissive: 0x1e2c44,
    emissiveIntensity: 0.28,
    metalness: 0.96,
    roughness: 0.12,
    normalMap: armorMaps.normalMap,
    normalScale: new THREE.Vector2(0.28, 0.28),
    ...stdOnly({ clearcoat: 0.68, clearcoatRoughness: 0.08 }),
  }), { rimColor: 0xc8e8ff, glintColor: 0xffffff, rimStrength: 0.55, glintStrength: 1.05, glintPower: 22.0, key: 'w_blade' });

  const blackBody = new MatCtor({
    color: theme.blackPieceColor,
    emissive: theme.blackPieceEmissive,
    emissiveIntensity: 0.36,
    metalness: theme.blackPieceMetalness,
    roughness: Math.max(0.26, theme.blackPieceRoughness),
    normalMap: armorMaps.normalMap,
    normalScale: new THREE.Vector2(0.82, 0.82),
    ...(isMobile ? {} : { roughnessMap: armorMaps.roughnessMap }),
    ...stdOnly({ clearcoat: 0.32, clearcoatRoughness: 0.22 }),
  });

  const blackArmor = patchGlintingMetalMaterial(new MatCtor({
    color: 0x4b5363,
    emissive: 0x1e070a,
    emissiveIntensity: 0.34,
    metalness: 0.88,
    roughness: 0.21,
    normalMap: armorMaps.normalMap,
    normalScale: new THREE.Vector2(1.12, 1.12),
    ...stdOnly({ clearcoat: 0.40, clearcoatRoughness: 0.16 }),
  }), { rimColor: 0xff6a5c, glintColor: 0xffe4d8, rimStrength: 0.44, glintStrength: 0.56, glintPower: 28.0, key: 'b_armor' });

  const blackCloth = new THREE.MeshStandardMaterial({
    color: theme.blackClothColor || 0xa8141e,
    emissive: 0x32060a,
    emissiveIntensity: 0.34,
    metalness: 0.10,
    roughness: 0.68,
    normalMap: armorMaps.clothNormalMap,
    normalScale: new THREE.Vector2(0.55, 0.55),
  });

  // Mason Order GPU Wind-Animated Flowing Blood-Crimson & Iron War-Cloak Material!
  const blackCloak = patchWindClothMaterial(
    new THREE.MeshStandardMaterial({
      color: 0xffffff,
      map: createCloakTexture('mason'),
      emissive: 0x38080c,
      emissiveIntensity: 0.34,
      metalness: 0.16,
      roughness: 0.62,
      normalMap: armorMaps.clothNormalMap,
      normalScale: new THREE.Vector2(0.55, 0.55),
      side: THREE.DoubleSide,
    }),
    1.08
  );

  const blackAccent = patchGlintingMetalMaterial(new THREE.MeshStandardMaterial({
    color: 0xe3a040,
    emissive: 0x734210,
    emissiveIntensity: 0.28,
    metalness: 0.90,
    roughness: 0.20,
  }), { rimColor: 0xffb35c, glintColor: 0xfff0c8, rimStrength: 0.36, glintStrength: 0.52, glintPower: 26.0, key: 'b_gold' });

  const blackCore = new THREE.MeshStandardMaterial({
    color: 0xff5a7a,
    emissive: theme.blackPieceAccent,
    emissiveIntensity: 0.92,
    metalness: 0.20,
    roughness: 0.14,
  });

  const blackSkin = new THREE.MeshStandardMaterial({
    color: 0xd4a37a,
    emissive: 0x22120a,
    emissiveIntensity: 0.14,
    metalness: 0.05,
    roughness: 0.60,
  });

  // Blued Damascus Steel Blade Material (gleaming high-contrast rim + live traveling steel glint!)
  const blackBlade = patchGlintingMetalMaterial(new MatCtor({
    color: 0xb2c8e8,
    emissive: 0x1a2840,
    emissiveIntensity: 0.32,
    metalness: 0.94,
    roughness: 0.14,
    normalMap: armorMaps.normalMap,
    normalScale: new THREE.Vector2(0.28, 0.28),
    ...stdOnly({ clearcoat: 0.65, clearcoatRoughness: 0.09 }),
  }), { rimColor: 0xff8a7a, glintColor: 0xffffff, rimStrength: 0.52, glintStrength: 1.05, glintPower: 22.0, key: 'b_blade' });

  return {
    whiteBody, whiteArmor, whiteCloth, whiteCloak, whiteAccent, whiteCore, whiteSkin, whiteBlade,
    blackBody, blackArmor, blackCloth, blackCloak, blackAccent, blackCore, blackSkin, blackBlade,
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

function mergePartListBySlot(partList, extraAccentGeo = null) {
  const buckets = { body: [], armor: [], cloth: [], cloak: [], accent: [], core: [], skin: [], blade: [] };
  const mat4 = new THREE.Matrix4();
  const euler = new THREE.Euler();
  const quat = new THREE.Quaternion();
  const pos = new THREE.Vector3();
  const scale = new THREE.Vector3();

  for (const part of partList) {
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

  if (extraAccentGeo) buckets.accent.push(extraAccentGeo);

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
  return mergedParts;
}

// Merge static body AND each articulated rig joint cleanly into globally-cached geometries!
function getMergedBlueprint(type, color = 'w') {
  const key = `${type}_${color}`;
  if (mergedBlueprintCache.has(key)) return mergedBlueprintCache.get(key);
  const raw = getPieceBlueprint(type, color);

  if (!sharedBaseRingGeo) {
    // Sculpted gilded crown collar + 8 octagonal pedestal relief studs merged into 1 base-trim geometry!
    const normTrim = (geo) => {
      const g = geo.index ? geo.toNonIndexed() : geo.clone();
      if (!g.attributes.normal) g.computeVertexNormals();
      if (!g.attributes.uv) {
        g.setAttribute('uv', new THREE.BufferAttribute(new Float32Array(g.attributes.position.count * 2), 2));
      }
      for (const a of Object.keys(g.attributes)) {
        if (a !== 'position' && a !== 'normal' && a !== 'uv') g.deleteAttribute(a);
      }
      return g;
    };
    const ringParts = [];
    const baseTorus = mobileLodEnabled
      ? new THREE.TorusGeometry(0.355, 0.019, 6, 18)
      : new THREE.TorusGeometry(0.355, 0.020, 10, 32);
    baseTorus.rotateX(Math.PI / 2);
    ringParts.push(normTrim(baseTorus));
    baseTorus.dispose();
    const upperBezel = new THREE.TorusGeometry(0.312, 0.013, 8, 28);
    upperBezel.rotateX(Math.PI / 2);
    upperBezel.translate(0, 0.068, 0);
    ringParts.push(normTrim(upperBezel));
    upperBezel.dispose();
    const studGeo = new THREE.OctahedronGeometry(0.022, 0);
    const sMat = new THREE.Matrix4();
    const sPos = new THREE.Vector3();
    const sQuat = new THREE.Quaternion();
    const sScale = new THREE.Vector3(1, 0.78, 1);
    const numStuds = mobileLodEnabled ? 8 : 16;
    for (let i = 0; i < numStuds; i++) {
      const a = (i / numStuds) * Math.PI * 2;
      const g = normTrim(studGeo);
      sPos.set(Math.cos(a) * 0.352, 0.019, Math.sin(a) * 0.352);
      sMat.compose(sPos, sQuat, sScale);
      g.applyMatrix4(sMat);
      ringParts.push(g);
    }
    studGeo.dispose();
    sharedBaseRingGeo = mergeGeometries(ringParts, false);
    ringParts.forEach((p) => p.dispose());
  }
  const ringScale = type === 'p' ? 0.93 : type === 'k' ? 1.15 : type === 'q' ? 1.09 : 1.02;
  const ringClone = sharedBaseRingGeo.index ? sharedBaseRingGeo.toNonIndexed() : sharedBaseRingGeo.clone();
  const mat4 = new THREE.Matrix4().compose(
    new THREE.Vector3(0, 0.022, 0),
    new THREE.Quaternion(),
    new THREE.Vector3(ringScale, 1, ringScale)
  );
  ringClone.applyMatrix4(mat4);

  const mergedParts = mergePartListBySlot(raw.parts, ringClone);
  const mergedJoints = (raw.rigJoints || []).map((j) => ({
    name: j.name,
    pivot: j.pivot,
    parts: mergePartListBySlot(j.parts),
  }));

  // Build unified FULL NEUTRAL-POSE staticParts (body + neutral rigJoints merged by material slot!)
  // Enables GPU InstancedMesh idle rendering (~520 -> ~65 draw calls across all 32 warriors!)
  const staticBuckets = { body: [], armor: [], cloth: [], cloak: [], accent: [], core: [], skin: [], blade: [] };
  for (const p of mergedParts) {
    if (staticBuckets[p.mat]) staticBuckets[p.mat].push(p.geo.clone());
  }
  for (const j of mergedJoints) {
    for (const jp of j.parts) {
      const c = jp.geo.clone();
      c.translate(j.pivot[0], j.pivot[1], j.pivot[2]);
      if (staticBuckets[jp.mat]) staticBuckets[jp.mat].push(c);
    }
  }
  const staticParts = [];
  for (const [slot, list] of Object.entries(staticBuckets)) {
    if (list.length === 0) continue;
    const merged = mergeGeometries(list, false);
    list.forEach((g) => g.dispose());
    if (merged) {
      merged.computeBoundingSphere();
      staticParts.push({ geo: merged, mat: slot });
    }
  }

  // Build unified ghost silhouette geometry from staticParts
  const allForGhost = staticParts.map((p) => p.geo.clone());
  const ghostGeo = mergeGeometries(allForGhost, false);
  allForGhost.forEach((g) => g.dispose());

  const packed = {
    height: raw.height,
    rigType: raw.rigType || 'humanoid',
    ringScale,
    parts: mergedParts,
    staticParts,
    rigJoints: mergedJoints,
    ghostGeo,
  };
  mergedBlueprintCache.set(key, packed);
  return packed;
}

export function getPieceBlueprintInfo(type, color = 'w') {
  return getMergedBlueprint(type, color);
}

export function getPieceSlotMaterial(materials, color, slot) {
  if (color === 'w') {
    if (slot === 'core') return materials.whiteCore;
    if (slot === 'accent') return materials.whiteAccent;
    if (slot === 'cloak') return materials.whiteCloak;
    if (slot === 'cloth') return materials.whiteCloth;
    if (slot === 'armor') return materials.whiteArmor;
    if (slot === 'skin') return materials.whiteSkin;
    if (slot === 'blade') return materials.whiteBlade;
    return materials.whiteBody;
  }
  if (slot === 'core') return materials.blackCore;
  if (slot === 'accent') return materials.blackAccent;
  if (slot === 'cloak') return materials.blackCloak;
  if (slot === 'cloth') return materials.blackCloth;
  if (slot === 'armor') return materials.blackArmor;
  if (slot === 'skin') return materials.blackSkin;
  if (slot === 'blade') return materials.blackBlade;
  return materials.blackBody;
}

export function getSharedContactShadowResources() {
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
  return { geo: sharedShadowGeo, mat: sharedShadowMat };
}

export function preloadAllBlueprints() {
  for (const c of ['w', 'b']) {
    for (const t of ['p', 'r', 'n', 'b', 'q', 'k']) {
      getMergedBlueprint(t, c);
    }
  }
}

export function resetPieceRig(mesh) {
  const rig = mesh && mesh.userData && mesh.userData.rig;
  if (!rig) return;
  for (const joint of Object.values(rig)) {
    joint.rotation.set(0, 0, 0);
  }
}

// Lightweight proxy group for GPU-instanced idle 3D pieces (0 draw calls until articulated rig activates!)
export function createBatchedPieceProxy(type, color) {
  const group = new THREE.Group();
  const blueprint = getMergedBlueprint(type, color);
  group.rotation.y = color === 'w' ? Math.PI : 0;
  group.userData = {
    type,
    color,
    height: blueprint.height,
    ringScale: blueprint.ringScale,
    rigType: blueprint.rigType,
    rig: null,
    rigContainer: null,
    rigActive: false,
    isBatched3D: true,
    baseRotationY: group.rotation.y,
  };
  return group;
}

// Lazily attach the full articulated rig to a batched piece ONLY when it actively walks/runs/attacks!
export function ensurePieceRigAttached(group, materials, { castShadow = true, receiveShadow = true, articulated = true } = {}) {
  if (!group || !group.userData) return group;
  if (group.userData.rigContainer) {
    group.userData.rigContainer.visible = true;
    group.userData.rigActive = true;
    return group;
  }

  const { type, color } = group.userData;
  const blueprint = getMergedBlueprint(type, color);
  const container = new THREE.Group();

  if (articulated) {
    for (const part of blueprint.parts) {
      const mesh = new THREE.Mesh(part.geo, getPieceSlotMaterial(materials, color, part.mat));
      mesh.castShadow = castShadow;
      mesh.receiveShadow = receiveShadow;
      mesh.userData.isPiecePart = true;
      container.add(mesh);
    }
    const rig = {};
    for (const jointSpec of blueprint.rigJoints) {
      const jointGroup = new THREE.Group();
      jointGroup.position.set(jointSpec.pivot[0], jointSpec.pivot[1], jointSpec.pivot[2]);
      for (const part of jointSpec.parts) {
        const mesh = new THREE.Mesh(part.geo, getPieceSlotMaterial(materials, color, part.mat));
        mesh.castShadow = castShadow;
        mesh.receiveShadow = receiveShadow;
        mesh.userData.isPiecePart = true;
        jointGroup.add(mesh);
      }
      container.add(jointGroup);
      rig[jointSpec.name] = jointGroup;
    }
    group.userData.rig = rig;
  } else {
    for (const part of blueprint.staticParts) {
      const mesh = new THREE.Mesh(part.geo, getPieceSlotMaterial(materials, color, part.mat));
      mesh.castShadow = castShadow;
      mesh.receiveShadow = receiveShadow;
      mesh.userData.isPiecePart = true;
      container.add(mesh);
    }
    group.userData.rig = null;
  }

  group.add(container);
  group.userData.rigContainer = container;
  group.userData.rigActive = true;
  return group;
}

export function releasePieceRigToBatch(group) {
  if (!group || !group.userData || !group.userData.isBatched3D) return;
  resetPieceRig(group);
  if (group.userData.rigContainer) {
    group.userData.rigContainer.visible = false;
  }
  group.userData.rigActive = false;
}

export function buildPieceMesh(type, color, materials, { includeShadow = true, castShadow = true, receiveShadow = true, articulated = true } = {}) {
  const group = new THREE.Group();
  const blueprint = getMergedBlueprint(type, color);

  const rig = {};
  if (articulated) {
    for (const part of blueprint.parts) {
      const mesh = new THREE.Mesh(part.geo, getPieceSlotMaterial(materials, color, part.mat));
      mesh.castShadow = castShadow;
      mesh.receiveShadow = receiveShadow;
      mesh.userData.isPiecePart = true;
      group.add(mesh);
    }
    for (const jointSpec of blueprint.rigJoints) {
      const jointGroup = new THREE.Group();
      jointGroup.position.set(jointSpec.pivot[0], jointSpec.pivot[1], jointSpec.pivot[2]);
      for (const part of jointSpec.parts) {
        const mesh = new THREE.Mesh(part.geo, getPieceSlotMaterial(materials, color, part.mat));
        mesh.castShadow = castShadow;
        mesh.receiveShadow = receiveShadow;
        mesh.userData.isPiecePart = true;
        jointGroup.add(mesh);
      }
      group.add(jointGroup);
      rig[jointSpec.name] = jointGroup;
    }
  } else {
    for (const part of blueprint.staticParts) {
      const mesh = new THREE.Mesh(part.geo, getPieceSlotMaterial(materials, color, part.mat));
      mesh.castShadow = castShadow;
      mesh.receiveShadow = receiveShadow;
      mesh.userData.isPiecePart = true;
      group.add(mesh);
    }
  }

  if (includeShadow) {
    const { geo, mat } = getSharedContactShadowResources();
    const contactShadow = new THREE.Mesh(geo, mat);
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
    ringScale: blueprint.ringScale,
    rigType: blueprint.rigType,
    rig,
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
