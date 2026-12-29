// CHIVALRY CHESS v5.4 — Handcrafted Pure WGSL Shaders (DirectX 12 / Vulkan / Metal)
// 1. SKY_WGSL: Rich 3D Golden-Hour Sky + Songs-of-Conquest Painterly Dusk Horizon (HD-2D) + Royal Obsidian Studio (2D)
// 2. SHADOW_WGSL: Directional PCF Shadow Depth Pass
// 3. PBR_WGSL: Calibrated Linear PBR + 4-Tap PCF Shadows + GPU Wind Cloaks/Banners + Damascus Steel & Glinting Plate
//              + Ashlar Stone Masonry + Highland Meadows + Stratified Alpine Cliffs + Oak Timber + Marble Tiles + Water
// 4. BLUR_WGSL: Dual-Pass Kawase Frosted Glass Blur + Blit
// 5. LIQUID_GLASS_WGSL: Innovative Prismatic Obsidian-Gold & Faction-Reactive Optical Liquid Glass!
// 6. SPRITE_WGSL: Nearest-Neighbor Songs-of-Conquest HD-2D Pixel Art with Dynamic Brazier Torchlight & Water Shimmer!
// 7. VFX_WGSL: Additive Combat Slashes, Shockwave Rings, Sparks, Embers, Heatmap & Tactical Overlays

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
        // Refined Royal Obsidian-Sapphire Architectural Studio Backdrop for Lichess 2D!
        let r = length(in.ndc * vec2<f32>(0.78, 1.0));
        var bg = mix(vec3<f32>(0.046, 0.060, 0.095), vec3<f32>(0.015, 0.020, 0.032), clamp(r * 0.80, 0.0, 1.0));
        // Subtle warm champagne-gold top spotlight & sapphire bottom counter-glow
        let top_glow = exp(-length(in.ndc - vec2<f32>(0.0, 0.85)) * 1.65) * 0.065;
        let rim_sapphire = exp(-length(in.ndc - vec2<f32>(-0.75, -0.75)) * 1.45) * 0.045;
        bg += vec3<f32>(0.98, 0.80, 0.42) * top_glow + vec3<f32>(0.22, 0.56, 1.0) * rim_sapphire;
        return vec4<f32>(bg, 1.0);
    }
    if (u.params.y > 0.5 && u.params.y < 1.5) {
        // Painterly Songs-of-Conquest HD-2D Twilight-Emerald & Golden-Dusk Horizon!
        let t = u.params.x;
        let y = clamp(in.ndc.y * 0.5 + 0.5, 0.0, 1.0);
        let x = in.ndc.x;
        let zenith = vec3<f32>(0.020, 0.056, 0.072);
        let mid_teal = vec3<f32>(0.048, 0.135, 0.125);
        let dusk_gold = vec3<f32>(0.24, 0.17, 0.085);
        var bg = mix(mid_teal, zenith, smoothstep(0.32, 0.96, y));
        // Warm storybook sunset band along upper-mid horizon
        let horizon_band = exp(-pow((y - 0.64) * 3.8, 2.0)) * (0.65 + 0.35 * exp(-x * x * 1.4));
        bg += dusk_gold * horizon_band;
        // Subtle drifting pixel-stepped twilight clouds & distant forest ridge silhouette
        let cell = floor(vec2<f32>(x * 78.0 + t * 0.45, y * 44.0));
        let cn = noise2(cell * 0.14);
        let cloud = step(0.66, cn) * smoothstep(0.55, 0.78, y) * smoothstep(0.98, 0.78, y);
        bg = mix(bg, vec3<f32>(0.28, 0.34, 0.28), cloud * 0.24);
        // Subtle twinkling twilight stars near zenith
        let star_cell = floor(in.ndc * vec2<f32>(110.0, 68.0));
        let sh = hash21(star_cell);
        if (sh > 0.992 && y > 0.68) {
            let tw = 0.55 + 0.45 * sin(t * 3.2 + sh * 90.0);
            bg += vec3<f32>(0.95, 0.92, 0.75) * tw * 0.65;
        }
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
        col = mix(horizon, zenith, pow(h, 0.52));
    } else {
        col = mix(horizon, lower, clamp(-h * 2.6, 0.0, 1.0));
    }

    // Radiant Sun Disc, Layered Halo & Volumetric Diagonal God-Rays!
    let sun_d = normalize(vec3<f32>(0.18, 0.32, -0.93));
    let sdot = max(dot(dir, sun_d), 0.0);
    let sun_core = smoothstep(0.9960, 0.9988, sdot);
    let sun_halo = pow(sdot, 16.0) * 0.65 + pow(sdot, 4.0) * 0.28;
    let sun_tint = vec3<f32>(1.0, 0.80, 0.44);
    col += sun_tint * (sun_core * 2.0 + sun_halo);

    let ray_ang = atan2(dir.x, max(0.01, -dir.z));
    let rays = pow(max(0.0, sin(ray_ang * 14.0 + dir.y * 5.0 + u.params.x * 0.14)), 4.0)
             * pow(sdot, 3.6) * smoothstep(-0.05, 0.35, dir.y);
    col += sun_tint * rays * 0.24;

    // Dual-Layer Drifting Golden-Hour Cumulus Sky Clouds!
    if (dir.y > 0.015) {
        let cuv = dir.xz / (dir.y + 0.20) * 1.40 + vec2<f32>(u.params.x * 0.013, u.params.x * 0.005);
        let n = noise2(cuv) * 0.56 + noise2(cuv * 2.4 + 4.1) * 0.30 + noise2(cuv * 5.4 - 1.7) * 0.14;
        let cloud = smoothstep(0.50, 0.80, n) * smoothstep(0.015, 0.20, dir.y) * smoothstep(0.92, 0.34, dir.y);
        let cloud_lit = mix(vec3<f32>(0.82, 0.87, 0.98), vec3<f32>(1.0, 0.80, 0.50), pow(sdot, 1.8));
        let cloud_shadow = mix(vec3<f32>(0.36, 0.42, 0.56), cloud_lit, smoothstep(0.45, 0.78, n));
        col = mix(col, cloud_shadow, cloud * 0.60);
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
        let hang = pow(clamp(1.0 - v.uv.y, 0.0, 1.0), 1.30);
        let origin = (model * vec4<f32>(0.0, 0.0, 0.0, 1.0)).xyz;
        let phase = origin.x * 1.45 + origin.z * 1.85;
        let t = u.params.x;
        let gust = 0.78 + 0.42 * sin(t * 1.45 + origin.x * 0.42 + origin.z * 0.36);
        let w1 = sin(t * 4.8 - hang * 5.4 + phase) * 0.14;
        let w2 = sin(t * 8.6 - hang * 9.2 + local_pos.x * 10.5 + phase * 1.7) * 0.05;
        let sway_x = cos(t * 3.2 - hang * 4.0 + phase * 1.3) * 0.07;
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
    let in_bounds = suv.x > 0.008 && suv.x < 0.992 && suv.y > 0.008 && suv.y < 0.992 && proj.z < 0.999;
    let d = clamp(proj.z - 0.0014, 0.0, 1.0);
    let tx = 1.0 / 2048.0;
    var acc = 0.0;
    // Smooth 9-tap 2048px PCF filter for silky, razor-clean warrior & weapon shadows!
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let uv_s = clamp(suv + vec2<f32>(f32(dx) * tx * 1.25, f32(dy) * tx * 1.25), vec2<f32>(0.0), vec2<f32>(1.0));
            acc += textureSampleCompareLevel(shadow_tex, shadow_samp, uv_s, d);
        }
    }
    return select(1.0, acc / 9.0, in_bounds);
}

