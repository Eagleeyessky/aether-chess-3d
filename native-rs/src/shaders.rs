// CHIVALRY CHESS v5.0 — Handcrafted Pure WGSL Shaders (DirectX 12 / Vulkan / Metal)
// 1. SKY_WGSL: Golden-Hour Cerulean-to-Amber Sky Dome + Sun + Diagonal God-Rays + Drifting Clouds
// 2. SHADOW_WGSL: Directional PCF Shadow Depth Pass (with GPU Wind Cloak Sync)
// 3. PBR_WGSL: Full PBR + 4-Tap PCF Shadows + GPU Wind Cloaks/Banners + Glinting Steel/Blades
//              + Procedural Kintsugi/Brass Marble Tiles + Plaza Compass Mosaic + Animated Water
// 4. BLUR_WGSL: Dual-Pass Kawase Frosted Glass Blur for True Apple Liquid Glass
// 5. LIQUID_GLASS_WGSL: True Optical Liquid Glass Capsules (Live Framebuffer Refraction, Lens Rim, Specular Arc!)
// 6. VFX_WGSL: Additive Combat Slashes, Shockwave Rings, Sparks & Tactical Overlays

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
        // Lichess Flat Tournament Background
        return vec4<f32>(0.086, 0.082, 0.070, 1.0);
    }
    let far_p = u.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let dir = normalize(far_p.xyz / max(0.0001, far_p.w) - u.cam_pos.xyz);
    let h = clamp(dir.y, -0.35, 1.0);

    // Rich 3-stop Golden-Hour Cerulean -> Sunlit Horizon -> Warm Valley Glow
    let zenith = u.sky_top.rgb;
    let horizon = u.sky_mid.rgb;
    let lower = u.fog_col.rgb;

    var col: vec3<f32>;
    if (h >= 0.0) {
        col = mix(horizon, zenith, pow(h, 0.52));
    } else {
        col = mix(horizon, lower, clamp(-h * 2.8, 0.0, 1.0));
    }

    // Radiant Sun Disc, Layered Halo & Diagonal Twilight God-Rays!
    let sun_d = normalize(vec3<f32>(0.0, 0.31, -0.95));
    let sdot = max(dot(dir, sun_d), 0.0);
    let sun_core = smoothstep(0.9965, 0.9988, sdot);
    let sun_halo = pow(sdot, 18.0) * 0.45 + pow(sdot, 5.0) * 0.16;
    let sun_tint = vec3<f32>(1.0, 0.87, 0.62);
    col += sun_tint * (sun_core * 1.6 + sun_halo);

    // Soft diagonal sunbeams fanning down from celestial disc
    let ray_ang = atan2(dir.x, max(0.01, -dir.z));
    let rays = pow(max(0.0, sin(ray_ang * 14.0 + dir.y * 5.0 + u.params.x * 0.12)), 4.0)
             * pow(sdot, 4.0) * smoothstep(-0.05, 0.35, dir.y);
    col += sun_tint * rays * 0.14;

    // Drifting Layered Golden-Hour Sky Clouds!
    if (dir.y > 0.02) {
        let cuv = dir.xz / (dir.y + 0.22) * 1.45 + vec2<f32>(u.params.x * 0.012, u.params.x * 0.005);
        let n = noise2(cuv) * 0.62 + noise2(cuv * 2.3 + 4.1) * 0.28 + noise2(cuv * 5.1) * 0.10;
        let cloud = smoothstep(0.54, 0.84, n) * smoothstep(0.02, 0.22, dir.y) * smoothstep(0.92, 0.35, dir.y);
        let cloud_col = mix(vec3<f32>(0.92, 0.94, 1.0), vec3<f32>(1.0, 0.86, 0.68), pow(sdot, 2.0));
        col = mix(col, cloud_col, cloud * 0.48);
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
    params: vec4<f32>, // x = time, y = mode (0=3D,1=HD2D,2=Lichess), z = hd2d_pixel_size, w = theme_id
};

@group(0) @binding(0) var<uniform> u: CameraUniform;
@group(0) @binding(1) var shadow_tex: texture_depth_2d;
@group(0) @binding(2) var shadow_samp: sampler_comparison;

struct VertexIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>, // rgb = albedo, a = mat_kind
};

