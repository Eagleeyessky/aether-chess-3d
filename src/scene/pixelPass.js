import * as THREE from 'three';
import { ShaderPass } from 'three/addons/postprocessing/ShaderPass.js';

// 1. AMD FidelityFX-inspired Contrast Adaptive Sharpening (CAS) pass for razor-sharp 4K clarity
const SharpenShader = {
  uniforms: {
    tDiffuse: { value: null },
    uResolution: { value: new THREE.Vector2(1920, 1080) },
    uSharpness: { value: 0.42 },
  },
  vertexShader: /* glsl */ `
    varying vec2 vUv;
    void main() {
      vUv = uv;
      gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
    }
  `,
  fragmentShader: /* glsl */ `
    uniform sampler2D tDiffuse;
    uniform vec2 uResolution;
    uniform float uSharpness;
    varying vec2 vUv;

    void main() {
      vec2 texel = 1.0 / max(vec2(1.0), uResolution);
      vec3 c = texture2D(tDiffuse, vUv).rgb;
      vec3 n = texture2D(tDiffuse, vUv + vec2(0.0, texel.y)).rgb;
      vec3 s = texture2D(tDiffuse, vUv - vec2(0.0, texel.y)).rgb;
      vec3 e = texture2D(tDiffuse, vUv + vec2(texel.x, 0.0)).rgb;
      vec3 w = texture2D(tDiffuse, vUv - vec2(texel.x, 0.0)).rgb;

      // Local min/max clamp prevents halo ringing while making armor edges & bevels pop in 4K
      vec3 mn = min(c, min(min(n, s), min(e, w)));
      vec3 mx = max(c, max(max(n, s), max(e, w)));
      vec3 blur = (n + s + e + w) * 0.25;
      vec3 sharpened = c + (c - blur) * (uSharpness * 1.65);
      sharpened = clamp(sharpened, mn - 0.04, mx + 0.04);

      gl_FragColor = vec4(clamp(sharpened, 0.0, 1.0), 1.0);
    }
  `,
};

export function createSharpenPass(width, height) {
  const pass = new ShaderPass(SharpenShader);
  pass.uniforms.uResolution.value.set(width, height);
  pass.enabled = true;
  return pass;
}

// 2. Songs of Conquest inspired HD-2D Pixelation + Ink Outline + Bayer Dither Pass
const PixelConquestShader = {
  uniforms: {
    tDiffuse: { value: null },
    uResolution: { value: new THREE.Vector2(1920, 1080) },
    uPixelSize: { value: 3.0 },
    uOutlineStrength: { value: 0.68 },
    uDitherStrength: { value: 0.48 },
    uColorSteps: { value: 28.0 },
    uConquestGrade: { value: 1.0 },
  },

  vertexShader: /* glsl */ `
    varying vec2 vUv;
    void main() {
      vUv = uv;
      gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
    }
  `,

  fragmentShader: /* glsl */ `
    uniform sampler2D tDiffuse;
    uniform vec2 uResolution;
    uniform float uPixelSize;
    uniform float uOutlineStrength;
    uniform float uDitherStrength;
    uniform float uColorSteps;
    uniform float uConquestGrade;

    varying vec2 vUv;

    float luma(vec3 c) {
      return dot(c, vec3(0.299, 0.587, 0.114));
    }

    float bayer4x4(vec2 cell) {
      int x = int(mod(cell.x, 4.0));
      int y = int(mod(cell.y, 4.0));
      int idx = y * 4 + x;
      float m = 0.0;
      if (idx == 0) m = 0.0;
      else if (idx == 1) m = 8.0;
      else if (idx == 2) m = 2.0;
      else if (idx == 3) m = 10.0;
      else if (idx == 4) m = 12.0;
      else if (idx == 5) m = 4.0;
      else if (idx == 6) m = 14.0;
      else if (idx == 7) m = 6.0;
      else if (idx == 8) m = 3.0;
      else if (idx == 9) m = 11.0;
      else if (idx == 10) m = 1.0;
      else if (idx == 11) m = 9.0;
      else if (idx == 12) m = 15.0;
      else if (idx == 13) m = 7.0;
      else if (idx == 14) m = 13.0;
      else m = 5.0;
      return (m / 16.0) - 0.5;
    }

    vec3 samplePixel(vec2 cell, vec2 gridSize) {
      vec2 snappedUv = (cell + 0.5) / gridSize;
      return texture2D(tDiffuse, clamp(snappedUv, 0.001, 0.999)).rgb;
    }

    void main() {
      float px = max(1.0, floor(uPixelSize + 0.5));
      vec2 gridSize = max(vec2(1.0), floor(uResolution / px));
      vec2 cell = floor(vUv * gridSize);

      vec3 col = samplePixel(cell, gridSize);

      if (uOutlineStrength > 0.01) {
        vec3 cL = samplePixel(cell + vec2(-1.0, 0.0), gridSize);
        vec3 cR = samplePixel(cell + vec2( 1.0, 0.0), gridSize);
        vec3 cU = samplePixel(cell + vec2( 0.0, 1.0), gridSize);
        vec3 cD = samplePixel(cell + vec2( 0.0,-1.0), gridSize);

        float edgeCol = length(cR - cL) + length(cU - cD);
        float edgeLum = abs(luma(cR) - luma(cL)) + abs(luma(cU) - luma(cD));
        float edge = smoothstep(0.15, 0.42, edgeCol * 0.55 + edgeLum * 0.78);

        float brightMask = 1.0 - smoothstep(0.78, 1.15, luma(col));
        float ink = edge * uOutlineStrength * brightMask;

        vec3 inkColor = vec3(0.035, 0.055, 0.075);
        col = mix(col, inkColor, clamp(ink, 0.0, 0.85));
      }

      if (uConquestGrade > 0.01) {
        float lum = luma(col);
        vec3 shadowTint = vec3(0.018, 0.052, 0.052) * (1.0 - smoothstep(0.0, 0.45, lum));
        vec3 highlightTint = vec3(0.052, 0.030, -0.012) * smoothstep(0.35, 0.95, lum);
        vec3 graded = col + shadowTint + highlightTint;

        float gLum = luma(graded);
        graded = mix(vec3(gLum), graded, 1.18);
        graded = mix(graded, smoothstep(0.0, 1.0, graded), 0.16);
        col = mix(col, max(vec3(0.0), graded), uConquestGrade);
      }

      if (uDitherStrength > 0.01) {
        float b = bayer4x4(cell);
        float steps = max(8.0, uColorSteps);
        vec3 dithered = col + (b * (1.0 / steps) * 1.12);
        vec3 quantized = floor(clamp(dithered, 0.0, 1.0) * steps + 0.5) / steps;
        col = mix(col, quantized, uDitherStrength);
      }

      vec2 subUv = fract(vUv * gridSize);
      float microGrid = 1.0 - 0.032 * step(0.89, max(subUv.x, subUv.y));
      col *= microGrid;

      gl_FragColor = vec4(col, 1.0);
    }
  `,
};

export function createPixelConquestPass(width, height) {
  const pass = new ShaderPass(PixelConquestShader);
  pass.uniforms.uResolution.value.set(width, height);
  pass.enabled = false;
  return pass;
}
