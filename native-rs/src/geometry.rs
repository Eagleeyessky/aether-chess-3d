use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};
use std::f32::consts::{PI, TAU};

use crate::chess_core::{Color, PieceKind};

// Material kinds encoded in Vertex.color[3] (drives PBR, GPU wind cloaks, Damascus blades, ashlar masonry, meadows & water!)
pub const MAT_MATTE: f32 = 0.0;
pub const MAT_CLOAK_AGATHA: f32 = 1.0;
pub const MAT_CLOAK_MASON: f32 = 2.0;
pub const MAT_STEEL_GLINT: f32 = 3.0;
pub const MAT_GOLD_GLINT: f32 = 4.0;
pub const MAT_EMISSIVE: f32 = 5.0;
pub const MAT_TILE_LIGHT: f32 = 6.0;
pub const MAT_TILE_DARK: f32 = 7.0;
pub const MAT_PLAZA: f32 = 8.0;
pub const MAT_WATER: f32 = 9.0;
pub const MAT_STONE_MASONRY: f32 = 10.0;
pub const MAT_MEADOW_TERRAIN: f32 = 11.0;
pub const MAT_ALPINE_ROCK: f32 = 12.0;
pub const MAT_WOOD_TIMBER: f32 = 13.0;
pub const MAT_DAMASCUS_BLADE: f32 = 14.0;

// 8-Bone Hardware GPU Skeletal Rig IDs (stored per-vertex in Vertex.bone = [id, pivot_x, pivot_y, pivot_z])
pub const BONE_ROOT: f32 = 0.0;
pub const BONE_TORSO: f32 = 1.0;
pub const BONE_HEAD: f32 = 2.0;
pub const BONE_LEFT_LEG: f32 = 3.0;
pub const BONE_RIGHT_LEG: f32 = 4.0;
pub const BONE_LEFT_ARM: f32 = 5.0;
pub const BONE_RIGHT_ARM: f32 = 6.0;
pub const BONE_WHEEL: f32 = 7.0;
pub const BONE_TAIL: f32 = 8.0;

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4], // rgb + a = mat_kind + baked_ao
    pub bone: [f32; 4],  // x = bone_id (0..7), yzw = joint pivot in local space
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct InstanceRaw {
    pub model: [[f32; 4]; 4],
    pub tint: [f32; 4], // rgb = tint mul, a = faction/alpha
    pub anim: [f32; 4], // x = stride_phase/idle_seed, y = stride_amp, z = strike_phase, w = state_flags
}

impl InstanceRaw {
    pub fn from_mat4(m: Mat4, tint: [f32; 4]) -> Self {
        Self {
            model: m.to_cols_array_2d(),
            tint,
            anim: [0.0; 4],
        }
    }

    pub fn from_mat4_anim(m: Mat4, tint: [f32; 4], anim: [f32; 4]) -> Self {
        Self {
            model: m.to_cols_array_2d(),
            tint,
            anim,
        }
    }
}

pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    cur_bone: [f32; 4],
    smooth_boost: bool,
}

impl MeshData {
    pub fn new() -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            cur_bone: [BONE_ROOT, 0.0, 0.0, 0.0],
            smooth_boost: false,
        }
    }

    #[inline]
    pub fn set_bone(&mut self, bone_id: f32, pivot: Vec3) {
        self.cur_bone = [bone_id, pivot.x, pivot.y, pivot.z];
    }

    #[inline]
    pub fn reset_bone(&mut self) {
        self.cur_bone = [BONE_ROOT, 0.0, 0.0, 0.0];
    }

    pub fn push_tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: [f32; 4]) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let base = self.vertices.len() as u32;
        let bone = self.cur_bone;
        self.vertices.push(Vertex { pos: a.to_array(), normal: n.to_array(), uv: [0.0, 0.0], color, bone });
        self.vertices.push(Vertex { pos: b.to_array(), normal: n.to_array(), uv: [1.0, 0.0], color, bone });
        self.vertices.push(Vertex { pos: c.to_array(), normal: n.to_array(), uv: [0.5, 1.0], color, bone });
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    pub fn push_quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, n: Vec3, color: [f32; 4]) {
        let base = self.vertices.len() as u32;
        let nn = n.normalize_or_zero();
        let bone = self.cur_bone;
        self.vertices.push(Vertex { pos: a.to_array(), normal: nn.to_array(), uv: [0.0, 1.0], color, bone });
        self.vertices.push(Vertex { pos: b.to_array(), normal: nn.to_array(), uv: [1.0, 1.0], color, bone });
        self.vertices.push(Vertex { pos: c.to_array(), normal: nn.to_array(), uv: [1.0, 0.0], color, bone });
        self.vertices.push(Vertex { pos: d.to_array(), normal: nn.to_array(), uv: [0.0, 0.0], color, bone });
        self.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn add_box(&mut self, half: Vec3, xform: Mat4, color: [f32; 4]) {
        let faces = [
            (Vec3::Z,  [Vec3::new(-1.0, -1.0,  1.0), Vec3::new( 1.0, -1.0,  1.0), Vec3::new( 1.0,  1.0,  1.0), Vec3::new(-1.0,  1.0,  1.0)]),
            (-Vec3::Z, [Vec3::new( 1.0, -1.0, -1.0), Vec3::new(-1.0, -1.0, -1.0), Vec3::new(-1.0,  1.0, -1.0), Vec3::new( 1.0,  1.0, -1.0)]),
            (Vec3::X,  [Vec3::new( 1.0, -1.0,  1.0), Vec3::new( 1.0, -1.0, -1.0), Vec3::new( 1.0,  1.0, -1.0), Vec3::new( 1.0,  1.0,  1.0)]),
            (-Vec3::X, [Vec3::new(-1.0, -1.0, -1.0), Vec3::new(-1.0, -1.0,  1.0), Vec3::new(-1.0,  1.0,  1.0), Vec3::new(-1.0,  1.0, -1.0)]),
            (Vec3::Y,  [Vec3::new(-1.0,  1.0,  1.0), Vec3::new( 1.0,  1.0,  1.0), Vec3::new( 1.0,  1.0, -1.0), Vec3::new(-1.0,  1.0, -1.0)]),
            (-Vec3::Y, [Vec3::new(-1.0, -1.0, -1.0), Vec3::new( 1.0, -1.0, -1.0), Vec3::new( 1.0, -1.0,  1.0), Vec3::new(-1.0, -1.0,  1.0)]),
        ];
        for (n, pts) in faces {
            let wn = xform.transform_vector3(n).normalize_or_zero();
            let a = xform.transform_point3(pts[0] * half);
            let b = xform.transform_point3(pts[1] * half);
            let c = xform.transform_point3(pts[2] * half);
            let d = xform.transform_point3(pts[3] * half);
            self.push_quad(a, b, c, d, wn, color);
        }
    }

    pub fn add_lathe(&mut self, profile: &[(f32, f32)], segs: usize, xform: Mat4, color: [f32; 4]) {
        let segs = if self.smooth_boost { (segs + 4).clamp(14, 18) } else { segs };
        self.add_lathe_exact(profile, segs, xform, color);
    }

    fn add_lathe_exact(&mut self, profile: &[(f32, f32)], segs: usize, xform: Mat4, color: [f32; 4]) {
        if profile.len() < 2 || segs < 3 {
            return;
        }
        let rows = profile.len();
        let cols = segs + 1;
        let base = self.vertices.len() as u32;

        for (ri, &(r, y)) in profile.iter().enumerate() {
            let v = ri as f32 / (rows - 1) as f32;
            let (dr, dy) = if ri == 0 {
                (profile[1].0 - r, profile[1].1 - y)
            } else if ri == rows - 1 {
                (r - profile[ri - 1].0, y - profile[ri - 1].1)
            } else {
                (profile[ri + 1].0 - profile[ri - 1].0, profile[ri + 1].1 - profile[ri - 1].1)
            };
            let nr = dy;
            let ny = -dr;
            for ci in 0..cols {
                let u = ci as f32 / segs as f32;
                let ang = u * TAU;
                let (sa, ca) = ang.sin_cos();
                let p = Vec3::new(r * sa, y, r * ca);
                let n = Vec3::new(nr * sa, ny, nr * ca).normalize_or_zero();
                let wp = xform.transform_point3(p);
                let wn = xform.transform_vector3(n).normalize_or_zero();
                self.vertices.push(Vertex {
                    pos: wp.to_array(),
                    normal: wn.to_array(),
                    uv: [u, v],
                    color,
                    bone: self.cur_bone,
                });
            }
        }
        for ri in 0..(rows - 1) {
            for ci in 0..segs {
                let i0 = base + (ri * cols + ci) as u32;
                let i1 = i0 + 1;
                let i2 = i0 + cols as u32;
                let i3 = i2 + 1;
                self.indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
            }
        }
    }

    /// True Elliptical Lathe where each slice specifies `(rx, rz, y)` — builds anatomically accurate
    /// wasp-waisted human torsos, cleft mitres, draped monastic cowls, fluted turbans & muscular horse barrels!
    pub fn add_elliptical_lathe(
        &mut self,
        profile: &[(f32, f32, f32)],
        segs: usize,
        xform: Mat4,
        color: [f32; 4],
    ) {
        if profile.len() < 2 || segs < 3 {
            return;
        }
        let segs = if self.smooth_boost { (segs + 4).clamp(14, 18) } else { segs };
        let rows = profile.len();
        let cols = segs + 1;
        let base = self.vertices.len() as u32;

        for (ri, &(rx, rz, y)) in profile.iter().enumerate() {
            let v = ri as f32 / (rows - 1) as f32;
            let (drx, drz, dy) = if ri == 0 {
                (profile[1].0 - rx, profile[1].1 - rz, profile[1].2 - y)
            } else if ri == rows - 1 {
                (rx - profile[ri - 1].0, rz - profile[ri - 1].1, y - profile[ri - 1].2)
            } else {
                (
                    profile[ri + 1].0 - profile[ri - 1].0,
                    profile[ri + 1].1 - profile[ri - 1].1,
                    profile[ri + 1].2 - profile[ri - 1].2,
                )
            };
            let avg_dr = (drx + drz) * 0.5;
            for ci in 0..cols {
                let u = ci as f32 / segs as f32;
                let ang = u * TAU;
                let (sa, ca) = ang.sin_cos();
                let p = Vec3::new(rx * sa, y, rz * ca);
                let n = if rx > 0.0005 && rz > 0.0005 {
                    Vec3::new(
                        rz * dy * sa,
                        -(rz * drx * sa * sa + rx * drz * ca * ca),
                        rx * dy * ca,
                    )
                    .normalize_or_zero()
                } else {
                    Vec3::new(0.0, -avg_dr, 0.0).normalize_or_zero()
                };
                let wp = xform.transform_point3(p);
                let wn = xform.transform_vector3(n).normalize_or_zero();
                self.vertices.push(Vertex {
                    pos: wp.to_array(),
                    normal: wn.to_array(),
                    uv: [u, v],
                    color,
                    bone: self.cur_bone,
                });
            }
        }
        for ri in 0..(rows - 1) {
            for ci in 0..segs {
                let i0 = base + (ri * cols + ci) as u32;
                let i1 = i0 + 1;
                let i2 = i0 + cols as u32;
                let i3 = i2 + 1;
                self.indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
            }
        }
    }

    /// Authentic Domed Eastern / Steppe / Ottoman Circular Kalkan Shield (convex wicker/iron dome + central umbo boss + 4 brass studs!)
    pub fn add_round_kalkan_shield(
        &mut self,
        radius: f32,
        xform: Mat4,
        field_col: [f32; 4],
        rim_col: [f32; 4],
        boss_col: [f32; 4],
    ) {
        let dome_tf = xform * tf(Vec3::ZERO, Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE);
        self.add_lathe(
            &[
                (0.0, -0.014),
                (radius * 0.96, -0.010),
                (radius, 0.008),
                (radius * 0.80, 0.036),
                (radius * 0.44, 0.056),
                (0.0, 0.068),
            ],
            16,
            dome_tf,
            field_col,
        );
        self.add_torus(radius * 0.98, 0.012, 16, 5, dome_tf, rim_col);
        self.add_torus(radius * 0.62, 0.007, 14, 4, dome_tf * tr(0.0, 0.044, 0.0), rim_col);
        self.add_sphere(radius * 0.24, 10, 6, xform * tr(0.0, 0.0, 0.066), boss_col);
        for k in 0..4 {
            let a = (k as f32 / 4.0) * TAU + PI * 0.25;
            self.add_sphere(radius * 0.075, 6, 4, xform * tr(a.cos() * radius * 0.54, a.sin() * radius * 0.54, 0.052), rim_col);
        }
    }

    pub fn add_cylinder(&mut self, r_bot: f32, r_top: f32, h: f32, segs: usize, xform: Mat4, color: [f32; 4]) {
        let hh = h * 0.5;
        let s = if self.smooth_boost { segs.clamp(8, 12) } else { segs };
        self.add_lathe_exact(&[(0.0, -hh), (r_bot, -hh), (r_top, hh), (0.0, hh)], s, xform, color);
    }

    pub fn add_cone(&mut self, r: f32, h: f32, segs: usize, xform: Mat4, color: [f32; 4]) {
        let hh = h * 0.5;
        let s = if self.smooth_boost { segs.clamp(8, 12) } else { segs };
        self.add_lathe_exact(&[(0.0, -hh), (r, -hh), (0.001, hh)], s, xform, color);
    }

    pub fn add_sphere(&mut self, radius: f32, segs: usize, rings: usize, xform: Mat4, color: [f32; 4]) {
        let segs = if self.smooth_boost { segs.clamp(8, 12) } else { segs };
        let rings = if self.smooth_boost { rings.clamp(5, 7) } else { rings };
        let mut prof = Vec::with_capacity(rings + 1);
        for i in 0..=rings {
            let t = (i as f32 / rings as f32) * PI - PI * 0.5;
            prof.push((t.cos().max(0.0005) * radius, t.sin() * radius));
        }
        self.add_lathe_exact(&prof, segs, xform, color);
    }

    pub fn add_torus(&mut self, major: f32, minor: f32, segs: usize, tube_segs: usize, xform: Mat4, color: [f32; 4]) {
        let segs = if self.smooth_boost { segs.clamp(12, 16) } else { segs };
        let tube_segs = if self.smooth_boost { tube_segs.clamp(5, 6) } else { tube_segs };
        let base = self.vertices.len() as u32;
        let cols = tube_segs + 1;
        for i in 0..=segs {
            let u = i as f32 / segs as f32;
            let a = u * TAU;
            let (sa, ca) = a.sin_cos();
            let center = Vec3::new(major * ca, 0.0, major * sa);
            for j in 0..=tube_segs {
                let v = j as f32 / tube_segs as f32;
                let b = v * TAU;
                let (sb, cb) = b.sin_cos();
                let n = Vec3::new(cb * ca, sb, cb * sa);
                let p = center + n * minor;
                let wp = xform.transform_point3(p);
                let wn = xform.transform_vector3(n).normalize_or_zero();
                self.vertices.push(Vertex {
                    pos: wp.to_array(),
                    normal: wn.to_array(),
                    uv: [u, v],
                    color,
                    bone: self.cur_bone,
                });
            }
        }
        for i in 0..segs {
            for j in 0..tube_segs {
                let i0 = base + (i * cols + j) as u32;
                let i1 = i0 + 1;
                let i2 = i0 + cols as u32;
                let i3 = i2 + 1;
                self.indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
            }
        }
    }

    /// True Sculpted Double-Edged Diamond-Cross-Section Sword Blade (with recessed fuller, ricasso & razor point!)
    pub fn add_sword_blade(
        &mut self,
        len: f32,
        base_w: f32,
        mid_w: f32,
        thickness: f32,
        xform: Mat4,
        color: [f32; 4],
    ) {
        let slices: &[(f32, f32, f32)] = &[
            (0.00, base_w * 0.90, thickness * 1.10),
            (0.14, base_w * 1.02, thickness * 0.98),
            (0.55, mid_w, thickness * 0.80),
            (0.84, mid_w * 0.62, thickness * 0.52),
        ];
        let ring_pts = |y: f32, w: f32, th: f32| -> [Vec3; 4] {
            [
                xform.transform_point3(Vec3::new(-w, y, 0.0)),   // Left razor edge
                xform.transform_point3(Vec3::new(0.0, y, th)),   // Front beveled ridge
                xform.transform_point3(Vec3::new(w, y, 0.0)),    // Right razor edge
                xform.transform_point3(Vec3::new(0.0, y, -th)),  // Back beveled ridge
            ]
        };
        for s in 0..(slices.len() - 1) {
            let r0 = ring_pts(slices[s].0 * len, slices[s].1, slices[s].2);
            let r1 = ring_pts(slices[s + 1].0 * len, slices[s + 1].1, slices[s + 1].2);
            for k in 0..4 {
                let kn = (k + 1) % 4;
                let n = (r0[kn] - r0[k]).cross(r1[k] - r0[k]).normalize_or_zero();
                self.push_quad(r0[k], r0[kn], r1[kn], r1[k], n, color);
            }
        }
        let r_last = ring_pts(slices[3].0 * len, slices[3].1, slices[3].2);
        let tip = xform.transform_point3(Vec3::new(0.0, len, 0.0));
        for k in 0..4 {
            let kn = (k + 1) % 4;
            self.push_tri(r_last[k], r_last[kn], tip, color);
        }
    }

    /// True AUTHENTIC Curved Saber / Corsair Cutlass / Shashka / Ottoman Kilij Blade!
    /// Curves BACKWARD (-Z) so the outer CONVEX edge (+Z) is the gleaming razor slashing belly
    /// and the inner CONCAVE edge (-Z) is the thick forged spine — with optional Ottoman yelmen flare near the tip!
    pub fn add_curved_saber_blade(
        &mut self,
        len: f32,
        base_w: f32,
        curve: f32,
        yelmen_boost: f32,
        thickness: f32,
        xform: Mat4,
        color: [f32; 4],
    ) {
        let segs = 16usize;
        let mut rings: Vec<[Vec3; 4]> = Vec::with_capacity(segs + 1);
        for i in 0..segs {
            let t = i as f32 / segs as f32;
            let y = t * len;
            // BACKWARD curve (-Z) -> true saber/cutlass/kilij convex belly on +Z!
            let z_off = -(t * t) * curve;
            let yelmen = if t > 0.55 {
                (((t - 0.55) / 0.45) * PI).sin() * yelmen_boost
            } else {
                0.0
            };
            let w = base_w * (1.0 - t * 0.18 + yelmen);
            let th = thickness * (1.0 - t * 0.45);
            rings.push([
                xform.transform_point3(Vec3::new(0.0, y, z_off + w)),          // Outer CONVEX razor cutting edge (+Z)
                xform.transform_point3(Vec3::new(th, y, z_off - w * 0.12)),    // Right fuller bevel
                xform.transform_point3(Vec3::new(0.0, y, z_off - w * 0.58)),   // Inner CONCAVE thick spine (-Z)
                xform.transform_point3(Vec3::new(-th, y, z_off - w * 0.12)),   // Left fuller bevel
            ]);
        }
        for s in 0..(rings.len() - 1) {
            let r0 = rings[s];
            let r1 = rings[s + 1];
            for k in 0..4 {
                let kn = (k + 1) % 4;
                let n = (r0[kn] - r0[k]).cross(r1[k] - r0[k]).normalize_or_zero();
                self.push_quad(r0[k], r0[kn], r1[kn], r1[k], n, color);
            }
        }
        let r_last = *rings.last().unwrap();
        // Swept clip-point tip curving cleanly back toward the concave spine!
        let tip = xform.transform_point3(Vec3::new(0.0, len * 1.03, -(curve * 1.18) - base_w * 0.10));
        for k in 0..4 {
            let kn = (k + 1) % 4;
            self.push_tri(r_last[k], r_last[kn], tip, color);
        }
    }

    /// Sculpted D-Guard / Cutlass Knuckle-Bow Basket Hilt wrapping around the forward (+Z) fingers!
    pub fn add_cutlass_hilt(&mut self, xform: Mat4, grip_col: [f32; 4], gold_col: [f32; 4]) {
        // Tapered leather-wrapped grip + flanged pommel cap
        self.add_cylinder(0.017, 0.019, 0.145, 8, xform * tr(0.0, -0.045, 0.0), grip_col);
        self.add_sphere(0.026, 8, 6, xform * tr(0.0, -0.125, 0.0), gold_col);
        // Sculpted curved guard plate & forward D-bow knuckle protector (+Z)
        self.add_box(Vec3::new(0.032, 0.014, 0.072), xform * tr(0.0, 0.032, 0.018), gold_col);
        let bow_pts: &[(f32, f32)] = &[
            (0.030, 0.078),
            (-0.005, 0.088),
            (-0.055, 0.082),
            (-0.105, 0.055),
            (-0.125, 0.012),
        ];
        for i in 0..(bow_pts.len() - 1) {
            let a = xform.transform_point3(Vec3::new(0.0, bow_pts[i].0, bow_pts[i].1));
            let b = xform.transform_point3(Vec3::new(0.0, bow_pts[i + 1].0, bow_pts[i + 1].1));
            self.add_limb_seg(a, b, 0.010, 0.010, gold_col);
        }
    }

    /// True Sculpted Gothic Crescent Halberd / Poleaxe Head (Bold Silhouette Visible from Every Angle!)
    pub fn add_halberd_head(&mut self, xform: Mat4, blade_col: [f32; 4], gold_col: [f32; 4]) {
        // Forged brass mounting socket + twin steel langets clasping the ashwood shaft
        self.add_cylinder(0.025, 0.023, 0.26, 8, xform, gold_col);
        self.add_torus(0.029, 0.008, 10, 5, xform * tr(0.0, 0.12, 0.0), gold_col);
        self.add_torus(0.029, 0.008, 10, 5, xform * tr(0.0, -0.12, 0.0), gold_col);
        // Broad diamond-section top thrusting spear blade
        self.add_sword_blade(0.36, 0.034, 0.022, 0.015, xform * tr(0.0, 0.11, 0.0), blade_col);
        // Bold Scalloped Crescent Axe Blade extending forward (+Z) with thick bevel spine!
        let axe_edge: &[(f32, f32)] = &[
            (0.02, 0.14), (0.11, 0.18), (0.19, 0.13), (0.22, 0.01), (0.19, -0.11), (0.11, -0.16), (0.02, -0.12),
        ];
        let axe_mid: &[(f32, f32)] = &[
            (0.02, 0.08), (0.06, 0.09), (0.09, 0.06), (0.10, 0.00), (0.09, -0.06), (0.06, -0.08), (0.02, -0.07),
        ];
        for i in 0..(axe_edge.len() - 1) {
            let (ez0, ey0) = axe_edge[i];
            let (ez1, ey1) = axe_edge[i + 1];
            let (mz0, my0) = axe_mid[i];
            let (mz1, my1) = axe_mid[i + 1];
            let e0 = xform.transform_point3(Vec3::new(0.0, ey0, ez0));
            let e1 = xform.transform_point3(Vec3::new(0.0, ey1, ez1));
            for side in [1.0f32, -1.0f32] {
                let s0 = xform.transform_point3(Vec3::new(side * 0.018, my0, mz0));
                let s1 = xform.transform_point3(Vec3::new(side * 0.018, my1, mz1));
                let r0 = xform.transform_point3(Vec3::new(side * 0.020, my0 * 0.8, 0.015));
                let r1 = xform.transform_point3(Vec3::new(side * 0.020, my1 * 0.8, 0.015));
                if side > 0.0 {
                    self.push_tri(s0, e0, e1, blade_col);
                    self.push_tri(s0, e1, s1, blade_col);
                    self.push_tri(r0, s0, s1, gold_col);
                    self.push_tri(r0, s1, r1, gold_col);
                } else {
                    self.push_tri(s0, e1, e0, blade_col);
                    self.push_tri(s0, s1, e1, blade_col);
                    self.push_tri(r0, s1, s0, gold_col);
                    self.push_tri(r0, r1, s1, gold_col);
                }
            }
        }
        // Curved Rear Armor-Piercing Crow's-Beak Fluke (-Z)
        let tip = xform.transform_point3(Vec3::new(0.0, -0.06, -0.18));
        let b0 = xform.transform_point3(Vec3::new(0.015, 0.055, -0.02));
        let b1 = xform.transform_point3(Vec3::new(-0.015, 0.055, -0.02));
        let b2 = xform.transform_point3(Vec3::new(-0.015, -0.015, -0.02));
        let b3 = xform.transform_point3(Vec3::new(0.015, -0.015, -0.02));
        self.push_tri(b0, tip, b1, blade_col);
        self.push_tri(b1, tip, b2, blade_col);
        self.push_tri(b2, tip, b3, blade_col);
        self.push_tri(b3, tip, b0, blade_col);
    }

    /// True Sculpted Two-Handed Gothic Claymore / Greatsword (Swept Quillons, Parrying Lugs, Teardrop Pommel & Diamond Blade!)
    pub fn add_greatsword(
        &mut self,
        blade_len: f32,
        xform: Mat4,
        blade_col: [f32; 4],
        gold_col: [f32; 4],
        grip_col: [f32; 4],
        core_col: [f32; 4],
    ) {
        // Two-handed leather-bound grip + wire ribs + faceted teardrop pommel
        self.add_cylinder(0.020, 0.022, 0.26, 8, xform * tr(0.0, -0.05, 0.0), grip_col);
        self.add_torus(0.024, 0.007, 10, 5, xform * tr(0.0, -0.05, 0.0), gold_col);
        self.add_sphere(0.038, 8, 6, xform * tr(0.0, -0.20, 0.0), gold_col);
        self.add_cone(0.024, 0.05, 6, xform * tr(0.0, -0.24, 0.0), gold_col);
        // Sculpted Swept Upward Gothic Crossguard Quillons with Quatrefoil Finials!
        self.add_box(Vec3::new(0.06, 0.024, 0.030), xform * tr(0.0, 0.085, 0.0), gold_col);
        for sx in [-1.0f32, 1.0] {
            let a = xform.transform_point3(Vec3::new(sx * 0.04, 0.085, 0.0));
            let b = xform.transform_point3(Vec3::new(sx * 0.20, 0.135, 0.0));
            self.add_limb_seg(a, b, 0.017, 0.012, gold_col);
            self.add_sphere(0.025, 7, 5, xform * tr(sx * 0.21, 0.140, 0.0), gold_col);
            // Zweihänder parrying lugs (ricasso hooks)
            self.add_cone(0.016, 0.075, 4, xform * tf(Vec3::new(sx * 0.055, 0.24, 0.0), Vec3::new(0.0, 0.0, -sx * 0.72), Vec3::ONE), blade_col);
        }
        // Broad Diamond-Section Tapered Blade + Recessed Fuller Channel (Forged Steel — ZERO Neon Lightsaber!)
        self.add_sword_blade(blade_len, 0.056, 0.040, 0.019, xform * tr(0.0, 0.095, 0.0), blade_col);
        self.add_box(Vec3::new(0.008, blade_len * 0.34, 0.020), xform * tr(0.0, 0.10 + blade_len * 0.30, 0.0), gold_col);
        let _ = core_col;
    }

    /// True Coiled Spiral Shepherd's Crozier Crook (270-degree open golden spiral + inner crystal cross!)
    pub fn add_crozier_head(&mut self, xform: Mat4, gold_col: [f32; 4], core_col: [f32; 4]) {
        let mut prev = xform.transform_point3(Vec3::new(0.0, 0.0, 0.0));
        let steps = 20usize;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let ang = -PI * 0.5 + t * PI * 1.72;
            let rad = 0.105 * (1.0 - t * 0.44);
            let cy = 0.115 + ang.sin() * rad;
            let cz = ang.cos() * rad;
            let cur = xform.transform_point3(Vec3::new(0.0, cy, cz));
            self.add_limb_seg(prev, cur, 0.018 * (1.0 - t * 0.35), 0.016 * (1.0 - t * 0.38), gold_col);
            prev = cur;
        }
        self.add_sphere(0.028, 7, 5, xform * tr(0.0, 0.115, 0.0), core_col);
        self.add_box(Vec3::new(0.010, 0.085, 0.010), xform * tr(0.0, 0.115, 0.0), gold_col);
        self.add_box(Vec3::new(0.010, 0.010, 0.068), xform * tr(0.0, 0.125, 0.0), gold_col);
    }

    /// True 4-Flanged Gothic Inquisitor War-Mace / Barbed Halberd Head!
    pub fn add_flanged_mace_head(&mut self, xform: Mat4, blade_col: [f32; 4], gold_col: [f32; 4], core_col: [f32; 4]) {
        self.add_cylinder(0.026, 0.028, 0.24, 8, xform, gold_col);
        self.add_sphere(0.052, 8, 6, xform, core_col);
        for k in 0..4 {
            let a = (k as f32 / 4.0) * TAU + PI * 0.25;
            let ft = xform * tf(Vec3::new(a.cos() * 0.065, 0.0, a.sin() * 0.065), Vec3::new(0.0, -a, 0.0), Vec3::ONE);
            self.add_box(Vec3::new(0.055, 0.115, 0.012), ft, blade_col);
            self.add_cone(0.024, 0.075, 4, xform * tf(Vec3::new(a.cos() * 0.12, 0.02, a.sin() * 0.12), Vec3::new(0.0, -a, -PI * 0.5), Vec3::ONE), blade_col);
        }
        self.add_sword_blade(0.32, 0.032, 0.020, 0.014, xform * tr(0.0, 0.10, 0.0), blade_col);
    }

    /// True Curved Medieval Heater / Kite Shield (tapered bottom point, arched steel boss, raised brass trim & cross!)
    pub fn add_heater_shield(
        &mut self,
        w: f32,
        h: f32,
        xform: Mat4,
        field_col: [f32; 4],
        rim_col: [f32; 4],
        core_col: [f32; 4],
    ) {
        let rows: &[(f32, f32)] = &[
            (0.50, 1.00),
            (0.22, 0.98),
            (-0.08, 0.84),
            (-0.34, 0.54),
            (-0.56, 0.08),
        ];
        let seg_x = if self.smooth_boost { 9usize } else { 6usize };
        let curve = 0.055;
        let thick = 0.018;
        for (face_s, col) in [(1.0f32, field_col), (-1.0f32, rim_col)] {
            for r in 0..(rows.len() - 1) {
                let (y0, w0) = (rows[r].0 * h, rows[r].1 * w);
                let (y1, w1) = (rows[r + 1].0 * h, rows[r + 1].1 * w);
                for ix in 0..seg_x {
                    let u0 = (ix as f32 / seg_x as f32) * 2.0 - 1.0;
                    let u1 = ((ix + 1) as f32 / seg_x as f32) * 2.0 - 1.0;
                    let z00 = (1.0 - u0 * u0) * curve + face_s * thick * 0.5;
                    let z01 = (1.0 - u1 * u1) * curve + face_s * thick * 0.5;
                    let a = xform.transform_point3(Vec3::new(u0 * w0, y0, z00));
                    let b = xform.transform_point3(Vec3::new(u1 * w0, y0, z01));
                    let c = xform.transform_point3(Vec3::new(u1 * w1, y1, z01));
                    let d = xform.transform_point3(Vec3::new(u0 * w1, y1, z00));
                    if face_s > 0.0 {
                        let n = (d - a).cross(b - a).normalize_or_zero();
                        self.push_quad(a, d, c, b, n, col);
                    } else {
                        let n = (b - a).cross(d - a).normalize_or_zero();
                        self.push_quad(a, b, c, d, n, col);
                    }
                }
            }
        }
        // Raised golden perimeter trim bar across top & heraldic cross + central steel umbo boss
        self.add_box(Vec3::new(w * 0.98, 0.016, 0.022), xform * tr(0.0, h * 0.49, curve * 0.5), rim_col);
        self.add_box(Vec3::new(0.018, h * 0.42, 0.016), xform * tr(0.0, 0.02, curve + 0.008), rim_col);
        self.add_box(Vec3::new(w * 0.72, 0.018, 0.016), xform * tr(0.0, h * 0.12, curve + 0.008), rim_col);
        self.add_sphere(0.036, 10, 6, xform * tr(0.0, h * 0.12, curve + 0.018), core_col);
    }

    fn add_limb_seg(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, col: [f32; 4]) {
        let d = b - a;
        let len = d.length();
        if len < 0.005 {
            return;
        }
        let mid = (a + b) * 0.5;
        let rot = Quat::from_rotation_arc(Vec3::Y, d / len);
        let m = Mat4::from_rotation_translation(rot, mid);
        let segs = if self.smooth_boost { 10 } else { 7 };
        self.add_cylinder(r0, r1, len, segs, m, col);
    }

    /// Articulated Armored Warrior Arm: Shoulder Pauldron -> Upper Rerebrace -> Elbow Couter -> Vambrace -> Gauntlet Fist!
    pub fn add_armored_arm(
        &mut self,
        shoulder: Vec3,
        elbow: Vec3,
        hand: Vec3,
        r_scale: f32,
        armor_col: [f32; 4],
        gold_col: [f32; 4],
        cloth_col: [f32; 4],
    ) {
        self.add_limb_seg(shoulder, elbow, 0.062 * r_scale, 0.052 * r_scale, armor_col);
        self.add_sphere(0.054 * r_scale, 7, 5, tr(elbow.x, elbow.y, elbow.z), gold_col);
        self.add_limb_seg(elbow, hand, 0.052 * r_scale, 0.042 * r_scale, cloth_col);
        self.add_sphere(0.050 * r_scale, 7, 5, tr(hand.x, hand.y, hand.z), armor_col);
    }

    // High-subdivision Curved Flowing Medieval Cape!
    // Pinned at shoulder clasp [0,0,0] (uv.y = 1.0 -> 0% wind), flared hem at -len (uv.y = 0.0 -> 100% GPU billowing!)
    pub fn add_flowing_cloak(
        &mut self,
        top_w: f32,
        bot_w: f32,
        len: f32,
        curve_depth: f32,
        tattered: bool,
        xform: Mat4,
        color: [f32; 4],
    ) {
        let (seg_x, seg_y) = if self.smooth_boost { (9usize, 10usize) } else { (6usize, 8usize) };
        let cols = seg_x + 1;

        for side in [1.0f32, -1.0f32] {
            let base = self.vertices.len() as u32;
            for iy in 0..=seg_y {
                let hang = iy as f32 / seg_y as f32;
                let v = 1.0 - hang;
                for ix in 0..=seg_x {
                    let u = ix as f32 / seg_x as f32;
                    let nx = (u - 0.5) * 2.0;
                    let half_w = (top_w + (bot_w - top_w) * hang.powf(0.85)) * 0.5;
                    let x = nx * half_w;
                    let extra = if tattered && hang > 0.72 {
                        ((u * PI * 5.0).sin() * 0.048 - nx.abs() * 0.032) * ((hang - 0.72) / 0.28)
                    } else if !tattered && hang > 0.75 {
                        (1.0 - nx * nx) * 0.048 * ((hang - 0.75) / 0.25)
                    } else {
                        0.0
                    };
                    let y = -(hang * len + extra);
                    let arch_z = (1.0 - nx * nx) * (-curve_depth * (0.55 + hang * 0.65));
                    let drape_z = -hang * (0.068 + len * 0.145) + (nx * PI * 2.0).cos() * 0.016 * hang;
                    let z = arch_z + drape_z + side * 0.005;
                    let n = Vec3::new(-nx * 0.35 * side, -0.15 * side, side).normalize_or_zero();
                    let wp = xform.transform_point3(Vec3::new(x, y, z));
                    let wn = xform.transform_vector3(n).normalize_or_zero();
                    self.vertices.push(Vertex {
                        pos: wp.to_array(),
                        normal: wn.to_array(),
                        uv: [u, v],
                        color,
                        bone: self.cur_bone,
                    });
                }
            }
            for iy in 0..seg_y {
                for ix in 0..seg_x {
                    let i0 = base + (iy * cols + ix) as u32;
                    let i1 = i0 + 1;
                    let i2 = i0 + cols as u32;
                    let i3 = i2 + 1;
                    if side > 0.0 {
                        self.indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
                    } else {
                        self.indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
                    }
                }
            }
        }
    }

    pub fn add_ring(&mut self, r_in: f32, r_out: f32, segs: usize, xform: Mat4, color: [f32; 4]) {
        let base = self.vertices.len() as u32;
        for i in 0..=segs {
            let u = i as f32 / segs as f32;
            let (sa, ca) = (u * TAU).sin_cos();
            let p_in = xform.transform_point3(Vec3::new(r_in * ca, 0.0, r_in * sa));
            let p_out = xform.transform_point3(Vec3::new(r_out * ca, 0.0, r_out * sa));
            let wn = xform.transform_vector3(Vec3::Y).normalize_or_zero();
            let bone = self.cur_bone;
            self.vertices.push(Vertex { pos: p_in.to_array(), normal: wn.to_array(), uv: [u, 0.0], color, bone });
            self.vertices.push(Vertex { pos: p_out.to_array(), normal: wn.to_array(), uv: [u, 1.0], color, bone });
        }
        for i in 0..segs {
            let i0 = base + (i * 2) as u32;
            self.indices.extend_from_slice(&[i0, i0 + 2, i0 + 1, i0 + 1, i0 + 2, i0 + 3]);
        }
    }
    /// Bake true 3D geometric crevice + height + cavity Ambient Occlusion into `Vertex.color[3]`!
    /// Encodes `mat_kind = floor(a)` and `ao = fract(a)` in `[0.22, 0.96]` so every triangle keeps exact
    /// material ID while smoothly interpolating true baked AO across polygons at ZERO per-frame GPU cost!
    pub fn bake_piece_ao(&mut self) {
        let n = self.vertices.len();
        if n == 0 {
            return;
        }
        // Subsample proxy points for ultra-fast <12ms startup hemisphere occlusion even on high-poly smooth pieces!
        let step = if n > 2400 { 6 } else if n > 1200 { 3 } else if n > 700 { 2 } else { 1 };
        let mut pts: Vec<Vec3> = Vec::with_capacity(n / step + 1);
        for i in (0..n).step_by(step) {
            pts.push(Vec3::from_array(self.vertices[i].pos));
        }
        let rad = 0.24f32;
        let rad_sq = rad * rad;
        for v in &mut self.vertices {
            let mat = v.color[3].round();
            if mat == MAT_EMISSIVE {
                v.color[3] = mat + 0.96;
                continue;
            }
            let p = Vec3::from_array(v.pos);
            let norm = Vec3::from_array(v.normal).normalize_or_zero();
            let mut occ = 0.0f32;
            for &q in &pts {
                let d = q - p;
                let d2 = d.length_squared();
                if d2 > 0.0004 && d2 < rad_sq {
                    let dist = d2.sqrt();
                    let align = d.dot(norm) / dist;
                    if align > 0.14 {
                        let falloff = 1.0 - (dist / rad);
                        occ += align * falloff * falloff;
                    }
                }
            }
            // Combine true geometric crevice occlusion + downward facing cavity + plinth grounding AO!
            let geom_ao = (1.0 - (occ * 0.095).min(0.60)).clamp(0.38, 1.0);
            let down_ao = 0.80 + 0.20 * (norm.y * 0.5 + 0.5);
            let base_ao = if p.y < 0.22 {
                0.70 + 0.30 * (p.y / 0.22).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let final_ao = (geom_ao * down_ao * base_ao).clamp(0.24, 0.96);
            v.color[3] = mat + final_ao;
        }
    }

    /// Bake fast architectural Ambient Occlusion into the static 3D Siege Valley world mesh!
    pub fn bake_world_ao(&mut self) {
        for v in &mut self.vertices {
            let mat = v.color[3].round();
            if mat == MAT_EMISSIVE || mat == MAT_WATER {
                v.color[3] = mat + 0.96;
                continue;
            }
            let p = Vec3::from_array(v.pos);
            let norm = Vec3::from_array(v.normal).normalize_or_zero();
            let r = (p.x * p.x + p.z * p.z).sqrt();
            // Downward overhang darkening (under table lip, castle battlements, archways, pine canopies)
            let overhang_ao = 0.64 + 0.36 * (norm.y * 0.5 + 0.5);
            // Plaza pedestal contact shadow under the central war-table!
            let under_table_ao = if p.y < -1.2 && p.y > -1.65 && r < 6.4 {
                0.48 + 0.52 * ((r - 3.6) / 2.8).clamp(0.0, 1.0)
            } else {
                1.0
            };
            // Ground-junction AO where columns, walls, castles & trees meet the plaza or meadow!
            let ground_y = if r < 12.2 { -1.46 } else { -2.86 };
            let h_above = (p.y - ground_y).max(0.0);
            let junction_ao = if norm.y.abs() < 0.75 && h_above < 1.35 {
                0.66 + 0.34 * (h_above / 1.35)
            } else {
                1.0
            };
            let final_ao = (overhang_ao * under_table_ao * junction_ao).clamp(0.26, 0.96);
            v.color[3] = mat + final_ao;
        }
    }
}