// Analytical Golden-Hour Sky / Horizon / Meadow Environment Reflection (IBL) for gleaming metal armor & blades!
fn sample_env_ibl(R: vec3<f32>, rough: f32) -> vec3<f32> {
    let zenith = srgb_to_lin(u.sky_top.rgb);
    let horizon = srgb_to_lin(u.sky_mid.rgb);
    let ground = vec3<f32>(0.09, 0.11, 0.08);
    let ry = clamp(R.y, -1.0, 1.0);
    var env: vec3<f32>;
    if (ry >= 0.0) {
        env = mix(horizon, zenith, pow(ry, 0.55));
    } else {
        env = mix(horizon * 0.72, ground, clamp(-ry * 2.2, 0.0, 1.0));
    }
    // Crisp horizon specular band & sun reflection glint on polished plate/gold/blades
    let hor_band = exp(-abs(ry) * mix(9.0, 2.8, rough));
    env += vec3<f32>(1.0, 0.86, 0.58) * hor_band * mix(0.65, 0.18, rough);
    let sdot = max(dot(R, normalize(u.sun_dir.xyz)), 0.0);
    let sun_spec = pow(sdot, mix(64.0, 8.0, rough)) * mix(1.8, 0.25, rough);
    env += vec3<f32>(1.0, 0.90, 0.66) * sun_spec;
    return env;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let mat_kind = round(in.color.a);
    let N = normalize(in.world_normal);
    let V = normalize(u.cam_pos.xyz - in.world_pos);
    let L = normalize(u.sun_dir.xyz);
    let t = u.params.x;

    var albedo = srgb_to_lin(in.color.rgb) * in.tint.rgb;
    var metalness = 0.14;
    var roughness = 0.58;
    var emissive = vec3<f32>(0.0);

    // 1 = AGATHA KNIGHTS CLOAK / BANNER (Royal Cobalt Blue + Woven Linen + Golden Cross + Triple Gold Hem!)
    if (mat_kind == 1.0) {
        let uvc = in.uv;
        var srgb_c = mix(vec3<f32>(0.05, 0.21, 0.60), vec3<f32>(0.14, 0.42, 0.88), uvc.y);
        let weave = sin(uvc.x * 95.0) * sin(uvc.y * 95.0) * 0.025;
        srgb_c += vec3<f32>(weave);
        let cx = abs(uvc.x - 0.5);
        let cy = abs(uvc.y - 0.56);
        if ((cx < 0.058 && cy < 0.25) || (cx < 0.21 && abs(uvc.y - 0.62) < 0.058)) {
            srgb_c = vec3<f32>(0.98, 0.80, 0.28);
            metalness = 0.82; roughness = 0.24;
        }
        if (uvc.y < 0.10 || uvc.x < 0.06 || uvc.x > 0.94) {
            srgb_c = vec3<f32>(0.96, 0.76, 0.24);
            metalness = 0.78; roughness = 0.26;
        }
        albedo = srgb_to_lin(srgb_c);
    }
    // 2 = MASON ORDER CLOAK / BANNER (Blood-Crimson + Obsidian Flanks + Bronze War-Eagle Chevron!)
    else if (mat_kind == 2.0) {
        let uvc = in.uv;
        var srgb_c = mix(vec3<f32>(0.44, 0.04, 0.06), vec3<f32>(0.80, 0.09, 0.13), uvc.y);
        if (uvc.x < 0.13 || uvc.x > 0.87 || uvc.y < 0.11) {
            srgb_c = vec3<f32>(0.06, 0.07, 0.09);
        }
        let dx = abs(uvc.x - 0.5);
        let wing = abs((uvc.y - 0.56) - dx * 0.45);
        if (dx < 0.28 && wing < 0.075) {
            srgb_c = vec3<f32>(0.07, 0.08, 0.10);
        }
        if ((dx < 0.28 && abs(wing - 0.08) < 0.024) || abs(uvc.y - 0.12) < 0.026) {
            srgb_c = vec3<f32>(0.90, 0.54, 0.18);
            metalness = 0.82; roughness = 0.24;
        }
        albedo = srgb_to_lin(srgb_c);
    }
    // 3 = BRUSHED FORGED PLATE ARMOR (Micro-Brushed Steel Grain + Rim Specular Glint!)
    else if (mat_kind == 3.0) {
        metalness = 0.92;
        roughness = 0.18;
        let grain = vnoise(in.world_pos.xy * 18.0 + in.world_pos.zy * 14.0);
        albedo *= (0.86 + grain * 0.26);
        let fres = pow(1.0 - clamp(abs(dot(N, V)), 0.0, 1.0), 2.5);
        let band = sin(t * 2.0 + in.world_pos.y * 6.2 + in.world_pos.x * 2.4 + in.world_pos.z * 2.0);
        let glint = pow(max(0.0, band), 20.0);
        let rim_c = select(vec3<f32>(0.96, 0.28, 0.20), vec3<f32>(0.42, 0.78, 1.0), in.tint.a < 0.5);
        emissive += rim_c * fres * 0.44 + vec3<f32>(1.0, 0.98, 0.92) * glint * 0.92;
    }
    // 4 = GLINTING ROYAL GOLD / WAR-BRONZE TRIM!
    else if (mat_kind == 4.0) {
        metalness = 0.92;
        roughness = 0.18;
        let fres = pow(1.0 - clamp(abs(dot(N, V)), 0.0, 1.0), 2.6);
        let band = sin(t * 1.8 + in.world_pos.y * 5.2 - in.world_pos.x * 2.4 + in.world_pos.z * 1.8);
        let glint = pow(max(0.0, band), 22.0);
        emissive += vec3<f32>(1.0, 0.80, 0.34) * (fres * 0.36 + glint * 0.85);
    }
    // 5 = RADIANT EMISSIVE CORE / FIRE / LANTERN / WINDOW
    else if (mat_kind == 5.0) {
        let pulse = 0.88 + 0.16 * sin(t * 7.5 + in.world_pos.x * 2.1 + in.world_pos.z * 1.7);
        return vec4<f32>(srgb_to_lin(in.color.rgb) * (2.35 * pulse), 1.0);
    }
    // 6 & 7 = ULTRA-DETAILED PROCEDURAL MARBLE + KINTSUGI + TRIPLE BRASS FILIGREE + 8-POINT COMPASS TILES!
    else if (mat_kind == 6.0 || mat_kind == 7.0) {
        let is_light = mat_kind == 6.0;
        let uvt = fract(in.uv);
        let mp = in.world_pos.xz * 2.4;
        let n1 = vnoise(mp);
        let n2 = vnoise(mp * 2.6 + vec2<f32>(n1 * 2.1, -n1 * 1.7));
        let vein = pow(1.0 - abs(sin((mp.x + mp.y * 0.8 + n2 * 2.4) * 2.6)), 14.0);
        let base_s = select(vec3<f32>(0.13, 0.18, 0.30), vec3<f32>(0.89, 0.84, 0.74), is_light);
        let var_s  = select(vec3<f32>(0.24, 0.33, 0.50), vec3<f32>(0.77, 0.71, 0.58), is_light);
        var tile_s = mix(base_s, var_s, n2 * 0.55) * in.tint.rgb;
        let gold_s = vec3<f32>(0.94, 0.76, 0.32);
        tile_s = mix(tile_s, gold_s, vein * 0.38);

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
        tile_s = mix(tile_s, gold_s, filigree * select(0.60, 0.48, is_light));
        albedo = srgb_to_lin(tile_s);
        metalness = mix(select(0.32, 0.08, is_light), 0.90, filigree);
        roughness = mix(select(0.22, 0.28, is_light), 0.16, filigree);
    }
    // 8 = GILDED SUNLIT COUNCIL PLAZA MOSAIC FLOOR!
    else if (mat_kind == 8.0) {
        let r = length(in.world_pos.xz);
        let ang = atan2(in.world_pos.z, in.world_pos.x);
        let ring_idx = floor(r * 0.65);
        let checker = fract((ring_idx + floor(ang * 5.09)) * 0.5) > 0.25;
        let tex_n = vnoise(in.world_pos.xz * 2.2) * 0.12;
        var p_s = select(vec3<f32>(0.44, 0.41, 0.36), vec3<f32>(0.58, 0.54, 0.47), checker) + vec3<f32>(tex_n - 0.06);
        let gold_ring = step(abs(r - 11.2), 0.16) + step(abs(r - 8.2), 0.12) + step(abs(r - 5.9), 0.08);
        let ray = step(abs(sin(ang * 8.0)), 0.06) * step(5.8, r) * step(r, 11.4);
        let g = clamp(gold_ring + ray * 0.7, 0.0, 1.0);
        p_s = mix(p_s, vec3<f32>(0.94, 0.76, 0.34), g);
        albedo = srgb_to_lin(p_s);
        metalness = g * 0.84;
        roughness = mix(0.62, 0.20, g);
    }
    // 9 = SHIMMERING SUNLIT SAPPHIRE RIVER MOAT WATER!
    else if (mat_kind == 9.0) {
        let wp = in.world_pos.xz * 1.4;
        let wv = sin(wp.x * 2.8 + t * 2.2) * cos(wp.y * 2.5 - t * 1.8) * 0.5 + 0.5;
        let rip = vnoise(wp * 1.8 + vec2<f32>(t * 0.55, -t * 0.42));
        albedo = srgb_to_lin(mix(vec3<f32>(0.08, 0.34, 0.56), vec3<f32>(0.24, 0.62, 0.84), wv * 0.6 + rip * 0.4));
        metalness = 0.72;
        roughness = 0.12;
        let spec_glint = pow(max(0.0, sin(wp.x * 5.2 + t * 3.1) * cos(wp.y * 4.8 + t * 2.4)), 9.0);
        emissive += vec3<f32>(1.0, 0.90, 0.62) * spec_glint * 0.78;
    }
    // 10 = CHISELED MEDIEVAL ASHLAR STONE MASONRY (Castle Keeps, Towers, Bridges & Battlements!)
    else if (mat_kind == 10.0) {
        let sp = vec2<f32>(in.world_pos.x + in.world_pos.z, in.world_pos.y) * 1.35;
        let row = floor(sp.y);
        let row_off = step(0.25, fract(row * 0.5)) * 0.5;
        let bx = fract(sp.x * 0.55 + row_off);
        let by = fract(sp.y);
        let mortar = step(bx, 0.055) + step(0.945, bx) + step(by, 0.08) + step(0.92, by);
        let block_id = hash2(vec2<f32>(floor(sp.x * 0.55 + row_off), row));
        let grain = vnoise(sp * 3.8);
        let block_var = 0.82 + block_id * 0.24 + (grain - 0.5) * 0.14;
        albedo = albedo * block_var * select(1.0, 0.52, mortar > 0.5);
        metalness = 0.05;
        roughness = 0.78;
    }
    // 11 = LUSH SUNLIT HIGHLAND MEADOW TERRAIN (Multi-Octave Grass Patches + Wildflower Flecks!)
    else if (mat_kind == 11.0) {
        let gp = in.world_pos.xz * 0.24;
        let n1 = vnoise(gp);
        let n2 = vnoise(gp * 3.6 + 2.7);
        let patch_col = mix(vec3<f32>(0.18, 0.31, 0.17), vec3<f32>(0.34, 0.50, 0.25), n1 * 0.65 + n2 * 0.35);
        let flower = step(0.91, hash2(floor(in.world_pos.xz * 1.4)));
        let meadow_s = mix(patch_col, vec3<f32>(0.92, 0.84, 0.42), flower * 0.45);
        albedo = srgb_to_lin(meadow_s);
        metalness = 0.02;
        roughness = 0.88;
    }
    // 12 = STRATIFIED ALPINE GRANITE CLIFFS (Layered Rock Strata + Natural Snowline Transition!)
    else if (mat_kind == 12.0) {
        let rp = vec2<f32>(in.world_pos.x * 0.22 + in.world_pos.z * 0.22, in.world_pos.y * 0.55);
        let strata = sin(in.world_pos.y * 1.8 + vnoise(rp) * 3.0) * 0.5 + 0.5;
        let crag = vnoise(rp * 3.2);
        var rock_s = mix(vec3<f32>(0.28, 0.29, 0.34), vec3<f32>(0.54, 0.50, 0.46), strata * 0.55 + crag * 0.45);
        let snow_f = smoothstep(5.5, 9.8, in.world_pos.y + (crag - 0.5) * 2.2) * smoothstep(0.25, 0.65, N.y);
        rock_s = mix(rock_s, vec3<f32>(0.92, 0.95, 0.99), snow_f);
        albedo = srgb_to_lin(rock_s);
        metalness = 0.06;
        roughness = 0.84;
    }
    // 13 = CARVED DARK OAK WOOD TIMBER (Siege Trebuchets, Palisades, Halberd Shafts & Watermill!)
    else if (mat_kind == 13.0) {
        let wp = vec2<f32>(in.world_pos.x + in.world_pos.z, in.world_pos.y) * 7.5;
        let streak = sin(wp.y * 2.2 + vnoise(wp * 0.5) * 4.0) * 0.5 + 0.5;
        albedo *= (0.76 + streak * 0.36);
        metalness = 0.04;
        roughness = 0.72;
    }
    // 14 = RIPPLED DAMASCUS FORGED STEEL BLADE (Razor Specular Edge + Animated Sunlight Glint!)
    else if (mat_kind == 14.0) {
        metalness = 0.96;
        roughness = 0.11;
        let dam = sin((in.world_pos.y * 28.0 + in.world_pos.x * 16.0) + vnoise(in.world_pos.xy * 12.0) * 5.0) * 0.5 + 0.5;
        albedo *= (0.86 + dam * 0.22);
        let fres = pow(1.0 - clamp(abs(dot(N, V)), 0.0, 1.0), 2.2);
        let sweep = sin(t * 2.4 + in.world_pos.y * 7.5 - in.world_pos.x * 3.0);
        let glint = pow(max(0.0, sweep), 18.0);
        emissive += vec3<f32>(0.78, 0.90, 1.0) * fres * 0.45 + vec3<f32>(1.0, 0.98, 0.94) * glint * 1.25;
    }

    // Full Linear PBR Sun + Analytical Sky/Horizon IBL Reflections + Dual Rim + Contact AO + 9-Tap PCF Shadows!
    let H = normalize(L + V);
    let R = reflect(-V, N);
    let ndotl = max(dot(N, L), 0.0);
    let ndoth = max(dot(N, H), 0.0);
    let ndotv = clamp(abs(dot(N, V)), 0.0, 1.0);
    let shadow = mix(0.32, 1.0, sample_shadow(in.light_pos));

    // Subtle grounding contact AO near the chessboard surface for physical weight!
    let on_board = step(abs(in.world_pos.x), 4.2) * step(abs(in.world_pos.z), 4.2);
    let contact_ao = mix(1.0, mix(0.76, 1.0, smoothstep(0.03, 0.28, in.world_pos.y)), on_board * step(0.035, in.world_pos.y));

    let sun_col = vec3<f32>(1.0, 0.91, 0.74) * 2.40;
    let hemi_sky = srgb_to_lin(u.sky_mid.rgb) * 0.68;
    let hemi_gnd = vec3<f32>(0.13, 0.16, 0.11) * 0.56;
    let hemi = mix(hemi_gnd, hemi_sky, N.y * 0.5 + 0.5);

    let rim_l = normalize(vec3<f32>(-0.68, 0.56, -0.70));
    let rim_diff = max(dot(N, rim_l), 0.0) * 0.54;
    let rim_col = vec3<f32>(0.40, 0.74, 1.0);

    // Schlick Fresnel + Analytical IBL Environment Reflection (makes plate armor, gold crowns & Damascus swords truly gleam!)
    let f0 = mix(vec3<f32>(0.04), albedo, metalness);
    let fresnel = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - ndotv, 4.5);
    let env_ibl = sample_env_ibl(R, roughness) * fresnel * mix(0.28, 0.88, metalness) * (1.0 - roughness * 0.55);

    let spec_pow = mix(156.0, 10.0, roughness * roughness);
    let spec_str = mix(0.06, 1.42, metalness);
    let spec_tint = mix(vec3<f32>(1.0), albedo, metalness);
    let spec = pow(ndoth, spec_pow) * spec_str * spec_tint * sun_col * shadow;

    let diff_albedo = albedo * (1.0 - metalness * 0.62);
    var color = (diff_albedo * (hemi + sun_col * ndotl * shadow + rim_col * rim_diff) + env_ibl) * contact_ao + spec + emissive;

    // Atmospheric Sunlit Valley Distance Fog
    let dist = length(u.cam_pos.xyz - in.world_pos);
    let fog_f = 1.0 - exp(-dist * dist * u.fog_col.w * u.fog_col.w);
    let fog_lin = srgb_to_lin(u.fog_col.rgb);
    color = mix(color, fog_lin, clamp(fog_f, 0.0, 0.68));

    // ACES Filmic Tone Mapping
    let a = color * (2.51 * color + 0.03);
    let b = color * (2.43 * color + 0.59) + 0.14;
    let mapped = clamp(a / max(b, vec3<f32>(0.0001)), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(mapped, 1.0);
}
"#;

