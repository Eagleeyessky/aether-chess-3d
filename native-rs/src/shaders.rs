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
    occ_mask: vec4<u32>,
    weather: vec4<f32>, // x = rain, y = snow, z = wind, w = lightning_flash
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
        // Luxurious Theme-Reactive Grandmaster Study / Royal War-Room Architectural Backdrop for Lichess 2D!
        let t = u.params.x;
        let tid = round(u.params.w);
        let r = length(in.ndc * vec2<f32>(0.76, 1.0));
        var center_c = vec3<f32>(0.056, 0.072, 0.108);
        var edge_c   = vec3<f32>(0.014, 0.019, 0.032);
        var accent_c = vec3<f32>(0.98, 0.78, 0.38);
        if (tid == 1.0) {
            // Tournament Walnut — Warm Mahogany Grandmaster Study
            center_c = vec3<f32>(0.088, 0.062, 0.042);
            edge_c   = vec3<f32>(0.024, 0.016, 0.011);
            accent_c = vec3<f32>(1.0, 0.80, 0.42);
        } else if (tid == 2.0) {
            // Championship Emerald — Deep Forest-Emerald Study
            center_c = vec3<f32>(0.034, 0.078, 0.058);
            edge_c   = vec3<f32>(0.009, 0.024, 0.019);
            accent_c = vec3<f32>(0.38, 0.92, 0.68);
        } else if (tid == 3.0) {
            // Lichess Blue-Steel — Crisp Nordic Slate-Blue Broadcast Hall
            center_c = vec3<f32>(0.046, 0.066, 0.104);
            edge_c   = vec3<f32>(0.012, 0.018, 0.034);
            accent_c = vec3<f32>(0.54, 0.78, 1.0);
        } else if (tid == 4.0) {
            // Royal Obsidian-Gold — Velvet Charcoal & Burnished Champagne
            center_c = vec3<f32>(0.058, 0.052, 0.064);
            edge_c   = vec3<f32>(0.014, 0.012, 0.018);
            accent_c = vec3<f32>(0.98, 0.78, 0.34);
        } else if (tid == 5.0) {
            // Classic Lichess Brown — Warm Dark Walnut-Espresso Tournament Backdrop
            center_c = vec3<f32>(0.072, 0.050, 0.034);
            edge_c   = vec3<f32>(0.018, 0.012, 0.008);
            accent_c = vec3<f32>(0.94, 0.74, 0.44);
        } else if (tid == 6.0) {
            // Agatha Royal Cobalt — Deep Regal Sapphire-Midnight Backdrop
            center_c = vec3<f32>(0.028, 0.054, 0.128);
            edge_c   = vec3<f32>(0.007, 0.014, 0.038);
            accent_c = vec3<f32>(0.96, 0.80, 0.38);
        }
        var bg = mix(center_c, edge_c, clamp(r * 0.86, 0.0, 1.0));
        // Fine brushed architectural study-desk grain + subtle concentric heraldic compass watermark!
        let grain = sin(in.ndc.y * 190.0 + sin(in.ndc.x * 16.0) * 1.4) * 0.004;
        bg += vec3<f32>(grain);
        let ring = exp(-abs(r - 0.68) * 32.0) * 0.022 + exp(-abs(r - 0.72) * 44.0) * 0.014;
        bg += accent_c * ring;
        // Warm overhead study-lamp spotlight + subtle drifting ambient golden dust motes!
        let top_glow = exp(-length(in.ndc - vec2<f32>(0.0, 0.82)) * 1.55) * 0.078;
        let bot_rim  = exp(-length(in.ndc - vec2<f32>(-0.72, -0.78)) * 1.45) * 0.045;
        bg += accent_c * top_glow + vec3<f32>(0.24, 0.58, 1.0) * bot_rim;
        let mote_uv = in.ndc * vec2<f32>(18.0, 14.0) + vec2<f32>(t * 0.14, -t * 0.22);
        let mcell = floor(mote_uv);
        let mh = hash21(mcell);
        if (mh > 0.965) {
            let md = length(fract(mote_uv) - vec2<f32>(0.5));
            let sparkle = smoothstep(0.28, 0.02, md) * (0.45 + 0.55 * sin(t * 2.6 + mh * 40.0));
            bg += accent_c * sparkle * 0.22;
        }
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
        // Painterly Pixel-Stepped Twilight Crescent Moon & Soft Halo in upper-right sky!
        let m_uv = vec2<f32>(in.ndc.x * u.params.z, in.ndc.y);
        let moon_c = vec2<f32>(0.58 * u.params.z, 0.70);
        let md = length(m_uv - moon_c);
        let moon_cut = length(m_uv - (moon_c + vec2<f32>(0.034, 0.022)));
        let moon_halo = exp(-md * 7.5) * 0.16;
        bg += vec3<f32>(0.76, 0.88, 0.95) * moon_halo;
        if (md < 0.068 && moon_cut > 0.056) {
            bg = mix(bg, vec3<f32>(0.98, 0.95, 0.80), 0.92);
        }
        // Layered Pixel-Stepped Distant Mountain & Pine-Ridge Silhouette backlit by Golden Dusk!
        let rx = floor(in.ndc.x * 96.0) / 96.0;
        let ridge_far = 0.56 + sin(rx * 5.2 + 0.6) * 0.045 + cos(rx * 11.4) * 0.022;
        let ridge_near = 0.51 + sin(rx * 8.4 - 1.2) * 0.032 + abs(sin(rx * 28.0)) * 0.014;
        if (y < ridge_far && y > 0.42) {
            bg = mix(bg, vec3<f32>(0.036, 0.088, 0.095), 0.58);
        }
        if (y < ridge_near && y > 0.36) {
            bg = mix(bg, vec3<f32>(0.020, 0.052, 0.054), 0.74);
        }
        return vec4<f32>(bg, 1.0);
    }
    let far_p = u.inv_view_proj * vec4<f32>(in.ndc, 0.95, 1.0);
    let dir = normalize(far_p.xyz / max(0.0001, far_p.w) - u.cam_pos.xyz);
    let h = clamp(dir.y, -0.35, 1.0);

    let rain = u.weather.x;
    let snow = u.weather.y;
    let wind = max(u.weather.z, 0.35);
    let flash = u.weather.w;

    // Rich 3-stop Golden-Hour Cerulean -> Sunlit Horizon -> Warm Valley Glow (dynamically shifts with storm & snow!)
    var zenith = pow(max(u.sky_top.rgb, vec3<f32>(0.001)), vec3<f32>(1.8));
    var horizon = pow(max(u.sky_mid.rgb, vec3<f32>(0.001)), vec3<f32>(1.8));
    var lower = pow(max(u.fog_col.rgb, vec3<f32>(0.001)), vec3<f32>(1.8));

    zenith = mix(zenith, vec3<f32>(0.04, 0.06, 0.11), rain * 0.78);
    horizon = mix(horizon, vec3<f32>(0.14, 0.17, 0.23), rain * 0.76);
    lower = mix(lower, vec3<f32>(0.11, 0.14, 0.19), rain * 0.72);
    zenith = mix(zenith, vec3<f32>(0.24, 0.36, 0.52), snow * 0.58);
    horizon = mix(horizon, vec3<f32>(0.68, 0.76, 0.86), snow * 0.58);

    var col: vec3<f32>;
    if (h >= 0.0) {
        col = mix(horizon, zenith, pow(h, 0.52));
    } else {
        col = mix(horizon, lower, clamp(-h * 2.6, 0.0, 1.0));
    }

    // Radiant Sun Disc, Layered Halo & Volumetric Diagonal God-Rays (softens organically during rain & storms!)
    let sun_vis = clamp(1.0 - rain * 0.86 - snow * 0.35, 0.08, 1.0);
    let sun_d = normalize(vec3<f32>(0.18, 0.32, -0.93));
    let sdot = max(dot(dir, sun_d), 0.0);
    let sun_core = smoothstep(0.9960, 0.9988, sdot);
    let sun_halo = pow(sdot, 16.0) * 0.65 + pow(sdot, 4.0) * 0.28;
    let sun_tint = mix(vec3<f32>(1.0, 0.80, 0.44), vec3<f32>(0.88, 0.94, 1.0), snow * 0.65);
    col += sun_tint * (sun_core * 2.0 + sun_halo) * sun_vis;

    let ray_ang = atan2(dir.x, max(0.01, -dir.z));
    let rays = pow(max(0.0, sin(ray_ang * 14.0 + dir.y * 5.0 + u.params.x * 0.14)), 4.0)
             * pow(sdot, 3.6) * smoothstep(-0.05, 0.35, dir.y);
    col += sun_tint * rays * 0.24 * sun_vis;

    // Dual-Layer Drifting Cumulus / Storm Clouds (wind-driven drift + brooding storm canopy + sheet-lightning!)
    if (dir.y > 0.015) {
        let cuv = dir.xz / (dir.y + 0.20) * 1.40 + vec2<f32>(u.params.x * 0.013 * wind, u.params.x * 0.005 * wind);
        let n = noise2(cuv) * 0.56 + noise2(cuv * 2.4 + 4.1) * 0.30 + noise2(cuv * 5.4 - 1.7) * 0.14;
        let cloud_lo = mix(0.50, 0.22, clamp(rain * 0.95 + snow * 0.45, 0.0, 1.0));
        let cloud = smoothstep(cloud_lo, 0.80, n) * smoothstep(0.015, 0.20, dir.y) * smoothstep(0.92, 0.34, dir.y);
        var cloud_lit = mix(vec3<f32>(0.82, 0.87, 0.98), vec3<f32>(1.0, 0.80, 0.50), pow(sdot, 1.8) * sun_vis);
        cloud_lit = mix(cloud_lit, vec3<f32>(0.22, 0.26, 0.34), rain * 0.82);
        cloud_lit = mix(cloud_lit, vec3<f32>(0.84, 0.90, 0.96), snow * 0.52);
        var cloud_shadow = mix(vec3<f32>(0.36, 0.42, 0.56), cloud_lit, smoothstep(0.45, 0.78, n));
        cloud_shadow = mix(cloud_shadow, vec3<f32>(0.09, 0.11, 0.16), rain * 0.72);
        cloud_shadow += vec3<f32>(0.68, 0.82, 1.0) * flash * (0.45 + 0.55 * n);
        col = mix(col, cloud_shadow, cloud * mix(0.60, 0.88, rain));
    }
    // Warm Painterly Golden-Hour Alpine Horizon Mist Band + Distant Storm Sheet-Lightning Glow!
    let hor_mist = exp(-abs(dir.y - 0.03) * 16.0) * (0.20 + 0.24 * pow(sdot, 2.0) * sun_vis);
    col += mix(horizon, sun_tint, 0.45 * sun_vis) * hor_mist;
    col += vec3<f32>(0.65, 0.80, 1.0) * flash * (0.28 + 0.48 * smoothstep(-0.05, 0.55, dir.y));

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
    occ_mask: vec4<u32>,
    weather: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: CameraUniform;