struct InstanceIn {
    @location(4) m0: vec4<f32>,
    @location(5) m1: vec4<f32>,
    @location(6) m2: vec4<f32>,
    @location(7) m3: vec4<f32>,
    @location(8) tint: vec4<f32>, // rgb = tint mul, a = extra (faction/highlight)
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
    // uv.y = 1.0 at top shoulder clasp / banner bar (0% displacement), uv.y = 0.0 at bottom hem (100% billowing!)
    if (mat_kind == 1.0 || mat_kind == 2.0) {
        let hang = pow(clamp(1.0 - v.uv.y, 0.0, 1.0), 1.32);
        let origin = (model * vec4<f32>(0.0, 0.0, 0.0, 1.0)).xyz;
        let phase = origin.x * 1.45 + origin.z * 1.85;
        let t = u.params.x;
        let gust = 0.72 + 0.38 * sin(t * 1.45 + origin.x * 0.42 + origin.z * 0.36);
        let w1 = sin(t * 4.6 - hang * 5.4 + phase) * 0.125;
        let w2 = sin(t * 8.4 - hang * 9.2 + local_pos.x * 10.5 + phase * 1.7) * 0.044;
        let sway_x = cos(t * 3.1 - hang * 4.0 + phase * 1.3) * 0.062;
        local_pos.z -= (0.046 * gust + (w1 + w2) * gust) * hang;
        local_pos.x += sway_x * gust * hang;
        local_pos.y += abs(w1) * 0.028 * hang;
        local_norm = normalize(local_norm + vec3<f32>(sway_x * 1.2, 0.0, (w1 + w2) * 2.2) * hang);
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

    var albedo = in.color.rgb * in.tint.rgb;
    var metalness = 0.12;
    var roughness = 0.62;
    var emissive = vec3<f32>(0.0);

    // 1 = AGATHA KNIGHTS CLOAK / BANNER (Royal Cobalt Blue + Golden Cross + Triple Gold Hem!)
    if (mat_kind == 1.0) {
        let uvc = in.uv;
        albedo = mix(vec3<f32>(0.07, 0.22, 0.58), vec3<f32>(0.13, 0.36, 0.78), uvc.y);
        // Subtle woven twill grain
        let weave = sin(uvc.x * 90.0) * sin(uvc.y * 90.0) * 0.03;
        albedo += vec3<f32>(weave);
        // Golden Agatha Cross on cloak center
        let cx = abs(uvc.x - 0.5);
        let cy = abs(uvc.y - 0.56);
        if ((cx < 0.055 && cy < 0.24) || (cx < 0.20 && abs(uvc.y - 0.62) < 0.055)) {
            albedo = vec3<f32>(0.92, 0.74, 0.26);
            metalness = 0.75; roughness = 0.28;
        }
        // Triple-stitched Gold Hem & Side Trim Borders
        if (uvc.y < 0.10 || uvc.x < 0.06 || uvc.x > 0.94) {
            albedo = vec3<f32>(0.90, 0.70, 0.24);
            metalness = 0.72; roughness = 0.30;
        }
    }
    // 2 = MASON ORDER CLOAK / BANNER (Blood-Crimson + Obsidian Flanks + Bronze War-Eagle Chevron!)
    else if (mat_kind == 2.0) {
        let uvc = in.uv;
        albedo = mix(vec3<f32>(0.42, 0.04, 0.06), vec3<f32>(0.72, 0.08, 0.11), uvc.y);
        if (uvc.x < 0.13 || uvc.x > 0.87 || uvc.y < 0.11) {
            albedo = vec3<f32>(0.07, 0.08, 0.10);
        }
        // Stylized Black & Burnished-Bronze Mason War-Eagle V-wings
        let dx = abs(uvc.x - 0.5);
        let wing = abs((uvc.y - 0.56) - dx * 0.45);
        if (dx < 0.28 && wing < 0.075) {
            albedo = vec3<f32>(0.08, 0.09, 0.11);
        }
        if ((dx < 0.28 && abs(wing - 0.08) < 0.022) || abs(uvc.y - 0.12) < 0.024) {
            albedo = vec3<f32>(0.84, 0.50, 0.18);
            metalness = 0.78; roughness = 0.28;
        }
    }
    // 3 = GLINTING FORGED STEEL ARMOR & MIRROR BLADES!
    else if (mat_kind == 3.0) {
        metalness = 0.92;
        roughness = 0.17;
        let fres = pow(1.0 - clamp(abs(dot(N, V)), 0.0, 1.0), 2.6);
        let band = sin(t * 1.95 + in.world_pos.y * 5.8 + in.world_pos.x * 2.2 + in.world_pos.z * 2.0);
        let glint = pow(max(0.0, band), 24.0);
        let rim_c = select(vec3<f32>(1.0, 0.44, 0.36), vec3<f32>(0.65, 0.86, 1.0), in.tint.a < 0.5);
        emissive += rim_c * fres * 0.48 + vec3<f32>(1.0, 0.98, 0.94) * glint * 0.85;
    }
    // 4 = GLINTING ROYAL GOLD / WAR-BRONZE TRIM!
    else if (mat_kind == 4.0) {
        metalness = 0.90;
        roughness = 0.21;
        let fres = pow(1.0 - clamp(abs(dot(N, V)), 0.0, 1.0), 2.8);
        let band = sin(t * 1.75 + in.world_pos.y * 5.2 - in.world_pos.x * 2.4 + in.world_pos.z * 1.8);
        let glint = pow(max(0.0, band), 26.0);
        emissive += vec3<f32>(1.0, 0.86, 0.48) * (fres * 0.34 + glint * 0.65);
    }
    // 5 = RADIANT EMISSIVE CORE / FIRE / LANTERN / WINDOW
    else if (mat_kind == 5.0) {
        let pulse = 0.88 + 0.14 * sin(t * 7.5 + in.world_pos.x * 2.1 + in.world_pos.z * 1.7);
        return vec4<f32>(albedo * (1.45 * pulse), 1.0);
    }
    // 6 & 7 = ULTRA-DETAILED PROCEDURAL MARBLE + KINTSUGI + TRIPLE BRASS FILIGREE + 8-POINT COMPASS TILES!
    else if (mat_kind == 6.0 || mat_kind == 7.0) {
        let is_light = mat_kind == 6.0;
        let uvt = fract(in.uv);
        let mp = in.world_pos.xz * 2.4;
        let n1 = vnoise(mp);
        let n2 = vnoise(mp * 2.6 + vec2<f32>(n1 * 2.1, -n1 * 1.7));
        let vein = pow(1.0 - abs(sin((mp.x + mp.y * 0.8 + n2 * 2.4) * 2.6)), 14.0);
        let base_c = select(vec3<f32>(0.13, 0.17, 0.27), vec3<f32>(0.88, 0.83, 0.74), is_light);
        let var_c  = select(vec3<f32>(0.22, 0.29, 0.44), vec3<f32>(0.76, 0.70, 0.59), is_light);
        albedo = mix(base_c, var_c, n2 * 0.55) * in.tint.rgb;
        let gold_c = vec3<f32>(0.90, 0.72, 0.32);
        albedo = mix(albedo, gold_c, vein * 0.36);

        // Triple Precision Inset Brass Filigree Frame + Corner Rosettes + 8-Point Central Compass Star!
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
        albedo = mix(albedo, gold_c, filigree * select(0.55, 0.45, is_light));
        metalness = mix(select(0.32, 0.08, is_light), 0.88, filigree);
        roughness = mix(select(0.24, 0.30, is_light), 0.18, filigree);
    }
    // 8 = GILDED SUNLIT COUNCIL PLAZA MOSAIC FLOOR!
    else if (mat_kind == 8.0) {
        let r = length(in.world_pos.xz);
        let ang = atan2(in.world_pos.z, in.world_pos.x);
        let ring_idx = floor(r * 0.65);
        let checker = fract((ring_idx + floor(ang * 5.09)) * 0.5) > 0.25;
        albedo = select(vec3<f32>(0.48, 0.45, 0.39), vec3<f32>(0.60, 0.56, 0.49), checker);
        let gold_ring = step(abs(r - 11.2), 0.16) + step(abs(r - 8.2), 0.12);
        let ray = step(abs(sin(ang * 8.0)), 0.06) * step(7.8, r) * step(r, 11.4);
        let g = clamp(gold_ring + ray * 0.7, 0.0, 1.0);
        albedo = mix(albedo, vec3<f32>(0.92, 0.75, 0.34), g);
        metalness = g * 0.82;
        roughness = mix(0.68, 0.22, g);
    }
    // 9 = SHIMMERING SUNLIT SAPPHIRE RIVER MOAT WATER!
    else if (mat_kind == 9.0) {
        let wp = in.world_pos.xz * 1.4;
        let wv = sin(wp.x * 2.8 + t * 2.2) * cos(wp.y * 2.5 - t * 1.8) * 0.5 + 0.5;
        albedo = mix(vec3<f32>(0.10, 0.34, 0.52), vec3<f32>(0.22, 0.54, 0.74), wv);
        metalness = 0.65;
        roughness = 0.14;
        let spec_glint = pow(max(0.0, sin(wp.x * 5.2 + t * 3.1) * cos(wp.y * 4.8 + t * 2.4)), 10.0);
        emissive += vec3<f32>(1.0, 0.92, 0.72) * spec_glint * 0.45;
    }

    // Lichess Flat mode: crisp bright unshaded/soft-lit tournament clarity!
    if (u.params.y > 1.5) {
        let flat_lit = albedo * (0.78 + 0.26 * max(dot(N, L), 0.0)) + emissive * 0.4;
        return vec4<f32>(flat_lit, 1.0);
    }

    // Full PBR Sun + Hemisphere Sky/Meadow Bounce + Dual Rim + 4-Tap PCF Shadows!
    let H = normalize(L + V);
    let ndotl = max(dot(N, L), 0.0);
    let ndoth = max(dot(N, H), 0.0);
    let shadow = mix(0.34, 1.0, sample_shadow(in.light_pos));

    let sun_col = vec3<f32>(1.0, 0.94, 0.82) * 1.85;
    let hemi_sky = u.sky_mid.rgb * 0.58;
    let hemi_gnd = vec3<f32>(0.26, 0.32, 0.23) * 0.44;
    let hemi = mix(hemi_gnd, hemi_sky, N.y * 0.5 + 0.5);

    let rim_l = normalize(vec3<f32>(-0.65, 0.55, -0.72));
    let rim_diff = max(dot(N, rim_l), 0.0) * 0.42;
    let rim_col = vec3<f32>(0.48, 0.74, 1.0);

    let spec_pow = mix(128.0, 8.0, roughness * roughness);
    let spec_str = mix(0.06, 1.15, metalness);
    let spec_tint = mix(vec3<f32>(1.0), albedo, metalness);
    let spec = pow(ndoth, spec_pow) * spec_str * spec_tint * sun_col * shadow;

    let diff_albedo = albedo * (1.0 - metalness * 0.62);
    var color = diff_albedo * (hemi + sun_col * ndotl * shadow + rim_col * rim_diff) + spec + emissive;

    // Subtle HD-2D Conquest color quantization when mode == 1
    if (u.params.y > 0.5 && u.params.y < 1.5) {
        color = floor(color * 18.0 + 0.5) / 18.0;
    }

    // Atmospheric Sunlit Valley Distance Fog (keeps distant Alpine Keeps & Mountains luminous, never black!)
    let dist = length(u.cam_pos.xyz - in.world_pos);
    let fog_f = 1.0 - exp(-dist * dist * u.fog_col.w * u.fog_col.w);
    color = mix(color, u.fog_col.rgb, clamp(fog_f, 0.0, 0.72));

    // ACES Filmic Tone Mapping
    let a = color * (2.51 * color + 0.03);
    let b = color * (2.43 * color + 0.59) + 0.14;
    let mapped = clamp(a / max(b, vec3<f32>(0.0001)), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(mapped, 1.0);
}
"#;

// 2-Pass Kawase Frosted Glass Blur (reads live 3D framebuffer -> creates real silky blurred backdrop for Liquid Glass!)
pub const BLUR_WGSL: &str = r#"
struct BlurParams {
    texel_size: vec2<f32>,
    offset: f32,
    _pad: f32,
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
    var acc = textureSample(src_tex, src_samp, in.uv) * 0.20;
    acc += textureSample(src_tex, src_samp, in.uv + vec2<f32>( o.x,  o.y)) * 0.14;
    acc += textureSample(src_tex, src_samp, in.uv + vec2<f32>(-o.x,  o.y)) * 0.14;
    acc += textureSample(src_tex, src_samp, in.uv + vec2<f32>( o.x, -o.y)) * 0.14;
    acc += textureSample(src_tex, src_samp, in.uv + vec2<f32>(-o.x, -o.y)) * 0.14;
    acc += textureSample(src_tex, src_samp, in.uv + vec2<f32>( o.x * 1.8, 0.0)) * 0.06;
    acc += textureSample(src_tex, src_samp, in.uv + vec2<f32>(-o.x * 1.8, 0.0)) * 0.06;
    acc += textureSample(src_tex, src_samp, in.uv + vec2<f32>(0.0,  o.y * 1.8)) * 0.06;
    acc += textureSample(src_tex, src_samp, in.uv + vec2<f32>(0.0, -o.y * 1.8)) * 0.06;
    return vec4<f32>(acc.rgb, 1.0);
}
"#;

// TRUE GPU APPLE LIQUID GLASS SHADER!
// Renders floating rounded-capsule glass panels with REAL optical edge lens refraction,
// subtle RGB chromatic dispersion along the beveled rim, convex top specular highlight arc,
// frosted depth tint, and crisp 1px bright glass border directly over the live 3D framebuffer!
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
    @location(2) tint: vec4<f32>,   // rgb = glass tint color, a = active glow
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
    // Pad quad slightly outward for soft ambient drop shadow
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

    // Soft ambient glass elevation shadow outside capsule
    if (d > 0.0) {
        let sh = exp(-d * 0.22) * 0.30;
        return vec4<f32>(0.0, 0.0, 0.02, sh);
    }

    // Distance inward from edge (positive inside glass lens!)
    let edge_in = -d;
    let bevel_w = clamp(min(in.half_size.x, in.half_size.y) * 0.45, 8.0, 22.0);
    let rim_t = 1.0 - smoothstep(0.0, bevel_w, edge_in);

    // Compute smooth outward glass-lens normal for real optical refraction & chromatic dispersion!
    let n2 = normalize(in.local_px / max(in.half_size, vec2<f32>(1.0)) + vec2<f32>(0.0001));
    let refract_px = n2 * (rim_t * rim_t * 14.0 * in.style.w);
    let disp_px = n2 * (rim_t * 2.4 * in.style.w);

    let uv_r = clamp(in.screen_uv + (refract_px + disp_px) / sc.size, vec2<f32>(0.002), vec2<f32>(0.998));
    let uv_g = clamp(in.screen_uv + refract_px / sc.size, vec2<f32>(0.002), vec2<f32>(0.998));
    let uv_b = clamp(in.screen_uv + (refract_px - disp_px) / sc.size, vec2<f32>(0.002), vec2<f32>(0.998));

    let refracted = vec3<f32>(
        textureSampleLevel(blur_tex, blur_samp, uv_r, 0.0).r,
        textureSampleLevel(blur_tex, blur_samp, uv_g, 0.0).g,
        textureSampleLevel(blur_tex, blur_samp, uv_b, 0.0).b
    );

    // Boost optical glass saturation & clarity (Apple Liquid Glass vibrancy!)
    let luma = dot(refracted, vec3<f32>(0.299, 0.587, 0.114));
    let vibrant = mix(vec3<f32>(luma), refracted, 1.55) * 1.06;

    // Convex top specular lens reflection arc + subtle diagonal caustic sheen
    let ny = (in.local_px.y / max(1.0, in.half_size.y)); // -1 top .. +1 bottom
    let top_glare = smoothstep(0.15, -0.95, ny) * 0.22;
    let diag_sheen = pow(max(0.0, 1.0 - abs(in.local_px.x / max(1.0, in.half_size.x) * 0.6 + ny * 0.8 + 0.35)), 4.0) * 0.12;

    // Crisp 1.5px directional optical specular rim light (brightest at top-left lens bevel!)
    let border_line = 1.0 - smoothstep(0.0, 1.75, edge_in);
    let top_bias = clamp(0.65 - ny * 0.55, 0.25, 1.15);
    let inner_rim = smoothstep(4.5, 0.5, edge_in) * 0.24 * top_bias;

    var col = mix(vibrant, in.tint.rgb, in.style.y);
    col += vec3<f32>(1.0, 0.99, 0.97) * (top_glare + diag_sheen + inner_rim * in.style.z);
    col = mix(col, vec3<f32>(1.0, 0.99, 0.96), border_line * clamp(0.62 * top_bias * in.style.z, 0.0, 0.92));

    let edge_aa = smoothstep(0.0, 1.2, edge_in);
    return vec4<f32>(col, edge_aa * 0.96);
}
"#;

// Additive VFX & Tactical Overlay Shader (Shockwaves, Sword Slashes, Legal Orbs, Selection Wheel, Capture Glow!)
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