#[inline]
fn tf(pos: Vec3, rot_xyz: Vec3, scale: Vec3) -> Mat4 {
    Mat4::from_scale_rotation_translation(
        scale,
        Quat::from_euler(glam::EulerRot::YXZ, rot_xyz.y, rot_xyz.x, rot_xyz.z),
        pos,
    )
}

#[inline]
fn tr(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(x, y, z))
}

struct FactionColors {
    body: [f32; 4],
    armor: [f32; 4],
    dark_plate: [f32; 4],
    cloth: [f32; 4],
    cloak: [f32; 4],
    gold: [f32; 4],
    blade: [f32; 4],
    wood: [f32; 4],
    core: [f32; 4],
    skin: [f32; 4],
}

fn faction_colors(color: Color) -> FactionColors {
    match color {
        Color::White => FactionColors {
            // AGATHA KNIGHTS — Authentic Chivalry II Royal Azure-Cobalt Blue, Gleaming Gothic Silver Plate, Warm Ivory & Royal Gold!
            body: [0.92, 0.90, 0.86, MAT_MATTE],
            armor: [0.87, 0.90, 0.95, MAT_STEEL_GLINT],
            dark_plate: [0.58, 0.63, 0.72, MAT_STEEL_GLINT],
            cloth: [0.11, 0.38, 0.82, MAT_MATTE],
            cloak: [1.0, 1.0, 1.0, MAT_CLOAK_AGATHA],
            gold: [0.88, 0.70, 0.28, MAT_GOLD_GLINT],
            blade: [0.90, 0.93, 0.97, MAT_DAMASCUS_BLADE],
            wood: [0.42, 0.27, 0.16, MAT_WOOD_TIMBER],
            core: [0.12, 0.36, 0.78, MAT_GOLD_GLINT],
            skin: [0.87, 0.73, 0.61, MAT_MATTE],
        },
        Color::Black => FactionColors {
            // MASON ORDER — Forged Charcoal-Obsidian Iron, Gunmetal Steel, Deep War-Crimson, Burnished War-Bronze & Garnet!
            body: [0.11, 0.115, 0.135, MAT_MATTE],
            armor: [0.20, 0.21, 0.25, MAT_STEEL_GLINT],
            dark_plate: [0.12, 0.125, 0.150, MAT_STEEL_GLINT],
            cloth: [0.64, 0.08, 0.09, MAT_MATTE],
            cloak: [1.0, 1.0, 1.0, MAT_CLOAK_MASON],
            gold: [0.80, 0.48, 0.20, MAT_GOLD_GLINT],
            blade: [0.68, 0.73, 0.82, MAT_DAMASCUS_BLADE],
            wood: [0.26, 0.16, 0.10, MAT_WOOD_TIMBER],
            core: [0.62, 0.07, 0.08, MAT_GOLD_GLINT],
            skin: [0.78, 0.60, 0.46, MAT_MATTE],
        },
    }
}

/// Heavy Heroic Grounded Medieval Warrior Legs (Muscular Armored Cuisses, Chainmail Skirt, Poleyns, Heavy Greaves & Sabatons — ZERO Stick Figures!)
fn add_biped_legs(m: &mut MeshData, hip_y: f32, sep: f32, scale: f32, stance_z: f32, baggy_shalwar: bool, fc: &FactionColors) {
    m.reset_bone();
    // Substantial armored pelvis + chainmail hauberk skirt bridging waist cleanly to upper thighs (eliminates puppet gap!)
    m.add_elliptical_lathe(
        &[
            (0.0, 0.0, hip_y - 0.14 * scale),
            (sep * 1.48, 0.096 * scale, hip_y - 0.11 * scale),
            (sep * 1.42, 0.092 * scale, hip_y - 0.02 * scale),
            (sep * 1.44, 0.094 * scale, hip_y + 0.05 * scale),
            (0.0, 0.0, hip_y + 0.07 * scale),
        ],
        12,
        Mat4::IDENTITY,
        if baggy_shalwar { fc.body } else { fc.dark_plate },
    );

    let knee_y = hip_y * 0.51;
    let ankle_y = 0.074 * scale;

    for (idx, sx) in [-1.0f32, 1.0].iter().enumerate() {
        let foot_z = if idx == 0 { stance_z } else { -stance_z * 0.85 };
        let knee_z = foot_z * 0.60 + 0.028 * scale;
        let hip = Vec3::new(sx * sep * 0.68, hip_y, 0.0);
        let knee = Vec3::new(sx * sep * 0.74, knee_y, knee_z);
        let ankle = Vec3::new(sx * sep * 0.78, ankle_y, foot_z);
        m.set_bone(if idx == 0 { BONE_LEFT_LEG } else { BONE_RIGHT_LEG }, hip);

        if baggy_shalwar {
            // Authentic 16th-century Barbary Corsair pleated shalwar trousers tucked into heavy cuffed leather sea-boots!
            let mid_thigh = hip.lerp(knee, 0.52);
            m.add_elliptical_lathe(
                &[
                    (0.0, 0.0, knee.y - 0.02 * scale),
                    (0.068 * scale, 0.070 * scale, knee.y + 0.02 * scale),
                    (0.098 * scale, 0.094 * scale, mid_thigh.y),
                    (0.082 * scale, 0.082 * scale, hip.y),
                    (0.0, 0.0, hip.y + 0.02 * scale),
                ],
                10,
                tr(mid_thigh.x, 0.0, mid_thigh.z * 0.5),
                fc.body,
            );
            m.add_limb_seg(knee, ankle, 0.056 * scale, 0.044 * scale, fc.wood);
            m.add_torus(0.058 * scale, 0.014 * scale, 10, 5, tr(knee.x, knee.y - 0.01 * scale, knee.z), fc.gold);
        } else {
            // Heavy Heroic 15th-Century Gothic Armored Cuisse + Contoured Poleyn + Muscular Steel Greave!
            m.add_limb_seg(hip, knee, 0.072 * scale, 0.056 * scale, fc.armor);
            m.add_sphere(0.056 * scale, 8, 6, tr(knee.x, knee.y, knee.z + 0.014 * scale), fc.gold);
            m.add_limb_seg(knee, ankle, 0.054 * scale, 0.042 * scale, fc.armor);
            m.add_torus(0.045 * scale, 0.010 * scale, 10, 4, tr(ankle.x, ankle_y + 0.012 * scale, ankle.z), fc.gold);
        }

        // Grounded Broad Armored Sabaton / Leather War-Boot resting flat at y = 0.0!
        let foot_yaw = sx * 0.14;
        let boot_h = 0.032 * scale;
        let boot_tf = tf(
            Vec3::new(ankle.x, boot_h, ankle.z + 0.034 * scale),
            Vec3::new(0.0, foot_yaw, 0.0),
            Vec3::ONE,
        );
        m.add_box(Vec3::new(0.046 * scale, boot_h, 0.080 * scale), boot_tf, if baggy_shalwar { fc.wood } else { fc.dark_plate });
        m.add_cone(0.042 * scale, 0.072 * scale, 6, boot_tf * tf(Vec3::new(0.0, -0.004 * scale, 0.102 * scale), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), if baggy_shalwar { fc.wood } else { fc.armor });
    }
}