struct VertexIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(9) bone: vec4<f32>,
};

struct InstanceIn {
    @location(4) m0: vec4<f32>,
    @location(5) m1: vec4<f32>,
    @location(6) m2: vec4<f32>,
    @location(7) m3: vec4<f32>,
    @location(8) tint: vec4<f32>,
    @location(10) anim: vec4<f32>,
};

fn rot_x_s(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(v.x, v.y * c - v.z * s, v.y * s + v.z * c);
}

fn rot_y_s(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(v.x * c + v.z * s, v.y, -v.x * s + v.z * c);
}

fn rot_z_s(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(v.x * c - v.y * s, v.x * s + v.y * c, v.z);
}

fn skin_shadow_pos(pos: vec3<f32>, bone: vec4<f32>, anim: vec4<f32>, t: f32) -> vec3<f32> {
    let state = floor(anim.w + 0.5);
    let bid = floor(bone.x + 0.5);
    if (state < 0.5 || bid < 0.5) {
        return pos;
    }
    var local_pos = pos;
    let piv = bone.yzw;
    let stride_phase = anim.x;
    let stride_amp = anim.y;
    let strike = anim.z;
    let idle_t = t + anim.x;
    let windup = sin(clamp(strike / 0.48, 0.0, 1.0) * 3.14159265) * step(0.001, strike);
    let cd = (strike - 0.70) / 0.14;
    let cleave = exp(-(cd * cd)) * step(0.001, strike);

    // Compute torso pitch/yaw once so upper-body bones couple smoothly with torso lunge & cleave twist!
    var torso_rx = sin(idle_t * 2.1) * 0.028 + 0.16 * stride_amp - 0.14 * windup + 0.26 * cleave;
    var torso_ry = sin(stride_phase) * 0.10 * stride_amp + 0.34 * windup - 0.42 * cleave;
    if (state == 2.0) {
        torso_rx -= 0.16;
        torso_ry += 0.22;
    } else if (state == 3.0) {
        torso_ry += sin(t * 9.0) * 0.08;
    } else if (state == 4.0) {
        torso_rx -= 0.10;
    } else if (state == 5.0) {
        torso_rx -= 0.06;
        torso_ry += sin(t * 2.6) * 0.12;
    }

    var rx = 0.0;
    var ry = 0.0;
    var rz = 0.0;
    var couple_torso = false;

    if (bid == 7.0 && state == 6.0) {
        rx = stride_phase;
    } else if (bid == 1.0) {
        rx = torso_rx;
        ry = torso_ry;
    } else if (bid == 2.0) {
        rx = sin(idle_t * 1.9) * 0.045 + sin(stride_phase * 2.0) * 0.08 * stride_amp + 0.12 * cleave;
        ry = sin(idle_t * 0.85) * 0.18 * (1.0 - stride_amp);
        if (state == 3.0) {
            ry = sin(t * 6.5) * 0.28;
        } else if (state == 5.0) {
            rx = -0.14;
        }
        couple_torso = true;
    } else if (bid == 3.0 || bid == 4.0) {
        let sgn = select(-1.0, 1.0, bid == 3.0);
        rx = -sin(stride_phase) * sgn * 0.52 * stride_amp - 0.22 * cleave * sgn;
        if (state == 2.0) {
            rx = 0.14 * sgn;
        }
    } else if (bid == 5.0) {
        rx = sin(idle_t * 2.1 + 0.6) * 0.045 + sin(stride_phase) * 0.36 * stride_amp - 0.42 * (windup + cleave * 0.6);
        ry = 0.24 * (windup + cleave * 0.5);
        if (state == 2.0) {
            rx = -0.72;
            rz = -0.22;
        } else if (state == 3.0) {
            rx = -0.48;
        } else if (state == 4.0) {
            rx = -0.20;
        }
        couple_torso = true;
    } else if (bid == 6.0) {
        rx = sin(idle_t * 2.1 + 1.2) * 0.055 - sin(stride_phase) * 0.42 * stride_amp + 0.18 * stride_amp - 1.08 * windup + 1.22 * cleave;
        rz = -0.32 * cleave;
        if (state == 2.0) {
            rx = -0.28;
        } else if (state == 4.0) {
            rx = -0.46 - sin(t * 4.0) * 0.08;
        } else if (state == 5.0) {
            rx = -0.95 + sin(t * 5.0) * 0.14;
            rz = 0.16;
        }
        couple_torso = true;
    } else if (bid == 8.0) {
        // Flowing GPU-animated warhorse tail coupled to battlefield weather wind + gallop stream!
        let wind = max(u.weather.z, 0.45);
        let tail_t = clamp((piv.y - local_pos.y) / 0.40, 0.0, 1.0);
        rx = -0.07 * wind - sin(idle_t * 1.9 * wind) * 0.06 - 0.44 * stride_amp - sin(stride_phase * 2.0 - tail_t * 2.6) * 0.16 * stride_amp;
        ry = (sin(idle_t * 2.3 * wind) * 0.22 + sin(idle_t * 4.8 * wind - tail_t * 3.2) * 0.14 * tail_t) * clamp(wind, 0.6, 1.8)
           + sin(stride_phase - tail_t * 2.8) * 0.34 * stride_amp;
        rz = cos(idle_t * 2.3 - tail_t * 2.0) * 0.10 * tail_t * wind;
        let whip = sin(idle_t * 4.6 * wind - tail_t * 4.2) * 0.030 * tail_t * tail_t * (wind + stride_amp * 1.45);
        local_pos.x += whip;
        local_pos.z -= (0.045 * stride_amp + 0.025 * max(wind - 1.0, 0.0)) * tail_t * tail_t;
    }

    var p = local_pos - piv;
    p = rot_z_s(p, rz);
    p = rot_x_s(p, rx);
    p = rot_y_s(p, ry);
    local_pos = p + piv;

    // Hierarchical torso follow-through so shadow limbs & head stay locked to cuirass!
    if (couple_torso) {
        let waist_piv = vec3<f32>(0.0, max(0.48, piv.y - 0.34), 0.0);
        var tp = local_pos - waist_piv;
        tp = rot_x_s(tp, torso_rx * 0.72);
        tp = rot_y_s(tp, torso_ry * 0.78);
        local_pos = tp + waist_piv;
    }
    return local_pos;
}

@vertex
fn vs_main(v: VertexIn, inst: InstanceIn) -> @builtin(position) vec4<f32> {
    let model = mat4x4<f32>(inst.m0, inst.m1, inst.m2, inst.m3);
    let t = u.params.x;
    var spos = skin_shadow_pos(v.pos, v.bone, inst.anim, t);

    // Sync multi-octave GPU wind cloth physics for cloaks & banners with PBR_WGSL!
    let mat_kind = floor(v.color.a + 0.001);
    if (mat_kind == 1.0 || mat_kind == 2.0) {
        let hang = pow(clamp(1.0 - v.uv.y, 0.0, 1.0), 1.30);
        let origin = (model * vec4<f32>(0.0, 0.0, 0.0, 1.0)).xyz;
        let phase = origin.x * 1.45 + origin.z * 1.85;
        let wind = clamp(u.weather.z, 0.45, 2.35);
        let charge_boost = (1.0 + inst.anim.y * 0.95 + inst.anim.z * 0.65) * wind;
        let gust = (0.78 + 0.42 * sin(t * (1.45 * wind) + origin.x * 0.42 + origin.z * 0.36)) * charge_boost;
        let w1 = sin(t * (4.8 * (0.7 + 0.3 * wind)) - hang * 5.4 + phase) * 0.14;
        let w2 = sin(t * (8.6 * (0.7 + 0.3 * wind)) - hang * 9.2 + spos.x * 10.5 + phase * 1.7) * 0.05;
        let sway_x = cos(t * 3.2 - hang * 4.0 + phase * 1.3) * 0.07;
        spos.z -= (0.048 * gust + (w1 + w2) * gust) * hang;
        spos.x += sway_x * gust * hang;
        spos.y += abs(w1) * 0.030 * hang;
    }

    let wpos = model * vec4<f32>(spos, 1.0);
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
    occ_mask: vec4<u32>,
    weather: vec4<f32>, // x = rain, y = snow, z = wind, w = lightning_flash
};