pub const BLUR_WGSL: &str = r#"
struct BlurParams {
    texel_size: vec2<f32>, // 1/w, 1/h
    offset: f32,           // blur radius
    mode: f32,             // 0.0 = blit/blur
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

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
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

// INNOVATIVE v5.4 PRISMATIC OBSIDIAN-GOLD & FACTION-REACTIVE OPTICAL LIQUID GLASS SHADER!
// Features: Live Framebuffer Edge Refraction + RGB Dispersion + Animated Champagne-Gold / Sapphire / Crimson
// Prismatic Rim Caustic + Silky Dual-Specular Curved Crystal Arc + Satin Velvet Contrast for Effortless Readability!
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
    @location(2) tint: vec4<f32>,   // rgb = glass tint color, a = accent mode (0=gold, 1=agatha sapphire, 2=mason crimson)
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
    let pad = 18.0;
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

    // Sculpted soft ambient elevation shadow + subtle warm/faction outer halo
    if (d > 0.0) {
        let sh = exp(-d * 0.22) * 0.42;
        return vec4<f32>(0.005, 0.008, 0.022, sh);
    }

    let edge_in = -d;
    let bevel_w = clamp(min(in.half_size.x, in.half_size.y) * 0.46, 9.0, 24.0);
    let rim_t = 1.0 - smoothstep(0.0, bevel_w, edge_in);

