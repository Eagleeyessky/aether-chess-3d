// CHIVALRY CHESS v5.1 — Handcrafted Pure WGSL Shaders (DirectX 12 / Vulkan / Metal)
// 1. SKY_WGSL: Golden-Hour Cerulean-to-Amber Sky Dome + Sun + Diagonal God-Rays + Drifting Clouds
// 2. SHADOW_WGSL: Directional PCF Shadow Depth Pass
// 3. PBR_WGSL: Calibrated Linear PBR + 4-Tap PCF Shadows + GPU Wind Cloaks/Banners + Glinting Steel/Blades
//              + Procedural Kintsugi/Brass Marble Tiles + Plaza Compass Mosaic + Animated Water
// 4. BLUR_WGSL: Dual-Pass Kawase Frosted Glass Blur + Dedicated Songs-of-Conquest HD-2D Diorama Pass!
//    (mode=0: crisp blit/blur; mode=1: Songs-of-Conquest HD-2D pixel grid + ink outline + 4x4 Bayer dither + tilt-shift!)
// 5. LIQUID_GLASS_WGSL: True Optical Liquid Glass Capsules (Live Framebuffer Refraction, Lens Rim, Specular Arc!)
// 6. VFX_WGSL: Additive Combat Slashes, Shockwave Rings, Sparks, Heatmap & Tactical Overlays

pub const SKY_WGSL: &str = r#"
struct CameraUniform {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    cam_pos: vec4<f32>,
    sun_dir: vec4<f32>,
    sky_top: vec4<f32>,
    sky_mid: vec4<f32>,
    fog_col: vec4<f32>, // xyz = color, w = density
    params: vec4<f32>,  // x = time, y = mode (0=3D,1=HD2D,2=Lichess), z = aspect, w = theme_id
};

@group(0) @binding(0) var<uniform> u: CameraUniform;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var pts = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0)
    );
    var out: VsOut;
    out.ndc = pts[vid];
    out.pos = vec4<f32>(out.ndc, 0.9999, 1.0);
    return out;
}

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let r = q + dot(q, q + 45.32);
    return fract(r.x * r.y);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let sm = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, sm.x), mix(c, d, sm.x), sm.y);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (u.params.y > 1.5) {
        // Rich Lichess Tournament Studio Backdrop
        let r = length(in.ndc * vec2<f32>(0.8, 1.0));
        let bg = mix(vec3<f32>(0.042, 0.046, 0.056), vec3<f32>(0.018, 0.020, 0.026), clamp(r * 0.72, 0.0, 1.0));
        return vec4<f32>(bg, 1.0);
    }
    if (u.params.y > 0.5 && u.params.y < 1.5) {
        // Songs of Conquest HD-2D Deep Forest Twilight Backdrop!
        let r = length(in.ndc * vec2<f32>(0.75, 1.0));
        let bg = mix(vec3<f32>(0.026, 0.058, 0.056), vec3<f32>(0.008, 0.018, 0.020), clamp(r * 0.85, 0.0, 1.0));
        return vec4<f32>(bg, 1.0);
    }
    let far_p = u.inv_view_proj * vec4<f32>(in.ndc, 0.95, 1.0);
    let dir = normalize(far_p.xyz / max(0.0001, far_p.w) - u.cam_pos.xyz);
    let h = clamp(dir.y, -0.35, 1.0);

    // Rich 3-stop Golden-Hour Cerulean -> Sunlit Horizon -> Warm Valley Glow (linear-calibrated)
    let zenith = pow(max(u.sky_top.rgb, vec3<f32>(0.001)), vec3<f32>(1.8));
    let horizon = pow(max(u.sky_mid.rgb, vec3<f32>(0.001)), vec3<f32>(1.8));
    let lower = pow(max(u.fog_col.rgb, vec3<f32>(0.001)), vec3<f32>(1.8));

    var col: vec3<f32>;
    if (h >= 0.0) {
        col = mix(horizon, zenith, pow(h, 0.55));
    } else {
        col = mix(horizon, lower, clamp(-h * 2.6, 0.0, 1.0));
    }

    // Radiant Sun Disc, Layered Halo & Diagonal Twilight God-Rays!
    let sun_d = normalize(vec3<f32>(0.0, 0.30, -0.95));
    let sdot = max(dot(dir, sun_d), 0.0);
    let sun_core = smoothstep(0.9962, 0.9988, sdot);
    let sun_halo = pow(sdot, 16.0) * 0.55 + pow(sdot, 4.5) * 0.22;
    let sun_tint = vec3<f32>(1.0, 0.78, 0.42);
    col += sun_tint * (sun_core * 1.8 + sun_halo);

    // Soft diagonal sunbeams fanning down from celestial disc
    let ray_ang = atan2(dir.x, max(0.01, -dir.z));
    let rays = pow(max(0.0, sin(ray_ang * 14.0 + dir.y * 5.0 + u.params.x * 0.12)), 4.0)
             * pow(sdot, 4.0) * smoothstep(-0.05, 0.35, dir.y);
    col += sun_tint * rays * 0.18;

    // Drifting Layered Golden-Hour Sky Clouds!
    if (dir.y > 0.02) {
        let cuv = dir.xz / (dir.y + 0.22) * 1.45 + vec2<f32>(u.params.x * 0.012, u.params.x * 0.005);
        let n = noise2(cuv) * 0.62 + noise2(cuv * 2.3 + 4.1) * 0.28 + noise2(cuv * 5.1) * 0.10;
        let cloud = smoothstep(0.53, 0.82, n) * smoothstep(0.02, 0.22, dir.y) * smoothstep(0.92, 0.35, dir.y);
        let cloud_col = mix(vec3<f32>(0.84, 0.88, 0.98), vec3<f32>(1.0, 0.78, 0.52), pow(sdot, 2.0));
        col = mix(col, cloud_col, cloud * 0.52);
    }

    return vec4<f32>(col, 1.0);
}
"#;

