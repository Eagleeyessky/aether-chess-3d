import * as THREE from 'three';
import { ShaderPass } from 'three/addons/postprocessing/ShaderPass.js';

// 1. Multi-Tap AMD FidelityFX-style Contrast Adaptive Sharpening (CAS) + Micro-Contrast Pass
// Delivers razor-sharp 4K armor bevels, normal-mapped stone veins, and zero halo ringing.
const SharpenShader = {
  uniforms: {
    tDiffuse: { value: null },
    uResolution: { value: new THREE.Vector2(1920, 1080) },
    uSharpness: { value: 0.56 },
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
      vec2 t = 1.0 / max(vec2(1.0), uResolution);
      vec3 c  = texture2D(tDiffuse, vUv).rgb;
      vec3 n  = texture2D(tDiffuse, vUv + vec2( 0.0,  t.y)).rgb;
      vec3 s  = texture2D(tDiffuse, vUv + vec2( 0.0, -t.y)).rgb;
      vec3 e  = texture2D(tDiffuse, vUv + vec2( t.x,  0.0)).rgb;
      vec3 w  = texture2D(tDiffuse, vUv + vec2(-t.x,  0.0)).rgb;
      vec3 ne = texture2D(tDiffuse, vUv + vec2( t.x,  t.y)).rgb;
      vec3 nw = texture2D(tDiffuse, vUv + vec2(-t.x,  t.y)).rgb;
      vec3 se = texture2D(tDiffuse, vUv + vec2( t.x, -t.y)).rgb;
      vec3 sw = texture2D(tDiffuse, vUv + vec2(-t.x, -t.y)).rgb;

      // Cross + diagonal min/max envelope for true ringing-free CAS clamping
      vec3 mn = min(c, min(min(n, s), min(e, w)));
      vec3 mx = max(c, max(max(n, s), max(e, w)));
      vec3 mn2 = min(mn, min(min(ne, nw), min(se, sw)));
      vec3 mx2 = max(mx, max(max(ne, nw), max(se, sw)));
      mn = 0.5 * (mn + mn2);
      mx = 0.5 * (mx + mx2);

      // Adaptive weight: sharpen crisp mid-contrast details most, avoid boosting flat noise
      vec3 amp = clamp(min(mn, 1.0 - mx) / max(mx, vec3(0.001)), 0.0, 1.0);
      amp = sqrt(amp);

      vec3 blur = (n + s + e + w) * 0.20 + (ne + nw + se + sw) * 0.05;
      vec3 sharp = c + (c - blur) * (uSharpness * 1.85) * (0.45 + 0.55 * amp);
      sharp = clamp(sharp, mn - 0.03, mx + 0.03);

      gl_FragColor = vec4(clamp(sharp, 0.0, 1.0), 1.0);
    }
  `,
};

export function createSharpenPass(width, height) {
  const pass = new ShaderPass(SharpenShader);
  pass.uniforms.uResolution.value.set(width, height);
  pass.enabled = true;
  return pass;
}

// 2. Songs of Conquest HD-2D Pixelation + Directional Rim Highlight + Ink Outline + Bayer Dither Pass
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

        float lumC = luma(col);
        float lumU = luma(cU);
        float lumL = luma(cL);
        float lumR = luma(cR);
        float lumD = luma(cD);

        float edgeCol = length(cR - cL) + length(cU - cD);
        float edgeLum = abs(lumR - lumL) + abs(lumU - lumD);
        float edge = smoothstep(0.14, 0.40, edgeCol * 0.55 + edgeLum * 0.80);

        // Directional hand-shaded pixel bevel: warm golden top-left rim gleam + deep umber shadow ink!
        float topLeftRim = smoothstep(0.08, 0.28, (lumC - lumU) + (lumC - lumL));
        col += vec3(0.11, 0.085, 0.04) * topLeftRim * uOutlineStrength * 0.55;

        float brightMask = 1.0 - smoothstep(0.78, 1.15, lumC);
        float ink = edge * uOutlineStrength * brightMask;
        vec3 inkColor = vec3(0.032, 0.048, 0.068);
        col = mix(col, inkColor, clamp(ink, 0.0, 0.86));
      }

      if (uConquestGrade > 0.01) {
        float lum = luma(col);
        vec3 shadowTint = vec3(0.018, 0.052, 0.052) * (1.0 - smoothstep(0.0, 0.45, lum));
        vec3 highlightTint = vec3(0.055, 0.032, -0.012) * smoothstep(0.35, 0.95, lum);
        vec3 graded = col + shadowTint + highlightTint;

        float gLum = luma(graded);
        graded = mix(vec3(gLum), graded, 1.20);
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
      float microGrid = 1.0 - 0.03 * step(0.89, max(subUv.x, subUv.y));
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