/// Heavy Heroic 15th-Century Gothic Plate Cuirass (Broad Armored Chest, High Standing Gorget Collar Covering Neck, Articulated Faulds & Tassets!)
fn add_gothic_cuirass(m: &mut MeshData, y_base: f32, scale: f32, is_w: bool, fc: &FactionColors) {
    m.add_elliptical_lathe(
        &[
            (0.0, 0.0, y_base - 0.02 * scale),
            (0.132 * scale, 0.096 * scale, y_base + 0.01 * scale),
            (0.108 * scale, 0.084 * scale, y_base + 0.11 * scale),
            (0.152 * scale, 0.112 * scale, y_base + 0.27 * scale),
            (0.172 * scale, 0.118 * scale, y_base + 0.37 * scale), // Broad heroic armored shoulders
            (0.138 * scale, 0.098 * scale, y_base + 0.43 * scale), // Sloped armored gorget
            (0.086 * scale, 0.082 * scale, y_base + 0.49 * scale), // High standing steel neck-guard (no toothpick neck!)
            (0.0, 0.0, y_base + 0.50 * scale),
        ],
        16,
        Mat4::IDENTITY,
        if is_w { fc.armor } else { fc.dark_plate },
    );
    // Central breastplate keel ridge (tapul)
    m.add_cone(
        0.024 * scale,
        0.24 * scale,
        4,
        tf(Vec3::new(0.0, y_base + 0.28 * scale, 0.116 * scale), Vec3::new(-0.08, 0.0, 0.0), Vec3::ONE),
        fc.gold,
    );
    // Tight Steel Gorget Rim + Cloak Clasps
    m.add_torus(0.088 * scale, 0.018 * scale, 14, 5, tr(0.0, y_base + 0.47 * scale, 0.0), fc.gold);
    for sx in [-1.0f32, 1.0] {
        m.add_sphere(0.020 * scale, 6, 5, tr(sx * 0.112 * scale, y_base + 0.40 * scale, 0.086 * scale), fc.gold);
    }
    // Articulated Waist Fauld Lames + Heavy Embossed Belt
    for k in 0..2 {
        let fy = y_base + (0.04 + k as f32 * 0.06) * scale;
        m.add_elliptical_lathe(
            &[
                (0.122 * scale, 0.092 * scale, fy - 0.018 * scale),
                (0.128 * scale, 0.096 * scale, fy),
                (0.120 * scale, 0.090 * scale, fy + 0.018 * scale),
            ],
            14,
            Mat4::IDENTITY,
            if k == 1 { fc.gold } else { fc.armor },
        );
    }
    m.add_box(Vec3::new(0.032 * scale, 0.028 * scale, 0.018 * scale), tr(0.0, y_base + 0.10 * scale, 0.098 * scale), fc.gold);
    // Overlapping Armored Thigh Tassets + Heraldic Surcoat Tabard
    for sx in [-1.0f32, 1.0] {
        m.add_box(
            Vec3::new(0.064 * scale, 0.115 * scale, 0.018 * scale),
            tf(Vec3::new(sx * 0.104 * scale, y_base - 0.04 * scale, 0.068 * scale), Vec3::new(-0.14, sx * 0.34, -sx * 0.08), Vec3::ONE),
            fc.armor,
        );
    }
    m.add_box(Vec3::new(0.062 * scale, 0.155 * scale, 0.016 * scale), tr(0.0, y_base - 0.05 * scale, 0.094 * scale), fc.cloth);
    m.add_box(Vec3::new(0.066 * scale, 0.015 * scale, 0.018 * scale), tr(0.0, y_base - 0.20 * scale, 0.094 * scale), fc.gold);
    // Left-hip Sword Scabbard
    let sc_tf = tf(Vec3::new(-0.145 * scale, y_base + 0.02 * scale, -0.01 * scale), Vec3::new(-0.42, 0.0, 0.18), Vec3::ONE);
    m.add_cylinder(0.012 * scale, 0.016 * scale, 0.26 * scale, 6, sc_tf, fc.wood);
    m.add_sphere(0.018 * scale, 6, 4, sc_tf * tr(0.0, 0.14 * scale, 0.0), fc.gold);
}

/// Contoured Heavy Multi-Lame Gothic Shoulder Pauldrons
fn add_layered_pauldrons(m: &mut MeshData, y: f32, sep: f32, scale: f32, has_besagew: bool, fc: &FactionColors) {
    for sx in [-1.0f32, 1.0] {
        m.add_elliptical_lathe(
            &[
                (0.070 * scale, 0.064 * scale, -0.062 * scale),
                (0.086 * scale, 0.078 * scale, 0.0),
                (0.074 * scale, 0.066 * scale, 0.048 * scale),
                (0.0, 0.0, 0.066 * scale),
            ],
            10,
            tf(Vec3::new(sx * (sep + 0.014 * scale), y, 0.0), Vec3::new(0.0, 0.0, -sx * 0.56), Vec3::ONE),
            fc.armor,
        );
        m.add_torus(
            0.074 * scale,
            0.012 * scale,
            12,
            4,
            tf(Vec3::new(sx * (sep + 0.030 * scale), y - 0.038 * scale, 0.0), Vec3::new(0.0, 0.0, -sx * 0.56), Vec3::ONE),
            fc.gold,
        );
        if has_besagew {
            m.add_cylinder(
                0.040 * scale,
                0.040 * scale,
                0.012 * scale,
                8,
                tf(Vec3::new(sx * (sep - 0.022 * scale), y - 0.025 * scale, 0.076 * scale), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE),
                fc.gold,
            );
        }
    }
}

/// Seated Heroic Human Head & Armored/Coifed Neck (ZERO Toothpick Bobblehead Gap!)
fn add_sculpted_head(m: &mut MeshData, y: f32, scale: f32, fc: &FactionColors) {
    // Solid armored mail coif / muscular neck bridging seamlessly into gorget collar!
    m.add_cylinder(0.064 * scale, 0.052 * scale, 0.110 * scale, 10, tr(0.0, y - 0.072 * scale, 0.0), fc.dark_plate);
    m.add_elliptical_lathe(
        &[
            (0.0, 0.0, y - 0.058 * scale),
            (0.048 * scale, 0.056 * scale, y - 0.040 * scale),
            (0.066 * scale, 0.072 * scale, y + 0.004 * scale),
            (0.070 * scale, 0.076 * scale, y + 0.044 * scale),
            (0.056 * scale, 0.062 * scale, y + 0.076 * scale),
            (0.0, 0.0, y + 0.088 * scale),
        ],
        12,
        Mat4::IDENTITY,
        fc.skin,
    );
    m.add_cone(0.010 * scale, 0.026 * scale, 4, tf(Vec3::new(0.0, y + 0.006 * scale, 0.076 * scale), Vec3::new(PI * 0.46, 0.0, 0.0), Vec3::ONE), fc.skin);
    let eye_col = [0.06, 0.06, 0.08, MAT_MATTE];
    for sx in [-0.025f32, 0.025] {
        m.add_sphere(0.008 * scale, 5, 4, tr(sx * scale, y + 0.018 * scale, 0.068 * scale), eye_col);
    }
}

/// Sculpted Heroic Warrior Beard & Sweeping Mustache
fn add_warrior_beard(m: &mut MeshData, y: f32, scale: f32, full: bool, col: [f32; 4]) {
    for sx in [-1.0f32, 1.0] {
        m.add_box(
            Vec3::new(0.028 * scale, 0.009 * scale, 0.011 * scale),
            tf(Vec3::new(sx * 0.022 * scale, y - 0.016 * scale, 0.066 * scale), Vec3::new(0.0, 0.0, -sx * 0.24), Vec3::ONE),
            col,
        );
    }
    if full {
        m.add_cone(
            0.042 * scale,
            0.088 * scale,
            7,
            tf(Vec3::new(0.0, y - 0.056 * scale, 0.048 * scale), Vec3::new(PI + 0.20, 0.0, 0.0), Vec3::ONE),
            col,
        );
    }
}

/// Authentic 15th-Century German Tail-Sallet Helmet + Chin Bevor (Sleek Aerodynamic Skull + Sweeping Rear Neck-Tail!)
fn add_tail_sallet_helm(m: &mut MeshData, head_y: f32, scale: f32, fc: &FactionColors) {
    // Sleek oval steel helmet bowl
    m.add_elliptical_lathe(
        &[
            (0.078 * scale, 0.088 * scale, head_y + 0.010 * scale),
            (0.080 * scale, 0.092 * scale, head_y + 0.046 * scale),
            (0.064 * scale, 0.074 * scale, head_y + 0.088 * scale),
            (0.0, 0.0, head_y + 0.105 * scale),
        ],
        14,
        Mat4::IDENTITY,
        fc.armor,
    );
    // Iconic German Gothic sweeping rear lobster-tail neck guard sloping cleanly back (-Z)!
    m.add_box(
        Vec3::new(0.066 * scale, 0.016 * scale, 0.088 * scale),
        tf(Vec3::new(0.0, head_y - 0.012 * scale, -0.096 * scale), Vec3::new(0.46, 0.0, 0.0), Vec3::ONE),
        fc.armor,
    );
    m.add_box(
        Vec3::new(0.054 * scale, 0.012 * scale, 0.060 * scale),
        tf(Vec3::new(0.0, head_y - 0.042 * scale, -0.145 * scale), Vec3::new(0.54, 0.0, 0.0), Vec3::ONE),
        fc.gold,
    );
    // Angular forward visor brow + dark shadowed eye-slit + chin Bevor throat plate!
    m.add_box(Vec3::new(0.076 * scale, 0.020 * scale, 0.038 * scale), tf(Vec3::new(0.0, head_y + 0.028 * scale, 0.080 * scale), Vec3::new(0.24, 0.0, 0.0), Vec3::ONE), fc.armor);
    m.add_box(Vec3::new(0.056 * scale, 0.011 * scale, 0.018 * scale), tr(0.0, head_y + 0.014 * scale, 0.084 * scale), [0.05, 0.05, 0.07, MAT_MATTE]);
    m.add_box(Vec3::new(0.068 * scale, 0.048 * scale, 0.046 * scale), tf(Vec3::new(0.0, head_y - 0.034 * scale, 0.064 * scale), Vec3::new(-0.20, 0.0, 0.0), Vec3::ONE), fc.dark_plate);
    // Dorsal forged brass helmet comb ridge
    m.add_box(Vec3::new(0.010 * scale, 0.032 * scale, 0.110 * scale), tr(0.0, head_y + 0.095 * scale, -0.012 * scale), fc.gold);
}