pub const SHADOW_WGSL: &str = r#"
struct CameraUniform {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    cam_pos: vec4<f32>,
    sun_dir: vec4<f32>,
    sky_top: vec4<f32>,
    sky_mid: vec4<f32>,
    fog_col: vec4<f32>,
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: CameraUniform;

struct VertexIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
};

struct InstanceIn {
    @location(4) m0: vec4<f32>,
    @location(5) m1: vec4<f32>,
    @location(6) m2: vec4<f32>,
    @location(7) m3: vec4<f32>,
    @location(8) tint: vec4<f32>,
};

@vertex
fn vs_main(v: VertexIn, inst: InstanceIn) -> @builtin(position) vec4<f32> {
    let model = mat4x4<f32>(inst.m0, inst.m1, inst.m2, inst.m3);
    let wpos = model * vec4<f32>(v.pos, 1.0);
    return u.light_view_proj * wpos;
}
"#;

pub const PBR_WGSL: &str = r#"
struct CameraUniform {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    cam_pos: vec4<f32>,
    sun_dir: vec4<f32>,
    sky_top: vec4<f32>,
    sky_mid: vec4<f32>,
    fog_col: vec4<f32>,
    params: vec4<f32>, // x = time, y = mode (0=3D,1=HD2D,2=Lichess), z = aspect, w = theme_id
};

@group(0) @binding(0) var<uniform> u: CameraUniform;
@group(0) @binding(1) var shadow_tex: texture_depth_2d;
@group(0) @binding(2) var shadow_samp: sampler_comparison;

struct VertexIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>, // rgb = srgb albedo, a = mat_kind
};

struct InstanceIn {
    @location(4) m0: vec4<f32>,
    @location(5) m1: vec4<f32>,
    @location(6) m2: vec4<f32>,
    @location(7) m3: vec4<f32>,
    @location(8) tint: vec4<f32>, // rgb = tint mul, a = faction (0=Agatha, 1=Mason)
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) tint: vec4<f32>,
    @location(5) light_pos: vec4<f32>,
};

@vertex
fn vs_main(v: VertexIn, inst: InstanceIn) -> VsOut {
    let model = mat4x4<f32>(inst.m0, inst.m1, inst.m2, inst.m3);
    var local_pos = v.pos;
    var local_norm = v.normal;
    let mat_kind = round(v.color.a);

    // REAL-TIME MULTI-OCTAVE GPU WIND CLOTH PHYSICS FOR AGATHA & MASON CLOAKS & BANNERS!
    if (mat_kind == 1.0 || mat_kind == 2.0) {
        let hang = pow(clamp(1.0 - v.uv.y, 0.0, 1.0), 1.32);
        let origin = (model * vec4<f32>(0.0, 0.0, 0.0, 1.0)).xyz;
        let phase = origin.x * 1.45 + origin.z * 1.85;
        let t = u.params.x;
        let gust = 0.76 + 0.40 * sin(t * 1.45 + origin.x * 0.42 + origin.z * 0.36);
        let w1 = sin(t * 4.8 - hang * 5.4 + phase) * 0.135;
        let w2 = sin(t * 8.6 - hang * 9.2 + local_pos.x * 10.5 + phase * 1.7) * 0.048;
        let sway_x = cos(t * 3.2 - hang * 4.0 + phase * 1.3) * 0.068;
        local_pos.z -= (0.048 * gust + (w1 + w2) * gust) * hang;
        local_pos.x += sway_x * gust * hang;
        local_pos.y += abs(w1) * 0.030 * hang;
        local_norm = normalize(local_norm + vec3<f32>(sway_x * 1.3, 0.0, (w1 + w2) * 2.4) * hang);
    }

    let wpos = model * vec4<f32>(local_pos, 1.0);
    let nmat = mat3x3<f32>(model[0].xyz, model[1].xyz, model[2].xyz);
    let wnorm = normalize(nmat * local_norm);

    var out: VsOut;
    out.clip_pos = u.view_proj * wpos;
    out.world_pos = wpos.xyz;
    out.world_normal = wnorm;
    out.uv = v.uv;
    out.color = v.color;
    out.tint = inst.tint;
    out.light_pos = u.light_view_proj * wpos;
    return out;
}

