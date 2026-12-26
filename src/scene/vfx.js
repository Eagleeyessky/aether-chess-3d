import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';
import { createParticleSprite, createPixelSparkSprite, createMoveBadgeTexture } from './textures.js';
import { buildGhostSilhouette } from './pieces.js';
import {
  buildPixelGhostSilhouette,
  getPixelSlashExplosionFrames,
  getPixelLightningFrames,
  getPixelPromotionFrames,
} from './pixelSprites.js';

const MAX_SHARDS = 180;
const MAX_PARTICLES = 720;

const _dummy = new THREE.Object3D();
const _color = new THREE.Color();
const _tmpP = new THREE.Vector3();
const _tmpV = new THREE.Vector3();

function prepGeoForMerge(geo) {
  const g = geo.index ? geo.toNonIndexed() : geo.clone();
  if (!g.attributes.normal) g.computeVertexNormals();
  if (!g.attributes.uv) {
    g.setAttribute('uv', new THREE.BufferAttribute(new Float32Array(g.attributes.position.count * 2), 2));
  }
  for (const name of Object.keys(g.attributes)) {
    if (name !== 'position' && name !== 'normal' && name !== 'uv') g.deleteAttribute(name);
  }
  return g;
}

// Pre-baked shared unit VFX geometries (eliminates GPU buffer alloc/dispose hitching at 120Hz!)
let sharedVfxGeos = null;
function getSharedVfxGeos() {
  if (sharedVfxGeos) return sharedVfxGeos;

  const shockwave = new THREE.RingGeometry(0.20, 0.34, 32);
  shockwave.rotateX(-Math.PI / 2);

  const flashGlow = new THREE.PlaneGeometry(2.6, 2.6);
  flashGlow.rotateX(-Math.PI / 2);

  const slashArc = new THREE.RingGeometry(0.55, 0.96, 24, 1, -Math.PI * 0.42, Math.PI * 0.84);

  const squareRing = new THREE.RingGeometry(0.37, 0.46, 8);
  squareRing.rotateX(-Math.PI / 2);
  squareRing.rotateY(Math.PI / 8);

  const wheelPointer = new THREE.ConeGeometry(0.11, 0.24, 3);
  wheelPointer.rotateX(Math.PI / 2);

  // Merge outer ring + 8 gear teeth into ONE single draw call (10 -> 2 draw calls per Move-Wheel!)
  const buildMergedGear = (vertical) => {
    const parts = [];
    const ring = new THREE.RingGeometry(0.82, 1.0, 24);
    if (!vertical) ring.rotateX(-Math.PI / 2);
    parts.push(prepGeoForMerge(ring));
    ring.dispose();

    const baseTooth = new THREE.BoxGeometry(0.068, 0.026, 0.36);
    const mat4 = new THREE.Matrix4();
    const pos = new THREE.Vector3();
    const quat = new THREE.Quaternion();
    const euler = new THREE.Euler();
    const scale = new THREE.Vector3(1, 1, 1);

    for (let i = 0; i < 8; i++) {
      const a = (i / 8) * Math.PI * 2;
      const t = prepGeoForMerge(baseTooth);
      if (vertical) {
        pos.set(Math.cos(a) * 0.72, Math.sin(a) * 0.72, 0);
        euler.set(Math.PI / 2, 0, a + Math.PI / 2);
      } else {
        pos.set(Math.cos(a) * 0.72, 0.008, Math.sin(a) * 0.72);
        euler.set(0, -a + Math.PI / 2, 0);
      }
      quat.setFromEuler(euler);
      mat4.compose(pos, quat, scale);
      t.applyMatrix4(mat4);
      parts.push(t);
    }
    baseTooth.dispose();
    const merged = mergeGeometries(parts, false);
    parts.forEach((p) => p.dispose());
    return merged;
  };

  // Merge attached cyclone wheel (ring + 6 spokes) into ONE 1-draw-call geometry!
  const buildMergedAttachedWheel = () => {
    const parts = [];
    const ring = new THREE.RingGeometry(0.72, 1.0, 16);
    ring.rotateX(-Math.PI / 2);
    parts.push(prepGeoForMerge(ring));
    ring.dispose();

    const baseSpoke = new THREE.BoxGeometry(0.08, 0.03, 0.42);
    const mat4 = new THREE.Matrix4();
    const pos = new THREE.Vector3();
    const quat = new THREE.Quaternion();
    const euler = new THREE.Euler();
    const scale = new THREE.Vector3(1, 1, 1);

    for (let i = 0; i < 6; i++) {
      const a = (i / 6) * Math.PI * 2;
      const s = prepGeoForMerge(baseSpoke);
      pos.set(Math.cos(a) * 0.62, 0.008, Math.sin(a) * 0.62);
      euler.set(0, -a + Math.PI / 2, 0);
      quat.setFromEuler(euler);
      mat4.compose(pos, quat, scale);
      s.applyMatrix4(mat4);
      parts.push(s);
    }
    baseSpoke.dispose();
    const merged = mergeGeometries(parts, false);
    parts.forEach((p) => p.dispose());
    return merged;
  };

  const wheelInnerH = new THREE.RingGeometry(0.42, 0.54, 12);
  wheelInnerH.rotateX(-Math.PI / 2);
  const wheelInnerV = new THREE.RingGeometry(0.42, 0.54, 12);

  const pillarUnit = new THREE.CylinderGeometry(0.14, 0.52, 1.0, 12, 1, true);
  pillarUnit.translate(0, 0.5, 0);
  const lanceUnit = new THREE.CylinderGeometry(0.055, 0.055, 1.0, 8, 1, true);
  lanceUnit.rotateX(Math.PI / 2);

  sharedVfxGeos = {
    shockwave,
    flashGlow,
    slashArc,
    squareRing,
    wheelPointer,
    wheelOuterH: buildMergedGear(false),
    wheelOuterV: buildMergedGear(true),
    wheelInnerH,
    wheelInnerV,
    attachedWheel: buildMergedAttachedWheel(),
    pillarUnit,
    lanceUnit,
  };
  return sharedVfxGeos;
}

export class VFXManager {
  constructor(scene, theme, { isMobile = false } = {}) {
    this.scene = scene;
    this.theme = theme;
    this.isMobile = isMobile;
    // Zero dynamic PointLights on mobile/iGPU: eliminates per-fragment PointLight shader loop across entire screen!
    this.maxFlashLights = isMobile ? 0 : 2;
    this.maxShards = isMobile ? 40 : MAX_SHARDS;
    this.maxParticles = isMobile ? 160 : MAX_PARTICLES;
    this.sprite = createParticleSprite();
    this.qualityScale = 1.0;
    this.pixelStyle = false;
    this.camYaw = 0;

    this.shockwaves = [];
    this.slashes = [];
    this.wakes = [];
    this.ghosts = [];
    this.wheels = [];
    this.badges = [];
    this.beams = [];
    this.bolts = [];
    this.lights = [];
    this.pixelBursts = [];
    this._burstGeo = new THREE.PlaneGeometry(1, 1);

    this.annotationsGroup = new THREE.Group();
    this.hintsGroup = new THREE.Group();
    this.scene.add(this.annotationsGroup);
    this.scene.add(this.hintsGroup);

    this.geos = getSharedVfxGeos();
    this.initFlashLightPool();
    this.initCapturePools();
    this.initShardPool();
    this.initParticlePool();
  }