/// Authentic Historical Anatomical Warhorse (15th-c. Armored Destrier OR Agile Steppe Horse — True Equine Anatomy!)
fn add_anatomical_horse(m: &mut MeshData, is_destrier: bool, fc: &FactionColors) {
    let horse_coat = if is_destrier {
        [0.95, 0.94, 0.91, MAT_MATTE] // Noble dapple-white Agatha Destrier
    } else {
        [0.10, 0.085, 0.085, MAT_MATTE] // Sleek jet-black Steppe Stallion
    };
    let mane_col = if is_destrier { [0.76, 0.74, 0.70, MAT_MATTE] } else { [0.04, 0.04, 0.05, MAT_MATTE] };

    // 1. Sculpted Muscular Equine Barrel (Elliptical cross-section: deeper vertically than horizontally, tapered waist, broad chest & powerful croup!)
    m.set_bone(BONE_TORSO, Vec3::new(0.0, 0.50, 0.0));
    m.add_elliptical_lathe(
        &[
            (0.0, 0.0, -0.34),
            (0.115, 0.140, -0.27), // Rounded muscular hindquarters (croup)
            (0.128, 0.154, -0.15), // Powerful haunches
            (0.112, 0.136,  0.00), // Lean ribcage / barrel waist
            (0.126, 0.156,  0.16), // Deep athletic chest / withers
            (0.108, 0.132,  0.27), // Pectoral breast
            (0.0, 0.0,  0.33),
        ],
        14,
        tf(Vec3::new(0.0, 0.50, 0.0), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE),
        horse_coat,
    );

    // 2. Barding / Heraldic Caparison & High-Cantle Medieval War-Saddle!
    if is_destrier {
        // Steel Peytral Chest Armor + Embossed Royal Gold Cross Medallion + Draped Royal Cobalt Caparison Skirt!
        m.add_elliptical_lathe(
            &[
                (0.134, 0.162, 0.10),
                (0.124, 0.146, 0.25),
                (0.084, 0.100, 0.32),
                (0.0, 0.0, 0.34),
            ],
            14,
            tf(Vec3::new(0.0, 0.50, 0.0), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE),
            fc.armor,
        );
        m.add_torus(0.128, 0.011, 14, 5, tf(Vec3::new(0.0, 0.50, 0.22), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.gold);
        m.add_box(Vec3::new(0.014, 0.075, 0.014), tr(0.0, 0.50, 0.335), fc.gold);
        m.add_box(Vec3::new(0.056, 0.014, 0.014), tr(0.0, 0.51, 0.335), fc.gold);
        // Flowing front & flank cloth caparison skirts with gilded scalloped hem
        for sx in [-1.0f32, 1.0] {
            m.add_box(Vec3::new(0.018, 0.155, 0.28), tr(sx * 0.136, 0.42, -0.02), fc.cloth);
            m.add_box(Vec3::new(0.022, 0.018, 0.29), tr(sx * 0.138, 0.265, -0.02), fc.gold);
        }
        m.add_box(Vec3::new(0.125, 0.135, 0.020), tf(Vec3::new(0.0, 0.36, 0.31), Vec3::new(-0.18, 0.0, 0.0), Vec3::ONE), fc.cloth);
        m.add_box(Vec3::new(0.128, 0.018, 0.022), tf(Vec3::new(0.0, 0.23, 0.33), Vec3::new(-0.18, 0.0, 0.0), Vec3::ONE), fc.gold);
    } else {
        // Agile Steppe Cossack Embroidered Crimson Saddle-Cloth (Cheprak) + Brass-Studded Crimson Breastcollar!
        m.add_torus(0.126, 0.012, 14, 5, tf(Vec3::new(0.0, 0.50, 0.22), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.cloth);
        for bx in [-0.075f32, 0.0, 0.075] {
            m.add_sphere(0.018, 6, 5, tr(bx, 0.48, 0.32 - bx.abs() * 0.55), fc.gold);
        }
        for sx in [-1.0f32, 1.0] {
            m.add_box(Vec3::new(0.016, 0.115, 0.23), tr(sx * 0.144, 0.47, -0.02), fc.cloth);
            m.add_box(Vec3::new(0.018, 0.015, 0.24), tr(sx * 0.146, 0.355, -0.02), fc.gold);
        }
    }
    // High-Pommel & High-Cantle Medieval War-Saddle
    m.add_box(Vec3::new(0.105, 0.045, 0.036), tf(Vec3::new(0.0, 0.67, -0.13), Vec3::new(-0.24, 0.0, 0.0), Vec3::ONE), fc.gold);
    m.add_box(Vec3::new(0.098, 0.042, 0.034), tf(Vec3::new(0.0, 0.66, 0.12), Vec3::new(0.20, 0.0, 0.0), Vec3::ONE), fc.gold);
    // Flowing 4-Segment GPU-Animated Tapered Horsehair Tail (swishes organically at idle & streams heroically during gallop!)
    let tail_pivot = Vec3::new(0.0, 0.54, -0.32);
    m.set_bone(BONE_TAIL, tail_pivot);
    let tail_pts = [
        tail_pivot,
        Vec3::new(0.0, 0.48, -0.38),
        Vec3::new(0.0, 0.36, -0.42),
        Vec3::new(0.0, 0.24, -0.45),
        Vec3::new(0.0, 0.14, -0.47),
    ];
    m.add_limb_seg(tail_pts[0], tail_pts[1], 0.036, 0.046, mane_col);
    m.add_limb_seg(tail_pts[1], tail_pts[2], 0.046, 0.042, mane_col);
    m.add_limb_seg(tail_pts[2], tail_pts[3], 0.042, 0.026, mane_col);
    m.add_limb_seg(tail_pts[3], tail_pts[4], 0.026, 0.008, mane_col);
    m.set_bone(BONE_TORSO, Vec3::new(0.0, 0.50, 0.0));

    // 3. 4 True Articulated Equine Legs (Forearm/Gaskin -> Knee/Hock -> Slender Cannon Bone -> Angled Fetlock -> Iron-Shod Hoof at y = 0.0!)
    // Front legs: left striding gracefully forward, right planted firmly
    for (lx, stride_z, lift_y) in [(-0.088f32, 0.085f32, 0.015f32), (0.088f32, -0.025f32, 0.0f32)] {
        let shoulder = Vec3::new(lx, 0.48, 0.20);
        m.set_bone(if lx < 0.0 { BONE_LEFT_LEG } else { BONE_RIGHT_LEG }, shoulder);
        let knee = Vec3::new(lx, 0.26 + lift_y, 0.21 + stride_z * 0.65);
        let fetlock = Vec3::new(lx, 0.085 + lift_y, 0.20 + stride_z * 0.90);
        let hoof = Vec3::new(lx, 0.025, 0.22 + stride_z);
        m.add_limb_seg(shoulder, knee, 0.044, 0.028, horse_coat);
        m.add_sphere(0.028, 7, 5, tr(knee.x, knee.y, knee.z), if is_destrier { fc.armor } else { horse_coat });
        m.add_limb_seg(knee, fetlock, 0.024, 0.020, horse_coat);
        m.add_limb_seg(fetlock, hoof, 0.020, 0.026, horse_coat);
        m.add_cylinder(0.034, 0.026, 0.046, 8, tr(hoof.x, 0.023, hoof.z), fc.dark_plate);
    }
    // Hind legs: true backward-angled equine hock joint (diagonal equine gallop pairing!)
    for (lx, stride_z) in [(-0.090f32, -0.055f32), (0.090f32, 0.055f32)] {
        let hip = Vec3::new(lx, 0.49, -0.21);
        m.set_bone(if lx < 0.0 { BONE_RIGHT_LEG } else { BONE_LEFT_LEG }, hip);
        let stifle = Vec3::new(lx, 0.36, -0.17 + stride_z * 0.3);
        let hock = Vec3::new(lx, 0.23, -0.27 + stride_z * 0.6);
        let fetlock = Vec3::new(lx, 0.085, -0.24 + stride_z * 0.9);
        let hoof = Vec3::new(lx, 0.025, -0.22 + stride_z);
        m.add_limb_seg(hip, stifle, 0.056, 0.040, horse_coat);
        m.add_limb_seg(stifle, hock, 0.038, 0.026, horse_coat);
        m.add_limb_seg(hock, fetlock, 0.024, 0.020, horse_coat);
        m.add_limb_seg(fetlock, hoof, 0.020, 0.026, horse_coat);
        m.add_cylinder(0.034, 0.026, 0.046, 8, tr(hoof.x, 0.023, hoof.z), fc.dark_plate);
    }

    // 4. Muscular Arched Equine Neck + Articulated Crinet Plates (Destrier) or Flowing Steppe Mane + Sculpted Elongated Horse Head & Chanfron!
    m.set_bone(BONE_HEAD, Vec3::new(0.0, 0.62, 0.22));
    let neck_tf = tf(Vec3::new(0.0, 0.72, 0.25), Vec3::new(0.36, 0.0, 0.0), Vec3::ONE);
    m.add_elliptical_lathe(
        &[
            (0.092, 0.118, -0.19),
            (0.076, 0.102, -0.04),
            (0.058, 0.078,  0.11),
            (0.046, 0.058,  0.22),
        ],
        12,
        neck_tf,
        horse_coat,
    );
    for k in 0..5 {
        let fy = 0.60 + k as f32 * 0.062;
        let fz = 0.21 + k as f32 * 0.024;
        if is_destrier {
            // Overlapping articulated steel Crinet neck lames!
            m.add_box(Vec3::new(0.058 - k as f32 * 0.005, 0.024, 0.056), tf(Vec3::new(0.0, fy, fz - 0.055), Vec3::new(0.36, 0.0, 0.0), Vec3::ONE), if k == 4 { fc.gold } else { fc.armor });
        } else {
            // Wild flowing Steppe Stallion mane tufts!
            m.add_cone(0.026, 0.11, 5, tf(Vec3::new(0.0, fy + 0.02, fz - 0.088), Vec3::new(-0.98, 0.0, 0.0), Vec3::ONE), mane_col);
        }
    }
    // Sculpted Elongated Triangular Equine Skull & Tapered Muzzle (TRUE horse profile, NOT a blunt tube!)
    let head_tf = tf(Vec3::new(0.0, 0.89, 0.34), Vec3::new(1.26, 0.0, 0.0), Vec3::ONE);
    m.add_elliptical_lathe(
        &[
            (0.0, 0.0, -0.09),
            (0.052, 0.068, -0.05), // Cheek jowl & poll
            (0.046, 0.056,  0.04), // Bridge of nose
            (0.032, 0.038,  0.14), // Tapered muzzle
            (0.024, 0.028,  0.18), // Nostrils / lips
            (0.0, 0.0,  0.20),
        ],
        10,
        head_tf,
        horse_coat,
    );
    // Pointed Alert Equine Ears!
    for ex in [-0.034f32, 0.034] {
        m.add_cone(0.015, 0.075, 5, tf(Vec3::new(ex, 0.99, 0.28), Vec3::new(0.10, 0.0, -ex * 3.2), Vec3::ONE), horse_coat);
    }
    if is_destrier {
        // Authentic 15th-century Steel Chanfron face-plate with central deflecting ridge & brow spike!
        m.add_box(Vec3::new(0.042, 0.016, 0.135), tf(Vec3::new(0.0, 0.91, 0.39), Vec3::new(0.46, 0.0, 0.0), Vec3::ONE), fc.armor);
        m.add_box(Vec3::new(0.010, 0.022, 0.120), tf(Vec3::new(0.0, 0.92, 0.39), Vec3::new(0.46, 0.0, 0.0), Vec3::ONE), fc.gold);
        m.add_cone(0.014, 0.085, 5, tf(Vec3::new(0.0, 0.96, 0.42), Vec3::new(0.88, 0.0, 0.0), Vec3::ONE), fc.gold);
    }
    // Horse eyes & golden bridle bit rings
    for ex in [-0.045f32, 0.045] {
        m.add_sphere(0.011, 5, 4, tr(ex, 0.91, 0.36), [0.06, 0.06, 0.08, MAT_MATTE]);
        m.add_torus(0.016, 0.004, 8, 4, tf(Vec3::new(ex * 0.72, 0.80, 0.48), Vec3::new(0.0, PI * 0.5, 0.0), Vec3::ONE), fc.gold);
    }
}

// Build complete, historically accurate 1:7.2 anatomical Agatha (White) & Mason (Black) 3D Medieval Units (ZERO cartoon proportions or round chess bases!)
pub fn build_piece_mesh(kind: PieceKind, color: Color) -> MeshData {
    let mut m = MeshData::new();
    m.smooth_boost = true; // High-poly smooth curved lathes, 14-seg limbs, 12x14 cloaks & 16-seg curved blades!
    let fc = faction_colors(color);
    let is_w = color == Color::White;
    let sable_fur = [0.15, 0.10, 0.08, MAT_MATTE];
    let ermine_fur = [0.95, 0.93, 0.89, MAT_MATTE];

    match kind {
        PieceKind::Pawn => {
            if is_w {
                // AGATHA WHITE PAWN — 15th-Century Western European Man-at-Arms / Swiss Halberdier!
                // Slender 1:7.2 Gothic proportions, German Tail-Sallet + Chin Bevor, Curved Heater Shield & Grounded Halberd!
                add_biped_legs(&mut m, 0.56, 0.086, 0.94, 0.052, false, &fc);
                m.set_bone(BONE_TORSO, Vec3::new(0.0, 0.56, 0.0));
                add_gothic_cuirass(&mut m, 0.54, 0.92, true, &fc);
                add_layered_pauldrons(&mut m, 0.87, 0.150, 0.92, false, &fc);
                m.add_flowing_cloak(0.20, 0.34, 0.56, 0.06, false, tr(0.0, 0.91, -0.095), fc.cloak);
                m.set_bone(BONE_HEAD, Vec3::new(0.0, 0.94, 0.0));
                add_sculpted_head(&mut m, 1.00, 0.96, &fc);
                add_tail_sallet_helm(&mut m, 1.00, 1.00, &fc);
                // Short royal cobalt crest plume trailing behind the sallet tail + waist belt pouch
                m.add_cone(0.022, 0.13, 6, tf(Vec3::new(0.0, 1.09, -0.09), Vec3::new(-1.05, 0.0, 0.0), Vec3::ONE), fc.cloth);
                m.add_box(Vec3::new(0.032, 0.042, 0.024), tr(0.115, 0.56, 0.04), fc.wood);
                // Left Arm holding Curved Gothic Heater Shield
                m.set_bone(BONE_LEFT_ARM, Vec3::new(-0.15, 0.86, 0.0));
                let sh_hand = Vec3::new(-0.15, 0.72, 0.14);
                m.add_armored_arm(Vec3::new(-0.15, 0.86, 0.0), Vec3::new(-0.20, 0.75, 0.05), sh_hand, 0.78, fc.armor, fc.gold, fc.cloth);
                let sh_tf = tf(Vec3::new(-0.15, 0.72, 0.20), Vec3::new(-0.06, -0.32, 0.05), Vec3::ONE);
                m.add_heater_shield(0.145, 0.36, sh_tf, fc.cloth, fc.gold, fc.core);
                // Right Arm gripping Ashwood Swiss Halberd resting directly on y = 0.0 (+ royal cobalt-gold tassel!)
                m.set_bone(BONE_RIGHT_ARM, Vec3::new(0.15, 0.86, 0.0));
                let wp_hand = Vec3::new(0.20, 0.78, 0.10);
                m.add_armored_arm(Vec3::new(0.15, 0.86, 0.0), Vec3::new(0.21, 0.75, 0.04), wp_hand, 0.78, fc.armor, fc.gold, fc.cloth);
                m.add_cylinder(0.015, 0.013, 1.38, 8, tr(0.20, 0.73, 0.10), fc.wood);
                m.add_cone(0.020, 0.075, 6, tr(0.20, 0.038, 0.10), fc.gold);
                m.add_torus(0.022, 0.008, 8, 4, tr(0.20, 1.28, 0.10), fc.gold);
                m.add_cone(0.024, 0.10, 6, tf(Vec3::new(0.20, 1.22, 0.08), Vec3::new(0.22, 0.0, 0.0), Vec3::ONE), fc.cloth);
                m.add_halberd_head(tf(Vec3::new(0.20, 1.40, 0.10), Vec3::new(0.0, 0.58, 0.0), Vec3::ONE), fc.blade, fc.gold);
            } else {
                // MASON BLACK PAWN — 16th-Century Barbary Corsair / Ottoman Levend Sea-Raider!
                // Authentic pleated shalwar trousers, cuffed sea-boots, open embroidered yelek vest, thick crimson zenner sash,
                // wrapped Corsair turban/headscarf (ZERO cartoon Halloween hat!), tucked flintlock & curved boarding kilij!
                add_biped_legs(&mut m, 0.56, 0.090, 0.94, 0.058, true, &fc);
                m.set_bone(BONE_TORSO, Vec3::new(0.0, 0.56, 0.0));
                // Slender Linen Shirt + Open Crimson & Obsidian Embroidered Yelek Vest!
                let linen_dark = [0.22, 0.21, 0.24, MAT_MATTE];
                m.add_elliptical_lathe(
                    &[
                        (0.0, 0.0, 0.54),
                        (0.108, 0.078, 0.56),
                        (0.096, 0.072, 0.66),
                        (0.130, 0.092, 0.82),
                        (0.140, 0.094, 0.91),
                        (0.068, 0.058, 0.96),
                        (0.0, 0.0, 0.98),
                    ],
                    14,
                    Mat4::IDENTITY,
                    linen_dark,
                );
                // Open-front embroidered crimson Yelek vest panels + crossed brass-buckled leather baldric strap (ZERO Z-fighting!)
                for sx in [-1.0f32, 1.0] {
                    m.add_box(Vec3::new(0.050, 0.145, 0.022), tf(Vec3::new(sx * 0.082, 0.80, 0.092), Vec3::new(0.0, sx * 0.36, 0.0), Vec3::ONE), fc.cloth);
                    m.add_box(Vec3::new(0.010, 0.148, 0.024), tf(Vec3::new(sx * 0.036, 0.80, 0.108), Vec3::new(0.0, sx * 0.18, 0.0), Vec3::ONE), fc.gold);
                }
                m.add_box(Vec3::new(0.018, 0.18, 0.014), tf(Vec3::new(0.0, 0.79, 0.108), Vec3::new(0.0, 0.0, 0.58), Vec3::ONE), fc.wood);
                m.add_box(Vec3::new(0.026, 0.026, 0.018), tr(0.0, 0.79, 0.114), fc.gold);
                // Thick multi-wrap crimson Zenner waist cummerbund sash with gilded clasp & trailing side tail!
                m.add_elliptical_lathe(
                    &[
                        (0.118, 0.090, 0.54),
                        (0.126, 0.096, 0.60),
                        (0.122, 0.092, 0.66),
                        (0.104, 0.078, 0.69),
                    ],
                    14,
                    Mat4::IDENTITY,
                    fc.cloth,
                );
                m.add_torus(0.112, 0.012, 14, 5, tr(0.0, 0.60, 0.0), fc.gold);
                m.add_box(Vec3::new(0.030, 0.125, 0.014), tf(Vec3::new(-0.118, 0.50, 0.04), Vec3::new(0.0, 0.0, 0.18), Vec3::ONE), fc.cloth);
                m.add_flowing_cloak(0.20, 0.34, 0.50, 0.06, true, tr(0.0, 0.91, -0.095), fc.cloak);
                // Sculpted Corsair Face + Buccaneer Beard + Eye-Patch + Sleek Wrapped Barbary Headscarf / Turban!
                m.set_bone(BONE_HEAD, Vec3::new(0.0, 0.94, 0.0));
                add_sculpted_head(&mut m, 1.00, 0.96, &fc);
                add_warrior_beard(&mut m, 1.00, 0.94, true, [0.08, 0.06, 0.07, MAT_MATTE]);
                m.add_box(Vec3::new(0.022, 0.018, 0.012), tr(0.024, 1.018, 0.068), fc.body); // Eye-patch
                m.add_elliptical_lathe(
                    &[
                        (0.074, 0.082, 1.02),
                        (0.094, 0.100, 1.07),
                        (0.090, 0.096, 1.12),
                        (0.062, 0.068, 1.16),
                        (0.0, 0.0, 1.18),
                    ],
                    14,
                    Mat4::IDENTITY,
                    fc.body,
                );
                m.add_torus(0.090, 0.020, 14, 6, tf(Vec3::new(0.0, 1.07, 0.0), Vec3::new(0.22, 0.0, 0.12), Vec3::ONE), fc.cloth);
                m.add_torus(0.084, 0.011, 14, 5, tf(Vec3::new(0.0, 1.10, 0.0), Vec3::new(-0.18, 0.0, -0.14), Vec3::ONE), fc.gold);
                m.add_cone(0.026, 0.15, 6, tf(Vec3::new(-0.088, 0.99, -0.05), Vec3::new(0.45, 0.0, 0.42), Vec3::ONE), fc.cloth);
                // Left Arm aiming Brass-Trimmed Miquelet Flintlock Pistol
                m.set_bone(BONE_LEFT_ARM, Vec3::new(-0.14, 0.88, 0.0));
                let l_hand = Vec3::new(-0.17, 0.78, 0.16);
                m.add_armored_arm(Vec3::new(-0.14, 0.88, 0.0), Vec3::new(-0.20, 0.77, 0.06), l_hand, 0.76, linen_dark, fc.gold, fc.cloth);
                m.add_cylinder(0.011, 0.016, 0.28, 8, tf(Vec3::new(-0.17, 0.80, 0.27), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.blade);
                m.add_box(Vec3::new(0.014, 0.020, 0.11), tr(-0.17, 0.77, 0.22), fc.wood);
                m.add_sphere(0.020, 7, 5, tr(-0.17, 0.74, 0.14), fc.gold);
                // Right Arm wielding Curved Ottoman Boarding Kilij / Cutlass!
                m.set_bone(BONE_RIGHT_ARM, Vec3::new(0.14, 0.88, 0.0));
                let r_hand = Vec3::new(0.20, 0.80, 0.14);
                m.add_armored_arm(Vec3::new(0.14, 0.88, 0.0), Vec3::new(0.21, 0.76, 0.04), r_hand, 0.76, linen_dark, fc.gold, fc.cloth);
                let sw_tf = tf(r_hand, Vec3::new(0.18, 0.74, -0.24), Vec3::ONE);
                m.add_cutlass_hilt(sw_tf, fc.cloth, fc.gold);
                m.add_curved_saber_blade(0.62, 0.042, 0.16, 0.44, 0.013, sw_tf * tr(0.0, 0.04, 0.0), fc.blade);
            }
        }

        PieceKind::Rook => {
            if is_w {
                // AGATHA WHITE ROOK — Authentic 15th-Century Weathered Gothic Stone Donjon Keep!
                let keep_stone = [0.68, 0.66, 0.62, MAT_STONE_MASONRY];
                // Battered plinth foundation + 4 stepped Gothic corner buttresses resting squarely at y = 0.0
                m.add_box(Vec3::new(0.295, 0.08, 0.295), tr(0.0, 0.08, 0.0), keep_stone);
                m.add_box(Vec3::new(0.305, 0.018, 0.305), tr(0.0, 0.165, 0.0), fc.gold);
                for (bx, bz) in [(-0.26f32, 0.0f32), (0.26, 0.0), (0.0, -0.26)] {
                    m.add_box(Vec3::new(0.052, 0.19, 0.052), tr(bx, 0.19, bz), keep_stone);
                    m.add_cone(0.058, 0.11, 4, tr(bx, 0.43, bz), fc.cloth);
                }
                // Tall slender Gothic square keep shaft
                m.add_box(Vec3::new(0.220, 0.46, 0.220), tr(0.0, 0.60, 0.0), keep_stone);
                // Projecting corbelled machicolation parapet crown
                m.add_box(Vec3::new(0.270, 0.085, 0.270), tr(0.0, 1.12, 0.0), keep_stone);
                m.add_box(Vec3::new(0.280, 0.018, 0.280), tr(0.0, 1.03, 0.0), fc.gold);
                for k in -2..=2 {
                    let off = k as f32 * 0.095;
                    m.add_box(Vec3::new(0.020, 0.052, 0.026), tr(off, 0.99, 0.245), keep_stone);
                    m.add_box(Vec3::new(0.020, 0.052, 0.026), tr(off, 0.99, -0.245), keep_stone);
                    m.add_box(Vec3::new(0.026, 0.052, 0.020), tr(0.245, 0.99, off), keep_stone);
                    m.add_box(Vec3::new(0.026, 0.052, 0.020), tr(-0.245, 0.99, off), keep_stone);
                }
                // Arched Gothic Portcullis Gatehouse + Oak Drawbridge & Iron Chains
                m.add_box(Vec3::new(0.096, 0.165, 0.036), tr(0.0, 0.23, 0.22), fc.dark_plate);
                m.add_torus(0.096, 0.014, 12, 5, tf(Vec3::new(0.0, 0.37, 0.22), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.gold);
                for gx in [-0.054f32, -0.018, 0.018, 0.054] {
                    m.add_cylinder(0.007, 0.007, 0.27, 6, tr(gx, 0.23, 0.244), fc.armor);
                }
                m.add_box(Vec3::new(0.102, 0.016, 0.095), tr(0.0, 0.022, 0.315), fc.wood);
                for sx in [-0.084f32, 0.084] {
                    m.add_limb_seg(Vec3::new(sx, 0.42, 0.24), Vec3::new(sx, 0.035, 0.38), 0.006, 0.006, fc.gold);
                }
                // 4 Engaged Slender Corner Bartizan Turrets with Royal Cobalt Slate Spires!
                for (tx, tz) in [(-0.235f32, -0.235f32), (0.235, -0.235), (-0.235, 0.235), (0.235, 0.235)] {
                    m.add_cylinder(0.082, 0.068, 1.12, 10, tr(tx, 0.56, tz), keep_stone);
                    m.add_torus(0.082, 0.012, 10, 5, tr(tx, 0.025, tz), fc.gold);
                    m.add_torus(0.072, 0.011, 10, 5, tr(tx, 1.10, tz), fc.gold);
                    m.add_cone(0.090, 0.26, 10, tr(tx, 1.24, tz), fc.cloth);
                    m.add_sphere(0.024, 7, 5, tr(tx, 1.38, tz), fc.gold);
                }
                // 8 Crisp Crenellated Battlement Merlons + Recessed Lancet Arrow-Slits
                for (mx, mz) in [
                    (-0.12f32, 0.255f32), (0.12, 0.255), (-0.12, -0.255), (0.12, -0.255),
                    (0.255, -0.12), (0.255, 0.12), (-0.255, -0.12), (-0.255, 0.12),
                ] {
                    m.add_box(Vec3::new(0.048, 0.080, 0.048), tr(mx, 1.27, mz), keep_stone);
                    m.add_box(Vec3::new(0.054, 0.015, 0.054), tr(mx, 1.355, mz), fc.gold);
                }
                for (sx, sz) in [(0.0f32, 0.226f32), (0.0, -0.226), (0.226, 0.0), (-0.226, 0.0)] {
                    m.add_box(Vec3::new(if sx == 0.0 { 0.016 } else { 0.010 }, 0.13, if sz == 0.0 { 0.016 } else { 0.010 }), tr(sx, 0.72, sz), fc.core);
                }
                // Central Spear Flagpole + GPU-Wind Billowing Agatha Standard!
                m.add_cylinder(0.014, 0.011, 0.56, 8, tr(0.0, 1.44, 0.0), fc.gold);
                m.add_sword_blade(0.13, 0.022, 0.016, 0.010, tr(0.0, 1.69, 0.0), fc.blade);
                m.add_flowing_cloak(0.16, 0.24, 0.34, 0.022, false, tf(Vec3::new(0.0, 1.64, -0.02), Vec3::new(0.14, 0.0, 0.0), Vec3::ONE), fc.cloak);
            } else {
                // MASON BLACK ROOK — Authentic Historical Heavy Scythed War-Chariot (Thin 8-Spoked Wheels, Low Open-Rear Curved Cab & Armored Charioteer!)
                let axle_y = 0.335;
                // Forged iron axle & timber deck floor
                m.add_cylinder(0.032, 0.032, 0.74, 10, tf(Vec3::new(0.0, axle_y, -0.02), Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE), fc.armor);
                m.add_box(Vec3::new(0.22, 0.032, 0.26), tr(0.0, axle_y + 0.02, 0.0), fc.wood);
                // Forward Timber Draught-Pole + Cross-Yoke Bar + Bronze Ramming Prow Boss
                m.add_cylinder(0.020, 0.016, 0.44, 6, tf(Vec3::new(0.0, axle_y - 0.04, 0.30), Vec3::new(PI * 0.46, 0.0, 0.0), Vec3::ONE), fc.wood);
                m.add_cylinder(0.015, 0.015, 0.42, 6, tf(Vec3::new(0.0, axle_y - 0.06, 0.47), Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE), fc.wood);
                m.add_cone(0.032, 0.13, 5, tf(Vec3::new(0.0, axle_y - 0.06, 0.54), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.blade);
                // Authentic Low-Slung U-Shaped Open-Rear Armored Chariot Breastwork Cab (front curved wall + 2 side panels!)
                m.add_box(Vec3::new(0.21, 0.23, 0.026), tr(0.0, axle_y + 0.26, 0.23), fc.dark_plate);
                m.add_box(Vec3::new(0.22, 0.022, 0.034), tr(0.0, axle_y + 0.49, 0.23), fc.gold);
                for sx in [-1.0f32, 1.0] {
                    m.add_box(Vec3::new(0.024, 0.22, 0.23), tr(sx * 0.21, axle_y + 0.25, 0.02), fc.dark_plate);
                    m.add_box(Vec3::new(0.030, 0.020, 0.24), tr(sx * 0.21, axle_y + 0.47, 0.02), fc.gold);
                    m.add_cylinder(0.032, 0.042, 0.06, 8, tr(sx * 0.20, axle_y + 0.52, 0.22), fc.dark_plate);
                    m.add_sphere(0.032, 6, 4, tr(sx * 0.20, axle_y + 0.57, 0.22), fc.core);
                }
                // Embossed Round Bronze & Crimson Kalkan Shield bolted to the Chariot Prow!
                m.add_round_kalkan_shield(0.165, tr(0.0, axle_y + 0.27, 0.245), fc.cloth, fc.gold, fc.core);
                // Authentic Thin-Rimmed 8-Spoked Bronze War-Wheels rolling cleanly on y = 0.0 + Horizontal Curved Axle Scythes!
                m.set_bone(BONE_WHEEL, Vec3::new(0.0, axle_y, -0.02));
                for sx in [-0.335f32, 0.335] {
                    let wt = tf(Vec3::new(sx, axle_y, -0.02), Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE);
                    m.add_torus(0.312, 0.023, 20, 6, wt, fc.gold);
                    m.add_torus(0.285, 0.012, 18, 5, wt, fc.wood);
                    m.add_cylinder(0.056, 0.056, 0.075, 10, wt, fc.armor);
                    for k in 0..4 {
                        let ang = (k as f32 / 4.0) * PI;
                        m.add_cylinder(0.011, 0.011, 0.60, 6, tf(Vec3::new(sx, axle_y, -0.02), Vec3::new(ang, 0.0, 0.0), Vec3::ONE), fc.wood);
                    }
                    // Razor-curved Horizontal War-Chariot Axle Scythes
                    let sc_tf = tf(Vec3::new(sx + sx.signum() * 0.045, axle_y, -0.02), Vec3::new(0.0, 0.0, -sx.signum() * PI * 0.5), Vec3::ONE);
                    m.add_curved_saber_blade(0.26, 0.030, 0.075, 0.22, 0.010, sc_tf, fc.blade);
                }
                // Anatomical Armored Mason Charioteer standing inside the open-rear cab!
                m.set_bone(BONE_TORSO, Vec3::new(0.0, axle_y + 0.36, 0.0));
                add_gothic_cuirass(&mut m, axle_y + 0.36, 0.78, false, &fc);
                add_layered_pauldrons(&mut m, axle_y + 0.64, 0.125, 0.76, false, &fc);
                m.add_flowing_cloak(0.20, 0.36, 0.48, 0.06, true, tr(0.0, axle_y + 0.68, -0.095), fc.cloak);
                m.set_bone(BONE_HEAD, Vec3::new(0.0, axle_y + 0.74, 0.0));
                add_sculpted_head(&mut m, axle_y + 0.80, 0.82, &fc);
                // Authentic Pointed Ottoman Chichak Iron Conical Helmet with Nasal Bar & Flowing Crimson Horsehair Plume!
                m.add_cone(0.072, 0.155, 12, tr(0.0, axle_y + 0.90, 0.0), fc.armor);
                m.add_torus(0.072, 0.010, 12, 4, tr(0.0, axle_y + 0.83, 0.0), fc.gold);
                m.add_box(Vec3::new(0.009, 0.060, 0.012), tr(0.0, axle_y + 0.81, 0.070), fc.gold);
                m.add_cone(0.024, 0.18, 6, tf(Vec3::new(0.0, axle_y + 0.99, -0.04), Vec3::new(-0.92, 0.0, 0.0), Vec3::ONE), fc.cloth);
                // Right Arm thrusting War-Spear forward; Left Arm gripping reins
                m.set_bone(BONE_RIGHT_ARM, Vec3::new(0.12, axle_y + 0.63, 0.0));
                m.add_armored_arm(Vec3::new(0.12, axle_y + 0.63, 0.0), Vec3::new(0.18, axle_y + 0.55, 0.05), Vec3::new(0.20, axle_y + 0.62, 0.14), 0.70, fc.armor, fc.gold, fc.cloth);
                m.add_cylinder(0.013, 0.011, 0.86, 8, tf(Vec3::new(0.20, axle_y + 0.68, 0.25), Vec3::new(0.46, 0.0, 0.0), Vec3::ONE), fc.wood);
                m.add_sword_blade(0.24, 0.024, 0.016, 0.010, tf(Vec3::new(0.20, axle_y + 1.05, 0.44), Vec3::new(0.46, 0.0, 0.0), Vec3::ONE), fc.blade);
                // Twin Rear Chariot War-Standards (anchored to chariot chassis!)
                m.reset_bone();
                for sx in [-0.19f32, 0.19] {
                    m.add_cylinder(0.012, 0.010, 0.92, 6, tr(sx, axle_y + 0.62, -0.17), fc.gold);
                    m.add_sword_blade(0.15, 0.020, 0.014, 0.009, tr(sx, axle_y + 1.08, -0.17), fc.blade);
                    m.add_flowing_cloak(0.12, 0.17, 0.34, 0.02, true, tr(sx, axle_y + 0.99, -0.19), fc.cloak);
                }
            }
        }

        PieceKind::Knight => {
            // TRUE ANATOMICAL WARHORSE (15th-c. Armored Agatha Destrier OR Lean Black Steppe Stallion!)
            add_anatomical_horse(&mut m, is_w, &fc);

            // Mounted Slender Biped Rider Legs gripping stirrups on both flanks!
            m.set_bone(BONE_TORSO, Vec3::new(0.0, 0.50, 0.0));
            for sx in [-1.0f32, 1.0] {
                let r_hip = Vec3::new(sx * 0.125, 0.66, -0.02);
                let r_knee = Vec3::new(sx * 0.155, 0.50, 0.05);
                let r_boot = Vec3::new(sx * 0.158, 0.32, 0.01);
                m.add_limb_seg(r_hip, r_knee, 0.038, 0.032, fc.cloth);
                m.add_sphere(0.034, 7, 5, tr(r_knee.x, r_knee.y, r_knee.z), fc.gold);
                m.add_limb_seg(r_knee, r_boot, 0.032, 0.025, if is_w { fc.armor } else { fc.wood });
                m.add_box(Vec3::new(0.028, 0.020, 0.056), tr(r_boot.x, r_boot.y - 0.008, r_boot.z + 0.018), if is_w { fc.armor } else { fc.wood });
            }

            if is_w {
                // AGATHA WHITE KNIGHT — 15th-Century Heavy Mounted Gendarme in Gothic Plate, Tail-Sallet, Heater Shield & Couched Vamplate Lance!
                m.set_bone(BONE_TORSO, Vec3::new(0.0, 0.66, 0.0));
                add_gothic_cuirass(&mut m, 0.67, 0.80, true, &fc);
                add_layered_pauldrons(&mut m, 0.96, 0.132, 0.78, true, &fc);
                m.add_flowing_cloak(0.20, 0.38, 0.56, 0.075, false, tf(Vec3::new(0.0, 0.99, -0.095), Vec3::new(0.24, 0.0, 0.0), Vec3::ONE), fc.cloak);
                for sx in [-0.075f32, 0.075] {
                    m.add_limb_seg(Vec3::new(sx * 1.4, 0.84, 0.12), Vec3::new(sx * 0.5, 0.82, 0.45), 0.005, 0.005, fc.gold);
                }
                m.set_bone(BONE_HEAD, Vec3::new(0.0, 1.04, 0.0));
                add_sculpted_head(&mut m, 1.11, 0.84, &fc);
                add_tail_sallet_helm(&mut m, 1.11, 0.92, &fc);
                // Sweeping Royal Tournament Plume Crest
                m.add_cone(0.034, 0.24, 7, tf(Vec3::new(0.0, 1.24, -0.10), Vec3::new(-0.92, 0.0, 0.0), Vec3::ONE), fc.cloth);
                // Left Arm with Curved Heater Shield
                m.set_bone(BONE_LEFT_ARM, Vec3::new(-0.13, 0.95, 0.0));
                m.add_armored_arm(Vec3::new(-0.13, 0.95, 0.0), Vec3::new(-0.18, 0.85, 0.05), Vec3::new(-0.15, 0.83, 0.13), 0.72, fc.armor, fc.gold, fc.cloth);
                m.add_heater_shield(0.130, 0.32, tf(Vec3::new(-0.17, 0.84, 0.15), Vec3::new(0.0, -0.92, 0.0), Vec3::ONE), fc.cloth, fc.gold, fc.core);
                // Right Arm couching Fluted Heavy Gothic Jousting Lance + Conical Steel Vamplate + Pennon!
                m.set_bone(BONE_RIGHT_ARM, Vec3::new(0.13, 0.95, 0.0));
                let r_hand = Vec3::new(0.16, 0.87, 0.10);
                m.add_armored_arm(Vec3::new(0.13, 0.95, 0.0), Vec3::new(0.18, 0.86, 0.04), r_hand, 0.72, fc.armor, fc.gold, fc.cloth);
                let l_tf = tf(Vec3::new(0.16, 0.99, 0.20), Vec3::new(0.48, 0.0, -0.04), Vec3::ONE);
                m.add_cylinder(0.028, 0.011, 1.24, 10, l_tf, fc.gold);
                m.add_sword_blade(0.30, 0.026, 0.018, 0.012, l_tf * tr(0.0, 0.60, 0.0), fc.blade);
                m.add_cone(0.082, 0.19, 12, l_tf * tr(0.0, -0.18, 0.0), fc.armor); // Authentic steel Vamplate!
                m.add_torus(0.080, 0.011, 12, 5, l_tf * tr(0.0, -0.26, 0.0), fc.gold);
                m.add_flowing_cloak(0.09, 0.14, 0.26, 0.02, false, l_tf * tr(0.0, 0.55, -0.02), fc.cloak);
            } else {
                // MASON BLACK KNIGHT — 16th-Century Zaporozhian Cossack Cavalryman!
                // Belted crimson Zhupan riding coat with gold chest gazyri cartridge tubes, tall cylindrical Astrakhan fur Papakha
                // with drooping crimson Shlyk top (ZERO devil horns!), sweeping Cossack mustache, curved Shashka saber & round Kalkan shield!
                m.set_bone(BONE_TORSO, Vec3::new(0.0, 0.66, 0.0));
                m.add_elliptical_lathe(
                    &[
                        (0.0, 0.0, 0.65),
                        (0.118, 0.092, 0.67),
                        (0.088, 0.072, 0.76), // Belted narrow waist
                        (0.116, 0.086, 0.90),
                        (0.124, 0.088, 0.98),
                        (0.056, 0.052, 1.03),
                        (0.0, 0.0, 1.04),
                    ],
                    14,
                    Mat4::IDENTITY,
                    fc.cloth,
                );
                // Gold Cossack waist sash + chest Gazyri cartridge bandolier tubes!
                m.add_torus(0.094, 0.014, 14, 5, tr(0.0, 0.76, 0.0), fc.gold);
                for gx in [-0.058f32, -0.036, -0.014, 0.014, 0.036, 0.058] {
                    m.add_cylinder(0.007, 0.007, 0.068, 6, tr(gx, 0.91, 0.085), fc.gold);
                }
                m.add_flowing_cloak(0.20, 0.38, 0.54, 0.075, true, tf(Vec3::new(0.0, 0.99, -0.092), Vec3::new(0.24, 0.0, 0.0), Vec3::ONE), fc.cloak);
                // Sculpted Cossack Head + Sweeping Mustache + Authentic Tall Fur Papakha & Drooping Crimson Shlyk!
                m.set_bone(BONE_HEAD, Vec3::new(0.0, 1.04, 0.0));
                add_sculpted_head(&mut m, 1.11, 0.86, &fc);
                add_warrior_beard(&mut m, 1.11, 0.92, false, [0.09, 0.07, 0.08, MAT_MATTE]);
                m.add_cylinder(0.078, 0.084, 0.165, 14, tr(0.0, 1.22, -0.01), sable_fur);
                m.add_torus(0.078, 0.010, 12, 4, tr(0.0, 1.14, -0.01), fc.gold);
                // Drooping crimson cloth Shlyk crown & gold tassel cascading over the right side of the Papakha!
                m.add_cone(0.068, 0.17, 10, tf(Vec3::new(0.035, 1.32, -0.04), Vec3::new(-0.42, 0.0, -0.48), Vec3::ONE), fc.cloth);
                m.add_sphere(0.018, 6, 4, tr(0.088, 1.29, -0.07), fc.gold);
                // Left Arm bearing Authentic Domed Circular Steppe Kalkan Shield!
                m.set_bone(BONE_LEFT_ARM, Vec3::new(-0.13, 0.96, 0.0));
                let l_hand = Vec3::new(-0.15, 0.84, 0.14);
                m.add_armored_arm(Vec3::new(-0.13, 0.96, 0.0), Vec3::new(-0.18, 0.86, 0.05), l_hand, 0.72, fc.cloth, fc.gold, fc.dark_plate);
                m.add_round_kalkan_shield(0.135, tf(l_hand + Vec3::new(-0.03, 0.0, 0.03), Vec3::new(0.0, -0.82, 0.0), Vec3::ONE), fc.dark_plate, fc.gold, fc.core);
                // Right Arm raised swinging Guardless Curved Cossack Shashka Cavalry Saber!
                m.set_bone(BONE_RIGHT_ARM, Vec3::new(0.13, 0.96, 0.0));
                let r_hand = Vec3::new(0.20, 1.04, 0.08);
                m.add_armored_arm(Vec3::new(0.13, 0.96, 0.0), Vec3::new(0.20, 0.92, 0.02), r_hand, 0.72, fc.cloth, fc.gold, fc.dark_plate);
                let s_tf = tf(r_hand, Vec3::new(0.12, 0.68, -0.32), Vec3::ONE);
                m.add_cylinder(0.014, 0.016, 0.14, 8, s_tf * tr(0.0, -0.04, 0.0), fc.wood); // Authentic guardless Shashka grip!
                m.add_sphere(0.022, 7, 5, s_tf * tr(0.0, -0.115, -0.012), fc.gold); // Hooked Shashka pommel
                m.add_curved_saber_blade(0.66, 0.038, 0.17, 0.22, 0.013, s_tf * tr(0.0, 0.03, 0.0), fc.blade);
            }
        }

        PieceKind::Bishop => {
            if is_w {
                // AGATHA WHITE BISHOP — 15th-Century Western Medieval Bishop in Flowing Dalmatic, Authentic Cleft Mitra Pretiosa & Spiral Crozier!
                add_biped_legs(&mut m, 0.56, 0.084, 0.96, 0.035, false, &fc);
                // Tall Graceful Pleated Ivory Alb & Wide-Sleeved Royal Cobalt Dalmatic Vestment!
                m.set_bone(BONE_TORSO, Vec3::new(0.0, 0.10, 0.0));
                m.add_elliptical_lathe(
                    &[
                        (0.0, 0.0, 0.08),
                        (0.168, 0.148, 0.09), // Flowing hem revealing armored sabaton boots beneath
                        (0.144, 0.126, 0.34),
                        (0.112, 0.095, 0.60), // Tapered clerical waist
                        (0.136, 0.102, 0.88),
                        (0.148, 0.104, 1.00), // Broad liturgical shoulders
                        (0.068, 0.060, 1.07),
                        (0.0, 0.0, 1.08),
                    ],
                    16,
                    Mat4::IDENTITY,
                    fc.body,
                );
                // Royal Cobalt Dalmatic over-tunic & Gold Y-Shaped Orphrey Episcopal Stole!
                m.add_elliptical_lathe(
                    &[
                        (0.142, 0.120, 0.44),
                        (0.118, 0.100, 0.62),
                        (0.140, 0.106, 0.90),
                        (0.150, 0.106, 1.01),
                        (0.072, 0.064, 1.07),
                    ],
                    16,
                    Mat4::IDENTITY,
                    fc.cloth,
                );
                m.add_torus(0.144, 0.012, 16, 4, tr(0.0, 0.44, 0.0), fc.gold);
                m.add_box(Vec3::new(0.030, 0.28, 0.016), tr(0.0, 0.72, 0.114), fc.gold);
                for sx in [-1.0f32, 1.0] {
                    m.add_limb_seg(Vec3::new(0.0, 0.88, 0.112), Vec3::new(sx * 0.095, 1.01, 0.088), 0.015, 0.015, fc.gold);
                }
                m.add_sphere(0.030, 8, 6, tr(0.0, 0.88, 0.122), fc.core);
                m.add_flowing_cloak(0.24, 0.44, 0.82, 0.08, false, tr(0.0, 1.03, -0.105), fc.cloak);
                // Seated Bearded Face + CLEFT GOTHIC MITRA PRETIOSA!
                m.set_bone(BONE_HEAD, Vec3::new(0.0, 1.04, 0.0));
                add_sculpted_head(&mut m, 1.11, 0.95, &fc);
                add_warrior_beard(&mut m, 1.11, 0.90, true, [0.68, 0.68, 0.72, MAT_MATTE]);
                m.add_torus(0.082, 0.015, 16, 5, tr(0.0, 1.17, 0.0), fc.gold);
                for (mz, col) in [(0.036f32, fc.body), (-0.036f32, fc.cloth)] {
                    m.add_elliptical_lathe(
                        &[
                            (0.084, 0.036, 1.17),
                            (0.088, 0.034, 1.28),
                            (0.052, 0.022, 1.42),
                            (0.008, 0.006, 1.52),
                        ],
                        12,
                        tr(0.0, 0.0, mz),
                        col,
                    );
                }
                m.add_box(Vec3::new(0.014, 0.145, 0.010), tr(0.0, 1.33, 0.072), fc.gold);
                m.add_sphere(0.022, 7, 5, tr(0.0, 1.29, 0.078), fc.core);
                for sx in [-0.042f32, 0.042] {
                    m.add_box(Vec3::new(0.014, 0.14, 0.006), tf(Vec3::new(sx, 1.09, -0.088), Vec3::new(0.18, 0.0, sx * 0.7), Vec3::ONE), fc.gold);
                }
                // Left Hand holding Illuminated Scripture Book; Right Hand holding Grounded Spiral Crozier!
                m.set_bone(BONE_LEFT_ARM, Vec3::new(-0.15, 0.98, 0.0));
                let l_hand = Vec3::new(-0.17, 0.84, 0.14);
                m.add_armored_arm(Vec3::new(-0.15, 0.98, 0.0), Vec3::new(-0.20, 0.87, 0.05), l_hand, 0.78, fc.cloth, fc.gold, fc.body);
                m.add_box(Vec3::new(0.056, 0.074, 0.022), tf(l_hand + Vec3::new(0.0, 0.02, 0.03), Vec3::new(-0.26, 0.22, 0.0), Vec3::ONE), fc.cloth);
                m.add_box(Vec3::new(0.042, 0.058, 0.028), tf(l_hand + Vec3::new(0.0, 0.02, 0.03), Vec3::new(-0.26, 0.22, 0.0), Vec3::ONE), fc.gold);
                m.set_bone(BONE_RIGHT_ARM, Vec3::new(0.15, 0.98, 0.0));
                let r_hand = Vec3::new(0.22, 0.89, 0.09);
                m.add_armored_arm(Vec3::new(0.15, 0.98, 0.0), Vec3::new(0.21, 0.87, 0.04), r_hand, 0.78, fc.cloth, fc.gold, fc.body);
                m.add_cylinder(0.016, 0.014, 1.56, 10, tr(0.22, 0.78, 0.09), fc.gold);
                m.add_crozier_head(tf(Vec3::new(0.22, 1.56, 0.09), Vec3::new(0.0, 0.58, 0.0), Vec3::ONE), fc.gold, fc.core);
            } else {
                // MASON BLACK BISHOP — Austere Medieval Dominican / Dark Inquisitor!
                // COMPLETELY ELIMINATES THE BRIGHT-RED TRAFFIC CONE! True slender floor-length obsidian monastic habit,
                // draped gothic hood/cowl arching naturally over a shadowed face, iron inquisitorial cross, swinging ember censer & flanged war-mace!
                add_biped_legs(&mut m, 0.56, 0.084, 0.96, 0.038, false, &fc);
                // Tall Austere Obsidian Monastic Habit & Scapular
                m.set_bone(BONE_TORSO, Vec3::new(0.0, 0.10, 0.0));
                m.add_elliptical_lathe(
                    &[
                        (0.0, 0.0, 0.07),
                        (0.172, 0.150, 0.08),
                        (0.140, 0.122, 0.36),
                        (0.104, 0.088, 0.62), // Cinched austere monastic waist!
                        (0.136, 0.100, 0.90),
                        (0.154, 0.106, 1.02),
                        (0.076, 0.068, 1.09),
                        (0.0, 0.0, 1.10),
                    ],
                    16,
                    Mat4::IDENTITY,
                    fc.body,
                );
                // Braided Bronze Monastic Cincture Rope + Crimson Front Scapular Strip + Forged Iron Inquisitor Cross!
                m.add_torus(0.106, 0.015, 16, 5, tr(0.0, 0.62, 0.0), fc.gold);
                m.add_box(Vec3::new(0.048, 0.42, 0.016), tr(0.0, 0.52, 0.112), fc.cloth);
                m.add_box(Vec3::new(0.052, 0.014, 0.018), tr(0.0, 0.11, 0.142), fc.gold);
                m.add_box(Vec3::new(0.014, 0.12, 0.014), tr(0.0, 0.88, 0.115), fc.gold);
                m.add_box(Vec3::new(0.064, 0.014, 0.014), tr(0.0, 0.91, 0.115), fc.gold);
                // Draped Shoulder Cowl Mantle (Monastic Mozzetta) & Flowing Tattered Obsidian Cloak!
                m.add_elliptical_lathe(
                    &[
                        (0.195, 0.145, 0.92),
                        (0.168, 0.126, 1.02),
                        (0.110, 0.095, 1.10),
                    ],
                    16,
                    Mat4::IDENTITY,
                    fc.dark_plate,
                );
                m.add_flowing_cloak(0.24, 0.46, 0.84, 0.085, true, tr(0.0, 1.04, -0.108), fc.cloak);
                // AUTHENTIC DRAPED GOTHIC MONASTIC HOOD / COWL (natural deep-shadowed hood arching over brow & drooping behind — ZERO traffic cone!)
                m.set_bone(BONE_HEAD, Vec3::new(0.0, 1.08, 0.0));
                m.add_elliptical_lathe(
                    &[
                        (0.102, 0.112, 1.08),
                        (0.112, 0.124, 1.17),
                        (0.104, 0.118, 1.26),
                        (0.072, 0.084, 1.33),
                        (0.0, 0.0, 1.36),
                    ],
                    14,
                    tf(Vec3::new(0.0, 0.0, -0.015), Vec3::new(0.08, 0.0, 0.0), Vec3::ONE),
                    fc.body,
                );
                // Crimson-trimmed & gold-edged cowl hem framing the shadowed face + shoulder gold stole + natural drooping liripipe hood tail behind (-Z)!
                m.add_torus(0.088, 0.013, 14, 5, tf(Vec3::new(0.0, 1.19, 0.072), Vec3::new(PI * 0.44, 0.0, 0.0), Vec3::ONE), fc.cloth);
                m.add_torus(0.095, 0.007, 14, 4, tf(Vec3::new(0.0, 1.19, 0.066), Vec3::new(PI * 0.44, 0.0, 0.0), Vec3::ONE), fc.gold);
                m.add_cone(0.068, 0.22, 8, tf(Vec3::new(0.0, 1.27, -0.12), Vec3::new(-1.12, 0.0, 0.0), Vec3::ONE), fc.body);
                // Shadowed Face Void + Faint Glowing Ember Eyes beneath the Cowl!
                m.add_sphere(0.066, 10, 8, tr(0.0, 1.18, 0.015), [0.02, 0.02, 0.03, MAT_MATTE]);
                m.add_sphere(0.015, 6, 4, tr(-0.026, 1.195, 0.076), fc.core);
                m.add_sphere(0.015, 6, 4, tr( 0.026, 1.195, 0.076), fc.core);
                // Left Hand holding Swinging Bronze Incense Censer on Chain; Right Hand holding Tall Grounded 4-Flanged Iron War-Mace!
                m.set_bone(BONE_LEFT_ARM, Vec3::new(-0.15, 0.99, 0.0));
                let l_hand = Vec3::new(-0.18, 0.85, 0.14);
                m.add_armored_arm(Vec3::new(-0.15, 0.99, 0.0), Vec3::new(-0.21, 0.88, 0.05), l_hand, 0.78, fc.body, fc.gold, fc.cloth);
                m.add_cylinder(0.006, 0.006, 0.18, 6, tr(l_hand.x, l_hand.y - 0.09, l_hand.z), fc.gold);
                m.add_sphere(0.044, 8, 6, tr(l_hand.x, l_hand.y - 0.19, l_hand.z), fc.core);
                m.add_torus(0.046, 0.008, 10, 4, tr(l_hand.x, l_hand.y - 0.19, l_hand.z), fc.gold);
                m.set_bone(BONE_RIGHT_ARM, Vec3::new(0.15, 0.99, 0.0));
                let r_hand = Vec3::new(0.22, 0.89, 0.09);
                m.add_armored_arm(Vec3::new(0.15, 0.99, 0.0), Vec3::new(0.21, 0.87, 0.04), r_hand, 0.78, fc.body, fc.gold, fc.cloth);
                m.add_cylinder(0.016, 0.014, 1.56, 10, tr(0.22, 0.78, 0.09), fc.dark_plate);
                m.add_flanged_mace_head(tr(0.22, 1.56, 0.09), fc.blade, fc.gold, fc.core);
            }
        }

        PieceKind::Queen => {
            if is_w {
                // AGATHA WHITE QUEEN — Authentic 15th-Century Western European Sovereign Queen!
                // True graceful hourglass Cote-Hardie bodice, floor-length flared cobalt velvet & ivory brocade gown (NO bulky male armor!),
                // delicate royal sleeves, golden hair tresses, flowing white silk veil, Gothic Fleur-de-Lis Crown, Orb & Scepter!
                m.set_bone(BONE_TORSO, Vec3::new(0.0, 0.06, 0.0));
                m.add_elliptical_lathe(
                    &[
                        (0.0, 0.0, 0.0),
                        (0.245, 0.220, 0.015), // Regal sweeping floor-length hem
                        (0.215, 0.192, 0.24),
                        (0.165, 0.145, 0.52),
                        (0.098, 0.084, 0.76),  // Graceful slender hourglass waist!
                        (0.082, 0.068, 0.84),
                        (0.112, 0.082, 1.02),  // Fitted royal bodice
                        (0.118, 0.080, 1.12),  // Feminine sloped shoulders
                        (0.056, 0.050, 1.18),
                        (0.0, 0.0, 1.19),
                    ],
                    18,
                    Mat4::IDENTITY,
                    fc.cloth,
                );
                // Central Ivory & Gold Brocade Front Gown Panel + Golden Waist Girdle & Contoured Ermine Capelet!
                m.add_box(Vec3::new(0.064, 0.36, 0.022), tf(Vec3::new(0.0, 0.38, 0.165), Vec3::new(-0.18, 0.0, 0.0), Vec3::ONE), fc.body);
                m.add_torus(0.236, 0.016, 18, 5, tr(0.0, 0.02, 0.0), fc.gold);
                m.add_torus(0.090, 0.014, 16, 5, tr(0.0, 0.84, 0.0), fc.gold);
                m.add_elliptical_lathe(
                    &[
                        (0.148, 0.112, 1.06),
                        (0.132, 0.100, 1.13),
                        (0.072, 0.066, 1.20),
                    ],
                    16,
                    Mat4::IDENTITY,
                    ermine_fur,
                );
                m.add_sphere(0.026, 8, 6, tr(0.0, 1.04, 0.096), fc.core);
                // Sweeping Royal Mantle & Flowing White Silk Royal Veil cascading behind!
                m.add_flowing_cloak(0.24, 0.46, 1.04, 0.09, false, tr(0.0, 1.14, -0.090), fc.cloak);
                // Sculpted Queen Face + Flowing Golden Hair Tresses + Fitted Gothic 8-Point Fleur-de-Lis Crown!
                m.set_bone(BONE_HEAD, Vec3::new(0.0, 1.17, 0.0));
                add_sculpted_head(&mut m, 1.24, 0.94, &fc);
                let queen_hair = [0.68, 0.54, 0.28, MAT_MATTE];
                for sx in [-1.0f32, 1.0] {
                    m.add_cylinder(0.026, 0.020, 0.24, 7, tf(Vec3::new(sx * 0.072, 1.18, -0.015), Vec3::new(0.12, 0.0, -sx * 0.12), Vec3::ONE), queen_hair);
                }
                m.add_flowing_cloak(0.14, 0.24, 0.40, 0.045, false, tr(0.0, 1.32, -0.074), fc.body);
                // Royal Gold-Laced Bodice Stomacher + Fitted Gothic 8-Point Fleur-de-Lis Crown with Pearl Finials!
                m.add_box(Vec3::new(0.036, 0.145, 0.018), tr(0.0, 0.96, 0.086), fc.gold);
                m.add_torus(0.080, 0.014, 18, 5, tr(0.0, 1.32, 0.0), fc.gold);
                for i in 0..8 {
                    let a = (i as f32 / 8.0) * TAU;
                    let spire_h = if i % 2 == 0 { 0.130 } else { 0.078 };
                    m.add_cone(0.018, spire_h, 5, tf(Vec3::new(a.cos() * 0.080, 1.33 + spire_h * 0.5, a.sin() * 0.080), Vec3::new(a.sin() * 0.16, 0.0, -a.cos() * 0.16), Vec3::ONE), fc.gold);
                    if i % 2 == 0 {
                        m.add_sphere(0.014, 6, 4, tr(a.cos() * 0.088, 1.34 + spire_h, a.sin() * 0.088), ermine_fur);
                    }
                }
                // Slender Arms holding Sovereign Orb & Grounded Fleur-de-Lis Royal Scepter!
                m.set_bone(BONE_LEFT_ARM, Vec3::new(-0.12, 1.11, 0.0));
                let l_hand = Vec3::new(-0.18, 0.96, 0.14);
                m.add_armored_arm(Vec3::new(-0.12, 1.11, 0.0), Vec3::new(-0.19, 1.00, 0.05), l_hand, 0.68, fc.cloth, fc.gold, fc.body);
                m.add_sphere(0.064, 10, 8, tr(l_hand.x, l_hand.y + 0.05, l_hand.z + 0.02), fc.cloth);
                m.add_torus(0.066, 0.009, 12, 4, tr(l_hand.x, l_hand.y + 0.05, l_hand.z + 0.02), fc.gold);
                m.add_box(Vec3::new(0.011, 0.055, 0.011), tr(l_hand.x, l_hand.y + 0.13, l_hand.z + 0.02), fc.gold);
                m.add_box(Vec3::new(0.036, 0.011, 0.011), tr(l_hand.x, l_hand.y + 0.14, l_hand.z + 0.02), fc.gold);
                m.set_bone(BONE_RIGHT_ARM, Vec3::new(0.12, 1.11, 0.0));
                let r_hand = Vec3::new(0.21, 0.99, 0.11);
                m.add_armored_arm(Vec3::new(0.12, 1.11, 0.0), Vec3::new(0.20, 1.00, 0.04), r_hand, 0.68, fc.cloth, fc.gold, fc.body);
                m.add_cylinder(0.015, 0.012, 1.56, 10, tr(0.21, 0.78, 0.11), fc.gold);
                m.add_sphere(0.048, 10, 6, tr(0.21, 1.58, 0.11), fc.core);
                m.add_box(Vec3::new(0.012, 0.085, 0.012), tr(0.21, 1.68, 0.11), fc.gold);
                m.add_box(Vec3::new(0.054, 0.012, 0.012), tr(0.21, 1.69, 0.11), fc.gold);
            } else {
                // MASON BLACK QUEEN — Authentic 13th–14th Century Mongol Imperial Khatun!
                // Slender wrapped crimson silk Deel warrior-empress robe, broad embroidered gold Yunjian cloud-collar,
                // authentic towering cylindrical/flask-shaped Boqta headdress crowned with sweeping peacock feathers & pearl temple pendants!
                m.set_bone(BONE_TORSO, Vec3::new(0.0, 0.06, 0.0));
                m.add_elliptical_lathe(
                    &[
                        (0.0, 0.0, 0.0),
                        (0.238, 0.210, 0.015),
                        (0.204, 0.180, 0.26),
                        (0.156, 0.136, 0.54),
                        (0.094, 0.080, 0.78), // Narrow sashed waist
                        (0.086, 0.072, 0.86),
                        (0.120, 0.088, 1.04),
                        (0.132, 0.090, 1.13),
                        (0.058, 0.052, 1.19),
                        (0.0, 0.0, 1.20),
                    ],
                    18,
                    Mat4::IDENTITY,
                    fc.cloth,
                );
                // Diagonal overlapping Mongol Deel golden brocade trim + Steppe Plaque Belt + Broad Embroidered Yunjian Cloud-Collar!
                m.add_torus(0.228, 0.015, 18, 5, tr(0.0, 0.02, 0.0), fc.gold);
                m.add_torus(0.094, 0.016, 16, 5, tr(0.0, 0.84, 0.0), fc.gold);
                m.add_elliptical_lathe(
                    &[
                        (0.175, 0.132, 1.05),
                        (0.146, 0.112, 1.12),
                        (0.078, 0.068, 1.18),
                    ],
                    16,
                    Mat4::IDENTITY,
                    fc.dark_plate,
                );
                m.add_torus(0.156, 0.012, 16, 4, tr(0.0, 1.06, 0.0), fc.gold);
                m.add_sphere(0.032, 8, 6, tr(0.0, 1.04, 0.096), fc.core);
                m.add_flowing_cloak(0.24, 0.48, 1.04, 0.095, true, tr(0.0, 1.14, -0.095), fc.cloak);
                // Sculpted Khatun Face + Sleek Regal Mongol Boqta Headdress (Dark Burgundy Velvet + Aged Bronze + Natural Plumes — ZERO Neon Spikes!)
                m.set_bone(BONE_HEAD, Vec3::new(0.0, 1.17, 0.0));
                add_sculpted_head(&mut m, 1.24, 0.94, &fc);
                let dark_hair = [0.06, 0.05, 0.06, MAT_MATTE];
                for sx in [-1.0f32, 1.0] {
                    m.add_cylinder(0.022, 0.018, 0.20, 6, tr(sx * 0.072, 1.18, -0.01), dark_hair);
                    m.add_cylinder(0.006, 0.006, 0.18, 6, tr(sx * 0.086, 1.21, 0.025), fc.gold);
                    m.add_sphere(0.015, 6, 4, tr(sx * 0.086, 1.11, 0.025), fc.gold);
                }
                m.add_elliptical_lathe(
                    &[
                        (0.078, 0.082, 1.29),
                        (0.080, 0.082, 1.35),
                        (0.048, 0.050, 1.40),
                        (0.052, 0.052, 1.51),
                        (0.076, 0.058, 1.60),
                        (0.080, 0.060, 1.64),
                        (0.0, 0.0, 1.66),
                    ],
                    16,
                    Mat4::IDENTITY,
                    fc.cloth,
                );
                m.add_torus(0.080, 0.013, 14, 5, tr(0.0, 1.32, 0.0), fc.gold);
                m.add_sphere(0.024, 7, 5, tr(0.0, 1.48, 0.056), fc.gold);
                m.add_sphere(0.014, 6, 4, tr(0.0, 1.48, 0.072), fc.core);
                m.add_box(Vec3::new(0.084, 0.020, 0.058), tr(0.0, 1.64, 0.0), fc.gold);
                // Realistic Dark-Bronze & Deep-Teal Pheasant Plume Feathers (NON-emissive!)
                let plume_dark = [0.09, 0.18, 0.16, MAT_MATTE];
                for &(fx, tilt_z) in &[(0.0f32, 0.0f32), (-0.032, 0.22), (0.032, -0.22)] {
                    m.add_cone(0.018, 0.20, 6, tf(Vec3::new(fx, 1.73, -0.015), Vec3::new(-0.22, 0.0, tilt_z), Vec3::ONE), plume_dark);
                }
                // Left Arm bearing Embossed Domed Bronze Kalkan Buckler; Right Arm wielding Curved Mongol War-Dao Saber!
                m.set_bone(BONE_LEFT_ARM, Vec3::new(-0.13, 1.11, 0.0));
                let l_hand = Vec3::new(-0.19, 0.96, 0.14);
                m.add_armored_arm(Vec3::new(-0.13, 1.11, 0.0), Vec3::new(-0.20, 1.00, 0.05), l_hand, 0.70, fc.cloth, fc.gold, fc.dark_plate);
                m.add_round_kalkan_shield(0.145, tf(l_hand + Vec3::new(-0.02, 0.0, 0.03), Vec3::new(0.0, -0.45, 0.0), Vec3::ONE), fc.dark_plate, fc.gold, fc.core);
                m.set_bone(BONE_RIGHT_ARM, Vec3::new(0.13, 1.11, 0.0));
                let r_hand = Vec3::new(0.22, 1.00, 0.13);
                m.add_armored_arm(Vec3::new(0.13, 1.11, 0.0), Vec3::new(0.21, 1.00, 0.04), r_hand, 0.70, fc.cloth, fc.gold, fc.dark_plate);
                let s_tf = tf(r_hand, Vec3::new(0.16, 0.68, -0.22), Vec3::ONE);
                m.add_cutlass_hilt(s_tf, fc.cloth, fc.gold);
                m.add_curved_saber_blade(0.72, 0.044, 0.18, 0.44, 0.014, s_tf * tr(0.0, 0.04, 0.0), fc.blade);
            }
        }

        PieceKind::King => {
            if is_w {
                // AGATHA WHITE KING — Authentic Towering 15th-Century Western European Gothic Plate Medieval King (Henry V / High King Argon)!
                // Heroic slender 1:7.2 Gothic plate proportions, ermine royal mantle, arched Gothic Imperial Crown & Two-Handed Longsword!
                add_biped_legs(&mut m, 0.68, 0.104, 1.12, 0.060, false, &fc);
                m.set_bone(BONE_TORSO, Vec3::new(0.0, 0.68, 0.0));
                add_gothic_cuirass(&mut m, 0.66, 1.16, true, &fc);
                add_layered_pauldrons(&mut m, 1.18, 0.195, 1.14, true, &fc);
                // Contoured Solid Ermine Royal Mantle Capelet Hugging Shoulders & Gorget (ZERO Floating Toilet-Seat Donut!)
                m.add_elliptical_lathe(
                    &[
                        (0.225, 0.160, 1.13),
                        (0.205, 0.148, 1.21),
                        (0.120, 0.104, 1.28),
                        (0.084, 0.080, 1.31),
                    ],
                    18,
                    Mat4::IDENTITY,
                    ermine_fur,
                );
                m.add_flowing_cloak(0.30, 0.54, 1.14, 0.11, false, tr(0.0, 1.24, -0.13), fc.cloak);
                // Royal Gold Cross & Faceted Sapphire Medallion on Breastplate
                m.add_box(Vec3::new(0.018, 0.12, 0.016), tr(0.0, 1.04, 0.136), fc.gold);
                m.add_box(Vec3::new(0.080, 0.018, 0.016), tr(0.0, 1.06, 0.136), fc.gold);
                m.add_sphere(0.030, 8, 6, tr(0.0, 1.06, 0.144), fc.core);
                // Seated Noble Bearded Sovereign Head + Fitted War-Crown Helm + Tight Gothic Imperial Crown (ZERO Floating Cage / Cyan Orb!)
                m.set_bone(BONE_HEAD, Vec3::new(0.0, 1.25, 0.0));
                add_sculpted_head(&mut m, 1.34, 1.04, &fc);
                add_warrior_beard(&mut m, 1.34, 1.06, true, [0.36, 0.25, 0.16, MAT_MATTE]);
                m.add_elliptical_lathe(
                    &[
                        (0.088, 0.096, 1.38),
                        (0.086, 0.094, 1.44),
                        (0.068, 0.074, 1.50),
                        (0.0, 0.0, 1.52),
                    ],
                    14,
                    Mat4::IDENTITY,
                    fc.armor,
                );
                m.add_torus(0.098, 0.018, 18, 6, tr(0.0, 1.43, 0.0), fc.gold);
                // Royal Agatha Velvet Cap of Maintenance nested cleanly inside the Imperial Arched Crown!
                m.add_sphere(0.082, 12, 8, tf(Vec3::new(0.0, 1.54, 0.0), Vec3::ZERO, Vec3::new(1.0, 0.85, 1.0)), fc.cloth);
                for i in 0..8 {
                    let a = (i as f32 / 8.0) * TAU;
                    let ph = if i % 2 == 0 { 0.130 } else { 0.082 };
                    m.add_cone(0.020, ph, 5, tr(a.cos() * 0.098, 1.44 + ph * 0.5, a.sin() * 0.098), fc.gold);
                }
                for k in 0..4 {
                    let a = (k as f32 / 4.0) * TAU;
                    let p0 = Vec3::new(a.cos() * 0.098, 1.46, a.sin() * 0.098);
                    let pm = Vec3::new(a.cos() * 0.068, 1.63, a.sin() * 0.068);
                    let pt = Vec3::new(0.0, 1.69, 0.0);
                    m.add_limb_seg(p0, pm, 0.010, 0.009, fc.gold);
                    m.add_limb_seg(pm, pt, 0.009, 0.008, fc.gold);
                }
                m.add_sphere(0.036, 10, 8, tr(0.0, 1.71, 0.0), fc.gold);
                m.add_box(Vec3::new(0.018, 0.115, 0.016), tr(0.0, 1.81, 0.0), fc.gold);
                m.add_box(Vec3::new(0.078, 0.018, 0.016), tr(0.0, 1.84, 0.0), fc.gold);
                // Left Arm holding Royal Heraldic Heater Shield; Right Arm wielding Two-Handed Gothic Greatsword!
                m.set_bone(BONE_LEFT_ARM, Vec3::new(-0.20, 1.18, 0.0));
                let l_hand = Vec3::new(-0.22, 1.00, 0.18);
                m.add_armored_arm(Vec3::new(-0.20, 1.18, 0.0), Vec3::new(-0.26, 1.05, 0.06), l_hand, 0.90, fc.armor, fc.gold, fc.cloth);
                m.add_heater_shield(0.165, 0.40, tf(Vec3::new(-0.22, 1.00, 0.24), Vec3::new(-0.08, -0.34, 0.05), Vec3::ONE), fc.cloth, fc.gold, fc.core);
                m.set_bone(BONE_RIGHT_ARM, Vec3::new(0.20, 1.18, 0.0));
                let r_hand = Vec3::new(0.25, 1.06, 0.18);
                m.add_armored_arm(Vec3::new(0.20, 1.18, 0.0), Vec3::new(0.27, 1.05, 0.05), r_hand, 0.90, fc.armor, fc.gold, fc.cloth);
                let g_tf = tf(r_hand, Vec3::new(0.12, 0.34, -0.08), Vec3::ONE);
                m.add_greatsword(0.98, g_tf, fc.blade, fc.gold, fc.cloth, fc.core);
            } else {
                // MASON BLACK KING — Authentic 16th-Century Ottoman Sultan (Suleiman the Magnificent / Mehmed II)!
                // ZERO CARTOON SNOWMAN BALLS OR DEVIL HORNS!
                // Open-front imperial crimson brocade Kaftan with sable-fur collar & lapels over gleaming blackened-steel
                // Krug mirror-plate armor (iconic circular gold-inlaid chest mirror disc!), towering fluted Suleymanic Kavuk turban
                // with jeweled ruby Sorguç heron-feather plume, curved Yalman Kilij saber & embossed circular Ottoman Kalkan shield!
                add_biped_legs(&mut m, 0.68, 0.104, 1.12, 0.056, false, &fc);
                // Gleaming Blackened-Steel & Gold-Damascened Ottoman Krug Mirror-Armor Cuirass underneath the open Kaftan!
                m.set_bone(BONE_TORSO, Vec3::new(0.0, 0.68, 0.0));
                add_gothic_cuirass(&mut m, 0.66, 1.12, false, &fc);
                // Iconic Circular Ottoman Krug (Chahar-Aina) Polished Mirror-Steel Breast Disc with Gold Sunburst Rim & Ruby Core!
                let krug_tf = tf(Vec3::new(0.0, 1.02, 0.124), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE);
                m.add_cylinder(0.098, 0.098, 0.018, 16, krug_tf, fc.blade);
                m.add_torus(0.098, 0.013, 16, 5, krug_tf, fc.gold);
                m.add_torus(0.056, 0.008, 14, 4, tf(Vec3::new(0.0, 1.02, 0.132), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.gold);
                m.add_sphere(0.028, 8, 6, tr(0.0, 1.02, 0.138), fc.core);
                // Magnificent Open-Front Imperial Crimson Brocade Kaftan Side & Rear Panels with Sable-Fur Lapels!
                for sx in [-1.0f32, 1.0] {
                    m.add_box(Vec3::new(0.072, 0.52, 0.125), tf(Vec3::new(sx * 0.165, 0.56, -0.02), Vec3::new(0.0, 0.0, -sx * 0.12), Vec3::ONE), fc.cloth);
                    m.add_box(Vec3::new(0.022, 0.53, 0.028), tf(Vec3::new(sx * 0.122, 0.56, 0.102), Vec3::new(0.0, 0.0, -sx * 0.08), Vec3::ONE), sable_fur);
                    m.add_box(Vec3::new(0.078, 0.018, 0.130), tf(Vec3::new(sx * 0.215, 0.06, -0.02), Vec3::new(0.0, 0.0, -sx * 0.12), Vec3::ONE), fc.gold);
                }
                // Contoured Sable-Fur Imperial Kaftan Shoulder Mantle (ZERO Floating Donut!) + Cloak Sweep!
                m.add_elliptical_lathe(
                    &[
                        (0.222, 0.158, 1.13),
                        (0.200, 0.146, 1.21),
                        (0.118, 0.104, 1.28),
                        (0.084, 0.080, 1.31),
                    ],
                    18,
                    Mat4::IDENTITY,
                    sable_fur,
                );
                add_layered_pauldrons(&mut m, 1.18, 0.190, 1.10, false, &fc);
                m.add_flowing_cloak(0.30, 0.56, 1.14, 0.11, false, tr(0.0, 1.24, -0.13), fc.cloak);
                // Seated Ottoman Sultan Head + Menacing Historically Proportioned Ottoman Chichak War-Turban Helmet (ZERO Balloon Acorn!)
                m.set_bone(BONE_HEAD, Vec3::new(0.0, 1.25, 0.0));
                add_sculpted_head(&mut m, 1.34, 1.04, &fc);
                add_warrior_beard(&mut m, 1.34, 1.08, true, [0.08, 0.06, 0.07, MAT_MATTE]);
                // Pointed Forged Blackened-Steel Ottoman Spiked Helmet Core + Nasal Guard!
                m.add_elliptical_lathe(
                    &[
                        (0.088, 0.094, 1.40),
                        (0.096, 0.100, 1.50),
                        (0.074, 0.078, 1.64),
                        (0.032, 0.034, 1.74),
                        (0.0, 0.0, 1.78),
                    ],
                    16,
                    Mat4::IDENTITY,
                    fc.armor,
                );
                m.add_box(Vec3::new(0.011, 0.078, 0.014), tr(0.0, 1.36, 0.088), fc.gold); // Ottoman nasal bar
                // Sleek Proportionate Pleated Obsidian & Crimson Turban Wrap around Helmet Brow (r=0.128 — dignified & fierce!)
                let turban_silk = [0.11, 0.11, 0.14, MAT_MATTE];
                m.add_elliptical_lathe(
                    &[
                        (0.0, 0.0, 1.39),
                        (0.114, 0.120, 1.43),
                        (0.132, 0.138, 1.50),
                        (0.124, 0.130, 1.57),
                        (0.092, 0.098, 1.63),
                    ],
                    18,
                    Mat4::IDENTITY,
                    turban_silk,
                );
                m.add_torus(0.128, 0.016, 18, 6, tf(Vec3::new(0.0, 1.50, 0.0), Vec3::new(0.28, 0.0, 0.14), Vec3::ONE), fc.cloth);
                m.add_torus(0.126, 0.013, 18, 5, tf(Vec3::new(0.0, 1.52, 0.0), Vec3::new(-0.26, 0.0, -0.15), Vec3::ONE), fc.gold);
                m.add_torus(0.104, 0.012, 16, 5, tr(0.0, 1.42, 0.0), fc.gold);
                // Forged Bronze Crescent Finial + Imperial Sorguç Heron-Feather Aigrette Plume!
                m.add_cone(0.016, 0.10, 6, tr(0.0, 1.81, 0.0), fc.gold);
                m.add_torus(0.040, 0.009, 12, 5, tf(Vec3::new(0.0, 1.87, 0.0), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.gold);
                m.add_sphere(0.032, 10, 8, tr(0.0, 1.54, 0.136), fc.gold);
                m.add_sphere(0.019, 8, 6, tr(0.0, 1.54, 0.152), fc.core);
                m.add_cone(0.032, 0.24, 8, tf(Vec3::new(0.0, 1.69, 0.128), Vec3::new(-0.20, 0.0, 0.0), Vec3::ONE), [0.09, 0.09, 0.11, MAT_MATTE]);
                m.add_cone(0.018, 0.20, 6, tf(Vec3::new(0.0, 1.68, 0.140), Vec3::new(-0.18, 0.0, 0.0), Vec3::ONE), fc.gold);
                // Left Arm bearing Authentic Embossed Circular Ottoman Kalkan War-Shield!
                m.set_bone(BONE_LEFT_ARM, Vec3::new(-0.20, 1.18, 0.0));
                let l_hand = Vec3::new(-0.22, 1.02, 0.18);
                m.add_armored_arm(Vec3::new(-0.20, 1.18, 0.0), Vec3::new(-0.26, 1.06, 0.06), l_hand, 0.90, fc.cloth, fc.gold, fc.dark_plate);
                m.add_round_kalkan_shield(0.185, tf(Vec3::new(-0.23, 1.02, 0.24), Vec3::new(-0.08, -0.34, 0.04), Vec3::ONE), fc.cloth, fc.gold, fc.core);
                // Right Arm wielding Authentic Curved Ottoman Kilij with Dramatic Flared Yalman False-Edge Tip!
                m.set_bone(BONE_RIGHT_ARM, Vec3::new(0.20, 1.18, 0.0));
                let r_hand = Vec3::new(0.25, 1.06, 0.18);
                m.add_armored_arm(Vec3::new(0.20, 1.18, 0.0), Vec3::new(0.27, 1.05, 0.05), r_hand, 0.90, fc.cloth, fc.gold, fc.dark_plate);
                let k_tf = tf(r_hand, Vec3::new(0.14, 0.72, -0.20), Vec3::ONE);
                m.add_cutlass_hilt(k_tf, fc.cloth, fc.gold);
                m.add_curved_saber_blade(0.94, 0.050, 0.22, 0.62, 0.017, k_tf * tr(0.0, 0.04, 0.0), fc.blade);
            }
        }
    }

    m.bake_piece_ao();
    m
}

// 2-Tier Museum-Grade 45° Chamfered Marble Chessboard Tile (true beveled stone edges catch gleaming sunlight & rain glints!)
pub fn build_tile_mesh(is_light: bool) -> MeshData {
    let mut m = MeshData::new();
    let mat = if is_light { MAT_TILE_LIGHT } else { MAT_TILE_DARK };
    let col = [1.0, 1.0, 1.0, mat + 0.96];
    let bevel_col = [1.0, 1.0, 1.0, mat + 0.88];
    let gold = [0.70, 0.55, 0.25, MAT_GOLD_GLINT + 0.90];
    // Recessed gilded brass grout bed & stone plinth base
    m.add_box(Vec3::new(0.490, 0.030, 0.490), tr(0.0, -0.068, 0.0), gold);
    m.add_box(Vec3::new(0.474, 0.040, 0.474), tr(0.0, -0.024, 0.0), bevel_col);
    // True 4-sided 45° beveled marble chamfer rising cleanly from y = 0.016 (0.474) to flat playing top y = 0.040 (0.448)!
    let o = 0.474f32;
    let i = 0.448f32;
    let y0 = 0.016f32;
    let y1 = 0.040f32;
    let t0 = Vec3::new(-i, y1, -i);
    let t1 = Vec3::new( i, y1, -i);
    let t2 = Vec3::new( i, y1,  i);
    let t3 = Vec3::new(-i, y1,  i);
    let b0 = Vec3::new(-o, y0, -o);
    let b1 = Vec3::new( o, y0, -o);
    let b2 = Vec3::new( o, y0,  o);
    let b3 = Vec3::new(-o, y0,  o);
    m.push_quad(t0, t3, t2, t1, Vec3::Y, col);
    m.push_quad(b0, t0, t1, b1, Vec3::new(0.0, 0.72, -0.70).normalize(), bevel_col);
    m.push_quad(b1, t1, t2, b2, Vec3::new(0.70, 0.72, 0.0).normalize(), bevel_col);
    m.push_quad(b2, t2, t3, b3, Vec3::new(0.0, 0.72, 0.70).normalize(), bevel_col);
    m.push_quad(b3, t3, t0, b0, Vec3::new(-0.70, 0.72, 0.0).normalize(), bevel_col);
    m
}

// DOUBLED-DETAIL Sunlit Golden-Hour Chivalry Siege Valley + Ornate Gothic War-Table + Twin Castles + Flying Buttresses + Palisades + Watermill + 8 GPU-Wind Banners!
// (ALL merged into ONE single ultra-fast static mesh = 1 draw call at 120 FPS!)
pub fn build_chivalry_world_mesh() -> MeshData {
    let mut m = MeshData::new();

    let frame = [0.11, 0.13, 0.18, MAT_MATTE]; // Dark slate war-table chassis
    let gold = [0.80, 0.64, 0.28, MAT_GOLD_GLINT]; // Warm sunlit antique gold
    let stone = [0.54, 0.52, 0.48, MAT_STONE_MASONRY]; // Sunlit medieval limestone
    let stone_dark = [0.34, 0.33, 0.34, MAT_STONE_MASONRY]; // Weathered granite ashlar
    let timber = [0.34, 0.22, 0.13, MAT_WOOD_TIMBER]; // Warm medieval oak
    let agatha_roof = [0.12, 0.34, 0.72, MAT_MATTE]; // Authentic Agatha Royal Slate-Blue shingles
    let mason_roof = [0.46, 0.11, 0.12, MAT_MATTE]; // Rich weathered Mason oxblood shingles
    let meadow = [0.22, 0.32, 0.17, MAT_MEADOW_TERRAIN];
    let pine_dark = [0.13, 0.24, 0.15, MAT_MATTE]; // Sunlit Nordic conifer
    let pine_hi = [0.20, 0.34, 0.19, MAT_MATTE]; // Highland spruce
    let rock = [0.40, 0.38, 0.38, MAT_ALPINE_ROCK];
    let snow = [0.86, 0.89, 0.94, MAT_MATTE];
    let flame = [1.0, 0.64, 0.22, MAT_EMISSIVE]; // Warm natural medieval torch fire
    let ember_forge = [1.0, 0.36, 0.12, MAT_EMISSIVE];
    let window_glow = [1.0, 0.80, 0.42, MAT_EMISSIVE]; // Warm candlelight
    let crystal = [1.0, 0.66, 0.24, MAT_EMISSIVE];
    let plaza_c = [1.0, 1.0, 1.0, MAT_PLAZA];
    let water_c = [1.0, 1.0, 1.0, MAT_WATER];
    let banner_w = [1.0, 1.0, 1.0, MAT_CLOAK_AGATHA];
    let banner_b = [1.0, 1.0, 1.0, MAT_CLOAK_MASON];

    // ==================== 1. POLISHED MUSEUM WAR-TABLE CHASSIS (STEPPED EBONY-WALNUT + INLAID CHAMPAGNE-BRASS!) ====================
    // Main stepped obsidian-slate & dark oak heirloom frame cleanly below tiles (top y = -0.07)
    m.add_box(Vec3::new(4.84, 0.22, 4.84), tr(0.0, -0.29, 0.0), frame);
    m.add_box(Vec3::new(4.92, 0.065, 4.92), tr(0.0, -0.45, 0.0), timber);
    m.add_box(Vec3::new(4.42, 0.15, 4.42), tr(0.0, -0.62, 0.0), stone_dark);
    m.add_cylinder(3.4, 5.6, 0.86, 20, tr(0.0, -1.12, 0.0), stone_dark);
    m.add_torus(4.44, 0.058, 24, 6, tr(0.0, -0.76, 0.0), gold);
    // Warm recessed brass grout bed underneath tiles (top y = -0.055, clearly above frame top -0.07!)
    m.add_box(Vec3::new(4.08, 0.015, 4.08), tr(0.0, -0.062, 0.0), gold);
    // Crisp flush mitered double brass perimeter rails & recessed ebony channel (zero coplanar overlap!)
    for s in [-4.74f32, 4.74] {
        m.add_box(Vec3::new(4.84, 0.044, 0.062), tr(0.0, -0.044, s), gold);
        m.add_box(Vec3::new(0.062, 0.044, 4.84), tr(s, -0.044, 0.0), gold);
        m.add_box(Vec3::new(4.52, 0.018, 0.026), tr(0.0, -0.054, s * 0.946), gold);
        m.add_box(Vec3::new(0.026, 0.018, 4.52), tr(s * 0.946, -0.054, 0.0), gold);
        m.add_box(Vec3::new(4.14, 0.016, 0.020), tr(0.0, -0.052, s * 0.868), gold);
        m.add_box(Vec3::new(0.020, 0.016, 4.14), tr(s * 0.868, -0.052, 0.0), gold);
    }
    // Clean sculpted brass corner brackets & flush side pilasters
    for s in [-3.0f32, -1.5, 0.0, 1.5, 3.0] {
        for side in [-4.85f32, 4.85] {
            m.add_box(Vec3::new(0.12, 0.16, 0.036), tr(s, -0.29, side), gold);
            m.add_box(Vec3::new(0.036, 0.16, 0.12), tr(side, -0.29, s), gold);
        }
    }
    // 4 Corner Sculpted Gothic Brazier-Lantern Turrets (with 4 Forged Brass Corner Lantern Struts + Spire Finial)
    for (cx, cz) in [(-4.74, -4.74), (4.74, -4.74), (-4.74, 4.74), (4.74, 4.74)] {
        m.add_cylinder(0.46, 0.32, 0.50, 8, tr(cx, -0.10, cz), frame);
        m.add_torus(0.42, 0.036, 12, 5, tr(cx, -0.32, cz), gold);
        m.add_torus(0.30, 0.034, 12, 5, tr(cx, 0.16, cz), gold);
        m.add_cylinder(0.22, 0.25, 0.18, 8, tr(cx, 0.28, cz), frame);
        for k in 0..4 {
            let a = (k as f32 / 4.0) * TAU + PI * 0.25;
            m.add_cylinder(0.024, 0.020, 0.42, 6, tr(cx + a.cos() * 0.20, 0.54, cz + a.sin() * 0.20), gold);
        }
        m.add_torus(0.22, 0.022, 12, 5, tr(cx, 0.74, cz), gold);
        m.add_sphere(0.155, 8, 6, tr(cx, 0.50, cz), if cz > 0.0 { crystal } else { ember_forge });
        m.add_cone(0.25, 0.28, 8, tr(cx, 0.87, cz), gold);
        m.add_sphere(0.055, 6, 5, tr(cx, 1.03, cz), gold);
    }
    // 8 Towering GPU-Wind Billowing Agatha & Mason War-Banners (generously spaced back from the board!)
    for (bx, bz, is_w, yaw, h_sc) in [
        (-7.15f32,  5.85f32, true,   0.42f32, 1.05f32),
        ( 7.15,     5.85,    true,  -0.42,    1.05),
        (-7.15,    -5.85,    false,  PI - 0.42, 1.05),
        ( 7.15,    -5.85,    false,  PI + 0.42, 1.05),
        (-14.20,   11.60,    true,   0.52,    1.42),
        ( 14.20,   11.60,    true,  -0.52,    1.42),
        (-14.20,  -11.60,    false,  PI - 0.52, 1.42),
        ( 14.20,  -11.60,    false,  PI + 0.52, 1.42),
    ] {
        m.add_cylinder(0.036 * h_sc, 0.026 * h_sc, 2.55 * h_sc, 6, tr(bx, 0.85 * h_sc - 0.35, bz), gold);
        m.add_cylinder(0.020 * h_sc, 0.020 * h_sc, 0.66 * h_sc, 6, tf(Vec3::new(bx, 2.02 * h_sc - 0.35, bz), Vec3::new(0.0, yaw, PI * 0.5), Vec3::ONE), gold);
        m.add_cone(0.060 * h_sc, 0.22 * h_sc, 6, tr(bx, 2.28 * h_sc - 0.35, bz), gold);
        m.add_flowing_cloak(
            0.52 * h_sc,
            0.36 * h_sc,
            1.35 * h_sc,
            0.03,
            !is_w,
            tf(Vec3::new(bx, 2.00 * h_sc - 0.35, bz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE),
            if is_w { banner_w } else { banner_b },
        );
    }

    // ==================== 2. EXPANSIVE GRAND SUNLIT COUNCIL TERRACE, WIDE VALLEY MEADOWS & SAPPHIRE MOAT ====================
    // Sweeping wide royal terrace (r = 17.6 inner, r = 25.4 outer bastion — generous breathing room around the 8x8 board!)
    m.add_cylinder(18.8, 17.6, 0.60, 28, tr(0.0, -1.82, 0.0), stone);
    m.add_cylinder(27.0, 25.4, 0.96, 28, tr(0.0, -2.50, 0.0), stone_dark);
    m.add_ring(0.0, 17.56, 36, tr(0.0, -1.46, 0.0), plaza_c);
    // Vast Sunlit Highland Valley Basin + Sweeping Sapphire Moat River Ring + Stone Embankment Curb
    m.add_ring(36.0, 124.0, 40, tr(0.0, -2.86, 0.0), meadow);
    m.add_ring(25.4, 36.8, 44, tr(0.0, -3.08, 0.0), water_c);
    m.add_torus(36.4, 0.48, 36, 5, tr(0.0, -2.76, 0.0), stone_dark);

    // 12 Grand Fluted Colonnade Columns at r = 17.8 (framing the sweeping arena cleanly!) + 32 Outer Bastion Parapet Merlons at r = 24.8!
    for i in 0..12 {
        let a = (i as f32 / 12.0) * TAU + PI / 12.0;
        let (cx, cz) = (a.cos() * 17.8, a.sin() * 17.8);
        m.add_cylinder(0.46, 0.35, 3.8, 10, tr(cx, 0.52, cz), stone);
        m.add_torus(0.48, 0.085, 12, 6, tr(cx, -1.32, cz), gold);
        m.add_box(Vec3::new(0.58, 0.18, 0.58), tr(cx, 2.48, cz), stone);
        m.add_cylinder(0.35, 0.46, 0.26, 10, tr(cx, 2.70, cz), gold);
        m.add_sphere(0.26, 8, 6, tr(cx, 3.02, cz), if cz > 0.0 { flame } else { ember_forge });
    }
    for i in 0..32 {
        let a = (i as f32 / 32.0) * TAU;
        let wt = tf(Vec3::new(a.cos() * 24.8, -1.36, a.sin() * 24.8), Vec3::new(0.0, -a + PI * 0.5, 0.0), Vec3::ONE);
        m.add_box(Vec3::new(2.4, 0.68, 0.46), wt, stone);
        if i % 2 == 0 {
            m.add_box(Vec3::new(0.58, 0.40, 0.50), wt * tr(0.0, 0.54, 0.0), stone);
        }
    }

    // ==================== 3. GRAND ARCHED CAUSEWAY BRIDGES, GATEHOUSES, WATERMILL & VIADUCTS ====================
    for sz in [-1.0f32, 1.0] {
        m.add_box(Vec3::new(3.2, 0.32, 6.2), tr(0.0, -2.24, sz * 29.8), stone);
        m.add_box(Vec3::new(0.28, 0.56, 6.2), tr(-3.15, -1.70, sz * 29.8), stone);
        m.add_box(Vec3::new(0.28, 0.56, 6.2), tr( 3.15, -1.70, sz * 29.8), stone);
        // Sculpted Bridge Piers dipping into Wide Sapphire Moat
        for bz in [27.4f32, 32.4] {
            for bx in [-3.15f32, 3.15] {
                m.add_cylinder(0.48, 0.38, 2.4, 8, tr(bx, -2.4, sz * bz), stone_dark);
                m.add_cylinder(0.34, 0.24, 1.55, 8, tr(bx, -0.90, sz * bz), stone);
                m.add_sphere(0.38, 8, 6, tr(bx, 0.16, sz * bz), flame);
            }
        }
        // Grand Triumphal Causeway Gatehouse with Pointed Turrets & Portcullis Arch at z = ±25.2
        let gz = sz * 25.2;
        for sx in [-3.85f32, 3.85] {
            m.add_box(Vec3::new(1.05, 2.65, 1.08), tr(sx, 0.28, gz), stone);
            m.add_cone(1.32, 2.7, 8, tr(sx, 4.05, gz), if sz > 0.0 { agatha_roof } else { mason_roof });
            m.add_box(Vec3::new(0.26, 0.42, 0.26), tr(sx, 1.45, gz - sz * 1.10), window_glow);
        }
        m.add_box(Vec3::new(4.15, 0.70, 1.00), tr(0.0, 2.30, gz), stone);
        for mx in [-2.2f32, -1.1, 0.0, 1.1, 2.2] {
            m.add_box(Vec3::new(0.32, 0.34, 0.36), tr(mx, 3.14, gz), stone);
        }
        let is_ag = sz > 0.0;
        let face_yaw = if is_ag { PI } else { 0.0 };
        m.add_heater_shield(
            0.86,
            1.60,
            tf(Vec3::new(0.0, 2.30, gz - sz * 1.08), Vec3::new(0.0, face_yaw, 0.0), Vec3::ONE),
            if is_ag { agatha_roof } else { mason_roof },
            gold,
            if is_ag { crystal } else { ember_forge },
        );
        for sx in [-3.85f32, 3.85] {
            m.add_flowing_cloak(
                0.84,
                0.62,
                2.05,
                0.04,
                !is_ag,
                tf(Vec3::new(sx, 2.45, gz - sz * 1.14), Vec3::new(0.0, face_yaw, 0.0), Vec3::ONE),
                if is_ag { banner_w } else { banner_b },
            );
        }
    }
    // Medieval Timber Watermill House & Stone Dock along the East River Moat
    m.add_box(Vec3::new(2.4, 2.0, 2.0), tr(29.8, -1.2, 13.2), stone);
    m.add_cone(2.9, 2.6, 4, tf(Vec3::new(29.8, 1.9, 13.2), Vec3::new(0.0, PI * 0.25, 0.0), Vec3::ONE), agatha_roof);
    m.add_box(Vec3::new(0.38, 0.60, 0.16), tr(27.4, -1.0, 13.2), window_glow);
    m.add_cylinder(0.15, 0.15, 1.0, 6, tf(Vec3::new(27.6, -1.9, 13.2), Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE), timber);
    // East & West Roman/Gothic Stone Viaducts + Signal Beacon Watchtowers
    for sx in [-1.0f32, 1.0] {
        let vx = sx * 40.0;
        m.add_box(Vec3::new(0.86, 0.62, 16.5), tr(vx, 1.65, 0.0), stone);
        for vz in [-12.8f32, -6.4, 0.0, 6.4, 12.8] {
            m.add_box(Vec3::new(0.72, 3.6, 0.72), tr(vx, -1.65, vz), stone);
            m.add_torus(2.2, 0.26, 10, 6, tf(Vec3::new(vx, 0.15, vz + 3.2), Vec3::new(0.0, PI * 0.5, 0.0), Vec3::ONE), stone);
        }
        for tz in [-16.5f32, 16.5] {
            m.add_cylinder(2.05, 1.50, 10.6, 10, tr(vx, 1.5, tz), stone);
            m.add_cylinder(1.68, 1.92, 1.15, 10, tr(vx, 6.9, tz), gold);
            m.add_sphere(0.95, 10, 8, tr(vx, 8.1, tz), flame);
        }
    }

    // ==================== 4. GRAND AGATHA SOUTH CATHEDRAL KEEP & MASON NORTH FORGE CITADEL (z = ±38.5) ====================
    // Agatha Knights Southern Gothic Castle & Cathedral Complex
    m.add_box(Vec3::new(19.0, 2.20, 0.95), tr(0.0, -0.55, 38.5), stone);
    for mx in (-18..=18).step_by(2) {
        m.add_box(Vec3::new(0.50, 0.48, 1.02), tr(mx as f32, 1.85, 38.5), stone);
    }
    m.add_box(Vec3::new(6.8, 3.8, 2.9), tr(0.0, 2.4, 41.2), stone);
    m.add_cone(3.7, 9.2, 10, tr(0.0, 10.4, 41.2), agatha_roof);
    m.add_sphere(1.28, 14, 10, tr(0.0, 3.0, 38.4), window_glow);
    m.add_torus(1.32, 0.16, 18, 6, tf(Vec3::new(0.0, 3.0, 38.4), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), gold);
    for sx in [-7.0f32, 7.0] {
        m.add_box(Vec3::new(0.65, 2.8, 0.80), tr(sx * 1.15, 1.0, 40.8), stone);
        m.add_box(Vec3::new(1.8, 0.42, 0.52), tf(Vec3::new(sx * 1.02, 2.9, 40.8), Vec3::new(0.0, 0.0, -sx.signum() * 0.52), Vec3::ONE), stone);
    }
    for sx in [-9.2f32, 9.2] {
        m.add_cylinder(2.45, 1.95, 11.0, 12, tr(sx, 2.6, 37.8), stone);
        m.add_torus(2.08, 0.19, 14, 6, tr(sx, 7.9, 37.8), gold);
        m.add_cone(2.55, 6.4, 12, tr(sx, 11.1, 37.8), agatha_roof);
        m.add_sphere(0.38, 8, 6, tr(sx, 14.5, 37.8), gold);
        m.add_box(Vec3::new(0.36, 1.05, 0.18), tr(sx, 4.4, 35.6), window_glow);
    }
    for sx in [-18.2f32, 18.2] {
        m.add_cylinder(1.80, 1.48, 8.2, 10, tr(sx, 1.3, 37.5), stone);
        m.add_cone(1.94, 4.6, 10, tr(sx, 7.6, 37.5), agatha_roof);
    }

    // Mason Order Northern Spiked Iron Citadel & Imperial War-Palace
    m.add_box(Vec3::new(19.0, 2.20, 0.95), tr(0.0, -0.55, -38.5), stone_dark);
    for mx in (-18..=18).step_by(2) {
        m.add_cone(0.48, 1.25, 4, tr(mx as f32, 2.15, -38.5), frame);
    }
    m.add_cylinder(5.8, 5.1, 6.8, 16, tr(0.0, 1.1, -39.8), stone_dark);
    m.add_sphere(5.1, 18, 12, tr(0.0, 4.4, -39.8), mason_roof);
    m.add_torus(5.16, 0.24, 20, 6, tr(0.0, 4.5, -39.8), gold);
    m.add_cone(0.42, 3.0, 8, tr(0.0, 10.6, -39.8), gold);
    for sx in [-5.8f32, 5.8] {
        m.add_cylinder(1.58, 1.22, 8.8, 10, tr(sx, 1.9, -39.2), stone_dark);
        m.add_sphere(1.12, 10, 8, tr(sx, 6.6, -39.2), ember_forge);
    }
    for (mx, mz, mh) in [(-10.0f32, -37.2f32, 1.18f32), (10.0, -37.2, 1.18), (-18.0, -38.2, 0.98), (18.0, -38.2, 0.98)] {
        m.add_cylinder(0.88, 0.58, 13.4 * mh, 10, tr(mx, 3.5 * mh, mz), stone_dark);
        m.add_cone(0.80, 3.8 * mh, 10, tr(mx, 11.8 * mh, mz), mason_roof);
        m.add_torus(0.90, 0.18, 12, 6, tr(mx, 6.8 * mh, mz), gold);
        m.add_cylinder(0.76, 0.76, 0.48, 8, tr(mx, 7.1 * mh, mz), ember_forge);
    }

    // ==================== 5. EXPANSIVE SIEGE TREBUCHETS, PALISADES, HILLTOP KEEPS, WAR-CAMPS, FOREST & TOWERING ALPS ====================
    for (tx, tz, yaw) in [
        (-25.8f32,  20.5f32, -0.58f32), ( 25.8,  20.5,  0.58),
        (-25.8,    -20.5,    -2.56),    ( 25.8, -20.5,  2.56),
    ] {
        m.add_box(Vec3::new(1.55, 0.22, 2.0), tf(Vec3::new(tx, -2.65, tz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE), timber);
        m.add_box(Vec3::new(0.18, 2.2, 0.18), tf(Vec3::new(tx - 0.95, -0.85, tz), Vec3::new(0.22, yaw, -0.18), Vec3::ONE), timber);
        m.add_box(Vec3::new(0.18, 2.2, 0.18), tf(Vec3::new(tx + 0.95, -0.85, tz), Vec3::new(0.22, yaw,  0.18), Vec3::ONE), timber);
        m.add_box(Vec3::new(0.18, 0.18, 3.30), tf(Vec3::new(tx, 0.95, tz), Vec3::new(-0.46, yaw, 0.0), Vec3::ONE), timber);
        m.add_box(Vec3::new(0.62, 0.62, 0.62), tr(tx, -1.1, tz - if tz > 0.0 { 0.9 } else { -0.9 }), stone_dark);
        m.add_sphere(0.54, 8, 6, tr(tx, 2.35, tz + if tz > 0.0 { 2.05 } else { -2.05 }), flame);
    }
    // Sharpened Timber Siege Palisades ringing the Outer War-Camps at r = 42.5!
    for i in 0..28 {
        let ang = (i as f32 / 28.0) * TAU;
        if ang.sin().abs() > 0.88 && ang.cos().abs() < 0.25 {
            continue;
        }
        let r = 42.5;
        let (px, pz) = (ang.cos() * r, ang.sin() * r);
        for k in -1..=1 {
            let off = k as f32 * 0.60;
            let tx = px - ang.sin() * off;
            let tz = pz + ang.cos() * off;
            m.add_cylinder(0.13, 0.04, 2.05, 6, tf(Vec3::new(tx, -2.0, tz), Vec3::new(0.25 * ang.sin(), 0.0, -0.25 * ang.cos()), Vec3::ONE), timber);
        }
    }
    // 4 Distant Alpine Hilltop Signal Fortresses
    for (kx, kz, is_ag) in [(-52.0f32, 23.5f32, true), (52.0, 23.5, true), (-52.0, -23.5, false), (52.0, -23.5, false)] {
        m.add_cylinder(2.85, 2.30, 9.2, 10, tr(kx, 3.0, kz), stone);
        m.add_cone(3.00, 5.8, 10, tr(kx, 10.2, kz), if is_ag { agatha_roof } else { mason_roof });
        m.add_sphere(0.86, 8, 6, tr(kx, 13.6, kz), flame);
    }
    // 8 Outer War-Camp Campfires + Sculpted Pavilions across the meadows
    for (fx, fz, is_ag) in [
        (-17.5f32, 24.5f32, true), (17.5, 24.5, true), (-24.0, 29.0, true), (24.0, 29.0, true),
        (-17.5, -24.5, false), (17.5, -24.5, false), (-24.0, -29.0, false), (24.0, -29.0, false),
    ] {
        m.add_torus(0.78, 0.20, 10, 6, tr(fx, -2.72, fz), stone_dark);
        m.add_sphere(0.56, 8, 6, tr(fx, -2.18, fz), flame);
        let tx = fx + if fx < 0.0 { -2.6 } else { 2.6 };
        m.add_cylinder(1.78, 1.56, 1.56, 10, tr(tx, -1.96, fz), stone);
        m.add_cone(1.96, 2.25, 10, tr(tx, -0.15, fz), if is_ag { agatha_roof } else { mason_roof });
        m.add_sphere(0.26, 6, 4, tr(tx, 1.02, fz), gold);
    }
    // 56 Dense Multi-Tier Nordic Pine & Ancient Cypress Groves ringing the expansive valley!
    for i in 0..56 {
        let side = if i % 2 == 0 { -1.0f32 } else { 1.0 };
        let a = (if side > 0.0 { 0.0 } else { PI }) + (((i >> 1) as f32 / 28.0) - 0.5) * 2.15;
        let r = 39.5 + ((i * 7) % 19) as f32;
        let sc = 0.92 + ((i * 5) % 6) as f32 * 0.18;
        let (tx, tz) = (a.cos() * r, a.sin() * r);
        m.add_cylinder(0.26 * sc, 0.16 * sc, 2.4 * sc, 6, tr(tx, -2.0 + sc * 0.4, tz), timber);
        m.add_cone(1.52 * sc, 3.4 * sc, 6, tr(tx, -0.7 + sc * 0.45, tz), pine_dark);
        m.add_cone(1.24 * sc, 3.0 * sc, 6, tr(tx,  0.6 + sc * 0.72, tz), pine_hi);
        m.add_cone(0.90 * sc, 2.6 * sc, 6, tr(tx,  1.8 + sc * 0.95, tz), pine_dark);
        m.add_cone(0.52 * sc, 2.0 * sc, 6, tr(tx,  2.8 + sc * 1.15, tz), pine_hi);
    }
    // 32 Monumental Snow-Capped Sunlit Alpine Mountain Peaks forming a vast panoramic horizon (r = 58..92)!
    for i in 0..32 {
        let a = (i as f32 / 32.0) * TAU + 0.09;
        let outer = i % 2 == 0;
        let r = if outer { 76.0 + ((i * 7) % 16) as f32 } else { 58.0 + ((i * 5) % 11) as f32 };
        let hs = (if outer { 1.48 } else { 0.92 }) + ((i * 11) % 6) as f32 * 0.15;
        let ws = (if outer { 1.56 } else { 1.12 }) + ((i * 5) % 5) as f32 * 0.14;
        let (px, py, pz) = (a.cos() * r, -2.6 + hs * 5.8, a.sin() * r);
        m.add_cone(9.4 * ws, 21.5 * hs, 7, tr(px, py, pz), rock);
        if outer {
            m.add_cone(3.55 * ws, 7.9 * hs, 7, tr(px, py + hs * 6.9, pz), snow);
        }
    }

    // ==================== 6. GRAND CITADEL LANDMARKS (SPACIOUSLY FRAMING THE EXPANSIVE ARENA!) ====================
    let obsidian_statue = [0.14, 0.15, 0.18, MAT_STEEL_GLINT];

    // 6a. 4 Ornate Courtyard Armory Weapon & Shield Racks cleanly set back at x = ±12.4
    for (rx, rz, is_ag, yaw) in [
        (-12.4f32,  4.8f32, true,   0.45f32),
        ( 12.4,     4.8,    true,  -0.45),
        (-12.4,    -4.8,    false,  PI - 0.45),
        ( 12.4,    -4.8,    false,  PI + 0.45),
    ] {
        let rt = tf(Vec3::new(rx, -1.46, rz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE);
        m.add_box(Vec3::new(0.92, 0.10, 0.24), rt * tr(0.0, 0.10, 0.0), timber);
        m.add_cylinder(0.07, 0.06, 1.45, 6, rt * tr(-0.78, 0.75, 0.0), timber);
        m.add_cylinder(0.07, 0.06, 1.45, 6, rt * tr( 0.78, 0.75, 0.0), timber);
        m.add_box(Vec3::new(0.86, 0.08, 0.08), rt * tr(0.0, 1.38, 0.0), timber);
        for sx in [-0.46f32, -0.15, 0.15, 0.46] {
            m.add_cylinder(0.025, 0.022, 2.05, 6, rt * tr(sx, 1.05, 0.02), timber);
            m.add_cone(0.055, 0.28, 4, rt * tr(sx, 2.15, 0.02), [0.90, 0.94, 0.98, MAT_DAMASCUS_BLADE]);
        }
        m.add_heater_shield(
            0.34,
            0.74,
            rt * tr(0.0, 0.76, 0.16),
            if is_ag { agatha_roof } else { mason_roof },
            gold,
            if is_ag { crystal } else { ember_forge },
        );
    }

    // 6b. 8 Weathered Gothic Carved Stone Obelisk Lantern-Pilasters lining the Grand South & North Approaches
    for (sx, sz, is_ag, yaw) in [
        (-5.6f32,  14.4f32, true,  -0.35f32),
        ( 5.6,     14.4,    true,   0.35),
        (-5.6,     20.8,    true,  -0.35),
        ( 5.6,     20.8,    true,   0.35),
        (-5.6,    -14.4,    false,  PI + 0.35),
        ( 5.6,    -14.4,    false,  PI - 0.35),
        (-5.6,    -20.8,    false,  PI + 0.35),
        ( 5.6,    -20.8,    false,  PI - 0.35),
    ] {
        let base_y = if sz.abs() < 17.6 { -1.46 } else { -2.02 };
        let st = tf(Vec3::new(sx, base_y, sz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE);
        m.add_box(Vec3::new(0.76, 0.24, 0.76), st * tr(0.0, 0.24, 0.0), stone_dark);
        m.add_box(Vec3::new(0.58, 0.22, 0.58), st * tr(0.0, 0.66, 0.0), stone);
        m.add_cylinder(0.34, 0.22, 2.05, 8, st * tr(0.0, 1.80, 0.0), stone);
        m.add_torus(0.26, 0.036, 10, 5, st * tr(0.0, 2.82, 0.0), gold);
        m.add_cylinder(0.26, 0.32, 0.18, 8, st * tr(0.0, 2.96, 0.0), frame);
        for k in 0..4 {
            let a = (k as f32 / 4.0) * TAU + PI * 0.25;
            m.add_cylinder(0.022, 0.018, 0.44, 6, st * tr(a.cos() * 0.24, 3.26, a.sin() * 0.24), frame);
        }
        m.add_cone(0.30, 0.34, 4, st * tr(0.0, 3.62, 0.0), frame);
        m.add_sphere(0.15, 7, 5, st * tr(0.0, 3.18, 0.0), if is_ag { flame } else { ember_forge });
    }

    // 6c. 2 Moored Medieval War-Galleys / Longships with GPU-Wind Billowing Sails in the Broad Sapphire Moat (x = ±31.0)!
    for (gx, gz, is_ag, yaw) in [
        ( 31.0f32, -3.5f32, true,  0.14f32),
        (-31.0,     3.5,    false, PI + 0.14),
    ] {
        let gt = tf(Vec3::new(gx, -2.82, gz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE);
        m.add_box(Vec3::new(1.32, 0.58, 3.70), gt * tr(0.0, 0.28, 0.0), timber);
        m.add_cone(1.30, 2.4, 6, gt * tf(Vec3::new(0.0, 0.42, 4.65), Vec3::new(PI * 0.44, 0.0, 0.0), Vec3::ONE), timber);
        m.add_cone(1.18, 2.1, 6, gt * tf(Vec3::new(0.0, 0.46, -4.45), Vec3::new(-PI * 0.44, 0.0, 0.0), Vec3::ONE), timber);
        m.add_sphere(0.36, 7, 5, gt * tr(0.0, 1.22, 5.55), gold);
        for k in -2..=2 {
            let sz = k as f32 * 1.25;
            for sx in [-1.36f32, 1.36] {
                m.add_cylinder(0.36, 0.36, 0.08, 8, gt * tf(Vec3::new(sx, 0.74, sz), Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE), if is_ag { agatha_roof } else { mason_roof });
                m.add_sphere(0.12, 6, 4, gt * tr(sx + sx.signum() * 0.06, 0.74, sz), gold);
            }
        }
        m.add_cylinder(0.15, 0.10, 6.2, 7, gt * tr(0.0, 3.3, 0.2), timber);
        m.add_cylinder(0.09, 0.09, 3.9, 6, gt * tf(Vec3::new(0.0, 5.1, 0.2), Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE), timber);
        m.add_flowing_cloak(
            3.5,
            3.2,
            3.1,
            0.34,
            !is_ag,
            gt * tr(0.0, 5.08, 0.28),
            if is_ag { banner_w } else { banner_b },
        );
        m.add_sphere(0.26, 7, 5, gt * tr(0.0, 6.5, 0.2), if is_ag { crystal } else { ember_forge });
        let dock_x = gx + if gx > 0.0 { 4.2 } else { -4.2 };
        m.add_box(Vec3::new(2.5, 0.24, 1.7), tr(dock_x, -2.55, gz), timber);
        m.add_box(Vec3::new(0.48, 0.48, 0.48), tr(dock_x + 0.65, -1.92, gz - 0.55), timber);
        m.add_box(Vec3::new(0.40, 0.40, 0.40), tr(dock_x - 0.45, -2.00, gz + 0.65), gold);
    }

    // 6d. 2 Sunlit Medieval Windmill Towers on the Southern Rolling Hills (x = ±45.0, z = 31.5)
    for (wx, wz, yaw) in [(-45.0f32, 31.5f32, 0.48f32), (45.5, 29.8, -0.52)] {
        let wt = tf(Vec3::new(wx, -2.86, wz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE);
        m.add_cylinder(2.4, 1.65, 7.0, 10, wt * tr(0.0, 3.5, 0.0), stone);
        m.add_cone(2.3, 2.9, 10, wt * tr(0.0, 8.3, 0.0), agatha_roof);
        m.add_box(Vec3::new(0.46, 0.78, 0.24), wt * tr(0.0, 3.4, 2.02), window_glow);
        m.add_sphere(0.46, 7, 5, wt * tr(0.0, 6.8, 1.92), timber);
    }

    // 6e. 4 Agatha Sunlit Highland Village Cottages (South) & 4 Mason Molten Forge Foundries (North)!
    for (cx, cz, yaw) in [
        (-36.0f32, 38.0f32, 0.35f32), (-29.0, 44.5, -0.22),
        ( 36.0,    38.0,   -0.35),    ( 29.0, 44.5,  0.22),
    ] {
        let ct = tf(Vec3::new(cx, -2.86, cz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE);
        m.add_box(Vec3::new(2.05, 1.50, 1.60), ct * tr(0.0, 1.50, 0.0), stone);
        m.add_cone(2.90, 2.60, 4, ct * tf(Vec3::new(0.0, 4.25, 0.0), Vec3::new(0.0, PI * 0.25, 0.0), Vec3::ONE), agatha_roof);
        m.add_box(Vec3::new(0.46, 0.54, 0.18), ct * tr(-0.78, 1.60, 1.64), window_glow);
        m.add_box(Vec3::new(0.46, 0.54, 0.18), ct * tr( 0.78, 1.60, 1.64), window_glow);
        m.add_box(Vec3::new(0.40, 2.00, 0.40), ct * tr(1.2, 3.90, -0.55), stone_dark);
    }
    for (fx, fz, yaw) in [
        (-36.0f32, -37.5f32, PI - 0.35f32), (-29.0, -44.0, PI + 0.25),
        ( 36.0,    -37.5,    PI + 0.35),    ( 29.0, -44.0, PI - 0.25),
    ] {
        let ft = tf(Vec3::new(fx, -2.86, fz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE);
        m.add_box(Vec3::new(2.25, 1.60, 1.80), ft * tr(0.0, 1.60, 0.0), stone_dark);
        m.add_cone(3.10, 2.40, 4, ft * tf(Vec3::new(0.0, 4.30, 0.0), Vec3::new(0.0, PI * 0.25, 0.0), Vec3::ONE), mason_roof);
        m.add_box(Vec3::new(1.05, 0.82, 0.20), ft * tr(0.0, 1.20, 1.84), ember_forge);
        m.add_cylinder(0.46, 0.35, 4.8, 7, ft * tr(1.3, 4.1, -0.65), stone_dark);
        m.add_sphere(0.46, 7, 5, ft * tr(1.3, 6.6, -0.65), ember_forge);
    }

    // 6f. 2 Alpine Mountain Waterfall Cascades tumbling into the broad valley!
    for sx in [-1.0f32, 1.0] {
        let wx = sx * 55.0;
        let wz = sx * 6.5;
        m.add_box(Vec3::new(1.8, 7.6, 0.65), tf(Vec3::new(wx, 1.6, wz), Vec3::new(0.0, sx * 1.45, sx * 0.24), Vec3::ONE), water_c);
        m.add_sphere(2.6, 8, 5, tr(wx - sx * 2.6, -2.7, wz), [0.85, 0.96, 1.0, MAT_MATTE]);
    }

    // 6g. 16 Weathered Alpine Granite Boulder Outcrops framing the outer moat banks
    for i in 0..16 {
        let a = (i as f32 / 16.0) * TAU + 0.21;
        let r = 37.5 + ((i * 3) % 4) as f32 * 1.1;
        let (bx, bz) = (a.cos() * r, a.sin() * r);
        let sc = 0.82 + ((i * 7) % 5) as f32 * 0.18;
        m.add_cone(1.18 * sc, 1.45 * sc, 5, tf(Vec3::new(bx, -2.50, bz), Vec3::new(0.14, a, -0.10), Vec3::ONE), rock);
        m.add_cone(0.82 * sc, 1.02 * sc, 5, tf(Vec3::new(bx + 0.82 * sc, -2.62, bz + 0.50 * sc), Vec3::new(-0.12, a + 1.2, 0.14), Vec3::ONE), stone_dark);
    }

    // ==================== 7. SPACIOUS COURTYARD STORYTELLING (FRAMED CLEANLY WITHOUT CROWDING THE BOARD!) ====================
    // 7a. Ceremonial Stepped Stone Mounting Stairs & Royal Faction Carpet Runners leading up to the War-Table!
    for (sz, is_ag) in [(1.0f32, true), (-1.0f32, false)] {
        let carp = if is_ag { agatha_roof } else { mason_roof };
        for step in 0..4 {
            let f = step as f32;
            let sy = -0.82 - f * 0.17;
            let sr = 5.04 + f * 0.44;
            let sw = 2.05 + f * 0.22;
            m.add_box(Vec3::new(sw, 0.10, 0.28), tr(0.0, sy, sz * sr), stone);
            m.add_box(Vec3::new(1.06, 0.014, 0.23), tr(0.0, sy + 0.116, sz * sr), carp);
            for bx in [-1.115f32, 1.115] {
                m.add_box(Vec3::new(0.042, 0.016, 0.23), tr(bx, sy + 0.118, sz * sr), gold);
            }
        }
        for sx in [-2.35f32, 2.35] {
            m.add_box(Vec3::new(0.22, 0.36, 0.96), tr(sx, -1.06, sz * 5.70), stone_dark);
            m.add_sphere(0.18, 8, 6, tr(sx, -0.62, sz * 6.50), gold);
        }
    }

    // 7b. 4 Heraldic Courtyard Tournament Command Canopies spaciously set at (±15.0, ±8.8) on the Grand Council Terrace!
    for (tx, tz, is_ag, yaw) in [
        (-15.0f32,  8.8f32, true,   0.48f32),
        ( 15.0,     8.8,    true,  -0.48),
        (-15.0,    -8.8,    false,  PI - 0.48),
        ( 15.0,    -8.8,    false,  PI + 0.48),
    ] {
        let ct = tf(Vec3::new(tx, -1.46, tz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE);
        let roof_c = if is_ag { agatha_roof } else { mason_roof };
        for (px, pz) in [(-1.12f32, -0.92f32), (1.12, -0.92), (-1.12, 0.92), (1.12, 0.92)] {
            m.add_cylinder(0.080, 0.070, 2.25, 6, ct * tr(px, 1.12, pz), timber);
            m.add_box(Vec3::new(0.15, 0.10, 0.15), ct * tr(px, 0.10, pz), stone_dark);
        }
        m.add_box(Vec3::new(1.26, 0.15, 1.05), ct * tr(0.0, 2.26, 0.0), roof_c);
        m.add_box(Vec3::new(1.28, 0.04, 1.07), ct * tr(0.0, 2.11, 0.0), gold);
        m.add_cone(1.74, 1.58, 4, ct * tf(Vec3::new(0.0, 3.12, 0.0), Vec3::new(0.0, PI * 0.25, 0.0), Vec3::ONE), roof_c);
        m.add_sphere(0.20, 7, 5, ct * tr(0.0, 3.98, 0.0), gold);
        m.add_box(Vec3::new(0.80, 0.38, 0.40), ct * tr(0.0, 0.38, -0.38), timber);
        m.add_sphere(0.15, 6, 5, ct * tr(0.0, 0.90, -0.38), if is_ag { crystal } else { ember_forge });
    }

    // 7c. 8 Wrought-Iron & Carved Dark-Stone Standing Fire-Braziers ringing the spacious terrace at r = 14.0!
    for i in 0..8 {
        let a = (i as f32 / 8.0) * TAU + PI / 8.0;
        let (ux, uz) = (a.cos() * 14.0, a.sin() * 14.0);
        m.add_cylinder(0.45, 0.36, 0.46, 8, tr(ux, -1.23, uz), stone_dark);
        m.add_cylinder(0.28, 0.24, 0.48, 8, tr(ux, -0.76, uz), stone);
        m.add_cylinder(0.24, 0.46, 0.32, 8, tr(ux, -0.38, uz), frame);
        m.add_torus(0.46, 0.038, 12, 5, tr(ux, -0.24, uz), gold);
        m.add_sphere(0.26, 7, 5, tf(Vec3::new(ux, -0.22, uz), Vec3::ZERO, Vec3::new(1.15, 0.65, 1.15)), ember_forge);
        m.add_cone(0.20, 0.40, 6, tr(ux, 0.04, uz), flame);
    }

    // 7d. 4 Courtyard Armorer Supply Clusters set cleanly back at (±13.5, ±2.4)
    for (ax, az, is_ag) in [(-13.5f32, 2.4f32, true), (13.5, 2.4, true), (-13.5, -2.4, false), (13.5, -2.4, false)] {
        m.add_cylinder(0.29, 0.29, 0.70, 10, tr(ax, -1.11, az), timber);
        m.add_torus(0.30, 0.025, 10, 4, tr(ax, -1.28, az), gold);
        m.add_torus(0.30, 0.025, 10, 4, tr(ax, -0.94, az), gold);
        m.add_box(Vec3::new(0.34, 0.32, 0.34), tr(ax + if ax > 0.0 { 0.64 } else { -0.64 }, -1.14, az + 0.40), timber);
        let vx = ax - if ax > 0.0 { 0.54 } else { -0.54 };
        m.add_cylinder(0.23, 0.25, 0.44, 8, tr(vx, -1.24, az - 0.48), timber);
        m.add_box(Vec3::new(0.32, 0.15, 0.17), tr(vx, -0.90, az - 0.48), obsidian_statue);
        m.add_cone(0.12, 0.28, 6, tf(Vec3::new(vx + 0.36, -0.86, az - 0.48), Vec3::new(0.0, 0.0, -PI * 0.5), Vec3::ONE), obsidian_statue);
        m.add_sphere(0.12, 6, 4, tr(vx, -0.74, az - 0.48), if is_ag { crystal } else { ember_forge });
    }

    // 7e. 2 Cascading Stone Aqueduct Waterfall Spouts pouring from the East & West Roman Viaducts into the Sapphire Moat + 2 Moored Timber Rowboats!
    for sx in [-1.0f32, 1.0] {
        m.add_box(Vec3::new(0.95, 2.55, 0.50), tf(Vec3::new(sx * 37.8, -0.55, 0.0), Vec3::new(0.0, 0.0, sx * 0.32), Vec3::ONE), water_c);
        m.add_sphere(1.55, 8, 5, tr(sx * 36.2, -2.92, 0.0), [0.86, 0.97, 1.0, MAT_MATTE]);
        let rx = sx * 29.8;
        let rz = -sx * 10.6;
        let rt = tf(Vec3::new(rx, -2.92, rz), Vec3::new(0.0, sx * 0.65, 0.0), Vec3::ONE);
        m.add_box(Vec3::new(0.58, 0.24, 1.32), rt * tr(0.0, 0.12, 0.0), timber);
        m.add_cone(0.54, 0.90, 5, rt * tf(Vec3::new(0.0, 0.18, 1.72), Vec3::new(PI * 0.44, 0.0, 0.0), Vec3::ONE), timber);
        m.add_box(Vec3::new(0.48, 0.06, 0.20), rt * tr(0.0, 0.28, 0.0), gold);
    }

    m.bake_world_ao();
    m
}

/// Sleek 3D Soaring Golden-Hour Eagle / Hawk (Opaque PBR Shaded with Sunlit Wings & Dark Pinion Tips!)
pub fn build_bird_vfx_mesh() -> MeshData {
    let mut m = MeshData::new();
    let body_c = [0.22, 0.16, 0.12, MAT_MATTE + 0.88];
    let wing_c = [0.46, 0.34, 0.22, MAT_MATTE + 0.94];
    let nose = Vec3::new(0.0, 0.02, 0.42);
    let tail = Vec3::new(0.0, -0.02, -0.38);
    let l_mid = Vec3::new(-0.38, 0.12, 0.06);
    let r_mid = Vec3::new( 0.38, 0.12, 0.06);
    let l_tip = Vec3::new(-0.86, 0.24, -0.18);
    let r_tip = Vec3::new( 0.86, 0.24, -0.18);
    // Double-sided soaring wings so birds render cleanly from both above and below with backface culling
    m.push_tri(nose, tail, l_mid, body_c);
    m.push_tri(l_mid, tail, l_tip, wing_c);
    m.push_tri(nose, r_mid, tail, body_c);
    m.push_tri(r_mid, r_tip, tail, wing_c);
    m.push_tri(nose, l_mid, tail, body_c);
    m.push_tri(l_mid, l_tip, tail, wing_c);
    m.push_tri(nose, tail, r_mid, body_c);
    m.push_tri(r_mid, tail, r_tip, wing_c);
    m
}

/// Animated 4-Blade Medieval Timber & Linen Windmill Lattice Sail Rotor (Spins Live in 3D!)
pub fn build_windmill_sail_mesh() -> MeshData {
    let mut m = MeshData::new();
    let timber = [0.42, 0.26, 0.15, MAT_WOOD_TIMBER + 0.88];
    let sail = [0.96, 0.92, 0.82, MAT_MATTE + 0.95];
    let gold = [0.92, 0.74, 0.30, MAT_GOLD_GLINT + 0.90];
    m.add_sphere(0.36, 8, 6, Mat4::IDENTITY, gold);
    for k in 0..4 {
        let a = (k as f32 / 4.0) * TAU;
        let st = tf(Vec3::ZERO, Vec3::new(0.0, 0.0, a), Vec3::ONE);
        m.add_box(Vec3::new(0.12, 2.45, 0.08), st * tr(0.0, 2.35, 0.0), timber);
        m.add_box(Vec3::new(0.58, 1.85, 0.04), st * tr(0.38, 2.65, 0.04), sail);
    }
    m
}

/// Animated Spoked Timber River Waterwheel with 8 Paddle-Blades (Spins Live in the Sapphire Moat!)
pub fn build_waterwheel_mesh() -> MeshData {
    let mut m = MeshData::new();
    let timber = [0.44, 0.28, 0.16, MAT_WOOD_TIMBER + 0.86];
    let iron = [0.36, 0.38, 0.42, MAT_STEEL_GLINT + 0.82];
    m.add_torus(1.52, 0.14, 16, 6, tf(Vec3::ZERO, Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE), timber);
    m.add_cylinder(0.24, 0.24, 0.45, 8, tf(Vec3::ZERO, Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE), iron);
    for k in 0..8 {
        let a = (k as f32 / 8.0) * TAU;
        let rt = tf(Vec3::ZERO, Vec3::new(a, 0.0, 0.0), Vec3::ONE);
        m.add_box(Vec3::new(0.08, 1.48, 0.08), rt * tr(0.0, 0.74, 0.0), timber);
        m.add_box(Vec3::new(0.26, 0.10, 0.34), rt * tr(0.0, 1.56, 0.0), timber);
    }
    m
}

// Reusable VFX Unit Meshes (Shockwave Ring, Legal Orb, Square Highlight)
pub fn build_ring_vfx_mesh(r_in: f32, r_out: f32) -> MeshData {
    let mut m = MeshData::new();
    m.add_ring(r_in, r_out, 32, Mat4::IDENTITY, [1.0, 1.0, 1.0, 1.0]);
    m
}

pub fn build_orb_vfx_mesh() -> MeshData {
    let mut m = MeshData::new();
    m.add_sphere(0.14, 10, 8, Mat4::IDENTITY, [1.0, 1.0, 1.0, 1.0]);
    m
}

pub fn build_square_vfx_mesh() -> MeshData {
    let mut m = MeshData::new();
    let s = 0.46;
    m.push_quad(
        Vec3::new(-s, 0.0, -s),
        Vec3::new(-s, 0.0,  s),
        Vec3::new( s, 0.0,  s),
        Vec3::new( s, 0.0, -s),
        Vec3::Y,
        [1.0, 1.0, 1.0, 1.0],
    );
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outward_winding_ratio(mesh: &MeshData) -> (usize, usize) {
        let mut valid = 0usize;
        let mut outward = 0usize;
        for tri in mesh.indices.chunks_exact(3) {
            let v0 = Vec3::from_array(mesh.vertices[tri[0] as usize].pos);
            let v1 = Vec3::from_array(mesh.vertices[tri[1] as usize].pos);
            let v2 = Vec3::from_array(mesh.vertices[tri[2] as usize].pos);
            let cross = (v1 - v0).cross(v2 - v0);
            if cross.length_squared() <= 1e-12 {
                continue;
            }
            let n_sum = Vec3::from_array(mesh.vertices[tri[0] as usize].normal)
                + Vec3::from_array(mesh.vertices[tri[1] as usize].normal)
                + Vec3::from_array(mesh.vertices[tri[2] as usize].normal);
            if n_sum.length_squared() <= 1e-12 {
                continue;
            }
            valid += 1;
            if cross.dot(n_sum) >= 0.0 {
                outward += 1;
            }
        }
        (outward, valid)
    }

    fn signed_volume_6x(mesh: &MeshData) -> f32 {
        let mut vol = 0.0f32;
        for tri in mesh.indices.chunks_exact(3) {
            let v0 = Vec3::from_array(mesh.vertices[tri[0] as usize].pos);
            let v1 = Vec3::from_array(mesh.vertices[tri[1] as usize].pos);
            let v2 = Vec3::from_array(mesh.vertices[tri[2] as usize].pos);
            vol += v0.dot(v1.cross(v2));
        }
        vol
    }

    fn assert_outward_ccw(label: &str, mesh: &MeshData) {
        let (outward, valid) = outward_winding_ratio(mesh);
        assert!(valid > 0, "{label} emitted no non-degenerate triangles");
        let ratio = outward as f64 / valid as f64;
        assert!(
            ratio > 0.98,
            "{label} outward CCW winding ratio too low: {outward}/{valid} ({:.2}%)",
            ratio * 100.0
        );
    }

    #[test]
    fn closed_primitives_have_positive_outward_ccw_winding() {
        let col = [1.0, 1.0, 1.0, MAT_MATTE];

        let mut b = MeshData::new();
        b.add_box(Vec3::splat(0.5), Mat4::IDENTITY, col);
        assert_outward_ccw("add_box", &b);
        assert!(signed_volume_6x(&b) > 0.0, "add_box must have positive signed volume");

        let mut s = MeshData::new();
        s.add_sphere(1.0, 12, 8, Mat4::IDENTITY, col);
        assert_outward_ccw("add_sphere", &s);
        assert!(signed_volume_6x(&s) > 0.0, "add_sphere must have positive signed volume");

        let mut c = MeshData::new();
        c.add_cylinder(0.5, 0.4, 1.0, 12, Mat4::IDENTITY, col);
        assert_outward_ccw("add_cylinder", &c);
        assert!(signed_volume_6x(&c) > 0.0, "add_cylinder must have positive signed volume");

        let mut k = MeshData::new();
        k.add_cone(0.5, 1.0, 12, Mat4::IDENTITY, col);
        assert_outward_ccw("add_cone", &k);
        assert!(signed_volume_6x(&k) > 0.0, "add_cone must have positive signed volume");

        let mut t = MeshData::new();
        t.add_torus(1.0, 0.25, 16, 8, Mat4::IDENTITY, col);
        assert_outward_ccw("add_torus", &t);
        assert!(signed_volume_6x(&t) > 0.0, "add_torus must have positive signed volume");

        let mut e = MeshData::new();
        e.add_elliptical_lathe(&[(0.0, 0.0, -0.5), (0.6, 0.4, 0.0), (0.0, 0.0, 0.5)], 12, Mat4::IDENTITY, col);
        assert_outward_ccw("add_elliptical_lathe", &e);
        assert!(signed_volume_6x(&e) > 0.0, "add_elliptical_lathe must have positive signed volume");
    }

    #[test]
    fn piece_and_board_tile_meshes_have_outward_ccw_winding() {
        let kinds = [
            PieceKind::Pawn,
            PieceKind::Rook,
            PieceKind::Knight,
            PieceKind::Bishop,
            PieceKind::Queen,
            PieceKind::King,
        ];
        for color in [Color::White, Color::Black] {
            for kind in kinds {
                let mesh = build_piece_mesh(kind, color);
                assert_outward_ccw(&format!("{color:?} {kind:?}"), &mesh);
            }
        }
        assert_outward_ccw("light tile", &build_tile_mesh(true));
        assert_outward_ccw("dark tile", &build_tile_mesh(false));
        assert_outward_ccw("chivalry world", &build_chivalry_world_mesh());
        assert_outward_ccw("bird vfx", &build_bird_vfx_mesh());
        assert_outward_ccw("windmill sail", &build_windmill_sail_mesh());
        assert_outward_ccw("waterwheel", &build_waterwheel_mesh());
        assert_outward_ccw("ring vfx", &build_ring_vfx_mesh(0.3, 0.45));
        assert_outward_ccw("orb vfx", &build_orb_vfx_mesh());
        assert_outward_ccw("square vfx", &build_square_vfx_mesh());
    }
}