fn srgb_to_lin(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0001)), vec3<f32>(2.15));
}

fn hash2(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(127.1, 311.7));
    return fract(sin(dot(q, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), s.x),
        mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), s.x),
        s.y
    );
}

fn sample_shadow(light_pos: vec4<f32>) -> f32 {
    let proj = light_pos.xyz / max(0.0001, light_pos.w);
    let suv = vec2<f32>(proj.x * 0.5 + 0.5, 0.5 - proj.y * 0.5);
    let in_bounds = suv.x > 0.01 && suv.x < 0.99 && suv.y > 0.01 && suv.y < 0.99 && proj.z < 0.999;
    let d = clamp(proj.z - 0.0018, 0.0, 1.0);
    let texel = 1.0 / 1024.0;
    let c0 = clamp(suv + vec2<f32>(-texel, -texel), vec2<f32>(0.0), vec2<f32>(1.0));
    let c1 = clamp(suv + vec2<f32>( texel, -texel), vec2<f32>(0.0), vec2<f32>(1.0));
    let c2 = clamp(suv + vec2<f32>(-texel,  texel), vec2<f32>(0.0), vec2<f32>(1.0));
    let c3 = clamp(suv + vec2<f32>( texel,  texel), vec2<f32>(0.0), vec2<f32>(1.0));
    var acc = 0.0;
    acc += textureSampleCompareLevel(shadow_tex, shadow_samp, c0, d);
    acc += textureSampleCompareLevel(shadow_tex, shadow_samp, c1, d);
    acc += textureSampleCompareLevel(shadow_tex, shadow_samp, c2, d);
    acc += textureSampleCompareLevel(shadow_tex, shadow_samp, c3, d);
    return select(1.0, acc * 0.25, in_bounds);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let mat_kind = round(in.color.a);
    let N = normalize(in.world_normal);
    let V = normalize(u.cam_pos.xyz - in.world_pos);
    let L = normalize(u.sun_dir.xyz);
    let t = u.params.x;

    // Properly decode authored sRGB palette into linear light space for rich contrast & true PBR!
    var albedo = srgb_to_lin(in.color.rgb) * in.tint.rgb;
    var metalness = 0.14;
    var roughness = 0.58;
    var emissive = vec3<f32>(0.0);

    // 1 = AGATHA KNIGHTS CLOAK / BANNER (Royal Cobalt Blue + Golden Cross + Triple Gold Hem!)
    if (mat_kind == 1.0) {
        let uvc = in.uv;
        var srgb_c = mix(vec3<f32>(0.06, 0.22, 0.62), vec3<f32>(0.13, 0.40, 0.84), uvc.y);
        let weave = sin(uvc.x * 95.0) * sin(uvc.y * 95.0) * 0.025;
        srgb_c += vec3<f32>(weave);
        let cx = abs(uvc.x - 0.5);
        let cy = abs(uvc.y - 0.56);
        if ((cx < 0.058 && cy < 0.25) || (cx < 0.21 && abs(uvc.y - 0.62) < 0.058)) {
            srgb_c = vec3<f32>(0.96, 0.78, 0.26);
            metalness = 0.78; roughness = 0.26;
        }
        if (uvc.y < 0.10 || uvc.x < 0.06 || uvc.x > 0.94) {
            srgb_c = vec3<f32>(0.94, 0.74, 0.24);
            metalness = 0.75; roughness = 0.28;
        }
        albedo = srgb_to_lin(srgb_c);
    }
    // 2 = MASON ORDER CLOAK / BANNER (Blood-Crimson + Obsidian Flanks + Bronze War-Eagle Chevron!)
    else if (mat_kind == 2.0) {
        let uvc = in.uv;
        var srgb_c = mix(vec3<f32>(0.46, 0.04, 0.06), vec3<f32>(0.78, 0.09, 0.12), uvc.y);
        if (uvc.x < 0.13 || uvc.x > 0.87 || uvc.y < 0.11) {
            srgb_c = vec3<f32>(0.06, 0.07, 0.09);
        }
        let dx = abs(uvc.x - 0.5);
        let wing = abs((uvc.y - 0.56) - dx * 0.45);
        if (dx < 0.28 && wing < 0.075) {
            srgb_c = vec3<f32>(0.07, 0.08, 0.10);
        }
        if ((dx < 0.28 && abs(wing - 0.08) < 0.024) || abs(uvc.y - 0.12) < 0.026) {
            srgb_c = vec3<f32>(0.88, 0.52, 0.18);
            metalness = 0.80; roughness = 0.26;
        }
        albedo = srgb_to_lin(srgb_c);
    }
    // 3 = GLINTING FORGED STEEL ARMOR & MIRROR BLADES!
    else if (mat_kind == 3.0) {
        metalness = 0.92;
        roughness = 0.16;
        let fres = pow(1.0 - clamp(abs(dot(N, V)), 0.0, 1.0), 2.6);
        let band = sin(t * 2.0 + in.world_pos.y * 5.8 + in.world_pos.x * 2.2 + in.world_pos.z * 2.0);
        let glint = pow(max(0.0, band), 22.0);
        let rim_c = select(vec3<f32>(0.95, 0.24, 0.18), vec3<f32>(0.42, 0.76, 1.0), in.tint.a < 0.5);
        emissive += rim_c * fres * 0.42 + vec3<f32>(1.0, 0.97, 0.90) * glint * 0.95;
    }
    // 4 = GLINTING ROYAL GOLD / WAR-BRONZE TRIM!
    else if (mat_kind == 4.0) {
        metalness = 0.90;
        roughness = 0.20;
        let fres = pow(1.0 - clamp(abs(dot(N, V)), 0.0, 1.0), 2.8);
        let band = sin(t * 1.8 + in.world_pos.y * 5.2 - in.world_pos.x * 2.4 + in.world_pos.z * 1.8);
        let glint = pow(max(0.0, band), 24.0);
        emissive += vec3<f32>(1.0, 0.78, 0.34) * (fres * 0.32 + glint * 0.75);
    }
    // 5 = RADIANT EMISSIVE CORE / FIRE / LANTERN / WINDOW
    else if (mat_kind == 5.0) {
        let pulse = 0.88 + 0.14 * sin(t * 7.5 + in.world_pos.x * 2.1 + in.world_pos.z * 1.7);
        return vec4<f32>(srgb_to_lin(in.color.rgb) * (2.2 * pulse), 1.0);
    }
    // 6 & 7 = ULTRA-DETAILED PROCEDURAL MARBLE + KINTSUGI + TRIPLE BRASS FILIGREE + 8-POINT COMPASS TILES!
    else if (mat_kind == 6.0 || mat_kind == 7.0) {
        let is_light = mat_kind == 6.0;
        let uvt = fract(in.uv);
        let mp = in.world_pos.xz * 2.4;
        let n1 = vnoise(mp);
        let n2 = vnoise(mp * 2.6 + vec2<f32>(n1 * 2.1, -n1 * 1.7));
        let vein = pow(1.0 - abs(sin((mp.x + mp.y * 0.8 + n2 * 2.4) * 2.6)), 14.0);
        let base_s = select(vec3<f32>(0.14, 0.19, 0.30), vec3<f32>(0.88, 0.83, 0.73), is_light);
        let var_s  = select(vec3<f32>(0.24, 0.32, 0.48), vec3<f32>(0.76, 0.70, 0.58), is_light);
        var tile_s = mix(base_s, var_s, n2 * 0.55) * in.tint.rgb;
        let gold_s = vec3<f32>(0.92, 0.74, 0.32);
        tile_s = mix(tile_s, gold_s, vein * 0.36);

        let ex = min(uvt.x, 1.0 - uvt.x);
        let ey = min(uvt.y, 1.0 - uvt.y);
        let e = min(ex, ey);
        let f1 = step(0.032, e) * step(e, 0.044);
        let f2 = step(0.060, e) * step(e, 0.068);
        let cdist = length(uvt - vec2<f32>(0.5, 0.5));
        let ring = step(0.115, cdist) * step(cdist, 0.128);
        let dp = abs(uvt - vec2<f32>(0.5, 0.5));
        let diam = step(0.155, dp.x + dp.y) * step(dp.x + dp.y, 0.168);
        let corner_d = length(vec2<f32>(ex, ey) - vec2<f32>(0.088, 0.088));
        let rosette = step(corner_d, 0.024);
        let filigree = clamp(f1 + f2 * 0.55 + ring * 0.5 + diam * 0.45 + rosette * 0.75, 0.0, 1.0);
        tile_s = mix(tile_s, gold_s, filigree * select(0.58, 0.46, is_light));
        albedo = srgb_to_lin(tile_s);
        metalness = mix(select(0.32, 0.08, is_light), 0.88, filigree);
        roughness = mix(select(0.24, 0.30, is_light), 0.18, filigree);
    }
    // 8 = GILDED SUNLIT COUNCIL PLAZA MOSAIC FLOOR!
    else if (mat_kind == 8.0) {
        let r = length(in.world_pos.xz);
        let ang = atan2(in.world_pos.z, in.world_pos.x);
        let ring_idx = floor(r * 0.65);
        let checker = fract((ring_idx + floor(ang * 5.09)) * 0.5) > 0.25;
        var p_s = select(vec3<f32>(0.46, 0.43, 0.37), vec3<f32>(0.58, 0.54, 0.47), checker);
        let gold_ring = step(abs(r - 11.2), 0.16) + step(abs(r - 8.2), 0.12);
        let ray = step(abs(sin(ang * 8.0)), 0.06) * step(7.8, r) * step(r, 11.4);
        let g = clamp(gold_ring + ray * 0.7, 0.0, 1.0);
        p_s = mix(p_s, vec3<f32>(0.92, 0.75, 0.34), g);
        albedo = srgb_to_lin(p_s);
        metalness = g * 0.82;
        roughness = mix(0.68, 0.22, g);
    }
    // 9 = SHIMMERING SUNLIT SAPPHIRE RIVER MOAT WATER!
    else if (mat_kind == 9.0) {
        let wp = in.world_pos.xz * 1.4;
        let wv = sin(wp.x * 2.8 + t * 2.2) * cos(wp.y * 2.5 - t * 1.8) * 0.5 + 0.5;
        albedo = srgb_to_lin(mix(vec3<f32>(0.10, 0.36, 0.56), vec3<f32>(0.24, 0.58, 0.80), wv));
        metalness = 0.65;
        roughness = 0.14;
        let spec_glint = pow(max(0.0, sin(wp.x * 5.2 + t * 3.1) * cos(wp.y * 4.8 + t * 2.4)), 10.0);
        emissive += vec3<f32>(1.0, 0.88, 0.58) * spec_glint * 0.65;
    }

    // Full Linear PBR Sun + Hemisphere Sky/Meadow Bounce + Dual Rim + 4-Tap PCF Shadows!
    let H = normalize(L + V);
    let ndotl = max(dot(N, L), 0.0);
    let ndoth = max(dot(N, H), 0.0);
    let shadow = mix(0.32, 1.0, sample_shadow(in.light_pos));

    let sun_col = vec3<f32>(1.0, 0.91, 0.74) * 2.35;
    let hemi_sky = srgb_to_lin(u.sky_mid.rgb) * 0.62;
    let hemi_gnd = vec3<f32>(0.10, 0.14, 0.09) * 0.55;
    let hemi = mix(hemi_gnd, hemi_sky, N.y * 0.5 + 0.5);

    let rim_l = normalize(vec3<f32>(-0.65, 0.55, -0.72));
    let rim_diff = max(dot(N, rim_l), 0.0) * 0.52;
    let rim_col = vec3<f32>(0.36, 0.68, 1.0);

    let spec_pow = mix(128.0, 10.0, roughness * roughness);
    let spec_str = mix(0.06, 1.35, metalness);
    let spec_tint = mix(vec3<f32>(1.0), albedo, metalness);
    let spec = pow(ndoth, spec_pow) * spec_str * spec_tint * sun_col * shadow;

    let diff_albedo = albedo * (1.0 - metalness * 0.58);
    var color = diff_albedo * (hemi + sun_col * ndotl * shadow + rim_col * rim_diff) + spec + emissive;

    // Atmospheric Sunlit Valley Distance Fog (keeps distant Alpine Keeps & Mountains luminous!)
    let dist = length(u.cam_pos.xyz - in.world_pos);
    let fog_f = 1.0 - exp(-dist * dist * u.fog_col.w * u.fog_col.w);
    let fog_lin = srgb_to_lin(u.fog_col.rgb);
    color = mix(color, fog_lin, clamp(fog_f, 0.0, 0.70));

    // ACES Filmic Tone Mapping (stays in linear for sRGB hardware output!)
    let a = color * (2.51 * color + 0.03);
    let b = color * (2.43 * color + 0.59) + 0.14;
    let mapped = clamp(a / max(b, vec3<f32>(0.0001)), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(mapped, 1.0);
}
"#;

// Dual-Purpose Post-Process Shader:
// - When bp.mode < 0.5: Crisp Blit (offset=0) or 2-Pass Kawase Frosted Blur (offset>0) for True Apple Liquid Glass!
// - When bp.mode >= 0.5: TRUE SONGS OF CONQUEST HD-2D PIXEL-ART DIORAMA PASS!
//   Snaps pixels to crisp pixel-art grid, detects luminance silhouettes for dark pixel-art ink outlines,
//   applies 4x4 Ordered Bayer Dithering + rich Songs-of-Conquest emerald/gold palette quantization +
//   warm golden bloom + subtle tilt-shift top/bottom miniature diorama depth-of-field!
pub const BLUR_WGSL: &str = r#"
struct BlurParams {
    texel_size: vec2<f32>, // 1/w, 1/h
    offset: f32,           // blur radius (or pixel block size in HD-2D mode!)
    mode: f32,             // 0.0 = blit/blur, 1.0 = Songs of Conquest HD-2D Diorama!
};
@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_samp: sampler;
@group(0) @binding(2) var<uniform> bp: BlurParams;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var pts = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0)
    );
    var out: VsOut;
    let p = pts[vid];
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