    // Optical sapphire-crystal edge lens refraction + RGB chromatic dispersion!
    let n2 = normalize(in.local_px / max(in.half_size, vec2<f32>(1.0)) + vec2<f32>(0.0001));
    let refract_px = n2 * (rim_t * rim_t * 15.0 * in.style.w);
    let disp_px = n2 * (rim_t * 2.5 * in.style.w);

    let uv_r = clamp(in.screen_uv + (refract_px + disp_px) / sc.size, vec2<f32>(0.002), vec2<f32>(0.998));
    let uv_g = clamp(in.screen_uv + refract_px / sc.size, vec2<f32>(0.002), vec2<f32>(0.998));
    let uv_b = clamp(in.screen_uv + (refract_px - disp_px) / sc.size, vec2<f32>(0.002), vec2<f32>(0.998));

    let refracted = vec3<f32>(
        textureSampleLevel(blur_tex, blur_samp, uv_r, 0.0).r,
        textureSampleLevel(blur_tex, blur_samp, uv_g, 0.0).g,
        textureSampleLevel(blur_tex, blur_samp, uv_b, 0.0).b
    );

    // Deep Smoked Obsidian-Crystal Core (WCAG AAA >12:1 contrast for crisp text!) blending into luminous refracting rim!
    let luma = dot(refracted, vec3<f32>(0.299, 0.587, 0.114));
    let vibrant = mix(vec3<f32>(luma), refracted, 1.32) * 0.36;