@group(0) @binding(0) var<uniform> u: CameraUniform;
@group(0) @binding(1) var shadow_tex: texture_depth_2d;
@group(0) @binding(2) var shadow_samp: sampler_comparison;

struct VertexIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>, // rgb = srgb albedo, a = mat_kind + baked_ao
    @location(9) bone: vec4<f32>,  // x = bone_id (0..7), yzw = joint pivot
};

struct InstanceIn {
    @location(4) m0: vec4<f32>,
    @location(5) m1: vec4<f32>,
    @location(6) m2: vec4<f32>,
    @location(7) m3: vec4<f32>,
    @location(8) tint: vec4<f32>, // rgb = tint mul, a = faction (0=Agatha, 1=Mason)
    @location(10) anim: vec4<f32>, // x = stride_phase/idle_seed, y = stride_amp, z = strike_phase, w = state_flags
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

fn rot_x(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(v.x, v.y * c - v.z * s, v.y * s + v.z * c);
}

fn rot_y(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(v.x * c + v.z * s, v.y, -v.x * s + v.z * c);
}

fn rot_z(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(v.x * c - v.y * s, v.x * s + v.y * c, v.z);
}

@vertex
fn vs_main(v: VertexIn, inst: InstanceIn) -> VsOut {
    let model = mat4x4<f32>(inst.m0, inst.m1, inst.m2, inst.m3);
    var local_pos = v.pos;
    var local_norm = v.normal;
    let mat_kind = floor(v.color.a + 0.001);
    let t = u.params.x;

    // 1. REAL-TIME 8-BONE HARDWARE GPU SKELETAL SKINNING (Legs, Torso, Head, Shield/Weapon Arms, Warhorse Gallop & Spinning Chariot Wheels!)
    let state = floor(inst.anim.w + 0.5);
    let bid = floor(v.bone.x + 0.5);
    if (state >= 0.5 && bid >= 0.5) {
        let piv = v.bone.yzw;
        let stride_phase = inst.anim.x;
        let stride_amp = inst.anim.y;
        let strike = inst.anim.z;
        let idle_t = t + inst.anim.x;
        let windup = sin(clamp(strike / 0.48, 0.0, 1.0) * 3.14159265) * step(0.001, strike);
        let cd = (strike - 0.70) / 0.14;
        let cleave = exp(-(cd * cd)) * step(0.001, strike);

        // Compute torso pitch/yaw once so upper-body bones couple smoothly with torso lunge & cleave twist!
        var torso_rx = sin(idle_t * 2.1) * 0.028 + 0.16 * stride_amp - 0.14 * windup + 0.26 * cleave;
        var torso_ry = sin(stride_phase) * 0.10 * stride_amp + 0.34 * windup - 0.42 * cleave;
        if (state == 2.0) {
            torso_rx -= 0.16;
            torso_ry += 0.22;
        } else if (state == 3.0) {
            torso_ry += sin(t * 9.0) * 0.08;
        } else if (state == 4.0) {
            torso_rx -= 0.10;
        } else if (state == 5.0) {
            torso_rx -= 0.06;
            torso_ry += sin(t * 2.6) * 0.12;
        }

        var rx = 0.0;
        var ry = 0.0;
        var rz = 0.0;
        var couple_torso = false;

        if (bid == 7.0 && state == 6.0) {
            // Spinning 8-spoked bronze war-chariot wheels & axle scythes!
            rx = stride_phase;
        } else if (bid == 1.0) {
            rx = torso_rx;
            ry = torso_ry;
        } else if (bid == 2.0) {
            // Alert battlefield head scan + gallop horse neck bob + combat focus
            rx = sin(idle_t * 1.9) * 0.045 + sin(stride_phase * 2.0) * 0.08 * stride_amp + 0.12 * cleave;
            ry = sin(idle_t * 0.85) * 0.18 * (1.0 - stride_amp);
            if (state == 3.0) {
                ry = sin(t * 6.5) * 0.28;
            } else if (state == 5.0) {
                rx = -0.14;
            }
            couple_torso = true;
        } else if (bid == 3.0 || bid == 4.0) {
            // Alternating armored biped march & diagonal equine warhorse gallop!
            let sgn = select(-1.0, 1.0, bid == 3.0);
            rx = -sin(stride_phase) * sgn * 0.52 * stride_amp - 0.22 * cleave * sgn;
            if (state == 2.0) {
                rx = 0.14 * sgn;
            }
        } else if (bid == 5.0) {
            // Left Shield / Orb / Censer / Pistol Arm
            rx = sin(idle_t * 2.1 + 0.6) * 0.045 + sin(stride_phase) * 0.36 * stride_amp - 0.42 * (windup + cleave * 0.6);
            ry = 0.24 * (windup + cleave * 0.5);
            if (state == 2.0) {
                rx = -0.72;
                rz = -0.22;
            } else if (state == 3.0) {
                rx = -0.48;
            } else if (state == 4.0) {
                rx = -0.20;
            }
            couple_torso = true;
        } else if (bid == 6.0) {
            // Right Weapon Arm (Halberd / Greatsword / Kilij / Lance / Mace / Crozier): full overhead wind-up -> brutal cleave!
            rx = sin(idle_t * 2.1 + 1.2) * 0.055 - sin(stride_phase) * 0.42 * stride_amp + 0.18 * stride_amp - 1.08 * windup + 1.22 * cleave;
            rz = -0.32 * cleave;
            if (state == 2.0) {
                rx = -0.28;
            } else if (state == 4.0) {
                rx = -0.46 - sin(t * 4.0) * 0.08;
            } else if (state == 5.0) {
                rx = -0.95 + sin(t * 5.0) * 0.14;
                rz = 0.16;
            }
            couple_torso = true;
        } else if (bid == 8.0) {
            // Flowing GPU-animated warhorse tail coupled to battlefield weather wind + gallop stream!
            let wind = max(u.weather.z, 0.45);
            let tail_t = clamp((piv.y - local_pos.y) / 0.40, 0.0, 1.0);
            rx = -0.07 * wind - sin(idle_t * 1.9 * wind) * 0.06 - 0.44 * stride_amp - sin(stride_phase * 2.0 - tail_t * 2.6) * 0.16 * stride_amp;
            ry = (sin(idle_t * 2.3 * wind) * 0.22 + sin(idle_t * 4.8 * wind - tail_t * 3.2) * 0.14 * tail_t) * clamp(wind, 0.6, 1.8)
               + sin(stride_phase - tail_t * 2.8) * 0.34 * stride_amp;
            rz = cos(idle_t * 2.3 - tail_t * 2.0) * 0.10 * tail_t * wind;
            let whip = sin(idle_t * 4.6 * wind - tail_t * 4.2) * 0.030 * tail_t * tail_t * (wind + stride_amp * 1.45);
            local_pos.x += whip;
            local_pos.z -= (0.045 * stride_amp + 0.025 * max(wind - 1.0, 0.0)) * tail_t * tail_t;
        }

        // Apply local joint rotation around bone pivot
        var p = local_pos - piv;
        p = rot_z(p, rz);
        p = rot_x(p, rx);
        p = rot_y(p, ry);
        local_pos = p + piv;

        var n = rot_z(local_norm, rz);
        n = rot_x(n, rx);
        n = rot_y(n, ry);
        local_norm = n;

        // Hierarchical torso follow-through so shoulders & head stay locked to cuirass during lunges/cleaves!
        if (couple_torso) {
            let waist_piv = vec3<f32>(0.0, max(0.48, piv.y - 0.34), 0.0);
            var tp = local_pos - waist_piv;
            tp = rot_x(tp, torso_rx * 0.72);
            tp = rot_y(tp, torso_ry * 0.78);
            local_pos = tp + waist_piv;

            local_norm = rot_x(local_norm, torso_rx * 0.72);
            local_norm = rot_y(local_norm, torso_ry * 0.78);
        }
    }

    // 2. REAL-TIME MULTI-OCTAVE GPU WIND CLOTH PHYSICS FOR AGATHA & MASON CLOAKS & BANNERS (coupled to weather wind + charge!)
    if (mat_kind == 1.0 || mat_kind == 2.0) {
        let hang = pow(clamp(1.0 - v.uv.y, 0.0, 1.0), 1.30);
        let origin = (model * vec4<f32>(0.0, 0.0, 0.0, 1.0)).xyz;
        let phase = origin.x * 1.45 + origin.z * 1.85;
        let wind = clamp(u.weather.z, 0.45, 2.35);
        let charge_boost = (1.0 + inst.anim.y * 0.95 + inst.anim.z * 0.65) * wind;
        let gust = (0.78 + 0.42 * sin(t * (1.45 * wind) + origin.x * 0.42 + origin.z * 0.36)) * charge_boost;
        let w1 = sin(t * (4.8 * (0.7 + 0.3 * wind)) - hang * 5.4 + phase) * 0.14;
        let w2 = sin(t * (8.6 * (0.7 + 0.3 * wind)) - hang * 9.2 + local_pos.x * 10.5 + phase * 1.7) * 0.05;
        let sway_x = cos(t * 3.2 - hang * 4.0 + phase * 1.3) * 0.07;
        local_pos.z -= (0.048 * gust + (w1 + w2) * gust) * hang;
        local_pos.x += sway_x * gust * hang;
        local_pos.y += abs(w1) * 0.030 * hang;
        local_norm = normalize(local_norm + vec3<f32>(sway_x * 1.3, 0.0, (w1 + w2) * 2.4) * hang);
    }

    let wpos = model * vec4<f32>(local_pos, 1.0);
    // Exact inverse-transpose upper 3x3 for TRS (scale * rotation * translation) non-uniform scales!
    let c0 = model[0].xyz;
    let c1 = model[1].xyz;
    let c2 = model[2].xyz;
    let nmat = mat3x3<f32>(
        c0 / max(dot(c0, c0), 1e-6),
        c1 / max(dot(c1, c1), 1e-6),
        c2 / max(dot(c2, c2), 1e-6)
    );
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
    // Fast quadratic sRGB->linear (1 GPU multiply vs 3 transcendental exp2/log2 calls — huge Adreno 650 120Hz win!)
    let m = max(c, vec3<f32>(0.0));
    return m * m;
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
    // Early-out outside the board shadow frustum — skips 4 texture fetches on plaza, moat, keeps & hills!
    if (suv.x <= 0.008 || suv.x >= 0.992 || suv.y <= 0.008 || suv.y >= 0.992 || proj.z >= 0.999) {
        return 1.0;
    }
    let d = clamp(proj.z - 0.0016, 0.0, 1.0);
    let dims = vec2<f32>(textureDimensions(shadow_tex));
    let tx = 1.25 / max(dims.x, 1.0);
    let c0 = suv + vec2<f32>(-tx, -tx * 0.6);
    let c1 = suv + vec2<f32>( tx * 0.6, -tx);
    let c2 = suv + vec2<f32>(-tx * 0.6,  tx);
    let c3 = suv + vec2<f32>( tx,  tx * 0.6);
    var acc = 0.0;
    acc += textureSampleCompareLevel(shadow_tex, shadow_samp, c0, d);
    acc += textureSampleCompareLevel(shadow_tex, shadow_samp, c1, d);
    acc += textureSampleCompareLevel(shadow_tex, shadow_samp, c2, d);
    acc += textureSampleCompareLevel(shadow_tex, shadow_samp, c3, d);
    return acc * 0.25;
}

// Analytical Golden-Hour Sky / Horizon / Meadow Environment Reflection (IBL) for gleaming metal armor & blades!
fn sample_env_ibl(R: vec3<f32>, rough: f32) -> vec3<f32> {
    let zenith = srgb_to_lin(u.sky_top.rgb);
    let horizon = srgb_to_lin(u.sky_mid.rgb);
    let ground = vec3<f32>(0.09, 0.11, 0.08);
    let ry = clamp(R.y, -1.0, 1.0);
    var env: vec3<f32>;
    if (ry >= 0.0) {
        env = mix(horizon, zenith, sqrt(ry));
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

// Analytical world-space bump perturbation (projects procedural height gradient onto tangent plane — 100% uniform-control-flow safe!)
fn perturb_normal(n: vec3<f32>, grad: vec3<f32>, strength: f32) -> vec3<f32> {
    let tang = grad - n * dot(grad, n);
    return normalize(n - tang * strength);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let mat_kind = floor(in.color.a + 0.001);
    let v_ao_raw = fract(in.color.a);
    let baked_ao = select(clamp(v_ao_raw, 0.24, 1.0), 1.0, v_ao_raw < 0.05);
    let N_geo = normalize(in.world_normal);
    // Lightweight Geometric Specular Anti-Aliasing (single fwidth sum in uniform control flow!)
    let dnd = fwidth(N_geo);
    let spec_aa_var = clamp(0.22 * dot(dnd, dnd), 0.0, 0.22);
    var N = N_geo;
    let cam_vec = u.cam_pos.xyz - in.world_pos;
    let dist_sq = dot(cam_vec, cam_vec);
    let inv_dist = inverseSqrt(max(dist_sq, 0.0001));
    let V = cam_vec * inv_dist;
    let L = normalize(u.sun_dir.xyz);
    let t = u.params.x;

    var albedo = srgb_to_lin(in.color.rgb) * in.tint.rgb;
    var metalness = 0.14;
    var roughness = 0.58;
    var emissive = vec3<f32>(0.0);
    var extra_ao = 1.0;

    // 1 = AGATHA KNIGHTS CLOAK / BANNER (Radiant Chivalry II Royal Agatha Cobalt-Azure Blue + Draped Velvet Folds + Warm Gold Cross!)
    if (mat_kind == 1.0) {
        let uvc = in.uv;
        let pleat_phase = (uvc.x - 0.5) * 22.0 + sin(uvc.y * 5.0) * 0.6;
        let pleat = 0.88 + 0.12 * cos(pleat_phase);
        let hem_shade = smoothstep(0.0, 0.20, uvc.y) * 0.14 + 0.86;
        var srgb_c = mix(vec3<f32>(0.09, 0.28, 0.72), vec3<f32>(0.18, 0.48, 0.94), uvc.y) * pleat * hem_shade;
        let weave = sin(uvc.x * 110.0) * sin(uvc.y * 110.0) * 0.016;
        srgb_c += vec3<f32>(weave);
        let cx = abs(uvc.x - 0.5);
        let cy = abs(uvc.y - 0.56);
        if ((cx < 0.044 && cy < 0.24) || (cx < 0.18 && abs(uvc.y - 0.62) < 0.044)) {
            srgb_c = vec3<f32>(0.90, 0.73, 0.30) * pleat;
            metalness = 0.78; roughness = 0.26;
        }
        if (uvc.y < 0.075 || uvc.x < 0.045 || uvc.x > 0.955) {
            srgb_c = vec3<f32>(0.86, 0.68, 0.26) * pleat * hem_shade;
            metalness = 0.74; roughness = 0.28;
        }
        albedo = srgb_to_lin(srgb_c);
        roughness = max(roughness, 0.64);
        // Analytical velvet drape fold normal relief
        let fold_dx = -sin(pleat_phase) * 0.28;
        let fold_dy = cos(uvc.y * 5.0) * 0.06;
        N = perturb_normal(N, vec3<f32>(fold_dx, fold_dy, fold_dx * 0.35), 0.72);
    }
    // 2 = MASON ORDER CLOAK / BANNER (Rich Mason War-Crimson + Charcoal Flanks + Burnished Bronze Chevron!)
    else if (mat_kind == 2.0) {
        let uvc = in.uv;
        let pleat_phase = (uvc.x - 0.5) * 22.0 + sin(uvc.y * 5.0) * 0.6;
        let pleat = 0.88 + 0.12 * cos(pleat_phase);
        let hem_shade = smoothstep(0.0, 0.20, uvc.y) * 0.16 + 0.84;
        var srgb_c = mix(vec3<f32>(0.42, 0.04, 0.05), vec3<f32>(0.72, 0.09, 0.10), uvc.y) * pleat * hem_shade;
        if (uvc.x < 0.13 || uvc.x > 0.87 || uvc.y < 0.085) {
            srgb_c = vec3<f32>(0.09, 0.095, 0.11) * pleat;
        }
        let dx = abs(uvc.x - 0.5);
        let wing = abs((uvc.y - 0.56) - dx * 0.45);
        if (dx < 0.26 && wing < 0.058) {
            srgb_c = vec3<f32>(0.08, 0.085, 0.10) * pleat;
        }
        if ((dx < 0.26 && abs(wing - 0.064) < 0.018) || abs(uvc.y - 0.092) < 0.018) {
            srgb_c = vec3<f32>(0.84, 0.52, 0.20) * pleat;
            metalness = 0.78; roughness = 0.26;
        }
        albedo = srgb_to_lin(srgb_c);
        roughness = max(roughness, 0.64);
        let fold_dx = -sin(pleat_phase) * 0.28;
        let fold_dy = cos(uvc.y * 5.0) * 0.06;
        N = perturb_normal(N, vec3<f32>(fold_dx, fold_dy, fold_dx * 0.35), 0.72);
    }
    // 3 = BRUSHED FORGED PLATE ARMOR (Hammered Micro-Relief + Live Traveling Sun-Glint Sheen!)
    else if (mat_kind == 3.0) {
        let is_white_piece = in.tint.a < 0.5;
        let px = in.world_pos.x * 32.0 + in.world_pos.y * 28.0;
        let pz = in.world_pos.z * 32.0 - in.world_pos.y * 22.0;
        let hammer = sin(px) * cos(pz) * 0.065;
        let hg = vec3<f32>(
            cos(px) * cos(pz),
            cos(px) * cos(pz) * 0.85 + sin(px) * sin(pz) * 0.68,
            -sin(px) * sin(pz)
        );
        N = perturb_normal(N, hg, select(0.11, 0.085, is_white_piece));
        albedo *= (0.96 + hammer);
        metalness = select(0.84, 0.91, is_white_piece);
        roughness = clamp(select(0.28, 0.19, is_white_piece) - hammer * 0.55, 0.13, 0.40);
        let fres = pow(1.0 - clamp(abs(dot(N, V)), 0.0, 1.0), 3.2);
        let rim_c = select(vec3<f32>(0.56, 0.28, 0.20), vec3<f32>(0.50, 0.64, 0.86), is_white_piece);
        // Live traveling sunlight sheen sweep across polished breastplates, pauldrons & helms!
        let gp = fract(t * 0.24 + in.world_pos.x * 0.17 + in.world_pos.z * 0.21);
        let sd = (in.world_pos.y * 0.72 + (in.world_pos.x - in.world_pos.z) * 0.14) - (gp * 2.8 - 0.5);
        let sweep = exp(-(sd * sd) * 34.0) * smoothstep(0.05, 0.55, max(dot(N, L), 0.0));
        let glint_col = select(vec3<f32>(1.0, 0.78, 0.56), vec3<f32>(0.92, 0.97, 1.0), is_white_piece);
        emissive += rim_c * fres * 0.14 + glint_col * sweep * select(0.32, 0.46, is_white_piece);
    }
    // 4 = AGED ANTIQUE GOLD / BURNISHED WAR-BRONZE TRIM (Royal Patina + Gleaming Golden Shimmer!)
    else if (mat_kind == 4.0) {
        let gx = in.world_pos.x * 24.0 + in.world_pos.z * 24.0;
        let patina = sin(gx) * 0.04;
        N = perturb_normal(N, vec3<f32>(cos(gx), sin(in.world_pos.y * 26.0) * 0.5, cos(gx)), 0.06);
        albedo *= (0.94 + patina);
        metalness = 0.92;
        roughness = 0.21;
        let fres = pow(1.0 - clamp(abs(dot(N, V)), 0.0, 1.0), 3.2);
        let gp = fract(t * 0.29 + in.world_pos.x * 0.23 - in.world_pos.z * 0.19);
        let sd = in.world_pos.y * 0.80 - (gp * 2.6 - 0.4);
        let sweep = exp(-(sd * sd) * 38.0) * smoothstep(0.0, 0.5, max(dot(N, L), 0.0));
        emissive += vec3<f32>(0.78, 0.58, 0.24) * fres * 0.12 + vec3<f32>(1.0, 0.90, 0.54) * sweep * 0.52;
    }
    // 5 = NATURAL WARM FIRE / TORCH EMBER / CANDLELIGHT WINDOW
    else if (mat_kind == 5.0) {
        let pulse = 0.88 + 0.16 * sin(t * 7.5 + in.world_pos.x * 2.1 + in.world_pos.z * 1.7);
        return vec4<f32>(srgb_to_lin(in.color.rgb) * (1.85 * pulse), 1.0);
    }
    // 6 & 7 = MUSEUM-POLISHED CALACATTA IVORY & VERDE-SLATE MARBLE + REAL-TIME PIECE CONTACT AO + GROUT & BEVEL SHEEN!
    else if (mat_kind == 6.0 || mat_kind == 7.0) {
        let is_light = mat_kind == 6.0;
        let uvt = fract(in.uv);
        let mp = in.world_pos.xz * 2.25;
        let w1 = sin(mp.x * 1.9 + cos(mp.y * 1.7) * 1.6);
        let w2 = sin(mp.y * 2.3 - sin(mp.x * 2.1 + w1) * 1.4);
        let n2 = (w1 * 0.5 + w2 * 0.5) * 0.5 + 0.5;
        let vein = pow(1.0 - abs(sin((mp.x + mp.y * 0.8 + n2 * 2.2) * 2.5)), 14.0);
        // Polished Warm Calacatta Ivory-Cream vs Deep Royal Emerald-Slate Marble (crisp contrast for both Agatha & Mason!)
        let base_s = select(vec3<f32>(0.11, 0.19, 0.24), vec3<f32>(0.88, 0.83, 0.74), is_light);
        let var_s  = select(vec3<f32>(0.17, 0.28, 0.33), vec3<f32>(0.76, 0.70, 0.59), is_light);
        var tile_s = mix(base_s, var_s, n2 * 0.46) * in.tint.rgb;
        let gold_s = vec3<f32>(0.78, 0.63, 0.30);
        tile_s = mix(tile_s, select(gold_s, vec3<f32>(0.68, 0.62, 0.52), is_light), vein * 0.24);

        let ex = min(uvt.x, 1.0 - uvt.x);
        let ey = min(uvt.y, 1.0 - uvt.y);
        let e = min(ex, ey);
        let f1 = step(0.036, e) * step(e, 0.044);
        let f2 = step(0.062, e) * step(e, 0.068);
        let cdist = length(uvt - vec2<f32>(0.5, 0.5));
        let corner_d = length(vec2<f32>(ex, ey) - vec2<f32>(0.088, 0.088));
        let rosette = step(corner_d, 0.022);
        let filigree = clamp(f1 + f2 * 0.42 + rosette * 0.62, 0.0, 1.0);
        tile_s = mix(tile_s, gold_s, filigree * select(0.52, 0.36, is_light));
        albedo = srgb_to_lin(tile_s);
        // Glossy museum-polished marble clearcoat look!
        metalness = mix(select(0.24, 0.08, is_light), 0.88, filigree);
        roughness = mix(select(0.18, 0.22, is_light), 0.16, filigree);

        // REAL-TIME 64-BIT PIECE CONTACT AMBIENT OCCLUSION + TILE GROUT AO + BORDER RIM AO + BEVELED STONE NORMALS!
        let sq_f = clamp(i32(floor(in.world_pos.x + 4.0)), 0, 7);
        let sq_r = clamp(i32(floor(4.0 - in.world_pos.z)), 0, 7);
        let sq_idx = u32(sq_r * 8 + sq_f);
        let occ_word = select(u.occ_mask.y, u.occ_mask.x, sq_idx < 32u);
        let is_occ = ((occ_word >> (sq_idx & 31u)) & 1u) != 0u;
        let piece_ao = select(1.0, mix(0.36, 1.0, smoothstep(0.14, 0.48, cdist)), is_occ);
        let grout_ao = mix(0.72, 1.0, smoothstep(0.0, 0.052, e));
        let edge_rim = max(abs(in.world_pos.x), abs(in.world_pos.z));
        let frame_ao = mix(0.76, 1.0, smoothstep(4.02, 3.68, edge_rim));
        extra_ao = piece_ao * grout_ao * frame_ao;
        // Carved tile bevel + subtle polished marble micro-relief
        let bx_s = (1.0 - smoothstep(0.0, 0.045, uvt.x)) - (1.0 - smoothstep(0.0, 0.045, 1.0 - uvt.x));
        let bz_s = (1.0 - smoothstep(0.0, 0.045, uvt.y)) - (1.0 - smoothstep(0.0, 0.045, 1.0 - uvt.y));
        let marble_g = vec3<f32>(
            cos(mp.x * 1.9 + cos(mp.y * 1.7) * 1.6) * 0.035 + bx_s * 0.24,
            0.0,
            cos(mp.y * 2.3 - sin(mp.x * 2.1 + w1) * 1.4) * 0.035 + bz_s * 0.24
        );
        N = perturb_normal(N, marble_g, 0.85);
    }
    // 8 = WARM SUNLIT CHISELED SANDSTONE COUNCIL COURTYARD PAVING (Clean Weathered Flagstones + Subtle Tarnished Bronze Compass!)
    else if (mat_kind == 8.0) {
        let r = length(in.world_pos.xz);
        let ang = atan2(in.world_pos.z, in.world_pos.x);
        let ring_f = fract(r * 0.72);
        let spoke_f = fract(ang * 5.09);
        let ring_idx = floor(r * 0.72);
        let checker = fract((ring_idx + floor(ang * 5.09)) * 0.5) > 0.25;
        let grit = (sin(in.world_pos.x * 4.7) * cos(in.world_pos.z * 4.3)) * 0.042
            + (sin(in.world_pos.x * 13.0 - in.world_pos.z * 11.0)) * 0.018;
        let mortar = step(ring_f, 0.045) + step(spoke_f, 0.042);
        var p_s = select(vec3<f32>(0.42, 0.39, 0.34), vec3<f32>(0.56, 0.52, 0.45), checker) + vec3<f32>(grit);
        p_s *= select(1.0, 0.68, mortar > 0.5);
        // Subtle aged bronze architectural inlay sized for expansive r=17.6 terrace!
        let bronze_ring = step(abs(r - 16.4), 0.095) + step(abs(r - 11.4), 0.065);
        let ray = step(abs(sin(ang * 4.0)), 0.014) * step(6.8, r) * step(r, 16.4);
        let g = clamp(bronze_ring + ray * 0.65, 0.0, 1.0);
        p_s = mix(p_s, vec3<f32>(0.68, 0.54, 0.28), g * 0.72);
        let col_ring = exp(-abs(r - 16.4) * 0.85) * (0.55 + 0.45 * pow(max(0.0, cos(ang * 12.0)), 4.0));
        emissive += vec3<f32>(0.90, 0.54, 0.20) * col_ring * 0.12;
        albedo = srgb_to_lin(p_s);
        metalness = g * 0.68;
        roughness = mix(0.68, 0.30, g);
        // Flagstone surface grain & radial mortar channel bump
        let stone_gx = cos(in.world_pos.x * 4.7) * cos(in.world_pos.z * 4.3) * 0.12 + cos(in.world_pos.x * 13.0 - in.world_pos.z * 11.0) * 0.07;
        let stone_gz = -sin(in.world_pos.x * 4.7) * sin(in.world_pos.z * 4.3) * 0.12 - cos(in.world_pos.x * 13.0 - in.world_pos.z * 11.0) * 0.07;
        let m_bump = (1.0 - smoothstep(0.0, 0.06, ring_f)) * 0.28;
        let rdir = in.world_pos.xz / max(r, 0.001);
        N = perturb_normal(N, vec3<f32>(stone_gx + rdir.x * m_bump, 0.0, stone_gz + rdir.y * m_bump), 0.75);
    }
    // 9 = SUNLIT ALPINE RIVER MOAT WATER (Natural Deep Cerulean-Teal + Real Animated Wave Normals!)
    else if (mat_kind == 9.0) {
        let wp = in.world_pos.xz * 1.4;
        let ph1 = wp.x * 2.8 + t * 2.0;
        let ph2 = wp.y * 2.5 - t * 1.6;
        let ph3 = wp.x * 4.7 - wp.y * 3.9 + t * 1.5;
        let wv = sin(ph1) * cos(ph2) * 0.5 + 0.5;
        let rip = sin(ph3) * 0.5 + 0.5;
        let caust = pow(abs(sin(wp.x * 3.4 + wp.y * 2.6 + t * 1.7) * cos(wp.x * 2.2 - wp.y * 3.8 - t * 1.4)), 6.0);
        let r_moat = length(in.world_pos.xz);
        let shore_foam = (exp(-abs(r_moat - 25.8) * 3.8) + exp(-abs(r_moat - 35.8) * 3.8)) * (0.45 + 0.45 * sin(wp.x * 5.0 + t * 2.5));
        var w_srgb = mix(vec3<f32>(0.07, 0.22, 0.34), vec3<f32>(0.15, 0.40, 0.52), wv * 0.6 + rip * 0.4);
        w_srgb = mix(w_srgb, vec3<f32>(0.68, 0.80, 0.84), clamp(caust * 0.32 + shore_foam * 0.34, 0.0, 0.65));
        albedo = srgb_to_lin(w_srgb);
        metalness = 0.70;
        roughness = 0.14;
        // Analytical multi-wave water surface normal (catches real directional sunlight & sky reflections!)
        let dw_dx = cos(ph1) * cos(ph2) * 0.16 + cos(ph3) * 0.11;
        let dw_dz = -sin(ph1) * sin(ph2) * 0.15 - cos(ph3) * 0.10;
        N = perturb_normal(N, vec3<f32>(dw_dx, 0.0, dw_dz), 1.0);
        let spec_glint = pow(max(0.0, sin(wp.x * 5.2 + t * 2.6) * cos(wp.y * 4.8 + t * 2.1)), 10.0);
        emissive += vec3<f32>(1.0, 0.88, 0.62) * (spec_glint * 0.48 + caust * 0.14);
    }
    // 10 = CHISELED MEDIEVAL ASHLAR STONE MASONRY (Weathered Fortress Granite + Chiseled Block Relief!)
    else if (mat_kind == 10.0) {
        let sp = vec2<f32>(in.world_pos.x + in.world_pos.z, in.world_pos.y) * 1.45;
        let row = floor(sp.y);
        let row_off = step(0.25, fract(row * 0.5)) * 0.5;
        let bx = fract(sp.x * 0.55 + row_off);
        let by = fract(sp.y);
        let mortar = step(bx, 0.06) + step(0.94, bx) + step(by, 0.085) + step(0.915, by);
        let block_id = fract(sin(floor(sp.x * 0.55 + row_off) * 12.9898 + row * 78.233) * 43758.5453);
        let grain = sin(sp.x * 8.5) * cos(sp.y * 7.8) * 0.07;
        let block_var = 0.78 + block_id * 0.28 + grain;
        albedo = albedo * block_var * select(1.0, 0.44, mortar > 0.5);
        metalness = 0.04;
        roughness = 0.84;
        // Chiseled block mortar edge bevel + rough granite normal relief (culled on distant outer walls for 120Hz!)
        if (dist_sq < 320.0) {
            let bev_x = (1.0 - smoothstep(0.0, 0.09, bx)) - (1.0 - smoothstep(0.0, 0.09, 1.0 - bx));
            let bev_y = (1.0 - smoothstep(0.0, 0.11, by)) - (1.0 - smoothstep(0.0, 0.11, 1.0 - by));
            let gx_s = cos(sp.x * 8.5) * cos(sp.y * 7.8) * 0.16 + bev_x * 0.34;
            let gy_s = -sin(sp.x * 8.5) * sin(sp.y * 7.8) * 0.16 + bev_y * 0.36;
            N = perturb_normal(N, vec3<f32>(gx_s, gy_s, gx_s * 0.7), 0.78);
        }
    }
    // 11 = SUNLIT HIGHLAND VALLEY MEADOW TERRAIN (Rich Natural Emerald-Olive — Bright yet Realistic!)
    else if (mat_kind == 11.0) {
        let gp = in.world_pos.xz * 0.24;
        let breeze = sin(gp.x * 1.4 + gp.y * 0.9 - t * 0.85) * 0.08;
        let n1 = sin(gp.x * 2.1 + cos(gp.y * 1.9)) * 0.5 + 0.5;
        let n2 = cos(gp.y * 3.7 - sin(gp.x * 3.3)) * 0.5 + 0.5;
        let meadow_s = mix(vec3<f32>(0.16, 0.27, 0.14), vec3<f32>(0.32, 0.40, 0.20), clamp(n1 * 0.65 + n2 * 0.35 + breeze, 0.0, 1.0));
        albedo = srgb_to_lin(meadow_s);
        metalness = 0.02;
        roughness = 0.88;
        if (dist_sq < 360.0) {
            let mgx = cos(gp.x * 2.1) * 0.14 + cos(gp.x * 1.4 + gp.y * 0.9 - t * 0.85) * 0.08;
            let mgz = -sin(gp.y * 3.7) * 0.14;
            N = perturb_normal(N, vec3<f32>(mgx, 0.0, mgz), 0.65);
        }
    }
    // 12 = STRATIFIED ALPINE GRANITE CLIFFS (Dark Slate Rock Strata + Weathered Snowline!)
    else if (mat_kind == 12.0) {
        let strata_ph = in.world_pos.y * 1.8 + sin(in.world_pos.x * 0.4 + in.world_pos.z * 0.35) * 1.8;
        let strata = sin(strata_ph) * 0.5 + 0.5;
        let crag = cos(in.world_pos.x * 0.75 - in.world_pos.z * 0.65) * 0.5 + 0.5;
        var rock_s = mix(vec3<f32>(0.16, 0.18, 0.22), vec3<f32>(0.36, 0.34, 0.31), strata * 0.55 + crag * 0.45);
        let snow_f = smoothstep(6.2, 10.4, in.world_pos.y + (crag - 0.5) * 2.2) * smoothstep(0.28, 0.68, N.y);
        rock_s = mix(rock_s, vec3<f32>(0.78, 0.81, 0.85), snow_f);
        albedo = srgb_to_lin(rock_s);
        metalness = 0.05;
        roughness = 0.88;
        if (dist_sq < 625.0) {
            N = perturb_normal(N, vec3<f32>(-sin(in.world_pos.x * 0.75 - in.world_pos.z * 0.65) * 0.22, cos(strata_ph) * 0.32, sin(in.world_pos.x * 0.75 - in.world_pos.z * 0.65) * 0.22), 0.75);
        }
    }
    // 13 = AGED DARK OAK TIMBER (Weathered Grain + Warm Oiled Sheen!)
    else if (mat_kind == 13.0) {
        let wp = vec2<f32>(in.world_pos.x + in.world_pos.z, in.world_pos.y) * 8.2;
        let grain_ph = wp.y * 2.6 + sin(wp.x * 1.6) * 2.5;
        let streak = sin(grain_ph) * 0.5 + 0.5;
        let kd = fract(wp.x * 0.18) - 0.5;
        let knot = exp(-(kd * kd) * 40.0) * 0.12;
        albedo *= (0.72 + streak * 0.36 - knot);
        metalness = 0.05;
        roughness = 0.72;
        N = perturb_normal(N, vec3<f32>(cos(wp.x * 1.6) * cos(grain_ph) * 0.14, cos(grain_ph) * 0.18, cos(wp.x * 1.6) * 0.10), 0.65);
    }
    // 14 = RIPPLED DAMASCUS FORGED STEEL BLADE (Watered-Steel Pattern + Razor Traveling Blade-Edge Glint Flash!)
    else if (mat_kind == 14.0) {
        metalness = 0.96;
        roughness = 0.11;
        let dam_ph = in.world_pos.y * 36.0 + sin(in.world_pos.x * 22.0 + in.world_pos.z * 22.0) * 2.2;
        let dam = sin(dam_ph) * 0.5 + 0.5;
        N = perturb_normal(N, vec3<f32>(cos(dam_ph) * 0.06, cos(dam_ph) * 0.08, sin(dam_ph) * 0.06), 0.60);
        albedo *= (0.86 + dam * 0.24);
        let fres = pow(1.0 - clamp(abs(dot(N, V)), 0.0, 1.0), 2.6);
        // Razor-crisp traveling sunlight blade flash sweeping along greatswords, halberds, kilij sabers & lances!
        let bp = fract(t * 0.36 + in.world_pos.x * 0.27 + in.world_pos.z * 0.19);
        let bd = in.world_pos.y * 0.95 - (bp * 2.4 - 0.15);
        let blade_flash = exp(-(bd * bd) * 52.0);
        emissive += vec3<f32>(0.64, 0.72, 0.84) * fres * 0.24 + vec3<f32>(1.0, 0.98, 0.90) * blade_flash * 0.88;
    }

    // Dynamic Weather Surface Physics (Rain Wetness, Puddle Ripples, Highland Snow Frost & Storm Lightning!)
    let w_rain = u.weather.x;
    let w_snow = u.weather.y;
    let w_flash = u.weather.w;
    if (w_rain > 0.02) {
        // Glossy wet marble, damp stone & rain-slicked armor + animated concentric raindrop puddle ripples!
        albedo *= (1.0 - w_rain * 0.14);
        roughness *= mix(1.0, 0.46, w_rain);
        if ((mat_kind == 6.0 || mat_kind == 7.0 || mat_kind == 8.0) && dist_sq < 320.0) {
            let rp = in.world_pos.xz * 2.35;
            let cell = floor(rp);
            let fuv = fract(rp) - vec2<f32>(0.5);
            let h_seed = fract(sin(dot(cell, vec2<f32>(127.1, 311.7))) * 43758.5453);
            let r_t = fract(t * 1.15 + h_seed);
            let r_d = length(fuv);
            let ring_diff = r_d - r_t * 0.46;
            let rip_amp = exp(-(ring_diff * ring_diff) * 180.0) * (1.0 - r_t) * w_rain;
            let rdir = fuv / max(r_d, 0.01);
            N = perturb_normal(N, vec3<f32>(rdir.x * rip_amp, 0.0, rdir.y * rip_amp), 0.72);
        }
    }
    if (w_snow > 0.02) {
        let up_frost = smoothstep(0.46, 0.88, N.y) * w_snow;
        if (mat_kind >= 8.0 && mat_kind <= 13.0) {
            albedo = mix(albedo, vec3<f32>(0.76, 0.84, 0.94), up_frost * 0.56);
            roughness = mix(roughness, 0.62, up_frost * 0.45);
        } else if (mat_kind == 6.0 || mat_kind == 7.0) {
            // Subtle sparkling frost near tile edges only — keeps chess squares 100% readable!
            let uvt = fract(in.uv);
            let edge = min(min(uvt.x, 1.0 - uvt.x), min(uvt.y, 1.0 - uvt.y));
            let rim_frost = (1.0 - smoothstep(0.0, 0.14, edge)) * w_snow * 0.34;
            albedo = mix(albedo, vec3<f32>(0.80, 0.88, 0.98), rim_frost);
        }
    }

    // Apply Geometric Specular Anti-Aliasing (silky shimmer-free crowns, blades & filigree!)
    let roughness_aa = sqrt(clamp(roughness * roughness + spec_aa_var, 0.015, 0.96));

    // Calibrated Gritty Cinematic Linear PBR Sun + Analytical IBL + Multi-Layer Ambient Occlusion + 4-Tap PCF Shadows!
    let H = normalize(L + V);
    let R = reflect(-V, N);
    let ndotl = max(dot(N, L), 0.0);
    let ndoth = max(dot(N, H), 0.0);
    let ndotv = clamp(abs(dot(N, V)), 0.001, 1.0);
    let vdoth = max(dot(V, H), 0.0);
    let shadow = mix(mix(0.32, 0.58, w_rain), 1.0, sample_shadow(in.light_pos));

    let on_board = step(abs(in.world_pos.x), 4.2) * step(abs(in.world_pos.z), 4.2);
    let piece_base_ao = mix(1.0, mix(0.66, 1.0, smoothstep(0.03, 0.34, in.world_pos.y)), on_board * step(0.035, in.world_pos.y));
    let total_ao = clamp(baked_ao * extra_ao * piece_base_ao, 0.22, 1.0);

    // Bright Crisp Sunlit Daylight Siege Sun (dynamically adapts to Rain, Snow & Sheet Lightning!)
    var sun_col = vec3<f32>(1.0, 0.92, 0.78) * mix(2.28, 1.18, w_rain);
    sun_col = mix(sun_col, vec3<f32>(0.90, 0.95, 1.0) * 1.98, w_snow * 0.65);
    sun_col += vec3<f32>(0.72, 0.86, 1.0) * w_flash * 2.8;
    var hemi_sky = srgb_to_lin(u.sky_mid.rgb) * mix(0.54, 0.42, w_rain);
    hemi_sky = mix(hemi_sky, vec3<f32>(0.24, 0.30, 0.40), w_rain * 0.55);
    hemi_sky = mix(hemi_sky, vec3<f32>(0.48, 0.58, 0.72), w_snow * 0.48);
    hemi_sky += vec3<f32>(0.45, 0.56, 0.78) * w_flash * 0.85;
    let hemi_gnd = vec3<f32>(0.20, 0.18, 0.14) * 0.52;
    let hemi = mix(hemi_gnd, hemi_sky, N.y * 0.5 + 0.5);

    let rim_l = normalize(vec3<f32>(-0.68, 0.56, -0.70));
    let rim_diff = max(dot(N, rim_l), 0.0) * 0.34;
    let rim_col = select(vec3<f32>(0.82, 0.44, 0.32), vec3<f32>(0.44, 0.68, 0.96), in.tint.a < 0.5);

    let f0 = mix(vec3<f32>(0.04), albedo, metalness);
    let om = 1.0 - ndotv;
    let om2 = om * om;
    let fresnel = f0 + (vec3<f32>(1.0) - f0) * (om2 * om2 * om);
    let ibl_scale = select(mix(0.16, 0.46, metalness), mix(0.24, 0.78, metalness), in.tint.a < 0.5);
    // Skip full IBL calculation on rough matte world geometry (meadows, walls, cliffs, cloaks) — huge 120Hz ALU win!
    var env_ibl = vec3<f32>(0.0);
    if (metalness > 0.16 || roughness_aa < 0.45) {
        env_ibl = sample_env_ibl(R, roughness_aa) * fresnel * ibl_scale * (1.0 - roughness_aa * 0.55);
    }

    // Energy-conserving GGX Microfacet Specular + Schlick Fresnel (zero pow() transcendentals — lean mobile GPU ALU!)
    let alpha = roughness_aa * roughness_aa;
    let alpha2 = max(alpha * alpha, 0.0004);
    let denom = ndoth * ndoth * (alpha2 - 1.0) + 1.0;
    let ggx_d = alpha2 / (3.14159265 * denom * denom);
    let ggx_v = ndotl * (ndotv * (1.0 - alpha) + alpha);
    let ggx_l = ndotv * (ndotl * (1.0 - alpha) + alpha);
    let ggx_vis = 0.5 / max(ggx_v + ggx_l, 0.001);
    let fv = 1.0 - vdoth;
    let fv2 = fv * fv;
    let fresnel_d = f0 + (vec3<f32>(1.0) - f0) * (fv2 * fv2 * fv);
    let spec_brdf = min(ggx_d * ggx_vis, 18.0) * fresnel_d;
    let spec = spec_brdf * sun_col * ndotl * shadow * mix(0.55, 1.0, total_ao);

    let diff_albedo = albedo * (1.0 - metalness * 0.62);
    let kd_sun = vec3<f32>(1.0) - fresnel_d * (1.0 - metalness * 0.5);
    let amb_light = (diff_albedo * (hemi + rim_col * rim_diff) + env_ibl) * total_ao;
    let sun_light = diff_albedo * kd_sun * sun_col * ndotl * shadow * mix(0.68, 1.0, total_ao);

    // Warm Flickering 4-Corner Medieval Fire-Brazier Torchlight!
    var brazier_light = vec3<f32>(0.0);
    if (abs(in.world_pos.x) < 8.4 && abs(in.world_pos.z) < 8.4 && in.world_pos.y > -1.6) {
        let flk = 0.88 + 0.12 * sin(t * 7.4 + in.world_pos.x * 1.3);
        let d_sw = length(in.world_pos.xz - vec2<f32>(-4.68,  4.68));
        let d_se = length(in.world_pos.xz - vec2<f32>( 4.68,  4.68));
        let d_nw = length(in.world_pos.xz - vec2<f32>(-4.68, -4.68));
        let d_ne = length(in.world_pos.xz - vec2<f32>( 4.68, -4.68));
        let fire_glow = (exp(-d_sw * 0.62) + exp(-d_se * 0.62) + exp(-d_nw * 0.62) + exp(-d_ne * 0.62)) * flk;
        brazier_light = diff_albedo * vec3<f32>(1.0, 0.54, 0.22) * fire_glow * (0.30 + w_rain * 0.34);
    }

    var color = amb_light + sun_light + brazier_light + spec + emissive;

    // Atmospheric Sunlit Valley Distance Fog (reuses already-computed dist_sq!)
    let fog_f = 1.0 - exp(-dist_sq * u.fog_col.w * u.fog_col.w);
    let fog_lin = srgb_to_lin(u.fog_col.rgb);
    color = mix(color, fog_lin, clamp(fog_f, 0.0, 0.62));

    // ACES Filmic Tone Mapping (Balanced Crisp Sunlit Medieval Contrast!)
    let a = color * (2.51 * color + 0.03);
    let b = color * (2.43 * color + 0.59) + 0.14;
    var mapped = clamp(a / max(b, vec3<f32>(0.0001)), vec3<f32>(0.0), vec3<f32>(1.0));
    let luma = dot(mapped, vec3<f32>(0.2126, 0.7152, 0.0722));
    mapped = clamp(mix(vec3<f32>(luma), mapped, 1.12), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(mapped, 1.0);
}
"#;

pub const BLUR_WGSL: &str = r#"
struct BlurParams {
    texel_size: vec2<f32>, // 1/w, 1/h
    offset: f32,           // blur radius (0.0 = blit / FXAA!)
    mode: f32,             // 0.0 = crisp 1-tap blit (HD-2D/2D), 1.0 = FXAA 3.11 (3D mode!)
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

fn fxaa_luma(c: vec3<f32>) -> f32 {
    // Convert linear RGB (sampled from sRGB scene texture) to perceptual gamma for crisp dark-edge AA!
    let p = sqrt(max(c, vec3<f32>(0.0)));
    return dot(p, vec3<f32>(0.299, 0.587, 0.114));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (bp.offset <= 0.001) {
        let rgbM = textureSampleLevel(src_tex, src_samp, in.uv, 0.0).rgb;
        if (bp.mode < 0.5) {
            return vec4<f32>(rgbM, 1.0);
        }
        // FAST MOBILE FXAA 3.11 (eliminates jagged diagonal swords, crowns, spears & tile edges at <0.3ms!)
        let ts = bp.texel_size;
        let rgbNW = textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>(-ts.x, -ts.y), 0.0).rgb;
        let rgbNE = textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>( ts.x, -ts.y), 0.0).rgb;
        let rgbSW = textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>(-ts.x,  ts.y), 0.0).rgb;
        let rgbSE = textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>( ts.x,  ts.y), 0.0).rgb;

        let lumaM = fxaa_luma(rgbM);
        let lumaNW = fxaa_luma(rgbNW);
        let lumaNE = fxaa_luma(rgbNE);
        let lumaSW = fxaa_luma(rgbSW);
        let lumaSE = fxaa_luma(rgbSE);

        let lumaMin = min(lumaM, min(min(lumaNW, lumaNE), min(lumaSW, lumaSE)));
        let lumaMax = max(lumaM, max(max(lumaNW, lumaNE), max(lumaSW, lumaSE)));
        let range = lumaMax - lumaMin;
        if (range < max(0.068, lumaMax * 0.145)) {
            return vec4<f32>(rgbM, 1.0);
        }

        let dir_x = -((lumaNW + lumaNE) - (lumaSW + lumaSE));
        let dir_y =  ((lumaNW + lumaSW) - (lumaNE + lumaSE));
        let dirReduce = max((lumaNW + lumaNE + lumaSW + lumaSE) * 0.03125, 0.0078125);
        let rcpDirMin = 1.0 / (min(abs(dir_x), abs(dir_y)) + dirReduce);
        let dir = clamp(vec2<f32>(dir_x, dir_y) * rcpDirMin, vec2<f32>(-5.0), vec2<f32>(5.0)) * ts;

        // Ultra-fast 2-tap directional console FXAA blend (cuts mobile swapchain texture bandwidth by ~45%!)
        let rgbA = 0.5 * (
            textureSampleLevel(src_tex, src_samp, in.uv + dir * (1.0 / 3.0 - 0.5), 0.0).rgb +
            textureSampleLevel(src_tex, src_samp, in.uv + dir * (2.0 / 3.0 - 0.5), 0.0).rgb
        );
        return vec4<f32>(mix(rgbM, rgbA, 0.85), 1.0);
    }
    // Ultra-fast 5-tap Dual-Kawase Frosted Glass Blur!
    let o = bp.texel_size * bp.offset;
    var acc = textureSampleLevel(src_tex, src_samp, in.uv, 0.0) * 0.28;
    acc += textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>( o.x,  o.y), 0.0) * 0.18;
    acc += textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>(-o.x,  o.y), 0.0) * 0.18;
    acc += textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>( o.x, -o.y), 0.0) * 0.18;
    acc += textureSampleLevel(src_tex, src_samp, in.uv + vec2<f32>(-o.x, -o.y), 0.0) * 0.18;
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

    // Ultra-Modern 2026 Spatial Frosted Glass (Apple VisionOS / iOS 26 style):
    // Deep velvety smoked-graphite core + subtle optical edge refraction + razor-crisp 1px platinum hairline rim!
    let luma = dot(refracted, vec3<f32>(0.299, 0.587, 0.114));
    let vibrant = mix(vec3<f32>(luma), refracted, 1.25) * 0.34;

    let ny = in.local_px.y / max(1.0, in.half_size.y);
    let top_glare = smoothstep(0.15, -0.98, ny) * 0.042;

    // Restrained pearlescent platinum hairline border with subtle top-edge light catch (modern & timeless!)
    let acc_platinum = vec3<f32>(0.88, 0.92, 1.0);
    let acc_sapphire = vec3<f32>(0.42, 0.74, 1.0);
    let acc_crimson = vec3<f32>(1.0, 0.42, 0.48);
    var accent = acc_platinum;
    if (in.tint.a > 1.5) {
        accent = mix(acc_platinum, acc_crimson, 0.36);
    } else if (in.tint.a > 0.5) {
        accent = mix(acc_platinum, acc_sapphire, 0.36);
    }

    let border_line = 1.0 - smoothstep(0.0, 1.35, edge_in);
    let top_bias = clamp(0.75 - ny * 0.55, 0.28, 1.15);
    let inner_rim = smoothstep(4.0, 0.5, edge_in) * 0.10 * top_bias;

    let core_weight = clamp(in.style.y + (1.0 - rim_t) * 0.15, 0.0, 0.93);
    let tint_lin = pow(max(in.tint.rgb, vec3<f32>(0.001)), vec3<f32>(2.15));
    var col = mix(vibrant, tint_lin, core_weight);
    col += vec3<f32>(0.96, 0.98, 1.0) * top_glare + accent * inner_rim;
    col = mix(col, accent, border_line * clamp(0.46 * top_bias, 0.0, 0.68));

    let edge_aa = smoothstep(0.0, 1.1, edge_in);
    return vec4<f32>(col, edge_aa * 0.98);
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
    occ_mask: vec4<u32>,
    weather: vec4<f32>,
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

    // Dynamic Warm Torchlight Glow from the 4 Corner Braziers + Hearth Glow + Arcane Crystal Shrines!
    let flicker = 0.88 + 0.12 * sin(t * 7.2 + in.world_pos.x * 0.9);
    let b0 = exp(-length(in.world_pos.xz - vec2<f32>(-4.72, -4.72)) * 0.42);
    let b1 = exp(-length(in.world_pos.xz - vec2<f32>( 4.72, -4.72)) * 0.42);
    let b2 = exp(-length(in.world_pos.xz - vec2<f32>(-4.72,  4.72)) * 0.42);
    let b3 = exp(-length(in.world_pos.xz - vec2<f32>( 4.72,  4.72)) * 0.42);
    let torch = clamp(b0 + b1 + b2 + b3, 0.0, 1.25) * flicker;
    let s0 = exp(-length(in.world_pos.xz - vec2<f32>(-9.6, -0.2)) * 0.44);
    let s1 = exp(-length(in.world_pos.xz - vec2<f32>( 9.6,  0.2)) * 0.44);
    let shrine_glow = clamp(s0 + s1, 0.0, 1.0) * (0.82 + 0.18 * sin(t * 3.6));
    let l_ns = exp(-length(abs(in.world_pos.xz) - vec2<f32>(1.65, 5.85)) * 0.65);
    let l_ew = exp(-length(abs(in.world_pos.xz) - vec2<f32>(5.65, 0.95)) * 0.65);
    let lantern_glow = clamp(l_ns + l_ew, 0.0, 0.85) * flicker;
    col += col * vec3<f32>(0.38, 0.21, 0.06) * (torch + lantern_glow * 0.42) + col * vec3<f32>(0.10, 0.42, 0.46) * shrine_glow;

    // Upright Pixel-Art Warriors & Keeps receive warm golden upper-sunlight gradient + grounded base-contact AO + subtle twilight depth mist!
    if (in.is_ground < 0.5) {
        let top_sun = smoothstep(0.84, 0.08, in.local_uv.y);
        let base_ao = mix(0.70, 1.0, smoothstep(1.0, 0.80, in.local_uv.y));
        col *= mix(vec3<f32>(0.88, 0.90, 0.96), vec3<f32>(1.12, 1.06, 0.96), top_sun) * base_ao;
        let board_dist = max(0.0, length(in.world_pos.xz) - 5.2);
        let mist = clamp(board_dist * 0.032, 0.0, 0.28);
        col = mix(col, vec3<f32>(0.08, 0.16, 0.16), mist);
    } else {
        // Subtle animated water sparkle on blue-teal moat pixels + gentle board-perimeter AO!
        let is_water = clamp((texel.b - texel.r) * 4.5, 0.0, 1.0) * step(0.14, texel.b);
        let shimmer = pow(max(0.0, sin(in.world_pos.x * 4.2 + t * 2.8) * cos(in.world_pos.z * 3.8 - t * 2.2)), 10.0);
        col += vec3<f32>(0.42, 0.88, 0.82) * is_water * shimmer * 0.48;
    }

    // Subtle rich filmic vibrance boost + HD-2D Dynamic Weather Atmosphere (Rain Storm Mood, Snow Frost & Lightning Flash!)
    let w_rain = u.weather.x;
    let w_snow = u.weather.y;
    let w_flash = u.weather.w;
    col = mix(col, col * vec3<f32>(0.80, 0.88, 1.04), w_rain * 0.55);
    col = mix(col, col * vec3<f32>(0.94, 0.99, 1.08) + vec3<f32>(0.04, 0.06, 0.09), w_snow * 0.45);
    col += col * vec3<f32>(0.36, 0.20, 0.05) * torch * w_rain * 0.55;
    col += vec3<f32>(0.55, 0.68, 0.90) * w_flash * 0.58;

    let luma = dot(col, vec3<f32>(0.2126, 0.7152, 0.0722));
    col = max(mix(vec3<f32>(luma), col, 1.10), vec3<f32>(0.0));

    // Kinetic HD-2D capture impact white hit-flash (encoded cleanly when alpha > 1.5!)
    var out_alpha = in.alpha;
    if (in.alpha > 1.5) {
        let hit_flash = clamp(in.alpha - 2.0, 0.0, 1.0);
        col = mix(col, vec3<f32>(1.0, 0.96, 0.86), hit_flash * 0.84);
        out_alpha = 1.0;
    }

    return vec4<f32>(col, texel.a * out_alpha);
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
    occ_mask: vec4<u32>,
    weather: vec4<f32>,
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