fn bayer4(p: vec2<f32>) -> f32 {
    let x = i32(p.x) & 3;
    let y = i32(p.y) & 3;
    let idx = y * 4 + x;
    var m = array<f32, 16>(
         0.0,  8.0,  2.0, 10.0,
        12.0,  4.0, 14.0,  6.0,
         3.0, 11.0,  1.0,  9.0,
        15.0,  7.0, 13.0,  5.0
    );
    return (m[idx] / 16.0) - 0.5;
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (bp.mode > 0.5) {
        // ==================== SONGS OF CONQUEST HD-2D DIORAMA PASS ====================
        let pix = max(bp.offset, 2.5);
        let step_uv = bp.texel_size * pix;
        let cell = floor(in.uv / step_uv);
        let puv = (cell + vec2<f32>(0.5)) * step_uv;

        // Subtle miniature tilt-shift blur at far top/bottom of valley (board center stays razor-crisp!)
        let tilt = smoothstep(0.24, 0.48, abs(in.uv.y - 0.52));
        let c0 = textureSampleLevel(src_tex, src_samp, puv, 0.0).rgb;
        let cL = textureSampleLevel(src_tex, src_samp, puv + vec2<f32>(-step_uv.x, 0.0), 0.0).rgb;
        let cR = textureSampleLevel(src_tex, src_samp, puv + vec2<f32>( step_uv.x, 0.0), 0.0).rgb;
        let cU = textureSampleLevel(src_tex, src_samp, puv + vec2<f32>(0.0, -step_uv.y), 0.0).rgb;
        let cD = textureSampleLevel(src_tex, src_samp, puv + vec2<f32>(0.0,  step_uv.y), 0.0).rgb;

        // Warm golden storybook bloom from nearby bright pixel blocks (flames, armor glints, runes!)
        let avg_n = (cL + cR + cU + cD) * 0.25;
        let bloom = max(avg_n - vec3<f32>(0.55), vec3<f32>(0.0)) * 0.65;

        // Crisp dark pixel-art ink outline around strong silhouette edges (Sobel luma delta!)
        let gx = abs(luma(cR) - luma(cL));
        let gy = abs(luma(cD) - luma(cU));
        let edge = smoothstep(0.11, 0.28, gx + gy) * (1.0 - tilt * 0.7);

        // Mix crisp pixel sample with subtle tilt-shift softness on distant mountains/foreground
        var col = mix(c0, (c0 * 0.36 + avg_n * 0.64), tilt * 0.65) + bloom;

        // Vibrant Songs-of-Conquest warm saturation boost + crisp 4x4 Ordered Bayer Dithered Quantization!
        let lm = luma(col);
        col = mix(vec3<f32>(lm), col, 1.24) * vec3<f32>(1.04, 1.01, 0.96);
        let dither = bayer4(cell) * (1.0 / 15.0);
        col = floor(clamp(col + vec3<f32>(dither), vec3<f32>(0.0), vec3<f32>(1.0)) * 14.0 + 0.5) / 14.0;

        // Apply handcrafted medieval ink outline
        let ink = vec3<f32>(0.035, 0.025, 0.022);
        col = mix(col, ink, edge * 0.68);

        // Subtle warm storybook vignette framing the diorama
        let vig = 1.0 - smoothstep(0.55, 1.18, length((in.uv - vec2<f32>(0.5)) * vec2<f32>(1.45, 1.25))) * 0.24;
        return vec4<f32>(col * vig, 1.0);
    }

    // Standard Blit (offset == 0) or 9-Tap Kawase Frosted Glass Blur (offset > 0)
    let o = bp.texel_size * bp.offset;
    var acc = textureSampleLevel(src_tex, src_samp, in.uv, 0.0) * 0.20;
    acc += textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>( o.x,  o.y), 0.0) * 0.14;
    acc += textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>(-o.x,  o.y), 0.0) * 0.14;
    acc += textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>( o.x, -o.y), 0.0) * 0.14;
    acc += textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>(-o.x, -o.y), 0.0) * 0.14;
    acc += textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>( o.x * 1.8, 0.0), 0.0) * 0.06;
    acc += textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>(-o.x * 1.8, 0.0), 0.0) * 0.06;
    acc += textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>(0.0,  o.y * 1.8), 0.0) * 0.06;
    acc += textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>(0.0, -o.y * 1.8), 0.0) * 0.06;
    return vec4<f32>(acc.rgb, 1.0);
}
"#;

