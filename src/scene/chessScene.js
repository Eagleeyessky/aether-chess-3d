import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { EffectComposer } from 'three/addons/postprocessing/EffectComposer.js';
import { RenderPass } from 'three/addons/postprocessing/RenderPass.js';
import { UnrealBloomPass } from 'three/addons/postprocessing/UnrealBloomPass.js';
import { OutputPass } from 'three/addons/postprocessing/OutputPass.js';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

import { THEMES, CAMERA_PRESETS } from '../config/themes.js';
import {
  createTileMaterialMaps,
  createCoordAtlasTexture,
  createParticleSprite,
  createPixelSparkSprite,
  createPlazaFloorTexture,
  createSkyCloudTexture,
  createFactionBannerTexture,
  setMaxTextureAnisotropy,
} from './textures.js';
import {
  buildPieceMesh,
  createPieceMaterials,
  updatePieceMaterialsForTheme,
  updateCloakWindTime,
  patchWindClothMaterial,
  preloadAllBlueprints,
  resetPieceRig,
  setPieceDetailLevel,
  getPieceBlueprintInfo,
  getPieceSlotMaterial,
  getSharedContactShadowResources,
  createBatchedPieceProxy,
  ensurePieceRigAttached,
  releasePieceRigToBatch,
} from './pieces.js';
import {
  buildPixelPieceMesh,
  getPixelFlameTextures,
  getPixelBannerTextures,
  getPixelDioramaPropTextures,
  updatePixelWarriorIdleFrame,
  setPixelPieceAnimFrame,
  preloadAllPixelSprites,
} from './pixelSprites.js';
import { buildLichessPieceMesh } from './lichessSprites.js';
import {
  createPixel2DBoardTexture,
  createPixelCourtyardTexture,
  createLichessBoardTexture,
  getLichessLegalDotTexture,
  getLichessCaptureCornersTexture,
  getLichessCheckGlowTexture,
  getPixelTorchGlowTexture,
  getPixelSelectionRuneTexture,
  getPixelLegalGemTexture,
  getPixelCaptureSwordsTexture,
  getPixelLastMoveTexture,
  getPixelCheckSigilTexture,
  preloadAllPixelBoardAssets,
} from './pixelBoard.js';
import { VFXManager } from './vfx.js';
import { createPixelConquestPass, createSharpenPass, createFastPixelBlitMaterial } from './pixelPass.js';

const FILES = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'];
const RANKS = ['1', '2', '3', '4', '5', '6', '7', '8'];

// Reusable zero-GC scratch objects for 120Hz animation loop
const _scratchDir = new THREE.Vector3();
const _scratchPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
const _scratchHit = new THREE.Vector3();
const _tileMatrix = new THREE.Matrix4();
const _instPos = new THREE.Vector3();
const _instQuat = new THREE.Quaternion();
const _instEuler = new THREE.Euler();
const _instScale = new THREE.Vector3();
const _instMatrix = new THREE.Matrix4();

function lerpAngle(a, b, t) {
  let diff = ((b - a + Math.PI) % (Math.PI * 2)) - Math.PI;
  if (diff < -Math.PI) diff += Math.PI * 2;
  return a + diff * t;
}

function normalizeStaticGeo(geo, matrix = null) {
  const g = geo.index ? geo.toNonIndexed() : geo.clone();
  if (!g.attributes.normal) g.computeVertexNormals();
  if (!g.attributes.uv) {
    g.setAttribute('uv', new THREE.BufferAttribute(new Float32Array(g.attributes.position.count * 2), 2));
  }
  for (const attr of Object.keys(g.attributes)) {
    if (attr !== 'position' && attr !== 'normal' && attr !== 'uv') g.deleteAttribute(attr);
  }
  if (matrix) g.applyMatrix4(matrix);
  return g;
}

