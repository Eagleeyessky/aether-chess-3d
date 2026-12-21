import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { EffectComposer } from 'three/addons/postprocessing/EffectComposer.js';
import { RenderPass } from 'three/addons/postprocessing/RenderPass.js';
import { UnrealBloomPass } from 'three/addons/postprocessing/UnrealBloomPass.js';
import { OutputPass } from 'three/addons/postprocessing/OutputPass.js';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';

import { THEMES, CAMERA_PRESETS } from '../config/themes.js';
import { createTileMaterialMaps, createCoordTexture, createParticleSprite, createPixelSparkSprite } from './textures.js';
import { buildPieceMesh, createPieceMaterials, updatePieceMaterialsForTheme } from './pieces.js';
import { VFXManager } from './vfx.js';
import { createPixelConquestPass, createSharpenPass } from './pixelPass.js';

const FILES = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'];
const RANKS = ['1', '2', '3', '4', '5', '6', '7', '8'];

// Reusable zero-GC scratch objects for 120Hz animation loop
const _scratchDir = new THREE.Vector3();
const _scratchPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
const _scratchHit = new THREE.Vector3();

// Hardware tier detection tailored for Snapdragon 870 (Adreno 650, 12GB RAM) & flagship mobile GPUs
function detectHardwareTier(renderer) {
  const isMobile = /Android|iPhone|iPad|iPod/i.test(navigator.userAgent);
  if (!isMobile) return { isMobile: false, isFlagshipMobile: false, gpuName: 'Desktop' };

  const gl = renderer.getContext();
  let gpuName = '';
  try {
    const dbg = gl.getExtension('WEBGL_debug_renderer_info');
    if (dbg) gpuName = String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || '');
  } catch {
    gpuName = '';
  }

  const mem = navigator.deviceMemory || 0;
  const cores = navigator.hardwareConcurrency || 0;
  const isFlagshipGPU = /Adreno.*(640|650|660|680|690|7\d\d|8\d\d)|Immortalis|Mali-G(77|78|710|715|720)|Apple GPU|Xclipse/i.test(gpuName);
  const isFlagshipMobile = isFlagshipGPU || (mem >= 8 && cores >= 8);
  return { isMobile: true, isFlagshipMobile, gpuName };
}

// Live-probe WebGL2 RenderTarget support on a tiny 16x16 FBO before committing (guarantees ZERO black-screens!)
function probeBestRenderTargetConfig(renderer, isMobile, isFlagshipMobile) {
  const gl = renderer.getContext();
  const isWebGL2 = renderer.capabilities.isWebGL2;
  const maxSamples = renderer.capabilities.maxSamples || 0;
  const hasHalfFloat = isWebGL2 && !!(
    gl.getExtension('EXT_color_buffer_float') || gl.getExtension('EXT_color_buffer_half_float')
  );

  // Ordered preference ladder from sharpest/richest to universally safe
  const candidates = [];
  if (!isMobile || isFlagshipMobile) {
    if (hasHalfFloat && maxSamples >= 4) candidates.push({ type: THREE.HalfFloatType, samples: 4 });
    if (maxSamples >= 4) candidates.push({ type: THREE.UnsignedByteType, samples: 4 });
    if (hasHalfFloat && maxSamples >= 2) candidates.push({ type: THREE.HalfFloatType, samples: 2 });
    if (maxSamples >= 2) candidates.push({ type: THREE.UnsignedByteType, samples: 2 });
  } else {
    if (maxSamples >= 2) candidates.push({ type: THREE.UnsignedByteType, samples: 2 });
  }
  candidates.push({ type: THREE.UnsignedByteType, samples: 0 });

  for (const cand of candidates) {
    const testRT = new THREE.WebGLRenderTarget(16, 16, {
      type: cand.type,
      samples: isWebGL2 ? cand.samples : 0,
    });
    let ok = false;
    try {
      renderer.setRenderTarget(testRT);
      ok = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
    } catch {
      ok = false;
    } finally {
      renderer.setRenderTarget(null);
      testRT.dispose();
    }
    if (ok) return cand;
  }
  return { type: THREE.UnsignedByteType, samples: 0 };
}

export function squareToWorld(sq) {
  const file = sq.charCodeAt(0) - 97;
  const rank = parseInt(sq[1], 10) - 1;
  return new THREE.Vector3(file - 3.5, 0, 3.5 - rank);
}

export function worldToSquare(vec) {
  const file = Math.floor(vec.x + 4);
  const rank = Math.floor(4 - vec.z);
  if (file < 0 || file > 7 || rank < 0 || rank > 7) return null;
  return FILES[file] + RANKS[rank];
}

export class ChessScene {
  constructor(container, callbacks = {}) {
    this.container = container;
    this.cb = callbacks;
    this.theme = THEMES.celestial;
    this.orientation = 'w';
    this.cameraPreset = 'classic';
    this.activeTurn = 'w';

    this.settings = {
      animSpeed: 'cinematic',
      cameraShake: true,
      dynamicCam: true,
      bloomScale: 1.0,
      showCoords: true,
      showThreatRadar: false,
      showHeatmap: false,
      blindfoldMode: false,
      pixelMode: false,
      pixelScale: 3,
      pixelOutline: 0.62,
      pixelDither: true,
      quality: 'ultra',
    };

    // Board & piece registries
    this.tiles = new Map();
    this.tileMeta = []; // fast array iteration for kinetic tile waves
    this.pieceMeshes = new Map();
    this.activeAnims = [];
    this.tileWaves = [];
    this.cornerCrystals = [];
    this.astrolabeRings = [];
    this.dioramaPillars = [];
    this.bannerCloths = [];

    // Selection & overlays
    this.selectedSquare = null;
    this.legalTargets = new Map();
    this.lastMove = null;
    this.checkSquare = null;
    this.premoveQueue = [];
    this.threatSquares = new Set();
    this.annotations = new Map();
    this.hoveredSquare = null;

    // Interaction state
    this.pointer = new THREE.Vector2();
    this.raycaster = new THREE.Raycaster();
    this.boardPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
    this.dragState = null;
    this.rightDragStart = null;

    // Camera & feel finesse
    this.camTransition = null;
    this.shakeIntensity = 0;
    this.fovPunch = 0;
    this.baseFov = 42;
    this.hitStopTimer = 0;
    this.elapsed = 0;
    this.paused = false;

    // FPS telemetry & Adaptive Thermal Governor (keeps Snapdragon 870 silky smooth at 60-120Hz!)
    this.fpsFrames = 0;
    this.fpsAccum = 0;
    this.currentFps = 60;
    this.bannerAccum = 0;
    this.lowFpsStreak = 0;
    this.highFpsStreak = 0;
    this.thermalScale = 1.0;
    this.lastAspectPortrait = false;

    this.initRenderer();
    this.initLighting();
    this.initEnvironment();
    this.initBoard();
    this.vfx = new VFXManager(this.scene, this.theme);
    this.initOverlays();
    this.initEvents();
    this.applyTheme(this.theme.id, true);
    this.setCameraPreset('classic', true);

    this.clock = new THREE.Clock();
    this.animate = this.animate.bind(this);
    this.animate();
  }

  initRenderer() {
    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color(this.theme.bgTop);
    this.scene.fog = new THREE.FogExp2(this.theme.fogColor, this.theme.fogDensity);

    const w = this.container.clientWidth || window.innerWidth;
    const h = this.container.clientHeight || window.innerHeight;

    this.camera = new THREE.PerspectiveCamera(42, w / h, 0.1, 160);
    this.camera.position.set(0, 8.6, 8.8);
    this.lastAspectPortrait = (w / h) < 0.95;

    this.renderer = new THREE.WebGLRenderer({
      antialias: true,
      powerPreference: 'high-performance',
      alpha: false,
      stencil: false,
    });

    // Detect Snapdragon 870 / Adreno 650 / 12GB flagship mobile hardware!
    const hw = detectHardwareTier(this.renderer);
    this.isMobile = hw.isMobile;
    this.isFlagshipMobile = hw.isFlagshipMobile;
    this.gpuName = hw.gpuName;

    // Adreno 650 + 12GB RAM comfortably drives 2.5x native HiDPI + 4x MSAA + 2048px shadows!
    const maxDpr = !this.isMobile ? 3 : this.isFlagshipMobile ? 2.5 : 1.75;
    const dpr = Math.min(window.devicePixelRatio || 1, maxDpr);

    this.renderer.setPixelRatio(dpr);
    this.renderer.setSize(w, h);
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.14;
    this.container.appendChild(this.renderer.domElement);

    // Studio HDR Environment Map for razor-sharp armor & gold metallic reflections
    const pmrem = new THREE.PMREMGenerator(this.renderer);
    const roomEnv = new RoomEnvironment();
    this.envRenderTarget = pmrem.fromScene(roomEnv, 0.04);
    this.scene.environment = this.envRenderTarget.texture;
    this.scene.environmentIntensity = 0.68;
    roomEnv.dispose();
    pmrem.dispose();

    // Live-probed WebGL2 RenderTarget (unlocks HDR + 4x MSAA on Adreno 650 with zero black-screen risk!)
    const rtCfg = probeBestRenderTargetConfig(this.renderer, this.isMobile, this.isFlagshipMobile);
    this.msaaSamples = rtCfg.samples;

    const msaaTarget = new THREE.WebGLRenderTarget(
      Math.max(1, Math.floor(w * dpr)),
      Math.max(1, Math.floor(h * dpr)),
      {
        type: rtCfg.type,
        samples: rtCfg.samples,
      }
    );

    this.useComposer = true;
    this.composer = new EffectComposer(this.renderer, msaaTarget);
    this.composer.setPixelRatio(dpr);
    this.composer.setSize(w, h);

    this.renderPass = new RenderPass(this.scene, this.camera);
    this.composer.addPass(this.renderPass);

    const bloomScaleRes = this.isMobile && !this.isFlagshipMobile ? 0.35 : 0.5;
    this.bloomPass = new UnrealBloomPass(
      new THREE.Vector2(Math.max(1, Math.floor(w * bloomScaleRes)), Math.max(1, Math.floor(h * bloomScaleRes))),
      this.theme.bloomStrength * (this.isMobile ? 0.62 : 0.72),
      this.theme.bloomRadius * 0.68,
      Math.max(0.76, this.theme.bloomThreshold)
    );
    this.composer.addPass(this.bloomPass);

    this.outputPass = new OutputPass();
    this.composer.addPass(this.outputPass);

    // Contrast-Adaptive Sharpening (CAS) Pass for razor-crisp 4K native edge clarity
    this.sharpenPass = createSharpenPass(w * dpr, h * dpr);
    this.composer.addPass(this.sharpenPass);

    // HD-2D Songs of Conquest Pixelation + Ink Outline + Bayer Dither Pass
    this.pixelPass = createPixelConquestPass(w * dpr, h * dpr);
    this.composer.addPass(this.pixelPass);

    // OrbitControls
    this.controls = new OrbitControls(this.camera, this.renderer.domElement);
    this.controls.enableDamping = true;
    this.controls.dampingFactor = 0.07;
    this.controls.maxPolarAngle = Math.PI / 2 - 0.06;
    this.controls.minPolarAngle = 0.08;
    this.controls.minDistance = 6.0;
    this.controls.maxDistance = 24.0;
    this.controls.enablePan = false;
    this.controls.mouseButtons = {
      LEFT: THREE.MOUSE.ROTATE,
      MIDDLE: THREE.MOUSE.ROTATE,
      RIGHT: null,
    };
    this.controls.target.set(0, 0.25, 0);
  }