// TRUE GPU APPLE LIQUID GLASS SHADER!
pub const LIQUID_GLASS_WGSL: &str = r#"
struct ScreenInfo {
    size: vec2<f32>,
    time: f32,
    _pad: f32,
};
@group(0) @binding(0) var blur_tex: texture_2d<f32>;
@group(0) @binding(1) var blur_samp: sampler;
@group(0) @binding(2) var<uniform> sc: ScreenInfo;

struct PanelInst {
    @location(0) rect: vec4<f32>,   // x, y, w, h in physical pixels
    @location(1) style: vec4<f32>,  // x = corner_radius, y = tint_alpha, z = rim_boost, w = refract_strength
    @location(2) tint: vec4<f32>,   // rgb = glass tint color (linear-calibrated), a = active glow
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local_px: vec2<f32>,
    @location(1) half_size: vec2<f32>,
    @location(2) screen_uv: vec2<f32>,
    @location(3) style: vec4<f32>,
    @location(4) tint: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32, inst: PanelInst) -> VsOut {
    var quad = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0)
    );
    let q = quad[vid];
    let pad = 16.0;
    let px = inst.rect.xy - vec2<f32>(pad) + q * (inst.rect.zw + vec2<f32>(pad * 2.0));
    let uv = px / max(sc.size, vec2<f32>(1.0));
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);

    var out: VsOut;
    out.pos = vec4<f32>(ndc, 0.0, 1.0);
    out.half_size = inst.rect.zw * 0.5;
    out.local_px = px - (inst.rect.xy + out.half_size);
    out.screen_uv = uv;
    out.style = inst.style;
    out.tint = inst.tint;
    return out;
}

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let cr = min(r, min(b.x, b.y));
    let q = abs(p) - b + vec2<f32>(cr);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - cr;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let r = in.style.x;
    let d = sd_rounded_box(in.local_px, in.half_size, r);

    // Soft ambient elevation shadow outside glass capsule
    if (d > 0.0) {
        let sh = exp(-d * 0.24) * 0.34;
        return vec4<f32>(0.0, 0.0, 0.015, sh);
    }

    let edge_in = -d;
    let bevel_w = clamp(min(in.half_size.x, in.half_size.y) * 0.44, 8.0, 22.0);
    let rim_t = 1.0 - smoothstep(0.0, bevel_w, edge_in);

    // Optical edge lens refraction + subtle RGB chromatic dispersion!
    let n2 = normalize(in.local_px / max(in.half_size, vec2<f32>(1.0)) + vec2<f32>(0.0001));
    let refract_px = n2 * (rim_t * rim_t * 14.0 * in.style.w);
    let disp_px = n2 * (rim_t * 2.2 * in.style.w);

    let uv_r = clamp(in.screen_uv + (refract_px + disp_px) / sc.size, vec2<f32>(0.002), vec2<f32>(0.998));
    let uv_g = clamp(in.screen_uv + refract_px / sc.size, vec2<f32>(0.002), vec2<f32>(0.998));
    let uv_b = clamp(in.screen_uv + (refract_px - disp_px) / sc.size, vec2<f32>(0.002), vec2<f32>(0.998));

    let refracted = vec3<f32>(
        textureSampleLevel(blur_tex, blur_samp, uv_r, 0.0).r,
        textureSampleLevel(blur_tex, blur_samp, uv_g, 0.0).g,
        textureSampleLevel(blur_tex, blur_samp, uv_b, 0.0).b
    );

    // Vibrant translucent dark-frosted Liquid Glass base (high contrast so crisp white text is ALWAYS effortless to read!)
    let luma = dot(refracted, vec3<f32>(0.299, 0.587, 0.114));
    let vibrant = mix(vec3<f32>(luma), refracted, 1.38) * 0.68;

    let ny = (in.local_px.y / max(1.0, in.half_size.y));
    let top_glare = smoothstep(0.25, -0.96, ny) * 0.14;
    let diag_sheen = pow(max(0.0, 1.0 - abs(in.local_px.x / max(1.0, in.half_size.x) * 0.6 + ny * 0.8 + 0.35)), 4.0) * 0.06;

    let border_line = 1.0 - smoothstep(0.0, 1.85, edge_in);
    let top_bias = clamp(0.70 - ny * 0.55, 0.28, 1.20);
    let inner_rim = smoothstep(4.5, 0.5, edge_in) * 0.18 * top_bias;

    let tint_lin = pow(max(in.tint.rgb, vec3<f32>(0.001)), vec3<f32>(2.15));
    var col = mix(vibrant, tint_lin, in.style.y);
    col += vec3<f32>(0.95, 0.97, 1.0) * (top_glare + diag_sheen + inner_rim * in.style.z);
    col = mix(col, vec3<f32>(0.96, 0.98, 1.0), border_line * clamp(0.58 * top_bias * in.style.z, 0.0, 0.90));

    let edge_aa = smoothstep(0.0, 1.2, edge_in);
    return vec4<f32>(col, edge_aa * 0.97);
}
"#;