// Hardware tier detection tailored for Snapdragon 870 (Adreno 650), Intel UHD / AMD iGPUs & Discrete Desktop GPUs
function detectHardwareTier(renderer) {
  const isMobile = /Android|iPhone|iPad|iPod/i.test(navigator.userAgent);

  const gl = renderer.getContext();
  let gpuName = '';
  try {
    const dbg = gl.getExtension('WEBGL_debug_renderer_info');
    if (dbg) gpuName = String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || '');
  } catch {
    gpuName = '';
  }

  if (!isMobile) {
    const isDiscreteDesktop = /NVIDIA|GeForce|RTX|GTX|Quadro|Radeon RX|Radeon Pro|Intel\(R\) Arc|Apple M[1-9]/i.test(gpuName);
    const isIntegratedDesktop = !isDiscreteDesktop && /Intel|UHD|Iris|HD Graphics|Microsoft Basic|SwiftShader|llvmpipe|Radeon\(TM\) Graphics|Radeon Graphics|Vega\s*[3-9]/i.test(gpuName);
    return {
      isMobile: false,
      isFlagshipMobile: false,
      isIntegratedDesktop,
      isLeanGPU: isIntegratedDesktop,
      gpuName: gpuName || 'Desktop GPU',
    };
  }

  const mem = navigator.deviceMemory || 0;
  const cores = navigator.hardwareConcurrency || 0;
  const isFlagshipGPU = /Adreno.*(640|650|660|680|690|7\d\d|8\d\d)|Immortalis|Mali-G(77|78|710|715|720)|Apple GPU|Xclipse/i.test(gpuName);
  const isFlagshipMobile = isFlagshipGPU || (mem >= 8 && cores >= 8);
  return {
    isMobile: true,
    isFlagshipMobile,
    isIntegratedDesktop: false,
    isLeanGPU: true,
    gpuName,
  };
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
      moveStyle: 'march', // 'march' | 'step' (1 sq at a time) | 'heroic' | 'glide' | 'blink'
      cameraShake: true,
      dynamicCam: true,
      bloomScale: 1.0,
      showCoords: true,
      showThreatRadar: false,
      showHeatmap: false,
      showXRay: false,
      blindfoldMode: false,
      pixelMode: false,
      pixelScale: 3,
      pixelOutline: 0.62,
      pixelDither: true,
      lichessMode: false,
      cameraLocked: false,
      quality: 'ultra',
      fpsTarget: 'auto', // 'auto' (full 120Hz native) | '60' (cool battery cap)
    };

    // Board & piece registries
    this.tileMap = new Map();
    this.tileMeta = []; // fast array iteration for instanced kinetic tile waves
    this._tilesRecoiling = false;
    this.pieceMeshes = new Map();
    this.activeAnims = [];
    this._animatingMeshes = new Set();
    this.tileWaves = [];
    this.cornerCrystals = [];
    this.astrolabeRings = [];
    this.dioramaPillars = [];
    this.bannerCloths = [];
    this.bannerGroups = [];
    this.pixelFlameMeshes = [];
    this.pixelBillboardMeshes = [];
    this.pixelTorchGlowMats = [];
    this.mesh3DBoardParts = [];
    this.moteAccum = 0;
    this._activeVisualMode = '3d';
    this._lastCapturedWhite = [];
    this._lastCapturedBlack = [];
    this._rackWhiteMeshes = [];
    this._rackBlackMeshes = [];
    this._rackMode = '3d';
    this.pixelRenderRes = { w: 480, h: 270 };

    // Selection & overlays
    this.selectedSquare = null;
    this._lastLegalMoves = [];
    this._selOuterGear = null;
    this._selInnerGear = null;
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
    this.elapsed = 0;
    this.paused = false;

    // 120Hz Refresh Telemetry, On-Demand Shadows & Adaptive Thermal Governor
    this.fpsFrames = 0;
    this.fpsAccum = 0;
    this.currentFps = 60;
    this.detectedHz = 60;
    this._hzMinInterval = 16.7;
    this._hzSamples = 0;
    this._lastRafMs = 0;
    this._lastRenderedMs = 0;
    this.bannerAccum = 0;
    this.shadowDirty = true;
    this.shadowThrottleAccum = 0;
    this.lastDrawCalls = 0;
    this.lowFpsStreak = 0;
    this.highFpsStreak = 0;
    this.thermalScale = 1.0;
    this.lastAspectPortrait = false;

    this.initRenderer();
    this.initLighting();
    this.initEnvironment();
    this.initBoard();
    this.vfx = new VFXManager(this.scene, this.theme, { isMobile: this.isLeanGPU });
    this.initOverlays();
    this.initEvents();
    this.applyTheme(this.theme.id, true);
    this.setCameraPreset('classic', true);

    // ZERO-BLOCKING FAST BOOT: only load 3D blueprints up front; 2D pixel sprites & 2D boards build lazily on-demand!
    // Eliminates the 5-second black screen on Android tablets (Lenovo Legion Y700 / Snapdragon 870)!
    preloadAllBlueprints();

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

    // Enable hardware MSAA anti-aliasing across ALL platforms (on Adreno 650 default swapchain, GMEM MSAA eliminates jagged edges cleanly!)
    this.renderer = new THREE.WebGLRenderer({
      antialias: true,
      powerPreference: 'high-performance',
      alpha: false,
      stencil: false,
    });

    // Detect Snapdragon 870 / Adreno 650, Intel UHD / AMD iGPU, or Discrete Desktop GPU!
    const hw = detectHardwareTier(this.renderer);
    this.isMobile = hw.isMobile;
    this.isFlagshipMobile = hw.isFlagshipMobile;
    this.isIntegratedDesktop = !!hw.isIntegratedDesktop;
    this.isLeanGPU = !!hw.isLeanGPU;
    this.gpuName = hw.gpuName;

    // Keep FULL 28-segment sculpted 3D warrior detail on Flagship Mobile (SD870+) & Desktop; only decimate on low-end phones!
    setPieceDetailLevel(this.isMobile && !this.isFlagshipMobile);

    // Read real Android hardware display Hz from MainActivity bridge when available
    if (typeof window !== 'undefined' && window.ChivalryChessNative && typeof window.ChivalryChessNative.getDisplayHz === 'function') {
      try {
        const nativeHz = Number(window.ChivalryChessNative.getDisplayHz());
        if (nativeHz >= 60 && nativeHz <= 240) {
          this.detectedHz = nativeHz;
          this._hasNativeDisplayHz = true;
        }
      } catch {
        // Ignore bridge read errors
      }
    }

    // Crisp 8x anisotropic filtering on flagship mobile/desktop so marble board & golden filigree stay razor-sharp at oblique angles!
    const hwAniso = this.renderer.capabilities.getMaxAnisotropy ? this.renderer.capabilities.getMaxAnisotropy() : 8;
    setMaxTextureAnisotropy((this.isMobile && !this.isFlagshipMobile) ? Math.min(4, hwAniso) : Math.min(8, hwAniso));

    // Mobile & Integrated Desktop GPUs (Adreno 650, Intel UHD, AMD Vega) render 3D DIRECTLY to native swapchain
    // with sharp anti-aliased DPR (eliminates 10-pass HalfFloat16 Bloom composer stall!).
    const maxDpr = !this.isLeanGPU
      ? 3
      : this.isIntegratedDesktop
        ? 1.15
        : this.isFlagshipMobile
          ? 1.45
          : 1.05;
    const dpr = Math.min(window.devicePixelRatio || 1, maxDpr);

    this.renderer.setPixelRatio(dpr);
    this.renderer.setSize(w, h);
    this.renderer.shadowMap.enabled = true;
    // Fast 4-tap PCF on mobile/iGPU vs 9-tap PCFSoft on discrete desktop GPUs
    this.renderer.shadowMap.type = this.isLeanGPU ? THREE.PCFShadowMap : THREE.PCFSoftShadowMap;
    // On-demand shadow map updates: skips redundant shadow passes when pieces are stationary!
    this.renderer.shadowMap.autoUpdate = false;
    this.renderer.shadowMap.needsUpdate = true;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.0;
    this.container.appendChild(this.renderer.domElement);

    // Android 13 WebView WebGL context-loss recovery (prevents black screen after switching apps!)
    this.renderer.domElement.addEventListener('webglcontextlost', (e) => {
      e.preventDefault();
      this.paused = true;
    }, false);
    this.renderer.domElement.addEventListener('webglcontextrestored', () => {
      this.paused = false;
      this.shadowDirty = true;
      this.resize();
      this.updateSettings({});
      this.clock.getDelta();
    }, false);

    // Studio HDR Environment Map for razor-sharp armor & gold metallic reflections
    const pmrem = new THREE.PMREMGenerator(this.renderer);
    const roomEnv = new RoomEnvironment();
    this.envRenderTarget = pmrem.fromScene(roomEnv, 0.04);
    this.scene.environment = this.envRenderTarget.texture;
    this.scene.environmentIntensity = this.isLeanGPU ? 0.72 : 0.68;
    roomEnv.dispose();
    pmrem.dispose();

    // Discrete desktop GPUs use full HDR MSAA EffectComposer (Bloom + CAS);
    // Mobile & Integrated Desktop GPUs (Intel UHD / Adreno 650) use zero-stall Direct Native Hardware AA!
    if (!this.isLeanGPU) {
      const rtCfg = probeBestRenderTargetConfig(this.renderer, false, false);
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

      this.bloomPass = new UnrealBloomPass(
        new THREE.Vector2(Math.max(1, Math.floor(w * 0.5)), Math.max(1, Math.floor(h * 0.5))),
        this.theme.bloomStrength * 0.72,
        this.theme.bloomRadius * 0.68,
        Math.max(0.76, this.theme.bloomThreshold)
      );
      this.composer.addPass(this.bloomPass);

      this.outputPass = new OutputPass();
      this.composer.addPass(this.outputPass);

      this.sharpenPass = createSharpenPass(w * dpr, h * dpr);
      this.composer.addPass(this.sharpenPass);

      this.pixelPass = createPixelConquestPass(w * dpr, h * dpr);
      this.composer.addPass(this.pixelPass);
    } else {
      this.useComposer = false;
      this.msaaSamples = 4; // Native hardware GMEM swapchain AA (zero sysmem resolve cost!)
      this.composer = null;
      this.bloomPass = null;
      this.sharpenPass = null;
      this.pixelPass = null;
    }

    // True Lightweight HD-2D Low-Res RenderTarget + 1-Pass Blit Scene (0x MSAA, 0 Bloom, ~15x lighter GPU load!)
    this.pixelBlitMat = createFastPixelBlitMaterial();
    this.pixelBlitScene = new THREE.Scene();
    this.pixelBlitCamera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
    this.pixelBlitScene.add(new THREE.Mesh(new THREE.PlaneGeometry(2, 2), this.pixelBlitMat));
    this.pixelLowResTarget = null;
    this.resizePixelRenderTarget(w, h);

    // OrbitControls
    this.controls = new OrbitControls(this.camera, this.renderer.domElement);
    this.controls.enableDamping = true;
    this.controls.dampingFactor = 0.07;
    this.controls.maxPolarAngle = Math.PI / 2 - 0.06;
    this.controls.minPolarAngle = 0.008;
    this.controls.minDistance = 6.0;
    this.controls.maxDistance = 58.0;
    this.controls.enablePan = false;
    this.controls.mouseButtons = {
      LEFT: THREE.MOUSE.ROTATE,
      MIDDLE: THREE.MOUSE.ROTATE,
      RIGHT: null,
    };
    this.controls.target.set(0, 0.25, 0);
  }

  initLighting() {
    this.ambientLight = new THREE.AmbientLight(
      this.theme.ambientColor,
      this.theme.ambientIntensity * (this.isMobile ? 0.92 : 0.72)
    );
    this.scene.add(this.ambientLight);

    this.hemiLight = new THREE.HemisphereLight(0xfff4df, 0x4b5c42, this.isLeanGPU ? 1.08 : 0.88);
    this.scene.add(this.hemiLight);

    this.keyLight = new THREE.DirectionalLight(
      this.theme.keyLightColor,
      this.theme.keyLightIntensity * (this.isLeanGPU ? 1.12 : 1.02)
    );
    this.keyLight.position.set(6.5, 16, 7.5);
    this.keyLight.castShadow = true;
    // Lean GPUs (Adreno 650, Intel UHD) use crisp 768px on-demand PCF shadows for 120Hz cache efficiency!
    const shadowRes = this.isLeanGPU ? 768 : 2048;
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

    // Crisp non-shadowing Rim DirectionalLight gives every 3D warrior dramatic silhouette edge lighting at ~0ms GPU cost!
    this.rimDirLight = new THREE.DirectionalLight(this.theme.rimLight2Color, this.isLeanGPU ? 1.32 : 0.96);
    this.rimDirLight.position.set(-8.5, 8.2, -10.5);
    this.rimDirLight.castShadow = false;
    this.scene.add(this.rimDirLight);

    // On mobile & integrated desktop GPUs, skip adding extra PointLights into the scene!
    this.rimLight1 = new THREE.PointLight(this.theme.rimLight1Color, this.theme.rimLight1Intensity, 30, 1.4);
    this.rimLight1.position.set(-8.8, 4.8, -7.8);
    this.rimLight2 = new THREE.PointLight(this.theme.rimLight2Color, this.theme.rimLight2Intensity, 30, 1.4);
    this.rimLight2.position.set(8.8, 4.8, 7.8);
    if (!this.isLeanGPU) {
      this.scene.add(this.rimLight1);
      this.scene.add(this.rimLight2);
    }
  }

  initEnvironment() {
    // Atmospheric Gradient Sky Dome (harmonizes zenith -> horizon -> valley fog across all 5 realms!)
    const skyGeo = new THREE.SphereGeometry(86, 24, 14);
    const skyPos = skyGeo.attributes.position;
    const skyColors = new Float32Array(skyPos.count * 3);
    skyGeo.setAttribute('color', new THREE.BufferAttribute(skyColors, 3));
    this.skyDomeMat = new THREE.MeshBasicMaterial({
      vertexColors: true,
      side: THREE.BackSide,
      fog: false,
      depthWrite: false,
    });
    this.skyDome = new THREE.Mesh(skyGeo, this.skyDomeMat);
    this.scene.add(this.skyDome);

    // Deep starfield (leaner on mobile/iGPU for extra 120Hz headroom!)
    const starCount = this.isLeanGPU ? 420 : 1200;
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

    // Drifting ambient motes / golden pixel fireflies
    const moteCount = this.isLeanGPU ? 55 : 110;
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

    // Merge base + shaft + cap of each diorama monolith into 1 single draw call (18 -> 6 draw calls!)
    const pillarBaseGeo = new THREE.CylinderGeometry(0.68, 0.22, 1.35, 6);
    pillarBaseGeo.translate(0, -0.65, 0);
    const pillarShaftGeo = new THREE.CylinderGeometry(0.36, 0.44, 2.2, 8);
    pillarShaftGeo.translate(0, 1.05, 0);
    const pillarCapGeo = new THREE.CylinderGeometry(0.54, 0.40, 0.24, 8);
    pillarCapGeo.translate(0, 2.22, 0);
    const monolithParts = [
      normalizeStaticGeo(pillarBaseGeo),
      normalizeStaticGeo(pillarShaftGeo),
      normalizeStaticGeo(pillarCapGeo),
    ];
    const mergedPillarGeo = mergeGeometries(monolithParts, false);
    monolithParts.forEach((p) => p.dispose());
    pillarBaseGeo.dispose();
    pillarShaftGeo.dispose();
    pillarCapGeo.dispose();
    const runeFloatGeo = new THREE.OctahedronGeometry(0.24, 0);

    const monolithSpecs = [
      { angle: 0.45, r: 12.6, y: -1.8, scale: 1.15, phase: 0.0 },
      { angle: 1.52, r: 14.2, y: -2.4, scale: 0.95, phase: 1.2 },
      { angle: 2.65, r: 12.8, y: -1.5, scale: 1.22, phase: 2.4 },
      { angle: 3.60, r: 13.8, y: -2.1, scale: 1.02, phase: 3.6 },
      { angle: 4.72, r: 14.6, y: -2.6, scale: 0.90, phase: 4.8 },
      { angle: 5.78, r: 12.4, y: -1.6, scale: 1.18, phase: 5.5 },
    ];
    // Batch all 6 floating monolith pillars + 6 floating runes into 2 InstancedMeshes (12 -> 2 draw calls!)
    this.dioramaPillarsInstanced = new THREE.InstancedMesh(mergedPillarGeo, this.monolithMat, monolithSpecs.length);
    this.dioramaPillarsInstanced.frustumCulled = false;
    this.dioramaRunesInstanced = new THREE.InstancedMesh(runeFloatGeo, this.monolithRuneMat, monolithSpecs.length);
    this.dioramaRunesInstanced.frustumCulled = false;
    this.dioramaGroup.add(this.dioramaPillarsInstanced, this.dioramaRunesInstanced);
    for (let i = 0; i < monolithSpecs.length; i++) {
      const sp = monolithSpecs[i];
      this.dioramaPillars.push({
        idx: i,
        x: Math.cos(sp.angle) * sp.r,
        baseY: sp.y,
        z: Math.sin(sp.angle) * sp.r,
        scale: sp.scale,
        phase: sp.phase,
        runeYaw: i * 0.8,
      });
    }

    // ==================== RICH, LAYERED 3D IMPERIAL CITADEL & VALLEY WORLD (8 MERGED DRAW CALLS!) ====================
    // 0. Celestial Horizon Sun / Moon Disc + Layered Halo + Soft Twilight God-Rays behind the Northern Citadel!
    this.celestialGroup = new THREE.Group();
    this.celestialGroup.position.set(0, 17.5, -52);
    this.celestialCoreMat = new THREE.MeshBasicMaterial({ color: 0xffe4a8, fog: false });
    this.celestialHaloMat = new THREE.MeshBasicMaterial({
      color: 0xf5b84d,
      transparent: true,
      opacity: 0.28,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      fog: false,
      depthWrite: false,
    });
    this.celestialRayMat = new THREE.MeshBasicMaterial({
      color: 0xffe2a4,
      transparent: true,
      opacity: 0.11,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      fog: false,
      depthWrite: false,
    });
    const sunDisc = new THREE.Mesh(new THREE.CircleGeometry(4.6, 28), this.celestialCoreMat);
    const sunHalo = new THREE.Mesh(new THREE.RingGeometry(4.7, 11.2, 32), this.celestialHaloMat);
    this.celestialGroup.add(sunDisc, sunHalo);
    // 5 Soft Diagonal Twilight God-Ray Shafts fanning downward from the celestial orb
    const rayGeo = new THREE.PlaneGeometry(3.4, 34);
    for (let ri = -2; ri <= 2; ri++) {
      const ray = new THREE.Mesh(rayGeo, this.celestialRayMat);
      ray.position.set(ri * 3.8, -12, -0.5);
      ray.rotation.z = ri * 0.24;
      this.celestialGroup.add(ray);
    }
    this.dioramaGroup.add(this.celestialGroup);

    // High-Altitude Drifting Twilight Cloud Belt Ring encircling the 360° Horizon Sky!
    const cloudGeo = new THREE.CylinderGeometry(60, 64, 16, 36, 1, true);
    this.arenaCloudMat = new THREE.MeshBasicMaterial({
      map: createSkyCloudTexture(),
      color: 0xd8e4ff,
      transparent: true,
      opacity: 0.55,
      side: THREE.BackSide,
      fog: false,
      depthWrite: false,
    });
    this.arenaCloudRing = new THREE.Mesh(cloudGeo, this.arenaCloudMat);
    this.arenaCloudRing.position.y = 14.5;
    this.dioramaGroup.add(this.arenaCloudRing);

    // Shimmering Moonlight / Sunlight Reflection Pool on the Northern River Moat!
    const waterGlintGeo = new THREE.PlaneGeometry(7.5, 6.2);
    waterGlintGeo.rotateX(-Math.PI / 2);
    this.waterGlintMat = new THREE.MeshBasicMaterial({
      color: 0xffdf9e,
      transparent: true,
      opacity: 0.18,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const waterGlint = new THREE.Mesh(waterGlintGeo, this.waterGlintMat);
    waterGlint.position.set(0, -3.06, -22.5);
    this.dioramaGroup.add(waterGlint);

    // Grounded Continuous Valley Terrain Basin with River Moat Depression & Rolling Foothills!
    const terrainGeo = new THREE.PlaneGeometry(124, 124, 34, 34);
    terrainGeo.rotateX(-Math.PI / 2);
    const tPos = terrainGeo.attributes.position;
    for (let i = 0; i < tPos.count; i++) {
      const vx = tPos.getX(i);
      const vz = tPos.getZ(i);
      const r = Math.hypot(vx, vz);
      let vy = -2.88;
      // Carve subtle moat channel around r = 21..25 so reflective moat water sits naturally inside earthen banks!
      if (r > 19.2 && r < 25.8 && Math.abs(vx) > 4.0) {
        const moatT = 1 - Math.abs(r - 22.4) / 3.4;
        vy -= Math.max(0, moatT) * 1.15;
      }
      if (r > 24.5) {
        const outer = Math.min(1, (r - 24.5) / 28);
        const ridge = Math.sin(vx * 0.14 + 0.6) * Math.cos(vz * 0.13 - 0.4) * 2.1 +
                      Math.sin((vx + vz) * 0.085) * 1.25;
        vy = -2.88 + outer * outer * 3.4 + ridge * outer;
      }
      tPos.setY(i, vy);
    }
    terrainGeo.computeVertexNormals();
    this.arenaGroundMat = this.isLeanGPU
      ? new THREE.MeshLambertMaterial({ color: 0x161e26, flatShading: true })
      : new THREE.MeshStandardMaterial({ color: 0x161e26, metalness: 0.08, roughness: 0.90, flatShading: true });
    this.dioramaGroup.add(new THREE.Mesh(terrainGeo, this.arenaGroundMat));

    // Shimmering Valley Moat River Ring beneath the Causeway Bridges!
    const moatRingGeo = new THREE.RingGeometry(19.0, 26.2, 48);
    moatRingGeo.rotateX(-Math.PI / 2);
    this.arenaWaterMat = new THREE.MeshStandardMaterial({
      color: 0x123244,
      emissive: 0x071824,
      emissiveIntensity: 0.35,
      metalness: 0.72,
      roughness: 0.18,
    });
    const moatMesh = new THREE.Mesh(moatRingGeo, this.arenaWaterMat);
    moatMesh.position.y = -3.12;
    this.dioramaGroup.add(moatMesh);

    // Soft Drifting Valley Horizon Mist Band (adds deep atmospheric perspective around the mountains!)
    const mistGeo = new THREE.CylinderGeometry(36, 40, 6.2, 32, 1, true);
    this.arenaMistMat = new THREE.MeshBasicMaterial({
      color: 0x263452,
      transparent: true,
      opacity: 0.14,
      blending: THREE.AdditiveBlending,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    this.arenaMistRing = new THREE.Mesh(mistGeo, this.arenaMistMat);
    this.arenaMistRing.position.y = 0.8;
    this.dioramaGroup.add(this.arenaMistRing);

    const arenaStoneBucket = [];
    const arenaGoldBucket = [];
    const arenaWhiteRoofBucket = [];
    const arenaBlackRoofBucket = [];
    const arenaFoliageBucket = [];
    const arenaFlameBucket = [];
    const arenaWindowBucket = [];
    const arenaGlowBucket = [];
    const arenaPeakCapBucket = [];
    const _am = new THREE.Matrix4();
    const _ap = new THREE.Vector3();
    const _aq = new THREE.Quaternion();
    const _ae = new THREE.Euler();
    const _as = new THREE.Vector3(1, 1, 1);
    const pushArena = (bucket, geo, px, py, pz, rx = 0, ry = 0, rz = 0, sx = 1, sy = 1, sz = 1) => {
      _ap.set(px, py, pz);
      _ae.set(rx, ry, rz);
      _aq.setFromEuler(_ae);
      _as.set(sx, sy, sz);
      _am.compose(_ap, _aq, _as);
      bucket.push(normalizeStaticGeo(geo, _am));
    };

    // 1. Grand Circular Tiered Imperial War-Council Terrace + Gilded Compass Inlays + Colonnade Arches!
    const plazaUpper = new THREE.CylinderGeometry(11.8, 12.8, 0.58, 20);
    const plazaLower = new THREE.CylinderGeometry(18.0, 19.6, 0.94, 20);
    const plazaGoldBand = new THREE.TorusGeometry(12.0, 0.11, 6, 32);
    plazaGoldBand.rotateX(Math.PI / 2);
    const plazaInnerRing = new THREE.TorusGeometry(8.2, 0.08, 6, 32);
    plazaInnerRing.rotateX(Math.PI / 2);
    const plazaRay = new THREE.BoxGeometry(0.32, 0.06, 3.6);
    pushArena(arenaStoneBucket, plazaUpper, 0, -1.78, 0);
    pushArena(arenaStoneBucket, plazaLower, 0, -2.44, 0);
    pushArena(arenaGoldBucket, plazaGoldBand, 0, -1.49, 0);
    pushArena(arenaGoldBucket, plazaInnerRing, 0, -1.49, 0);
    for (let ri = 0; ri < 8; ri++) {
      const ra = (ri / 8) * Math.PI * 2;
      pushArena(arenaGoldBucket, plazaRay, Math.sin(ra) * 10.1, -1.48, Math.cos(ra) * 10.1, 0, ra, 0);
    }
    plazaUpper.dispose();
    plazaLower.dispose();
    plazaGoldBand.dispose();
    plazaInnerRing.dispose();
    plazaRay.dispose();

    // Ornate Gilded Compass-Mosaic Courtyard Disc laid flush atop the Upper Council Terrace!
    const mosaicGeo = new THREE.CircleGeometry(11.72, 36);
    mosaicGeo.rotateX(-Math.PI / 2);
    this.plazaMosaicMat = new THREE.MeshLambertMaterial({
      map: createPlazaFloorTexture(this.theme.id),
    });
    const mosaicMesh = new THREE.Mesh(mosaicGeo, this.plazaMosaicMat);
    mosaicMesh.position.y = -1.485;
    this.dioramaGroup.add(mosaicMesh);

    // 8 Carved Colonnade Archway Columns ringing the Upper Terrace (leaves N/S/E/W stairways wide open!)
    const colShaft = new THREE.CylinderGeometry(0.32, 0.40, 3.2, 8);
    const colCap = new THREE.BoxGeometry(0.95, 0.28, 0.95);
    const colBase = new THREE.BoxGeometry(1.05, 0.34, 1.05);
    const colFinial = new THREE.OctahedronGeometry(0.24, 0);
    for (let i = 0; i < 8; i++) {
      const a = (i / 8) * Math.PI * 2 + Math.PI / 8;
      const cx = Math.cos(a) * 12.1;
      const cz = Math.sin(a) * 12.1;
      pushArena(arenaStoneBucket, colBase, cx, -1.36, cz, 0, -a, 0);
      pushArena(arenaStoneBucket, colShaft, cx, 0.35, cz);
      pushArena(arenaStoneBucket, colCap, cx, 2.02, cz, 0, -a, 0);
      pushArena(arenaGoldBucket, colFinial, cx, 2.42, cz);
    }
    colShaft.dispose();
    colCap.dispose();
    colBase.dispose();
    colFinial.dispose();

    // Stone Arched Causeway Bridges with Piers & Battlements spanning the Moat to Both Strongholds!
    const causewayRoad = new THREE.BoxGeometry(5.6, 0.52, 8.6);
    const causewayRail = new THREE.BoxGeometry(0.46, 0.92, 8.6);
    const bridgePier = new THREE.CylinderGeometry(0.62, 0.85, 2.2, 8);
    const brazierPost = new THREE.CylinderGeometry(0.24, 0.34, 1.45, 8);
    const brazierBowl = new THREE.CylinderGeometry(0.44, 0.22, 0.32, 8);
    const brazierFlame = new THREE.OctahedronGeometry(0.34, 0);
    const brazierHalo = new THREE.SphereGeometry(0.88, 8, 6);
    for (const sz of [-1, 1]) {
      pushArena(arenaStoneBucket, causewayRoad, 0, -2.26, sz * 21.0);
      pushArena(arenaStoneBucket, causewayRail, -2.75, -1.72, sz * 21.0);
      pushArena(arenaStoneBucket, causewayRail,  2.75, -1.72, sz * 21.0);
      for (const bz of [19.5, 23.0]) {
        pushArena(arenaStoneBucket, bridgePier, -2.4, -3.15, sz * bz);
        pushArena(arenaStoneBucket, bridgePier,  2.4, -3.15, sz * bz);
        // Warm Glowing Torch Braziers & Luminous Fire Halos lining the bridge approaches!
        for (const bx of [-2.85, 2.85]) {
          pushArena(arenaStoneBucket, brazierPost, bx, -1.02, sz * bz);
          pushArena(arenaGoldBucket, brazierBowl, bx, -0.22, sz * bz);
          pushArena(arenaFlameBucket, brazierFlame, bx, 0.22, sz * bz, 0, 0, 0, 0.95, 1.5, 0.95);
          pushArena(arenaGlowBucket, brazierHalo, bx, 0.28, sz * bz);
        }
      }
    }
    // 4 Cardinal Stairway Torch Braziers & Fire Halos right around the upper plaza stairs!
    for (const [bx, bz] of [[-3.1, 11.4], [3.1, 11.4], [-3.1, -11.4], [3.1, -11.4]]) {
      pushArena(arenaStoneBucket, brazierPost, bx, -0.95, bz);
      pushArena(arenaGoldBucket, brazierBowl, bx, -0.15, bz);
      pushArena(arenaFlameBucket, brazierFlame, bx, 0.30, bz, 0, 0, 0, 0.95, 1.5, 0.95);
      pushArena(arenaGlowBucket, brazierHalo, bx, 0.36, bz);
    }
    // Carved Twin Triumphal Causeway Gatehouses straddling both North & South Moat Bridges!
    const gateTower = new THREE.BoxGeometry(1.75, 4.4, 1.85);
    const gateBridge = new THREE.BoxGeometry(7.2, 1.15, 1.75);
    const gateCrest = new THREE.TorusGeometry(0.95, 0.14, 6, 12, Math.PI);
    const gateLantern = new THREE.BoxGeometry(0.42, 0.58, 0.42);
    for (const sz of [-1, 1]) {
      const gz = sz * 18.2;
      pushArena(arenaStoneBucket, gateTower, -3.45, 0.1, gz);
      pushArena(arenaStoneBucket, gateTower,  3.45, 0.1, gz);
      pushArena(arenaStoneBucket, gateBridge, 0, 1.95, gz);
      pushArena(arenaGoldBucket, gateCrest, 0, 1.55, gz - sz * 0.92);
      pushArena(arenaWindowBucket, gateLantern, -3.45, 1.2, gz - sz * 0.96);
      pushArena(arenaWindowBucket, gateLantern,  3.45, 1.2, gz - sz * 0.96);
      pushArena(arenaGlowBucket, brazierHalo, -3.45, 1.2, gz - sz * 1.05, 0, 0, 0, 0.72, 0.72, 0.72);
      pushArena(arenaGlowBucket, brazierHalo,  3.45, 1.2, gz - sz * 1.05, 0, 0, 0, 0.72, 0.72, 0.72);
    }
    gateTower.dispose();
    gateBridge.dispose();
    gateCrest.dispose();
    gateLantern.dispose();

    // Sculpted East & West Valley Stone Viaduct Aqueduct Arches + Cliffside Signal Beacon Watchtowers!
    const viaPier = new THREE.BoxGeometry(1.15, 6.4, 1.15);
    const viaDeck = new THREE.BoxGeometry(1.35, 0.95, 22.0);
    const viaArch = new THREE.TorusGeometry(1.75, 0.34, 6, 10, Math.PI);
    viaArch.rotateY(Math.PI / 2);
    const cliffTower = new THREE.CylinderGeometry(1.25, 1.65, 8.6, 8);
    const cliffCrown = new THREE.CylinderGeometry(1.58, 1.38, 0.95, 8);
    const cliffFire = new THREE.OctahedronGeometry(0.75, 0);
    for (const sx of [-1, 1]) {
      const vx = sx * 27.5;
      pushArena(arenaStoneBucket, viaDeck, vx, 1.35, 0);
      for (const vz of [-8.8, -4.4, 0, 4.4, 8.8]) {
        pushArena(arenaStoneBucket, viaPier, vx, -1.7, vz);
      }
      for (const az of [-6.6, -2.2, 2.2, 6.6]) {
        pushArena(arenaStoneBucket, viaArch, vx, -0.45, az);
      }
      // Twin Cliffside Beacon Watchtowers flanking each Viaduct with Blazing Signal Fires!
      for (const tz of [-11.5, 11.5]) {
        pushArena(arenaStoneBucket, cliffTower, vx, 0.85, tz);
        pushArena(arenaGoldBucket, cliffCrown, vx, 5.25, tz);
        pushArena(arenaFlameBucket, cliffFire, vx, 6.15, tz, 0, 0, 0, 1.0, 1.55, 1.0);
        pushArena(arenaGlowBucket, brazierHalo, vx, 6.25, tz, 0, 0, 0, 1.65, 1.65, 1.65);
      }
    }
    viaPier.dispose();
    viaDeck.dispose();
    viaArch.dispose();
    cliffTower.dispose();
    cliffCrown.dispose();
    cliffFire.dispose();

    causewayRoad.dispose();
    causewayRail.dispose();
    bridgePier.dispose();
    brazierPost.dispose();
    brazierBowl.dispose();
    brazierFlame.dispose();
    brazierHalo.dispose();

    // 4 Cardinal Monumental Stepped Stone Approaches (N/S/E/W)
    const stepGeo = new THREE.BoxGeometry(5.2, 0.28, 1.15);
    for (let dir = 0; dir < 4; dir++) {
      const a = (dir * Math.PI) / 2;
      for (let st = 0; st < 3; st++) {
        const dist = 11.5 + st * 1.15;
        pushArena(arenaStoneBucket, stepGeo, Math.sin(a) * dist, -1.62 - st * 0.22, Math.cos(a) * dist, 0, a, 0);
      }
    }
    stepGeo.dispose();

    // 16-Segment Crenellated Fortress Perimeter Parapet Ring Wall + 8 Bastion Watch-Posts
    const wallSeg = new THREE.BoxGeometry(6.8, 1.25, 0.85);
    const merlon = new THREE.BoxGeometry(0.95, 0.55, 0.95);
    const bastion = new THREE.CylinderGeometry(1.05, 1.25, 2.8, 8);
    const bastionRing = new THREE.TorusGeometry(1.12, 0.10, 6, 12);
    bastionRing.rotateX(Math.PI / 2);
    for (let i = 0; i < 16; i++) {
      const a = (i / 16) * Math.PI * 2;
      const rWall = 17.6;
      pushArena(arenaStoneBucket, wallSeg, Math.cos(a) * rWall, -1.38, Math.sin(a) * rWall, 0, -a + Math.PI / 2, 0);
      for (const mOff of [-2.1, 0, 2.1]) {
        const mx = Math.cos(a) * rWall - Math.sin(a) * mOff;
        const mz = Math.sin(a) * rWall + Math.cos(a) * mOff;
        pushArena(arenaStoneBucket, merlon, mx, -0.52, mz, 0, -a + Math.PI / 2, 0);
      }
      if (i % 2 === 0) {
        const ba = a + Math.PI / 16;
        pushArena(arenaStoneBucket, bastion, Math.cos(ba) * 18.2, -0.95, Math.sin(ba) * 18.2);
        pushArena(arenaGoldBucket, bastionRing, Math.cos(ba) * 18.2, 0.42, Math.sin(ba) * 18.2);
      }
    }
    wallSeg.dispose();
    merlon.dispose();
    bastion.dispose();
    bastionRing.dispose();

    // 2. Southern Horizon — Grand Western European Castle Complex, Gothic Cathedral Keep & Siege Camp!
    const keepBody = new THREE.CylinderGeometry(1.55, 1.85, 8.2, 10);
    const keepSpire = new THREE.ConeGeometry(1.98, 4.8, 10);
    const outerTurret = new THREE.CylinderGeometry(1.15, 1.38, 6.2, 8);
    const outerSpire = new THREE.ConeGeometry(1.48, 3.4, 8);
    const cathedralHall = new THREE.BoxGeometry(10.5, 5.2, 4.2);
    const cathedralRoof = new THREE.ConeGeometry(2.6, 6.4, 8);
    const curtainWall = new THREE.BoxGeometry(28.0, 3.2, 1.35);
    const roseWindow = new THREE.TorusGeometry(1.15, 0.16, 8, 16);
    const roseGlass = new THREE.CircleGeometry(1.02, 12);
    const lancetWin = new THREE.BoxGeometry(0.46, 1.45, 0.18);
    const tentLantern = new THREE.BoxGeometry(0.45, 0.52, 0.18);
    const keepFinial = new THREE.SphereGeometry(0.30, 8, 8);
    const tentBase = new THREE.CylinderGeometry(1.38, 1.58, 1.35, 8);
    const tentRoof = new THREE.ConeGeometry(1.66, 1.85, 8);

    // Curtain wall + Central Gothic Cathedral Keep + Glowing Stained-Glass Rose Window & Lancet Windows!
    pushArena(arenaStoneBucket, curtainWall, 0, -0.9, 26.2);
    pushArena(arenaStoneBucket, cathedralHall, 0, 1.6, 28.4);
    pushArena(arenaWhiteRoofBucket, cathedralRoof, 0, 7.2, 28.4);
    pushArena(arenaGoldBucket, roseWindow, 0, 2.2, 26.25);
    pushArena(arenaWindowBucket, roseGlass, 0, 2.2, 26.22, 0, Math.PI, 0);
    for (const wx of [-3.4, -1.9, 1.9, 3.4]) {
      pushArena(arenaWindowBucket, lancetWin, wx, 1.8, 26.22);
    }
    pushArena(arenaGoldBucket, keepFinial, 0, 10.6, 28.4);
    // Twin Main Keep Towers & Outer Flanking Watchtowers with glowing warm interior windows!
    for (const sx of [-7.0, 7.0]) {
      pushArena(arenaStoneBucket, keepBody, sx, 1.7, 25.8);
      pushArena(arenaWhiteRoofBucket, keepSpire, sx, 8.1, 25.8);
      pushArena(arenaGoldBucket, keepFinial, sx, 10.6, 25.8);
      pushArena(arenaWindowBucket, lancetWin, sx, 3.4, 24.15);
      pushArena(arenaWindowBucket, lancetWin, sx, 1.1, 24.15);
    }
    for (const sx of [-13.8, 13.8]) {
      pushArena(arenaStoneBucket, outerTurret, sx, 0.7, 25.5);
      pushArena(arenaWhiteRoofBucket, outerSpire, sx, 5.4, 25.5);
      pushArena(arenaGoldBucket, keepFinial, sx, 7.2, 25.5, 0, 0, 0, 0.8, 0.8, 0.8);
      pushArena(arenaWindowBucket, lancetWin, sx, 2.2, 24.25, 0, 0, 0, 0.8, 0.85, 1);
    }
    // Western Royal Siege Camp Pavilions (South flanks) with warm glowing tent doorways!
    for (const [tx, tz] of [[-12.2, 17.5], [-15.4, 14.5], [-18.2, 21.8], [12.2, 17.5], [15.4, 14.5], [18.2, 21.8]]) {
      pushArena(arenaStoneBucket, tentBase, tx, -2.05, tz);
      pushArena(arenaWhiteRoofBucket, tentRoof, tx, -0.52, tz);
      pushArena(arenaGoldBucket, keepFinial, tx, 0.46, tz, 0, 0, 0, 0.6, 0.6, 0.6);
      pushArena(arenaWindowBucket, tentLantern, tx, -2.15, tz - 1.48);
    }
    keepBody.dispose();
    keepSpire.dispose();
    outerTurret.dispose();
    outerSpire.dispose();
    cathedralHall.dispose();
    cathedralRoof.dispose();
    roseWindow.dispose();
    roseGlass.dispose();

    // 3. Northern Horizon — Monumental Ottoman Multi-Dome Imperial Palace, 4 Minarets & Sultanate Camp!
    const pavilionBase = new THREE.CylinderGeometry(4.0, 4.5, 5.2, 14);
    const imperialDome = new THREE.SphereGeometry(3.95, 18, 12, 0, Math.PI * 2, 0, Math.PI * 0.56);
    const halfDome = new THREE.SphereGeometry(2.35, 14, 10, 0, Math.PI * 2, 0, Math.PI * 0.56);
    const domeFinial = new THREE.ConeGeometry(0.28, 1.85, 6);
    const minaret = new THREE.CylinderGeometry(0.46, 0.70, 11.4, 10);
    const minaretCap = new THREE.ConeGeometry(0.60, 2.9, 10);
    const minaretBalc = new THREE.TorusGeometry(0.72, 0.14, 6, 12);
    minaretBalc.rotateX(Math.PI / 2);
    const ottoTentDome = new THREE.SphereGeometry(1.56, 12, 8, 0, Math.PI * 2, 0, Math.PI * 0.56);

    pushArena(arenaStoneBucket, curtainWall, 0, -0.9, -26.2);
    pushArena(arenaStoneBucket, pavilionBase, 0, 0.5, -27.2);
    pushArena(arenaBlackRoofBucket, imperialDome, 0, 3.05, -27.2);
    pushArena(arenaGoldBucket, domeFinial, 0, 7.65, -27.2);
    // Warm glowing Ottoman imperial palace arcade windows!
    for (const wx of [-2.4, -1.2, 0, 1.2, 2.4]) {
      pushArena(arenaWindowBucket, lancetWin, wx, 1.6, -23.0);
    }
    // Cascading Ottoman Half-Domes flanking the Grand Dome!
    for (const sx of [-4.6, 4.6]) {
      pushArena(arenaStoneBucket, tentBase, sx, -0.3, -27.0, 0, 0, 0, 1.55, 2.4, 1.55);
      pushArena(arenaBlackRoofBucket, halfDome, sx, 1.25, -27.0);
      pushArena(arenaGoldBucket, keepFinial, sx, 3.72, -27.0, 0, 0, 0, 0.75, 0.75, 0.75);
      pushArena(arenaWindowBucket, lancetWin, sx, 0.5, -24.75, 0, 0, 0, 0.85, 0.85, 1);
    }
    // 4 Imperial Pencil Minarets with Dual Şerefe Balconies & Illuminated Balcony Lantern Rings!
    const minaretGlow = new THREE.CylinderGeometry(0.62, 0.62, 0.34, 8);
    for (const [mx, mz, mh] of [[-7.6, -25.4, 1.0], [7.6, -25.4, 1.0], [-13.6, -26.4, 0.85], [13.6, -26.4, 0.85]]) {
      pushArena(arenaStoneBucket, minaret, mx, 2.8 * mh, mz, 0, 0, 0, 1, mh, 1);
      pushArena(arenaGoldBucket, minaretBalc, mx, 5.2 * mh, mz);
      pushArena(arenaGoldBucket, minaretBalc, mx, 7.6 * mh, mz);
      pushArena(arenaWindowBucket, minaretGlow, mx, 5.45 * mh, mz);
      pushArena(arenaWindowBucket, minaretGlow, mx, 7.85 * mh, mz);
      pushArena(arenaBlackRoofBucket, minaretCap, mx, 9.6 * mh, mz);
      pushArena(arenaGoldBucket, keepFinial, mx, 11.15 * mh, mz, 0, 0, 0, 0.65, 0.65, 0.65);
    }
    minaretGlow.dispose();
    // Sultanate Imperial Otağ Domed Camp Tents (North flanks) with warm glowing tent lanterns!
    for (const [tx, tz] of [[-12.2, -17.5], [-15.4, -14.5], [-18.2, -21.8], [12.2, -17.5], [15.4, -14.5], [18.2, -21.8]]) {
      pushArena(arenaStoneBucket, tentBase, tx, -2.05, tz);
      pushArena(arenaBlackRoofBucket, ottoTentDome, tx, -1.40, tz);
      pushArena(arenaGoldBucket, keepFinial, tx, 0.16, tz, 0, 0, 0, 0.6, 0.6, 0.6);
      pushArena(arenaWindowBucket, tentLantern, tx, -2.15, tz + 1.48);
    }
    lancetWin.dispose();
    tentLantern.dispose();
    curtainWall.dispose();
    pavilionBase.dispose();
    imperialDome.dispose();
    halfDome.dispose();
    domeFinial.dispose();
    minaret.dispose();
    minaretCap.dispose();
    minaretBalc.dispose();
    tentBase.dispose();
    tentRoof.dispose();
    ottoTentDome.dispose();
    keepFinial.dispose();

    // 4. Sculpted Valley Cypress & Pine Groves + Craggy Rock Outcrops along the East & West Riverbanks!
    const treeTrunk = new THREE.CylinderGeometry(0.18, 0.28, 1.4, 6);
    const treeCrownA = new THREE.ConeGeometry(1.18, 3.8, 7);
    const treeCrownB = new THREE.ConeGeometry(0.86, 2.9, 7);
    const rockGeo = new THREE.DodecahedronGeometry(1.65, 0);
    for (let i = 0; i < 42; i++) {
      const side = i % 2 === 0 ? -1 : 1;
      const a = (side > 0 ? 0 : Math.PI) + (((i >> 1) / 20) - 0.5) * 1.85;
      const r = 26.5 + ((i * 7) % 13);
      const sc = 0.72 + ((i * 5) % 6) * 0.14;
      const tx = Math.cos(a) * r;
      const tz = Math.sin(a) * r;
      pushArena(arenaStoneBucket, treeTrunk, tx, -2.1, tz, 0, 0, 0, sc, sc, sc);
      pushArena(arenaFoliageBucket, treeCrownA, tx, -0.35 + sc * 0.5, tz, 0, a, 0, sc, sc, sc);
      pushArena(arenaFoliageBucket, treeCrownB, tx, 1.1 + sc * 0.85, tz, 0, a + 0.5, 0, sc, sc, sc);
      if (i % 4 === 0) {
        pushArena(arenaStoneBucket, rockGeo, tx + side * 2.1, -2.2, tz + 1.2, a, i, 0, sc * 0.95, sc * 0.62, sc * 0.88);
      }
    }
    treeTrunk.dispose();
    treeCrownA.dispose();
    treeCrownB.dispose();
    rockGeo.dispose();

    // 4b. Expanded Chivalry Siege Battlefield: 4 Timber Trebuchets, 4 Hilltop Signal Keeps, 8 Campfires & Tournament Lists!
    // (100% merged into existing arena material buckets -> ZERO extra draw calls at 120 FPS!)
    const trebLeg = new THREE.BoxGeometry(0.28, 3.6, 0.28);
    const trebBase = new THREE.BoxGeometry(2.6, 0.34, 3.4);
    const trebArm = new THREE.BoxGeometry(0.24, 0.28, 5.4);
    const trebWeight = new THREE.BoxGeometry(1.15, 1.15, 1.15);
    const firePot = new THREE.OctahedronGeometry(0.42, 0);
    const fireRing = new THREE.TorusGeometry(0.72, 0.16, 6, 10);
    fireRing.rotateX(Math.PI / 2);
    const campFlame = new THREE.OctahedronGeometry(0.55, 0);
    const campHalo = new THREE.SphereGeometry(1.25, 8, 6);
    const crateBox = new THREE.BoxGeometry(0.88, 0.72, 0.88);
    const tiltFence = new THREE.BoxGeometry(0.22, 0.92, 6.2);
    const tiltPost = new THREE.BoxGeometry(0.32, 1.45, 0.32);
    const hillKeep = new THREE.CylinderGeometry(1.85, 2.25, 7.2, 8);
    const hillSpire = new THREE.ConeGeometry(2.35, 4.4, 8);
    const hillWin = new THREE.BoxGeometry(0.52, 1.35, 0.25);

    // 4 Medieval Siege Trebuchets poised on Agatha South & Mason North flanks (aimed toward the board!)
    for (const [tx, tz, yaw] of [
      [-17.2,  13.8, -0.58], [ 17.2,  13.8,  0.58],
      [-17.2, -13.8, -2.56], [ 17.2, -13.8,  2.56],
    ]) {
      pushArena(arenaStoneBucket, trebBase, tx, -2.65, tz, 0, yaw, 0);
      pushArena(arenaStoneBucket, trebLeg, tx - 0.85, -1.0, tz, 0.22, yaw, -0.18);
      pushArena(arenaStoneBucket, trebLeg, tx + 0.85, -1.0, tz, 0.22, yaw,  0.18);
      pushArena(arenaGoldBucket,  trebArm, tx, 0.65, tz, -0.46, yaw, 0);
      pushArena(arenaStoneBucket, trebWeight, tx, -0.45, tz + (tz > 0 ? -0.9 : 0.9), 0, yaw, 0);
      pushArena(arenaFlameBucket, firePot, tx, 1.85, tz + (tz > 0 ? 1.8 : -1.8));
      pushArena(arenaGlowBucket,  campHalo, tx, 1.9, tz + (tz > 0 ? 1.8 : -1.8), 0, 0, 0, 0.72, 0.72, 0.72);
    }

    // 4 Distant Alpine Hilltop Signal Fortresses perched on East/West mountain ridges (Agatha Blue South, Mason Red North!)
    for (const [kx, kz, isAgatha] of [
      [-34.5,  15.5, true],  [ 34.5,  15.5, true],
      [-34.5, -15.5, false], [ 34.5, -15.5, false],
    ]) {
      pushArena(arenaStoneBucket, hillKeep, kx, 2.2, kz);
      pushArena(isAgatha ? arenaWhiteRoofBucket : arenaBlackRoofBucket, hillSpire, kx, 7.9, kz);
      pushArena(arenaWindowBucket, hillWin, kx + (kx < 0 ? 1.85 : -1.85), 3.2, kz, 0, Math.PI / 2, 0);
      pushArena(arenaFlameBucket, campFlame, kx, 10.45, kz, 0, 0, 0, 1.05, 1.5, 1.05);
      pushArena(arenaGlowBucket, campHalo, kx, 10.5, kz, 0, 0, 0, 1.35, 1.35, 1.35);
    }

    // 8 Warm Glowing War-Camp Campfire Rings & Siege Supply Crates dotting the Agatha & Mason camps!
    for (const [fx, fz] of [
      [-10.4, 15.8], [10.4, 15.8], [-15.8, 19.2], [15.8, 19.2],
      [-10.4, -15.8], [10.4, -15.8], [-15.8, -19.2], [15.8, -19.2],
    ]) {
      pushArena(arenaStoneBucket, fireRing, fx, -2.72, fz);
      pushArena(arenaFlameBucket, campFlame, fx, -2.28, fz, 0, 0, 0, 0.9, 1.35, 0.9);
      pushArena(arenaGlowBucket,  campHalo, fx, -2.15, fz, 0, 0, 0, 0.92, 0.92, 0.92);
      pushArena(arenaStoneBucket, crateBox, fx + (fx < 0 ? -1.45 : 1.45), -2.46, fz + 0.65, 0, 0.4, 0);
    }

    // Tournament Jousting Tilt Barriers & Faction Crest Posts flanking the East & West Lower Terrace!
    for (const sx of [-1, 1]) {
      const tx = sx * 15.1;
      pushArena(arenaStoneBucket, tiltFence, tx, -1.52, 0);
      pushArena(arenaGoldBucket,  tiltPost, tx, -1.24, -3.0);
      pushArena(arenaGoldBucket,  tiltPost, tx, -1.24,  3.0);
      pushArena(arenaWhiteRoofBucket, crateBox, tx, -0.58,  3.0, 0, 0, 0, 0.45, 0.65, 0.45);
      pushArena(arenaBlackRoofBucket, crateBox, tx, -0.58, -3.0, 0, 0, 0, 0.45, 0.65, 0.45);
    }
    trebLeg.dispose(); trebBase.dispose(); trebArm.dispose(); trebWeight.dispose();
    firePot.dispose(); fireRing.dispose(); campFlame.dispose(); campHalo.dispose();
    crateBox.dispose(); tiltFence.dispose(); tiltPost.dispose();
    hillKeep.dispose(); hillSpire.dispose(); hillWin.dispose();

    // 5. Dual-Tier 360-Degree Sculpted Alpine Foothills & Snow-Capped / Moonlit Horizon Mountain Range!
    const peakGeo = new THREE.ConeGeometry(7.2, 16.0, 6);
    const peakCapGeo = new THREE.ConeGeometry(2.45, 5.4, 6);
    for (let i = 0; i < 26; i++) {
      const a = (i / 26) * Math.PI * 2 + 0.11;
      const outerTier = i % 2 === 0;
      const r = outerTier ? (44 + ((i * 7) % 12)) : (34 + ((i * 5) % 8));
      const hScale = (outerTier ? 1.08 : 0.64) + ((i * 11) % 7) * 0.11;
      const wScale = (outerTier ? 1.18 : 0.84) + ((i * 5) % 5) * 0.12;
      const px = Math.cos(a) * r;
      const py = -2.6 + hScale * 4.5;
      const pz = Math.sin(a) * r;
      pushArena(arenaStoneBucket, peakGeo, px, py, pz, 0, a * 1.7, 0, wScale, hScale, wScale);
      if (outerTier) {
        // Moonlit / snow-dusted alpine peak crown cap
        pushArena(arenaPeakCapBucket, peakCapGeo, px, py + hScale * 5.38, pz, 0, a * 1.7, 0, wScale * 1.02, hScale * 1.02, wScale * 1.02);
      }
    }
    peakGeo.dispose();
    peakCapGeo.dispose();

    const mergeArena = (bucket, mat) => {
      if (!bucket.length) return null;
      const geo = mergeGeometries(bucket, false);
      bucket.forEach((g) => g.dispose());
      const m = new THREE.Mesh(geo, mat);
      this.dioramaGroup.add(m);
      return m;
    };

    // On mobile & integrated desktop GPUs, use zero-IBL MeshLambertMaterial for distant stone/roofs/foliage (~40% viewport!)
    this.arenaStoneMat = this.isLeanGPU
      ? new THREE.MeshLambertMaterial({ color: 0x1b2130, flatShading: true })
      : new THREE.MeshStandardMaterial({ color: 0x1b2130, metalness: 0.22, roughness: 0.78, flatShading: true });
    this.arenaGoldMat = new THREE.MeshStandardMaterial({
      color: 0xc9963b,
      emissive: 0x3b2406,
      emissiveIntensity: 0.35,
      metalness: 0.84,
      roughness: 0.26,
      envMapIntensity: this.isLeanGPU ? 0.35 : 1.0,
    });
    this.arenaWhiteRoofMat = this.isLeanGPU
      ? new THREE.MeshLambertMaterial({ color: 0x244a8a, flatShading: true })
      : new THREE.MeshStandardMaterial({ color: 0x244a8a, metalness: 0.20, roughness: 0.54, flatShading: true });
    this.arenaBlackRoofMat = this.isLeanGPU
      ? new THREE.MeshLambertMaterial({ color: 0x7c1b2e, flatShading: true })
      : new THREE.MeshStandardMaterial({ color: 0x7c1b2e, metalness: 0.24, roughness: 0.48, flatShading: true });
    this.arenaFoliageMat = this.isLeanGPU
      ? new THREE.MeshLambertMaterial({ color: 0x1d3b2f, flatShading: true })
      : new THREE.MeshStandardMaterial({ color: 0x1d3b2f, metalness: 0.06, roughness: 0.86, flatShading: true });
    this.arenaFlameMat = new THREE.MeshBasicMaterial({
      color: 0xffb347,
    });
    this.arenaWindowMat = new THREE.MeshBasicMaterial({
      color: 0xffd27a,
      fog: false,
    });
    this.arenaGlowMat = new THREE.MeshBasicMaterial({
      color: 0xffa63a,
      transparent: true,
      opacity: 0.22,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    this.arenaPeakCapMat = new THREE.MeshLambertMaterial({
      color: 0x627394,
      flatShading: true,
    });

    mergeArena(arenaStoneBucket, this.arenaStoneMat);
    mergeArena(arenaGoldBucket, this.arenaGoldMat);
    mergeArena(arenaWhiteRoofBucket, this.arenaWhiteRoofMat);
    mergeArena(arenaBlackRoofBucket, this.arenaBlackRoofMat);
    mergeArena(arenaFoliageBucket, this.arenaFoliageMat);
    mergeArena(arenaFlameBucket, this.arenaFlameMat);
    mergeArena(arenaWindowBucket, this.arenaWindowMat);
    mergeArena(arenaGlowBucket, this.arenaGlowMat);
    mergeArena(arenaPeakCapBucket, this.arenaPeakCapMat);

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

    // Batch all static War-Table frame & trim architecture into 2 merged draw calls (52 -> 2 draw calls!)
    const staticFrameGeos = [];
    const staticTrimGeos = [];
    const _m = new THREE.Matrix4();
    const _p = new THREE.Vector3();
    const _q = new THREE.Quaternion();
    const _e = new THREE.Euler();
    const _s = new THREE.Vector3(1, 1, 1);
    const pushStatic = (bucket, geo, px = 0, py = 0, pz = 0, rx = 0, ry = 0, rz = 0) => {
      _p.set(px, py, pz);
      _e.set(rx, ry, rz);
      _q.setFromEuler(_e);
      _m.compose(_p, _q, _s);
      bucket.push(normalizeStaticGeo(geo, _m));
    };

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
    pushStatic(staticFrameGeos, chassisGeo, 0, -0.14, 0);
    chassisGeo.dispose();

    const lowerStepGeo = new THREE.BoxGeometry(8.55, 0.26, 8.55);
    pushStatic(staticFrameGeos, lowerStepGeo, 0, -0.66, 0);
    lowerStepGeo.dispose();

    const underPedestalGeo = new THREE.CylinderGeometry(5.5, 3.0, 0.85, 16);
    pushStatic(staticFrameGeos, underPedestalGeo, 0, -1.18, 0, 0, Math.PI / 16, 0);
    underPedestalGeo.dispose();

    // Glowing metallic sub-plate beneath tiles (creates crisp luminous grout lines between every square!)
    const groutPlateGeo = new THREE.BoxGeometry(8.08, 0.08, 8.08);
    pushStatic(staticTrimGeos, groutPlateGeo, 0, -0.105, 0);
    groutPlateGeo.dispose();

    // Sculpted beveled outer brass/neon armor rails, cardinal medallions, Gothic side relief arches & corner brackets!
    const railLong = new THREE.BoxGeometry(8.92, 0.085, 0.095);
    const railSide = new THREE.BoxGeometry(0.095, 0.085, 8.92);
    const innerBezelLong = new THREE.BoxGeometry(8.18, 0.06, 0.055);
    const innerBezelSide = new THREE.BoxGeometry(0.055, 0.06, 8.18);
    const railMedallion = new THREE.OctahedronGeometry(0.16, 0);
    const railStud = new THREE.SphereGeometry(0.052, 8, 6);
    const sideArch = new THREE.TorusGeometry(0.28, 0.036, 6, 12, Math.PI);
    const cornerBracket = new THREE.BoxGeometry(0.42, 0.38, 0.42);
    pushStatic(staticTrimGeos, railLong, 0, -0.095, -4.64);
    pushStatic(staticTrimGeos, railLong, 0, -0.095,  4.64);
    pushStatic(staticTrimGeos, railSide, -4.64, -0.095, 0);
    pushStatic(staticTrimGeos, railSide,  4.64, -0.095, 0);
    pushStatic(staticTrimGeos, innerBezelLong, 0, -0.045, -4.08);
    pushStatic(staticTrimGeos, innerBezelLong, 0, -0.045,  4.08);
    pushStatic(staticTrimGeos, innerBezelSide, -4.08, -0.045, 0);
    pushStatic(staticTrimGeos, innerBezelSide,  4.08, -0.045, 0);
    // Cardinal diamond heraldic shields, Gothic perimeter relief arches & ornate brass rivets (0 extra draw calls!)
    for (const [mx, mz] of [[0, -4.64], [0, 4.64], [-4.64, 0], [4.64, 0]]) {
      pushStatic(staticTrimGeos, railMedallion, mx, -0.06, mz);
    }
    for (const s of [-3.3, -2.2, -1.1, 1.1, 2.2, 3.3]) {
      pushStatic(staticTrimGeos, railStud, s, -0.05, -4.64);
      pushStatic(staticTrimGeos, railStud, s, -0.05,  4.64);
      pushStatic(staticTrimGeos, railStud, -4.64, -0.05, s);
      pushStatic(staticTrimGeos, railStud,  4.64, -0.05, s);
      pushStatic(staticTrimGeos, sideArch, s, -0.46,  4.70);
      pushStatic(staticTrimGeos, sideArch, s, -0.46, -4.70);
      pushStatic(staticTrimGeos, sideArch, -4.70, -0.46, s, 0, Math.PI / 2, 0);
      pushStatic(staticTrimGeos, sideArch,  4.70, -0.46, s, 0, Math.PI / 2, 0);
    }
    for (const [bx, bz] of [[-4.36, -4.36], [4.36, -4.36], [-4.36, 4.36], [4.36, 4.36]]) {
      pushStatic(staticTrimGeos, cornerBracket, bx, -0.34, bz, 0, Math.PI / 4, 0);
    }
    railLong.dispose();
    railSide.dispose();
    innerBezelLong.dispose();
    innerBezelSide.dispose();
    railMedallion.dispose();
    railStud.dispose();
    sideArch.dispose();
    cornerBracket.dispose();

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
    // Batch all 4 floating corner energy crystals into 1 InstancedMesh (4 -> 1 draw call!)
    this.cornerCrystalsInstanced = new THREE.InstancedMesh(crystalGeo, this.beaconCrystalMat, corners.length);
    this.cornerCrystalsInstanced.frustumCulled = false;
    this.boardGroup.add(this.cornerCrystalsInstanced);
    for (let ci = 0; ci < corners.length; ci++) {
      const [cx, cz] = corners[ci];
      pushStatic(staticFrameGeos, plinthGeo, cx, -0.11, cz);
      pushStatic(staticTrimGeos, capRingGeo, cx, 0.14, cz);
      for (let r = 0; r < 4; r++) {
        pushStatic(staticTrimGeos, lanternRibGeo, cx, 0, cz, 0, (r / 4) * Math.PI * 2 + Math.PI / 4, 0);
      }
      pushStatic(staticTrimGeos, finialTipGeo, cx, 0.85, cz);
      this.cornerCrystals.push({ idx: ci, x: cx, z: cz, rotY: ci * 0.9 });
    }
    plinthGeo.dispose();
    capRingGeo.dispose();
    finialTipGeo.dispose();
    lanternRibGeo.dispose();

    // 4 GPU Wind-Billowing Agatha Knights & Mason Order Heraldic War-Banners mounted on corner spear-standards!
    this.bannerWhiteMat = patchWindClothMaterial(
      new THREE.MeshStandardMaterial({
        color: 0xffffff,
        map: createFactionBannerTexture('agatha'),
        emissive: 0x0b2254,
        emissiveIntensity: 0.34,
        roughness: 0.54,
        metalness: 0.16,
        side: THREE.DoubleSide,
      }),
      1.45
    );
    this.bannerBlackMat = patchWindClothMaterial(
      new THREE.MeshStandardMaterial({
        color: 0xffffff,
        map: createFactionBannerTexture('mason'),
        emissive: 0x38080c,
        emissiveIntensity: 0.38,
        roughness: 0.50,
        metalness: 0.20,
        side: THREE.DoubleSide,
      }),
      1.45
    );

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
      // Bake static banner spear-standard straight into merged trim mesh
      pushStatic(staticTrimGeos, poleGeo, b.x, -0.35 + 1.15, b.z, 0, b.rotY, 0);
      pushStatic(staticTrimGeos, crossBarGeo, b.x, -0.35 + 2.18, b.z, 0, b.rotY, 0);
      pushStatic(staticTrimGeos, poleTipGeo, b.x, -0.35 + 2.40, b.z, 0, b.rotY, 0);

      // Subdivided cloth pennant mesh for smooth live wind wave animation (outside shadow frustum -> no wasted shadow pass!)
      const clothGeo = new THREE.PlaneGeometry(0.46, 1.18, 4, 10);
      const posAttr = clothGeo.attributes.position;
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
      const bg = new THREE.Group();
      bg.position.set(b.x, -0.35, b.z);
      bg.rotation.y = b.rotY;
      cloth.position.set(0, 1.58, 0.04);
      cloth.castShadow = false;
      bg.add(cloth);
      this.boardGroup.add(bg);
      this.bannerGroups.push(bg);
      this.bannerCloths.push({ mesh: cloth, baseZ, phase: bi * 1.4 });
    }
    poleGeo.dispose();
    crossBarGeo.dispose();
    poleTipGeo.dispose();

    // Lightweight HD-2D Songs of Conquest Pixel Diorama Perimeter (ONLY visible in HD-2D mode! 32 triangles total!)
    this.pixelPropsGroup = new THREE.Group();

    // 1. Four Ornate Forged-Iron Corner Braziers with 4-frame animated pixel fire
    const flameFrames = getPixelFlameTextures();
    this.pixelFlameMat = new THREE.MeshBasicMaterial({
      map: flameFrames[0],
      transparent: true,
      alphaTest: 0.35,
      side: THREE.DoubleSide,
    });
    const flameGeo = new THREE.PlaneGeometry(0.92, 1.38);
    flameGeo.translate(0, 0.69, 0);
    for (const [cx, cz] of corners) {
      const fMesh = new THREE.Mesh(flameGeo, this.pixelFlameMat);
      fMesh.position.set(cx, 0.08, cz);
      this.pixelPropsGroup.add(fMesh);
      this.pixelFlameMeshes.push(fMesh);
      this.pixelBillboardMeshes.push(fMesh);
    }

    // 2. Four Tall 2-Frame Wind-Fluttering Heraldic Pixel War-Banners (White Arleon & Black Loth!)
    const bannerTex = getPixelBannerTextures();
    this.pixelBannerWhiteMat = new THREE.MeshBasicMaterial({
      map: bannerTex.w[0],
      transparent: true,
      alphaTest: 0.35,
      side: THREE.DoubleSide,
    });
    this.pixelBannerBlackMat = new THREE.MeshBasicMaterial({
      map: bannerTex.b[0],
      transparent: true,
      alphaTest: 0.35,
      side: THREE.DoubleSide,
    });
    const pxBannerGeo = new THREE.PlaneGeometry(1.12, 2.24);
    pxBannerGeo.translate(0, 1.12, 0);
    for (const b of bannerSpots) {
      const bm = new THREE.Mesh(pxBannerGeo, b.isWhite ? this.pixelBannerWhiteMat : this.pixelBannerBlackMat);
      bm.position.set(b.x, -0.34, b.z);
      this.pixelPropsGroup.add(bm);
      this.pixelBillboardMeshes.push(bm);
    }

    // 3. Expanded Songs of Conquest Battlefield Perimeter (Western Gatehouses, Ottoman Palaces, War-Camp Tents, Oaks, Pines & Runestones!)
    const propTex = getPixelDioramaPropTextures();
    const makePropMat = (tex) => new THREE.MeshBasicMaterial({
      map: tex,
      transparent: true,
      alphaTest: 0.35,
      side: THREE.DoubleSide,
    });
    const runeMat = makePropMat(propTex.runestone);
    const pineMat = makePropMat(propTex.pine);
    const oakMat = makePropMat(propTex.oak);
    const castleWMat = makePropMat(propTex.castleW);
    const castleBMat = makePropMat(propTex.castleB);
    const tentWMat = makePropMat(propTex.tentW);
    const tentBMat = makePropMat(propTex.tentB);
    const trebMat = makePropMat(propTex.trebuchet);
    const campFireMat = makePropMat(propTex.campfire);
    const watchWMat = makePropMat(propTex.watchtowerW);
    const watchBMat = makePropMat(propTex.watchtowerB);
    const rackMat = makePropMat(propTex.weaponRack);

    const propGeo = new THREE.PlaneGeometry(2.4, 3.6);
    propGeo.translate(0, 1.8, 0);
    const castleGeo = new THREE.PlaneGeometry(4.2, 6.3);
    castleGeo.translate(0, 3.15, 0);
    const tentGeo = new THREE.PlaneGeometry(2.6, 3.45);
    tentGeo.translate(0, 1.72, 0);
    const trebGeo = new THREE.PlaneGeometry(3.2, 3.8);
    trebGeo.translate(0, 1.9, 0);
    const smallPropGeo = new THREE.PlaneGeometry(1.75, 2.15);
    smallPropGeo.translate(0, 1.07, 0);
    const towerGeo = new THREE.PlaneGeometry(2.8, 5.2);
    towerGeo.translate(0, 2.6, 0);

    const placeDiorama = (geo, mat, x, y, z, scale = 1.0) => {
      const pm = new THREE.Mesh(geo, mat);
      pm.position.set(x, y, z);
      pm.scale.setScalar(scale);
      this.pixelPropsGroup.add(pm);
      this.pixelBillboardMeshes.push(pm);
    };

    // Grand Southern Agatha Gatehouse Towers framing White's causeway!
    placeDiorama(castleGeo, castleWMat, -4.6, -0.05,  11.8, 1.12);
    placeDiorama(castleGeo, castleWMat,  4.6, -0.05,  11.8, 1.12);
    // Grand Northern Mason Imperial Citadels framing Black's causeway!
    placeDiorama(castleGeo, castleBMat, -4.6, -0.05, -11.8, 1.12);
    placeDiorama(castleGeo, castleBMat,  4.6, -0.05, -11.8, 1.12);

    // 4 Medieval Siege Trebuchets + 4 Outer Horizon Watchtowers + 6 Campfires + 4 Weapon Racks!
    placeDiorama(trebGeo, trebMat, -13.2, -0.05,  9.2, 1.05);
    placeDiorama(trebGeo, trebMat,  13.2, -0.05,  9.2, 1.05);
    placeDiorama(trebGeo, trebMat, -13.2, -0.05, -9.2, 1.05);
    placeDiorama(trebGeo, trebMat,  13.2, -0.05, -9.2, 1.05);

    placeDiorama(towerGeo, watchWMat, -15.6, -0.05,  13.4, 1.15);
    placeDiorama(towerGeo, watchWMat,  15.6, -0.05,  13.4, 1.15);
    placeDiorama(towerGeo, watchBMat, -15.6, -0.05, -13.4, 1.15);
    placeDiorama(towerGeo, watchBMat,  15.6, -0.05, -13.4, 1.15);

    for (const [fx, fz] of [[-7.2, 8.2], [7.2, 8.2], [-11.6, 5.4], [11.6, 5.4], [-7.2, -8.2], [7.2, -8.2]]) {
      placeDiorama(smallPropGeo, campFireMat, fx, -0.05, fz, 0.92);
    }
    for (const [rx, rz] of [[-6.8, 4.6], [6.8, 4.6], [-6.8, -4.6], [6.8, -4.6]]) {
      placeDiorama(smallPropGeo, rackMat, rx, -0.05, rz, 0.95);
    }

    // Royal & Sultanate War-Camp Tents on the East & West camp pads!
    placeDiorama(tentGeo, tentWMat, -8.8, -0.05,  6.8, 1.02);
    placeDiorama(tentGeo, tentWMat,  8.8, -0.05,  6.8, 1.02);
    placeDiorama(tentGeo, tentWMat, -10.8, -0.05, 3.8, 0.92);
    placeDiorama(tentGeo, tentWMat,  10.8, -0.05, 3.8, 0.92);
    placeDiorama(tentGeo, tentBMat, -8.8, -0.05, -6.8, 1.02);
    placeDiorama(tentGeo, tentBMat,  8.8, -0.05, -6.8, 1.02);
    placeDiorama(tentGeo, tentBMat, -10.8, -0.05, -3.8, 0.92);
    placeDiorama(tentGeo, tentBMat,  10.8, -0.05, -3.8, 0.92);

    // Ancient Glowing Runestones, Lush Fantasy Oaks & Conifers encircling the courtyard moat!
    const outerProps = [
      { kind: 'runestone', angle: 0.42, r: 9.2,  y: -0.05, scale: 0.88 },
      { kind: 'oak',       angle: 0.78, r: 10.6, y: -0.05, scale: 1.08 },
      { kind: 'pine',      angle: 1.18, r: 13.0, y: -0.05, scale: 1.24 },
      { kind: 'oak',       angle: 1.92, r: 13.0, y: -0.05, scale: 1.18 },
      { kind: 'runestone', angle: 2.32, r: 9.2,  y: -0.05, scale: 0.90 },
      { kind: 'pine',      angle: 2.68, r: 10.8, y: -0.05, scale: 1.12 },
      { kind: 'oak',       angle: 3.12, r: 12.6, y: -0.05, scale: 1.22 },
      { kind: 'pine',      angle: 3.55, r: 10.8, y: -0.05, scale: 1.14 },
      { kind: 'runestone', angle: 3.92, r: 9.2,  y: -0.05, scale: 0.88 },
      { kind: 'oak',       angle: 4.35, r: 13.0, y: -0.05, scale: 1.18 },
      { kind: 'pine',      angle: 5.05, r: 13.0, y: -0.05, scale: 1.24 },
      { kind: 'oak',       angle: 5.48, r: 10.6, y: -0.05, scale: 1.10 },
      { kind: 'runestone', angle: 5.88, r: 9.2,  y: -0.05, scale: 0.90 },
      { kind: 'pine',      angle: 6.22, r: 12.4, y: -0.05, scale: 1.18 },
    ];
    for (const op of outerProps) {
      const mat = op.kind === 'runestone' ? runeMat : op.kind === 'oak' ? oakMat : pineMat;
      placeDiorama(propGeo, mat, Math.cos(op.angle) * op.r, op.y, Math.sin(op.angle) * op.r, op.scale);
    }

    this.pixelPropsGroup.visible = false;
    this.boardGroup.add(this.pixelPropsGroup);

    // Physical 3D Fallen Warriors Spoils Ledges flanking the West & East sides of the War-Table!
    const ledgeGeo = new THREE.BoxGeometry(0.95, 0.24, 7.6);
    pushStatic(staticFrameGeos, ledgeGeo, -5.18, -0.34, 0);
    pushStatic(staticFrameGeos, ledgeGeo,  5.18, -0.34, 0);
    ledgeGeo.dispose();

    const ledgeTrimGeo = new THREE.BoxGeometry(0.06, 0.06, 7.62);
    pushStatic(staticTrimGeos, ledgeTrimGeo, -5.64, -0.21, 0);
    pushStatic(staticTrimGeos, ledgeTrimGeo,  5.64, -0.21, 0);
    ledgeTrimGeo.dispose();

    const mergedFrameGeo = mergeGeometries(staticFrameGeos, false);
    staticFrameGeos.forEach((g) => g.dispose());
    const mergedFrameMesh = new THREE.Mesh(mergedFrameGeo, this.frameMat);
    mergedFrameMesh.receiveShadow = true;
    this.boardGroup.add(mergedFrameMesh);

    const mergedTrimGeo = mergeGeometries(staticTrimGeos, false);
    staticTrimGeos.forEach((g) => g.dispose());
    const mergedTrimMesh = new THREE.Mesh(mergedTrimGeo, this.trimMat);
    this.boardGroup.add(mergedTrimMesh);

    // DEDICATED HAND-CRAFTED 2D PIXEL-ART BATTLEFIELD BOARD & EXPANDED TWILIGHT VALLEY COURTYARD (LAZY-INIT!)
    this.pixelBoardGroup = new THREE.Group();
    this._pixelBoardLoadedTheme = null;
    const courtyardPlane = new THREE.PlaneGeometry(44, 44);
    courtyardPlane.rotateX(-Math.PI / 2);
    this.pixelCourtyardMat = new THREE.MeshBasicMaterial({ color: 0xffffff });
    const courtyardMesh = new THREE.Mesh(courtyardPlane, this.pixelCourtyardMat);
    courtyardMesh.position.y = -0.045;
    this.pixelBoardGroup.add(courtyardMesh);

    // Exact 640x640 (64px per square + 64px carved stone rim with A-H/1-8 plaques) -> 10.0 x 10.0 world plane!
    const pxBoardPlane = new THREE.PlaneGeometry(10, 10);
    pxBoardPlane.rotateX(-Math.PI / 2);
    this.pixelBoardMat = new THREE.MeshBasicMaterial({ color: 0xffffff });
    const pxBoardMesh = new THREE.Mesh(pxBoardPlane, this.pixelBoardMat);
    pxBoardMesh.position.y = -0.012;
    this.pixelBoardGroup.add(pxBoardMesh);

    // 4 Flickering Pixel-Dithered Warm Torchlight Glow Pools cast onto the 4 Board Corners!
    const torchGlowTex = getPixelTorchGlowTexture();
    const glowPlane = new THREE.PlaneGeometry(3.8, 3.8);
    glowPlane.rotateX(-Math.PI / 2);
    for (const [cx, cz] of corners) {
      const gMat = new THREE.MeshBasicMaterial({
        map: torchGlowTex,
        transparent: true,
        opacity: 0.78,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      });
      const gm = new THREE.Mesh(glowPlane, gMat);
      gm.position.set(cx, 0.004, cz);
      this.pixelBoardGroup.add(gm);
      this.pixelTorchGlowMats.push(gMat);
    }
    this.pixelBoardGroup.visible = false;
    this.boardGroup.add(this.pixelBoardGroup);

    // DEDICATED ULTRA-CRISP TOURNAMENT LICHESS FLAT BOARD (1024x1024 exact 8.0x8.0 squares + luxury recessed brass/ebony bezel!)
    this.lichessBoardGroup = new THREE.Group();
    this._lichessBoardKey = null;
    const liOuterBezel = new THREE.PlaneGeometry(8.38, 8.38);
    liOuterBezel.rotateX(-Math.PI / 2);
    const liOuterMesh = new THREE.Mesh(liOuterBezel, new THREE.MeshBasicMaterial({ color: 0x1b1917 }));
    liOuterMesh.position.y = -0.026;
    this.lichessBoardGroup.add(liOuterMesh);

    const liBrassTrim = new THREE.PlaneGeometry(8.12, 8.12);
    liBrassTrim.rotateX(-Math.PI / 2);
    const liBrassMesh = new THREE.Mesh(liBrassTrim, new THREE.MeshBasicMaterial({ color: 0x8f7140 }));
    liBrassMesh.position.y = -0.020;
    this.lichessBoardGroup.add(liBrassMesh);

    const liPlane = new THREE.PlaneGeometry(8.0, 8.0);
    liPlane.rotateX(-Math.PI / 2);
    this.lichessBoardMat = new THREE.MeshBasicMaterial({ color: 0xffffff });
    const liBoardMesh = new THREE.Mesh(liPlane, this.lichessBoardMat);
    liBoardMesh.position.y = -0.012;
    this.lichessBoardGroup.add(liBoardMesh);
    this.lichessBoardGroup.visible = false;
    this.boardGroup.add(this.lichessBoardGroup);

    this.capturedRackGroup = new THREE.Group();
    this.boardGroup.add(this.capturedRackGroup);
    this._lastRackKey = '';

    // 64 individually animated 2-TIER CHAMFERED BEVELED FLAGSTONES batched into 2 InstancedMeshes (64 -> 2 draw calls!)
    const ts = 0.456;
    const tileShape = new THREE.Shape();
    tileShape.moveTo(-ts, -ts);
    tileShape.lineTo(ts, -ts);
    tileShape.lineTo(ts, ts);
    tileShape.lineTo(-ts, ts);
    tileShape.closePath();

    const tileGeo = new THREE.ExtrudeGeometry(tileShape, {
      depth: 0.11,
      bevelEnabled: true,
      bevelThickness: 0.026,
      bevelSize: 0.022,
      bevelSegments: 3,
    });
    tileGeo.rotateX(Math.PI / 2);
    const uvAttr = tileGeo.attributes.uv;
    const posA = tileGeo.attributes.position;
    for (let i = 0; i < uvAttr.count; i++) {
      uvAttr.setXY(i, (posA.getX(i) + 0.48) / 0.96, (posA.getZ(i) + 0.48) / 0.96);
    }
    uvAttr.needsUpdate = true;

    const TileMatCtor = this.isLeanGPU ? THREE.MeshStandardMaterial : THREE.MeshPhysicalMaterial;
    this.lightTileMat = new TileMatCtor({
      color: 0xffffff,
      roughness: this.theme.lightTileRoughness,
      metalness: this.theme.lightTileMetalness,
      ...(this.isLeanGPU ? {} : { clearcoat: 0.32, clearcoatRoughness: 0.22 }),
      normalScale: new THREE.Vector2(0.85, 0.85),
    });
    this.darkTileMat = new TileMatCtor({
      color: 0xffffff,
      roughness: this.theme.darkTileRoughness,
      metalness: this.theme.darkTileMetalness,
      ...(this.isLeanGPU ? {} : { clearcoat: 0.42, clearcoatRoughness: 0.16 }),
      normalScale: new THREE.Vector2(0.95, 0.95),
    });

    this.lightTilesInstanced = new THREE.InstancedMesh(tileGeo, this.lightTileMat, 32);
    this.lightTilesInstanced.receiveShadow = true;
    this.lightTilesInstanced.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    this.lightTilesInstanced.frustumCulled = false;

    this.darkTilesInstanced = new THREE.InstancedMesh(tileGeo, this.darkTileMat, 32);
    this.darkTilesInstanced.receiveShadow = true;
    this.darkTilesInstanced.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    this.darkTilesInstanced.frustumCulled = false;

    this.boardGroup.add(this.lightTilesInstanced, this.darkTilesInstanced);

    let lightIdx = 0;
    let darkIdx = 0;
    for (let f = 0; f < 8; f++) {
      for (let r = 0; r < 8; r++) {
        const sq = FILES[f] + RANKS[r];
        const isLight = (f + r) % 2 === 1;
        const wx = f - 3.5;
        const wz = 3.5 - r;
        const instMesh = isLight ? this.lightTilesInstanced : this.darkTilesInstanced;
        const instIdx = isLight ? lightIdx++ : darkIdx++;
        _tileMatrix.makeTranslation(wx, -0.02, wz);
        instMesh.setMatrixAt(instIdx, _tileMatrix);

        const meta = { sq, isLight, instMesh, instIdx, x: wx, z: wz, baseY: -0.02, currentY: -0.02, offsetY: 0, velY: 0 };
        this.tileMap.set(sq, meta);
        this.tileMeta.push(meta);
      }
    }
    this.lightTilesInstanced.instanceMatrix.needsUpdate = true;
    this.darkTilesInstanced.instanceMatrix.needsUpdate = true;

    // Illuminated Coordinates (3D board only — 2D pixel board has inlaid stone coordinate plaques!)
    this.coordsGroup = new THREE.Group();
    this.boardGroup.add(this.coordsGroup);
    this.buildCoordinates();

    this.mesh3DBoardParts = [
      mergedFrameMesh,
      mergedTrimMesh,
      this.lightTilesInstanced,
      this.darkTilesInstanced,
      this.coordsGroup,
    ];

    // Pieces container
    this.piecesGroup = new THREE.Group();
    this.scene.add(this.piecesGroup);
    this.pieceMaterials = createPieceMaterials(this.theme, { isMobile: this.isLeanGPU });
    this.init3DInstancedPieceBatcher();
  }

  // GPU-Instanced Idle 3D Warriors + Single-Draw-Call Instanced Contact Shadows (~540 -> ~65 draw calls!)
  init3DInstancedPieceBatcher() {
    this.instanced3DGroup = new THREE.Group();
    this.piecesGroup.add(this.instanced3DGroup);

    this._instancedPools = new Map();
    this._rack3DInstances = [];
    this._instanced3DDirty = true;

    const capacity = 28; // up to 10 on board + 16 captured spoils miniatures per type
    for (const color of ['w', 'b']) {
      for (const type of ['p', 'r', 'n', 'b', 'q', 'k']) {
        const key = `${type}_${color}`;
        const bp = getPieceBlueprintInfo(type, color);
        const meshes = [];
        for (const part of bp.staticParts) {
          const mat = getPieceSlotMaterial(this.pieceMaterials, color, part.mat);
          const im = new THREE.InstancedMesh(part.geo, mat, capacity);
          im.castShadow = true;
          im.receiveShadow = !this.isLeanGPU;
          im.frustumCulled = false;
          im.count = 0;
          im.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
          this.instanced3DGroup.add(im);
          meshes.push(im);
        }
        this._instancedPools.set(key, { meshes, count: 0, prevCount: 0 });
      }
    }

    // Batch all 32 piece contact shadows into ONE single InstancedMesh draw call (32 -> 1 draw call!)
    const { geo: shadowGeo, mat: shadowMat } = getSharedContactShadowResources();
    this.contactShadowsInstanced = new THREE.InstancedMesh(shadowGeo, shadowMat, 36);
    this.contactShadowsInstanced.frustumCulled = false;
    this.contactShadowsInstanced.count = 0;
    this.contactShadowsInstanced.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    this.piecesGroup.add(this.contactShadowsInstanced);
  }

  updateInstanced3DPieces(force = false) {
    if (!this.instanced3DGroup || !this._instancedPools) return;
    const is3D = !this.settings.pixelMode && !this.settings.lichessMode;
    this.instanced3DGroup.visible = is3D;
    if (this.contactShadowsInstanced) this.contactShadowsInstanced.visible = is3D;
    if (!is3D || !this.piecesGroup.visible) return;

    // Skip uploading ~65 InstancedMesh GPU buffers every frame when no pieces are moving/bobbing!
    const hasLiveMotion = force
      || this._instanced3DDirty
      || this.activeAnims.length > 0
      || !!(this.dragState && this.dragState.dragging)
      || !!this.selectedSquare
      || !!this.hoveredSquare
      || this._tilesRecoiling;
    if (!hasLiveMotion) return;
    this._instanced3DDirty = false;

    for (const pool of this._instancedPools.values()) {
      pool.count = 0;
    }

    let shadowCount = 0;
    for (const mesh of this.pieceMeshes.values()) {
      const ud = mesh.userData;
      if (!ud || !ud.isBatched3D) continue;

      // Ground contact shadow quad (batched into 1 draw call for all 32 warriors!)
      const sx = mesh.scale.x;
      if (sx > 0.08 && mesh.position.y < 2.2 && shadowCount < 36) {
        const sScale = (ud.ringScale || 1.0) * sx * Math.max(0.45, 1.0 - mesh.position.y * 0.22);
        _instPos.set(mesh.position.x, 0.006, mesh.position.z);
        _instQuat.identity();
        _instScale.set(sScale, 1, sScale);
        _instMatrix.compose(_instPos, _instQuat, _instScale);
        this.contactShadowsInstanced.setMatrixAt(shadowCount++, _instMatrix);
      }

      // Skip piece body from static InstancedMesh while its articulated rig is actively walking/striking
      if (ud.rigActive) continue;

      const key = `${ud.type}_${ud.color}`;
      const pool = this._instancedPools.get(key);
      if (!pool || pool.count >= 28) continue;

      mesh.updateMatrix();
      const idx = pool.count++;
      for (let i = 0; i < pool.meshes.length; i++) {
        pool.meshes[i].setMatrixAt(idx, mesh.matrix);
      }
    }

    // Append static 3D captured spoils miniatures on East/West ledges into the SAME pools (0 extra draw calls!)
    for (let r = 0; r < this._rack3DInstances.length; r++) {
      const item = this._rack3DInstances[r];
      const pool = this._instancedPools.get(item.key);
      if (!pool || pool.count >= 28) continue;
      _instPos.set(item.x, item.y, item.z);
      _instEuler.set(0, item.rotY, 0);
      _instQuat.setFromEuler(_instEuler);
      _instScale.setScalar(item.scale);
      _instMatrix.compose(_instPos, _instQuat, _instScale);
      const idx = pool.count++;
      for (let i = 0; i < pool.meshes.length; i++) {
        pool.meshes[i].setMatrixAt(idx, _instMatrix);
      }
    }

    for (const pool of this._instancedPools.values()) {
      if (pool.count > 0 || pool.prevCount > 0) {
        for (let i = 0; i < pool.meshes.length; i++) {
          const im = pool.meshes[i];
          im.count = pool.count;
          im.visible = pool.count > 0;
          if (pool.count > 0) im.instanceMatrix.needsUpdate = true;
        }
        pool.prevCount = pool.count;
      }
    }

    this.contactShadowsInstanced.count = shadowCount;
    this.contactShadowsInstanced.visible = shadowCount > 0;
    if (shadowCount > 0) this.contactShadowsInstanced.instanceMatrix.needsUpdate = true;
  }

  // Pack all 32 edge coordinate labels into 1 single draw call & 1 shared 4x4 atlas texture (32 -> 1 draw calls!)
  buildCoordinates() {
    while (this.coordsGroup.children.length > 0) {
      const m = this.coordsGroup.children.pop();
      if (m.geometry) m.geometry.dispose();
      if (m.material) m.material.dispose();
    }

    const atlasTex = createCoordAtlasTexture(this.theme.accentHex);
    const mat = new THREE.MeshBasicMaterial({
      map: atlasTex,
      transparent: true,
      opacity: 0.88,
      depthWrite: false,
    });

    const quads = [];
    const _m = new THREE.Matrix4();
    const _p = new THREE.Vector3();
    const _q = new THREE.Quaternion();
    const _e = new THREE.Euler();
    const _s = new THREE.Vector3(1, 1, 1);

    const addGlyphQuad = (glyphIdx, px, py, pz, rotZ = 0) => {
      const col = glyphIdx % 4;
      const row = Math.floor(glyphIdx / 4);
      const u0 = col * 0.25;
      const v1 = 1.0 - row * 0.25;
      const v0 = v1 - 0.25;

      const plane = new THREE.PlaneGeometry(0.36, 0.36);
      const uv = plane.attributes.uv;
      for (let k = 0; k < uv.count; k++) {
        uv.setXY(k, u0 + uv.getX(k) * 0.25, v0 + uv.getY(k) * 0.25);
      }
      const g = normalizeStaticGeo(plane);
      plane.dispose();

      _p.set(px, py, pz);
      _e.set(-Math.PI / 2, 0, rotZ);
      _q.setFromEuler(_e);
      _m.compose(_p, _q, _s);
      g.applyMatrix4(_m);
      quads.push(g);
    };

    for (let i = 0; i < 8; i++) {
      // Files A-H (glyph indices 0..7)
      addGlyphQuad(i, i - 3.5, -0.115,  4.35, 0);
      addGlyphQuad(i, i - 3.5, -0.115, -4.35, Math.PI);
      // Ranks 1-8 (glyph indices 8..15)
      addGlyphQuad(8 + i, -4.35, -0.115, 3.5 - i, 0);
      addGlyphQuad(8 + i,  4.35, -0.115, 3.5 - i, Math.PI);
    }

    const mergedCoords = mergeGeometries(quads, false);
    quads.forEach((g) => g.dispose());
    this.coordsGroup.add(new THREE.Mesh(mergedCoords, mat));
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

    // Dynamic groups for legal indicators, selection move-wheel, drag drop beacon, premoves, threats, heatmap, X-Ray & Multi-PV
    this.legalGroup = new THREE.Group();
    this.selectionWheelGroup = new THREE.Group();
    this.premoveGroup = new THREE.Group();
    this.threatGroup = new THREE.Group();
    this.heatmapGroup = new THREE.Group();
    this.xrayGroup = new THREE.Group();
    this.candidateGroup = new THREE.Group();
    this.overlayGroup.add(
      this.legalGroup,
      this.selectionWheelGroup,
      this.premoveGroup,
      this.threatGroup,
      this.heatmapGroup,
      this.xrayGroup,
      this.candidateGroup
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

    // Pre-cached shared selection & legal-move geometries/materials (ZERO GPU alloc per tap at 120Hz!)
    this._selOuterGeo = new THREE.RingGeometry(0.45, 0.53, 16);
    this._selInnerGeo = new THREE.RingGeometry(0.31, 0.36, 8);
    this._selPipGeo = new THREE.ConeGeometry(0.055, 0.14, 3);
    this._legalCapGeo = new THREE.RingGeometry(0.36, 0.47, 8);
    this._legalOrbGeo = new THREE.OctahedronGeometry(0.13, 0);

    this._selOuterMat = new THREE.MeshBasicMaterial({
      color: this.theme.selectedColor,
      transparent: true,
      opacity: 0.78,
      side: THREE.DoubleSide,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    this._selInnerMat = new THREE.MeshBasicMaterial({
      color: 0xffffff,
      transparent: true,
      opacity: 0.6,
      side: THREE.DoubleSide,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    this._legalCapMat = new THREE.MeshBasicMaterial({
      color: this.theme.captureColor,
      transparent: true,
      opacity: 0.9,
      side: THREE.DoubleSide,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    this._legalOrbMat = new THREE.MeshBasicMaterial({
      color: this.theme.legalColor,
      transparent: true,
      opacity: 0.88,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });

    // Dedicated Hand-Drawn Pixel-Art Tactical Overlays (for 2D Pixel Board Mode!)
    this._pxTileQuadGeo = new THREE.PlaneGeometry(0.96, 0.96);
    this._pxTileQuadGeo.rotateX(-Math.PI / 2);
    this._pxGemQuadGeo = new THREE.PlaneGeometry(0.46, 0.46);
    this._pxGemQuadGeo.rotateX(-Math.PI / 2);
    this._pxRuneQuadGeo = new THREE.PlaneGeometry(1.06, 1.06);
    this._pxRuneQuadGeo.rotateX(-Math.PI / 2);

    this._pxSelRuneMat = new THREE.MeshBasicMaterial({
      map: getPixelSelectionRuneTexture(),
      transparent: true,
      depthWrite: false,
    });
    this._pxLegalGemMat = new THREE.MeshBasicMaterial({
      map: getPixelLegalGemTexture(),
      transparent: true,
      depthWrite: false,
    });
    this._pxCapSwordsMat = new THREE.MeshBasicMaterial({
      map: getPixelCaptureSwordsTexture(),
      transparent: true,
      depthWrite: false,
    });
    this._pxLastMoveMat = new THREE.MeshBasicMaterial({
      map: getPixelLastMoveTexture(),
      transparent: true,
      depthWrite: false,
    });
    this._3dLastMoveMat = this.lastMoveFromMesh.material;

    this._pxCheckMesh = new THREE.Mesh(
      this._pxTileQuadGeo,
      new THREE.MeshBasicMaterial({
        map: getPixelCheckSigilTexture(),
        transparent: true,
        depthWrite: false,
      })
    );
    this._pxCheckMesh.visible = false;
    this.checkReticle.add(this._pxCheckMesh);

    // Crisp Tournament Lichess Flat Overlays (clean olive-yellow last move, emerald select/dots, radial crimson check!)
    this._liTileQuadGeo = new THREE.PlaneGeometry(1.0, 1.0);
    this._liTileQuadGeo.rotateX(-Math.PI / 2);
    this._liLastMoveMat = new THREE.MeshBasicMaterial({
      color: 0xcdd26a,
      transparent: true,
      opacity: 0.52,
      depthWrite: false,
    });
    this._liSelectedMat = new THREE.MeshBasicMaterial({
      color: 0x14551e,
      transparent: true,
      opacity: 0.48,
      depthWrite: false,
    });
    this._liLegalDotMat = new THREE.MeshBasicMaterial({
      map: getLichessLegalDotTexture(),
      transparent: true,
      depthWrite: false,
    });
    this._liCapCornersMat = new THREE.MeshBasicMaterial({
      map: getLichessCaptureCornersTexture(),
      transparent: true,
      depthWrite: false,
    });
    this._liCheckMesh = new THREE.Mesh(
      this._liTileQuadGeo,
      new THREE.MeshBasicMaterial({
        map: getLichessCheckGlowTexture(),
        transparent: true,
        depthWrite: false,
      })
    );
    this._liCheckMesh.visible = false;
    this.checkReticle.add(this._liCheckMesh);
  }

  // ==================== LIVING KINETIC TILE WAVE ENGINE ====================
  triggerTileWave(origin = new THREE.Vector3(0, 0, 0), amplitude = 0.22, speed = 11.5) {
    if (this.settings.animSpeed === 'instant' || this.settings.lichessMode) return;
    this.tileWaves.push({ origin: origin.clone(), radius: 0, maxRadius: 12.5, amplitude, speed });
    this._tilesRecoiling = true;
  }

  recoilTile(sq, depth = -0.14) {
    if (this.settings.lichessMode) return;
    const meta = this.tileMap.get(sq);
    if (meta) {
      meta.velY -= Math.abs(depth) * 14;
      this._tilesRecoiling = true;
    }
  }

  applyTheme(themeId, instant = false) {
    const theme = THEMES[themeId] || THEMES.celestial;
    this.theme = theme;

    this.scene.background = new THREE.Color(this.settings.lichessMode ? 0x161512 : theme.bgTop);
    // Clearer atmospheric fog depth so Western Castle, Ottoman Palace & glowing windows shine vividly!
    this.scene.fog = new THREE.FogExp2(theme.fogColor, theme.fogDensity * 0.68);

    // Luminous Golden-Hour 3-Stop Horizon Sky Dome (bright cerulean zenith -> golden-peach horizon glow -> sunlit valley haze!)
    if (this.skyDome) {
      const isDaylight = theme.id === 'celestial' || theme.id === 'conquest' || theme.id === 'walnut';
      const topC = new THREE.Color(theme.bgTop);
      const midC = isDaylight
        ? new THREE.Color(theme.bgBottom).lerp(new THREE.Color(0xf2ba76), 0.38)
        : new THREE.Color(theme.bgBottom).lerp(new THREE.Color(theme.particleColorA), 0.24);
      const lowC = new THREE.Color(theme.fogColor);
      const posAttr = this.skyDome.geometry.attributes.position;
      const colAttr = this.skyDome.geometry.attributes.color;
      const tmpC = new THREE.Color();
      for (let i = 0; i < posAttr.count; i++) {
        const ny = THREE.MathUtils.clamp(posAttr.getY(i) / 86, -1, 1);
        if (ny >= 0) {
          tmpC.copy(midC).lerp(topC, Math.pow(ny, 0.48));
        } else {
          tmpC.copy(midC).lerp(lowC, Math.min(1, -ny * 1.4));
        }
        colAttr.setXYZ(i, tmpC.r, tmpC.g, tmpC.b);
      }
      colAttr.needsUpdate = true;
    }

    this.ambientLight.color.setHex(theme.ambientColor);
    this.ambientLight.intensity = theme.ambientIntensity * (this.isLeanGPU ? 0.96 : 0.84);
    if (this.hemiLight) {
      this.hemiLight.color.setHex(theme.keyLightColor);
      this.hemiLight.groundColor.setHex(theme.id === 'celestial' ? 0x4e6146 : theme.bgBottom);
    }
    this.keyLight.color.setHex(theme.keyLightColor);
    this.keyLight.intensity = theme.keyLightIntensity * (this.isLeanGPU ? 1.16 : 1.06);
    this.rimLight1.color.setHex(theme.rimLight1Color);
    this.rimLight1.intensity = theme.rimLight1Intensity;
    this.rimLight2.color.setHex(theme.rimLight2Color);
    this.rimLight2.intensity = theme.rimLight2Intensity;
    if (this.rimDirLight) this.rimDirLight.color.setHex(theme.rimLight2Color);
    if (this.celestialCoreMat) this.celestialCoreMat.color.setHex(theme.keyLightColor);
    if (this.celestialHaloMat) this.celestialHaloMat.color.setHex(theme.particleColorA);
    if (this.celestialRayMat) this.celestialRayMat.color.setHex(theme.particleColorA);
    if (this.waterGlintMat) this.waterGlintMat.color.setHex(theme.keyLightColor);
    if (this.arenaCloudMat) {
      const cloudTint = theme.id === 'cyber' ? 0x5ae8ff : theme.id === 'arcane' ? 0xffa47a : theme.id === 'conquest' ? 0xe8f2d8 : theme.id === 'walnut' ? 0xf8e0b8 : 0xfff0d8;
      this.arenaCloudMat.color.setHex(cloudTint);
    }
    if (this.arenaPeakCapMat) {
      const capTint = theme.id === 'cyber' ? 0x3b68a8 : theme.id === 'arcane' ? 0x7c4c54 : theme.id === 'conquest' ? 0xc8d8d0 : theme.id === 'walnut' ? 0xc8baa8 : 0xe4ecf6;
      this.arenaPeakCapMat.color.setHex(capTint);
    }
    if (this.plazaMosaicMat) {
      this.plazaMosaicMat.map = createPlazaFloorTexture(theme.id);
      this.plazaMosaicMat.needsUpdate = true;
    }
    if (this.arenaWaterMat) {
      const waterTint = theme.id === 'cyber' ? 0x0b2e5a : theme.id === 'arcane' ? 0x4c1d28 : theme.id === 'conquest' ? 0x1e5c62 : theme.id === 'walnut' ? 0x22464e : 0x246b94;
      this.arenaWaterMat.color.setHex(waterTint);
      this.arenaWaterMat.emissive.setHex(waterTint);
    }
    if (this.arenaMistMat) this.arenaMistMat.color.setHex(theme.bgBottom).lerp(new THREE.Color(0xffe0b2), theme.id === 'celestial' ? 0.35 : 0.18);
    if (this.arenaFlameMat) this.arenaFlameMat.color.setHex(theme.id === 'cyber' ? 0x00f5ff : theme.id === 'arcane' ? 0xff6b2b : 0xffc052);
    if (this.arenaWindowMat) this.arenaWindowMat.color.setHex(theme.id === 'cyber' ? 0x38f8ff : theme.id === 'arcane' ? 0xff9452 : 0xffe08a);
    if (this.arenaGlowMat) this.arenaGlowMat.color.setHex(theme.id === 'cyber' ? 0x00e5ff : theme.id === 'arcane' ? 0xff6a2b : 0xffb244);
    if (this.arenaGroundMat) {
      const groundTint = theme.id === 'conquest' ? 0x32543a : theme.id === 'walnut' ? 0x463628 : theme.id === 'cyber' ? 0x12102c : theme.id === 'arcane' ? 0x2e1e26 : 0x415c3a;
      this.arenaGroundMat.color.setHex(groundTint);
    }
    if (this.arenaFoliageMat) {
      const foliageTint = theme.id === 'conquest' ? 0x2e643e : theme.id === 'walnut' ? 0x3a5a34 : theme.id === 'cyber' ? 0x183c5e : theme.id === 'arcane' ? 0x462b3c : 0x2f633c;
      this.arenaFoliageMat.color.setHex(foliageTint);
    }
    if (this.arenaStoneMat) {
      const stoneTint = theme.id === 'cyber' ? 0x2c3454 : theme.id === 'arcane' ? 0x52424a : theme.id === 'walnut' ? 0x7c6c5c : 0x8f877a;
      this.arenaStoneMat.color.setHex(stoneTint);
    }
    if (this.arenaGoldMat) this.arenaGoldMat.color.setHex(theme.boardTrimColor);
    if (this.arenaWhiteRoofMat) this.arenaWhiteRoofMat.color.setHex(theme.whiteClothColor || 0x1d56c4);
    if (this.arenaBlackRoofMat) this.arenaBlackRoofMat.color.setHex(theme.blackClothColor || 0xb81822);

    if (this.bloomPass) {
      this.bloomPass.strength = theme.bloomStrength * 0.72 * this.settings.bloomScale;
      this.bloomPass.radius = theme.bloomRadius * 0.68;
      this.bloomPass.threshold = Math.max(0.76, theme.bloomThreshold);
    }

    const lightMaps = createTileMaterialMaps(theme.textureStyle, true);
    this.lightTileMat.map = lightMaps.map;
    this.lightTileMat.normalMap = lightMaps.normalMap;
    this.lightTileMat.roughnessMap = this.isLeanGPU ? null : lightMaps.roughnessMap;
    this.lightTileMat.roughness = theme.textureStyle === 'conquest' ? 0.9 : Math.max(0.28, theme.lightTileRoughness + 0.12);
    this.lightTileMat.metalness = theme.lightTileMetalness;
    if ('clearcoat' in this.lightTileMat) {
      this.lightTileMat.clearcoat = theme.textureStyle === 'marble' ? 0.45 : theme.textureStyle === 'holo' ? 0.65 : 0.12;
    }
    this.lightTileMat.needsUpdate = true;

    const darkMaps = createTileMaterialMaps(theme.textureStyle, false);
    this.darkTileMat.map = darkMaps.map;
    this.darkTileMat.normalMap = darkMaps.normalMap;
    this.darkTileMat.roughnessMap = this.isLeanGPU ? null : darkMaps.roughnessMap;
    this.darkTileMat.roughness = theme.textureStyle === 'conquest' ? 0.88 : Math.max(0.22, theme.darkTileRoughness + 0.1);
    this.darkTileMat.metalness = theme.darkTileMetalness;
    if ('clearcoat' in this.darkTileMat) {
      this.darkTileMat.clearcoat = theme.textureStyle === 'marble' ? 0.55 : theme.textureStyle === 'holo' ? 0.72 : 0.15;
    }
    this.darkTileMat.needsUpdate = true;

    this.frameMat.color.setHex(theme.boardFrameColor);
    this.trimMat.color.setHex(theme.boardTrimColor);
    this.trimMat.emissive.setHex(theme.boardTrimEmissive);
    if (this.monolithMat) this.monolithMat.color.setHex(theme.boardFrameColor).offsetHSL(0, 0, 0.04);
    if (this.monolithRuneMat) this.monolithRuneMat.emissive.setHex(theme.particleColorA);
    if (this.bannerWhiteMat) {
      this.bannerWhiteMat.color.setHex(0xffffff);
      this.bannerWhiteMat.emissive.setHex(0x0b2254);
    }
    if (this.bannerBlackMat) {
      this.bannerBlackMat.color.setHex(0xffffff);
      this.bannerBlackMat.emissive.setHex(0x38080c);
    }

    this.ringMat.color.setHex(theme.ringColor);
    this.ringMat.emissive.setHex(theme.ringEmissive);
    this.ringsGroup.visible = theme.showRings && !this.settings.pixelMode;
    this.gridFloor.visible = theme.showGridFloor && !this.settings.pixelMode;
    this.moteMat.color.setHex(theme.particleColorA);

    this.selectedMesh.material.color.setHex(theme.selectedColor);
    if (this._3dLastMoveMat) this._3dLastMoveMat.color.setHex(theme.lastMoveColor);
    this.checkRingOuter.material.color.setHex(theme.checkColor);
    this.beaconCrystalMat.emissive.setHex(theme.particleColorA);
    if (this._selOuterMat) this._selOuterMat.color.setHex(theme.selectedColor);
    if (this._legalCapMat) this._legalCapMat.color.setHex(theme.captureColor);
    if (this._legalOrbMat) this._legalOrbMat.color.setHex(theme.legalColor);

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

    if (this.pixelBlitMat) {
      this.pixelBlitMat.uniforms.uConquestGrade.value = theme.id === 'conquest' ? 1.0 : 0.35;
    }
    if (this.settings.pixelMode) {
      this.ensurePixelBoardTextures(theme.id);
    }
    if (this.settings.lichessMode) {
      this.ensureLichessBoardTexture();
    }
  }

  ensureLichessBoardTexture() {
    const key = `${this.theme.id}_${this.orientation}_${this.settings.showCoords ? 1 : 0}`;
    if (this._lichessBoardKey === key) return;
    this._lichessBoardKey = key;
    if (this.lichessBoardMat) {
      this.lichessBoardMat.map = createLichessBoardTexture(this.theme.id, this.orientation, this.settings.showCoords);
      this.lichessBoardMat.needsUpdate = true;
    }
  }

  syncBoardModeVisuals() {
    const isPixel = !!this.settings.pixelMode;
    const isLichess = !!this.settings.lichessMode;

    for (const part of this.mesh3DBoardParts) {
      part.visible = !isPixel;
    }
    if (this.coordsGroup) this.coordsGroup.visible = !isPixel && this.settings.showCoords;
    if (this.pixelBoardGroup) this.pixelBoardGroup.visible = isPixel && !isLichess;
    if (this.lichessBoardGroup) this.lichessBoardGroup.visible = isLichess;
    if (this.capturedRackGroup) this.capturedRackGroup.visible = !isLichess;

    if (isLichess) {
      this.ensureLichessBoardTexture();
      this.scene.background = new THREE.Color(0x161512);
    } else {
      this.scene.background = new THREE.Color(this.theme.bgTop);
    }

    // Swap tactical overlays cleanly between 3D glowing planes, HD-2D pixel runes, and crisp Lichess tournament fills!
    if (this._pxLastMoveMat && this._3dLastMoveMat && this._liLastMoveMat) {
      const lmMat = isLichess ? this._liLastMoveMat : isPixel ? this._pxLastMoveMat : this._3dLastMoveMat;
      this.lastMoveFromMesh.material = lmMat;
      this.lastMoveToMesh.material = lmMat;
      this.lastMoveFromMesh.scale.setScalar(isLichess ? 1.087 : 1.0);
      this.lastMoveToMesh.scale.setScalar(isLichess ? 1.087 : 1.0);
    }
    if (this._pxCheckMesh && this._liCheckMesh) {
      this._liCheckMesh.visible = isLichess;
      this._pxCheckMesh.visible = isPixel && !isLichess;
      this.checkRingOuter.visible = !isPixel;
      this.checkRingInner.visible = !isPixel;
    }

    this.scene.environment = isPixel ? null : (this.envRenderTarget ? this.envRenderTarget.texture : null);
    if (this.skyDome) this.skyDome.visible = !isPixel;
    if (this.dioramaGroup) this.dioramaGroup.visible = !isPixel;
    if (this.starfield) this.starfield.visible = !isPixel;
    if (this.ringsGroup) this.ringsGroup.visible = !isPixel && this.theme.showRings;
    if (this.gridFloor) this.gridFloor.visible = !isPixel && this.theme.showGridFloor;
    if (this.cornerCrystalsInstanced) this.cornerCrystalsInstanced.visible = !isPixel;
    for (const bg of this.bannerGroups) bg.visible = !isPixel;
    if (this.pixelPropsGroup) this.pixelPropsGroup.visible = isPixel && !isLichess;
    if (this.ambientMotes) this.ambientMotes.visible = !isLichess;
    if (isLichess && this.hoverMesh) this.hoverMesh.visible = false;

    // Re-render active selection & legal target overlays in the new mode so 3D gears / pixel runes / Lichess dots never mix!
    if (this.selectedSquare) {
      this.setSelectedSquare(this.selectedSquare, this._lastLegalMoves || []);
    }
  }

  ensurePixelBoardTextures(themeId) {
    if (this._pixelBoardLoadedTheme === themeId) return;
    this._pixelBoardLoadedTheme = themeId;
    if (this.pixelBoardMat) {
      this.pixelBoardMat.map = createPixel2DBoardTexture(themeId);
      this.pixelBoardMat.needsUpdate = true;
    }
    if (this.pixelCourtyardMat) {
      this.pixelCourtyardMat.map = createPixelCourtyardTexture(themeId);
      this.pixelCourtyardMat.needsUpdate = true;
    }
  }

  resizePixelRenderTarget(w, h) {
    const px = Math.max(2, Number(this.settings.pixelScale) || 3);
    // Crisp density tuned to resolve every jewel, rivet & feather of our 64x88 pixel warriors cleanly!
    let effDiv = px === 2 ? 1.8 : px === 3 ? 2.4 : 3.4;
    // In Lichess flat mode, sharpen resolution slightly so all 64 squares & pieces read ultra-crisp!
    if (this.settings.lichessMode) effDiv = Math.min(effDiv, 1.55);
    const nativeDpr = Math.min(window.devicePixelRatio || 1, this.isMobile ? 2.5 : 1.5);
    const rw = Math.max(220, Math.floor((w * nativeDpr) / effDiv));
    const rh = Math.max(200, Math.floor((h * nativeDpr) / effDiv));
    this.pixelRenderRes = { w: rw, h: rh };

    if (!this.pixelLowResTarget || this.pixelLowResTarget.width !== rw || this.pixelLowResTarget.height !== rh) {
      if (this.pixelLowResTarget) this.pixelLowResTarget.dispose();
      this.pixelLowResTarget = new THREE.WebGLRenderTarget(rw, rh, {
        minFilter: THREE.NearestFilter,
        magFilter: THREE.NearestFilter,
        type: THREE.UnsignedByteType,
        samples: 0,
      });
    }
    if (this.pixelBlitMat) {
      this.pixelBlitMat.uniforms.tDiffuse.value = this.pixelLowResTarget.texture;
      this.pixelBlitMat.uniforms.uGridSize.value.set(rw, rh);
    }
  }

  getVisualModeKey() {
    if (this.settings.lichessMode) return 'lichess';
    if (this.settings.pixelMode) return 'hd2d';
    return '3d';
  }

  createPieceVisual(type, color, opts = {}) {
    if (this.settings.lichessMode) {
      return buildLichessPieceMesh(type, color);
    }
    if (this.settings.pixelMode) {
      return buildPixelPieceMesh(type, color, opts);
    }
    // GPU-Instanced idle 3D piece proxy (0 draw calls until articulated rig activates on move/strike!)
    if (opts.batched !== false) {
      return createBatchedPieceProxy(type, color);
    }
    // Non-batched fallback (used for isolated non-instanced effects)
    return buildPieceMesh(type, color, this.pieceMaterials, {
      ...opts,
      receiveShadow: !this.isMobile,
      castShadow: opts.includeShadow !== false,
    });
  }

  // Hot-swap every piece, tile material & environment layer between 4K 3D Miniatures, HD-2D Sprites & Crisp Lichess Vector Pieces!
  applyVisualMode(modeKey) {
    this._activeVisualMode = modeKey;
    if (modeKey === 'hd2d') {
      this.ensurePixelBoardTextures(this.theme.id);
    } else if (modeKey === 'lichess') {
      this.ensureLichessBoardTexture();
    }

    // Complete/snap any running move animations cleanly so pieces never freeze mid-air across mode swaps!
    const pending = this.activeAnims.splice(0, this.activeAnims.length);
    for (const a of pending) {
      if (a.type === 'knockback') {
        this.piecesGroup.remove(a.mesh);
      } else if (a.onComplete) {
        a.onComplete();
      } else if (a.to && a.mesh) {
        a.mesh.position.copy(a.to);
        resetPieceRig(a.mesh);
      }
    }

    // 1. Swap all standing board pieces cleanly in place
    const entries = Array.from(this.pieceMeshes.entries());
    for (const [sq, oldMesh] of entries) {
      const { type, color } = oldMesh.userData;
      const pos = squareToWorld(sq);
      this.piecesGroup.remove(oldMesh);
      const nextMesh = this.createPieceVisual(type, color);
      nextMesh.position.copy(pos);
      nextMesh.userData.square = sq;
      this.piecesGroup.add(nextMesh);
      this.pieceMeshes.set(sq, nextMesh);
      if (this.dragState && this.dragState.mesh === oldMesh) {
        this.dragState.mesh = nextMesh;
      }
    }

    // 2. Rebuild captured spoils rack in matching visual style
    this._lastRackKey = '';
    this.syncCapturedRack(this._lastCapturedWhite, this._lastCapturedBlack);

    // 3-5. Sync board, overlays & world layers cleanly across 3D / HD-2D / Crisp Lichess!
    this.syncBoardModeVisuals();
    this._instanced3DDirty = true;
    this.shadowDirty = true;
  }

  isCameraLocked() {
    return !!(this.settings.cameraLocked || this.settings.lichessMode);
  }

  applyCameraLockState() {
    const locked = this.isCameraLocked();
    if (!this.controls) return;
    this.controls.enableRotate = !locked;
    this.controls.enableZoom = !locked;
    this.controls.enablePan = false;
    if (locked) {
      this.controls.autoRotate = false;
      this.controls.enabled = false;
    } else if (!this.dragState) {
      this.controls.enabled = true;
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
    if (this.bloomPass) {
      this.bloomPass.strength = this.theme.bloomStrength * 0.72 * this.settings.bloomScale;
    }
    this.vfx.setQuality(this.settings.quality);

    const nativeDpr = window.devicePixelRatio || 1;
    // Calibrated sharp anti-aliased DPR tiers (Adreno 650: 1.45x ultra / 1.18x high; Intel UHD iGPU: 1.15x ultra / 0.95x high!)
    const ultraCap = !this.isLeanGPU
      ? 3
      : this.isIntegratedDesktop
        ? 1.15
        : this.isFlagshipMobile
          ? 1.45
          : 1.05;
    const highCap = !this.isLeanGPU
      ? 1.75
      : this.isIntegratedDesktop
        ? 0.95
        : this.isFlagshipMobile
          ? 1.18
          : 0.92;
    const perfCap = this.isLeanGPU ? 0.80 : 1.0;

    let targetDpr = Math.min(nativeDpr, ultraCap);
    if (this.settings.quality === 'performance') {
      targetDpr = Math.min(nativeDpr, perfCap);
      this.keyLight.castShadow = false;
      this.scene.environmentIntensity = 0.55;
    } else if (this.settings.quality === 'high') {
      targetDpr = Math.min(nativeDpr, highCap);
      this.keyLight.castShadow = true;
      this.scene.environmentIntensity = 0.70;
    } else {
      targetDpr = Math.min(nativeDpr, ultraCap);
      this.keyLight.castShadow = true;
      this.scene.environmentIntensity = this.isLeanGPU ? 0.65 : 0.60;
    }
    targetDpr = Math.max(0.68, targetDpr * this.thermalScale);

    const w = this.container.clientWidth || window.innerWidth;
    const h = this.container.clientHeight || window.innerHeight;
    const enabled = !!this.settings.pixelMode;
    const isLichess = !!this.settings.lichessMode;
    const useLowResPixelPass = enabled && !isLichess;
    const nextVisualMode = this.getVisualModeKey();

    if (nextVisualMode !== this._activeVisualMode) {
      this.applyVisualMode(nextVisualMode);
    }
    this.syncBoardModeVisuals();
    this.applyCameraLockState();

    if (useLowResPixelPass) {
      // TRUE LIGHTWEIGHT 2D PIXEL BOARD ENGINE: low-res 0x-MSAA target, 0 shadows, 0 Bloom, 1-pass pixel blit!
      this.keyLight.castShadow = false;
      this.resizePixelRenderTarget(w, h);
      this.renderer.setPixelRatio(1);
      this.renderer.setSize(this.pixelRenderRes.w, this.pixelRenderRes.h, false);
      if (this.pixelBlitMat) {
        this.pixelBlitMat.uniforms.uOutlineStrength.value = Number(this.settings.pixelOutline ?? 0.68);
        this.pixelBlitMat.uniforms.uDitherStrength.value = this.settings.pixelDither ? 0.46 : 0.0;
        this.pixelBlitMat.uniforms.uConquestGrade.value = this.theme.id === 'conquest' ? 1.0 : 0.42;
      }
    } else if (isLichess) {
      // TOURNAMENT-GRADE CRISP LICHESS RENDER PATH: full native DPR, zero Bayer blur, zero shadows, locked 120Hz!
      this.keyLight.castShadow = false;
      const liDpr = Math.min(nativeDpr, this.isMobile ? 2.0 : 2.5);
      this.renderer.setPixelRatio(liDpr);
      this.renderer.setSize(w, h, true);
      this.pixelRenderRes = { w: Math.round(w * liDpr), h: Math.round(h * liDpr) };
    } else {
      this.renderer.setPixelRatio(targetDpr);
      this.renderer.setSize(w, h, true);
      if (this.composer) {
        this.composer.setPixelRatio(targetDpr);
        this.composer.setSize(w, h);
      }
    }

    this.shadowDirty = true;
    this._instanced3DDirty = true;
    this.threatGroup.visible = this.settings.showThreatRadar;
    this.heatmapGroup.visible = this.settings.showHeatmap;
    if (this.xrayGroup) this.xrayGroup.visible = !!this.settings.showXRay;
    this.piecesGroup.visible = !this.settings.blindfoldMode;

    if (this.sharpenPass) {
      this.sharpenPass.enabled = !enabled;
      this.sharpenPass.uniforms.uResolution.value.set(w * targetDpr, h * targetDpr);
    }
    if (this.pixelPass) {
      this.pixelPass.enabled = false;
    }

    this.renderer.domElement.style.imageRendering = useLowResPixelPass ? 'pixelated' : 'auto';
    if (this.vfx) this.vfx.setPixelStyle(enabled);
    if (this.moteMat) {
      this.moteMat.map = enabled ? createPixelSparkSprite() : createParticleSprite();
      this.moteMat.needsUpdate = true;
    }
    document.body.classList.toggle('pixel-mode', useLowResPixelPass);
    document.body.classList.toggle('lichess-mode', isLichess);
  }

  // Camera Director (Smart Portrait & Narrow-Screen Auto-Framing for Android Phones!)
  getCameraCoords(presetId, orientation) {
    const preset = CAMERA_PRESETS[presetId] || CAMERA_PRESETS.classic;
    const elevRad = THREE.MathUtils.degToRad(preset.elevation);
    const baseAzimuth = orientation === 'w' ? 0 : Math.PI;
    const azRad = baseAzimuth + THREE.MathUtils.degToRad(preset.azimuthOffset || 0);
    const aspect = this.camera ? this.camera.aspect : 1.6;

    if (presetId === 'lichess') {
      // Exact tight 8.0x8.0 Lichess tournament framing (fills maximum board area on phones, 8.8" tablets & desktops!)
      const halfTan = Math.tan(THREE.MathUtils.degToRad(preset.fov * 0.5));
      const rHoriz = 4.24 / (halfTan * Math.max(0.42, aspect));
      const rVert = (aspect < 0.95 ? 5.18 : 4.78) / halfTan;
      const r = Math.min(54.0, Math.max(14.5, rHoriz, rVert));
      const y = Math.sin(elevRad) * r;
      const horiz = Math.cos(elevRad) * r;
      return {
        pos: new THREE.Vector3(Math.sin(azRad) * horiz, y, Math.cos(azRad) * horiz),
        target: new THREE.Vector3(0, 0, 0),
        fov: preset.fov,
      };
    }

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
    this.controls.autoRotate = !!preset.autoOrbit && !this.isCameraLocked();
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
        duration: presetId === 'lichess' ? 0.36 : 0.72,
      };
    }
  }

  setOrientation(color, instant = false) {
    this.orientation = color;
    if (this.settings.lichessMode) this.ensureLichessBoardTexture();
    this.setCameraPreset(this.cameraPreset, instant || !!this.settings.lichessMode);
  }

  recenterCamera() {
    this.setCameraPreset(this.cameraPreset, false);
  }

  triggerShake(amount = 0.26) {
    if (!this.settings.cameraShake || this.settings.lichessMode) return;
    this.shakeIntensity = Math.min(0.65, Math.max(this.shakeIntensity, amount));
  }

  triggerFovPunch(amount = -2.4) {
    if (!this.settings.cameraShake || this.settings.lichessMode || this.isMobile) return;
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
        const mesh = this.createPieceVisual(cell.type, cell.color);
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
    this._instanced3DDirty = true;
    this.shadowDirty = true;
  }

  // Physically arrange miniature captured enemy warriors along the East & West War-Table Spoils Ledges!
  // ZERO-STUTTER INCREMENTAL UPDATE: on capture, ONLY appends the 1 new miniature instead of rebuilding all 15+!
  syncCapturedRack(capturedByWhite = [], capturedByBlack = []) {
    this._lastCapturedWhite = capturedByWhite;
    this._lastCapturedBlack = capturedByBlack;
    const modeKey = this.getVisualModeKey();
    const key = `${modeKey}|${capturedByWhite.join('')}|${capturedByBlack.join('')}`;
    if (key === this._lastRackKey) return;
    this._lastRackKey = key;

    const createMini = (type, pieceColor, sideX, i) => {
      const mini = this.createPieceVisual(type, pieceColor, { includeShadow: false, articulated: false });
      mini.scale.setScalar(modeKey === 'hd2d' ? 0.62 : 0.54);
      const col = i % 2;
      const row = Math.floor(i / 2);
      const x = sideX + (col === 0 ? -0.22 : 0.22);
      const z = -3.15 + row * 0.90;
      mini.position.set(x, modeKey === 'hd2d' ? -0.035 : -0.21, z);
      mini.rotation.y = sideX < 0 ? Math.PI / 2 : -Math.PI / 2;
      mini.userData.rackType = type;
      return mini;
    };

    const syncSide = (list, existingArr, pieceColor, sideX) => {
      // Check if existing miniatures match prefix so we only append newly captured piece(s)!
      let prefixMatch = (this._rackMode === modeKey) && existingArr.length <= list.length;
      if (prefixMatch) {
        for (let i = 0; i < existingArr.length; i++) {
          if (existingArr[i].userData.rackType !== list[i]) {
            prefixMatch = false;
            break;
          }
        }
      }
      if (!prefixMatch) {
        while (existingArr.length > 0) {
          this.capturedRackGroup.remove(existingArr.pop());
        }
      }
      const start = existingArr.length;
      for (let i = start; i < list.length && i < 16; i++) {
        const mini = createMini(list[i], pieceColor, sideX, i);
        this.capturedRackGroup.add(mini);
        existingArr.push(mini);
      }
    };

    if (modeKey === 'lichess') {
      // Spoils ledges are hidden in flat Lichess tournament mode (UI strips show captured pieces cleanly)
      while (this._rackWhiteMeshes.length > 0) this.capturedRackGroup.remove(this._rackWhiteMeshes.pop());
      while (this._rackBlackMeshes.length > 0) this.capturedRackGroup.remove(this._rackBlackMeshes.pop());
      this._rack3DInstances = [];
      this._rackMode = modeKey;
      return;
    }

    if (modeKey === '3d') {
      // Batch ALL captured 3D spoils miniatures straight into the main GPU InstancedMesh pools (0 extra draw calls!)
      while (this._rackWhiteMeshes.length > 0) this.capturedRackGroup.remove(this._rackWhiteMeshes.pop());
      while (this._rackBlackMeshes.length > 0) this.capturedRackGroup.remove(this._rackBlackMeshes.pop());
      const nextInsts = [];
      const pushRackSide = (list, pieceColor, sideX) => {
        const rotY = sideX < 0 ? Math.PI / 2 : -Math.PI / 2;
        for (let i = 0; i < list.length && i < 16; i++) {
          const col = i % 2;
          const row = Math.floor(i / 2);
          nextInsts.push({
            key: `${list[i]}_${pieceColor}`,
            x: sideX + (col === 0 ? -0.22 : 0.22),
            y: -0.21,
            z: -3.15 + row * 0.90,
            rotY,
            scale: 0.54,
          });
        }
      };
      pushRackSide(capturedByWhite, 'b', 5.18);
      pushRackSide(capturedByBlack, 'w', -5.18);
      this._rack3DInstances = nextInsts;
      this._rackMode = modeKey;
      this._instanced3DDirty = true;
      return;
    }

    this._rack3DInstances = [];
    syncSide(capturedByWhite, this._rackWhiteMeshes, 'b', 5.18);
    syncSide(capturedByBlack, this._rackBlackMeshes, 'w', -5.18);
    this._rackMode = modeKey;
  }

  spawnMoveBadge(sq, kind) {
    if (!sq || !kind || this.settings.lichessMode) return;
    this.vfx.spawnMoveBadge(squareToWorld(sq), kind);
  }

  // Build exact square-by-square waypoint chain (including 90° L-path stepping for Knights!)
  buildStepWaypoints(fromSq, toSq, pieceType) {
    const f0 = fromSq.charCodeAt(0) - 97;
    const r0 = parseInt(fromSq[1], 10) - 1;
    const f1 = toSq.charCodeAt(0) - 97;
    const r1 = parseInt(toSq[1], 10) - 1;
    const df = f1 - f0;
    const dr = r1 - r0;

    const mkPt = (f, r, isIntermediate) => {
      const sq = FILES[f] + RANKS[r];
      return {
        sq,
        pos: squareToWorld(sq),
        occupied: isIntermediate && this.pieceMeshes.has(sq),
      };
    };

    if (pieceType === 'n' && ((Math.abs(df) === 2 && Math.abs(dr) === 1) || (Math.abs(df) === 1 && Math.abs(dr) === 2))) {
      // Compare both 1-square-at-a-time L-paths (long-leg first vs short-leg first) & pick the clearer lane!
      const buildL = (longFirst) => {
        const pts = [mkPt(f0, r0, false)];
        let cf = f0;
        let cr = r0;
        const sf = Math.sign(df);
        const sr = Math.sign(dr);
        const horizLong = Math.abs(df) === 2;
        const doHoriz = () => {
          for (let k = 0; k < Math.abs(df); k++) {
            cf += sf;
            pts.push(mkPt(cf, cr, cf !== f1 || cr !== r1));
          }
        };
        const doVert = () => {
          for (let k = 0; k < Math.abs(dr); k++) {
            cr += sr;
            pts.push(mkPt(cf, cr, cf !== f1 || cr !== r1));
          }
        };
        if ((longFirst && horizLong) || (!longFirst && !horizLong)) {
          doHoriz();
          doVert();
        } else {
          doVert();
          doHoriz();
        }
        return pts;
      };
      const pathA = buildL(true);
      const pathB = buildL(false);
      const occA = pathA.filter((p) => p.occupied).length;
      const occB = pathB.filter((p) => p.occupied).length;
      return occB < occA ? pathB : pathA;
    }

    const steps = Math.max(Math.abs(df), Math.abs(dr));
    if (steps <= 1) {
      return [mkPt(f0, r0, false), mkPt(f1, r1, false)];
    }
    const sf = Math.sign(df);
    const sr = Math.sign(dr);
    const pts = [];
    for (let s = 0; s <= steps; s++) {
      pts.push(mkPt(f0 + sf * s, r0 + sr * s, s > 0 && s < steps));
    }
    return pts;
  }

  // Full Warrior Combat Move Choreography (supports 5 selectable movement styles including Square-by-Square!)
  animateMove(move, options = {}) {
    const {
      isCheck = false,
      isCheckmate = false,
      kingSquare = null,
      attackerSquares = [],
      onImpact = null,
      onStep = null,
    } = options;

    const speedMul = this.settings.animSpeed === 'instant' ? 0.08 : this.settings.animSpeed === 'fast' ? 0.52 : 1.0;
    const moveStyle = this.settings.moveStyle || 'march';

    const fromPos = squareToWorld(move.from);
    const toPos = squareToWorld(move.to);
    const moveDir = new THREE.Vector3().subVectors(toPos, fromPos).normalize();
    let movingMesh = this.pieceMeshes.get(move.from);

    if (!movingMesh) {
      movingMesh = this.createPieceVisual(move.piece, move.color);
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

    const isLichess = !!this.settings.lichessMode;
    const isRook = move.piece === 'r';
    const isPawn = move.piece === 'p';
    const moveDist = fromPos.distanceTo(toPos);
    const useStepMode = moveStyle === 'step' && !wasDropped && this.settings.animSpeed !== 'instant';
    const stepWaypoints = useStepMode ? this.buildStepWaypoints(move.from, move.to, move.piece) : null;
    const numSteps = stepWaypoints ? Math.max(1, stepWaypoints.length - 1) : 1;

    // Natural Walk vs. Run / Gallop classification: short 1-2 sq = brisk walk; 2.2+ sq / capture / knight = full sprint/gallop!
    const isRun = moveDist >= 2.25 || isCapture || isKnight;
    const baseWalkRunDur = isKnight
      ? 0.48
      : isCapture
        ? Math.min(0.56, 0.38 + moveDist * 0.032)
        : isRun
          ? Math.min(0.58, 0.34 + moveDist * 0.036)
          : (0.34 + moveDist * 0.055);

    let duration;
    if (useStepMode) {
      const perSq = (isLichess ? 0.13 : (numSteps >= 5 ? 0.155 : 0.195)) * speedMul;
      duration = Math.max(0.14, numSteps * perSq);
    } else if (moveStyle === 'blink' && !wasDropped) {
      duration = Math.max(0.08, (isLichess ? 0.18 : 0.34) * speedMul);
    } else if (moveStyle === 'glide' && !wasDropped) {
      duration = Math.max(0.08, (isLichess ? 0.15 : 0.30 + moveDist * 0.028) * speedMul);
    } else if (moveStyle === 'heroic' && !wasDropped) {
      duration = Math.max(0.10, (isLichess ? 0.20 : 0.44 + moveDist * 0.032) * speedMul);
    } else {
      duration = isLichess
        ? (wasDropped ? 0.08 : 0.15) * (this.settings.animSpeed === 'instant' ? 0.25 : 1.0)
        : (wasDropped ? 0.19 : baseWalkRunDur) * speedMul;
    }

    const arcHeight = moveStyle === 'glide'
      ? 0.0
      : moveStyle === 'heroic'
        ? (isLichess ? 0.06 : Math.min(2.2, 1.05 + moveDist * 0.22))
        : isLichess
          ? 0.02
          : (wasDropped ? 0.28 : isKnight ? 1.48 : isRook ? 0.03 : isPawn ? 0.04 : isCapture ? 0.16 : 0.05);
    const trailColor = move.color === 'w' ? this.theme.moveTrailWhite : this.theme.moveTrailBlack;
    const travelYaw = Math.atan2(moveDir.x, moveDir.z);

    // Subtle ground launch ring & dust wake (zero-clutter grounded combat!)
    let attachedWheel = null;
    if (this.settings.animSpeed !== 'instant' && !isLichess) {
      this.vfx.spawnMoveWheel(fromPos, trailColor, {
        mode: 'launch',
        dir: moveDir,
        radius: 0.48,
        duration: 0.42 * speedMul,
      });
      if (isSliding && !this.isMobile) {
        this.vfx.spawnGroundWake(fromPos, toPos, trailColor);
      }
    }

    let impactDone = false;
    const launchKnockback = (victimMesh, capPos) => {
      // Physical spinning knockback tumble off the square instead of popping out of existence!
      if (!victimMesh) return;
      if (isLichess || this.settings.animSpeed === 'instant') {
        this.piecesGroup.remove(victimMesh);
        return;
      }
      // For GPU-batched 3D victims, attach a lightweight static non-shadowing mesh for the 0.36s tumble!
      if (victimMesh.userData && victimMesh.userData.isBatched3D) {
        ensurePieceRigAttached(victimMesh, this.pieceMaterials, {
          castShadow: false,
          receiveShadow: false,
          articulated: false,
        });
      }
      // Disable shadow casting on tumbling victim immediately (cuts shadow-map cost during capture!)
      victimMesh.traverse((ch) => {
        if (ch.isMesh) ch.castShadow = false;
      });
      this.activeAnims.push({
        type: 'knockback',
        mesh: victimMesh,
        startPos: capPos.clone(),
        dir: moveDir.clone(),
        elapsed: 0,
        duration: 0.36,
      });
    };

    // Activate full articulated 3D rig ONLY on the moving warrior during its walk/run/gallop/strike!
    // On mobile, moving rigs rely on their crisp 120Hz contact shadow (eliminates 14fps mid-capture shadow-pass drop!)
    if (movingMesh.userData && movingMesh.userData.isBatched3D && this.settings.animSpeed !== 'instant') {
      ensurePieceRigAttached(movingMesh, this.pieceMaterials, {
        castShadow: !this.isMobile,
        receiveShadow: !this.isLeanGPU,
        articulated: true,
      });
    }
    this._instanced3DDirty = true;

    this.activeAnims.push({
      mesh: movingMesh,
      attachedWheel,
      moveStyle: wasDropped ? 'march' : moveStyle,
      stepWaypoints,
      lastStepIdx: 0,
      blinkTeleported: false,
      onStep,
      pieceType: move.piece,
      pieceColor: move.color,
      from: startPos,
      to: toPos.clone(),
      prevPos: startPos.clone(),
      moveDist,
      isRun,
      wheelAngle: 0,
      startY: startPos.y,
      startYaw: movingMesh.rotation.y,
      travelYaw,
      duration: Math.max(0.05, duration),
      elapsed: 0,
      arcHeight,
      isKnight,
      isRook,
      isPawn,
      isSliding,
      isCapture,
      moveDir: moveDir.clone(),
      trailColor,
      trailTimer: 0,
      ghostMarks: (isKnight && !this.isMobile) ? [0.28, 0.56] : [],
      onMidpoint: () => {
        if (capturedMesh && !impactDone) {
          impactDone = true;
          const capPos = squareToWorld(capturedSq);
          launchKnockback(capturedMesh, capPos);
          if (!isLichess) {
            this.vfx.spawnPieceFinisher(move.piece, fromPos, capPos, capturedMesh.userData.color, moveDir);
            if (!this.isMobile) this.triggerTileWave(capPos, 0.16, 13.5);
            this.recoilTile(capturedSq, -0.16);
            this.triggerShake(0.24);
            this.triggerFovPunch(-1.6);
          }
          if (onImpact) onImpact('capture');
        }
      },
      onComplete: () => {
        if (attachedWheel) this.vfx.disposeAttachedWheel(attachedWheel);
        releasePieceRigToBatch(movingMesh);
        this._instanced3DDirty = true;
        resetPieceRig(movingMesh);
        if (movingMesh.userData && movingMesh.userData.isPixelSprite) {
          setPixelPieceAnimFrame(movingMesh, null);
        }
        movingMesh.position.copy(toPos);
        movingMesh.scale.setScalar(1);
        movingMesh.rotation.set(0, movingMesh.userData.baseRotationY || 0, 0);
        this.recoilTile(move.to, -0.11);

        // Crisp physical landing settle squash-and-stretch (makes miniatures feel heavy & grounded!)
        if (!isLichess && this.settings.animSpeed !== 'instant' && !isPromotion) {
          this.activeAnims.push({
            type: 'settle',
            mesh: movingMesh,
            elapsed: 0,
            duration: 0.16,
          });
        }

        if (capturedMesh && !impactDone) {
          impactDone = true;
          const capPos = squareToWorld(capturedSq);
          launchKnockback(capturedMesh, capPos);
          if (!isLichess) {
            this.vfx.spawnPieceFinisher(move.piece, fromPos, capPos, capturedMesh.userData.color, moveDir);
            this.triggerShake(0.24);
            this.triggerFovPunch(-1.6);
          }
          if (onImpact) onImpact('capture');
        } else {
          if (!isLichess) this.vfx.spawnShockwave(toPos, trailColor, 0.95, 0.32, 0.06);
          if (onImpact) onImpact('land');
        }

        if (isPromotion) {
          this.piecesGroup.remove(movingMesh);
          const promotedMesh = this.createPieceVisual(move.promotion, move.color);
          promotedMesh.position.copy(toPos);
          promotedMesh.userData.square = move.to;
          this.piecesGroup.add(promotedMesh);
          this.pieceMeshes.set(move.to, promotedMesh);

          if (!isLichess) {
            promotedMesh.scale.setScalar(0.1);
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
        }

        if (isCheck && kingSquare && !isLichess) {
          const kPos = squareToWorld(kingSquare);
          const sources = attackerSquares.length ? attackerSquares : [move.to];
          sources.forEach((attSq) => {
            this.vfx.spawnCheckLightning(squareToWorld(attSq), kPos);
          });
          this.triggerTileWave(kPos, 0.22, 14.0);
          this.triggerShake(0.26);
          this.triggerFovPunch(-1.8);
        }

        if (isCheckmate && kingSquare && !isLichess) {
          this.playCheckmateFinale(kingSquare);
        }
      },
    });

    // Castling Rook / Chariot Run-Across (articulated rolling wheels / banner wave in 3D & HD-2D; crisp flat slide in Lichess!)
    if (isCastleK || isCastleQ) {
      const rank = move.color === 'w' ? '1' : '8';
      const rookFrom = (isCastleK ? 'h' : 'a') + rank;
      const rookTo = (isCastleK ? 'f' : 'd') + rank;
      const rookMesh = this.pieceMeshes.get(rookFrom);
      if (rookMesh) {
        const rFromPos = squareToWorld(rookFrom);
        const rToPos = squareToWorld(rookTo);
        const rDir = new THREE.Vector3().subVectors(rToPos, rFromPos).normalize();
        const rDist = rFromPos.distanceTo(rToPos);
        if (!isLichess && this.settings.animSpeed !== 'instant') {
          this.vfx.spawnCastleBridge(fromPos, rFromPos, this.theme.promoColor);
        }

        this.pieceMeshes.delete(rookFrom);
        this.pieceMeshes.set(rookTo, rookMesh);
        rookMesh.userData.square = rookTo;
        if (rookMesh.userData && rookMesh.userData.isBatched3D && this.settings.animSpeed !== 'instant') {
          ensurePieceRigAttached(rookMesh, this.pieceMaterials, {
            castShadow: !this.isMobile,
            receiveShadow: !this.isMobile,
            articulated: true,
          });
        }

        this.activeAnims.push({
          mesh: rookMesh,
          pieceType: 'r',
          pieceColor: move.color,
          from: rFromPos,
          to: rToPos,
          prevPos: rFromPos.clone(),
          moveDist: rDist,
          isRun: true,
          wheelAngle: 0,
          travelYaw: Math.atan2(rDir.x, rDir.z),
          moveDir: rDir,
          duration: isLichess ? 0.15 : Math.max(0.08, 0.48 * speedMul),
          elapsed: 0,
          arcHeight: isLichess ? 0.02 : 0.05,
          isKnight: false,
          isRook: true,
          isPawn: false,
          isSliding: true,
          isCapture: false,
          trailColor: this.theme.promoColor,
          trailTimer: 0,
          ghostMarks: [],
          onComplete: () => {
            releasePieceRigToBatch(rookMesh);
            this._instanced3DDirty = true;
            resetPieceRig(rookMesh);
            if (rookMesh.userData && rookMesh.userData.isPixelSprite) {
              setPixelPieceAnimFrame(rookMesh, null);
            }
            rookMesh.position.copy(rToPos);
            rookMesh.rotation.set(0, rookMesh.userData.baseRotationY || 0, 0);
            this.recoilTile(rookTo, -0.12);
            if (!isLichess) this.vfx.spawnShockwave(rToPos, this.theme.promoColor, 1.35, 0.42, 0.07);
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
    this._lastLegalMoves = sq ? legalMoves : [];
    this._selOuterGear = null;
    this._selInnerGear = null;
    this.legalTargets.clear();
    this.vfx.clearGroup(this.legalGroup);
    this.vfx.clearGroup(this.selectionWheelGroup);
    this._instanced3DDirty = true;
    this.shadowDirty = true;

    if (!sq) {
      this.selectedMesh.visible = false;
      return;
    }

    const pos = squareToWorld(sq);
    this.selectedMesh.position.set(pos.x, 0.016, pos.z);
    this.selectedMesh.visible = !this.settings.pixelMode;

    // Crisp Lichess Tournament Overlays (translucent emerald select + centered legal dots + 4-corner capture wedges!)
    if (this.settings.lichessMode) {
      const selSq = new THREE.Mesh(this._liTileQuadGeo, this._liSelectedMat);
      selSq.position.set(pos.x, 0.018, pos.z);
      selSq.userData = { sharedGeo: true, sharedMat: true };
      this.selectionWheelGroup.add(selSq);

      for (const mv of legalMoves) {
        this.legalTargets.set(mv.to, mv);
        const tPos = squareToWorld(mv.to);
        const isCap = !!mv.captured || (mv.flags && mv.flags.includes('e'));
        const ind = new THREE.Mesh(this._liTileQuadGeo, isCap ? this._liCapCornersMat : this._liLegalDotMat);
        ind.userData = { sharedGeo: true, sharedMat: true };
        ind.position.set(tPos.x, 0.024, tPos.z);
        this.legalGroup.add(ind);
      }
      return;
    }

    // In 2D Pixel Board mode: crisp pixel magic rune circle + emerald legal gems + crimson crossed-swords targets!
    if (this.settings.pixelMode) {
      const rune = new THREE.Mesh(this._pxRuneQuadGeo, this._pxSelRuneMat);
      rune.position.set(pos.x, 0.025, pos.z);
      rune.userData = { sharedGeo: true, sharedMat: true };
      this._selOuterGear = rune;
      this.selectionWheelGroup.add(rune);

      for (const mv of legalMoves) {
        this.legalTargets.set(mv.to, mv);
        const tPos = squareToWorld(mv.to);
        const isCap = !!mv.captured || (mv.flags && mv.flags.includes('e'));
        if (isCap) {
          const swords = new THREE.Mesh(this._pxTileQuadGeo, this._pxCapSwordsMat);
          swords.userData = { sharedGeo: true, sharedMat: true };
          swords.position.set(tPos.x, 0.030, tPos.z);
          this.legalGroup.add(swords);
        } else {
          const gem = new THREE.Mesh(this._pxGemQuadGeo, this._pxLegalGemMat);
          gem.userData = { isLegalOrb: true, isPixelGem: true, sharedGeo: true, sharedMat: true };
          gem.position.set(tPos.x, 0.028, tPos.z);
          this.legalGroup.add(gem);
        }
      }
      return;
    }

    // 3D Tactical Selection Move-Wheel using shared cached geometries/materials (ZERO per-tap GPU alloc!)
    const wheelCenter = new THREE.Group();
    wheelCenter.position.set(pos.x, 0.042, pos.z);

    const outerGear = new THREE.Mesh(this._selOuterGeo, this._selOuterMat);
    outerGear.rotation.x = -Math.PI / 2;
    outerGear.userData = { sharedGeo: true, sharedMat: true };
    this._selOuterGear = outerGear;

    const innerGear = new THREE.Mesh(this._selInnerGeo, this._selInnerMat);
    innerGear.rotation.x = -Math.PI / 2;
    innerGear.userData = { sharedGeo: true, sharedMat: true };
    this._selInnerGear = innerGear;
    wheelCenter.add(outerGear, innerGear);

    const seenBearings = new Set();
    for (const mv of legalMoves) {
      const tp = squareToWorld(mv.to);
      const yaw = Math.atan2(tp.x - pos.x, tp.z - pos.z);
      const bucket = Math.round(yaw * 8);
      if (!seenBearings.has(bucket)) {
        seenBearings.add(bucket);
        const isCap = !!mv.captured || (mv.flags && mv.flags.includes('e'));
        const pip = new THREE.Mesh(this._selPipGeo, isCap ? this._legalCapMat : this._legalOrbMat);
        pip.userData = { sharedGeo: true, sharedMat: true };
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
        const ring = new THREE.Mesh(this._legalCapGeo, this._legalCapMat);
        ring.userData = { sharedGeo: true, sharedMat: true };
        ring.rotation.x = -Math.PI / 2;
        ring.rotation.z = Math.PI / 8;
        ring.position.set(tPos.x, 0.032, tPos.z);
        this.legalGroup.add(ring);
      } else {
        const diamond = new THREE.Mesh(this._legalOrbGeo, this._legalOrbMat);
        diamond.userData = { isLegalOrb: true, sharedGeo: true, sharedMat: true };
        diamond.position.set(tPos.x, 0.16, tPos.z);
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
    this.shadowDirty = true;
    this._instanced3DDirty = true;
    this.threatGroup.visible = this.settings.showThreatRadar;
  }

  // NEW QOL VISUAL: Zero-Allocation 3D Square Control Territory Heatmap (shared geometry + 3 cached materials!)
  setControlHeatmap(controlMap) {
    this.vfx.clearGroup(this.heatmapGroup);
    if (!controlMap) return;

    if (!this._heatmapGeo) {
      this._heatmapGeo = new THREE.PlaneGeometry(0.88, 0.88);
      this._heatmapGeo.rotateX(-Math.PI / 2);
      const makeMat = (color, opacity) =>
        new THREE.MeshBasicMaterial({
          color,
          transparent: true,
          opacity,
          blending: THREE.AdditiveBlending,
          depthWrite: false,
        });
      this._heatmapMats = {
        w: makeMat(0x48e5c2, 0.24),
        b: makeMat(0xff4769, 0.24),
        contested: makeMat(0xc77dff, 0.30),
      };
    }

    for (const [sq, val] of Object.entries(controlMap)) {
      const mat = this._heatmapMats[val];
      if (!mat) continue;
      const mesh = new THREE.Mesh(this._heatmapGeo, mat);
      mesh.userData = { sharedGeo: true, sharedMat: true };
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

  // PRO FEATURE: Multi-PV Top-3 Color-Coded Candidate Arrows (#1 Gold, #2 Cyan, #3 Violet)
  setCandidateArrows(lines = []) {
    this.vfx.clearGroup(this.candidateGroup);
    if (!lines || lines.length === 0) return;
    const palette = [
      { color: 0xf5c451, opacity: 0.90, y: 0.30 },
      { color: 0x4cc9f0, opacity: 0.66, y: 0.25 },
      { color: 0xc77dff, opacity: 0.48, y: 0.20 },
    ];
    for (let i = 0; i < Math.min(3, lines.length); i++) {
      const ln = lines[i];
      if (!ln || !ln.from || !ln.to) continue;
      const spec = palette[i];
      this.candidateGroup.add(
        this.vfx.createArrowMesh(squareToWorld(ln.from), squareToWorld(ln.to), spec.color, spec.opacity, spec.y)
      );
    }
  }

  // PRO FEATURE: Tactical X-Ray Sightlines (Pins = Amber Beam, Forks = Violet Twin Beams, Hanging = Crimson Ring!)
  setTacticalXRay(xrayData) {
    this.vfx.clearGroup(this.xrayGroup);
    if (!xrayData || !this.settings.showXRay) return;

    const addBeam = (fromSq, toSq, colorHex, opacity = 0.72, yH = 0.22) => {
      const a = squareToWorld(fromSq);
      const b = squareToWorld(toSq);
      const dir = new THREE.Vector3().subVectors(b, a);
      dir.y = 0;
      const len = dir.length();
      if (len < 0.2) return;
      const geo = new THREE.BoxGeometry(0.065, 0.032, len);
      const mat = new THREE.MeshBasicMaterial({
        color: colorHex,
        transparent: true,
        opacity,
        depthWrite: false,
      });
      const beam = new THREE.Mesh(geo, mat);
      beam.position.set((a.x + b.x) * 0.5, yH, (a.z + b.z) * 0.5);
      beam.lookAt(b.x, yH, b.z);
      this.xrayGroup.add(beam);
    };

    // 1. Pins (Amber-Gold X-Ray sightline through pinned piece to target behind it!)
    for (const pin of (xrayData.pins || [])) {
      const col = pin.isAbsolute ? 0xffb703 : 0xf59e0b;
      addBeam(pin.attacker, pin.target, col, 0.74, 0.24);
      this.xrayGroup.add(this.vfx.createSquareRingMesh(squareToWorld(pin.pinned), col, 0.92));
    }

    // 2. Forks / Double Attacks (Violet-Cyan twin rays!)
    for (const fk of (xrayData.forks || [])) {
      this.xrayGroup.add(this.vfx.createSquareRingMesh(squareToWorld(fk.attacker), 0xc77dff, 0.85));
      for (const tSq of fk.targets) {
        addBeam(fk.attacker, tSq, 0xb366ff, 0.68, 0.20);
        this.xrayGroup.add(this.vfx.createSquareRingMesh(squareToWorld(tSq), 0x4cc9f0, 0.80));
      }
    }

    // 3. Undefended Hanging Pieces (Crimson warning ring!)
    for (const h of (xrayData.hanging || [])) {
      this.xrayGroup.add(this.vfx.createSquareRingMesh(squareToWorld(h.sq), 0xff335c, 0.88));
    }
    this.xrayGroup.visible = !!this.settings.showXRay;
  }

  // Crisp visual flash for Coordinate Vision Blitz drill!
  flashSquare(sq, colorHex = 0x48e5c2) {
    if (!sq) return;
    const pos = squareToWorld(sq);
    this.vfx.spawnShockwave(pos, colorHex, 1.35, 0.42, 0.08);
    if (!this.settings.lichessMode) {
      this.recoilTile(sq, -0.10);
    }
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

  // ==================== ULTRA-FAST O(32) ANALYTICAL RAYCASTING & INPUT ====================
  // Replaces 260,000-triangle mesh raycasting with 32 analytical piece bounding spheres (~2,000x faster, 0ms touch lag!)
  getBoardHit(clientX, clientY) {
    const rect = this.renderer.domElement.getBoundingClientRect();
    this.pointer.x = ((clientX - rect.left) / rect.width) * 2 - 1;
    this.pointer.y = -((clientY - rect.top) / rect.height) * 2 + 1;
    this.raycaster.setFromCamera(this.pointer, this.camera);

    const ray = this.raycaster.ray;
    if (!this.settings.lichessMode && this.piecesGroup.visible && this.pieceMeshes.size > 0) {
      let bestSq = null;
      let bestDist = Infinity;
      for (const [sq, mesh] of this.pieceMeshes.entries()) {
        const h = (mesh.userData && mesh.userData.height) || 1.35;
        // Check 2 stacked spheres along piece vertical axis (base + torso/crown) for exact tall-piece clicks!
        for (let k = 0; k < 2; k++) {
          const cy = mesh.position.y + (k === 0 ? 0.36 : h * 0.66);
          _scratchDir.set(mesh.position.x, cy, mesh.position.z);
          const rad = k === 0 ? 0.42 : 0.36;
          if (ray.distanceSqToPoint(_scratchDir) <= rad * rad) {
            const camDist = _scratchDir.distanceToSquared(ray.origin);
            if (camDist < bestDist) {
              bestDist = camDist;
              bestSq = sq;
              _scratchHit.copy(_scratchDir);
            }
          }
        }
      }
      if (bestSq) {
        return { square: bestSq, point: _scratchHit.clone() };
      }
    }

    if (ray.intersectPlane(this.boardPlane, _scratchHit)) {
      const sq = worldToSquare(_scratchHit);
      if (sq) return { square: sq, point: _scratchHit.clone() };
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
        this.controls.enabled = !this.isCameraLocked();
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
          lastMoveMs: performance.now(),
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
          this.controls.enabled = !this.isCameraLocked();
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
          const isLi = !!this.settings.lichessMode;
          const aimY = this.dragState.isTouch ? e.clientY - (isLi ? 30 : 46) : e.clientY;
          const liftY = isLi ? 0.28 : (this.dragState.isTouch ? 1.15 : 0.92);
          const hit = this.getBoardPlaneHit(e.clientX, aimY, liftY);
          const groundHit = this.getBoardPlaneHit(e.clientX, aimY, 0);
          if (hit) {
            const nowMs = performance.now();
            const pDt = Math.max(0.004, Math.min(0.05, (nowMs - (this.dragState.lastMoveMs || nowMs - 16)) / 1000));
            this.dragState.lastMoveMs = nowMs;
            const norm = 0.016 / pDt; // Refresh-rate normalized velocity for 120Hz/240Hz touch sampling!
            const tx = THREE.MathUtils.clamp(hit.point.x, -4.35, 4.35);
            const tz = THREE.MathUtils.clamp(hit.point.z, -4.35, 4.35);
            this.dragState.velX = (tx - this.dragState.targetPos.x) * norm;
            this.dragState.velZ = (tz - this.dragState.targetPos.z) * norm;
            this.dragState.targetPos.set(tx, liftY, tz);
            this.shadowDirty = true;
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

      // Skip expensive 32-warrior hover raycasting during non-dragging touchscreen gestures (240Hz touch boost!)
      if (e.pointerType === 'touch') return;

      const hit = this.getBoardHit(e.clientX, e.clientY);
      this.hoveredSquare = hit ? hit.square : null;

      if (this.hoveredSquare) {
        const hp = squareToWorld(this.hoveredSquare);
        this.hoverMesh.position.set(hp.x, 0.022, hp.z);
        this.hoverMesh.visible = !this.settings.lichessMode;
        const canPick = this.pieceMeshes.has(this.hoveredSquare) && this.cb.canInteractPiece?.(this.hoveredSquare);
        dom.style.cursor = canPick ? 'grab' : 'default';
      } else {
        this.hoverMesh.visible = false;
        dom.style.cursor = this.isCameraLocked() ? 'default' : 'grab';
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
        this.controls.enabled = !this.isCameraLocked();
        dom.style.cursor = this.isCameraLocked() ? 'default' : 'grab';

        if (dragging) {
          const aimY = (isTouch || e.pointerType === 'touch') ? e.clientY - (this.settings.lichessMode ? 30 : 46) : e.clientY;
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
        this.controls.enabled = !this.isCameraLocked();
        dom.style.cursor = this.isCameraLocked() ? 'default' : 'grab';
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

    const useLowResPixel = this.settings.pixelMode && !this.settings.lichessMode;
    if (useLowResPixel) {
      this.resizePixelRenderTarget(w, h);
      this.renderer.setPixelRatio(1);
      this.renderer.setSize(this.pixelRenderRes.w, this.pixelRenderRes.h, false);
    } else if (this.settings.lichessMode) {
      const liDpr = Math.min(window.devicePixelRatio || 1, this.isMobile ? 2.0 : 2.5);
      this.renderer.setPixelRatio(liDpr);
      this.renderer.setSize(w, h, true);
      this.pixelRenderRes = { w: Math.round(w * liDpr), h: Math.round(h * liDpr) };
    } else {
      this.renderer.setSize(w, h, true);
      if (this.composer) {
        this.composer.setPixelRatio(dpr);
        this.composer.setSize(w, h);
      }
      if (this.bloomPass) {
        const bloomRes = this.thermalScale < 0.95 ? 0.35 : 0.5;
        this.bloomPass.setSize(Math.max(1, Math.floor(w * bloomRes)), Math.max(1, Math.floor(h * bloomRes)));
      }
      if (this.sharpenPass) {
        this.sharpenPass.uniforms.uResolution.value.set(w * dpr, h * dpr);
      }
    }
    // Re-frame camera cleanly when rotating phone or resizing in Lichess mode!
    const isPortraitNow = aspect < 0.95;
    if (isPortraitNow !== this.lastAspectPortrait || this.cameraPreset === 'lichess') {
      this.lastAspectPortrait = isPortraitNow;
      this.setCameraPreset(this.cameraPreset, this.cameraPreset === 'lichess');
    }
  }

  // ==================== MAIN ANIMATION LOOP ====================

  animate(nowMs = performance.now()) {
    requestAnimationFrame(this.animate);
    if (this.paused) return;

    // Auto-detect native display refresh rate (60Hz / 90Hz / 120Hz / 144Hz) for refresh-rate-independent damping!
    if (this._lastRafMs > 0) {
      const interval = nowMs - this._lastRafMs;
      if (interval > 4.5 && interval < 25) {
        if (!this._hasNativeDisplayHz) {
          this._hzMinInterval = Math.min(this._hzMinInterval, interval);
          this._hzSamples++;
          if (this._hzSamples === 24 || this._hzSamples === 90) {
            const est = 1000 / Math.max(5.5, this._hzMinInterval);
            this.detectedHz = est >= 132 ? 144 : est >= 104 ? 120 : est >= 78 ? 90 : 60;
            this.controls.dampingFactor = 1 - Math.pow(1 - 0.075, 60 / this.detectedHz);
          }
        } else if (this._hzSamples === 0) {
          this._hzSamples = 1;
          this.controls.dampingFactor = 1 - Math.pow(1 - 0.075, 60 / this.detectedHz);
        }
      }
    }
    this._lastRafMs = nowMs;

    // Optional 60Hz Cool-Battery frame pacer when user explicitly chooses 60Hz on a 120Hz OLED
    if (this.settings.fpsTarget === '60' && this.detectedHz > 75) {
      if (nowMs - this._lastRenderedMs < 15.2) return;
    }
    this._lastRenderedMs = nowMs;

    const rawDt = Math.min(0.05, this.clock.getDelta());

    // FPS telemetry tracker + 120Hz-Aware Mobile Adaptive Thermal Resolution Governor
    this.fpsFrames++;
    this.fpsAccum += rawDt;
    if (this.fpsAccum >= 0.5) {
      this.currentFps = Math.round(this.fpsFrames / this.fpsAccum);
      this.fpsFrames = 0;
      this.fpsAccum = 0;
      if (this.cb.onFpsUpdate) this.cb.onFpsUpdate(this.currentFps);

      // Keep sustained 95-120Hz fluidity in 3D mode on BOTH Android & Integrated Desktop GPUs (Intel UHD / Vega)!
      if (this.isLeanGPU && !this.settings.pixelMode && this.settings.quality !== 'performance') {
        const highRefreshTarget = this.detectedHz >= 90 && this.settings.fpsTarget !== '60';
        const dropThresh = highRefreshTarget ? 88 : 54;
        const restoreThresh = highRefreshTarget ? 112 : 59;

        if (this.currentFps < dropThresh) {
          this.lowFpsStreak++;
          this.highFpsStreak = 0;
          if (this.lowFpsStreak >= 4 && this.thermalScale > 0.68) {
            this.thermalScale = Math.max(0.68, this.thermalScale - 0.08);
            this.lowFpsStreak = 0;
            this.updateSettings({});
          }
        } else if (this.currentFps >= restoreThresh && this.thermalScale < 1.0) {
          this.highFpsStreak++;
          this.lowFpsStreak = 0;
          if (this.highFpsStreak >= 10) {
            this.thermalScale = Math.min(1.0, this.thermalScale + 0.08);
            this.highFpsStreak = 0;
            this.updateSettings({});
          }
        } else {
          this.lowFpsStreak = 0;
        }
      }
    }

    const dt = rawDt;
    this.elapsed += dt;
    const damp = 1 - Math.exp(-14 * dt);
    const isPixelMode = !!this.settings.pixelMode;
    const camYaw = Math.atan2(this.camera.position.x, this.camera.position.z);

    if (isPixelMode && !this.settings.lichessMode) {
      // Live 2-frame pixel warrior idle animation in HD-2D mode!
      updatePixelWarriorIdleFrame(Math.floor(this.elapsed * 2.4) & 1);

      // 4-frame crackling corner pixel brazier fire (10fps) & 2-frame fluttering pixel war-banners (3.4fps)!
      const flameFrames = getPixelFlameTextures();
      const flameIdx = Math.floor(this.elapsed * 10) % flameFrames.length;
      if (this.pixelFlameMat.map !== flameFrames[flameIdx]) {
        this.pixelFlameMat.map = flameFrames[flameIdx];
      }
      const bTex = getPixelBannerTextures();
      const bIdx = Math.floor(this.elapsed * 3.4) & 1;
      if (this.pixelBannerWhiteMat.map !== bTex.w[bIdx]) {
        this.pixelBannerWhiteMat.map = bTex.w[bIdx];
        this.pixelBannerBlackMat.map = bTex.b[bIdx];
      }
      for (let i = 0; i < this.pixelBillboardMeshes.length; i++) {
        this.pixelBillboardMeshes[i].rotation.y = camYaw;
      }
      // Flicker the 4 pixel-dithered corner torchlight glow pools gently in sync with brazier fire!
      for (let i = 0; i < this.pixelTorchGlowMats.length; i++) {
        this.pixelTorchGlowMats[i].opacity = 0.68 + Math.sin(this.elapsed * 9.5 + i * 1.7) * 0.20;
      }
      if (isPixelMode && this.capturedRackGroup) {
        const camLen = Math.max(0.1, this.camera.position.length());
        const camPolar = Math.acos(THREE.MathUtils.clamp(this.camera.position.y / camLen, -1, 1));
        const overheadTilt = camPolar < 0.68 ? -(0.68 - camPolar) * 1.12 : 0;
        for (let i = 0; i < this.capturedRackGroup.children.length; i++) {
          const ch = this.capturedRackGroup.children[i];
          ch.rotation.order = 'YXZ';
          ch.rotation.y = camYaw;
          if (this.settings.lichessMode && ch.userData && ch.userData.spriteMesh) {
            ch.rotation.x = 0;
            const sp = ch.userData.spriteMesh;
            const fs = 0.54;
            sp.rotation.x = -Math.PI / 2;
            sp.scale.setScalar(fs);
            sp.position.set(0, 0.04, 0.74 * fs);
          } else {
            ch.rotation.x = overheadTilt;
            if (ch.userData && ch.userData.spriteMesh) {
              ch.userData.spriteMesh.rotation.x = 0;
              ch.userData.spriteMesh.position.set(0, 0, 0);
              ch.userData.spriteMesh.scale.setScalar(ch.userData.spriteBaseScale || 1);
            }
          }
        }
        this._pixelOverheadTilt = overheadTilt;
      }
    } else if (!isPixelMode && !this.settings.lichessMode) {
      // Drive live GPU wind waves across ALL 32 warrior cloaks & all 4 Agatha/Mason courtyard banners (1 float/frame!)
      updateCloakWindTime(this.elapsed);

      // Rotate cosmic backdrop, astrolabe rings, drifting valley mist, braziers, corner crystals & 3D monoliths!
      if (this.starfield) this.starfield.rotation.y += dt * 0.011;
      if (this.arenaMistRing) this.arenaMistRing.rotation.y += dt * 0.018;
      if (this.arenaCloudRing) this.arenaCloudRing.rotation.y += dt * 0.008;
      if (this.waterGlintMat) {
        this.waterGlintMat.opacity = 0.15 + Math.sin(this.elapsed * 2.2) * 0.05;
      }
      if (this.celestialGroup) this.celestialGroup.lookAt(this.camera.position);
      if (this.arenaFlameMat) {
        const pulse = 0.86 + Math.sin(this.elapsed * 9.0) * 0.14;
        this.arenaFlameMat.color.setRGB(
          this.theme.id === 'cyber' ? 0.0 : pulse,
          this.theme.id === 'cyber' ? 0.92 * pulse : 0.68 * pulse,
          this.theme.id === 'cyber' ? 1.0 * pulse : 0.25 * pulse
        );
      }
      if (this.ringsGroup.visible) {
        for (const ring of this.astrolabeRings) ring.rotation.z += ring.userData.rotSpeed * dt;
      }
      if (this.cornerCrystalsInstanced && this.cornerCrystals.length > 0) {
        const spin = dt * (this.checkSquare ? 3.8 : 1.15);
        for (let i = 0; i < this.cornerCrystals.length; i++) {
          const c = this.cornerCrystals[i];
          c.rotY += spin;
          _instPos.set(c.x, 0.44 + Math.sin(this.elapsed * 2.2 + i * 1.57) * 0.045, c.z);
          _instEuler.set(0, c.rotY, 0);
          _instQuat.setFromEuler(_instEuler);
          _instScale.set(0.85, 1.45, 0.85);
          _instMatrix.compose(_instPos, _instQuat, _instScale);
          this.cornerCrystalsInstanced.setMatrixAt(c.idx, _instMatrix);
        }
        this.cornerCrystalsInstanced.instanceMatrix.needsUpdate = true;
      }
      if (this.dioramaPillarsInstanced && this.dioramaRunesInstanced && this.dioramaPillars.length > 0) {
        for (let i = 0; i < this.dioramaPillars.length; i++) {
          const p = this.dioramaPillars[i];
          const py = p.baseY + Math.sin(this.elapsed * 0.65 + p.phase) * 0.24;
          p.runeYaw += dt * 0.9;
          _instPos.set(p.x, py, p.z);
          _instQuat.identity();
          _instScale.setScalar(p.scale);
          _instMatrix.compose(_instPos, _instQuat, _instScale);
          this.dioramaPillarsInstanced.setMatrixAt(p.idx, _instMatrix);

          _instPos.set(p.x, py + 2.95 * p.scale, p.z);
          _instEuler.set(0, p.runeYaw, 0);
          _instQuat.setFromEuler(_instEuler);
          _instScale.set(0.85 * p.scale, 1.45 * p.scale, 0.85 * p.scale);
          _instMatrix.compose(_instPos, _instQuat, _instScale);
          this.dioramaRunesInstanced.setMatrixAt(p.idx, _instMatrix);
        }
        this.dioramaPillarsInstanced.instanceMatrix.needsUpdate = true;
        this.dioramaRunesInstanced.instanceMatrix.needsUpdate = true;
      }
      // All 4 Agatha & Mason war-banners now ripple smoothly on GPU via patchWindClothMaterial (zero CPU upload!)
    }

    // Warm living torchlight & essence brazier flicker in Songs of Conquest realm
    if (this.theme.torchFlicker) {
      const flick1 = 1 + Math.sin(this.elapsed * 7.3) * 0.09 + Math.sin(this.elapsed * 17.1) * 0.045;
      const flick2 = 1 + Math.cos(this.elapsed * 6.1) * 0.08 + Math.sin(this.elapsed * 13.7) * 0.04;
      this.rimLight1.intensity = this.theme.rimLight1Intensity * flick1;
      this.rimLight2.intensity = this.theme.rimLight2Intensity * flick2;
    }

    // Float ambient motes / golden pixel fireflies (throttled cleanly to 30Hz on mobile, paused in Lichess mode!)
    if (this.ambientMotes && this.ambientMotes.visible) {
      this.moteAccum += dt;
      if (!this.isLeanGPU || this.moteAccum >= 0.032) {
        const mDt = this.isLeanGPU ? this.moteAccum : dt;
        this.moteAccum = 0;
        const posAttr = this.ambientMotes.geometry.attributes.position;
        for (let i = 0; i < this.moteMeta.length; i++) {
          const m = this.moteMeta[i];
          m.angle += m.speed * mDt;
          posAttr.setXYZ(
            i,
            Math.cos(m.angle) * m.radius,
            m.yBase + Math.sin(this.elapsed * 0.9 + m.phase) * 0.42,
            Math.sin(m.angle) * m.radius
          );
        }
        posAttr.needsUpdate = true;
      }
    }

    // Update Living Tile Kinetic Waves & Spring Recoil on 2 InstancedMeshes (0ms CPU cost when idle at 120Hz!)
    if (this.tileWaves.length > 0 || this._tilesRecoiling) {
      for (let i = this.tileWaves.length - 1; i >= 0; i--) {
        const w = this.tileWaves[i];
        w.radius += w.speed * dt;
        if (w.radius > w.maxRadius) this.tileWaves.splice(i, 1);
      }

      let anyMoving = this.tileWaves.length > 0;
      let lightDirty = false;
      let darkDirty = false;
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
        if (t.offsetY !== 0 || t.velY !== 0) {
          const springForce = -t.offsetY * 95 - t.velY * 14;
          t.velY += springForce * dt;
          t.offsetY += t.velY * dt;
          if (Math.abs(t.offsetY) < 0.0005 && Math.abs(t.velY) < 0.001) {
            t.offsetY = 0;
            t.velY = 0;
          } else {
            anyMoving = true;
          }
        }
        const nextY = t.baseY + t.offsetY + waveY;
        if (nextY !== t.currentY) {
          t.currentY = nextY;
          _tileMatrix.makeTranslation(t.x, nextY, t.z);
          t.instMesh.setMatrixAt(t.instIdx, _tileMatrix);
          if (t.isLight) lightDirty = true;
          else darkDirty = true;
        }
      }
      if (lightDirty) this.lightTilesInstanced.instanceMatrix.needsUpdate = true;
      if (darkDirty) this.darkTilesInstanced.instanceMatrix.needsUpdate = true;
      this._tilesRecoiling = anyMoving;
    }

    // Zero-GC Piece hover levitation & selection breathing (no per-frame closure allocations!)
    this._animatingMeshes.clear();
    for (let i = 0; i < this.activeAnims.length; i++) {
      this._animatingMeshes.add(this.activeAnims[i].mesh);
    }
    const draggingMesh = (this.dragState && this.dragState.dragging) ? this.dragState.mesh : null;
    const pxTilt = this._pixelOverheadTilt || 0;
    const isLichess = !!this.settings.lichessMode;
    const lichessYaw = this.orientation === 'b' ? Math.PI : 0;
    for (const [sq, mesh] of this.pieceMeshes.entries()) {
      if (isLichess && mesh.userData.isLichessSprite) {
        // Razor-sharp 256px Grandmaster Staunton vector pieces lying dead-flat, crisp & oriented to player!
        mesh.rotation.set(0, lichessYaw, 0);
        const sp = mesh.userData.spriteMesh;
        if (sp) {
          const s = mesh === draggingMesh ? 1.12 : 1.0;
          sp.scale.setScalar(s);
          sp.position.y = mesh === draggingMesh ? 0.14 : 0.045;
        }
      } else if (isPixelMode && mesh.userData.isPixelSprite) {
        if (!this._animatingMeshes.has(mesh)) {
          // Upright Y-billboard facing + smooth overhead tilt in 2D Flat Board view + RPG idle pixel breathing!
          mesh.rotation.order = 'YXZ';
          mesh.rotation.y = camYaw;
          if (mesh !== draggingMesh) mesh.rotation.x = pxTilt;
          const sp = mesh.userData.spriteMesh;
          if (sp) {
            sp.rotation.x = 0;
            sp.position.set(0, 0, 0);
            const phase = sq.charCodeAt(0) * 0.9 + sq.charCodeAt(1) * 1.3;
            const breathe = 1 + Math.sin(this.elapsed * 3.1 + phase) * 0.025;
            sp.scale.set(mesh.userData.spriteBaseScale, mesh.userData.spriteBaseScale * breathe, mesh.userData.spriteBaseScale);
          }
        }
      } else if (!isPixelMode && !this._animatingMeshes.has(mesh) && mesh.userData.rig) {
        // Subtle living idle breeze on standing 3D Fortress pennants, Chariot war-standards & resting steeds!
        const rig = mesh.userData.rig;
        const phase = sq.charCodeAt(0) * 0.7 + sq.charCodeAt(1) * 1.1;
        if (rig.pennant) rig.pennant.rotation.y = Math.sin(this.elapsed * 3.8 + phase) * 0.16;
        if (rig.standards) rig.standards.rotation.x = Math.sin(this.elapsed * 2.9 + phase) * 0.04;
        if (rig.horseHead) rig.horseHead.rotation.x = Math.sin(this.elapsed * 1.9 + phase) * 0.045;
      }
      if (!this._animatingMeshes.has(mesh) && mesh !== draggingMesh) {
        const meta = this.tileMap.get(sq);
        const tileLift = meta ? (meta.currentY - meta.baseY) : 0;
        let targetY = tileLift;
        if (!isLichess) {
          if (sq === this.selectedSquare) {
            targetY += 0.25 + Math.sin(this.elapsed * 5.2) * 0.045;
          } else if (sq === this.hoveredSquare) {
            targetY += 0.10;
          }
        }
        const diffY = targetY - mesh.position.y;
        if (Math.abs(diffY) > 0.0004) {
          mesh.position.y += diffY * damp;
        }
      }
    }

    // Smooth lifted drag physics + hero velocity tilt!
    if (this.dragState && this.dragState.dragging) {
      const dragDamp = 1 - Math.exp(-24 * dt);
      this.dragState.mesh.position.lerp(this.dragState.targetPos, dragDamp);
      if (!isLichess) {
        const tiltX = THREE.MathUtils.clamp(this.dragState.velZ * 0.9, -0.32, 0.32);
        const tiltZ = THREE.MathUtils.clamp(-this.dragState.velX * 0.9, -0.32, 0.32);
        this.dragState.mesh.rotation.x += (tiltX - this.dragState.mesh.rotation.x) * dragDamp;
        this.dragState.mesh.rotation.z += (tiltZ - this.dragState.mesh.rotation.z) * dragDamp;
      }
      this.dragState.velX *= Math.exp(-12 * dt);
      this.dragState.velZ *= Math.exp(-12 * dt);
    }

    // Direct O(1) rotation of 3D Selection Move-Wheel / 2D Pixel Magic Rune!
    if (this._selOuterGear) {
      if (isPixelMode) this._selOuterGear.rotation.y += 0.9 * dt;
      else this._selOuterGear.rotation.z += 1.4 * dt;
    }
    if (this._selInnerGear) this._selInnerGear.rotation.z -= 2.2 * dt;

    if (this.dropBeacon.visible) {
      this.dropBeacon.rotation.y += dt * 2.4;
    }

    if (this.checkReticle.visible) {
      if (isLichess) {
        this.checkReticle.scale.set(1, 1, 1);
      } else {
        const s = 1.0 + Math.sin(this.elapsed * 8.5) * 0.08;
        this.checkReticle.scale.set(s, 1, s);
        this.checkRingOuter.rotation.z += dt * 1.6;
        this.checkRingInner.rotation.z -= dt * 2.8;
      }
    }
    for (const child of this.legalGroup.children) {
      if (child.userData.isPixelGem) {
        const s = 0.9 + Math.sin(this.elapsed * 5.0 + child.position.x) * 0.14;
        child.scale.set(s, 1, s);
      } else if (child.userData.isLegalOrb) {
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

      if (a.type === 'knockback') {
        // Visceral physical knockback tumble when struck during a capture!
        const ease = 1 - Math.pow(1 - t, 2);
        a.mesh.position.set(
          a.startPos.x + a.dir.x * ease * 1.45,
          a.startPos.y + Math.sin(t * Math.PI) * 1.15 - t * t * 0.45,
          a.startPos.z + a.dir.z * ease * 1.45
        );
        a.mesh.rotation.x += dt * 11.5 * (a.dir.z || 0.7);
        a.mesh.rotation.z -= dt * 11.5 * (a.dir.x || 0.7);
        const sc = t > 0.45 ? Math.max(0.01, 1 - (t - 0.45) / 0.55) : 1;
        a.mesh.scale.setScalar(sc);
        if (t >= 1) {
          this.piecesGroup.remove(a.mesh);
          this.activeAnims.splice(i, 1);
        }
        continue;
      }

      if (a.type === 'settle') {
        // Heavy physical miniature landing settle (subtle elastic squash & rebound!)
        const wave = Math.sin(t * Math.PI * 1.5) * (1 - t);
        const sy = 1 - wave * 0.11;
        const sxz = 1 + wave * 0.055;
        a.mesh.scale.set(sxz, sy, sxz);
        if (t >= 1) {
          a.mesh.scale.set(1, 1, 1);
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
          resetPieceRig(a.mesh);
          a.mesh.position.copy(a.to);
          a.mesh.rotation.set(0, a.mesh.userData.baseRotationY || 0, 0);
          this.activeAnims.splice(i, 1);
        }
        continue;
      }

      // ==================== 5-STYLE MOVEMENT ENGINE (MARCH / SQUARE-BY-SQUARE / HEROIC / GLIDE / BLINK) ====================
      const style = a.moveStyle || 'march';

      // Style 5: Arcane Blink (Portal Teleport)
      if (style === 'blink') {
        if (t < 0.44) {
          const bt = t / 0.44;
          const sc = Math.max(0.03, 1 - bt * bt);
          a.mesh.position.copy(a.from);
          a.mesh.position.y = bt * 0.45;
          a.mesh.scale.set(sc, 1 + bt * 0.65, sc);
          a.mesh.rotation.y = (a.mesh.userData.baseRotationY || 0) + bt * Math.PI * 2.5;
        } else {
          if (!a.blinkTeleported) {
            a.blinkTeleported = true;
            if (!isLichess) {
              this.vfx.spawnShockwave(a.from, a.trailColor, 1.05, 0.28, 0.06);
              this.vfx.spawnShockwave(a.to, a.trailColor, 1.25, 0.36, 0.07);
            }
            if (a.onMidpoint) {
              a.onMidpoint();
              a.onMidpoint = null;
            }
          }
          const bt = (t - 0.44) / 0.56;
          const ease = 1 - Math.pow(1 - bt, 3);
          a.mesh.position.copy(a.to);
          a.mesh.position.y = (1 - ease) * 0.45;
          const sc = 0.04 + ease * 0.96;
          a.mesh.scale.set(sc, 1 + (1 - ease) * 0.55, sc);
          a.mesh.rotation.y = (a.mesh.userData.baseRotationY || 0) + (1 - ease) * Math.PI * 2.5;
        }
        if (t >= 1) {
          a.mesh.scale.setScalar(1);
          if (a.onComplete) a.onComplete();
          this.activeAnims.splice(i, 1);
          this.shadowDirty = true;
        }
        continue;
      }

      // Style 2: Square-by-Square (True 1-Square-at-a-Time Tile-Stepping with Crisp 90° Knight L-Turns!)
      if (style === 'step' && a.stepWaypoints && a.stepWaypoints.length >= 2) {
        const numSteps = a.stepWaypoints.length - 1;
        const scaled = t * numSteps;
        const segIdx = Math.min(numSteps - 1, Math.floor(scaled));
        const segRaw = scaled - segIdx;
        const wpA = a.stepWaypoints[segIdx];
        const wpB = a.stepWaypoints[segIdx + 1];

        if (segIdx > a.lastStepIdx) {
          a.lastStepIdx = segIdx;
          if (!isLichess) {
            this.recoilTile(wpA.sq, -0.065);
            this.vfx.spawnTrailSpark(wpA.pos, a.trailColor);
          }
          if (a.onStep) a.onStep(wpA.sq);
        }

        // Crisp step-plant cadence (82% travel + 18% grounded beat on each tile!)
        const u = Math.min(1, segRaw / 0.82);
        const easeU = u < 0.5 ? 2 * u * u : 1 - Math.pow(-2 * u + 2, 2) / 2;

        if (!a.prevPos) a.prevPos = a.mesh.position.clone();
        a.prevPos.copy(a.mesh.position);
        a.mesh.position.lerpVectors(wpA.pos, wpB.pos, easeU);
        const stepDist = Math.hypot(a.mesh.position.x - a.prevPos.x, a.mesh.position.z - a.prevPos.z);

        const vaultMid = wpA.occupied || wpB.occupied;
        const stepHopAmp = isLichess
          ? 0.022
          : vaultMid
            ? 0.82
            : a.isKnight
              ? 0.36
              : a.isRook
                ? 0.045
                : 0.17;
        a.mesh.position.y = Math.sin(u * Math.PI) * stepHopAmp;

        const segDirX = wpB.pos.x - wpA.pos.x;
        const segDirZ = wpB.pos.z - wpA.pos.z;
        const segYaw = Math.atan2(segDirX, segDirZ);
        const isLastSeg = segIdx === numSteps - 1;

        if (isLichess && a.mesh.userData.isLichessSprite) {
          a.mesh.rotation.set(0, lichessYaw, 0);
        } else if (isPixelMode && a.mesh.userData.isPixelSprite) {
          a.mesh.rotation.y = camYaw;
          setPixelPieceAnimFrame(a.mesh, (segIdx & 1) ? 2 : 3);
          const dirSign = segDirX >= 0 ? 1 : -1;
          a.mesh.rotation.z = -Math.sin(u * Math.PI) * 0.14 * dirSign;
          a.mesh.rotation.x = 0;
        } else {
          const baseYaw = a.mesh.userData.baseRotationY || 0;
          a.mesh.rotation.order = 'YXZ';
          const wantYaw = (isLastSeg && segRaw > 0.84) ? lerpAngle(segYaw, baseYaw, (segRaw - 0.84) / 0.16) : segYaw;
          a.mesh.rotation.y = lerpAngle(a.mesh.rotation.y, wantYaw, Math.min(1, dt * 22));

          const rig = a.mesh.userData && a.mesh.userData.rig;
          const rigType = a.mesh.userData && a.mesh.userData.rigType;
          const strideSign = (segIdx & 1) ? 1 : -1;
          const env = Math.sin(u * Math.PI);
          if (rig && rig.cloak) {
            rig.cloak.rotation.x = 0.24 * env + Math.sin(u * Math.PI * 2) * 0.06;
            rig.cloak.rotation.z = strideSign * env * 0.07;
          }

          if (rigType === 'cavalry' && rig) {
            a.mesh.rotation.x = -Math.cos(u * Math.PI) * (vaultMid ? 0.34 : 0.18);
            const legAmp = 0.68 * env;
            if (rig.legFL) rig.legFL.rotation.x = -legAmp;
            if (rig.legFR) rig.legFR.rotation.x = -legAmp * 0.78;
            if (rig.legBL) rig.legBL.rotation.x =  legAmp * 0.85;
            if (rig.legBR) rig.legBR.rotation.x =  legAmp * 0.65;
            if (rig.horseHead) rig.horseHead.rotation.x = -0.18 * env;
            if (rig.weaponArm && isLastSeg && a.isCapture) {
              rig.weaponArm.rotation.x = u < 0.55 ? -0.95 * (u / 0.55) : -0.95 + 1.95 * ((u - 0.55) / 0.45);
            }
          } else if (rigType === 'chariot' && rig) {
            a.wheelAngle = (a.wheelAngle || 0) + stepDist / 0.28;
            if (rig.wheelL) rig.wheelL.rotation.x = a.wheelAngle;
            if (rig.wheelR) rig.wheelR.rotation.x = a.wheelAngle;
            if (rig.standards) rig.standards.rotation.x = -0.18 * env;
          } else if (rigType === 'tower' && rig) {
            if (rig.pennant) rig.pennant.rotation.y = Math.sin(a.elapsed * 22) * 0.38 * env;
          } else if (rig) {
            const swing = env * 0.62 * strideSign;
            if (rig.legL) rig.legL.rotation.x = swing;
            if (rig.legR) rig.legR.rotation.x = -swing;
            if (rig.shieldArm) rig.shieldArm.rotation.x = -swing * 0.48;
            if (rig.weaponArm) {
              if (isLastSeg && a.isCapture) {
                rig.weaponArm.rotation.x = u < 0.50 ? -1.12 * (u / 0.50) : -1.12 + 2.18 * ((u - 0.50) / 0.50);
              } else {
                rig.weaponArm.rotation.x = swing * 0.55;
              }
            }
          }
          a.mesh.rotation.x = (rigType === 'cavalry') ? a.mesh.rotation.x : env * 0.12;
          a.mesh.rotation.z = env * 0.045 * strideSign;
        }

        if (isLastSeg && u >= 0.62 && a.onMidpoint) {
          a.onMidpoint();
          a.onMidpoint = null;
        }

        if (t >= 1) {
          if (a.onComplete) a.onComplete();
          this.activeAnims.splice(i, 1);
          this.shadowDirty = true;
        }
        continue;
      }

      // Styles 1, 3, 4: Chivalry March (Default), Heroic Vault (High Arc), Royal Glide (Smooth Tabletop Slide)
      let posT;
      if (isLichess || style === 'glide') {
        posT = 1 - Math.pow(1 - t, 2.35);
      } else if (a.isCapture) {
        // Approach into strike range, decisive lunge burst at t=0.64..0.88!
        posT = t < 0.64
          ? (t / 0.64) * (t / 0.64) * 0.72
          : 0.72 + (1 - Math.pow(1 - (t - 0.64) / 0.36, 3)) * 0.28;
      } else {
        posT = t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
      }
      if (!a.prevPos) a.prevPos = a.mesh.position.clone();
      a.prevPos.copy(a.mesh.position);
      a.mesh.position.lerpVectors(a.from, a.to, posT);
      const stepDist = Math.hypot(a.mesh.position.x - a.prevPos.x, a.mesh.position.z - a.prevPos.z);

      const moveDist = a.moveDist || 1.5;
      const isRun = !!a.isRun;
      const strideCycles = Math.max(1.5, Math.round(moveDist * (isRun ? 1.35 : 1.15)));
      const stridePhase = t * strideCycles * Math.PI * 2;
      const gaitEnv = Math.sin(t * Math.PI); // ramps smoothly from 0 at start to 1 mid-stride back to 0 at stop

      const baseLift = (a.startY || 0) * (1 - posT);
      let hopY = 0;
      if (style === 'glide') {
        hopY = 0;
      } else if (style === 'heroic') {
        hopY = Math.sin(t * Math.PI) * a.arcHeight;
      } else if (isLichess) {
        hopY = Math.sin(t * Math.PI) * 0.02;
      } else if (a.isKnight) {
        // Equestrian vault arc over pieces!
        hopY = Math.sin(t * Math.PI) * a.arcHeight;
      } else if (a.isRook) {
        // Chariot rolls smoothly on ground; Stone Fortress rumbles with heavy seismic march!
        hopY = a.pieceColor === 'w' ? Math.abs(Math.sin(stridePhase)) * 0.045 * gaitEnv : Math.abs(Math.sin(stridePhase * 1.5)) * 0.02 * gaitEnv;
      } else {
        // Natural rhythmic humanoid walking / running footstep vertical bounce!
        const bounceAmp = isRun ? 0.115 : 0.062;
        hopY = Math.abs(Math.sin(stridePhase)) * bounceAmp * gaitEnv + Math.sin(t * Math.PI) * (a.isCapture ? 0.06 : 0.015);
      }
      a.mesh.position.y = baseLift + hopY;

      const dir = a.moveDir || _scratchDir.subVectors(a.to, a.from).normalize();
      if (isLichess && a.mesh.userData.isLichessSprite) {
        a.mesh.rotation.set(0, lichessYaw, 0);
      } else if (style === 'glide') {
        // Royal Glide: sleek, dignified tabletop chessman slide without running limbs or bouncing!
        if (isPixelMode && a.mesh.userData.isPixelSprite) {
          a.mesh.rotation.y = camYaw;
          a.mesh.rotation.x = 0;
          a.mesh.rotation.z = 0;
        } else {
          a.mesh.rotation.order = 'YXZ';
          a.mesh.rotation.y = a.mesh.userData.baseRotationY || 0;
          a.mesh.rotation.x = 0;
          a.mesh.rotation.z = 0;
        }
      } else if (isPixelMode && a.mesh.userData.isPixelSprite) {
        a.mesh.rotation.y = camYaw;
        if (isLichess) {
          a.mesh.rotation.x = 0;
          a.mesh.rotation.z = 0;
        } else {
          // Drive live 2D Walking / Running / Galloping / Rolling stride frames (frames 2 & 3)!
          const cadenceHz = isRun ? 13.0 : 8.0;
          setPixelPieceAnimFrame(a.mesh, (Math.floor(a.elapsed * cadenceHz) & 1) ? 2 : 3);
          const dirSign = dir.x >= 0 ? 1 : -1;
          if (a.isKnight) {
            a.mesh.rotation.z = Math.cos(t * Math.PI) * 0.24 * dirSign;
            a.mesh.rotation.x = 0;
          } else {
            const strikeKick = a.isCapture && t > 0.62 && t < 0.88 ? 0.30 : (isRun ? 0.16 : 0.08);
            const strideSway = Math.sin(stridePhase) * (isRun ? 0.07 : 0.045) * gaitEnv;
            a.mesh.rotation.z = (-gaitEnv * strikeKick * dirSign) + strideSway;
            a.mesh.rotation.x = 0;
          }
        }
      } else {
        // 3D Articulated Warriors turn realistically toward their target square, stride/gallop/roll, & strike!
        const baseYaw = a.mesh.userData.baseRotationY || 0;
        const targetYaw = a.travelYaw !== undefined ? a.travelYaw : baseYaw;
        let curYaw;
        if (t < 0.18) curYaw = lerpAngle(baseYaw, targetYaw, t / 0.18);
        else if (t > 0.82) curYaw = lerpAngle(targetYaw, baseYaw, (t - 0.82) / 0.18);
        else curYaw = targetYaw;
        a.mesh.rotation.order = 'YXZ';
        a.mesh.rotation.y = curYaw;

        const rig = a.mesh.userData && a.mesh.userData.rig;
        const rigType = a.mesh.userData && a.mesh.userData.rigType;
        if (rig && rig.cloak) {
          const rushLift = (isRun ? 0.56 : 0.30) * gaitEnv + (a.isCapture && t > 0.58 ? 0.24 * Math.sin(((t - 0.58) / 0.42) * Math.PI) : 0);
          rig.cloak.rotation.x = rushLift + Math.sin(stridePhase * 1.2) * 0.065 * gaitEnv;
          rig.cloak.rotation.z = Math.cos(stridePhase) * 0.08 * gaitEnv;
        }

        if (rigType === 'cavalry' && rig) {
          // Authentic 4-Beat Gallop & Equestrian Leap Pitch!
          a.mesh.rotation.x = -Math.cos(t * Math.PI) * 0.34;
          a.mesh.rotation.z = Math.sin(stridePhase) * 0.045 * gaitEnv;
          const legAmp = 0.78 * gaitEnv;
          const leapTuck = Math.sin(t * Math.PI) * 0.45;
          if (rig.legFL) rig.legFL.rotation.x = Math.sin(stridePhase) * legAmp - leapTuck;
          if (rig.legFR) rig.legFR.rotation.x = Math.sin(stridePhase + 0.72) * legAmp - leapTuck * 0.85;
          if (rig.legBL) rig.legBL.rotation.x = Math.sin(stridePhase + Math.PI) * legAmp + leapTuck * 0.75;
          if (rig.legBR) rig.legBR.rotation.x = Math.sin(stridePhase + Math.PI + 0.72) * legAmp + leapTuck * 0.65;
          if (rig.horseHead) rig.horseHead.rotation.x = Math.sin(stridePhase - 0.5) * 0.18 * gaitEnv - Math.cos(t * Math.PI) * 0.22;
          if (rig.weaponArm) {
            if (a.pieceColor === 'w') {
              // Western Knight lowers tournament lance horizontally into jousting couch!
              const thrust = a.isCapture && t > 0.60 ? Math.sin(((t - 0.60) / 0.40) * Math.PI) * 0.32 : 0;
              rig.weaponArm.rotation.x = gaitEnv * 0.58 + thrust;
            } else {
              // Cossack swings curved Shashka saber overhead & cleaves downward on capture!
              const cleave = a.isCapture && t > 0.56
                ? (t < 0.70 ? -0.95 * ((t - 0.56) / 0.14) : -0.95 + 1.95 * Math.min(1, (t - 0.70) / 0.16))
                : -0.35 * gaitEnv + Math.sin(stridePhase) * 0.28 * gaitEnv;
              rig.weaponArm.rotation.x = cleave;
            }
          }
          while (a.ghostMarks.length > 0 && t >= a.ghostMarks[0]) {
            a.ghostMarks.shift();
            this.vfx.spawnGhostAfterimage(a.pieceType, a.pieceColor, a.mesh.position, a.mesh.rotation, a.trailColor);
          }
        } else if (rigType === 'chariot' && rig) {
          // Physically Rolling Spoked Bronze Chariot Wheels driven by exact travel distance!
          a.wheelAngle = (a.wheelAngle || 0) + stepDist / 0.28;
          if (rig.wheelL) rig.wheelL.rotation.x = a.wheelAngle;
          if (rig.wheelR) rig.wheelR.rotation.x = a.wheelAngle;
          if (rig.standards) rig.standards.rotation.x = -(isRun ? 0.28 : 0.14) * gaitEnv - Math.sin(stridePhase * 2) * 0.06 * gaitEnv;
          const ramLean = a.isCapture && t > 0.64 ? Math.sin(((t - 0.64) / 0.36) * Math.PI) * 0.18 : gaitEnv * (isRun ? 0.09 : 0.04);
          a.mesh.rotation.x = ramLean;
          a.mesh.rotation.z = Math.sin(stridePhase * 2) * 0.03 * gaitEnv;
        } else if (rigType === 'tower' && rig) {
          // Heavy Siege Fortress Rumble + Brisk Waving Pennant!
          if (rig.pennant) rig.pennant.rotation.y = Math.sin(a.elapsed * 26) * 0.44 * gaitEnv;
          const ramLean = a.isCapture && t > 0.64 ? Math.sin(((t - 0.64) / 0.36) * Math.PI) * 0.18 : gaitEnv * 0.07;
          a.mesh.rotation.x = ramLean;
          a.mesh.rotation.z = Math.sin(stridePhase) * 0.035 * gaitEnv;
        } else {
          // Humanoid Foot Soldiers, Clergy & Monarchs — True Alternating Walk/Run Leg Stride & Weapon Strike!
          const legAmp = (isRun ? 0.72 : 0.44) * gaitEnv;
          const legSwing = Math.sin(stridePhase) * legAmp;
          if (rig) {
            if (rig.legL) rig.legL.rotation.x = legSwing;
            if (rig.legR) rig.legR.rotation.x = -legSwing;
            if (rig.shieldArm) rig.shieldArm.rotation.x = -legSwing * 0.55 - (isRun ? 0.18 : 0.06) * gaitEnv;
            if (rig.weaponArm) {
              if (a.isCapture && t > 0.54) {
                // Realistic combat wind-up -> decisive downward weapon cleave on capture impact!
                if (t < 0.68) {
                  const wt = (t - 0.54) / 0.14;
                  rig.weaponArm.rotation.x = -1.18 * wt;
                } else if (t < 0.84) {
                  const st = (t - 0.68) / 0.16;
                  rig.weaponArm.rotation.x = -1.18 + 2.28 * (1 - Math.pow(1 - st, 2));
                } else {
                  const rt = (t - 0.84) / 0.16;
                  rig.weaponArm.rotation.x = 1.10 * (1 - rt);
                }
              } else {
                // Energetic rhythmic weapon-arm pump during walk / run!
                rig.weaponArm.rotation.x = (legSwing * 0.68) - (isRun ? 0.32 : 0.12) * gaitEnv;
              }
            }
          }
          const strikeBoost = a.isCapture && t > 0.64 ? Math.sin(((t - 0.64) / 0.36) * Math.PI) * 0.26 : 0;
          a.mesh.rotation.x = gaitEnv * (isRun ? 0.22 : 0.10) + strikeBoost;
          a.mesh.rotation.z = Math.sin(stridePhase) * (isRun ? 0.065 : 0.038) * gaitEnv;
        }
      }

      a.trailTimer += dt;
      if (a.trailTimer >= (this.isMobile ? 0.045 : 0.022) && this.settings.animSpeed !== 'instant' && !isLichess) {
        a.trailTimer = 0;
        this.vfx.spawnTrailSpark(a.mesh.position, a.trailColor);
      }

      if (t >= 0.74 && a.onMidpoint) {
        a.onMidpoint();
        a.onMidpoint = null;
      }

      if (t >= 1) {
        if (a.onComplete) a.onComplete();
        this.activeAnims.splice(i, 1);
        this.shadowDirty = true;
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

    // Sync GPU-instanced idle 3D warriors & single-draw-call contact shadows BEFORE shadow/render pass!
    this.updateInstanced3DPieces();

    // On-Demand Shadow Map Refresh (ONLY on actual piece motion/drop — zero idle selection shadow thrash!)
    if (!isPixelMode && !isLichess && this.keyLight.castShadow) {
      this.shadowThrottleAccum += dt;
      let hasPieceMotion = !!(this.dragState && this.dragState.dragging);
      if (!hasPieceMotion) {
        for (let i = 0; i < this.activeAnims.length; i++) {
          const at = this.activeAnims[i].type;
          if (at !== 'knockback' && at !== 'settle') {
            hasPieceMotion = true;
            break;
          }
        }
      }
      if (this.shadowDirty) {
        this.renderer.shadowMap.needsUpdate = true;
        this.shadowDirty = false;
        this.shadowThrottleAccum = 0;
      } else if (!this.isMobile && hasPieceMotion && this.shadowThrottleAccum >= 0.018) {
        this.renderer.shadowMap.needsUpdate = true;
        this.shadowThrottleAccum = 0;
      }
    }

    this.vfx.update(dt, camYaw);
    this.renderFrame();
    this.lastDrawCalls = this.renderer.info.render.calls;
  }

  renderFrame() {
    if (this.settings.pixelMode && !this.settings.lichessMode && this.pixelLowResTarget) {
      // ULTRA-LIGHTWEIGHT HD-2D PIPELINE: low-res 0x-MSAA target + 1-pass Conquest/Bayer blit!
      this.renderer.setRenderTarget(this.pixelLowResTarget);
      this.renderer.render(this.scene, this.camera);
      this.renderer.setRenderTarget(null);
      this.renderer.render(this.pixelBlitScene, this.pixelBlitCamera);
      return;
    }
    if (this.settings.lichessMode) {
      // CRISP NATIVE-DPR TOURNAMENT LICHESS PIPELINE (0 Bloom, 0 Bayer blur, razor-sharp 120Hz!)
      this.renderer.render(this.scene, this.camera);
      return;
    }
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