  initLighting() {
    this.ambientLight = new THREE.AmbientLight(this.theme.ambientColor, this.theme.ambientIntensity * 0.72);
    this.scene.add(this.ambientLight);

    this.hemiLight = new THREE.HemisphereLight(0xdbe8ff, 0x1a1426, 0.45);
    this.scene.add(this.hemiLight);

    this.keyLight = new THREE.DirectionalLight(this.theme.keyLightColor, this.theme.keyLightIntensity * 1.05);
    this.keyLight.position.set(6.5, 16, 7.5);
    this.keyLight.castShadow = true;
    // Flagship mobile (Snapdragon 870 / Adreno 650) unlocks crisp 2048px soft shadows!
    const shadowRes = (!this.isMobile || this.isFlagshipMobile) ? 2048 : 1024;
    this.keyLight.shadow.mapSize.width = shadowRes;
    this.keyLight.shadow.mapSize.height = shadowRes;
    this.keyLight.shadow.camera.near = 2;
    this.keyLight.shadow.camera.far = 34;
    const d = 6.2;
    this.keyLight.shadow.camera.left = -d;
    this.keyLight.shadow.camera.right = d;
    this.keyLight.shadow.camera.top = d;
    this.keyLight.shadow.camera.bottom = -d;
    this.keyLight.shadow.bias = -0.0003;
    this.keyLight.shadow.normalBias = 0.018;
    this.scene.add(this.keyLight);

    this.rimLight1 = new THREE.PointLight(this.theme.rimLight1Color, this.theme.rimLight1Intensity, 30, 1.4);
    this.rimLight1.position.set(-8.8, 4.8, -7.8);
    this.scene.add(this.rimLight1);

    this.rimLight2 = new THREE.PointLight(this.theme.rimLight2Color, this.theme.rimLight2Intensity, 30, 1.4);
    this.rimLight2.position.set(8.8, 4.8, 7.8);
    this.scene.add(this.rimLight2);
  }