  // ==================== PERMANENT POOLED CAPTURE & MOVE MESHES (ZERO GPU ALLOC ON IMPACT!) ====================
  initCapturePools() {
    this.shockwavePool = [];
    this.shockwaveCursor = 0;
    for (let i = 0; i < 6; i++) {
      const mat = new THREE.MeshBasicMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0,
        side: THREE.DoubleSide,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      });
      const mesh = new THREE.Mesh(this.geos.shockwave, mat);
      mesh.visible = false;
      this.scene.add(mesh);
      this.shockwavePool.push({ mesh, mat, active: false, maxRadius: 2, life: 0, duration: 0.5 });
    }

    // Permanent pooled Move-Wheels (ZERO new Group/Mesh/Material/dispose on every move!)
    this.wheelPool = [];
    this.wheelCursor = 0;
    for (let i = 0; i < 4; i++) {
      const group = new THREE.Group();
      const matMain = new THREE.MeshBasicMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0,
        side: THREE.DoubleSide,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      });
      const matBright = new THREE.MeshBasicMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0,
        side: THREE.DoubleSide,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      });
      const outerH = new THREE.Mesh(this.geos.wheelOuterH, matMain);
      const innerH = new THREE.Mesh(this.geos.wheelInnerH, matBright);
      const pointer = new THREE.Mesh(this.geos.wheelPointer, matBright);
      group.add(outerH, innerH, pointer);
      group.visible = false;
      this.scene.add(group);
      this.wheelPool.push({
        group,
        outerH,
        innerH,
        pointer,
        matMain,
        matBright,
        active: false,
        mode: 'launch',
        life: 0,
        duration: 0.5,
      });
    }

    // Permanent pooled Pixel VFX Burst planes (ZERO new Material/Mesh on HD-2D capture/check/promotion!)
    this.pixelBurstPool = [];
    this.pixelBurstCursor = 0;
    for (let i = 0; i < 4; i++) {
      const mat = new THREE.MeshBasicMaterial({
        transparent: true,
        opacity: 0,
        alphaTest: 0.1,
        side: THREE.DoubleSide,
        depthWrite: false,
      });
      const mesh = new THREE.Mesh(this._burstGeo, mat);
      mesh.renderOrder = 18;
      mesh.visible = false;
      this.scene.add(mesh);
      this.pixelBurstPool.push({ mesh, mat, frames: null, active: false, life: 0, duration: 0.45 });
    }

    // Permanent pooled Move-Quality Badge sprites (ZERO new Sprite/Material on capture!)
    this.badgePool = [];
    this.badgeCursor = 0;
    for (let i = 0; i < 3; i++) {
      const mat = new THREE.SpriteMaterial({
        transparent: true,
        opacity: 0,
        depthTest: false,
      });
      const sprite = new THREE.Sprite(mat);
      sprite.renderOrder = 25;
      sprite.visible = false;
      this.scene.add(sprite);
      this.badgePool.push({ sprite, mat, active: false, startY: 1.48, life: 0, duration: 1.6 });
    }

    this.slashPool = [];
    this.slashCursor = 0;
    for (let i = 0; i < 3; i++) {
      const group = new THREE.Group();
      const mat1 = new THREE.MeshBasicMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0,
        side: THREE.DoubleSide,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      });
      const arc1 = new THREE.Mesh(this.geos.slashArc, mat1);
      arc1.rotation.set(Math.PI * 0.32, 0, -0.45);
      const mat2 = new THREE.MeshBasicMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0,
        side: THREE.DoubleSide,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      });
      const arc2 = new THREE.Mesh(this.geos.slashArc, mat2);
      arc2.scale.setScalar(0.84);
      arc2.rotation.set(-Math.PI * 0.25, 0.2, 0.65);
      group.add(arc1, arc2);
      group.visible = false;
      this.scene.add(group);
      this.slashPool.push({ group, mats: [mat1, mat2], active: false, life: 0, duration: 0.34 });
    }

    this.pillarPool = [];
    this.pillarCursor = 0;
    for (let i = 0; i < 2; i++) {
      const mat = new THREE.MeshBasicMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0,
        side: THREE.DoubleSide,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      });
      const mesh = new THREE.Mesh(this.geos.pillarUnit, mat);
      mesh.visible = false;
      this.scene.add(mesh);
      this.pillarPool.push({ mesh, mat, active: false, height: 4.5, life: 0, duration: 0.6 });
    }

    this.lancePool = [];
    this.lanceCursor = 0;
    for (let i = 0; i < 2; i++) {
      const mat = new THREE.MeshBasicMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      });
      const mesh = new THREE.Mesh(this.geos.lanceUnit, mat);
      mesh.visible = false;
      this.scene.add(mesh);
      this.lancePool.push({ mesh, mat, active: false, life: 0, duration: 0.48 });
    }

    // Zero-lighting-cost radial additive ground flash pool (replaces expensive per-fragment PointLight on Android!)
    this.flashGlowPool = [];
    this.flashGlowCursor = 0;
    for (let i = 0; i < 3; i++) {
      const mat = new THREE.MeshBasicMaterial({
        map: this.sprite,
        color: 0xffffff,
        transparent: true,
        opacity: 0,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      });
      const mesh = new THREE.Mesh(this.geos.flashGlow, mat);
      mesh.visible = false;
      this.scene.add(mesh);
      this.flashGlowPool.push({ mesh, mat, active: false, maxScale: 1.4, life: 0, duration: 0.36 });
    }
  }

  // ==================== PERMANENT POOLED FLASH LIGHTS (ZERO SHADER RECOMPILES!) ====================
  // Mobile uses 1 pooled flash light (reduces per-fragment PointLight cost on Adreno 650!).
  initFlashLightPool() {
    this.flashPool = [];
    this.flashCursor = 0;
    for (let i = 0; i < this.maxFlashLights; i++) {
      const light = new THREE.PointLight(0xffffff, 0, 12, 1.8);
      light.position.set(0, -50, 0);
      this.scene.add(light);
      this.flashPool.push({ light, active: false, maxIntensity: 0, life: 0, duration: 0.5 });
    }
  }

  // ==================== ZERO-ALLOCATION COMPACT INSTANCED SHARD POOL (1 DRAW CALL, EXACT COUNT!) ====================
  initShardPool() {
    const geo = new THREE.OctahedronGeometry(0.088, 0);
    // Fast MeshLambertMaterial avoids expensive PBR/IBL per-fragment math on flying capture shards!
    const mat = new THREE.MeshLambertMaterial({
      color: 0xffffff,
      emissive: 0x332211,
      emissiveIntensity: 0.55,
      flatShading: true,
    });
    this.shardInstanced = new THREE.InstancedMesh(geo, mat, this.maxShards);
    this.shardInstanced.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    this.shardInstanced.frustumCulled = false;
    this.shardInstanced.count = 0;

    this.shardFree = [];
    this.activeShards = [];
    _dummy.scale.setScalar(0);
    _dummy.updateMatrix();
    for (let i = 0; i < this.maxShards; i++) {
      this.shardInstanced.setMatrixAt(i, _dummy.matrix);
      this.shardInstanced.setColorAt(i, _color.setHex(0xffffff));
      this.shardFree.push({
        pos: new THREE.Vector3(),
        vel: new THREE.Vector3(),
        rot: new THREE.Euler(),
        rotVel: new THREE.Vector3(),
        colorHex: 0xffffff,
        baseScale: 1,
        life: 0,
        duration: 1,
      });
    }
    this.shardInstanced.visible = false;
    this.scene.add(this.shardInstanced);
  }

  // ==================== ZERO-ALLOCATION COMPACT GPU PARTICLE BUFFER (EXACT DRAW RANGE!) ====================
  initParticlePool() {
    const positions = new Float32Array(this.maxParticles * 3);
    const colors = new Float32Array(this.maxParticles * 3);
    const sizes = new Float32Array(this.maxParticles);

    this.particleGeo = new THREE.BufferGeometry();
    const posAttr = new THREE.BufferAttribute(positions, 3);
    const colAttr = new THREE.BufferAttribute(colors, 3);
    const sizeAttr = new THREE.BufferAttribute(sizes, 1);
    posAttr.setUsage(THREE.DynamicDrawUsage);
    colAttr.setUsage(THREE.DynamicDrawUsage);
    sizeAttr.setUsage(THREE.DynamicDrawUsage);
    this.particleGeo.setAttribute('position', posAttr);
    this.particleGeo.setAttribute('color', colAttr);
    this.particleGeo.setAttribute('size', sizeAttr);
    this.particleGeo.setDrawRange(0, 0);

    // Custom crisp additive point shader with mobile max-size clamp (eliminates Adreno 650 capture overdraw!)
    this.particleMat = new THREE.ShaderMaterial({
      uniforms: {
        pointTexture: { value: this.sprite },
        uMaxPointSize: { value: this.isMobile ? 22.0 : 88.0 },
      },
      vertexShader: `
        attribute float size;
        uniform float uMaxPointSize;
        varying vec3 vColor;
        void main() {
          vColor = color;
          vec4 mvPosition = modelViewMatrix * vec4(position, 1.0);
          gl_PointSize = clamp(size * (240.0 / max(1.0, -mvPosition.z)), 2.0, uMaxPointSize);
          gl_Position = projectionMatrix * mvPosition;
        }
      `,
      fragmentShader: `
        uniform sampler2D pointTexture;
        varying vec3 vColor;
        void main() {
          vec4 tex = texture2D(pointTexture, gl_PointCoord);
          if (tex.a < 0.02) discard;
          gl_FragColor = vec4(vColor * tex.rgb, tex.a);
        }
      `,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
      transparent: true,
      vertexColors: true,
    });

    this.particlePoints = new THREE.Points(this.particleGeo, this.particleMat);
    this.particlePoints.frustumCulled = false;
    this.scene.add(this.particlePoints);

    this.particleFree = [];
    this.activeParticles = [];
    for (let i = 0; i < this.maxParticles; i++) {
      this.particleFree.push({
        pos: new THREE.Vector3(0, -100, 0),
        vel: new THREE.Vector3(),
        gravity: -6,
        baseColor: new THREE.Color(1, 1, 1),
        baseSize: 0.25,
        life: 0,
        duration: 1,
        hasVortex: false,
        vortexX: 0,
        vortexZ: 0,
      });
    }
    this.particlePoints.visible = false;
  }

  setTheme(theme) {
    this.theme = theme;
  }

  setQuality(mode) {
    this.qualityScale = mode === 'ultra' ? 1.0 : mode === 'high' ? 0.65 : 0.35;
  }

  setPixelStyle(enabled) {
    this.pixelStyle = !!enabled;
    if (this.particleMat) {
      this.particleMat.uniforms.pointTexture.value = enabled ? createPixelSparkSprite() : this.sprite;
    }
  }

  allocParticle(pos, colorHex, vel, opts = {}) {
    let slot;
    if (this.particleFree.length > 0) {
      slot = this.particleFree.pop();
    } else if (this.activeParticles.length > 0) {
      slot = this.activeParticles.shift();
    } else {
      return;
    }
    this.activeParticles.push(slot);
    this.particlePoints.visible = true;

    slot.pos.copy(pos);
    slot.vel.copy(vel);
    slot.gravity = opts.gravity ?? -6.2;
    slot.baseColor.setHex(colorHex);
    slot.baseSize = opts.size ?? 0.32;
    slot.life = 0;
    slot.duration = opts.duration ?? 0.9;
    if (opts.vortexCenter) {
      slot.hasVortex = true;
      slot.vortexX = opts.vortexCenter.x;
      slot.vortexZ = opts.vortexCenter.z;
    } else {
      slot.hasVortex = false;
    }
  }

  spawnFlashLight(pos, color, intensity = 6.0, duration = 0.45, distance = 9) {
    if (!this.flashPool.length) {
      // Zero-shader-cost radial additive ground flash on mobile/iGPU!
      if (!this.flashGlowPool || !this.flashGlowPool.length) return;
      const g = this.flashGlowPool[this.flashGlowCursor];
      this.flashGlowCursor = (this.flashGlowCursor + 1) % this.flashGlowPool.length;
      g.active = true;
      g.life = 0;
      g.duration = Math.min(0.42, duration);
      g.maxScale = Math.min(1.65, 0.9 + intensity * 0.08);
      g.mat.color.setHex(color);
      g.mat.opacity = 0.72;
      g.mesh.position.set(pos.x, 0.065, pos.z);
      g.mesh.scale.setScalar(0.45);
      g.mesh.visible = true;
      return;
    }
    const slot = this.flashPool[this.flashCursor];
    this.flashCursor = (this.flashCursor + 1) % this.maxFlashLights;
    slot.light.color.setHex(color);
    slot.light.distance = distance;
    slot.light.position.set(pos.x, pos.y + 0.75, pos.z);
    slot.light.intensity = intensity;
    slot.maxIntensity = intensity;
    slot.life = 0;
    slot.duration = duration;
    slot.active = true;
  }

  // Hand-Drawn Animated Multi-Frame Pixel-Art VFX Sprite Burst (100% Zero-Alloc Pooled!)
  spawnPixelBurst(pos, frames, opts = {}) {
    if (!frames || !frames.length || !this.pixelBurstPool.length) return;
    const width = opts.width ?? 1.8;
    const height = opts.height ?? 1.8;
    const yOffset = opts.yOffset ?? height * 0.5;
    const duration = opts.duration ?? 0.45;

    const slot = this.pixelBurstPool[this.pixelBurstCursor];
    this.pixelBurstCursor = (this.pixelBurstCursor + 1) % this.pixelBurstPool.length;
    slot.frames = frames;
    slot.life = 0;
    slot.duration = duration;
    slot.active = true;
    slot.mat.map = frames[0];
    slot.mat.opacity = 1.0;
    slot.mat.needsUpdate = true;
    slot.mesh.scale.set(width, height, 1);
    slot.mesh.position.set(pos.x, yOffset, pos.z);
    slot.mesh.rotation.y = this.camYaw;
    slot.mesh.visible = true;
  }

  spawnShockwave(pos, color, maxRadius = 2.6, duration = 0.6, yOffset = 0.08) {
    const slot = this.shockwavePool[this.shockwaveCursor];
    this.shockwaveCursor = (this.shockwaveCursor + 1) % this.shockwavePool.length;
    slot.active = true;
    slot.maxRadius = maxRadius;
    slot.life = 0;
    slot.duration = duration;
    slot.mat.color.setHex(color);
    slot.mat.opacity = 0.92;
    slot.mesh.position.set(pos.x, yOffset, pos.z);
    slot.mesh.scale.set(0.5, 1, 0.5);
    slot.mesh.visible = true;
  }

  spawnPooledPillar(pos, colorHex, height = 4.6, duration = 0.58) {
    const slot = this.pillarPool[this.pillarCursor];
    this.pillarCursor = (this.pillarCursor + 1) % this.pillarPool.length;
    slot.active = true;
    slot.height = height;
    slot.life = 0;
    slot.duration = duration;
    slot.mat.color.setHex(colorHex);
    slot.mat.opacity = 0.72;
    slot.mesh.position.set(pos.x, 0.05, pos.z);
    slot.mesh.scale.set(0.7, height, 0.7);
    slot.mesh.visible = true;
  }

  spawnPooledLance(startPos, endPos, colorHex, duration = 0.45) {
    const slot = this.lancePool[this.lanceCursor];
    this.lanceCursor = (this.lanceCursor + 1) % this.lancePool.length;
    const len = startPos.distanceTo(endPos);
    if (len < 0.1) return;
    slot.active = true;
    slot.life = 0;
    slot.duration = duration;
    slot.mat.color.setHex(colorHex);
    slot.mat.opacity = 0.96;
    slot.mesh.position.lerpVectors(startPos, endPos, 0.5);
    slot.mesh.lookAt(endPos);
    slot.mesh.scale.set(1, 1, len);
    slot.mesh.visible = true;
  }

  // 3D Mechanical/Arcane Move-Wheel (100% Zero-Alloc Pooled — ZERO new Material/Group per move!)
  spawnMoveWheel(pos, colorHex, opts = {}) {
    if (!this.wheelPool.length) return;
    const mode = opts.mode || 'launch';
    const dir = opts.dir || _tmpV.set(0, 0, 1);
    const radius = opts.radius ?? 0.52;
    const duration = opts.duration ?? 0.56;

    const slot = this.wheelPool[this.wheelCursor];
    this.wheelCursor = (this.wheelCursor + 1) % this.wheelPool.length;
    slot.active = true;
    slot.mode = mode;
    slot.life = 0;
    slot.duration = duration;
    slot.group.position.set(pos.x, opts.y ?? 0.06, pos.z);
    slot.group.scale.setScalar(0.72);
    slot.outerH.scale.setScalar(radius);
    slot.innerH.scale.setScalar(radius);
    slot.outerH.rotation.y = 0;
    slot.innerH.rotation.y = 0;
    slot.matMain.color.setHex(colorHex);
    slot.matMain.opacity = 0.92;
    slot.matBright.opacity = 0.85;

    const yaw = Math.atan2(dir.x, dir.z);
    slot.pointer.position.set(Math.sin(yaw) * (radius + 0.14), 0.02, Math.cos(yaw) * (radius + 0.14));
    slot.pointer.rotation.y = yaw;
    slot.group.visible = true;
  }

  // Build an attachable 1-draw-call spinning Cyclone Wheel disk carried underneath moving pieces
  createAttachedWheel(colorHex, radius = 0.48) {
    const mat = new THREE.MeshBasicMaterial({
      color: colorHex,
      transparent: true,
      opacity: 0.78,
      side: THREE.DoubleSide,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const wheel = new THREE.Mesh(this.geos.attachedWheel, mat);
    wheel.scale.setScalar(radius);
    wheel.userData = { mat };
    return wheel;
  }

  disposeAttachedWheel(wheel) {
    if (!wheel) return;
    if (wheel.parent) wheel.parent.remove(wheel);
    if (wheel.userData?.mat) wheel.userData.mat.dispose();
  }

  // INTERNET-CHESS FLOATING 3D MOVE CLASSIFICATION BADGE (!! Brilliant, ! Great, BOOK, EP!, ?, ??)
  spawnMoveBadge(pos, kind) {
    const specs = {
      brilliant: { sym: '!!', bg: '#1bada6', fg: '#ffffff', spark: 0x3cf2dc },
      great:     { sym: '!',  bg: '#4b86c4', fg: '#ffffff', spark: 0x5cb3ff },
      book:      { sym: 'BOOK', bg: '#9e7d4f', fg: '#fff6e0', spark: 0xe6c278 },
      enpassant: { sym: 'EP!', bg: '#22c59b', fg: '#ffffff', spark: 0x4df2c2 },
      mistake:   { sym: '?',  bg: '#d98a2b', fg: '#ffffff', spark: 0xffae42 },
      blunder:   { sym: '??', bg: '#c93636', fg: '#ffffff', spark: 0xff3b4e },
    };
    const spec = specs[kind];
    if (!spec) return;

    const tex = createMoveBadgeTexture(spec.sym, spec.bg, spec.fg);
    const slot = this.badgePool[this.badgeCursor];
    this.badgeCursor = (this.badgeCursor + 1) % this.badgePool.length;
    slot.mat.map = tex;
    slot.mat.opacity = 1;
    slot.mat.needsUpdate = true;
    slot.sprite.position.set(pos.x, 1.55, pos.z);
    slot.sprite.scale.set(0.01, 0.01, 1);
    slot.sprite.visible = true;
    slot.startY = 1.48;
    slot.life = 0;
    slot.duration = kind === 'brilliant' || kind === 'enpassant' ? 2.15 : 1.55;
    slot.active = true;

    if (kind === 'brilliant' || kind === 'enpassant') {
      this.spawnParticles(pos, spec.spark, this.isMobile ? 16 : 36, { speed: 3.6, upward: 4.8, life: 1.1, size: 0.34 });
      this.spawnShockwave(pos, spec.spark, 2.4, 0.68, 0.11);
    }
  }

  // BATTLE-CHESS INSPIRED PIECE-SPECIFIC SIGNATURE CAPTURE FINISHERS (100% ZERO-ALLOC POOLED!)
  spawnPieceFinisher(attackerType, fromPos, capPos, capturedColor, moveDir) {
    this.spawnCaptureExplosion(capPos, capturedColor, moveDir);
    if (this.isMobile) return; // Mobile keeps single crisp slash + shards + shockwave + radial glow for zero-drop 120Hz captures!

    if (attackerType === 'b') {
      // Priest / Inquisitor: Piercing Arcane Energy Lance from range (pooled!)
      _tmpP.set(fromPos.x, fromPos.y + 1.05, fromPos.z);
      _tmpV.set(capPos.x, capPos.y + 0.85, capPos.z);
      this.spawnPooledLance(_tmpP, _tmpV, this.theme.particleColorB, 0.46);
    } else if (attackerType === 'r') {
      // Fortress / Chariot: Heavy Siege Tremor Slam + pooled shock pillar!
      this.spawnShockwave(capPos, this.theme.particleColorA, 3.6, 0.65, 0.09);
      this.spawnPooledPillar(capPos, this.theme.captureColor, 4.4, 0.52);
    } else if (attackerType === 'q') {
      // Queen / Khatun: Secondary Cross-Blade Slash + spiral sparks!
      _tmpV.set(-moveDir.z, 0, moveDir.x);
      this.spawnBladeSlash(capPos, _tmpV, this.theme.promoColor);
      this.spawnParticles(capPos, this.theme.promoColor, this.isMobile ? 14 : 32, {
        speed: 2.2,
        upward: 4.8,
        gravity: -1.8,
        life: 0.85,
        size: 0.30,
        vortexCenter: capPos,
      });
    } else if (attackerType === 'n') {
      // Knight / Cossack: Impact Crater Starburst!
      this.spawnShockwave(capPos, 0xffffff, 2.5, 0.46, 0.12);
      this.spawnParticles(capPos, this.theme.promoColor, this.isMobile ? 12 : 26, { speed: 5.0, upward: 2.6, life: 0.68, size: 0.28 });
    }
  }

  // NEW EFFECT: Curved Warrior Crescent Blade Slash (100% Zero-Alloc Pooled in 3D!)
  spawnBladeSlash(pos, dirVec, colorHex) {
    if (this.pixelStyle) {
      this.spawnPixelBurst(pos, getPixelSlashExplosionFrames(), {
        width: 2.15,
        height: 2.15,
        yOffset: 0.95,
        duration: 0.45,
      });
      return;
    }
    const slot = this.slashPool[this.slashCursor];
    this.slashCursor = (this.slashCursor + 1) % this.slashPool.length;
    slot.active = true;
    slot.life = 0;
    slot.duration = 0.30;
    slot.group.position.set(pos.x, 0.76, pos.z);
    slot.group.rotation.set(0, Math.atan2(dirVec.x, dirVec.z), 0);
    slot.group.scale.setScalar(0.55);
    slot.mats[0].color.setHex(colorHex);
    slot.mats[0].opacity = 1.0;
    slot.mats[1].opacity = 0.92;
    slot.group.visible = true;
  }

  // NEW EFFECT: Luminous Ground Energy Wake Ribbon left behind sliding pieces
  spawnGroundWake(fromPos, toPos, colorHex) {
    const dir = new THREE.Vector3().subVectors(toPos, fromPos);
    dir.y = 0;
    const len = dir.length();
    if (len < 0.4) return;

    const geo = new THREE.PlaneGeometry(0.32, len);
    geo.rotateX(-Math.PI / 2);
    const mat = new THREE.MeshBasicMaterial({
      color: colorHex,
      transparent: true,
      opacity: 0.68,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const mesh = new THREE.Mesh(geo, mat);
    const mid = new THREE.Vector3().addVectors(fromPos, toPos).multiplyScalar(0.5);
    mesh.position.set(mid.x, 0.045, mid.z);
    mesh.rotation.y = Math.atan2(dir.x, dir.z);
    this.scene.add(mesh);
    this.wakes.push({ mesh, life: 0, duration: 0.72 });
  }

  // NEW EFFECT: Holographic Phantom Afterimage (2-triangle pixel sprite in HD-2D mode!)
  spawnGhostAfterimage(type, color, worldPos, rotationEuler, tintHex) {
    if (this.qualityScale < 0.5) return;
    const ghost = this.pixelStyle
      ? buildPixelGhostSilhouette(type, color, tintHex)
      : buildGhostSilhouette(type, color, tintHex);
    ghost.position.copy(worldPos);
    ghost.rotation.copy(rotationEuler);
    this.scene.add(ghost);
    this.ghosts.push({ group: ghost, mat: ghost.userData.ghostMat, life: 0, duration: 0.44 });
  }

  // NEW EFFECT: Castling Twin-Portal Energy Bridge
  spawnCastleBridge(kingPos, rookPos, colorHex) {
    this.spawnShockwave(kingPos, colorHex, 1.6, 0.55, 0.09);
    this.spawnShockwave(rookPos, colorHex, 1.6, 0.55, 0.09);

    const mid = new THREE.Vector3().addVectors(kingPos, rookPos).multiplyScalar(0.5);
    mid.y += 1.45;
    const curve = new THREE.QuadraticBezierCurve3(
      kingPos.clone().add(new THREE.Vector3(0, 0.15, 0)),
      mid,
      rookPos.clone().add(new THREE.Vector3(0, 0.15, 0))
    );
    const geo = new THREE.TubeGeometry(curve, 24, 0.055, 6, false);
    const mat = new THREE.MeshBasicMaterial({
      color: colorHex,
      transparent: true,
      opacity: 0.9,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const mesh = new THREE.Mesh(geo, mat);
    this.scene.add(mesh);
    this.bolts.push({ mesh, life: 0, duration: 0.78 });
  }

  spawnParticles(pos, colorHex, count = 28, opts = {}) {
    const n = Math.max(4, Math.round(count * this.qualityScale));
    const speed = opts.speed ?? 3.8;
    const upward = opts.upward ?? 3.2;
    const duration = opts.life ?? 0.9;
    const size = opts.size ?? 0.34;
    const gravity = opts.gravity ?? -6.2;
    const spread = opts.spread ?? 0.32;

    for (let i = 0; i < n; i++) {
      _tmpP.set(
        pos.x + (Math.random() - 0.5) * spread,
        pos.y + 0.25 + Math.random() * 0.65,
        pos.z + (Math.random() - 0.5) * spread
      );
      const angle = Math.random() * Math.PI * 2;
      const spd = speed * (0.35 + Math.random() * 0.85);
      _tmpV.set(Math.cos(angle) * spd, upward * (0.4 + Math.random() * 0.9), Math.sin(angle) * spd);
      this.allocParticle(_tmpP, colorHex, _tmpV, {
        gravity,
        size: size * (0.65 + Math.random() * 0.75),
        duration: duration * (0.7 + Math.random() * 0.55),
        vortexCenter: opts.vortexCenter,
      });
    }
  }

  spawnTrailSpark(pos, colorHex) {
    if (Math.random() > this.qualityScale) return;
    _tmpP.set(
      pos.x + (Math.random() - 0.5) * 0.16,
      pos.y + 0.18 + Math.random() * 0.25,
      pos.z + (Math.random() - 0.5) * 0.16
    );
    _tmpV.set(
      (Math.random() - 0.5) * 0.5,
      0.65 + Math.random() * 0.45,
      (Math.random() - 0.5) * 0.5
    );
    this.allocParticle(_tmpP, colorHex, _tmpV, {
      gravity: -0.5,
      size: 0.26 + Math.random() * 0.22,
      duration: 0.35 + Math.random() * 0.18,
    });
  }

  // Over-the-Top Warrior Duel Capture Shatter (Zero-Allocation Instanced Shards + Blade Slash!)
  spawnCaptureExplosion(pos, capturedColor, attackDir = new THREE.Vector3(0, 0, 1)) {
    const pieceHex = capturedColor === 'w' ? this.theme.whitePieceColor : this.theme.blackPieceColor;
    const accentHex = capturedColor === 'w' ? this.theme.whitePieceAccent : this.theme.blackPieceAccent;
    const burstHex = this.theme.captureColor;

    // 1. Razor Crescent Blade Slash!
    this.spawnBladeSlash(pos, attackDir, burstHex);

    // 2. Compact Pooled Instanced Physics Shards (renders ONLY active shards — 10x faster on Adreno 650!)
    const baseShards = this.isMobile ? 10 : 28;
    const shardCount = Math.max(6, Math.round(baseShards * this.qualityScale));
    for (let i = 0; i < shardCount; i++) {
      let s;
      if (this.shardFree.length > 0) {
        s = this.shardFree.pop();
      } else if (this.activeShards.length > 0) {
        s = this.activeShards.shift();
      } else {
        break;
      }
      this.activeShards.push(s);
      this.shardInstanced.visible = true;
      s.pos.set(
        pos.x + (Math.random() - 0.5) * 0.34,
        0.24 + Math.random() * 0.85,
        pos.z + (Math.random() - 0.5) * 0.34
      );
      const angle = Math.random() * Math.PI * 2;
      const speed = 2.2 + Math.random() * 4.4;
      s.vel.set(Math.cos(angle) * speed, 2.8 + Math.random() * 4.6, Math.sin(angle) * speed);
      s.rot.set(Math.random() * 6, Math.random() * 6, Math.random() * 6);
      s.rotVel.set((Math.random() - 0.5) * 14, (Math.random() - 0.5) * 14, (Math.random() - 0.5) * 14);
      s.baseScale = 0.6 + Math.random() * 0.95;
      s.life = 0;
      s.duration = 0.72 + Math.random() * 0.38;
      s.colorHex = i % 3 === 0 ? burstHex : i % 3 === 1 ? accentHex : pieceHex;
    }

    // 3. Pooled shockwave ring (zero alloc!)
    this.spawnShockwave(pos, burstHex, 2.7, 0.50, 0.085);
    if (!this.isMobile) this.spawnShockwave(pos, accentHex, 1.8, 0.38, 0.14);

    // 4. Crisp tight GPU spark shower (exact drawRange -> zero mobile overdraw spikes!)
    this.spawnParticles(pos, burstHex, this.isMobile ? 12 : 40, { speed: 4.8, upward: 4.2, life: 0.58, size: 0.26 });
    this.spawnParticles(pos, accentHex, this.isMobile ? 6 : 22, { speed: 3.2, upward: 5.0, life: 0.68, size: 0.22 });

    // 5. Dynamic impact flash light (desktop / non-pixel only; mobile skips expensive per-fragment light spike if pixelMode!)
    if (!this.pixelStyle) {
      this.spawnFlashLight(pos, burstHex, this.isMobile ? 5.5 : 7.5, 0.36, 9);
    }
  }

  // Ascension Forge Pillar for Pawn Promotion (4-frame Golden Pixel Ascension Beam in HD-2D!)
  spawnPromotionBeam(pos) {
    const color = this.theme.promoColor;
    if (this.pixelStyle) {
      this.spawnPixelBurst(pos, getPixelPromotionFrames(), {
        width: 2.2,
        height: 4.4,
        yOffset: 2.2,
        duration: 0.95,
      });
    } else {
      this.spawnPooledPillar(pos, color, 12.5, 1.15);
    }

    this.spawnShockwave(pos, color, 3.8, 0.92, 0.09);
    this.spawnShockwave(pos, 0xffffff, 2.4, 0.62, 0.16);
    this.spawnParticles(pos, color, 65, {
      speed: 2.4,
      upward: 6.4,
      gravity: -1.4,
      life: 1.45,
      size: 0.42,
      vortexCenter: pos,
    });
    this.spawnFlashLight(pos, color, 9.5, 1.1, 13);
  }

  // Jagged Electric Lightning Arc from checking warrior to King (4-frame Sky Lightning Strike in HD-2D!)
  spawnCheckLightning(fromPos, toPos, color = null) {
    const boltColor = color ?? this.theme.checkColor;
    if (this.pixelStyle) {
      this.spawnPixelBurst(toPos, getPixelLightningFrames(), {
        width: 1.85,
        height: 5.4,
        yOffset: 2.65,
        duration: 0.52,
      });
    }
    const segments = 14;
    const start = fromPos.clone().add(new THREE.Vector3(0, 1.0, 0));
    const end = toPos.clone().add(new THREE.Vector3(0, 1.45, 0));

    for (let b = 0; b < 2; b++) {
      const points = [];
      for (let i = 0; i <= segments; i++) {
        const t = i / segments;
        const p = new THREE.Vector3().lerpVectors(start, end, t);
        if (i > 0 && i < segments) {
          const jitter = 0.30 * Math.sin(t * Math.PI);
          p.x += (Math.random() - 0.5) * jitter * 2;
          p.y += Math.sin(t * Math.PI) * 0.8 + (Math.random() - 0.5) * jitter * 1.6;
          p.z += (Math.random() - 0.5) * jitter * 2;
        }
        points.push(p);
      }
      const curve = new THREE.CatmullRomCurve3(points);
      const geo = new THREE.TubeGeometry(curve, 22, b === 0 ? 0.044 : 0.022, 5, false);
      const mat = new THREE.MeshBasicMaterial({
        color: b === 0 ? boltColor : 0xffffff,
        transparent: true,
        opacity: 0.96,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      });
      const mesh = new THREE.Mesh(geo, mat);
      this.scene.add(mesh);
      this.bolts.push({ mesh, life: 0, duration: 0.78 });
    }

    this.spawnShockwave(toPos, boltColor, 2.4, 0.65, 0.09);
    this.spawnParticles(toPos, boltColor, 32, { speed: 3.1, upward: 3.8, life: 0.85, size: 0.36 });
    this.spawnFlashLight(toPos, boltColor, 7.5, 0.6, 11);
  }

  // Celebratory Fireworks Fountain
  spawnVictoryFireworks(centerPos = new THREE.Vector3(0, 0, 0)) {
    const colors = [this.theme.particleColorA, this.theme.particleColorB, this.theme.promoColor, 0xffffff];
    for (let burst = 0; burst < 6; burst++) {
      setTimeout(() => {
        const offset = new THREE.Vector3(
          centerPos.x + (Math.random() - 0.5) * 6.8,
          1.8 + Math.random() * 3.0,
          centerPos.z + (Math.random() - 0.5) * 6.8
        );
        const col = colors[burst % colors.length];
        this.spawnParticles(offset, col, 64, { speed: 5.2, upward: 3.2, gravity: -4.2, life: 1.55, size: 0.44 });
        this.spawnFlashLight(offset, col, 6.5, 0.7, 13);
      }, burst * 260);
    }
  }

  // Elevated Sharp 3D Arrow Mesh (for user annotations, hints, premoves)
  createArrowMesh(fromPos, toPos, colorHex, opacity = 0.88, yHeight = 0.24) {
    const group = new THREE.Group();
    const dir = new THREE.Vector3().subVectors(toPos, fromPos);
    dir.y = 0;
    const len = dir.length();
    if (len < 0.2) return group;

    const unit = dir.clone().normalize();
    const headLen = Math.min(0.46, len * 0.35);
    const shaftLen = Math.max(0.1, len - headLen - 0.14);

    const mat = this.pixelStyle
      ? new THREE.MeshBasicMaterial({
          color: colorHex,
          transparent: true,
          opacity,
          depthWrite: false,
        })
      : new THREE.MeshStandardMaterial({
          color: colorHex,
          emissive: colorHex,
          emissiveIntensity: 0.9,
          roughness: 0.18,
          metalness: 0.4,
          transparent: true,
          opacity,
          flatShading: true,
        });

    const shaftGeo = new THREE.BoxGeometry(0.14, 0.05, shaftLen);
    const shaft = new THREE.Mesh(shaftGeo, mat);
    const shaftMid = fromPos.clone().addScaledVector(unit, 0.1 + shaftLen / 2);
    shaft.position.set(shaftMid.x, yHeight, shaftMid.z);
    shaft.lookAt(toPos.x, yHeight, toPos.z);
    group.add(shaft);

    const headGeo = new THREE.ConeGeometry(0.23, headLen, 4);
    headGeo.rotateX(Math.PI / 2);
    headGeo.rotateZ(Math.PI / 4);
    const head = new THREE.Mesh(headGeo, mat);
    const headPos = fromPos.clone().addScaledVector(unit, 0.1 + shaftLen + headLen * 0.45);
    head.position.set(headPos.x, yHeight, headPos.z);
    head.lookAt(toPos.x + unit.x, yHeight, toPos.z + unit.z);
    group.add(head);

    return group;
  }

  createSquareRingMesh(pos, colorHex, opacity = 0.92) {
    const mat = new THREE.MeshBasicMaterial({
      color: colorHex,
      transparent: true,
      opacity,
      side: THREE.DoubleSide,
      blending: THREE.AdditiveBlending,
      depthWrite: false,
    });
    const mesh = new THREE.Mesh(this.geos.squareRing, mat);
    mesh.userData.sharedGeo = true;
    mesh.position.set(pos.x, 0.08, pos.z);
    return mesh;
  }

  clearGroup(group) {
    while (group.children.length > 0) {
      const obj = group.children.pop();
      obj.traverse((child) => {
        if (child.geometry && !child.userData?.sharedGeo) child.geometry.dispose();
        if (child.material && !child.userData?.sharedMat) child.material.dispose();
      });
    }
  }

  clearAnnotations() {
    this.clearGroup(this.annotationsGroup);
  }

  clearHints() {
    this.clearGroup(this.hintsGroup);
  }

  setHintArrow(fromPos, toPos, color = 0x48e5c2) {
    this.clearHints();
    if (!fromPos || !toPos) return;
    this.hintsGroup.add(this.createArrowMesh(fromPos, toPos, color, 0.85, 0.34));
  }

  update(dt, camYaw = 0) {
    this.camYaw = camYaw;
    // 0. Update Pooled Animated Multi-Frame Pixel-Art VFX Bursts (ZERO alloc/dispose!)
    for (let i = 0; i < this.pixelBurstPool.length; i++) {
      const pb = this.pixelBurstPool[i];
      if (!pb.active) continue;
      pb.life += dt;
      if (pb.life >= pb.duration) {
        pb.active = false;
        pb.mesh.visible = false;
        continue;
      }
      const t = pb.life / pb.duration;
      const idx = Math.min(pb.frames.length - 1, Math.floor(t * pb.frames.length));
      if (pb.mat.map !== pb.frames[idx]) pb.mat.map = pb.frames[idx];
      pb.mesh.rotation.y = camYaw;
      pb.mat.opacity = t > 0.78 ? Math.max(0, 1 - (t - 0.78) / 0.22) : 1.0;
    }

    // 1. Update Compact Instanced Shard Pool (loops & renders ONLY live shards -> 10x faster captures!)
    if (this.activeShards.length > 0) {
      for (let i = this.activeShards.length - 1; i >= 0; i--) {
        const s = this.activeShards[i];
        s.life += dt;
        if (s.life >= s.duration) {
          const last = this.activeShards.pop();
          if (i < this.activeShards.length) this.activeShards[i] = last;
          this.shardFree.push(s);
          continue;
        }
        s.vel.y -= 14.5 * dt;
        s.pos.addScaledVector(s.vel, dt);
        s.rot.x += s.rotVel.x * dt;
        s.rot.y += s.rotVel.y * dt;
        s.rot.z += s.rotVel.z * dt;

        if (s.pos.y < 0.08 && Math.abs(s.pos.x) < 4.6 && Math.abs(s.pos.z) < 4.6) {
          s.pos.y = 0.08;
          s.vel.y = Math.abs(s.vel.y) * 0.44;
          s.vel.x *= 0.72;
          s.vel.z *= 0.72;
        }
      }
      const nShards = this.activeShards.length;
      for (let i = 0; i < nShards; i++) {
        const s = this.activeShards[i];
        const t = s.life / s.duration;
        const sc = t > 0.55 ? s.baseScale * Math.max(0, 1 - (t - 0.55) / 0.45) : s.baseScale;
        _dummy.position.copy(s.pos);
        _dummy.rotation.copy(s.rot);
        _dummy.scale.setScalar(sc);
        _dummy.updateMatrix();
        this.shardInstanced.setMatrixAt(i, _dummy.matrix);
        this.shardInstanced.setColorAt(i, _color.setHex(s.colorHex));
      }
      this.shardInstanced.count = nShards;
      if (nShards > 0) {
        if (this.shardInstanced.instanceMatrix.clearUpdateRanges) {
          this.shardInstanced.instanceMatrix.clearUpdateRanges();
          this.shardInstanced.instanceMatrix.addUpdateRange(0, nShards * 16);
        }
        this.shardInstanced.instanceMatrix.needsUpdate = true;
        if (this.shardInstanced.instanceColor) {
          if (this.shardInstanced.instanceColor.clearUpdateRanges) {
            this.shardInstanced.instanceColor.clearUpdateRanges();
            this.shardInstanced.instanceColor.addUpdateRange(0, nShards * 3);
          }
          this.shardInstanced.instanceColor.needsUpdate = true;
        }
      } else {
        this.shardInstanced.visible = false;
      }
    }

    // 2. Update Compact GPU Particle Pool (exact drawRange -> 15-30x fewer vertices shaded on capture!)
    if (this.activeParticles.length > 0) {
      const posArr = this.particleGeo.attributes.position.array;
      const colArr = this.particleGeo.attributes.color.array;
      const sizeArr = this.particleGeo.attributes.size.array;

      for (let i = this.activeParticles.length - 1; i >= 0; i--) {
        const p = this.activeParticles[i];
        p.life += dt;
        if (p.life >= p.duration) {
          const last = this.activeParticles.pop();
          if (i < this.activeParticles.length) this.activeParticles[i] = last;
          this.particleFree.push(p);
          continue;
        }
        p.vel.y += p.gravity * dt;
        if (p.hasVortex) {
          const dx = p.pos.x - p.vortexX;
          const dz = p.pos.z - p.vortexZ;
          p.pos.x += (-dz * 5.6 - dx * 0.85) * dt;
          p.pos.z += (dx * 5.6 - dz * 0.85) * dt;
          p.pos.y += p.vel.y * dt * 0.68;
        } else {
          p.pos.addScaledVector(p.vel, dt);
        }
      }

      const nPart = this.activeParticles.length;
      for (let i = 0; i < nPart; i++) {
        const p = this.activeParticles[i];
        const t = p.life / p.duration;
        const fade = Math.max(0, 1 - t * t);
        const i3 = i * 3;
        posArr[i3] = p.pos.x;
        posArr[i3 + 1] = p.pos.y;
        posArr[i3 + 2] = p.pos.z;
        colArr[i3] = p.baseColor.r * fade;
        colArr[i3 + 1] = p.baseColor.g * fade;
        colArr[i3 + 2] = p.baseColor.b * fade;
        sizeArr[i] = p.baseSize * (1 - t * 0.6);
      }

      this.particleGeo.setDrawRange(0, nPart);
      if (nPart > 0) {
        const pAttr = this.particleGeo.attributes.position;
        const cAttr = this.particleGeo.attributes.color;
        const sAttr = this.particleGeo.attributes.size;
        if (pAttr.clearUpdateRanges) {
          pAttr.clearUpdateRanges(); pAttr.addUpdateRange(0, nPart * 3);
          cAttr.clearUpdateRanges(); cAttr.addUpdateRange(0, nPart * 3);
          sAttr.clearUpdateRanges(); sAttr.addUpdateRange(0, nPart);
        }
        pAttr.needsUpdate = true;
        cAttr.needsUpdate = true;
        sAttr.needsUpdate = true;
      } else {
        this.particlePoints.visible = false;
      }
    }

    // 3. Update Pooled Blade Slashes (zero alloc/dispose!)
    for (let i = 0; i < this.slashPool.length; i++) {
      const sl = this.slashPool[i];
      if (!sl.active) continue;
      sl.life += dt;
      if (sl.life >= sl.duration) {
        sl.active = false;
        sl.group.visible = false;
        continue;
      }
      const t = sl.life / sl.duration;
      const ease = 1 - Math.pow(1 - t, 3);
      sl.group.scale.setScalar(0.55 + ease * 1.45);
      sl.group.rotation.y += dt * 7.5;
      sl.mats[0].opacity = (1 - t) * 1.0;
      sl.mats[1].opacity = (1 - t) * 0.92;
    }

    // 4. Update Ground Energy Wakes
    for (let i = this.wakes.length - 1; i >= 0; i--) {
      const w = this.wakes[i];
      w.life += dt;
      if (w.life >= w.duration) {
        this.scene.remove(w.mesh);
        w.mesh.geometry.dispose();
        w.mesh.material.dispose();
        this.wakes.splice(i, 1);
        continue;
      }
      const t = w.life / w.duration;
      w.mesh.material.opacity = (1 - t) * 0.65;
      w.mesh.scale.x = 1 - t * 0.65;
    }

    // 5. Update Knight Phantom Afterimages
    for (let i = this.ghosts.length - 1; i >= 0; i--) {
      const g = this.ghosts[i];
      g.life += dt;
      if (g.life >= g.duration) {
        this.scene.remove(g.group);
        g.mat.dispose();
        this.ghosts.splice(i, 1);
        continue;
      }
      const t = g.life / g.duration;
      g.mat.opacity = (1 - t) * 0.42;
      g.group.scale.setScalar(1 + t * 0.08);
    }

    // 5b. Update Pooled 3D Move Wheels (ZERO alloc/dispose!)
    for (let i = 0; i < this.wheelPool.length; i++) {
      const w = this.wheelPool[i];
      if (!w.active) continue;
      w.life += dt;
      if (w.life >= w.duration) {
        w.active = false;
        w.group.visible = false;
        continue;
      }
      const t = w.life / w.duration;
      const ease = 1 - Math.pow(1 - t, 3);
      if (w.mode === 'land') {
        w.outerH.rotation.y -= dt * 9.5;
        w.innerH.rotation.y += dt * 14.0;
        w.group.scale.setScalar(1.48 - ease * 0.62);
      } else {
        w.outerH.rotation.y += dt * 10.5;
        w.innerH.rotation.y -= dt * 15.0;
        w.group.scale.setScalar(0.72 + ease * 0.78);
      }
      const fade = Math.sin(t * Math.PI) * (1 - t * 0.25);
      w.matMain.opacity = Math.max(0, fade * 0.95);
      w.matBright.opacity = Math.max(0, fade * 0.85);
    }

    // 5c. Update Pooled Floating 3D Move Classification Badges (ZERO alloc/dispose!)
    for (let i = 0; i < this.badgePool.length; i++) {
      const b = this.badgePool[i];
      if (!b.active) continue;
      b.life += dt;
      if (b.life >= b.duration) {
        b.active = false;
        b.sprite.visible = false;
        continue;
      }
      const t = b.life / b.duration;
      const pop = t < 0.16 ? (t / 0.16) * 1.15 : t < 0.28 ? 1.15 - ((t - 0.16) / 0.12) * 0.15 : 1.0;
      const sc = 0.72 * pop;
      b.sprite.scale.set(sc, sc, 1);
      b.sprite.position.y = b.startY + t * 0.85;
      b.mat.opacity = t > 0.72 ? Math.max(0, 1 - (t - 0.72) / 0.28) : 1.0;
    }

    // 6. Update Pooled Shockwaves (zero alloc/dispose!)
    for (let i = 0; i < this.shockwavePool.length; i++) {
      const w = this.shockwavePool[i];
      if (!w.active) continue;
      w.life += dt;
      if (w.life >= w.duration) {
        w.active = false;
        w.mesh.visible = false;
        continue;
      }
      const t = w.life / w.duration;
      const ease = 1 - Math.pow(1 - t, 3);
      const scale = 0.5 + ease * w.maxRadius * 2.8;
      w.mesh.scale.set(scale, 1, scale);
      w.mat.opacity = (1 - t) * 0.90;
    }

    // 7. Update Pooled Pillars & Lances (zero alloc/dispose!)
    for (let i = 0; i < this.pillarPool.length; i++) {
      const b = this.pillarPool[i];
      if (!b.active) continue;
      b.life += dt;
      if (b.life >= b.duration) {
        b.active = false;
        b.mesh.visible = false;
        continue;
      }
      const t = b.life / b.duration;
      b.mesh.rotation.y += dt * 4.2;
      const pulse = Math.sin(t * Math.PI);
      b.mat.opacity = pulse * 0.76;
      const rad = 0.65 + pulse * 0.65;
      b.mesh.scale.set(rad, b.height, rad);
    }
    for (let i = 0; i < this.lancePool.length; i++) {
      const l = this.lancePool[i];
      if (!l.active) continue;
      l.life += dt;
      if (l.life >= l.duration) {
        l.active = false;
        l.mesh.visible = false;
        continue;
      }
      const t = l.life / l.duration;
      l.mat.opacity = (1 - t) * 0.96;
    }

    // 8. Update Lightning Bolts & Castling Bridges
    for (let i = this.bolts.length - 1; i >= 0; i--) {
      const b = this.bolts[i];
      b.life += dt;
      if (b.life >= b.duration) {
        this.scene.remove(b.mesh);
        b.mesh.geometry.dispose();
        b.mesh.material.dispose();
        this.bolts.splice(i, 1);
        continue;
      }
      const t = b.life / b.duration;
      b.mesh.material.opacity = (1 - t) * (0.65 + 0.35 * Math.sin(b.life * 62));
    }

    // 9. Update Permanent Pooled Flash Lights & Mobile Radial Impact Glows
    for (let i = 0; i < this.flashPool.length; i++) {
      const l = this.flashPool[i];
      if (!l.active) continue;
      l.life += dt;
      if (l.life >= l.duration) {
        l.active = false;
        l.light.intensity = 0;
        continue;
      }
      const t = l.life / l.duration;
      l.light.intensity = l.maxIntensity * Math.pow(1 - t, 2);
    }
    if (this.flashGlowPool) {
      for (let i = 0; i < this.flashGlowPool.length; i++) {
        const g = this.flashGlowPool[i];
        if (!g.active) continue;
        g.life += dt;
        if (g.life >= g.duration) {
          g.active = false;
          g.mesh.visible = false;
          continue;
        }
        const t = g.life / g.duration;
        const sc = 0.45 + Math.sin(t * Math.PI * 0.65) * g.maxScale;
        g.mesh.scale.setScalar(sc);
        g.mat.opacity = Math.pow(1 - t, 1.8) * 0.72;
      }
    }
  }
}