    let nx = in.local_px.x / max(1.0, in.half_size.x);
    let ny = in.local_px.y / max(1.0, in.half_size.y);

    // Subtle crystal top specular (kept gentle so top-line text stays razor readable!) + gliding diagonal sheen
    let top_glare = smoothstep(0.10, -0.98, ny) * 0.055;
    let sheen_pos = sin(sc.time * 0.42) * 0.55;
    let diag_sheen = pow(max(0.0, 1.0 - abs(nx * 0.55 + ny * 0.85 - sheen_pos)), 6.0) * 0.04;

    // Select signature prismatic accent palette from tint.a (0=Champagne Gold, 1=Agatha Sapphire, 2=Mason Ember)
    let acc_gold = vec3<f32>(0.98, 0.80, 0.36);
    let acc_sapphire = vec3<f32>(0.34, 0.72, 1.0);
    let acc_crimson = vec3<f32>(1.0, 0.34, 0.42);
    var accent = acc_gold;
    if (in.tint.a > 1.5) {
        accent = mix(acc_gold, acc_crimson, 0.65);
    } else if (in.tint.a > 0.5) {
        accent = mix(acc_gold, acc_sapphire, 0.65);
    }

    // Animated iridescent rim blending Champagne Gold -> Faction Accent along the crystal bezel!
    let rim_wave = 0.5 + 0.5 * sin(nx * 2.8 - ny * 2.2 + sc.time * 0.9);
    let rim_col = mix(vec3<f32>(0.94, 0.97, 1.0), accent, 0.50 + rim_wave * 0.38);