// CRISP NEAREST-NEIGHBOR SONGS OF CONQUEST HD-2D PIXEL-ART SPRITE & GROUND PLANE SHADER!
pub const SPRITE_WGSL: &str = r#"
struct CameraUniform {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    cam_pos: vec4<f32>,
    sun_dir: vec4<f32>,
    sky_top: vec4<f32>,
    sky_mid: vec4<f32>,
    fog_col: vec4<f32>,
    params: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: CameraUniform;
@group(0) @binding(1) var sprite_tex: texture_2d<f32>;
@group(0) @binding(2) var sprite_samp: sampler;

struct SpriteInst {
    @location(0) pos_size: vec4<f32>, // xyz = base center world pos, w = width
    @location(1) params: vec4<f32>,   // x = height/depth, y = mode (0=upright billboard, 1=flat ground plane), z = cam_yaw, w = alpha
    @location(2) uv_rect: vec4<f32>,  // u0, v0, u1, v1
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) alpha: f32,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32, inst: SpriteInst) -> VsOut {
    var q = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0)
    );
    let c = q[vid];
    let hw = inst.pos_size.w * 0.5;
    let h = inst.params.x;
    var wpos = inst.pos_size.xyz;

    if (inst.params.y > 0.5) {
        // Flat horizontal ground plane (courtyard, pixel stone chessboard, dithered shadows!)
        let x_off = (c.x - 0.5) * inst.pos_size.w;
        let z_off = (c.y - 0.5) * h;
        wpos += vec3<f32>(x_off, 0.0, z_off);
    } else {
        // Upright camera-facing HD-2D billboard standing squarely on its tile!
        let yaw = inst.params.z;
        let right = vec3<f32>(cos(yaw), 0.0, -sin(yaw));
        let x_off = (c.x - 0.5) * inst.pos_size.w;
        let y_off = (1.0 - c.y) * h;
        wpos += right * x_off + vec3<f32>(0.0, y_off, 0.0);
    }

    var out: VsOut;
    out.clip_pos = u.view_proj * vec4<f32>(wpos, 1.0);
    out.uv = vec2<f32>(
        mix(inst.uv_rect.x, inst.uv_rect.z, c.x),
        mix(inst.uv_rect.y, inst.uv_rect.w, c.y)
    );
    out.alpha = inst.params.w;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let texel = textureSampleLevel(sprite_tex, sprite_samp, in.uv, 0.0);
    if (texel.a < 0.08) {
        discard;
    }
    return vec4<f32>(texel.rgb, texel.a * in.alpha);
}
"#;

// Additive VFX & Tactical Overlay Shader (Shockwaves, Move Wheel, Legal Orbs, Heatmap, Capture Glow!)
pub const VFX_WGSL: &str = r#"
struct CameraUniform {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    cam_pos: vec4<f32>,
    sun_dir: vec4<f32>,
    sky_top: vec4<f32>,
    sky_mid: vec4<f32>,
    fog_col: vec4<f32>,
    params: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: CameraUniform;

struct VfxVert {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
};

struct InstanceIn {
    @location(4) m0: vec4<f32>,
    @location(5) m1: vec4<f32>,
    @location(6) m2: vec4<f32>,
    @location(7) m3: vec4<f32>,
    @location(8) tint: vec4<f32>, // rgb = color, a = opacity
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) col: vec4<f32>,
};

@vertex
fn vs_main(v: VfxVert, inst: InstanceIn) -> VsOut {
    let model = mat4x4<f32>(inst.m0, inst.m1, inst.m2, inst.m3);
    var out: VsOut;
    out.pos = u.view_proj * model * vec4<f32>(v.pos, 1.0);
    out.col = vec4<f32>(v.color.rgb * inst.tint.rgb, inst.tint.a);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return in.col;
}
"#;