  initEnvironment() {
    // Deep starfield
    const starCount = 1200;
    const posArr = new Float32Array(starCount * 3);
    const colArr = new Float32Array(starCount * 3);
    const c1 = new THREE.Color(0xf8e6b8);
    const c2 = new THREE.Color(0x6ecbff);
    const c3 = new THREE.Color(0xffffff);

    for (let i = 0; i < starCount; i++) {
      const r = 24 + Math.random() * 58;
      const theta = Math.random() * Math.PI * 2;
      const phi = Math.acos(2 * Math.random() - 1);
      posArr[i * 3] = r * Math.sin(phi) * Math.cos(theta);
      posArr[i * 3 + 1] = r * Math.cos(phi);
      posArr[i * 3 + 2] = r * Math.sin(phi) * Math.sin(theta);

      const pick = i % 3 === 0 ? c1 : i % 3 === 1 ? c2 : c3;
      colArr[i * 3] = pick.r;
      colArr[i * 3 + 1] = pick.g;
      colArr[i * 3 + 2] = pick.b;
    }

    const starGeo = new THREE.BufferGeometry();
    starGeo.setAttribute('position', new THREE.BufferAttribute(posArr, 3));
    starGeo.setAttribute('color', new THREE.BufferAttribute(colArr, 3));
    const starMat = new THREE.PointsMaterial({
      size: 0.21,
      vertexColors: true,
      transparent: true,
      opacity: 0.82,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    this.starfield = new THREE.Points(starGeo, starMat);
    this.scene.add(this.starfield);

    // Drifting ambient motes
    const moteCount = 110;
    const mPos = new Float32Array(moteCount * 3);
    this.moteMeta = [];
    for (let i = 0; i < moteCount; i++) {
      const radius = 5.0 + Math.random() * 7.5;
      const angle = Math.random() * Math.PI * 2;
      const y = -2.2 + Math.random() * 7.2;
      mPos[i * 3] = Math.cos(angle) * radius;
      mPos[i * 3 + 1] = y;
      mPos[i * 3 + 2] = Math.sin(angle) * radius;
      this.moteMeta.push({ radius, angle, speed: 0.055 + Math.random() * 0.13, yBase: y, phase: Math.random() * 6.28 });
    }
    const moteGeo = new THREE.BufferGeometry();
    moteGeo.setAttribute('position', new THREE.BufferAttribute(mPos, 3));
    this.moteMat = new THREE.PointsMaterial({
      size: 0.22,
      map: createParticleSprite(),
      color: this.theme.particleColorA,
      transparent: true,
      opacity: 0.62,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    this.ambientMotes = new THREE.Points(moteGeo, this.moteMat);
    this.scene.add(this.ambientMotes);

    // Floating Celestial Astrolabe Rings
    this.ringsGroup = new THREE.Group();
    this.ringMat = new THREE.MeshStandardMaterial({
      color: this.theme.ringColor,
      emissive: this.theme.ringEmissive,
      emissiveIntensity: 0.85,
      metalness: 0.92,
      roughness: 0.18,
      flatShading: true,
    });

    const ringSpecs = [
      { r: 7.5, tube: 0.042, y: -0.95, rx: Math.PI / 2 + 0.06, rz: 0.04, speed: 0.13 },
      { r: 8.8, tube: 0.030, y: -1.45, rx: Math.PI / 2 - 0.11, rz: -0.08, speed: -0.085 },
      { r: 10.6, tube: 0.022, y: -2.15, rx: Math.PI / 2 + 0.16, rz: 0.12, speed: 0.05 },
    ];
    for (const spec of ringSpecs) {
      const geo = new THREE.TorusGeometry(spec.r, spec.tube, 8, 64);
      const mesh = new THREE.Mesh(geo, this.ringMat);
      mesh.position.y = spec.y;
      mesh.rotation.set(spec.rx, 0, spec.rz);
      mesh.userData.rotSpeed = spec.speed;
      this.ringsGroup.add(mesh);
      this.astrolabeRings.push(mesh);
    }
    this.scene.add(this.ringsGroup);

    // Optional Cyber Holodeck grid floor
    this.gridFloor = new THREE.GridHelper(64, 48, 0x00f5ff, 0x3b1866);
    this.gridFloor.position.y = -2.4;
    this.gridFloor.material.transparent = true;
    this.gridFloor.material.opacity = 0.36;
    this.gridFloor.visible = false;
    this.scene.add(this.gridFloor);

    // Floating Tactical Diorama Monoliths & Carved Ruined Columns (Songs of Conquest / Tactics Ogre atmosphere!)
    this.dioramaGroup = new THREE.Group();
    this.monolithMat = new THREE.MeshStandardMaterial({
      color: 0x1c2130,
      metalness: 0.45,
      roughness: 0.48,
    });
    this.monolithRuneMat = new THREE.MeshStandardMaterial({
      color: 0xffffff,
      emissive: this.theme.particleColorA,
      emissiveIntensity: 1.45,
      metalness: 0.3,
      roughness: 0.2,
    });

    const pillarBaseGeo = new THREE.CylinderGeometry(0.68, 0.22, 1.35, 6);
    const pillarShaftGeo = new THREE.CylinderGeometry(0.36, 0.44, 2.2, 8);
    const pillarCapGeo = new THREE.CylinderGeometry(0.54, 0.40, 0.24, 8);
    const runeFloatGeo = new THREE.OctahedronGeometry(0.24, 0);

    const monolithSpecs = [
      { angle: 0.45, r: 12.6, y: -1.8, scale: 1.15, phase: 0.0 },
      { angle: 1.52, r: 14.2, y: -2.4, scale: 0.95, phase: 1.2 },
      { angle: 2.65, r: 12.8, y: -1.5, scale: 1.22, phase: 2.4 },
      { angle: 3.60, r: 13.8, y: -2.1, scale: 1.02, phase: 3.6 },
      { angle: 4.72, r: 14.6, y: -2.6, scale: 0.90, phase: 4.8 },
      { angle: 5.78, r: 12.4, y: -1.6, scale: 1.18, phase: 5.5 },
    ];
    for (const sp of monolithSpecs) {
      const g = new THREE.Group();
      const base = new THREE.Mesh(pillarBaseGeo, this.monolithMat);
      base.position.y = -0.65;
      const shaft = new THREE.Mesh(pillarShaftGeo, this.monolithMat);
      shaft.position.y = 1.05;
      const cap = new THREE.Mesh(pillarCapGeo, this.monolithMat);
      cap.position.y = 2.22;
      const rune = new THREE.Mesh(runeFloatGeo, this.monolithRuneMat);
      rune.position.y = 2.95;
      rune.scale.set(0.85, 1.45, 0.85);
      g.add(base, shaft, cap, rune);
      g.scale.setScalar(sp.scale);
      g.position.set(Math.cos(sp.angle) * sp.r, sp.y, Math.sin(sp.angle) * sp.r);
      g.userData = { baseY: sp.y, phase: sp.phase, rune };
      this.dioramaGroup.add(g);
      this.dioramaPillars.push(g);
    }
    this.scene.add(this.dioramaGroup);
  }

  initBoard() {
    this.boardGroup = new THREE.Group();
    this.scene.add(this.boardGroup);

    this.frameMat = new THREE.MeshStandardMaterial({
      color: this.theme.boardFrameColor,
      metalness: 0.72,
      roughness: 0.24,
    });

    this.trimMat = new THREE.MeshStandardMaterial({
      color: this.theme.boardTrimColor,
      emissive: this.theme.boardTrimEmissive,
      emissiveIntensity: 0.9,
      metalness: 0.92,
      roughness: 0.16,
    });

    // Multi-tiered sculpted architectural war-table chassis with beveled mouldings
    const outerFrameShape = new THREE.Shape();
    const fs = 4.68;
    const ch = 0.28;
    outerFrameShape.moveTo(-fs + ch, -fs);
    outerFrameShape.lineTo(fs - ch, -fs);
    outerFrameShape.lineTo(fs, -fs + ch);
    outerFrameShape.lineTo(fs, fs - ch);
    outerFrameShape.lineTo(fs - ch, fs);
    outerFrameShape.lineTo(-fs + ch, fs);
    outerFrameShape.lineTo(-fs, fs - ch);
    outerFrameShape.lineTo(-fs, -fs + ch);
    outerFrameShape.closePath();

    const chassisGeo = new THREE.ExtrudeGeometry(outerFrameShape, {
      depth: 0.34,
      bevelEnabled: true,
      bevelThickness: 0.06,
      bevelSize: 0.06,
      bevelSegments: 3,
    });
    chassisGeo.rotateX(Math.PI / 2);
    const mainChassis = new THREE.Mesh(chassisGeo, this.frameMat);
    mainChassis.position.y = -0.14;
    mainChassis.receiveShadow = true;
    this.boardGroup.add(mainChassis);

    const lowerStep = new THREE.Mesh(new THREE.BoxGeometry(8.55, 0.26, 8.55), this.frameMat);
    lowerStep.position.y = -0.66;
    this.boardGroup.add(lowerStep);

    const underPedestal = new THREE.Mesh(new THREE.CylinderGeometry(5.5, 3.0, 0.85, 16), this.frameMat);
    underPedestal.rotation.y = Math.PI / 16;
    underPedestal.position.y = -1.18;
    this.boardGroup.add(underPedestal);

    // Glowing metallic sub-plate beneath tiles (creates crisp luminous grout lines between every square!)
    const groutPlate = new THREE.Mesh(new THREE.BoxGeometry(8.08, 0.08, 8.08), this.trimMat);
    groutPlate.position.y = -0.105;
    this.boardGroup.add(groutPlate);

    // Sculpted beveled outer brass/neon armor rails & decorative corner clasps
    const railLong = new THREE.BoxGeometry(8.92, 0.075, 0.085);
    const railSide = new THREE.BoxGeometry(0.085, 0.075, 8.92);
    const rN = new THREE.Mesh(railLong, this.trimMat); rN.position.set(0, -0.095, -4.64);
    const rS = new THREE.Mesh(railLong, this.trimMat); rS.position.set(0, -0.095, 4.64);
    const rW = new THREE.Mesh(railSide, this.trimMat); rW.position.set(-4.64, -0.095, 0);
    const rE = new THREE.Mesh(railSide, this.trimMat); rE.position.set(4.64, -0.095, 0);
    this.boardGroup.add(rN, rS, rW, rE);

    // 4 Sculpted Gothic Corner Lantern Braziers with 4 curved cage ribs & floating energy crystals!
    this.beaconCrystalMat = new THREE.MeshStandardMaterial({
      color: 0xffffff,
      emissive: this.theme.particleColorA,
      emissiveIntensity: 1.75,
      metalness: 0.25,
      roughness: 0.1,
    });
    const plinthGeo = new THREE.CylinderGeometry(0.28, 0.42, 0.42, 8);
    plinthGeo.rotateY(Math.PI / 8);
    const capRingGeo = new THREE.TorusGeometry(0.24, 0.025, 8, 20);
    capRingGeo.rotateX(Math.PI / 2);
    const crystalGeo = new THREE.OctahedronGeometry(0.12, 0);
    const finialTipGeo = new THREE.ConeGeometry(0.06, 0.14, 8);

    // Delicate arched gothic cage rib reused across all 4 corner lanterns
    const ribCurve = new THREE.CatmullRomCurve3([
      new THREE.Vector3(0.22, 0.14, 0),
      new THREE.Vector3(0.26, 0.46, 0),
      new THREE.Vector3(0.10, 0.72, 0),
      new THREE.Vector3(0, 0.78, 0),
    ]);
    const lanternRibGeo = new THREE.TubeGeometry(ribCurve, 12, 0.018, 6, false);

    const corners = [
      [-4.62, -4.62],
      [4.62, -4.62],
      [-4.62, 4.62],
      [4.62, 4.62],
    ];
    for (const [cx, cz] of corners) {
      const lanternGroup = new THREE.Group();
      lanternGroup.position.set(cx, 0, cz);

      const plinth = new THREE.Mesh(plinthGeo, this.frameMat);
      plinth.position.y = -0.11;
      plinth.castShadow = true;
      lanternGroup.add(plinth);

      const capRing = new THREE.Mesh(capRingGeo, this.trimMat);
      capRing.position.y = 0.14;
      lanternGroup.add(capRing);

      for (let r = 0; r < 4; r++) {
        const rib = new THREE.Mesh(lanternRibGeo, this.trimMat);
        rib.rotation.y = (r / 4) * Math.PI * 2 + Math.PI / 4;
        lanternGroup.add(rib);
      }

      const finial = new THREE.Mesh(finialTipGeo, this.trimMat);
      finial.position.y = 0.85;
      lanternGroup.add(finial);

      const crystal = new THREE.Mesh(crystalGeo, this.beaconCrystalMat);
      crystal.position.y = 0.44;
      crystal.scale.set(0.85, 1.45, 0.85);
      lanternGroup.add(crystal);
      this.cornerCrystals.push(crystal);

      this.boardGroup.add(lanternGroup);
    }

    // 4 Fluttering Heraldic War-Banners mounted on corner spear-standards!
    this.bannerWhiteMat = new THREE.MeshStandardMaterial({
      color: this.theme.whitePieceAccent,
      emissive: this.theme.whitePieceEmissive,
      emissiveIntensity: 0.45,
      roughness: 0.52,
      metalness: 0.25,
      side: THREE.DoubleSide,
    });
    this.bannerBlackMat = new THREE.MeshStandardMaterial({
      color: this.theme.blackPieceAccent,
      emissive: this.theme.blackPieceEmissive,
      emissiveIntensity: 0.55,
      roughness: 0.48,
      metalness: 0.32,
      side: THREE.DoubleSide,
    });

    const poleGeo = new THREE.CylinderGeometry(0.024, 0.032, 2.35, 10);
    const crossBarGeo = new THREE.CylinderGeometry(0.016, 0.016, 0.56, 8);
    crossBarGeo.rotateZ(Math.PI / 2);
    const poleTipGeo = new THREE.ConeGeometry(0.055, 0.18, 6);

    const bannerSpots = [
      { x: -5.18, z:  4.25, isWhite: true,  rotY:  0.42 },
      { x:  5.18, z:  4.25, isWhite: true,  rotY: -0.42 },
      { x: -5.18, z: -4.25, isWhite: false, rotY:  Math.PI - 0.42 },
      { x:  5.18, z: -4.25, isWhite: false, rotY:  Math.PI + 0.42 },
    ];
    for (let bi = 0; bi < bannerSpots.length; bi++) {
      const b = bannerSpots[bi];
      const bg = new THREE.Group();
      bg.position.set(b.x, -0.35, b.z);
      bg.rotation.y = b.rotY;

      const pole = new THREE.Mesh(poleGeo, this.trimMat);
      pole.position.y = 1.15;
      const bar = new THREE.Mesh(crossBarGeo, this.trimMat);
      bar.position.y = 2.18;
      const tip = new THREE.Mesh(poleTipGeo, this.trimMat);
      tip.position.y = 2.40;

      // Subdivided cloth pennant mesh for smooth live wind wave animation
      const clothGeo = new THREE.PlaneGeometry(0.46, 1.18, 4, 10);
      const posAttr = clothGeo.attributes.position;
      // Taper bottom into classic swallowtail / heraldic V-tip
      for (let vi = 0; vi < posAttr.count; vi++) {
        const vx = posAttr.getX(vi);
        const vy = posAttr.getY(vi);
        if (vy < -0.42) {
          const factor = (-0.42 - vy) / 0.17;
          posAttr.setX(vi, vx * (1 - factor * 0.85));
        }
      }
      clothGeo.computeVertexNormals();
      const baseZ = new Float32Array(posAttr.count);
      const cloth = new THREE.Mesh(clothGeo, b.isWhite ? this.bannerWhiteMat : this.bannerBlackMat);
      cloth.position.set(0, 1.58, 0.04);
      cloth.castShadow = true;
      bg.add(pole, bar, tip, cloth);
      this.boardGroup.add(bg);
      this.bannerCloths.push({ mesh: cloth, baseZ, phase: bi * 1.4 });
    }

    // Physical 3D Fallen Warriors Spoils Ledges flanking the West & East sides of the War-Table!
    const ledgeGeo = new THREE.BoxGeometry(0.95, 0.24, 7.6);
    const ledgeWest = new THREE.Mesh(ledgeGeo, this.frameMat);
    ledgeWest.position.set(-5.18, -0.34, 0);
    ledgeWest.receiveShadow = true;
    const ledgeEast = new THREE.Mesh(ledgeGeo, this.frameMat);
    ledgeEast.position.set(5.18, -0.34, 0);
    ledgeEast.receiveShadow = true;

    const ledgeTrimGeo = new THREE.BoxGeometry(0.06, 0.06, 7.62);
    const ltw = new THREE.Mesh(ledgeTrimGeo, this.trimMat); ltw.position.set(-5.64, -0.21, 0);
    const lte = new THREE.Mesh(ledgeTrimGeo, this.trimMat); lte.position.set(5.64, -0.21, 0);
    this.boardGroup.add(ledgeWest, ledgeEast, ltw, lte);

    this.capturedRackGroup = new THREE.Group();
    this.boardGroup.add(this.capturedRackGroup);
    this._lastRackKey = '';

    // 64 individually animated CHAMFERED BEVELED FLAGSTONES (45° beveled stone/marble rims!)
    const ts = 0.462;
    const tileShape = new THREE.Shape();
    tileShape.moveTo(-ts, -ts);
    tileShape.lineTo(ts, -ts);
    tileShape.lineTo(ts, ts);
    tileShape.lineTo(-ts, ts);
    tileShape.closePath();

    const tileGeo = new THREE.ExtrudeGeometry(tileShape, {
      depth: 0.105,
      bevelEnabled: true,
      bevelThickness: 0.022,
      bevelSize: 0.018,
      bevelSegments: 2,
    });
    tileGeo.rotateX(Math.PI / 2);
    // Normalize top-face UVs cleanly to [0..1] so 1024px & 32px textures map 1:1 per tile!
    const uvAttr = tileGeo.attributes.uv;
    const posA = tileGeo.attributes.position;
    for (let i = 0; i < uvAttr.count; i++) {
      uvAttr.setXY(i, (posA.getX(i) + 0.48) / 0.96, (posA.getZ(i) + 0.48) / 0.96);
    }
    uvAttr.needsUpdate = true;

    this.lightTileMat = new THREE.MeshPhysicalMaterial({
      color: 0xffffff,
      roughness: this.theme.lightTileRoughness,
      metalness: this.theme.lightTileMetalness,
      clearcoat: 0.32,
      clearcoatRoughness: 0.22,
      normalScale: new THREE.Vector2(0.85, 0.85),
    });
    this.darkTileMat = new THREE.MeshPhysicalMaterial({
      color: 0xffffff,
      roughness: this.theme.darkTileRoughness,
      metalness: this.theme.darkTileMetalness,
      clearcoat: 0.42,
      clearcoatRoughness: 0.16,
      normalScale: new THREE.Vector2(0.95, 0.95),
    });

    for (let f = 0; f < 8; f++) {
      for (let r = 0; r < 8; r++) {
        const sq = FILES[f] + RANKS[r];
        const isLight = (f + r) % 2 === 1;
        const mesh = new THREE.Mesh(tileGeo, isLight ? this.lightTileMat : this.darkTileMat);
        const wx = f - 3.5;
        const wz = 3.5 - r;
        mesh.position.set(wx, -0.02, wz);
        mesh.receiveShadow = true;
        mesh.userData = { square: sq, isLight, baseY: -0.02 };
        this.boardGroup.add(mesh);
        this.tiles.set(sq, mesh);
        this.tileMeta.push({ sq, mesh, x: wx, z: wz, baseY: -0.02, offsetY: 0, velY: 0 });
      }
    }

    // Illuminated Coordinates
    this.coordsGroup = new THREE.Group();
    this.boardGroup.add(this.coordsGroup);
    this.buildCoordinates();

    // Pieces container
    this.piecesGroup = new THREE.Group();
    this.scene.add(this.piecesGroup);
    this.pieceMaterials = createPieceMaterials(this.theme);
  }

  buildCoordinates() {
    while (this.coordsGroup.children.length > 0) {
      const m = this.coordsGroup.children.pop();
      if (m.geometry) m.geometry.dispose();
      if (m.material) m.material.dispose();
    }

    const planeGeo = new THREE.PlaneGeometry(0.36, 0.36);
    const col = this.theme.accentHex;

    for (let i = 0; i < 8; i++) {
      const fileTex = createCoordTexture(FILES[i].toUpperCase(), col);
      const matF = new THREE.MeshBasicMaterial({ map: fileTex, transparent: true, opacity: 0.88, depthWrite: false });
      const sMesh = new THREE.Mesh(planeGeo, matF);
      sMesh.rotation.x = -Math.PI / 2;
      sMesh.position.set(i - 3.5, -0.115, 4.35);
      this.coordsGroup.add(sMesh);

      const nMesh = new THREE.Mesh(planeGeo, matF);
      nMesh.rotation.x = -Math.PI / 2;
      nMesh.rotation.z = Math.PI;
      nMesh.position.set(i - 3.5, -0.115, -4.35);
      this.coordsGroup.add(nMesh);

      const rankTex = createCoordTexture(RANKS[i], col);
      const matR = new THREE.MeshBasicMaterial({ map: rankTex, transparent: true, opacity: 0.88, depthWrite: false });
      const wMesh = new THREE.Mesh(planeGeo, matR);
      wMesh.rotation.x = -Math.PI / 2;
      wMesh.position.set(-4.35, -0.115, 3.5 - i);
      this.coordsGroup.add(wMesh);

      const eMesh = new THREE.Mesh(planeGeo, matR);
      eMesh.rotation.x = -Math.PI / 2;
      eMesh.rotation.z = Math.PI;
      eMesh.position.set(4.35, -0.115, 3.5 - i);
      this.coordsGroup.add(eMesh);
    }

    this.coordsGroup.visible = this.settings.showCoords;
  }

  initOverlays() {
    this.overlayGroup = new THREE.Group();
    this.scene.add(this.overlayGroup);

    const sqPlane = new THREE.PlaneGeometry(0.92, 0.92);
    sqPlane.rotateX(-Math.PI / 2);

    this.selectedMesh = new THREE.Mesh(
      sqPlane,
      new THREE.MeshBasicMaterial({
        color: this.theme.selectedColor,
        transparent: true,
        opacity: 0.42,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      })
    );
    this.selectedMesh.position.y = 0.016;
    this.selectedMesh.visible = false;
    this.overlayGroup.add(this.selectedMesh);

    this.hoverMesh = new THREE.Mesh(
      new THREE.RingGeometry(0.41, 0.47, 4),
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0.36,
        side: THREE.DoubleSide,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      })
    );
    this.hoverMesh.rotation.x = -Math.PI / 2;
    this.hoverMesh.rotation.z = Math.PI / 4;
    this.hoverMesh.position.y = 0.022;
    this.hoverMesh.visible = false;
    this.overlayGroup.add(this.hoverMesh);

    const lastMat = new THREE.MeshBasicMaterial({
      color: this.theme.lastMoveColor,
      transparent: true,
      opacity: 0.30,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    this.lastMoveFromMesh = new THREE.Mesh(sqPlane, lastMat);
    this.lastMoveToMesh = new THREE.Mesh(sqPlane, lastMat);
    this.lastMoveFromMesh.position.y = 0.013;
    this.lastMoveToMesh.position.y = 0.013;
    this.lastMoveFromMesh.visible = false;
    this.lastMoveToMesh.visible = false;
    this.overlayGroup.add(this.lastMoveFromMesh, this.lastMoveToMesh);

    // Sovereign Check Target-Lock Reticle (double counter-rotating segmented rings!)
    this.checkReticle = new THREE.Group();
    this.checkRingOuter = new THREE.Mesh(
      new THREE.RingGeometry(0.36, 0.49, 8),
      new THREE.MeshBasicMaterial({
        color: this.theme.checkColor,
        transparent: true,
        opacity: 0.9,
        side: THREE.DoubleSide,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      })
    );
    this.checkRingOuter.rotation.x = -Math.PI / 2;

    this.checkRingInner = new THREE.Mesh(
      new THREE.RingGeometry(0.22, 0.28, 4),
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0.8,
        side: THREE.DoubleSide,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      })
    );
    this.checkRingInner.rotation.x = -Math.PI / 2;
    this.checkReticle.add(this.checkRingOuter, this.checkRingInner);
    this.checkReticle.position.y = 0.035;
    this.checkReticle.visible = false;
    this.overlayGroup.add(this.checkReticle);

    // Dynamic groups for legal indicators, selection move-wheel, drag drop beacon, premoves, threats & heatmap
    this.legalGroup = new THREE.Group();
    this.selectionWheelGroup = new THREE.Group();
    this.premoveGroup = new THREE.Group();
    this.threatGroup = new THREE.Group();
    this.heatmapGroup = new THREE.Group();
    this.overlayGroup.add(
      this.legalGroup,
      this.selectionWheelGroup,
      this.premoveGroup,
      this.threatGroup,
      this.heatmapGroup
    );

    // 3D Drag-and-Drop Target Beacon (glowing drop ring + translucent vertical landing column!)
    this.dropBeacon = new THREE.Group();
    this.dropRingMat = new THREE.MeshBasicMaterial({
      color: 0x48e5c2,
      transparent: true,
      opacity: 0.92,
      side: THREE.DoubleSide,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const dropRing = new THREE.Mesh(new THREE.RingGeometry(0.36, 0.48, 8), this.dropRingMat);
    dropRing.rotation.x = -Math.PI / 2;
    dropRing.rotation.z = Math.PI / 8;
    dropRing.position.y = 0.04;

    this.dropBeamMat = new THREE.MeshBasicMaterial({
      color: 0x48e5c2,
      transparent: true,
      opacity: 0.22,
      side: THREE.DoubleSide,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const dropBeam = new THREE.Mesh(new THREE.CylinderGeometry(0.34, 0.42, 1.35, 8, 1, true), this.dropBeamMat);
    dropBeam.position.y = 0.68;

    this.dropBeacon.add(dropRing, dropBeam);
    this.dropBeacon.visible = false;
    this.overlayGroup.add(this.dropBeacon);
  }

  // ==================== LIVING KINETIC TILE WAVE ENGINE ====================
  triggerTileWave(origin = new THREE.Vector3(0, 0, 0), amplitude = 0.22, speed = 11.5) {
    if (this.settings.animSpeed === 'instant') return;
    this.tileWaves.push({ origin: origin.clone(), radius: 0, maxRadius: 12.5, amplitude, speed });
  }

  recoilTile(sq, depth = -0.14) {
    const meta = this.tileMeta.find((t) => t.sq === sq);
    if (meta) {
      meta.velY -= Math.abs(depth) * 14;
    }
  }

  applyTheme(themeId, instant = false) {
    const theme = THEMES[themeId] || THEMES.celestial;
    this.theme = theme;

    this.scene.background = new THREE.Color(theme.bgTop);
    this.scene.fog = new THREE.FogExp2(theme.fogColor, theme.fogDensity);

    this.ambientLight.color.setHex(theme.ambientColor);
    this.ambientLight.intensity = theme.ambientIntensity * 0.72;
    this.keyLight.color.setHex(theme.keyLightColor);
    this.keyLight.intensity = theme.keyLightIntensity * 1.05;
    this.rimLight1.color.setHex(theme.rimLight1Color);
    this.rimLight1.intensity = theme.rimLight1Intensity;
    this.rimLight2.color.setHex(theme.rimLight2Color);
    this.rimLight2.intensity = theme.rimLight2Intensity;

    this.bloomPass.strength = theme.bloomStrength * 0.72 * this.settings.bloomScale;
    this.bloomPass.radius = theme.bloomRadius * 0.68;
    this.bloomPass.threshold = Math.max(0.76, theme.bloomThreshold);

    const lightMaps = createTileMaterialMaps(theme.textureStyle, true);
    this.lightTileMat.map = lightMaps.map;
    this.lightTileMat.normalMap = lightMaps.normalMap;
    this.lightTileMat.roughnessMap = lightMaps.roughnessMap;
    this.lightTileMat.roughness = theme.textureStyle === 'conquest' ? 0.9 : Math.max(0.28, theme.lightTileRoughness + 0.12);
    this.lightTileMat.metalness = theme.lightTileMetalness;
    this.lightTileMat.clearcoat = theme.textureStyle === 'marble' ? 0.45 : theme.textureStyle === 'holo' ? 0.65 : 0.12;
    this.lightTileMat.needsUpdate = true;

    const darkMaps = createTileMaterialMaps(theme.textureStyle, false);
    this.darkTileMat.map = darkMaps.map;
    this.darkTileMat.normalMap = darkMaps.normalMap;
    this.darkTileMat.roughnessMap = darkMaps.roughnessMap;
    this.darkTileMat.roughness = theme.textureStyle === 'conquest' ? 0.88 : Math.max(0.22, theme.darkTileRoughness + 0.1);
    this.darkTileMat.metalness = theme.darkTileMetalness;
    this.darkTileMat.clearcoat = theme.textureStyle === 'marble' ? 0.55 : theme.textureStyle === 'holo' ? 0.72 : 0.15;
    this.darkTileMat.needsUpdate = true;

    this.frameMat.color.setHex(theme.boardFrameColor);
    this.trimMat.color.setHex(theme.boardTrimColor);
    this.trimMat.emissive.setHex(theme.boardTrimEmissive);
    if (this.monolithMat) this.monolithMat.color.setHex(theme.boardFrameColor).offsetHSL(0, 0, 0.04);
    if (this.monolithRuneMat) this.monolithRuneMat.emissive.setHex(theme.particleColorA);
    if (this.bannerWhiteMat) {
      this.bannerWhiteMat.color.setHex(theme.whitePieceAccent);
      this.bannerWhiteMat.emissive.setHex(theme.whitePieceEmissive);
    }
    if (this.bannerBlackMat) {
      this.bannerBlackMat.color.setHex(theme.blackPieceAccent);
      this.bannerBlackMat.emissive.setHex(theme.blackPieceEmissive);
    }

    this.ringMat.color.setHex(theme.ringColor);
    this.ringMat.emissive.setHex(theme.ringEmissive);
    this.ringsGroup.visible = theme.showRings;
    this.gridFloor.visible = theme.showGridFloor;
    this.moteMat.color.setHex(theme.particleColorA);

    this.selectedMesh.material.color.setHex(theme.selectedColor);
    this.lastMoveFromMesh.material.color.setHex(theme.lastMoveColor);
    this.checkRingOuter.material.color.setHex(theme.checkColor);
    this.beaconCrystalMat.emissive.setHex(theme.particleColorA);

    updatePieceMaterialsForTheme(this.pieceMaterials, theme);
    this.vfx.setTheme(theme);
    this.buildCoordinates();

    document.documentElement.style.setProperty('--accent', theme.accentHex);
    document.documentElement.style.setProperty('--accent-2', theme.accentSecondaryHex);
    document.documentElement.style.setProperty('--panel-bg', theme.uiBg);

    if (!instant) {
      this.triggerTileWave(new THREE.Vector3(0, 0, 0), 0.28, 12.0);
      this.vfx.spawnShockwave(new THREE.Vector3(0, 0, 0), theme.particleColorA, 5.8, 0.85, 0.12);
    }

    if (this.pixelPass) {
      this.pixelPass.uniforms.uConquestGrade.value = theme.id === 'conquest' ? 1.0 : 0.45;
    }
  }

  setActiveTurn(color) {
    this.activeTurn = color;
    if (!this.checkSquare) {
      this.beaconCrystalMat.emissive.setHex(
        color === 'w' ? this.theme.whitePieceAccent : this.theme.blackPieceAccent
      );
    }
  }

  updateSettings(patch) {
    Object.assign(this.settings, patch);
    this.bloomPass.strength = this.theme.bloomStrength * 0.72 * this.settings.bloomScale;
    this.coordsGroup.visible = this.settings.showCoords;
    this.vfx.setQuality(this.settings.quality);

    const nativeDpr = window.devicePixelRatio || 1;
    const flagshipCap = this.isMobile ? (this.isFlagshipMobile ? 2.5 : 1.75) : 3;
    let targetDpr = Math.min(nativeDpr, flagshipCap);
    if (this.settings.quality === 'performance') {
      targetDpr = Math.min(nativeDpr, this.isFlagshipMobile ? 1.5 : 1.0);
      this.keyLight.castShadow = false;
      this.scene.environmentIntensity = 0.45;
    } else if (this.settings.quality === 'high') {
      targetDpr = Math.min(nativeDpr, this.isFlagshipMobile ? 2.0 : 1.75);
      this.keyLight.castShadow = true;
      this.scene.environmentIntensity = 0.62;
    } else {
      targetDpr = Math.min(nativeDpr, flagshipCap);
      this.keyLight.castShadow = true;
      this.scene.environmentIntensity = 0.72;
    }
    targetDpr = Math.max(1.0, targetDpr * this.thermalScale);

    const w = this.container.clientWidth || window.innerWidth;
    const h = this.container.clientHeight || window.innerHeight;
    this.renderer.setPixelRatio(targetDpr);
    this.composer.setPixelRatio(targetDpr);
    this.composer.setSize(w, h);

    this.threatGroup.visible = this.settings.showThreatRadar;
    this.heatmapGroup.visible = this.settings.showHeatmap;
    this.piecesGroup.visible = !this.settings.blindfoldMode;

    const enabled = !!this.settings.pixelMode;
    if (this.sharpenPass) {
      this.sharpenPass.enabled = !enabled;
      this.sharpenPass.uniforms.uResolution.value.set(w * targetDpr, h * targetDpr);
    }

    if (this.pixelPass) {
      this.pixelPass.enabled = enabled;
      this.pixelPass.uniforms.uResolution.value.set(w * targetDpr, h * targetDpr);
      this.pixelPass.uniforms.uPixelSize.value = Math.max(1, Math.round((Number(this.settings.pixelScale) || 3) * Math.max(1, targetDpr * 0.78)));
      this.pixelPass.uniforms.uOutlineStrength.value = Number(this.settings.pixelOutline ?? 0.68);
      this.pixelPass.uniforms.uDitherStrength.value = this.settings.pixelDither ? 0.50 : 0.0;
      this.pixelPass.uniforms.uConquestGrade.value = this.theme.id === 'conquest' ? 1.0 : 0.42;

      this.renderer.domElement.style.imageRendering = enabled ? 'pixelated' : 'auto';
      if (this.vfx) this.vfx.setPixelStyle(enabled);
      if (this.moteMat) {
        this.moteMat.map = enabled ? createPixelSparkSprite() : createParticleSprite();
        this.moteMat.needsUpdate = true;
      }
      document.body.classList.toggle('pixel-mode', enabled);
    }
  }

  // Camera Director (Smart Portrait & Narrow-Screen Auto-Framing for Android Phones!)
  getCameraCoords(presetId, orientation) {
    const preset = CAMERA_PRESETS[presetId] || CAMERA_PRESETS.classic;
    const elevRad = THREE.MathUtils.degToRad(preset.elevation);
    const baseAzimuth = orientation === 'w' ? 0 : Math.PI;
    const azRad = baseAzimuth + THREE.MathUtils.degToRad(preset.azimuthOffset || 0);
    const aspect = this.camera ? this.camera.aspect : 1.6;
    // Automatically pull back cleanly on narrow portrait screens so all 8 files + spoils ledges stay framed!
    const portraitMul = aspect < 0.98 ? Math.min(1.88, 1.06 / Math.max(0.48, aspect)) : 1.0;
    const r = preset.distance * portraitMul;
    const y = Math.sin(elevRad) * r;
    const horiz = Math.cos(elevRad) * r;
    return {
      pos: new THREE.Vector3(Math.sin(azRad) * horiz, y, Math.cos(azRad) * horiz),
      target: new THREE.Vector3(0, 0.25, 0),
      fov: preset.fov,
    };
  }

  setCameraPreset(presetId, instant = false) {
    this.cameraPreset = presetId;
    const preset = CAMERA_PRESETS[presetId] || CAMERA_PRESETS.classic;
    this.controls.autoRotate = !!preset.autoOrbit;
    this.controls.autoRotateSpeed = 0.85;
    this.baseFov = preset.fov;

    const dest = this.getCameraCoords(presetId, this.orientation);
    if (instant) {
      this.camera.position.copy(dest.pos);
      this.camera.fov = dest.fov;
      this.camera.updateProjectionMatrix();
      this.controls.target.copy(dest.target);
      this.controls.update();
      this.camTransition = null;
    } else {
      this.camTransition = {
        startPos: this.camera.position.clone(),
        endPos: dest.pos,
        startTarget: this.controls.target.clone(),
        endTarget: dest.target,
        startFov: this.camera.fov,
        endFov: dest.fov,
        t: 0,
        duration: 0.72,
      };
    }
  }

  setOrientation(color, instant = false) {
    this.orientation = color;
    this.setCameraPreset(this.cameraPreset, instant);
  }

  triggerShake(amount = 0.26) {
    if (!this.settings.cameraShake) return;
    this.shakeIntensity = Math.min(0.65, Math.max(this.shakeIntensity, amount));
  }

  triggerFovPunch(amount = -2.4) {
    if (!this.settings.cameraShake) return;
    this.fovPunch = amount;
  }

  // Sync position with optional Cinematic Cascade Forge Drop-In!
  syncPosition(board2D, { cascade = false } = {}) {
    this.activeAnims = [];
    this.dragState = null;

    for (const mesh of this.pieceMeshes.values()) {
      this.piecesGroup.remove(mesh);
    }
    this.pieceMeshes.clear();

    const doCascade = cascade && this.settings.animSpeed !== 'instant';
    if (doCascade) {
      this.triggerTileWave(new THREE.Vector3(0, 0, 0), 0.24, 13.0);
    }

    let idx = 0;
    for (let r = 0; r < 8; r++) {
      for (let f = 0; f < 8; f++) {
        const cell = board2D[r][f];
        if (!cell) continue;
        const sq = FILES[f] + RANKS[7 - r];
        const mesh = buildPieceMesh(cell.type, cell.color, this.pieceMaterials);
        const pos = squareToWorld(sq);
        mesh.position.copy(pos);
        mesh.userData.square = sq;
        this.piecesGroup.add(mesh);
        this.pieceMeshes.set(sq, mesh);

        if (doCascade) {
          mesh.position.y = 4.2 + (idx % 5) * 0.4;
          mesh.scale.setScalar(0.01);
          this.activeAnims.push({
            type: 'spawn',
            mesh,
            targetPos: pos.clone(),
            delay: idx * 0.016,
            elapsed: 0,
            duration: 0.36,
            sq,
          });
          idx++;
        }
      }
    }
  }

  // Physically arrange miniature captured enemy warriors along the East & West War-Table Spoils Ledges!
  syncCapturedRack(capturedByWhite = [], capturedByBlack = []) {
    const key = `${capturedByWhite.join('')}|${capturedByBlack.join('')}`;
    if (key === this._lastRackKey) return;
    this._lastRackKey = key;

    while (this.capturedRackGroup.children.length > 0) {
      this.capturedRackGroup.remove(this.capturedRackGroup.children.pop());
    }

    const placeRow = (list, pieceColor, sideX) => {
      for (let i = 0; i < list.length && i < 16; i++) {
        const type = list[i];
        const mini = buildPieceMesh(type, pieceColor, this.pieceMaterials, { includeShadow: false });
        mini.scale.setScalar(0.54);
        const col = i % 2;
        const row = Math.floor(i / 2);
        const x = sideX + (col === 0 ? -0.22 : 0.22);
        const z = -3.15 + row * 0.90;
        mini.position.set(x, -0.21, z);
        mini.rotation.y = sideX < 0 ? Math.PI / 2 : -Math.PI / 2;
        this.capturedRackGroup.add(mini);
      }
    };

    // Captured Black pieces rest on White's East spoils rack; Captured White pieces rest on West rack
    placeRow(capturedByWhite, 'b', 5.18);
    placeRow(capturedByBlack, 'w', -5.18);
  }

  spawnMoveBadge(sq, kind) {
    if (!sq || !kind) return;
    this.vfx.spawnMoveBadge(squareToWorld(sq), kind);
  }

  // Full Warrior Combat Move Choreography
  animateMove(move, options = {}) {
    const {
      isCheck = false,
      isCheckmate = false,
      kingSquare = null,
      attackerSquares = [],
      onImpact = null,
    } = options;

    const speedMul = this.settings.animSpeed === 'instant' ? 0.08 : this.settings.animSpeed === 'fast' ? 0.52 : 1.0;

    const fromPos = squareToWorld(move.from);
    const toPos = squareToWorld(move.to);
    const moveDir = new THREE.Vector3().subVectors(toPos, fromPos).normalize();
    let movingMesh = this.pieceMeshes.get(move.from);

    if (!movingMesh) {
      movingMesh = buildPieceMesh(move.piece, move.color, this.pieceMaterials);
      movingMesh.position.copy(fromPos);
      this.piecesGroup.add(movingMesh);
    } else {
      this.pieceMeshes.delete(move.from);
    }

    let capturedSq = move.to;
    if (move.flags && move.flags.includes('e')) {
      capturedSq = move.to[0] + move.from[1];
    }
    const capturedMesh = this.pieceMeshes.get(capturedSq);
    const isCapture = !!(capturedMesh || move.captured);
    if (capturedMesh) {
      this.pieceMeshes.delete(capturedSq);
    }

    this.pieceMeshes.set(move.to, movingMesh);
    movingMesh.userData.square = move.to;

    const isKnight = move.piece === 'n';
    const isSliding = move.piece === 'q' || move.piece === 'r' || move.piece === 'b';
    const isCastleK = move.flags && move.flags.includes('k');
    const isCastleQ = move.flags && move.flags.includes('q');
    const isPromotion = !!move.promotion;

    // If piece was physically dragged & dropped close to target, launch from its live lifted position!
    const wasDropped = movingMesh.position.y > 0.35;
    const startPos = wasDropped ? movingMesh.position.clone() : fromPos.clone();

    const duration = (wasDropped ? 0.24 : isKnight ? 0.58 : isCapture ? 0.48 : 0.42) * speedMul;
    const arcHeight = wasDropped ? 0.45 : isKnight ? 2.25 : isCapture ? 1.3 : isSliding ? 0.42 : 0.65;
    const trailColor = move.color === 'w' ? this.theme.moveTrailWhite : this.theme.moveTrailBlack;

    // 3D MOVE-WHEEL LAUNCH CHOREOGRAPHY!
    let attachedWheel = null;
    if (this.settings.animSpeed !== 'instant') {
      // Origin spinning bearing-lock Move Wheel
      this.vfx.spawnMoveWheel(fromPos, trailColor, {
        mode: 'launch',
        dir: moveDir,
        radius: 0.54,
        duration: 0.52 * speedMul,
      });

      if (isKnight) {
        // Vertical somersault wheel halo at midpoint of Knight's leap!
        const midPos = new THREE.Vector3().addVectors(fromPos, toPos).multiplyScalar(0.5);
        this.vfx.spawnMoveWheel(midPos, trailColor, {
          mode: 'vertical',
          dir: moveDir,
          y: 1.35,
          radius: 0.68,
          duration: 0.58 * speedMul,
        });
      } else {
        // Carried horizontal spinning cyclone wheel underneath piece base during transit!
        attachedWheel = this.vfx.createAttachedWheel(trailColor, isSliding ? 0.56 : 0.46);
        attachedWheel.position.y = 0.04;
        movingMesh.add(attachedWheel);
      }

      if (isSliding) {
        this.vfx.spawnGroundWake(fromPos, toPos, trailColor);
      }
    }

    let impactDone = false;

    this.activeAnims.push({
      mesh: movingMesh,
      attachedWheel,
      pieceType: move.piece,
      pieceColor: move.color,
      from: startPos,
      to: toPos.clone(),
      startY: startPos.y,
      duration: Math.max(0.05, duration),
      elapsed: 0,
      arcHeight,
      isKnight,
      isSliding,
      moveDir: moveDir.clone(),
      trailColor,
      trailTimer: 0,
      ghostMarks: isKnight ? [0.22, 0.48, 0.74] : [],
      onMidpoint: () => {
        if (capturedMesh && !impactDone) {
          impactDone = true;
          this.piecesGroup.remove(capturedMesh);
          const capPos = squareToWorld(capturedSq);
          this.vfx.spawnPieceFinisher(move.piece, fromPos, capPos, capturedMesh.userData.color, moveDir);
          this.triggerTileWave(capPos, 0.22, 13.0);
          this.recoilTile(capturedSq, -0.18);
          this.triggerShake(0.34);
          this.triggerFovPunch(-2.4);
          if (this.settings.animSpeed === 'cinematic') {
            this.hitStopTimer = 0.042;
          }
          if (onImpact) onImpact('capture');
        }
      },
      onComplete: () => {
        if (attachedWheel) this.vfx.disposeAttachedWheel(attachedWheel);
        movingMesh.position.copy(toPos);
        movingMesh.rotation.set(0, movingMesh.userData.baseRotationY || 0, 0);
        this.recoilTile(move.to, -0.12);

        // Destination contracting Move-Wheel Lock Ring!
        if (this.settings.animSpeed !== 'instant') {
          this.vfx.spawnMoveWheel(toPos, isCapture ? this.theme.captureColor : trailColor, {
            mode: 'land',
            dir: moveDir,
            radius: 0.56,
            duration: 0.44 * speedMul,
          });
        }

        if (capturedMesh && !impactDone) {
          impactDone = true;
          this.piecesGroup.remove(capturedMesh);
          const capPos = squareToWorld(capturedSq);
          this.vfx.spawnPieceFinisher(move.piece, fromPos, capPos, capturedMesh.userData.color, moveDir);
          this.triggerTileWave(capPos, 0.22, 13.0);
          this.triggerShake(0.34);
          this.triggerFovPunch(-2.4);
          if (onImpact) onImpact('capture');
        } else {
          this.vfx.spawnShockwave(toPos, trailColor, 1.05, 0.36, 0.06);
          if (onImpact) onImpact('land');
        }

        if (isPromotion) {
          this.piecesGroup.remove(movingMesh);
          const promotedMesh = buildPieceMesh(move.promotion, move.color, this.pieceMaterials);
          promotedMesh.position.copy(toPos);
          promotedMesh.userData.square = move.to;
          promotedMesh.scale.setScalar(0.1);
          this.piecesGroup.add(promotedMesh);
          this.pieceMeshes.set(move.to, promotedMesh);

          this.vfx.spawnPromotionBeam(toPos);
          this.triggerTileWave(toPos, 0.30, 10.5);
          this.triggerShake(0.32);
          this.triggerFovPunch(-3.0);

          this.activeAnims.push({
            type: 'ascend',
            mesh: promotedMesh,
            duration: Math.max(0.15, 0.72 * speedMul),
            elapsed: 0,
            basePos: toPos.clone(),
          });
        }

        if (isCheck && kingSquare) {
          const kPos = squareToWorld(kingSquare);
          const sources = attackerSquares.length ? attackerSquares : [move.to];
          sources.forEach((attSq) => {
            this.vfx.spawnCheckLightning(squareToWorld(attSq), kPos);
          });
          this.triggerTileWave(kPos, 0.22, 14.0);
          this.triggerShake(0.26);
          this.triggerFovPunch(-1.8);
        }

        if (isCheckmate && kingSquare) {
          this.playCheckmateFinale(kingSquare);
        }
      },
    });

    // Castling Twin-Portal Energy Bridge & Vault
    if (isCastleK || isCastleQ) {
      const rank = move.color === 'w' ? '1' : '8';
      const rookFrom = (isCastleK ? 'h' : 'a') + rank;
      const rookTo = (isCastleK ? 'f' : 'd') + rank;
      const rookMesh = this.pieceMeshes.get(rookFrom);
      if (rookMesh) {
        const rFromPos = squareToWorld(rookFrom);
        const rToPos = squareToWorld(rookTo);
        this.vfx.spawnCastleBridge(fromPos, rFromPos, this.theme.promoColor);

        this.pieceMeshes.delete(rookFrom);
        this.pieceMeshes.set(rookTo, rookMesh);
        rookMesh.userData.square = rookTo;

        this.activeAnims.push({
          mesh: rookMesh,
          from: rFromPos,
          to: rToPos,
          duration: Math.max(0.08, 0.58 * speedMul),
          elapsed: 0,
          arcHeight: 1.9,
          isKnight: false,
          spinY: Math.PI * 2,
          trailColor: this.theme.promoColor,
          trailTimer: 0,
          ghostMarks: [],
          onComplete: () => {
            rookMesh.position.copy(rToPos);
            rookMesh.rotation.set(0, rookMesh.userData.baseRotationY || 0, 0);
            this.recoilTile(rookTo, -0.14);
            this.vfx.spawnShockwave(rToPos, this.theme.promoColor, 1.55, 0.48, 0.07);
          },
        });
      }
    }

    this.setLastMove(move.from, move.to);
    this.setCheckSquare(isCheck ? kingSquare : null);
  }

  playCheckmateFinale(kingSquare) {
    const kingMesh = this.pieceMeshes.get(kingSquare);
    const kPos = squareToWorld(kingSquare);
    this.vfx.spawnVictoryFireworks(kPos);
    this.triggerTileWave(kPos, 0.36, 9.0);
    this.triggerShake(0.48);
    this.triggerFovPunch(-3.5);

    if (kingMesh) {
      this.activeAnims.push({
        type: 'topple',
        mesh: kingMesh,
        duration: 1.05,
        elapsed: 0,
        onComplete: () => {
          this.vfx.spawnCaptureExplosion(kPos, kingMesh.userData.color, new THREE.Vector3(0, 0, 1));
        },
      });
    }
  }

  // ==================== OVERLAYS & TERRITORY HEATMAP ====================

  setSelectedSquare(sq, legalMoves = []) {
    this.selectedSquare = sq;
    this.legalTargets.clear();
    this.vfx.clearGroup(this.legalGroup);
    this.vfx.clearGroup(this.selectionWheelGroup);

    if (!sq) {
      this.selectedMesh.visible = false;
      return;
    }

    const pos = squareToWorld(sq);
    this.selectedMesh.position.set(pos.x, 0.016, pos.z);
    this.selectedMesh.visible = true;

    // 3D Tactical Selection Move-Wheel around the chosen warrior with directional legal bearing needles!
    const wheelCenter = new THREE.Group();
    wheelCenter.position.set(pos.x, 0.042, pos.z);

    const outerGear = new THREE.Mesh(
      new THREE.RingGeometry(0.45, 0.53, 16),
      new THREE.MeshBasicMaterial({
        color: this.theme.selectedColor,
        transparent: true,
        opacity: 0.78,
        side: THREE.DoubleSide,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      })
    );
    outerGear.rotation.x = -Math.PI / 2;
    outerGear.userData.wheelSpin = 1.4;

    const innerGear = new THREE.Mesh(
      new THREE.RingGeometry(0.31, 0.36, 8),
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0.6,
        side: THREE.DoubleSide,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      })
    );
    innerGear.rotation.x = -Math.PI / 2;
    innerGear.userData.wheelSpin = -2.2;
    wheelCenter.add(outerGear, innerGear);

    // Add directional pointer pips around the wheel aimed toward each unique legal bearing!
    const seenBearings = new Set();
    for (const mv of legalMoves) {
      const tp = squareToWorld(mv.to);
      const yaw = Math.atan2(tp.x - pos.x, tp.z - pos.z);
      const bucket = Math.round(yaw * 8);
      if (!seenBearings.has(bucket)) {
        seenBearings.add(bucket);
        const isCap = !!mv.captured || (mv.flags && mv.flags.includes('e'));
        const pip = new THREE.Mesh(
          new THREE.ConeGeometry(0.055, 0.14, 3),
          new THREE.MeshBasicMaterial({
            color: isCap ? this.theme.captureColor : this.theme.legalColor,
            transparent: true,
            opacity: 0.92,
            blending: THREE.AdditiveBlending,
            depthWrite: false,
          })
        );
        pip.rotation.x = Math.PI / 2;
        pip.position.set(Math.sin(yaw) * 0.59, 0.01, Math.cos(yaw) * 0.59);
        pip.rotation.y = yaw;
        wheelCenter.add(pip);
      }
    }
    this.selectionWheelGroup.add(wheelCenter);

    for (const mv of legalMoves) {
      this.legalTargets.set(mv.to, mv);
      const tPos = squareToWorld(mv.to);
      const isCap = !!mv.captured || (mv.flags && mv.flags.includes('e'));
      if (isCap) {
        const ring = new THREE.Mesh(
          new THREE.RingGeometry(0.36, 0.47, 8),
          new THREE.MeshBasicMaterial({
            color: this.theme.captureColor,
            transparent: true,
            opacity: 0.88,
            side: THREE.DoubleSide,
            blending: THREE.AdditiveBlending,
            depthWrite: false,
          })
        );
        ring.rotation.x = -Math.PI / 2;
        ring.rotation.z = Math.PI / 8;
        ring.position.set(tPos.x, 0.032, tPos.z);
        this.legalGroup.add(ring);
      } else {
        const diamond = new THREE.Mesh(
          new THREE.OctahedronGeometry(0.13, 0),
          new THREE.MeshBasicMaterial({
            color: this.theme.legalColor,
            transparent: true,
            opacity: 0.86,
            blending: THREE.AdditiveBlending,
            depthWrite: false,
          })
        );
        diamond.position.set(tPos.x, 0.16, tPos.z);
        diamond.userData.isLegalOrb = true;
        this.legalGroup.add(diamond);
      }
    }
  }

  setLastMove(from, to) {
    this.lastMove = from && to ? { from, to } : null;
    if (!this.lastMove) {
      this.lastMoveFromMesh.visible = false;
      this.lastMoveToMesh.visible = false;
      return;
    }
    const fp = squareToWorld(from);
    const tp = squareToWorld(to);
    this.lastMoveFromMesh.position.set(fp.x, 0.013, fp.z);
    this.lastMoveToMesh.position.set(tp.x, 0.013, tp.z);
    this.lastMoveFromMesh.visible = true;
    this.lastMoveToMesh.visible = true;
  }

  setCheckSquare(sq) {
    this.checkSquare = sq;
    if (!sq) {
      this.checkReticle.visible = false;
      this.beaconCrystalMat.emissive.setHex(
        this.activeTurn === 'w' ? this.theme.whitePieceAccent : this.theme.blackPieceAccent
      );
      return;
    }
    const pos = squareToWorld(sq);
    this.checkReticle.position.set(pos.x, 0.035, pos.z);
    this.checkReticle.visible = true;
    this.beaconCrystalMat.emissive.setHex(this.theme.checkColor);
  }

  setPremoves(queue) {
    this.premoveQueue = queue || [];
    this.vfx.clearGroup(this.premoveGroup);
    for (const pm of this.premoveQueue) {
      const fp = squareToWorld(pm.from);
      const tp = squareToWorld(pm.to);
      this.premoveGroup.add(this.vfx.createSquareRingMesh(fp, this.theme.premoveColor, 0.72));
      this.premoveGroup.add(this.vfx.createSquareRingMesh(tp, this.theme.premoveColor, 0.92));
      this.premoveGroup.add(this.vfx.createArrowMesh(fp, tp, this.theme.premoveColor, 0.75, 0.28));
    }
  }

  setThreatSquares(squares) {
    this.threatSquares = new Set(squares || []);
    this.vfx.clearGroup(this.threatGroup);
    for (const sq of this.threatSquares) {
      const pos = squareToWorld(sq);
      const ring = new THREE.Mesh(
        new THREE.RingGeometry(0.39, 0.46, 6),
        new THREE.MeshBasicMaterial({
          color: 0xff4d6d,
          transparent: true,
          opacity: 0.70,
          side: THREE.DoubleSide,
          blending: THREE.AdditiveBlending,
          depthWrite: false,
        })
      );
      ring.rotation.x = -Math.PI / 2;
      ring.position.set(pos.x, 0.026, pos.z);
      this.threatGroup.add(ring);
    }
    this.threatGroup.visible = this.settings.showThreatRadar;
  }

  // NEW QOL VISUAL: 3D Square Control Territory Heatmap
  setControlHeatmap(controlMap) {
    this.vfx.clearGroup(this.heatmapGroup);
    if (!controlMap) return;

    const geo = new THREE.PlaneGeometry(0.88, 0.88);
    geo.rotateX(-Math.PI / 2);

    for (const [sq, val] of Object.entries(controlMap)) {
      // val: 'w' (White controls), 'b' (Black controls), 'contested' (Both attack)
      let color = 0x48e5c2;
      let opacity = 0.24;
      if (val === 'w') {
        color = 0x48e5c2;
        opacity = 0.24;
      } else if (val === 'b') {
        color = 0xff4769;
        opacity = 0.24;
      } else if (val === 'contested') {
        color = 0xc77dff;
        opacity = 0.30;
      } else {
        continue;
      }
      const mesh = new THREE.Mesh(
        geo,
        new THREE.MeshBasicMaterial({
          color,
          transparent: true,
          opacity,
          blending: THREE.AdditiveBlending,
          depthWrite: false,
        })
      );
      const pos = squareToWorld(sq);
      mesh.position.set(pos.x, 0.011, pos.z);
      this.heatmapGroup.add(mesh);
    }
    this.heatmapGroup.visible = this.settings.showHeatmap;
  }

  setHintArrow(fromSq, toSq, color = 0x48e5c2) {
    if (!fromSq || !toSq) {
      this.vfx.clearHints();
      return;
    }
    this.vfx.setHintArrow(squareToWorld(fromSq), squareToWorld(toSq), color);
  }

  toggleAnnotation(fromSq, toSq, event) {
    let color = 0x48e5c2;
    if (event.shiftKey) color = 0xff3b5c;
    else if (event.altKey) color = 0x3fa9f5;
    else if (event.ctrlKey) color = 0xf7c948;

    const key = `${fromSq}_${toSq}`;
    if (this.annotations.has(key)) this.annotations.delete(key);
    else this.annotations.set(key, { from: fromSq, to: toSq, color });
    this.rebuildAnnotations();
  }

  clearAnnotations() {
    if (this.annotations.size === 0) return;
    this.annotations.clear();
    this.vfx.clearAnnotations();
  }

  rebuildAnnotations() {
    this.vfx.clearAnnotations();
    for (const ann of this.annotations.values()) {
      if (ann.from === ann.to) {
        this.vfx.annotationsGroup.add(this.vfx.createSquareRingMesh(squareToWorld(ann.from), ann.color, 0.92));
      } else {
        this.vfx.annotationsGroup.add(
          this.vfx.createArrowMesh(squareToWorld(ann.from), squareToWorld(ann.to), ann.color, 0.88, 0.25)
        );
      }
    }
  }

  // ==================== RAYCASTING & INPUT ====================

  getBoardHit(clientX, clientY) {
    const rect = this.renderer.domElement.getBoundingClientRect();
    this.pointer.x = ((clientX - rect.left) / rect.width) * 2 - 1;
    this.pointer.y = -((clientY - rect.top) / rect.height) * 2 + 1;
    this.raycaster.setFromCamera(this.pointer, this.camera);

    if (this.piecesGroup.visible) {
      const pieceHits = this.raycaster.intersectObjects(this.piecesGroup.children, true);
      if (pieceHits.length > 0) {
        let obj = pieceHits[0].object;
        while (obj.parent && obj.parent !== this.piecesGroup) obj = obj.parent;
        if (obj.userData && obj.userData.square) {
          return { square: obj.userData.square, point: pieceHits[0].point };
        }
      }
    }

    const hitPoint = new THREE.Vector3();
    if (this.raycaster.ray.intersectPlane(this.boardPlane, hitPoint)) {
      const sq = worldToSquare(hitPoint);
      if (sq) return { square: sq, point: hitPoint };
    }
    return null;
  }

  getBoardPlaneHit(clientX, clientY, planeY = 0) {
    const rect = this.renderer.domElement.getBoundingClientRect();
    this.pointer.x = ((clientX - rect.left) / rect.width) * 2 - 1;
    this.pointer.y = -((clientY - rect.top) / rect.height) * 2 + 1;
    this.raycaster.setFromCamera(this.pointer, this.camera);

    _scratchPlane.constant = -planeY;
    if (this.raycaster.ray.intersectPlane(_scratchPlane, _scratchHit)) {
      return { square: worldToSquare(_scratchHit), point: _scratchHit.clone() };
    }
    return null;
  }

  initEvents() {
    const dom = this.renderer.domElement;
    dom.addEventListener('contextmenu', (e) => e.preventDefault());

    document.addEventListener('visibilitychange', () => {
      this.paused = document.hidden;
      if (!this.paused) this.clock.getDelta();
    });

    // CAPTURE PHASE pointerdown intercepts piece pickup BEFORE OrbitControls ever sees the event!
    dom.addEventListener('pointerdown', (e) => {
      const hit = this.getBoardHit(e.clientX, e.clientY);

      if (e.button === 2) {
        this.rightDragStart = hit ? hit.square : null;
        return;
      }
      if (e.button !== 0) return;

      this.clearAnnotations();

      if (!hit) {
        this.controls.enabled = true;
        return;
      }

      const sq = hit.square;
      const mesh = this.pieceMeshes.get(sq);
      const canDrag = mesh && this.cb.canInteractPiece && this.cb.canInteractPiece(sq);

      if (canDrag) {
        // Block OrbitControls completely so picking up & dragging a piece never orbits the camera!
        e.stopImmediatePropagation();
        this.controls.enabled = false;
        this.dragState = {
          sq,
          mesh,
          startX: e.clientX,
          startY: e.clientY,
          isTouch: e.pointerType === 'touch',
          dragging: false,
          origPos: squareToWorld(sq),
          targetPos: squareToWorld(sq),
          hoverSq: sq,
          velX: 0,
          velZ: 0,
        };
        if (this.cb.onSquareSelect) this.cb.onSquareSelect(sq);
        dom.style.cursor = 'grabbing';
      } else {
        if (this.selectedSquare && this.cb.onSquareClick) {
          e.stopImmediatePropagation();
          this.cb.onSquareClick(sq);
        } else {
          this.controls.enabled = true;
          this._orbitClickStart = { x: e.clientX, y: e.clientY, sq };
        }
      }
    }, { capture: true });

    window.addEventListener('pointermove', (e) => {
      if (this.dragState) {
        const dx = e.clientX - this.dragState.startX;
        const dy = e.clientY - this.dragState.startY;
        if (!this.dragState.dragging && Math.hypot(dx, dy) > 5) {
          this.dragState.dragging = true;
        }
        if (this.dragState.dragging) {
          // On touchscreen, offset vertical ray slightly above fingertip so thumb never hides the piece or target square!
          const aimY = this.dragState.isTouch ? e.clientY - 46 : e.clientY;
          const liftY = this.dragState.isTouch ? 1.15 : 0.92;
          const hit = this.getBoardPlaneHit(e.clientX, aimY, liftY);
          const groundHit = this.getBoardPlaneHit(e.clientX, aimY, 0);
          if (hit) {
            const tx = THREE.MathUtils.clamp(hit.point.x, -4.35, 4.35);
            const tz = THREE.MathUtils.clamp(hit.point.z, -4.35, 4.35);
            this.dragState.velX = tx - this.dragState.targetPos.x;
            this.dragState.velZ = tz - this.dragState.targetPos.z;
            this.dragState.targetPos.set(tx, liftY, tz);
          }

          const dropSq = groundHit?.square || hit?.square || null;
          this.dragState.hoverSq = dropSq;
          this.hoveredSquare = dropSq;

          if (dropSq) {
            const dp = squareToWorld(dropSq);
            this.dropBeacon.position.set(dp.x, 0, dp.z);
            this.dropBeacon.visible = true;
            const legalMv = this.legalTargets.get(dropSq);
            const isCap = legalMv && (legalMv.captured || (legalMv.flags && legalMv.flags.includes('e')));
            const col = isCap ? this.theme.captureColor : legalMv ? this.theme.legalColor : 0x8a95ab;
            this.dropRingMat.color.setHex(col);
            this.dropBeamMat.color.setHex(col);
            this.dropBeamMat.opacity = legalMv ? 0.28 : 0.08;
          } else {
            this.dropBeacon.visible = false;
          }
        }
        return;
      }

      const hit = this.getBoardHit(e.clientX, e.clientY);
      this.hoveredSquare = hit ? hit.square : null;

      if (this.hoveredSquare) {
        const hp = squareToWorld(this.hoveredSquare);
        this.hoverMesh.position.set(hp.x, 0.022, hp.z);
        this.hoverMesh.visible = true;
        const canPick = this.pieceMeshes.has(this.hoveredSquare) && this.cb.canInteractPiece?.(this.hoveredSquare);
        dom.style.cursor = canPick ? 'grab' : 'default';
      } else {
        this.hoverMesh.visible = false;
        dom.style.cursor = 'grab';
      }
    });

    window.addEventListener('pointerup', (e) => {
      if (e.button === 2 && this.rightDragStart) {
        const hit = this.getBoardHit(e.clientX, e.clientY);
        if (hit && hit.square) {
          this.toggleAnnotation(this.rightDragStart, hit.square, e);
        }
        this.rightDragStart = null;
        return;
      }

      if (this.dragState) {
        const { sq, mesh, dragging, origPos, hoverSq, isTouch } = this.dragState;
        this.dragState = null;
        this.dropBeacon.visible = false;
        this.controls.enabled = true;
        dom.style.cursor = 'grab';

        if (dragging) {
          const aimY = (isTouch || e.pointerType === 'touch') ? e.clientY - 46 : e.clientY;
          const groundHit = this.getBoardPlaneHit(e.clientX, aimY, 0);
          const targetSq = groundHit?.square || hoverSq;
          if (targetSq && targetSq !== sq && this.cb.onPieceDrop) {
            const accepted = this.cb.onPieceDrop(sq, targetSq);
            if (!accepted) {
              // Smooth spring return back to origin square
              this.activeAnims.push({
                type: 'return',
                mesh,
                from: mesh.position.clone(),
                to: origPos.clone(),
                duration: 0.22,
                elapsed: 0,
              });
            }
          } else {
            this.activeAnims.push({
              type: 'return',
              mesh,
              from: mesh.position.clone(),
              to: origPos.clone(),
              duration: 0.22,
              elapsed: 0,
            });
          }
        }
      } else if (this._orbitClickStart) {
        const dist = Math.hypot(e.clientX - this._orbitClickStart.x, e.clientY - this._orbitClickStart.y);
        const sq = this._orbitClickStart.sq;
        this._orbitClickStart = null;
        if (dist < 6 && sq && this.cb.onSquareClick) {
          this.cb.onSquareClick(sq);
        }
      }
    });

    window.addEventListener('pointercancel', () => {
      if (this.dragState) {
        const { mesh, origPos } = this.dragState;
        this.dragState = null;
        this.dropBeacon.visible = false;
        this.controls.enabled = true;
        dom.style.cursor = 'grab';
        this.activeAnims.push({
          type: 'return',
          mesh,
          from: mesh.position.clone(),
          to: origPos.clone(),
          duration: 0.2,
          elapsed: 0,
        });
      }
      this._orbitClickStart = null;
      this.rightDragStart = null;
    });

    window.addEventListener('resize', () => this.resize());
  }

  resize() {
    const w = this.container.clientWidth || window.innerWidth;
    const h = this.container.clientHeight || window.innerHeight;
    const dpr = this.renderer.getPixelRatio();
    const aspect = w / h;
    this.camera.aspect = aspect;
    this.camera.updateProjectionMatrix();
    this.renderer.setSize(w, h);
    this.composer.setPixelRatio(dpr);
    this.composer.setSize(w, h);
    const bloomRes = this.thermalScale < 0.95 ? 0.35 : 0.5;
    this.bloomPass.setSize(Math.max(1, Math.floor(w * bloomRes)), Math.max(1, Math.floor(h * bloomRes)));
    if (this.sharpenPass) {
      this.sharpenPass.uniforms.uResolution.value.set(w * dpr, h * dpr);
    }
    if (this.pixelPass) {
      this.pixelPass.uniforms.uResolution.value.set(w * dpr, h * dpr);
    }
    // Re-frame camera cleanly when rotating phone between Portrait and Landscape!
    const isPortraitNow = aspect < 0.95;
    if (isPortraitNow !== this.lastAspectPortrait) {
      this.lastAspectPortrait = isPortraitNow;
      this.setCameraPreset(this.cameraPreset, false);
    }
  }

  // ==================== MAIN ANIMATION LOOP ====================

  animate() {
    requestAnimationFrame(this.animate);
    if (this.paused) return;

    const rawDt = Math.min(0.05, this.clock.getDelta());

    // FPS telemetry tracker + Mobile Adaptive Thermal Resolution Governor
    this.fpsFrames++;
    this.fpsAccum += rawDt;
    if (this.fpsAccum >= 0.5) {
      this.currentFps = Math.round(this.fpsFrames / this.fpsAccum);
      this.fpsFrames = 0;
      this.fpsAccum = 0;
      if (this.cb.onFpsUpdate) this.cb.onFpsUpdate(this.currentFps);

      // Keep sustained 60-120Hz fluidity if a phone ever warms up during long matches
      if (this.isMobile && this.settings.quality !== 'performance') {
        if (this.currentFps < 45) {
          this.lowFpsStreak++;
          this.highFpsStreak = 0;
          if (this.lowFpsStreak >= 5 && this.thermalScale > 0.78) {
            this.thermalScale = Math.max(0.75, this.thermalScale - 0.12);
            this.lowFpsStreak = 0;
            this.updateSettings({});
          }
        } else if (this.currentFps >= 58 && this.thermalScale < 1.0) {
          this.highFpsStreak++;
          this.lowFpsStreak = 0;
          if (this.highFpsStreak >= 10) {
            this.thermalScale = Math.min(1.0, this.thermalScale + 0.12);
            this.highFpsStreak = 0;
            this.updateSettings({});
          }
        } else {
          this.lowFpsStreak = 0;
        }
      }
    }

    // Crisp micro hit-stop freeze on heavy warrior capture impact
    if (this.hitStopTimer > 0) {
      this.hitStopTimer -= rawDt;
      if (this.useComposer) this.composer.render();
      else this.renderer.render(this.scene, this.camera);
      return;
    }

    const dt = rawDt;
    this.elapsed += dt;
    const damp = 1 - Math.exp(-14 * dt);

    // Rotate cosmic backdrop, astrolabe rings & corner obelisk crystals
    if (this.starfield) this.starfield.rotation.y += dt * 0.011;
    if (this.ringsGroup.visible) {
      for (const ring of this.astrolabeRings) ring.rotation.z += ring.userData.rotSpeed * dt;
    }
    for (let i = 0; i < this.cornerCrystals.length; i++) {
      const c = this.cornerCrystals[i];
      c.rotation.y += dt * (this.checkSquare ? 3.8 : 1.15);
      c.position.y = 0.44 + Math.sin(this.elapsed * 2.2 + i * 1.57) * 0.045;
    }

    // Float outer diorama sanctuary monoliths & spin their rune capstones
    for (let i = 0; i < this.dioramaPillars.length; i++) {
      const p = this.dioramaPillars[i];
      p.position.y = p.userData.baseY + Math.sin(this.elapsed * 0.65 + p.userData.phase) * 0.24;
      if (p.userData.rune) p.userData.rune.rotation.y += dt * 0.9;
    }

    // Smooth cloth wind wave throttled cleanly to ~60Hz (saves CPU on 120Hz Snapdragon displays!)
    this.bannerAccum += dt;
    if (this.bannerAccum >= 0.016) {
      this.bannerAccum = 0;
      for (let bi = 0; bi < this.bannerCloths.length; bi++) {
        const b = this.bannerCloths[bi];
        const posAttr = b.mesh.geometry.attributes.position;
        for (let vi = 0; vi < posAttr.count; vi++) {
          const vx = posAttr.getX(vi);
          const vy = posAttr.getY(vi);
          const hang = Math.max(0, (0.59 - vy) / 1.18);
          const wave = Math.sin(this.elapsed * 3.4 + vy * 5.2 + vx * 3.0 + b.phase) * 0.095 * hang;
          posAttr.setZ(vi, wave);
        }
        posAttr.needsUpdate = true;
      }
    }

    // Warm living torchlight & essence brazier flicker in Songs of Conquest realm
    if (this.theme.torchFlicker) {
      const flick1 = 1 + Math.sin(this.elapsed * 7.3) * 0.09 + Math.sin(this.elapsed * 17.1) * 0.045;
      const flick2 = 1 + Math.cos(this.elapsed * 6.1) * 0.08 + Math.sin(this.elapsed * 13.7) * 0.04;
      this.rimLight1.intensity = this.theme.rimLight1Intensity * flick1;
      this.rimLight2.intensity = this.theme.rimLight2Intensity * flick2;
    }

    // Float ambient motes
    if (this.ambientMotes) {
      const posAttr = this.ambientMotes.geometry.attributes.position;
      for (let i = 0; i < this.moteMeta.length; i++) {
        const m = this.moteMeta[i];
        m.angle += m.speed * dt;
        posAttr.setXYZ(
          i,
          Math.cos(m.angle) * m.radius,
          m.yBase + Math.sin(this.elapsed * 0.9 + m.phase) * 0.42,
          Math.sin(m.angle) * m.radius
        );
      }
      posAttr.needsUpdate = true;
    }

    // Update Living Tile Kinetic Waves & Spring Recoil
    for (let i = this.tileWaves.length - 1; i >= 0; i--) {
      const w = this.tileWaves[i];
      w.radius += w.speed * dt;
      if (w.radius > w.maxRadius) this.tileWaves.splice(i, 1);
    }

    for (let i = 0; i < this.tileMeta.length; i++) {
      const t = this.tileMeta[i];
      let waveY = 0;
      for (let wi = 0; wi < this.tileWaves.length; wi++) {
        const w = this.tileWaves[wi];
        const dist = Math.hypot(t.x - w.origin.x, t.z - w.origin.z);
        const delta = Math.abs(dist - w.radius);
        if (delta < 1.35) {
          const factor = Math.cos((delta / 1.35) * (Math.PI / 2));
          const decay = Math.max(0, 1 - w.radius / w.maxRadius);
          waveY += factor * factor * w.amplitude * decay;
        }
      }
      // Spring damper for landing tile recoil
      const springForce = -t.offsetY * 95 - t.velY * 14;
      t.velY += springForce * dt;
      t.offsetY += t.velY * dt;
      if (Math.abs(t.offsetY) < 0.0005 && Math.abs(t.velY) < 0.001) {
        t.offsetY = 0;
        t.velY = 0;
      }
      t.mesh.position.y = t.baseY + t.offsetY + waveY;
    }

    // Piece hover levitation & legal diamond spin
    for (const [sq, mesh] of this.pieceMeshes.entries()) {
      const isAnimating = this.activeAnims.some((a) => a.mesh === mesh);
      const isDragging = this.dragState && this.dragState.mesh === mesh && this.dragState.dragging;
      if (!isAnimating && !isDragging) {
        const tile = this.tiles.get(sq);
        const tileLift = tile ? tile.position.y - tile.userData.baseY : 0;
        let targetY = tileLift;
        if (sq === this.selectedSquare) {
          targetY += 0.25 + Math.sin(this.elapsed * 5.2) * 0.045;
        } else if (sq === this.hoveredSquare) {
          targetY += 0.10;
        }
        mesh.position.y += (targetY - mesh.position.y) * damp;
      }
    }

    // Smooth lifted drag physics + hero velocity tilt!
    if (this.dragState && this.dragState.dragging) {
      const dragDamp = 1 - Math.exp(-24 * dt);
      this.dragState.mesh.position.lerp(this.dragState.targetPos, dragDamp);
      const tiltX = THREE.MathUtils.clamp(this.dragState.velZ * 0.9, -0.32, 0.32);
      const tiltZ = THREE.MathUtils.clamp(-this.dragState.velX * 0.9, -0.32, 0.32);
      this.dragState.mesh.rotation.x += (tiltX - this.dragState.mesh.rotation.x) * dragDamp;
      this.dragState.mesh.rotation.z += (tiltZ - this.dragState.mesh.rotation.z) * dragDamp;
      this.dragState.velX *= Math.exp(-12 * dt);
      this.dragState.velZ *= Math.exp(-12 * dt);
    }

    // Rotate 3D Selection Move-Wheel rings smoothly
    this.selectionWheelGroup.traverse((child) => {
      if (child.userData && child.userData.wheelSpin) {
        child.rotation.z += child.userData.wheelSpin * dt;
      }
    });

    if (this.dropBeacon.visible) {
      this.dropBeacon.rotation.y += dt * 2.4;
    }

    if (this.checkReticle.visible) {
      const s = 1.0 + Math.sin(this.elapsed * 8.5) * 0.08;
      this.checkReticle.scale.set(s, 1, s);
      this.checkRingOuter.rotation.z += dt * 1.6;
      this.checkRingInner.rotation.z -= dt * 2.8;
    }
    for (const child of this.legalGroup.children) {
      if (child.userData.isLegalOrb) {
        child.position.y = 0.16 + Math.sin(this.elapsed * 4.5 + child.position.x) * 0.04;
        child.rotation.y += dt * 2.4;
      }
    }

    // Active Piece Animations
    for (let i = this.activeAnims.length - 1; i >= 0; i--) {
      const a = this.activeAnims[i];

      if (a.type === 'spawn') {
        if (a.delay > 0) {
          a.delay -= dt;
          continue;
        }
        a.elapsed += dt;
        const t = Math.min(1, a.elapsed / a.duration);
        const ease = 1 - Math.pow(1 - t, 3);
        a.mesh.position.y = (1 - ease) * 4.2;
        a.mesh.scale.setScalar(0.15 + ease * 0.85);
        if (t >= 1) {
          a.mesh.position.copy(a.targetPos);
          a.mesh.scale.setScalar(1);
          this.recoilTile(a.sq, -0.09);
          this.activeAnims.splice(i, 1);
        }
        continue;
      }

      a.elapsed += dt;
      const t = Math.min(1, a.elapsed / a.duration);

      if (a.type === 'ascend') {
        const ease = 1 - Math.pow(1 - t, 3);
        a.mesh.scale.setScalar(0.15 + ease * 0.85);
        a.mesh.position.y = Math.sin(t * Math.PI) * 1.2;
        a.mesh.rotation.y = (a.mesh.userData.baseRotationY || 0) + (1 - ease) * Math.PI * 4;
        if (t >= 1) {
          a.mesh.scale.setScalar(1);
          a.mesh.position.copy(a.basePos);
          a.mesh.rotation.y = a.mesh.userData.baseRotationY || 0;
          this.activeAnims.splice(i, 1);
        }
        continue;
      }

      if (a.type === 'topple') {
        const ease = t * t;
        a.mesh.rotation.x = ease * (Math.PI / 2 - 0.1);
        a.mesh.position.y = Math.sin(t * Math.PI) * 0.18;
        if (t >= 1) {
          if (a.onComplete) a.onComplete();
          this.activeAnims.splice(i, 1);
        }
        continue;
      }

      if (a.type === 'return') {
        const ease = 1 - Math.pow(1 - t, 3);
        a.mesh.position.lerpVectors(a.from, a.to, ease);
        a.mesh.rotation.x *= (1 - ease);
        a.mesh.rotation.z *= (1 - ease);
        if (t >= 1) {
          a.mesh.position.copy(a.to);
          a.mesh.rotation.set(0, a.mesh.userData.baseRotationY || 0, 0);
          this.activeAnims.splice(i, 1);
        }
        continue;
      }

      // 3D Move-Wheel Kinetic Trajectory (Knight barrel-wheel flip, Cyclone Wheel glide, Pawn crest charge!)
      const ease = t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
      a.mesh.position.lerpVectors(a.from, a.to, ease);
      const baseLift = (a.startY || 0) * (1 - ease);
      a.mesh.position.y = baseLift + Math.sin(t * Math.PI) * a.arcHeight;

      if (a.attachedWheel) {
        a.attachedWheel.rotation.y += dt * 13.5;
      }

      const dir = a.moveDir || _scratchDir.subVectors(a.to, a.from).normalize();
      if (a.isKnight) {
        // Dramatic full vertical barrel-wheel somersault along travel direction!
        const flipAngle = ease * Math.PI * 2;
        a.mesh.rotation.x = dir.z * flipAngle;
        a.mesh.rotation.z = -dir.x * flipAngle;
        a.mesh.rotation.y = (a.mesh.userData.baseRotationY || 0) + Math.sin(t * Math.PI) * 0.45;
        while (a.ghostMarks.length > 0 && t >= a.ghostMarks[0]) {
          a.ghostMarks.shift();
          this.vfx.spawnGhostAfterimage(a.pieceType, a.pieceColor, a.mesh.position, a.mesh.rotation, a.trailColor);
        }
      } else if (a.spinY) {
        a.mesh.rotation.y = (a.mesh.userData.baseRotationY || 0) + ease * a.spinY;
        const lean = Math.sin(t * Math.PI) * 0.24;
        a.mesh.rotation.x = dir.z * lean;
        a.mesh.rotation.z = -dir.x * lean;
      } else {
        // Smooth wheel-banked heroic lunge + full 360° cyclone spin on sliding pieces!
        const lean = Math.sin(t * Math.PI) * (a.isSliding ? 0.28 : 0.24);
        a.mesh.rotation.x = dir.z * lean;
        a.mesh.rotation.z = -dir.x * lean;
        if (a.isSliding) {
          a.mesh.rotation.y = (a.mesh.userData.baseRotationY || 0) + ease * Math.PI * 2;
        }
      }

      a.trailTimer += dt;
      if (a.trailTimer >= 0.018 && this.settings.animSpeed !== 'instant') {
        a.trailTimer = 0;
        this.vfx.spawnTrailSpark(a.mesh.position, a.trailColor);
      }

      if (t >= 0.72 && a.onMidpoint) {
        a.onMidpoint();
        a.onMidpoint = null;
      }

      if (t >= 1) {
        if (a.onComplete) a.onComplete();
        this.activeAnims.splice(i, 1);
      }
    }

    // Smooth camera transition + Dynamic FOV impact punch recovery
    if (this.camTransition) {
      this.camTransition.t += dt / this.camTransition.duration;
      const t = Math.min(1, this.camTransition.t);
      const ease = 1 - Math.pow(1 - t, 3);
      this.camera.position.lerpVectors(this.camTransition.startPos, this.camTransition.endPos, ease);
      this.controls.target.lerpVectors(this.camTransition.startTarget, this.camTransition.endTarget, ease);
      this.baseFov = THREE.MathUtils.lerp(this.camTransition.startFov, this.camTransition.endFov, ease);
      if (t >= 1) this.camTransition = null;
    }

    if (Math.abs(this.fovPunch) > 0.02 || Math.abs(this.camera.fov - this.baseFov) > 0.02) {
      this.fovPunch *= Math.exp(-9 * dt);
      this.camera.fov = this.baseFov + this.fovPunch;
      this.camera.updateProjectionMatrix();
    }

    this.controls.update();

    if (this.shakeIntensity > 0.004) {
      this.camera.position.x += (Math.random() - 0.5) * this.shakeIntensity;
      this.camera.position.y += (Math.random() - 0.5) * this.shakeIntensity;
      this.shakeIntensity *= Math.exp(-10 * dt);
    } else {
      this.shakeIntensity = 0;
    }

    this.vfx.update(dt);
    if (this.useComposer) {
      try {
        this.composer.render();
      } catch {
        this.useComposer = false;
        this.renderer.render(this.scene, this.camera);
      }
    } else {
      this.renderer.render(this.scene, this.camera);
    }
  }
}