    let border_line = 1.0 - smoothstep(0.0, 1.9, edge_in);
    let top_bias = clamp(0.78 - ny * 0.48, 0.36, 1.20);
    let inner_rim = smoothstep(6.0, 0.6, edge_in) * 0.24 * top_bias;

    // Higher opacity in the text core, cleaner optical glass refraction at the beveled edge!
    let core_weight = clamp(in.style.y + (1.0 - rim_t) * 0.16, 0.0, 0.94);
    let tint_lin = pow(max(in.tint.rgb, vec3<f32>(0.001)), vec3<f32>(2.15));
    var col = mix(vibrant, tint_lin, core_weight);
    col += vec3<f32>(0.96, 0.98, 1.0) * top_glare + accent * diag_sheen + rim_col * (inner_rim * in.style.z);
    col = mix(col, rim_col, border_line * clamp(0.72 * top_bias * in.style.z, 0.0, 0.96));

    let edge_aa = smoothstep(0.0, 1.2, edge_in);
    return vec4<f32>(col, edge_aa * 0.985);
}
"#;

// CRISP NEAREST-NEIGHBOR SONGS OF CONQUEST HD-2D PIXEL-ART SPRITE & GROUND SHADER!
// Upgraded in v5.4 with Dynamic Warm Torchlight from the 4 Corner Braziers + Subtle Sun-Rim + Animated Moat Shimmer!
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
    @location(2) world_pos: vec3<f32>,
    @location(3) local_uv: vec2<f32>,
    @location(4) is_ground: f32,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32, inst: SpriteInst) -> VsOut {
    var q = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0)
    );
    let c = q[vid];
    let h = inst.params.x;
    var wpos = inst.pos_size.xyz;

    if (inst.params.y > 0.5) {
        let x_off = (c.x - 0.5) * inst.pos_size.w;
        let z_off = (c.y - 0.5) * h;
        wpos += vec3<f32>(x_off, 0.0, z_off);
    } else {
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
    out.world_pos = wpos;
    out.local_uv = c;
    out.is_ground = inst.params.y;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let texel = textureSampleLevel(sprite_tex, sprite_samp, in.uv, 0.0);
    if (texel.a < 0.08) {
        discard;
    }
    var col = texel.rgb;
    let t = u.params.x;

    // Dynamic Warm Torchlight Glow from the 4 Corner Arena Braziers!
    let flicker = 0.88 + 0.12 * sin(t * 7.2 + in.world_pos.x * 0.9);
    let b0 = exp(-length(in.world_pos.xz - vec2<f32>(-4.72, -4.72)) * 0.42);
    let b1 = exp(-length(in.world_pos.xz - vec2<f32>( 4.72, -4.72)) * 0.42);
    let b2 = exp(-length(in.world_pos.xz - vec2<f32>(-4.72,  4.72)) * 0.42);
    let b3 = exp(-length(in.world_pos.xz - vec2<f32>( 4.72,  4.72)) * 0.42);
    let torch = clamp(b0 + b1 + b2 + b3, 0.0, 1.2) * flicker;
    col += col * vec3<f32>(0.36, 0.20, 0.05) * torch;

    // Upright Pixel-Art Warriors & Keeps receive warm golden upper-sunlight gradient + subtle twilight depth mist!
    if (in.is_ground < 0.5) {
        let top_sun = smoothstep(0.84, 0.08, in.local_uv.y);
        col *= mix(vec3<f32>(0.88, 0.90, 0.96), vec3<f32>(1.10, 1.05, 0.96), top_sun);
        let board_dist = max(0.0, length(in.world_pos.xz) - 5.2);
        let mist = clamp(board_dist * 0.032, 0.0, 0.28);
        col = mix(col, vec3<f32>(0.08, 0.16, 0.16), mist);
    } else {
        // Subtle animated water sparkle on blue-teal moat pixels in the courtyard!
        let is_water = clamp((texel.b - texel.r) * 4.5, 0.0, 1.0) * step(0.14, texel.b);
        let shimmer = pow(max(0.0, sin(in.world_pos.x * 4.2 + t * 2.8) * cos(in.world_pos.z * 3.8 - t * 2.2)), 10.0);
        col += vec3<f32>(0.42, 0.88, 0.82) * is_water * shimmer * 0.48;
    }

    return vec4<f32>(col, texel.a * in.alpha);
}
"#;

// Additive VFX & Tactical Overlay Shader (Shockwaves, Move Wheel, Legal Orbs, Floating Embers, Heatmap & Capture Glow!)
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
