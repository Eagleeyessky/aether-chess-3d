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

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4], // rgb + a = mat_kind
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct InstanceRaw {
    pub model: [[f32; 4]; 4],
    pub tint: [f32; 4], // rgb = tint mul, a = faction/alpha
}

impl InstanceRaw {
    pub fn from_mat4(m: Mat4, tint: [f32; 4]) -> Self {
        Self {
            model: m.to_cols_array_2d(),
            tint,
        }
    }
}

pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshData {
    pub fn new() -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
        }
    }

    pub fn push_tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: [f32; 4]) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let base = self.vertices.len() as u32;
        self.vertices.push(Vertex { pos: a.to_array(), normal: n.to_array(), uv: [0.0, 0.0], color });
        self.vertices.push(Vertex { pos: b.to_array(), normal: n.to_array(), uv: [1.0, 0.0], color });
        self.vertices.push(Vertex { pos: c.to_array(), normal: n.to_array(), uv: [0.5, 1.0], color });
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    pub fn push_quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, n: Vec3, color: [f32; 4]) {
        let base = self.vertices.len() as u32;
        let nn = n.normalize_or_zero();
        self.vertices.push(Vertex { pos: a.to_array(), normal: nn.to_array(), uv: [0.0, 1.0], color });
        self.vertices.push(Vertex { pos: b.to_array(), normal: nn.to_array(), uv: [1.0, 1.0], color });
        self.vertices.push(Vertex { pos: c.to_array(), normal: nn.to_array(), uv: [1.0, 0.0], color });
        self.vertices.push(Vertex { pos: d.to_array(), normal: nn.to_array(), uv: [0.0, 0.0], color });
        self.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn add_box(&mut self, half: Vec3, xform: Mat4, color: [f32; 4]) {
        let faces = [
            (Vec3::Z,  [Vec3::new(-1.0,  1.0,  1.0), Vec3::new( 1.0,  1.0,  1.0), Vec3::new( 1.0, -1.0,  1.0), Vec3::new(-1.0, -1.0,  1.0)]),
            (-Vec3::Z, [Vec3::new( 1.0,  1.0, -1.0), Vec3::new(-1.0,  1.0, -1.0), Vec3::new(-1.0, -1.0, -1.0), Vec3::new( 1.0, -1.0, -1.0)]),
            (Vec3::X,  [Vec3::new( 1.0,  1.0,  1.0), Vec3::new( 1.0,  1.0, -1.0), Vec3::new( 1.0, -1.0, -1.0), Vec3::new( 1.0, -1.0,  1.0)]),
            (-Vec3::X, [Vec3::new(-1.0,  1.0, -1.0), Vec3::new(-1.0,  1.0,  1.0), Vec3::new(-1.0, -1.0,  1.0), Vec3::new(-1.0, -1.0, -1.0)]),
            (Vec3::Y,  [Vec3::new(-1.0,  1.0, -1.0), Vec3::new( 1.0,  1.0, -1.0), Vec3::new( 1.0,  1.0,  1.0), Vec3::new(-1.0,  1.0,  1.0)]),
            (-Vec3::Y, [Vec3::new(-1.0, -1.0,  1.0), Vec3::new( 1.0, -1.0,  1.0), Vec3::new( 1.0, -1.0, -1.0), Vec3::new(-1.0, -1.0, -1.0)]),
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
                });
            }
        }
        for ri in 0..(rows - 1) {
            for ci in 0..segs {
                let i0 = base + (ri * cols + ci) as u32;
                let i1 = i0 + 1;
                let i2 = i0 + cols as u32;
                let i3 = i2 + 1;
                self.indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
            }
        }
    }

    pub fn add_cylinder(&mut self, r_bot: f32, r_top: f32, h: f32, segs: usize, xform: Mat4, color: [f32; 4]) {
        let hh = h * 0.5;
        self.add_lathe(&[(0.0, -hh), (r_bot, -hh), (r_top, hh), (0.0, hh)], segs, xform, color);
    }

    pub fn add_cone(&mut self, r: f32, h: f32, segs: usize, xform: Mat4, color: [f32; 4]) {
        let hh = h * 0.5;
        self.add_lathe(&[(0.0, -hh), (r, -hh), (0.001, hh)], segs, xform, color);
    }

    pub fn add_sphere(&mut self, radius: f32, segs: usize, rings: usize, xform: Mat4, color: [f32; 4]) {
        let mut prof = Vec::with_capacity(rings + 1);
        for i in 0..=rings {
            let t = (i as f32 / rings as f32) * PI - PI * 0.5;
            prof.push((t.cos().max(0.0005) * radius, t.sin() * radius));
        }
        self.add_lathe(&prof, segs, xform, color);
    }

    pub fn add_torus(&mut self, major: f32, minor: f32, segs: usize, tube_segs: usize, xform: Mat4, color: [f32; 4]) {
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
        let segs = 8usize;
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
        self.push_tri(b0, b1, tip, blade_col);
        self.push_tri(b1, b2, tip, blade_col);
        self.push_tri(b2, b3, tip, blade_col);
        self.push_tri(b3, b0, tip, blade_col);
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
        // Broad Diamond-Section Tapered Blade + Glowing Runic Fuller!
        self.add_sword_blade(blade_len, 0.052, 0.038, 0.018, xform * tr(0.0, 0.095, 0.0), blade_col);
        self.add_box(Vec3::new(0.011, blade_len * 0.36, 0.022), xform * tr(0.0, 0.10 + blade_len * 0.32, 0.0), core_col);
    }

    /// True Coiled Spiral Shepherd's Crozier Crook (270-degree open golden spiral + inner crystal cross!)
    pub fn add_crozier_head(&mut self, xform: Mat4, gold_col: [f32; 4], core_col: [f32; 4]) {
        let mut prev = xform.transform_point3(Vec3::new(0.0, 0.0, 0.0));
        let steps = 12usize;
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
        let seg_x = 6usize;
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
                        let n = (b - a).cross(d - a).normalize_or_zero();
                        self.push_quad(a, b, c, d, n, col);
                    } else {
                        let n = (d - a).cross(b - a).normalize_or_zero();
                        self.push_quad(a, d, c, b, n, col);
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
        self.add_cylinder(r0, r1, len, 7, m, col);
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
        self.add_limb_seg(shoulder, elbow, 0.050 * r_scale, 0.042 * r_scale, armor_col);
        self.add_sphere(0.046 * r_scale, 7, 5, tr(elbow.x, elbow.y, elbow.z), gold_col);
        self.add_limb_seg(elbow, hand, 0.044 * r_scale, 0.034 * r_scale, cloth_col);
        self.add_sphere(0.044 * r_scale, 7, 5, tr(hand.x, hand.y, hand.z), armor_col);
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
        let seg_x = 5usize;
        let seg_y = 6usize;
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
                    let n = Vec3::new(nx * 0.35 * side, 0.15, -side).normalize_or_zero();
                    let wp = xform.transform_point3(Vec3::new(x, y, z));
                    let wn = xform.transform_vector3(n).normalize_or_zero();
                    self.vertices.push(Vertex {
                        pos: wp.to_array(),
                        normal: wn.to_array(),
                        uv: [u, v],
                        color,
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
            self.vertices.push(Vertex { pos: p_in.to_array(), normal: wn.to_array(), uv: [u, 0.0], color });
            self.vertices.push(Vertex { pos: p_out.to_array(), normal: wn.to_array(), uv: [u, 1.0], color });
        }
        for i in 0..segs {
            let i0 = base + (i * 2) as u32;
            self.indices.extend_from_slice(&[i0, i0 + 1, i0 + 2, i0 + 1, i0 + 3, i0 + 2]);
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
        // Subsample proxy points (every 2nd vertex) for ultra-fast <8ms startup hemisphere occlusion!
        let step = if n > 900 { 2 } else { 1 };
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
            // AGATHA KNIGHTS — Radiant Alabaster Ivory, Mirror Silver Plate, Brilliant Royal Cobalt Blue, Champagne Gold & Sky-Sapphire!
            body: [0.96, 0.95, 0.92, MAT_MATTE],
            armor: [0.91, 0.94, 0.99, MAT_STEEL_GLINT],
            dark_plate: [0.68, 0.74, 0.85, MAT_STEEL_GLINT],
            cloth: [0.08, 0.36, 0.88, MAT_MATTE],
            cloak: [1.0, 1.0, 1.0, MAT_CLOAK_AGATHA],
            gold: [0.98, 0.81, 0.32, MAT_GOLD_GLINT],
            blade: [0.96, 0.98, 1.0, MAT_DAMASCUS_BLADE],
            wood: [0.54, 0.35, 0.20, MAT_WOOD_TIMBER],
            core: [0.24, 0.82, 1.0, MAT_EMISSIVE],
            skin: [0.93, 0.79, 0.66, MAT_MATTE],
        },
        Color::Black => FactionColors {
            // MASON ORDER — True Jet-Obsidian Iron, Blackened Gunmetal Steel, Vivid Blood-Crimson, Burnished War-Bronze & Molten Ember Core!
            body: [0.075, 0.082, 0.105, MAT_MATTE],
            armor: [0.16, 0.17, 0.21, MAT_STEEL_GLINT],
            dark_plate: [0.095, 0.102, 0.130, MAT_STEEL_GLINT],
            cloth: [0.84, 0.07, 0.10, MAT_MATTE],
            cloak: [1.0, 1.0, 1.0, MAT_CLOAK_MASON],
            gold: [0.94, 0.48, 0.16, MAT_GOLD_GLINT],
            blade: [0.66, 0.72, 0.84, MAT_DAMASCUS_BLADE],
            wood: [0.24, 0.14, 0.09, MAT_WOOD_TIMBER],
            core: [1.0, 0.20, 0.14, MAT_EMISSIVE],
            skin: [0.82, 0.63, 0.48, MAT_MATTE],
        },
    }
}

/// True Grounded Biped Warrior Legs (Pelvis + Armored Cuisses + Poleyn Knee-Cops + Steel Greaves + Flat Sabaton Boots at y=0.0!)
/// ZERO round chess plinth — warriors stand directly on the marble chessboard in a heroic combat stance!
fn add_biped_legs(m: &mut MeshData, hip_y: f32, sep: f32, scale: f32, stance_z: f32, fc: &FactionColors) {
    // Armored hip pelvis / fauld base connecting left & right thighs
    m.add_box(Vec3::new(sep * 1.15, 0.055 * scale, 0.092 * scale), tr(0.0, hip_y, 0.0), fc.dark_plate);
    m.add_box(Vec3::new(sep * 1.20, 0.024 * scale, 0.102 * scale), tr(0.0, hip_y + 0.04 * scale, 0.0), fc.gold);

    let knee_y = hip_y * 0.52;
    let ankle_y = 0.078 * scale;

    for (idx, sx) in [-1.0f32, 1.0].iter().enumerate() {
        // Heroic staggered warrior stance: left foot slightly forward (+Z), right foot braced slightly back (-Z)
        let foot_z = if idx == 0 { stance_z } else { -stance_z * 0.85 };
        let knee_z = foot_z * 0.65 + 0.035 * scale;
        let hip = Vec3::new(sx * sep * 0.92, hip_y, 0.0);
        let knee = Vec3::new(sx * sep * 1.04, knee_y, knee_z);
        let ankle = Vec3::new(sx * sep * 1.08, ankle_y, foot_z);

        // Armored Cuisse (Thigh) + Cloth Padding
        m.add_limb_seg(hip, knee, 0.062 * scale, 0.050 * scale, fc.cloth);
        m.add_limb_seg(
            hip + Vec3::new(0.0, -0.02 * scale, 0.022 * scale),
            knee + Vec3::new(0.0, 0.02 * scale, 0.018 * scale),
            0.046 * scale,
            0.038 * scale,
            fc.armor,
        );
        // Sculpted Poleyn Knee-Cop + Gold Wing Guard
        m.add_sphere(0.056 * scale, 8, 6, tr(knee.x, knee.y, knee.z + 0.018 * scale), fc.gold);
        // Forged Steel Greave (Lower Leg / Shin)
        m.add_limb_seg(knee, ankle, 0.048 * scale, 0.038 * scale, fc.armor);
        m.add_torus(0.042 * scale, 0.010 * scale, 10, 5, tr(ankle.x, ankle_y + 0.018 * scale, ankle.z), fc.gold);
        // Grounded Armored Sabaton Boot resting flat on y = 0.0!
        let foot_yaw = sx * 0.16;
        let boot_h = 0.034 * scale;
        let boot_tf = tf(
            Vec3::new(ankle.x, boot_h, ankle.z + 0.034 * scale),
            Vec3::new(0.0, foot_yaw, 0.0),
            Vec3::ONE,
        );
        m.add_box(Vec3::new(0.048 * scale, boot_h, 0.092 * scale), boot_tf, fc.armor);
        // Armored Toe Cap + Gold Sole Rim
        m.add_sphere(0.044 * scale, 8, 5, boot_tf * tr(0.0, -0.004 * scale, 0.075 * scale), fc.dark_plate);
        m.add_box(Vec3::new(0.052 * scale, 0.010 * scale, 0.096 * scale), boot_tf * tr(0.0, -boot_h + 0.010 * scale, 0.0), fc.gold);
    }
}

/// Sculpted Layered Gothic Plate Cuirass (Gorget + Fluted Breastplate + Waist Fauld Lames + Hanging Tassets + Heraldic Tabard!)
fn add_gothic_cuirass(m: &mut MeshData, y_base: f32, scale: f32, is_w: bool, fc: &FactionColors) {
    m.add_lathe(
        &[
            (0.0, y_base),
            (0.155 * scale, y_base + 0.02 * scale),
            (0.145 * scale, y_base + 0.12 * scale),
            (0.205 * scale, y_base + 0.28 * scale),
            (0.220 * scale, y_base + 0.37 * scale),
            (0.175 * scale, y_base + 0.43 * scale),
            (0.110 * scale, y_base + 0.46 * scale),
            (0.0, y_base + 0.47 * scale),
        ],
        14,
        Mat4::IDENTITY,
        if is_w { fc.armor } else { fc.dark_plate },
    );
    m.add_box(
        Vec3::new(0.018 * scale, 0.15 * scale, 0.032 * scale),
        tr(0.0, y_base + 0.29 * scale, 0.195 * scale),
        fc.gold,
    );
    m.add_torus(0.122 * scale, 0.022 * scale, 14, 5, tr(0.0, y_base + 0.44 * scale, 0.0), fc.gold);
    for k in 0..2 {
        let fy = y_base + (0.06 + k as f32 * 0.065) * scale;
        let fr = (0.176 - k as f32 * 0.008) * scale;
        m.add_torus(fr, 0.016 * scale, 14, 5, tr(0.0, fy, 0.0), if k == 1 { fc.gold } else { fc.armor });
    }
    m.add_box(Vec3::new(0.042 * scale, 0.036 * scale, 0.028 * scale), tr(0.0, y_base + 0.13 * scale, 0.172 * scale), fc.gold);
    for sx in [-1.0f32, 1.0] {
        m.add_box(
            Vec3::new(0.068 * scale, 0.115 * scale, 0.022 * scale),
            tf(Vec3::new(sx * 0.125 * scale, y_base - 0.01 * scale, 0.095 * scale), Vec3::new(-0.18, sx * 0.42, -sx * 0.12), Vec3::ONE),
            fc.armor,
        );
    }
    m.add_box(
        Vec3::new(0.074 * scale, 0.155 * scale, 0.022 * scale),
        tr(0.0, y_base + 0.01 * scale, 0.152 * scale),
        fc.cloth,
    );
    m.add_box(
        Vec3::new(0.082 * scale, 0.018 * scale, 0.025 * scale),
        tr(0.0, y_base - 0.13 * scale, 0.152 * scale),
        fc.gold,
    );
    // Twin sculpted golden cloak-brooches & braided collar clasp + hip belt scabbard & dagger hilt!
    for sx in [-1.0f32, 1.0] {
        m.add_sphere(0.026 * scale, 7, 5, tr(sx * 0.135 * scale, y_base + 0.39 * scale, 0.115 * scale), fc.gold);
    }
    m.add_cylinder(0.010 * scale, 0.010 * scale, 0.25 * scale, 6, tf(Vec3::new(0.0, y_base + 0.38 * scale, 0.135 * scale), Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE), fc.gold);
    // Embossed fluted chest chevron ribs for crisp specular armor catching!
    for k in 0..2 {
        let cy = y_base + (0.24 + k as f32 * 0.075) * scale;
        m.add_box(Vec3::new(0.115 * scale, 0.010 * scale, 0.016 * scale), tf(Vec3::new(0.0, cy, 0.196 * scale), Vec3::new(0.0, 0.0, 0.14), Vec3::ONE), fc.gold);
    }
    // Side hip scabbard & golden dagger pommel on the left hip
    let sc_tf = tf(Vec3::new(-0.185 * scale, y_base + 0.03 * scale, -0.02 * scale), Vec3::new(-0.42, 0.0, 0.22), Vec3::ONE);
    m.add_cylinder(0.014 * scale, 0.020 * scale, 0.24 * scale, 6, sc_tf, fc.wood);
    m.add_sphere(0.022 * scale, 6, 5, sc_tf * tr(0.0, 0.14 * scale, 0.0), fc.gold);
}

/// Layered Multi-Lame Shoulder Pauldrons (optimized smooth mobile-friendly mesh density!)
fn add_layered_pauldrons(m: &mut MeshData, y: f32, sep: f32, scale: f32, spiked: bool, fc: &FactionColors) {
    for sx in [-1.0f32, 1.0] {
        m.add_sphere(
            0.105 * scale,
            10,
            6,
            tf(Vec3::new(sx * sep, y, 0.0), Vec3::new(0.0, 0.0, -sx * 0.42), Vec3::new(1.12, 0.72, 1.08)),
            fc.armor,
        );
        m.add_torus(
            0.092 * scale,
            0.014 * scale,
            12,
            5,
            tf(Vec3::new(sx * (sep + 0.015 * scale), y - 0.032 * scale, 0.0), Vec3::new(0.0, 0.0, -sx * 0.46), Vec3::ONE),
            fc.gold,
        );
        if spiked {
            m.add_cone(
                0.026 * scale,
                0.15 * scale,
                5,
                tf(Vec3::new(sx * (sep + 0.05 * scale), y + 0.10 * scale, 0.0), Vec3::new(0.0, 0.0, -sx * 0.45), Vec3::ONE),
                fc.blade,
            );
        }
    }
}

fn add_sculpted_head(m: &mut MeshData, y: f32, scale: f32, fc: &FactionColors) {
    // Cranium + sculpted jaw/chin + brow ridge + nose bridge + dark eyes for true tabletop miniature character!
    m.add_sphere(0.096 * scale, 10, 8, tr(0.0, y + 0.018 * scale, 0.0), fc.skin);
    m.add_cylinder(0.054 * scale, 0.070 * scale, 0.082 * scale, 8, tr(0.0, y - 0.044 * scale, 0.010 * scale), fc.skin);
    m.add_box(Vec3::new(0.056 * scale, 0.014 * scale, 0.016 * scale), tr(0.0, y + 0.040 * scale, 0.084 * scale), fc.skin);
    m.add_cone(0.014 * scale, 0.036 * scale, 4, tf(Vec3::new(0.0, y + 0.016 * scale, 0.096 * scale), Vec3::new(PI * 0.45, 0.0, 0.0), Vec3::ONE), fc.skin);
    let eye_col = [0.08, 0.08, 0.10, MAT_MATTE];
    for sx in [-0.032f32, 0.032] {
        m.add_sphere(0.011 * scale, 5, 4, tr(sx * scale, y + 0.028 * scale, 0.086 * scale), eye_col);
    }
}

/// Sculpted Heroic Warrior Beard & Sweeping Mustache (for King Argon, Sultan Malric, Agatha Infantry, Priest & Corsair!)
fn add_warrior_beard(m: &mut MeshData, y: f32, scale: f32, full: bool, col: [f32; 4]) {
    // Sculpted mustache wings
    for sx in [-1.0f32, 1.0] {
        m.add_box(
            Vec3::new(0.034 * scale, 0.012 * scale, 0.014 * scale),
            tf(Vec3::new(sx * 0.026 * scale, y - 0.010 * scale, 0.090 * scale), Vec3::new(0.0, 0.0, -sx * 0.22), Vec3::ONE),
            col,
        );
    }
    if full {
        m.add_cone(
            0.058 * scale,
            0.115 * scale,
            7,
            tf(Vec3::new(0.0, y - 0.058 * scale, 0.068 * scale), Vec3::new(PI + 0.22, 0.0, 0.0), Vec3::ONE),
            col,
        );
    }
}

// Build complete, museum-grade GROUNDED BIPED Agatha Knight (White) or Mason Order (Black) 3D Warrior (ZERO round chess bases!)
pub fn build_piece_mesh(kind: PieceKind, color: Color) -> MeshData {
    let mut m = MeshData::new();
    let fc = faction_colors(color);
    let is_w = color == Color::White;

    match kind {
        PieceKind::Pawn => {
            // TRUE GROUNDED BIPED INFANTRYMAN / CORSAIR standing directly on the marble tile!
            add_biped_legs(&mut m, 0.46, 0.112, 0.96, 0.055, &fc);
            add_gothic_cuirass(&mut m, 0.44, 0.98, is_w, &fc);
            add_layered_pauldrons(&mut m, 0.80, 0.200, 0.96, !is_w, &fc);
            // Flowing GPU-Wind Battle-Cloak pinned at shoulders!
            m.add_flowing_cloak(0.24, 0.42, 0.56, 0.08, !is_w, tr(0.0, 0.85, -0.15), fc.cloak);
            add_sculpted_head(&mut m, 0.96, 0.96, &fc);

            if is_w {
                // AGATHA FOOTMAN: Sculpted Sallet / Morion Kettle Helm + Bearded Jaw + Articulated Arms + Curved Heater Shield + True Halberd!
                add_warrior_beard(&mut m, 0.96, 0.90, true, [0.32, 0.23, 0.16, MAT_MATTE]);
                m.add_sphere(0.136, 14, 10, tr(0.0, 1.01, -0.005), fc.armor);
                m.add_cylinder(0.238, 0.146, 0.048, 16, tr(0.0, 1.005, 0.0), fc.armor);
                m.add_torus(0.148, 0.015, 16, 5, tr(0.0, 1.025, 0.0), fc.gold);
                m.add_box(Vec3::new(0.016, 0.075, 0.145), tr(0.0, 1.12, -0.005), fc.gold);
                m.add_box(Vec3::new(0.072, 0.016, 0.022), tr(0.0, 0.98, 0.105), fc.core); // Visor slit
                // Flowing blue-and-gold helm horsehair crest + riveted steel cheek-guards + diagonal leather baldric!
                m.add_cone(0.028, 0.14, 6, tf(Vec3::new(0.0, 1.16, -0.09), Vec3::new(-0.95, 0.0, 0.0), Vec3::ONE), fc.cloth);
                for sx in [-0.086f32, 0.086] {
                    m.add_box(Vec3::new(0.018, 0.055, 0.045), tr(sx, 0.94, 0.048), fc.armor);
                }
                m.add_box(Vec3::new(0.022, 0.24, 0.020), tf(Vec3::new(0.0, 0.68, 0.175), Vec3::new(0.0, 0.0, -0.58), Vec3::ONE), fc.wood);
                // Left Arm firmly holding Curved Heater Shield
                let sh_hand = Vec3::new(-0.18, 0.65, 0.16);
                m.add_armored_arm(Vec3::new(-0.20, 0.78, 0.0), Vec3::new(-0.26, 0.67, 0.06), sh_hand, 0.92, fc.armor, fc.gold, fc.cloth);
                let sh_tf = tf(Vec3::new(-0.17, 0.65, 0.22), Vec3::new(-0.08, -0.28, 0.06), Vec3::ONE);
                m.add_heater_shield(0.165, 0.39, sh_tf, fc.cloth, fc.gold, fc.core);
                // Right Arm gripping Ashwood Halberd Polearm resting directly on marble tile (y = 0.0)!
                let wp_hand = Vec3::new(0.24, 0.71, 0.11);
                m.add_armored_arm(Vec3::new(0.20, 0.78, 0.0), Vec3::new(0.26, 0.69, 0.04), wp_hand, 0.92, fc.armor, fc.gold, fc.cloth);
                m.add_cylinder(0.019, 0.016, 1.32, 8, tr(0.24, 0.72, 0.11), fc.wood);
                m.add_cone(0.024, 0.09, 6, tr(0.24, 0.045, 0.11), fc.gold); // Grounded brass butt-spike
                m.add_halberd_head(tf(Vec3::new(0.24, 1.36, 0.11), Vec3::new(0.0, 0.62, 0.0), Vec3::ONE), fc.blade, fc.gold);
            } else {
                // MASON RAIDER / CORSAIR: Swept Tricorne Skull Hat + Eye-Patch + Braided Buccaneer Beard + Flintlock + Curved Cutlass!
                add_warrior_beard(&mut m, 0.96, 0.94, true, [0.10, 0.08, 0.09, MAT_MATTE]);
                // Corsair eye-patch & diagonal strap + crimson head-bandana with trailing tails!
                m.add_box(Vec3::new(0.028, 0.024, 0.014), tr(0.032, 0.985, 0.088), fc.body);
                m.add_torus(0.102, 0.014, 12, 5, tr(0.0, 1.022, 0.0), fc.cloth);
                m.add_cone(0.024, 0.14, 5, tf(Vec3::new(-0.07, 0.98, -0.10), Vec3::new(0.65, 0.0, 0.35), Vec3::ONE), fc.cloth);
                m.add_sphere(0.126, 14, 10, tr(0.0, 1.04, 0.0), fc.body);
                m.add_cylinder(0.230, 0.172, 0.066, 14, tr(0.0, 1.07, 0.01), fc.body);
                m.add_torus(0.135, 0.016, 14, 5, tr(0.0, 1.065, 0.0), fc.gold);
                m.add_sphere(0.036, 8, 6, tr(0.0, 1.125, 0.165), fc.skin); // Skull crest
                m.add_cone(0.044, 0.26, 8, tf(Vec3::new(0.15, 1.23, -0.02), Vec3::new(-0.22, 0.0, -0.52), Vec3::ONE), fc.cloth);
                // Diagonal Corsair bandolier sash + brass powder horn + gold hoop earring!
                m.add_box(Vec3::new(0.026, 0.24, 0.020), tf(Vec3::new(0.0, 0.69, 0.178), Vec3::new(0.0, 0.0, 0.62), Vec3::ONE), fc.cloth);
                m.add_cone(0.028, 0.11, 6, tf(Vec3::new(-0.14, 0.56, 0.14), Vec3::new(0.0, 0.0, 0.72), Vec3::ONE), fc.gold);
                m.add_torus(0.022, 0.005, 8, 4, tf(Vec3::new(0.095, 0.94, 0.02), Vec3::new(0.0, PI * 0.5, 0.0), Vec3::ONE), fc.gold);
                // Left Arm aiming Sculpted Brass-Trimmed Flintlock Pistol
                let l_hand = Vec3::new(-0.21, 0.70, 0.20);
                m.add_armored_arm(Vec3::new(-0.20, 0.78, 0.0), Vec3::new(-0.25, 0.68, 0.08), l_hand, 0.92, fc.armor, fc.gold, fc.cloth);
                m.add_cylinder(0.014, 0.020, 0.30, 8, tf(Vec3::new(-0.21, 0.72, 0.31), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.blade);
                m.add_torus(0.022, 0.006, 8, 5, tf(Vec3::new(-0.21, 0.72, 0.45), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.gold);
                m.add_box(Vec3::new(0.018, 0.026, 0.13), tr(-0.21, 0.69, 0.26), fc.wood);
                m.add_box(Vec3::new(0.014, 0.048, 0.022), tf(Vec3::new(-0.21, 0.75, 0.22), Vec3::new(-0.35, 0.0, 0.0), Vec3::ONE), fc.gold);
                m.add_sphere(0.026, 8, 6, tr(-0.21, 0.66, 0.16), fc.gold);
                // Right Arm swinging True Backward-Curving D-Guard Corsair Cutlass!
                let r_hand = Vec3::new(0.24, 0.73, 0.15);
                m.add_armored_arm(Vec3::new(0.20, 0.78, 0.0), Vec3::new(0.26, 0.68, 0.05), r_hand, 0.92, fc.armor, fc.gold, fc.cloth);
                let sw_tf = tf(r_hand, Vec3::new(0.20, 0.78, -0.26), Vec3::ONE);
                m.add_cutlass_hilt(sw_tf, fc.cloth, fc.gold);
                m.add_curved_saber_blade(0.60, 0.048, 0.16, 0.42, 0.015, sw_tf * tr(0.0, 0.04, 0.0), fc.blade);
            }
        }

        PieceKind::Rook => {
            if is_w {
                // AGATHA SQUARE STONE CITADEL KEEP: True Battered Ashlar Fortress Foundation + 4 Grounded Corner Turrets (ZERO round base!)
                let keep_stone = [0.92, 0.91, 0.88, MAT_STONE_MASONRY];
                // Grounded square battered castle base + keep body resting squarely on y = 0.0!
                m.add_box(Vec3::new(0.32, 0.09, 0.32), tr(0.0, 0.09, 0.0), keep_stone);
                m.add_box(Vec3::new(0.33, 0.022, 0.33), tr(0.0, 0.18, 0.0), fc.gold);
                m.add_box(Vec3::new(0.245, 0.42, 0.245), tr(0.0, 0.54, 0.0), keep_stone);
                m.add_box(Vec3::new(0.295, 0.095, 0.295), tr(0.0, 1.02, 0.0), keep_stone);
                m.add_box(Vec3::new(0.305, 0.022, 0.305), tr(0.0, 0.93, 0.0), fc.gold);
                // Iron Portcullis Gate Arch on front face
                m.add_box(Vec3::new(0.11, 0.17, 0.04), tr(0.0, 0.24, 0.24), fc.dark_plate);
                m.add_torus(0.11, 0.016, 12, 5, tf(Vec3::new(0.0, 0.38, 0.24), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.gold);
                for gx in [-0.06f32, -0.02, 0.02, 0.06] {
                    m.add_cylinder(0.008, 0.008, 0.28, 6, tr(gx, 0.24, 0.265), fc.armor);
                }
                // Lowered oak drawbridge ramp & twin diagonal drawbridge iron chains!
                m.add_box(Vec3::new(0.115, 0.018, 0.105), tr(0.0, 0.025, 0.34), fc.wood);
                for sx in [-0.095f32, 0.095] {
                    m.add_limb_seg(Vec3::new(sx, 0.42, 0.26), Vec3::new(sx, 0.04, 0.40), 0.007, 0.007, fc.gold);
                }
                // Corbelled stone machicolation brackets under the upper battlement ledge!
                for k in -2..=2 {
                    let off = k as f32 * 0.10;
                    m.add_box(Vec3::new(0.024, 0.048, 0.028), tr(off, 0.90, 0.275), keep_stone);
                    m.add_box(Vec3::new(0.024, 0.048, 0.028), tr(off, 0.90, -0.275), keep_stone);
                }
                // 4 Grounded Corner Turrets rising straight from y = 0.0 with Royal Agatha Blue Conical Spires!
                for (tx, tz) in [(-0.265f32, -0.265f32), (0.265, -0.265), (-0.265, 0.265), (0.265, 0.265)] {
                    m.add_cylinder(0.095, 0.078, 1.02, 10, tr(tx, 0.51, tz), keep_stone);
                    m.add_torus(0.094, 0.014, 10, 5, tr(tx, 0.03, tz), fc.gold);
                    m.add_torus(0.082, 0.012, 10, 5, tr(tx, 1.00, tz), fc.gold);
                    m.add_cone(0.104, 0.27, 10, tr(tx, 1.15, tz), fc.cloth);
                    m.add_sphere(0.028, 7, 5, tr(tx, 1.29, tz), fc.gold);
                }
                // 8 Crenellated Battlement Merlons + Glowing Arrow Slits
                for (mx, mz) in [
                    (-0.14f32, 0.28f32), (0.14, 0.28), (-0.14, -0.28), (0.14, -0.28),
                    (0.28, -0.14), (0.28, 0.14), (-0.28, -0.14), (-0.28, 0.14),
                ] {
                    m.add_box(Vec3::new(0.056, 0.085, 0.056), tr(mx, 1.18, mz), keep_stone);
                    m.add_box(Vec3::new(0.062, 0.018, 0.062), tr(mx, 1.27, mz), fc.gold);
                }
                for (sx, sz) in [(0.0f32, 0.252f32), (0.0, -0.252), (0.252, 0.0), (-0.252, 0.0)] {
                    m.add_box(Vec3::new(if sx == 0.0 { 0.020 } else { 0.012 }, 0.12, if sz == 0.0 { 0.020 } else { 0.012 }), tr(sx, 0.64, sz), fc.core);
                }
                // Central Spear Flagpole + GPU-Wind Billowing Agatha Pennant!
                m.add_cylinder(0.016, 0.013, 0.62, 8, tr(0.0, 1.36, 0.0), fc.gold);
                m.add_sword_blade(0.14, 0.026, 0.018, 0.012, tr(0.0, 1.64, 0.0), fc.blade);
                m.add_flowing_cloak(0.18, 0.26, 0.36, 0.025, false, tf(Vec3::new(0.0, 1.58, -0.02), Vec3::new(0.15, 0.0, 0.0), Vec3::ONE), fc.cloak);
            } else {
                // MASON IRON SCYTHED WAR-CHARIOT: Spoked Bronze Wheels rolling DIRECTLY on the marble tile at y=0.0 (ZERO round plinth!)
                let axle_y = 0.335;
                m.add_cylinder(0.044, 0.044, 0.78, 10, tf(Vec3::new(0.0, axle_y, 0.0), Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE), fc.armor);
                m.add_box(Vec3::new(0.24, 0.045, 0.30), tr(0.0, axle_y + 0.04, 0.0), fc.wood);
                // Forward Iron War-Chariot Ramming Pole, Twin Prow-Blades, Iron Ram-Horns & Corner Ember Fire-Pots!
                m.add_cylinder(0.022, 0.018, 0.42, 6, tf(Vec3::new(0.0, axle_y - 0.06, 0.32), Vec3::new(PI * 0.46, 0.0, 0.0), Vec3::ONE), fc.wood);
                m.add_cone(0.036, 0.14, 5, tf(Vec3::new(0.0, axle_y - 0.08, 0.54), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.blade);
                for sx in [-1.0f32, 1.0] {
                    m.add_cone(0.028, 0.16, 5, tf(Vec3::new(sx * 0.14, axle_y + 0.04, 0.36), Vec3::new(0.95, sx * 0.38, -sx * 0.32), Vec3::ONE), fc.gold);
                }
                for sx in [-0.21f32, 0.21] {
                    m.add_cylinder(0.042, 0.055, 0.08, 8, tr(sx, axle_y + 0.59, 0.22), fc.dark_plate);
                    m.add_sphere(0.044, 7, 5, tr(sx, axle_y + 0.65, 0.22), fc.core); // Glowing corner fire-pots!
                }
                // Spiked Riveted Iron Chariot Breastwork Cab
                m.add_cylinder(0.245, 0.262, 0.52, 14, tr(0.0, axle_y + 0.30, 0.04), fc.dark_plate);
                m.add_torus(0.264, 0.024, 14, 6, tr(0.0, axle_y + 0.56, 0.04), fc.gold);
                m.add_torus(0.252, 0.016, 14, 5, tr(0.0, axle_y + 0.10, 0.04), fc.gold);
                m.add_heater_shield(0.16, 0.32, tr(0.0, axle_y + 0.31, 0.28), fc.cloth, fc.gold, fc.core);
                // Spoked Bronze War-Wheels resting cleanly at y = 0.0 + Curved Wheel Scythes!
                for sx in [-0.34f32, 0.34] {
                    let wt = tf(Vec3::new(sx, axle_y, -0.02), Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE);
                    m.add_torus(0.30, 0.036, 18, 7, wt, fc.gold);
                    m.add_cylinder(0.072, 0.072, 0.09, 10, wt, fc.armor);
                    for k in 0..6 {
                        let ang = (k as f32 / 6.0) * PI;
                        m.add_cylinder(0.014, 0.014, 0.58, 6, tf(Vec3::new(sx, axle_y, -0.02), Vec3::new(ang, 0.0, 0.0), Vec3::ONE), fc.wood);
                    }
                    let sc_tf = tf(Vec3::new(sx + sx.signum() * 0.06, axle_y, -0.02), Vec3::new(0.0, 0.0, -sx.signum() * PI * 0.5), Vec3::ONE);
                    m.add_curved_saber_blade(0.28, 0.036, 0.08, 0.2, 0.012, sc_tf, fc.blade);
                }
                // Armored Mason Charioteer standing inside the cab with Arms, Spiked Helm, Spear & Twin Standards!
                m.add_cylinder(0.112, 0.125, 0.30, 10, tr(0.0, axle_y + 0.57, -0.04), fc.armor);
                add_layered_pauldrons(&mut m, axle_y + 0.67, 0.145, 0.78, true, &fc);
                m.add_sphere(0.096, 10, 8, tr(0.0, axle_y + 0.79, -0.04), fc.dark_plate);
                m.add_cone(0.036, 0.18, 6, tr(0.0, axle_y + 0.94, -0.04), fc.gold);
                m.add_armored_arm(Vec3::new(0.14, axle_y + 0.66, -0.04), Vec3::new(0.20, axle_y + 0.58, 0.04), Vec3::new(0.22, axle_y + 0.66, 0.14), 0.78, fc.armor, fc.gold, fc.cloth);
                m.add_cylinder(0.016, 0.014, 0.78, 8, tf(Vec3::new(0.22, axle_y + 0.70, 0.24), Vec3::new(0.45, 0.0, 0.0), Vec3::ONE), fc.wood);
                m.add_sword_blade(0.24, 0.028, 0.018, 0.012, tf(Vec3::new(0.22, axle_y + 1.04, 0.41), Vec3::new(0.45, 0.0, 0.0), Vec3::ONE), fc.blade);
                m.add_flowing_cloak(0.24, 0.40, 0.46, 0.06, true, tr(0.0, axle_y + 0.68, -0.15), fc.cloak);
                for sx in [-0.22f32, 0.22] {
                    m.add_cylinder(0.016, 0.014, 0.98, 8, tr(sx, axle_y + 0.64, -0.18), fc.gold);
                    m.add_sword_blade(0.18, 0.028, 0.018, 0.012, tr(sx, axle_y + 1.12, -0.18), fc.blade);
                    m.add_flowing_cloak(0.14, 0.19, 0.36, 0.02, true, tr(sx, axle_y + 1.03, -0.20), fc.cloak);
                }
            }
        }

        PieceKind::Knight => {
            // TRUE GROUNDED ARMORED WARHORSE standing directly on its 4 iron hooves at y = 0.0 (ZERO round plinth!)
            let horse_coat = if is_w { [0.96, 0.95, 0.92, MAT_MATTE] } else { [0.09, 0.08, 0.09, MAT_MATTE] };
            m.add_cylinder(0.155, 0.160, 0.50, 14, tf(Vec3::new(0.0, 0.46, 0.0), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), horse_coat);
            m.add_sphere(0.164, 12, 8, tr(0.0, 0.47, 0.23), fc.armor); // Armored chest peytral!
            m.add_sphere(0.158, 12, 8, tr(0.0, 0.46, -0.24), horse_coat);
            // Caparison / Heraldic Horse Barding Skirt + Gold Trim + Saddle Cantle
            m.add_box(Vec3::new(0.178, 0.145, 0.27), tr(0.0, 0.43, 0.00), fc.cloth);
            m.add_box(Vec3::new(0.184, 0.020, 0.28), tr(0.0, 0.29, 0.00), fc.gold);
            m.add_box(Vec3::new(0.135, 0.055, 0.055), tr(0.0, 0.64, -0.14), fc.gold);
            m.add_box(Vec3::new(0.125, 0.045, 0.045), tr(0.0, 0.63, 0.13), fc.gold);
            // Flowing Horse Tail
            m.add_cone(0.055, 0.36, 8, tf(Vec3::new(0.0, 0.32, -0.37), Vec3::new(-0.36, 0.0, 0.0), Vec3::ONE), fc.dark_plate);
            // 4 Grounded Warhorse Legs in Dynamic Striding Stance resting squarely on y = 0.0!
            for (lx, lz, lift_z, lift_y) in [
                (-0.112f32,  0.21f32,  0.05f32, 0.0f32),
                ( 0.112,     0.19,    -0.02,    0.0),
                (-0.112,    -0.21,    -0.04,    0.0),
                ( 0.112,    -0.19,     0.03,    0.0),
            ] {
                let top = Vec3::new(lx, 0.42, lz);
                let knee = Vec3::new(lx, 0.23 + lift_y, lz + lift_z * 0.65);
                let hoof = Vec3::new(lx, 0.04 + lift_y, lz + lift_z);
                m.add_limb_seg(top, knee, 0.048, 0.036, horse_coat);
                m.add_sphere(0.038, 7, 5, tr(knee.x, knee.y, knee.z), fc.armor);
                m.add_limb_seg(knee, hoof, 0.034, 0.030, horse_coat);
                m.add_cylinder(0.044, 0.034, 0.056, 8, tr(hoof.x, 0.028 + lift_y, hoof.z), fc.dark_plate);
                m.add_torus(0.042, 0.008, 8, 4, tr(hoof.x, 0.008 + lift_y, hoof.z), fc.gold);
            }
            // Arched Warhorse Neck with Overlapping Steel Crinet Plates + Sculpted Flowing Mane + Head + Bridle + Ears + Chamfron Spike!
            m.add_cylinder(0.128, 0.088, 0.42, 12, tf(Vec3::new(0.0, 0.68, 0.23), Vec3::new(0.42, 0.0, 0.0), Vec3::ONE), horse_coat);
            let mane_col = if is_w { [0.80, 0.78, 0.74, MAT_MATTE] } else { [0.04, 0.04, 0.05, MAT_MATTE] };
            for k in 0..4 {
                let fy = 0.58 + k as f32 * 0.068;
                let fz = 0.20 + k as f32 * 0.030;
                m.add_torus(0.112 - k as f32 * 0.009, 0.017, 12, 5, tf(Vec3::new(0.0, fy, fz), Vec3::new(0.42, 0.0, 0.0), Vec3::ONE), if k == 3 { fc.gold } else { fc.armor });
                m.add_cone(0.032, 0.11, 5, tf(Vec3::new(0.0, fy + 0.03, fz - 0.10), Vec3::new(-0.95, 0.0, 0.0), Vec3::ONE), mane_col);
            }
            m.add_cylinder(0.062, 0.088, 0.26, 10, tf(Vec3::new(0.0, 0.83, 0.34), Vec3::new(1.18, 0.0, 0.0), Vec3::ONE), horse_coat);
            m.add_box(Vec3::new(0.056, 0.025, 0.145), tf(Vec3::new(0.0, 0.89, 0.34), Vec3::new(0.38, 0.0, 0.0), Vec3::ONE), fc.armor);
            m.add_cone(0.020, 0.13, 6, tf(Vec3::new(0.0, 0.95, 0.39), Vec3::new(0.75, 0.0, 0.0), Vec3::ONE), fc.gold);
            // Golden horse bridle cheek-rings & bright steed eyes!
            for ex in [-0.058f32, 0.058] {
                m.add_sphere(0.014, 6, 4, tr(ex, 0.87, 0.34), fc.core);
                m.add_torus(0.020, 0.005, 8, 4, tf(Vec3::new(ex, 0.78, 0.43), Vec3::new(0.0, PI * 0.5, 0.0), Vec3::ONE), fc.gold);
            }
            for ex in [-0.048f32, 0.048] {
                m.add_cone(0.018, 0.085, 6, tf(Vec3::new(ex, 0.95, 0.26), Vec3::new(-0.15, 0.0, -ex * 3.0), Vec3::ONE), horse_coat);
            }

            // Mounted Biped Rider Legs gripping stirrups on both sides of the horse!
            for sx in [-1.0f32, 1.0] {
                let r_hip = Vec3::new(sx * 0.16, 0.65, -0.02);
                let r_knee = Vec3::new(sx * 0.20, 0.50, 0.06);
                let r_boot = Vec3::new(sx * 0.20, 0.32, 0.02);
                m.add_limb_seg(r_hip, r_knee, 0.046, 0.040, fc.cloth);
                m.add_sphere(0.042, 7, 5, tr(r_knee.x, r_knee.y, r_knee.z), fc.gold);
                m.add_limb_seg(r_knee, r_boot, 0.038, 0.032, fc.armor);
                m.add_box(Vec3::new(0.036, 0.024, 0.068), tr(r_boot.x, r_boot.y - 0.01, r_boot.z + 0.02), fc.armor);
            }

            // Mounted Rider Cuirass + Pauldrons + Articulated Arms + Flowing Cavalry Cloak!
            add_gothic_cuirass(&mut m, 0.64, 0.78, is_w, &fc);
            add_layered_pauldrons(&mut m, 0.93, 0.162, 0.80, !is_w, &fc);
            m.add_flowing_cloak(0.25, 0.45, 0.58, 0.085, !is_w, tf(Vec3::new(0.0, 0.96, -0.13), Vec3::new(0.24, 0.0, 0.0), Vec3::ONE), fc.cloak);

            if is_w {
                // AGATHA VANGUARD KNIGHT: Winged Greathelm + Sapphire Visor + Arm-Mounted Heater Shield + Couched Tournament Lance!
                m.add_cylinder(0.095, 0.090, 0.19, 14, tr(0.0, 1.08, -0.01), fc.armor);
                m.add_sphere(0.092, 10, 8, tr(0.0, 1.17, -0.01), fc.gold);
                m.add_box(Vec3::new(0.072, 0.016, 0.024), tr(0.0, 1.09, 0.082), fc.core);
                m.add_box(Vec3::new(0.016, 0.12, 0.024), tr(0.0, 1.06, 0.086), fc.gold);
                for sx in [-1.0f32, 1.0] {
                    m.add_cone(0.032, 0.22, 6, tf(Vec3::new(sx * 0.118, 1.22, -0.03), Vec3::new(-0.22, 0.0, -sx * 0.55), Vec3::ONE), fc.gold);
                }
                // Flowing Greathelm Tournament Plume Crest + Horse Reins!
                m.add_cone(0.040, 0.22, 7, tf(Vec3::new(0.0, 1.27, -0.10), Vec3::new(-0.85, 0.0, 0.0), Vec3::ONE), fc.cloth);
                for sx in [-0.09f32, 0.09] {
                    m.add_limb_seg(Vec3::new(sx * 1.4, 0.80, 0.14), Vec3::new(sx * 0.7, 0.84, 0.36), 0.006, 0.006, fc.gold);
                }
                m.add_armored_arm(Vec3::new(-0.16, 0.92, 0.0), Vec3::new(-0.22, 0.82, 0.06), Vec3::new(-0.18, 0.80, 0.14), 0.80, fc.armor, fc.gold, fc.cloth);
                m.add_heater_shield(0.145, 0.34, tf(Vec3::new(-0.20, 0.81, 0.16), Vec3::new(0.0, -0.95, 0.0), Vec3::ONE), fc.cloth, fc.gold, fc.core);
                let r_hand = Vec3::new(0.19, 0.84, 0.12);
                m.add_armored_arm(Vec3::new(0.16, 0.92, 0.0), Vec3::new(0.22, 0.83, 0.04), r_hand, 0.80, fc.armor, fc.gold, fc.cloth);
                let l_tf = tf(Vec3::new(0.19, 0.96, 0.20), Vec3::new(0.46, 0.0, -0.04), Vec3::ONE);
                m.add_cylinder(0.034, 0.013, 1.22, 10, l_tf, fc.gold);
                m.add_torus(0.026, 0.008, 10, 5, l_tf * tr(0.0, 0.22, 0.0), fc.cloth);
                m.add_torus(0.022, 0.008, 10, 5, l_tf * tr(0.0, 0.42, 0.0), fc.cloth);
                m.add_sword_blade(0.32, 0.032, 0.022, 0.015, l_tf * tr(0.0, 0.59, 0.0), fc.blade);
                m.add_cone(0.098, 0.21, 12, l_tf * tr(0.0, -0.18, 0.0), fc.armor);
                m.add_torus(0.095, 0.014, 12, 5, l_tf * tr(0.0, -0.27, 0.0), fc.gold);
                m.add_flowing_cloak(0.10, 0.15, 0.28, 0.02, false, l_tf * tr(0.0, 0.54, -0.02), fc.cloak);
            } else {
                // MASON DREAD CAVALRY / COSSACK: Horned Papakha + Sweeping Cossack Mustache + Articulated Arms + Curved Shashka Saber + Round Buckler!
                add_sculpted_head(&mut m, 1.05, 0.90, &fc);
                add_warrior_beard(&mut m, 1.05, 0.92, false, [0.10, 0.08, 0.09, MAT_MATTE]);
                m.add_cylinder(0.104, 0.110, 0.21, 12, tr(0.0, 1.18, -0.02), fc.dark_plate);
                m.add_cone(0.090, 0.16, 10, tf(Vec3::new(0.04, 1.29, -0.05), Vec3::new(-0.45, 0.0, -0.35), Vec3::ONE), fc.cloth);
                for sx in [-1.0f32, 1.0] {
                    m.add_cone(0.026, 0.20, 6, tf(Vec3::new(sx * 0.118, 1.25, -0.01), Vec3::new(0.18, 0.0, -sx * 0.58), Vec3::ONE), fc.blade);
                }
                let l_hand = Vec3::new(-0.18, 0.81, 0.16);
                m.add_armored_arm(Vec3::new(-0.16, 0.92, 0.0), Vec3::new(-0.22, 0.82, 0.06), l_hand, 0.80, fc.armor, fc.gold, fc.cloth);
                let bk_tf = tf(l_hand + Vec3::new(-0.04, 0.0, 0.03), Vec3::new(PI * 0.5, 0.0, 0.72), Vec3::ONE);
                m.add_cylinder(0.135, 0.135, 0.026, 12, bk_tf, fc.dark_plate);
                m.add_torus(0.134, 0.013, 12, 5, bk_tf, fc.gold);
                m.add_cone(0.036, 0.085, 6, bk_tf * tr(0.0, 0.04, 0.0), fc.blade);
                let r_hand = Vec3::new(0.24, 1.00, 0.09);
                m.add_armored_arm(Vec3::new(0.16, 0.92, 0.0), Vec3::new(0.24, 0.88, 0.02), r_hand, 0.80, fc.armor, fc.gold, fc.cloth);
                let s_tf = tf(r_hand, Vec3::new(0.14, 0.72, -0.34), Vec3::ONE);
                m.add_cutlass_hilt(s_tf, fc.cloth, fc.gold);
                m.add_curved_saber_blade(0.68, 0.044, 0.18, 0.34, 0.015, s_tf * tr(0.0, 0.04, 0.0), fc.blade);
            }
        }

        PieceKind::Bishop => {
            // TRUE GROUNDED BIPED BATTLE-CLERIC / DARK INQUISITOR (Open-Front Split Surcoat showing Armored Legs & Boots!)
            add_biped_legs(&mut m, 0.50, 0.115, 0.98, 0.048, &fc);
            // Sculpted Armored Torso + Split Battle-Cassock Side & Rear Vestments (NO closed chess cone!)
            add_gothic_cuirass(&mut m, 0.50, 1.02, is_w, &fc);
            for sx in [-1.0f32, 1.0] {
                m.add_box(
                    Vec3::new(0.068, 0.21, 0.095),
                    tf(Vec3::new(sx * 0.155, 0.34, -0.02), Vec3::new(0.0, 0.0, -sx * 0.12), Vec3::ONE),
                    fc.body,
                );
                m.add_box(
                    Vec3::new(0.072, 0.018, 0.098),
                    tf(Vec3::new(sx * 0.180, 0.14, -0.02), Vec3::new(0.0, 0.0, -sx * 0.12), Vec3::ONE),
                    fc.gold,
                );
            }
            add_layered_pauldrons(&mut m, 0.90, 0.21, 0.94, !is_w, &fc);
            m.add_flowing_cloak(0.29, 0.52, 0.72, 0.095, !is_w, tr(0.0, 0.95, -0.155), fc.cloak);

            if is_w {
                // AGATHA TEMPLAR CLERIC: Tall Cleft Mitre + Gold Stole + Armored Arms + Sacred Tome + Grounded Spiral Crozier!
                m.add_box(Vec3::new(0.072, 0.24, 0.024), tr(0.0, 0.68, 0.205), fc.cloth);
                m.add_box(Vec3::new(0.018, 0.11, 0.020), tr(0.0, 0.78, 0.23), fc.gold);
                m.add_box(Vec3::new(0.072, 0.018, 0.020), tr(0.0, 0.81, 0.23), fc.gold);
                add_sculpted_head(&mut m, 1.06, 0.96, &fc);
                add_warrior_beard(&mut m, 1.06, 0.92, true, [0.78, 0.78, 0.82, MAT_MATTE]);
                m.add_torus(0.146, 0.022, 16, 6, tr(0.0, 1.15, 0.0), fc.gold);
                m.add_cone(0.145, 0.42, 12, tr(0.0, 1.37, 0.04), fc.body);
                m.add_cone(0.140, 0.40, 12, tr(0.0, 1.36, -0.04), fc.cloth);
                m.add_sphere(0.048, 8, 6, tr(0.0, 1.31, 0.118), fc.core);
                // Embroidered twin golden mitre lappet ribbons cascading down behind shoulders!
                for sx in [-0.055f32, 0.055] {
                    m.add_box(Vec3::new(0.018, 0.16, 0.008), tf(Vec3::new(sx, 1.04, -0.12), Vec3::new(0.22, 0.0, sx * 0.9), Vec3::ONE), fc.gold);
                }
                let l_hand = Vec3::new(-0.20, 0.76, 0.16);
                m.add_armored_arm(Vec3::new(-0.21, 0.89, 0.0), Vec3::new(-0.26, 0.79, 0.06), l_hand, 0.88, fc.armor, fc.gold, fc.cloth);
                m.add_box(Vec3::new(0.068, 0.088, 0.028), tf(l_hand + Vec3::new(0.0, 0.03, 0.03), Vec3::new(-0.28, 0.22, 0.0), Vec3::ONE), fc.cloth);
                m.add_box(Vec3::new(0.050, 0.072, 0.034), tf(l_hand + Vec3::new(0.0, 0.03, 0.03), Vec3::new(-0.28, 0.22, 0.0), Vec3::ONE), fc.gold);
                let r_hand = Vec3::new(0.25, 0.82, 0.10);
                m.add_armored_arm(Vec3::new(0.21, 0.89, 0.0), Vec3::new(0.27, 0.78, 0.04), r_hand, 0.88, fc.armor, fc.gold, fc.cloth);
                m.add_cylinder(0.020, 0.017, 1.56, 10, tr(0.25, 0.80, 0.10), fc.gold);
                m.add_torus(0.030, 0.010, 10, 5, tr(0.25, 1.56, 0.10), fc.gold);
                m.add_crozier_head(tf(Vec3::new(0.25, 1.58, 0.10), Vec3::new(0.0, 0.58, 0.0), Vec3::ONE), fc.gold, fc.core);
            } else {
                // MASON DARK INQUISITOR: Iron Halo, Hooded Cowl, Glowing Crimson Eyes, Arms + Grounded 4-Flanged War-Mace!
                m.add_cylinder(0.25, 0.21, 0.055, 14, tr(0.0, 1.14, 0.0), fc.armor);
                m.add_cone(0.21, 0.50, 14, tf(Vec3::new(0.0, 1.39, -0.03), Vec3::new(-0.14, 0.0, 0.0), Vec3::ONE), fc.cloth);
                // Spiked Iron Inquisitor Sun-Halo Ring behind the crimson cowl!
                m.add_torus(0.22, 0.013, 14, 5, tf(Vec3::new(0.0, 1.18, -0.12), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.gold);
                for k in 0..7 {
                    let a = -0.35 + (k as f32 / 6.0) * (PI + 0.70);
                    m.add_cone(0.016, 0.10, 4, tf(Vec3::new(a.cos() * 0.26, 1.18 + a.sin() * 0.26, -0.12), Vec3::new(0.0, 0.0, a - PI * 0.5), Vec3::ONE), fc.blade);
                }
                m.add_box(Vec3::new(0.058, 0.074, 0.024), tr(0.0, 1.07, 0.115), fc.dark_plate);
                m.add_sphere(0.026, 8, 6, tr(-0.036, 1.09, 0.136), fc.core);
                m.add_sphere(0.026, 8, 6, tr( 0.036, 1.09, 0.136), fc.core);
                let l_hand = Vec3::new(-0.22, 0.78, 0.15);
                m.add_armored_arm(Vec3::new(-0.21, 0.89, 0.0), Vec3::new(-0.27, 0.78, 0.05), l_hand, 0.88, fc.armor, fc.gold, fc.cloth);
                m.add_cylinder(0.008, 0.008, 0.16, 6, tr(l_hand.x, l_hand.y - 0.08, l_hand.z), fc.gold);
                m.add_sphere(0.055, 10, 8, tr(l_hand.x, l_hand.y - 0.18, l_hand.z), fc.core);
                let r_hand = Vec3::new(0.25, 0.82, 0.10);
                m.add_armored_arm(Vec3::new(0.21, 0.89, 0.0), Vec3::new(0.27, 0.78, 0.04), r_hand, 0.88, fc.armor, fc.gold, fc.cloth);
                m.add_cylinder(0.020, 0.017, 1.60, 10, tr(0.25, 0.82, 0.10), fc.dark_plate);
                m.add_flanged_mace_head(tr(0.25, 1.62, 0.10), fc.blade, fc.gold, fc.core);
            }
        }

        PieceKind::Queen => {
            // TRUE GROUNDED BIPED WARRIOR-QUEEN / EMPRESS KHATUN (Armored Legs & Split Battle-Tasset Coat — ZERO round chess base!)
            add_biped_legs(&mut m, 0.54, 0.112, 1.02, 0.050, &fc);
            add_gothic_cuirass(&mut m, 0.54, 1.08, is_w, &fc);
            // Regal Flared Side & Rear Battle-Skirt Panels (open front cleanly showcases both armored biped legs!)
            for sx in [-1.0f32, 1.0] {
                m.add_box(
                    Vec3::new(0.082, 0.24, 0.115),
                    tf(Vec3::new(sx * 0.175, 0.36, -0.02), Vec3::new(0.0, 0.0, -sx * 0.18), Vec3::ONE),
                    fc.body,
                );
                m.add_box(
                    Vec3::new(0.088, 0.020, 0.120),
                    tf(Vec3::new(sx * 0.215, 0.14, -0.02), Vec3::new(0.0, 0.0, -sx * 0.18), Vec3::ONE),
                    fc.gold,
                );
            }
            m.add_sphere(0.056, 10, 8, tr(0.0, 0.90, 0.23), fc.core);
            add_layered_pauldrons(&mut m, 1.00, 0.220, 0.96, !is_w, &fc);
            m.add_flowing_cloak(0.34, 0.62, 0.92, 0.115, !is_w, tr(0.0, 1.06, -0.155), fc.cloak);
            add_sculpted_head(&mut m, 1.19, 0.98, &fc);

            if is_w {
                // AGATHA SOVEREIGN QUEEN: Flowing Golden Tresses + 8-Spire Arched Fleur Crown + Articulated Arms + Sovereign Orb + Lotus Scepter!
                let queen_hair = [0.88, 0.72, 0.36, MAT_MATTE];
                for sx in [-1.0f32, 1.0] {
                    m.add_cylinder(0.032, 0.022, 0.24, 7, tf(Vec3::new(sx * 0.095, 1.12, -0.02), Vec3::new(0.12, 0.0, -sx * 0.14), Vec3::ONE), queen_hair);
                }
                m.add_torus(0.148, 0.024, 18, 6, tr(0.0, 1.30, 0.0), fc.gold);
                for i in 0..8 {
                    let a = (i as f32 / 8.0) * TAU;
                    m.add_cone(0.034, 0.22, 6, tf(Vec3::new(a.cos() * 0.148, 1.41, a.sin() * 0.148), Vec3::new(a.sin() * 0.25, 0.0, -a.cos() * 0.25), Vec3::ONE), fc.gold);
                    m.add_sphere(0.026, 7, 5, tr(a.cos() * 0.175, 1.52, a.sin() * 0.175), fc.body);
                }
                m.add_sphere(0.060, 10, 8, tr(0.0, 1.53, 0.0), fc.core);
                let l_hand = Vec3::new(-0.22, 0.85, 0.16);
                m.add_armored_arm(Vec3::new(-0.21, 0.99, 0.0), Vec3::new(-0.27, 0.88, 0.06), l_hand, 0.86, fc.armor, fc.gold, fc.cloth);
                m.add_sphere(0.080, 12, 8, tr(l_hand.x, l_hand.y + 0.05, l_hand.z + 0.02), fc.cloth);
                m.add_torus(0.082, 0.012, 14, 5, tr(l_hand.x, l_hand.y + 0.05, l_hand.z + 0.02), fc.gold);
                m.add_box(Vec3::new(0.014, 0.065, 0.014), tr(l_hand.x, l_hand.y + 0.15, l_hand.z + 0.02), fc.gold);
                m.add_box(Vec3::new(0.044, 0.014, 0.014), tr(l_hand.x, l_hand.y + 0.16, l_hand.z + 0.02), fc.gold);
                let r_hand = Vec3::new(0.26, 0.89, 0.12);
                m.add_armored_arm(Vec3::new(0.21, 0.99, 0.0), Vec3::new(0.27, 0.88, 0.04), r_hand, 0.86, fc.armor, fc.gold, fc.cloth);
                m.add_cylinder(0.020, 0.016, 1.52, 10, tr(0.26, 0.78, 0.12), fc.gold);
                m.add_torus(0.042, 0.010, 10, 5, tr(0.26, 1.48, 0.12), fc.gold);
                for k in 0..4 {
                    let a = (k as f32 / 4.0) * TAU;
                    m.add_cone(0.022, 0.12, 5, tf(Vec3::new(0.26 + a.cos() * 0.058, 1.56, 0.12 + a.sin() * 0.058), Vec3::new(a.sin() * 0.35, 0.0, -a.cos() * 0.35), Vec3::ONE), fc.gold);
                }
                m.add_sphere(0.064, 10, 8, tr(0.26, 1.58, 0.12), fc.core);
                m.add_box(Vec3::new(0.014, 0.095, 0.014), tr(0.26, 1.70, 0.12), fc.gold);
                m.add_box(Vec3::new(0.066, 0.014, 0.014), tr(0.26, 1.71, 0.12), fc.gold);
            } else {
                // MASON DREAD EMPRESS KHATUN: Tall Horned Boqta Headdress + Articulated Arms + Curved War-Dao + Spiked Buckler!
                m.add_torus(0.185, 0.042, 16, 6, tr(0.0, 1.06, 0.0), fc.armor);
                m.add_torus(0.140, 0.025, 16, 6, tr(0.0, 1.27, 0.0), fc.gold);
                m.add_cylinder(0.076, 0.122, 0.36, 14, tr(0.0, 1.45, 0.0), fc.cloth);
                m.add_box(Vec3::new(0.15, 0.052, 0.075), tr(0.0, 1.64, 0.0), fc.gold);
                m.add_cone(0.058, 0.28, 8, tr(0.0, 1.81, -0.02), fc.core);
                for sx in [-1.0f32, 1.0] {
                    m.add_cone(0.026, 0.19, 6, tf(Vec3::new(sx * 0.16, 1.69, 0.0), Vec3::new(0.0, 0.0, -sx * 0.45), Vec3::ONE), fc.blade);
                    // Dangling Imperial Temple Pendants framing Khatun's headdress!
                    m.add_cylinder(0.008, 0.008, 0.22, 6, tr(sx * 0.135, 1.19, 0.03), fc.gold);
                    m.add_sphere(0.024, 6, 5, tr(sx * 0.135, 1.07, 0.03), fc.core);
                }
                let l_hand = Vec3::new(-0.23, 0.85, 0.15);
                m.add_armored_arm(Vec3::new(-0.21, 0.99, 0.0), Vec3::new(-0.27, 0.88, 0.06), l_hand, 0.88, fc.armor, fc.gold, fc.cloth);
                m.add_cylinder(0.165, 0.165, 0.032, 14, tf(l_hand + Vec3::new(-0.02, 0.0, 0.04), Vec3::new(PI * 0.5, 0.0, 0.42), Vec3::ONE), fc.dark_plate);
                m.add_torus(0.164, 0.015, 14, 5, tf(l_hand + Vec3::new(-0.02, 0.0, 0.04), Vec3::new(PI * 0.5, 0.0, 0.42), Vec3::ONE), fc.gold);
                m.add_cone(0.046, 0.11, 8, tf(l_hand + Vec3::new(-0.03, 0.0, 0.08), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.core);
                let r_hand = Vec3::new(0.26, 0.91, 0.14);
                m.add_armored_arm(Vec3::new(0.21, 0.99, 0.0), Vec3::new(0.27, 0.88, 0.04), r_hand, 0.88, fc.armor, fc.gold, fc.cloth);
                let s_tf = tf(r_hand, Vec3::new(0.16, 0.68, -0.22), Vec3::ONE);
                m.add_cutlass_hilt(s_tf, fc.cloth, fc.gold);
                m.add_curved_saber_blade(0.72, 0.050, 0.18, 0.48, 0.016, s_tf * tr(0.0, 0.04, 0.0), fc.blade);
            }
        }

        PieceKind::King => {
            // TRUE GROUNDED TOWERING BIPED SOVEREIGN KING / WARLORD SULTAN (ZERO round chess base!)
            add_biped_legs(&mut m, 0.56, 0.135, 1.16, 0.062, &fc);
            add_gothic_cuirass(&mut m, 0.54, 1.32, is_w, &fc);
            // Colossal Sweeping GPU-Wind Sovereign Cloak!
            m.add_flowing_cloak(0.40, 0.70, 1.08, 0.13, !is_w, tr(0.0, 1.34, -0.19), fc.cloak);
            add_layered_pauldrons(&mut m, 1.27, 0.285, 1.22, !is_w, &fc);
            add_sculpted_head(&mut m, 1.49, 1.10, &fc);

            if is_w {
                // AGATHA HIGH KING ARGON: Regal Sculpted Beard + Closed Imperial Crown + Ermine Collar + Lion Pauldrons + True 2H Greatsword!
                add_warrior_beard(&mut m, 1.49, 1.12, true, [0.46, 0.34, 0.22, MAT_MATTE]);
                for sx in [-1.0f32, 1.0] {
                    // Royal Golden Lion-Head Pauldron Medallions!
                    m.add_sphere(0.052, 8, 6, tr(sx * 0.32, 1.31, 0.06), fc.gold);
                }
                m.add_torus(0.248, 0.050, 18, 8, tr(0.0, 1.33, 0.0), fc.body);
                m.add_box(Vec3::new(0.024, 0.14, 0.024), tr(0.0, 1.12, 0.285), fc.gold);
                m.add_box(Vec3::new(0.10, 0.024, 0.024), tr(0.0, 1.14, 0.285), fc.gold);
                m.add_sphere(0.064, 10, 8, tr(0.0, 1.14, 0.295), fc.core);
                m.add_torus(0.186, 0.028, 18, 8, tr(0.0, 1.63, 0.0), fc.gold);
                for i in 0..8 {
                    let a = (i as f32 / 8.0) * TAU;
                    m.add_cone(0.032, 0.16, 6, tr(a.cos() * 0.184, 1.72, a.sin() * 0.184), fc.gold);
                }
                m.add_sphere(0.074, 12, 8, tr(0.0, 1.82, 0.0), fc.core);
                // 4 Arched Imperial Crown Ribs converging over the sapphire orb!
                for k in 0..4 {
                    let a = (k as f32 / 4.0) * TAU;
                    let p0 = Vec3::new(a.cos() * 0.184, 1.65, a.sin() * 0.184);
                    let pm = Vec3::new(a.cos() * 0.125, 1.82, a.sin() * 0.125);
                    let pt = Vec3::new(0.0, 1.89, 0.0);
                    m.add_limb_seg(p0, pm, 0.014, 0.012, fc.gold);
                    m.add_limb_seg(pm, pt, 0.012, 0.010, fc.gold);
                }
                m.add_box(Vec3::new(0.030, 0.145, 0.024), tr(0.0, 2.00, 0.0), fc.gold);
                m.add_box(Vec3::new(0.118, 0.030, 0.024), tr(0.0, 2.03, 0.0), fc.gold);
                let l_hand = Vec3::new(-0.26, 1.04, 0.20);
                m.add_armored_arm(Vec3::new(-0.28, 1.25, 0.0), Vec3::new(-0.34, 1.10, 0.08), l_hand, 1.08, fc.armor, fc.gold, fc.cloth);
                m.add_heater_shield(0.175, 0.42, tf(Vec3::new(-0.26, 1.04, 0.26), Vec3::new(-0.08, -0.34, 0.05), Vec3::ONE), fc.cloth, fc.gold, fc.core);
                let r_hand = Vec3::new(0.30, 1.10, 0.20);
                m.add_armored_arm(Vec3::new(0.28, 1.25, 0.0), Vec3::new(0.35, 1.11, 0.06), r_hand, 1.08, fc.armor, fc.gold, fc.cloth);
                let g_tf = tf(r_hand, Vec3::new(0.12, 0.36, -0.08), Vec3::ONE);
                m.add_greatsword(0.96, g_tf, fc.blade, fc.gold, fc.cloth, fc.core);
            } else {
                // MASON DREAD WARLORD MALRIC / SULTAN: Fierce Warlord Beard + Horned War-Kavuk + Ottoman Crescent + Curved Ember Kilij!
                add_warrior_beard(&mut m, 1.49, 1.14, true, [0.09, 0.08, 0.10, MAT_MATTE]);
                m.add_torus(0.228, 0.054, 18, 8, tr(0.0, 1.32, 0.0), fc.dark_plate);
                for fy in [1.00f32, 1.08, 1.16, 1.23] {
                    m.add_box(Vec3::new(0.118, 0.018, 0.024), tr(0.0, fy, 0.29), fc.gold);
                }
                m.add_sphere(0.24, 16, 10, tf(Vec3::new(0.0, 1.68, 0.0), Vec3::ZERO, Vec3::new(1.12, 0.86, 1.12)), fc.body);
                m.add_sphere(0.21, 16, 10, tf(Vec3::new(0.0, 1.83, 0.0), Vec3::ZERO, Vec3::new(1.04, 0.82, 1.04)), fc.cloth);
                m.add_torus(0.228, 0.032, 16, 6, tf(Vec3::new(0.0, 1.70, 0.0), Vec3::new(0.24, 0.0, 0.12), Vec3::ONE), fc.gold);
                m.add_cone(0.11, 0.19, 10, tr(0.0, 1.99, 0.0), fc.gold);
                // Ornate Ottoman Golden Crescent Finial crowning the Imperial War-Kavuk!
                m.add_torus(0.078, 0.015, 12, 5, tf(Vec3::new(0.0, 2.13, 0.0), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.gold);
                m.add_sphere(0.030, 7, 5, tr(0.0, 2.15, 0.0), fc.core);
                m.add_sphere(0.072, 10, 8, tr(0.0, 1.75, 0.268), fc.core);
                m.add_cone(0.062, 0.36, 8, tf(Vec3::new(0.0, 2.06, 0.19), Vec3::new(-0.22, 0.0, 0.0), Vec3::ONE), fc.core);
                for sx in [-1.0f32, 1.0] {
                    m.add_cone(0.034, 0.28, 6, tf(Vec3::new(sx * 0.23, 1.88, 0.04), Vec3::new(0.15, 0.0, -sx * 0.62), Vec3::ONE), fc.blade);
                }
                let l_hand = Vec3::new(-0.28, 1.06, 0.20);
                m.add_armored_arm(Vec3::new(-0.28, 1.25, 0.0), Vec3::new(-0.34, 1.10, 0.06), l_hand, 1.10, fc.armor, fc.gold, fc.cloth);
                m.add_heater_shield(0.17, 0.40, tf(Vec3::new(-0.27, 1.04, 0.25), Vec3::new(-0.08, -0.34, 0.05), Vec3::ONE), fc.cloth, fc.gold, fc.core);
                let r_hand = Vec3::new(0.30, 1.10, 0.20);
                m.add_armored_arm(Vec3::new(0.28, 1.25, 0.0), Vec3::new(0.35, 1.11, 0.06), r_hand, 1.10, fc.armor, fc.gold, fc.cloth);
                let k_tf = tf(r_hand, Vec3::new(0.14, 0.72, -0.20), Vec3::ONE);
                m.add_cutlass_hilt(k_tf, fc.cloth, fc.gold);
                m.add_curved_saber_blade(0.94, 0.058, 0.24, 0.54, 0.019, k_tf * tr(0.0, 0.04, 0.0), fc.blade);
                m.add_box(Vec3::new(0.012, 0.24, 0.016), k_tf * tr(0.0, 0.36, -0.02), fc.core);
            }
        }
    }

    m.bake_piece_ao();
    m
}

// 2-Tier Sculpted Chamfered Marble Chessboard Tile (1 mesh instanced 32x Light + 32x Dark!)
pub fn build_tile_mesh(is_light: bool) -> MeshData {
    let mut m = MeshData::new();
    let mat = if is_light { MAT_TILE_LIGHT } else { MAT_TILE_DARK };
    let col = [1.0, 1.0, 1.0, mat + 0.95];
    let gold = [0.92, 0.74, 0.30, MAT_GOLD_GLINT + 0.88];
    m.add_box(Vec3::new(0.485, 0.035, 0.485), tr(0.0, -0.065, 0.0), gold);
    m.add_box(Vec3::new(0.468, 0.052, 0.468), tr(0.0, -0.018, 0.0), col);
    let a = Vec3::new(-0.454, 0.038, -0.454);
    let b = Vec3::new( 0.454, 0.038, -0.454);
    let c = Vec3::new( 0.454, 0.038,  0.454);
    let d = Vec3::new(-0.454, 0.038,  0.454);
    m.push_quad(a, b, c, d, Vec3::Y, col);
    m
}

// DOUBLED-DETAIL Sunlit Golden-Hour Chivalry Siege Valley + Ornate Gothic War-Table + Twin Castles + Flying Buttresses + Palisades + Watermill + 8 GPU-Wind Banners!
// (ALL merged into ONE single ultra-fast static mesh = 1 draw call at 120 FPS!)
pub fn build_chivalry_world_mesh() -> MeshData {
    let mut m = MeshData::new();

    let frame = [0.11, 0.14, 0.21, MAT_MATTE]; // Deep royal obsidian-slate chassis (ZERO diagonal glint streaks!)
    let gold = [0.90, 0.72, 0.28, MAT_GOLD_GLINT];
    let stone = [0.54, 0.51, 0.46, MAT_STONE_MASONRY];
    let stone_dark = [0.36, 0.34, 0.33, MAT_STONE_MASONRY];
    let timber = [0.38, 0.24, 0.14, MAT_WOOD_TIMBER];
    let agatha_roof = [0.11, 0.36, 0.80, MAT_MATTE];
    let mason_roof = [0.74, 0.10, 0.14, MAT_MATTE];
    let meadow = [0.25, 0.38, 0.21, MAT_MEADOW_TERRAIN];
    let pine_dark = [0.14, 0.34, 0.20, MAT_MATTE];
    let pine_hi = [0.22, 0.45, 0.25, MAT_MATTE];
    let rock = [0.44, 0.42, 0.40, MAT_ALPINE_ROCK];
    let snow = [0.88, 0.92, 0.96, MAT_MATTE];
    let flame = [1.0, 0.74, 0.26, MAT_EMISSIVE];
    let ember_forge = [1.0, 0.32, 0.12, MAT_EMISSIVE];
    let window_glow = [1.0, 0.84, 0.46, MAT_EMISSIVE];
    let crystal = [0.36, 0.86, 1.0, MAT_EMISSIVE];
    let plaza_c = [1.0, 1.0, 1.0, MAT_PLAZA];
    let water_c = [1.0, 1.0, 1.0, MAT_WATER];
    let banner_w = [1.0, 1.0, 1.0, MAT_CLOAK_AGATHA];
    let banner_b = [1.0, 1.0, 1.0, MAT_CLOAK_MASON];

    // ==================== 1. ORNATE GOTHIC WAR-TABLE CHASSIS (ZERO Z-FIGHTING, FLUSH BRASS MOLDING!) ====================
    // Main stepped obsidian-slate frame cleanly below tiles (top y = -0.07)
    m.add_box(Vec3::new(4.78, 0.22, 4.78), tr(0.0, -0.29, 0.0), frame);
    m.add_box(Vec3::new(4.36, 0.15, 4.36), tr(0.0, -0.62, 0.0), stone_dark);
    m.add_cylinder(3.3, 5.4, 0.86, 20, tr(0.0, -1.12, 0.0), stone_dark);
    m.add_torus(4.38, 0.055, 24, 6, tr(0.0, -0.76, 0.0), gold);
    // Warm recessed brass grout bed underneath tiles (top y = -0.055, clearly above frame top -0.07!)
    m.add_box(Vec3::new(4.06, 0.015, 4.06), tr(0.0, -0.062, 0.0), gold);
    // Crisp flush brass perimeter border rails (no coplanar overlap with frame!)
    for s in [-4.70f32, 4.70] {
        m.add_box(Vec3::new(4.78, 0.042, 0.055), tr(0.0, -0.045, s), gold);
        m.add_box(Vec3::new(0.055, 0.042, 4.78), tr(s, -0.045, 0.0), gold);
        m.add_box(Vec3::new(4.46, 0.016, 0.022), tr(0.0, -0.056, s * 0.942), gold);
        m.add_box(Vec3::new(0.022, 0.016, 4.46), tr(s * 0.942, -0.056, 0.0), gold);
    }
    // Clean sculpted brass corner brackets & flush side pilasters (replaces protruding horizontal hoops!)
    for s in [-3.0f32, -1.5, 0.0, 1.5, 3.0] {
        for side in [-4.79f32, 4.79] {
            m.add_box(Vec3::new(0.11, 0.16, 0.035), tr(s, -0.29, side), gold);
            m.add_box(Vec3::new(0.035, 0.16, 0.11), tr(side, -0.29, s), gold);
        }
    }
    // 4 Corner Sculpted Gothic Brazier-Lantern Turrets (with 4 Forged Brass Corner Lantern Struts + Spire Finial — ZERO Floating Cone!)
    for (cx, cz) in [(-4.68, -4.68), (4.68, -4.68), (-4.68, 4.68), (4.68, 4.68)] {
        m.add_cylinder(0.46, 0.32, 0.50, 8, tr(cx, -0.10, cz), frame);
        m.add_torus(0.42, 0.036, 12, 5, tr(cx, -0.32, cz), gold);
        m.add_torus(0.30, 0.034, 12, 5, tr(cx, 0.16, cz), gold);
        m.add_cylinder(0.22, 0.25, 0.18, 8, tr(cx, 0.28, cz), frame);
        // 4 Sculpted Gothic Lantern Cage Corner Pillars uniting base & golden spire roof!
        for k in 0..4 {
            let a = (k as f32 / 4.0) * TAU + PI * 0.25;
            m.add_cylinder(0.024, 0.020, 0.42, 6, tr(cx + a.cos() * 0.20, 0.54, cz + a.sin() * 0.20), gold);
        }
        m.add_torus(0.22, 0.022, 12, 5, tr(cx, 0.74, cz), gold);
        m.add_sphere(0.155, 8, 6, tr(cx, 0.50, cz), if cz > 0.0 { crystal } else { ember_forge });
        m.add_cone(0.25, 0.28, 8, tr(cx, 0.87, cz), gold);
        m.add_sphere(0.055, 6, 5, tr(cx, 1.03, cz), gold);
    }
    // 8 Towering GPU-Wind Billowing Agatha & Mason War-Banners (4 Inner Courtyard + 4 Outer Approach!)
    for (bx, bz, is_w, yaw, h_sc) in [
        (-5.35f32,  4.35f32, true,   0.42f32, 1.0f32),
        ( 5.35,     4.35,    true,  -0.42,    1.0),
        (-5.35,    -4.35,    false,  PI - 0.42, 1.0),
        ( 5.35,    -4.35,    false,  PI + 0.42, 1.0),
        (-9.60,     8.40,    true,   0.52,    1.35),
        ( 9.60,     8.40,    true,  -0.52,    1.35),
        (-9.60,    -8.40,    false,  PI - 0.52, 1.35),
        ( 9.60,    -8.40,    false,  PI + 0.52, 1.35),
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

    // ==================== 2. GRAND SUNLIT COUNCIL TERRACE, VALLEY MEADOWS & SAPPHIRE MOAT ====================
    // Terrace cylinder top at y = -1.52; plaza mosaic cleanly above at y = -1.46 (ZERO Z-FIGHTING!)
    m.add_cylinder(13.0, 12.0, 0.60, 24, tr(0.0, -1.82, 0.0), stone);
    m.add_cylinder(19.8, 18.2, 0.96, 24, tr(0.0, -2.50, 0.0), stone_dark);
    m.add_ring(0.0, 11.96, 32, tr(0.0, -1.46, 0.0), plaza_c);
    // Sunlit Highland Valley Basin + Winding Sapphire Moat River Ring + Stone Embankment Curb
    m.add_ring(25.2, 74.0, 36, tr(0.0, -2.86, 0.0), meadow);
    m.add_ring(18.6, 26.2, 40, tr(0.0, -3.08, 0.0), water_c);
    m.add_torus(25.6, 0.42, 32, 5, tr(0.0, -2.76, 0.0), stone_dark);

    // 12 Fluted Colonnade Columns with Gold Capitals + Torch Bowls + 24 Crenellated Parapet Merlons!
    for i in 0..12 {
        let a = (i as f32 / 12.0) * TAU + PI / 12.0;
        let (cx, cz) = (a.cos() * 12.2, a.sin() * 12.2);
        m.add_cylinder(0.42, 0.32, 3.4, 10, tr(cx, 0.32, cz), stone);
        m.add_torus(0.44, 0.08, 12, 6, tr(cx, -1.32, cz), gold);
        m.add_box(Vec3::new(0.52, 0.16, 0.52), tr(cx, 2.08, cz), stone);
        m.add_cylinder(0.32, 0.42, 0.24, 10, tr(cx, 2.28, cz), gold);
        m.add_sphere(0.24, 8, 6, tr(cx, 2.58, cz), if cz > 0.0 { flame } else { ember_forge });
    }
    for i in 0..24 {
        let a = (i as f32 / 24.0) * TAU;
        let wt = tf(Vec3::new(a.cos() * 17.8, -1.36, a.sin() * 17.8), Vec3::new(0.0, -a + PI * 0.5, 0.0), Vec3::ONE);
        m.add_box(Vec3::new(2.2, 0.64, 0.44), wt, stone);
        if i % 2 == 0 {
            m.add_box(Vec3::new(0.55, 0.38, 0.48), wt * tr(0.0, 0.52, 0.0), stone);
        }
    }

    // ==================== 3. ARCHED CAUSEWAY BRIDGES, GATEHOUSES, WATERMILL & VIADUCTS ====================
    for sz in [-1.0f32, 1.0] {
        m.add_box(Vec3::new(2.9, 0.30, 4.6), tr(0.0, -2.24, sz * 21.0), stone);
        m.add_box(Vec3::new(0.26, 0.52, 4.6), tr(-2.85, -1.72, sz * 21.0), stone);
        m.add_box(Vec3::new(0.26, 0.52, 4.6), tr( 2.85, -1.72, sz * 21.0), stone);
        // Sculpted Bridge Piers dipping into Sapphire Moat
        for bz in [19.4f32, 22.8] {
            for bx in [-2.85f32, 2.85] {
                m.add_cylinder(0.44, 0.36, 2.2, 8, tr(bx, -2.4, sz * bz), stone_dark);
                m.add_cylinder(0.32, 0.22, 1.45, 8, tr(bx, -0.95, sz * bz), stone);
                m.add_sphere(0.36, 8, 6, tr(bx, 0.08, sz * bz), flame);
            }
        }
        // Grand Triumphal Causeway Gatehouse with Pointed Turrets & Portcullis Arch
        let gz = sz * 18.2;
        for sx in [-3.45f32, 3.45] {
            m.add_box(Vec3::new(0.95, 2.35, 1.00), tr(sx, 0.15, gz), stone);
            m.add_cone(1.20, 2.4, 8, tr(sx, 3.55, gz), if sz > 0.0 { agatha_roof } else { mason_roof });
            m.add_box(Vec3::new(0.24, 0.38, 0.24), tr(sx, 1.25, gz - sz * 1.02), window_glow);
        }
        m.add_box(Vec3::new(3.75, 0.64, 0.94), tr(0.0, 2.02, gz), stone);
        for mx in [-2.0f32, -1.0, 0.0, 1.0, 2.0] {
            m.add_box(Vec3::new(0.30, 0.32, 0.34), tr(mx, 2.80, gz), stone);
        }
        // Monumental Faction Heraldic Shield & Twin GPU-Wind Gatehouse Banners facing the Chessboard!
        let is_ag = sz > 0.0;
        let face_yaw = if is_ag { PI } else { 0.0 };
        m.add_heater_shield(
            0.78,
            1.45,
            tf(Vec3::new(0.0, 2.02, gz - sz * 1.02), Vec3::new(0.0, face_yaw, 0.0), Vec3::ONE),
            if is_ag { agatha_roof } else { mason_roof },
            gold,
            if is_ag { crystal } else { ember_forge },
        );
        for sx in [-3.45f32, 3.45] {
            m.add_flowing_cloak(
                0.76,
                0.56,
                1.85,
                0.04,
                !is_ag,
                tf(Vec3::new(sx, 2.15, gz - sz * 1.08), Vec3::new(0.0, face_yaw, 0.0), Vec3::ONE),
                if is_ag { banner_w } else { banner_b },
            );
        }
    }
    // Medieval Timber Watermill House & Stone Dock along the East River Moat (Wheel spins live as animated PBR prop!)
    m.add_box(Vec3::new(2.2, 1.8, 1.8), tr(21.2, -1.3, 9.6), stone);
    m.add_cone(2.6, 2.4, 4, tf(Vec3::new(21.2, 1.6, 9.6), Vec3::new(0.0, PI * 0.25, 0.0), Vec3::ONE), agatha_roof);
    m.add_box(Vec3::new(0.35, 0.55, 0.15), tr(19.0, -1.1, 9.6), window_glow);
    m.add_cylinder(0.14, 0.14, 0.9, 6, tf(Vec3::new(19.2, -1.9, 9.6), Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE), timber);
    // East & West Roman/Gothic Stone Viaducts + Signal Beacon Watchtowers
    for sx in [-1.0f32, 1.0] {
        let vx = sx * 28.0;
        m.add_box(Vec3::new(0.76, 0.55, 11.8), tr(vx, 1.40, 0.0), stone);
        for vz in [-9.2f32, -4.6, 0.0, 4.6, 9.2] {
            m.add_box(Vec3::new(0.62, 3.3, 0.62), tr(vx, -1.65, vz), stone);
            m.add_torus(1.8, 0.22, 10, 6, tf(Vec3::new(vx, 0.1, vz + 2.3), Vec3::new(0.0, PI * 0.5, 0.0), Vec3::ONE), stone);
        }
        for tz in [-11.8f32, 11.8] {
            m.add_cylinder(1.75, 1.30, 9.0, 10, tr(vx, 0.95, tz), stone);
            m.add_cylinder(1.45, 1.66, 1.00, 10, tr(vx, 5.55, tz), gold);
            m.add_sphere(0.82, 10, 8, tr(vx, 6.60, tz), flame);
        }
    }

    // ==================== 4. AGATHA SOUTH CATHEDRAL KEEP & MASON NORTH FORGE CITADEL ====================
    // Agatha Knights Southern Gothic Castle & Cathedral Complex (Twin Bell Towers, Flying Buttresses, Rose Window & Blue Spires!)
    m.add_box(Vec3::new(15.2, 1.85, 0.85), tr(0.0, -0.75, 26.5), stone);
    for mx in (-14..=14).step_by(2) {
        m.add_box(Vec3::new(0.45, 0.42, 0.92), tr(mx as f32, 1.32, 26.5), stone);
    }
    m.add_box(Vec3::new(5.6, 3.2, 2.4), tr(0.0, 1.9, 28.8), stone);
    m.add_cone(3.1, 7.6, 10, tr(0.0, 8.6, 28.8), agatha_roof);
    m.add_sphere(1.08, 14, 10, tr(0.0, 2.4, 26.4), window_glow);
    m.add_torus(1.12, 0.14, 18, 6, tf(Vec3::new(0.0, 2.4, 26.4), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), gold);
    // Flying Buttresses bracing the Agatha Cathedral Nave!
    for sx in [-5.8f32, 5.8] {
        m.add_box(Vec3::new(0.55, 2.4, 0.70), tr(sx * 1.15, 0.8, 28.4), stone);
        m.add_box(Vec3::new(1.5, 0.35, 0.45), tf(Vec3::new(sx * 1.02, 2.4, 28.4), Vec3::new(0.0, 0.0, -sx.signum() * 0.52), Vec3::ONE), stone);
    }
    for sx in [-7.4f32, 7.4] {
        m.add_cylinder(2.05, 1.65, 9.2, 12, tr(sx, 2.0, 26.0), stone);
        m.add_torus(1.75, 0.16, 14, 6, tr(sx, 6.4, 26.0), gold);
        m.add_cone(2.15, 5.4, 12, tr(sx, 9.1, 26.0), agatha_roof);
        m.add_sphere(0.32, 8, 6, tr(sx, 11.9, 26.0), gold);
        m.add_box(Vec3::new(0.30, 0.88, 0.16), tr(sx, 3.5, 24.1), window_glow);
    }
    for sx in [-14.4f32, 14.4] {
        m.add_cylinder(1.50, 1.25, 6.8, 10, tr(sx, 0.9, 25.8), stone);
        m.add_cone(1.62, 3.8, 10, tr(sx, 6.1, 25.8), agatha_roof);
    }

    // Mason Order Northern Spiked Iron Citadel & Imperial War-Palace (Crimson Domes, Forge Chimneys & 4 Minarets!)
    m.add_box(Vec3::new(15.2, 1.85, 0.85), tr(0.0, -0.75, -26.5), stone_dark);
    for mx in (-14..=14).step_by(2) {
        m.add_cone(0.42, 1.10, 4, tr(mx as f32, 1.55, -26.5), frame);
    }
    m.add_cylinder(4.8, 4.2, 5.6, 16, tr(0.0, 0.7, -27.6), stone_dark);
    m.add_sphere(4.2, 18, 12, tr(0.0, 3.45, -27.6), mason_roof);
    m.add_torus(4.25, 0.20, 20, 6, tr(0.0, 3.55, -27.6), gold);
    m.add_cone(0.34, 2.5, 8, tr(0.0, 8.6, -27.6), gold);
    // Flanking Forge Chimneys glowing with molten ember heat!
    for sx in [-4.8f32, 4.8] {
        m.add_cylinder(1.35, 1.05, 7.4, 10, tr(sx, 1.4, -27.2), stone_dark);
        m.add_sphere(0.95, 10, 8, tr(sx, 5.3, -27.2), ember_forge);
    }
    for (mx, mz, mh) in [(-8.0f32, -25.4f32, 1.08f32), (8.0, -25.4, 1.08), (-14.2, -26.4, 0.90), (14.2, -26.4, 0.90)] {
        m.add_cylinder(0.76, 0.50, 11.8 * mh, 10, tr(mx, 2.9 * mh, mz), stone_dark);
        m.add_cone(0.68, 3.2 * mh, 10, tr(mx, 10.2 * mh, mz), mason_roof);
        m.add_torus(0.78, 0.16, 12, 6, tr(mx, 5.8 * mh, mz), gold);
        m.add_cylinder(0.66, 0.66, 0.42, 8, tr(mx, 6.05 * mh, mz), ember_forge);
    }

    // ==================== 5. SIEGE TREBUCHETS, PALISADES, HILLTOP KEEPS, WAR-CAMPS, FOREST & ALPS ====================
    for (tx, tz, yaw) in [
        (-17.4f32,  13.8f32, -0.58f32), ( 17.4,  13.8,  0.58),
        (-17.4,    -13.8,    -2.56),    ( 17.4, -13.8,  2.56),
    ] {
        m.add_box(Vec3::new(1.4, 0.20, 1.8), tf(Vec3::new(tx, -2.65, tz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE), timber);
        m.add_box(Vec3::new(0.16, 2.0, 0.16), tf(Vec3::new(tx - 0.85, -0.95, tz), Vec3::new(0.22, yaw, -0.18), Vec3::ONE), timber);
        m.add_box(Vec3::new(0.16, 2.0, 0.16), tf(Vec3::new(tx + 0.85, -0.95, tz), Vec3::new(0.22, yaw,  0.18), Vec3::ONE), timber);
        m.add_box(Vec3::new(0.16, 0.16, 2.95), tf(Vec3::new(tx, 0.72, tz), Vec3::new(-0.46, yaw, 0.0), Vec3::ONE), timber);
        m.add_box(Vec3::new(0.55, 0.55, 0.55), tr(tx, -1.2, tz - if tz > 0.0 { 0.8 } else { -0.8 }), stone_dark);
        m.add_sphere(0.48, 8, 6, tr(tx, 1.98, tz + if tz > 0.0 { 1.85 } else { -1.85 }), flame);
    }
    // Sharpened Timber Siege Palisades ringing the Outer War-Camps!
    for i in 0..24 {
        let ang = (i as f32 / 24.0) * TAU;
        if ang.sin().abs() > 0.88 && ang.cos().abs() < 0.25 {
            continue;
        }
        let r = 29.5;
        let (px, pz) = (ang.cos() * r, ang.sin() * r);
        for k in -1..=1 {
            let off = k as f32 * 0.55;
            let tx = px - ang.sin() * off;
            let tz = pz + ang.cos() * off;
            m.add_cylinder(0.12, 0.04, 1.85, 6, tf(Vec3::new(tx, -2.1, tz), Vec3::new(0.25 * ang.sin(), 0.0, -0.25 * ang.cos()), Vec3::ONE), timber);
        }
    }
    // 4 Distant Alpine Hilltop Signal Fortresses
    for (kx, kz, is_ag) in [(-35.0f32, 15.8f32, true), (35.0, 15.8, true), (-35.0, -15.8, false), (35.0, -15.8, false)] {
        m.add_cylinder(2.40, 1.95, 7.6, 10, tr(kx, 2.3, kz), stone);
        m.add_cone(2.50, 4.8, 10, tr(kx, 8.3, kz), if is_ag { agatha_roof } else { mason_roof });
        m.add_sphere(0.72, 8, 6, tr(kx, 11.1, kz), flame);
    }
    // 8 War-Camp Campfires + Sculpted Pavilions
    for (fx, fz, is_ag) in [
        (-11.8f32, 16.8f32, true), (11.8, 16.8, true), (-16.2, 19.5, true), (16.2, 19.5, true),
        (-11.8, -16.8, false), (11.8, -16.8, false), (-16.2, -19.5, false), (16.2, -19.5, false),
    ] {
        m.add_torus(0.72, 0.18, 10, 6, tr(fx, -2.72, fz), stone_dark);
        m.add_sphere(0.52, 8, 6, tr(fx, -2.20, fz), flame);
        let tx = fx + if fx < 0.0 { -2.3 } else { 2.3 };
        m.add_cylinder(1.62, 1.42, 1.42, 10, tr(tx, -2.02, fz), stone);
        m.add_cone(1.78, 2.05, 10, tr(tx, -0.35, fz), if is_ag { agatha_roof } else { mason_roof });
        m.add_sphere(0.24, 6, 4, tr(tx, 0.72, fz), gold);
    }
    // 48 Lush Multi-Tier Pine & Sunlit Oak Valley Groves with Timber Trunks!
    for i in 0..48 {
        let side = if i % 2 == 0 { -1.0f32 } else { 1.0 };
        let a = (if side > 0.0 { 0.0 } else { PI }) + (((i >> 1) as f32 / 24.0) - 0.5) * 2.1;
        let r = 27.5 + ((i * 7) % 14) as f32;
        let sc = 0.78 + ((i * 5) % 6) as f32 * 0.14;
        let (tx, tz) = (a.cos() * r, a.sin() * r);
        m.add_cylinder(0.26 * sc, 0.18 * sc, 2.0 * sc, 6, tr(tx, -2.0 + sc * 0.4, tz), timber);
        if i % 3 == 0 {
            // Sunlit Broadleaf Oak Canopy
            m.add_sphere(1.55 * sc, 8, 6, tr(tx, -0.3 + sc * 1.1, tz), pine_hi);
            m.add_sphere(1.15 * sc, 8, 6, tr(tx + 0.7 * sc, -0.6 + sc * 0.9, tz - 0.4 * sc), pine_dark);
        } else {
            // 3-Tier Alpine Cypress / Pine
            m.add_cone(1.32 * sc, 3.4 * sc, 7, tr(tx, -0.7 + sc * 0.5, tz), pine_dark);
            m.add_cone(1.02 * sc, 2.9 * sc, 7, tr(tx,  0.6 + sc * 0.8, tz), pine_hi);
            m.add_cone(0.68 * sc, 2.2 * sc, 7, tr(tx,  1.8 + sc * 1.0, tz), pine_hi);
        }
    }
    // 28 Stratified Snow-Capped Sunlit Alpine Mountain Peaks!
    for i in 0..28 {
        let a = (i as f32 / 28.0) * TAU + 0.10;
        let outer = i % 2 == 0;
        let r = if outer { 47.0 + ((i * 7) % 12) as f32 } else { 36.0 + ((i * 5) % 8) as f32 };
        let hs = (if outer { 1.18 } else { 0.70 }) + ((i * 11) % 6) as f32 * 0.12;
        let ws = (if outer { 1.26 } else { 0.90 }) + ((i * 5) % 5) as f32 * 0.12;
        let (px, py, pz) = (a.cos() * r, -2.6 + hs * 4.6, a.sin() * r);
        m.add_cone(7.6 * ws, 16.8 * hs, 7, tr(px, py, pz), rock);
        if outer {
            m.add_cone(2.85 * ws, 6.2 * hs, 7, tr(px, py + hs * 5.45, pz), snow);
        }
    }

    // ==================== 6. v6.0 GRAND CITADEL LANDMARKS: AVENUE STATUES, MOAT WAR-GALLEYS, WINDMILLS, VILLAGES, FORGES, ARMORY RACKS & WATERFALLS! ====================
    let marble_statue = [0.90, 0.89, 0.85, MAT_STONE_MASONRY];
    let obsidian_statue = [0.16, 0.17, 0.21, MAT_STEEL_GLINT];

    // 6a. 4 Ornate Courtyard Armory Weapon & Shield Racks right beside the Council Plaza (visible even zoomed in!)
    for (rx, rz, is_ag, yaw) in [
        (-7.4f32,  3.2f32, true,   0.45f32),
        ( 7.4,     3.2,    true,  -0.45),
        (-7.4,    -3.2,    false,  PI - 0.45),
        ( 7.4,    -3.2,    false,  PI + 0.45),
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

    // 6b. 8 Sculpted Heroic Knight & Warlord Avenue Statues on Pedestals lining South & North Approaches!
    for (sx, sz, is_ag, yaw) in [
        (-4.8f32,  9.8f32, true,  -0.35f32),
        ( 4.8,     9.8,    true,   0.35),
        (-4.8,    14.6,    true,  -0.35),
        ( 4.8,    14.6,    true,   0.35),
        (-4.8,    -9.8,    false,  PI + 0.35),
        ( 4.8,    -9.8,    false,  PI - 0.35),
        (-4.8,   -14.6,    false,  PI + 0.35),
        ( 4.8,   -14.6,    false,  PI - 0.35),
    ] {
        let base_y = if sz.abs() < 12.0 { -1.46 } else { -2.02 };
        let st_col = if is_ag { marble_statue } else { obsidian_statue };
        let st = tf(Vec3::new(sx, base_y, sz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE);
        // Carved Stone Pedestal Plinth + Gold Trim
        m.add_box(Vec3::new(0.76, 0.56, 0.76), st * tr(0.0, 0.56, 0.0), stone_dark);
        m.add_box(Vec3::new(0.84, 0.10, 0.84), st * tr(0.0, 1.14, 0.0), gold);
        // Heroic Armored Statue Body, Cape, Helm & Raised Greatsword!
        m.add_cylinder(0.26, 0.34, 1.05, 8, st * tr(0.0, 1.74, 0.0), st_col);
        m.add_sphere(0.32, 8, 6, st * tr(0.0, 2.38, 0.0), st_col);
        m.add_sphere(0.20, 8, 6, st * tr(0.0, 2.74, 0.0), st_col);
        m.add_cone(0.22, 0.36, 6, st * tr(0.0, 3.04, 0.0), gold);
        m.add_sword_blade(1.45, 0.085, 0.065, 0.032, st * tr(0.0, 2.25, 0.38), [0.92, 0.95, 1.0, MAT_DAMASCUS_BLADE]);
        m.add_box(Vec3::new(0.32, 0.05, 0.05), st * tr(0.0, 2.25, 0.38), gold);
        m.add_sphere(0.14, 7, 5, st * tr(0.0, 3.30, 0.0), if is_ag { crystal } else { ember_forge });
    }

    // 6c. 2 Moored Medieval War-Galleys / Longships with GPU-Wind Billowing Sails & Timber Docks in the Sapphire Moat!
    for (gx, gz, is_ag, yaw) in [
        ( 22.4f32, -2.5f32, true,  0.14f32),
        (-22.4,     2.5,    false, PI + 0.14),
    ] {
        let gt = tf(Vec3::new(gx, -2.82, gz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE);
        // Sculpted Dark Oak Hull + Raised Forecastle & Sterncastle + Gold Dragon/Lion Prow!
        m.add_box(Vec3::new(1.22, 0.54, 3.40), gt * tr(0.0, 0.28, 0.0), timber);
        m.add_cone(1.20, 2.2, 6, gt * tf(Vec3::new(0.0, 0.42, 4.3), Vec3::new(PI * 0.44, 0.0, 0.0), Vec3::ONE), timber);
        m.add_cone(1.10, 1.9, 6, gt * tf(Vec3::new(0.0, 0.46, -4.1), Vec3::new(-PI * 0.44, 0.0, 0.0), Vec3::ONE), timber);
        m.add_sphere(0.34, 7, 5, gt * tr(0.0, 1.15, 5.15), gold); // Gilded figurehead prow
        // Rows of Colorful Round Viking/Knight Shields along both gunwales!
        for k in -2..=2 {
            let sz = k as f32 * 1.15;
            for sx in [-1.26f32, 1.26] {
                m.add_cylinder(0.34, 0.34, 0.08, 8, gt * tf(Vec3::new(sx, 0.72, sz), Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE), if is_ag { agatha_roof } else { mason_roof });
                m.add_sphere(0.11, 6, 4, gt * tr(sx + sx.signum() * 0.06, 0.72, sz), gold);
            }
        }
        // Tall Main Mast + Yardarm + GPU-Wind Billowing Faction Square Sail!
        m.add_cylinder(0.14, 0.09, 5.8, 7, gt * tr(0.0, 3.1, 0.2), timber);
        m.add_cylinder(0.08, 0.08, 3.6, 6, gt * tf(Vec3::new(0.0, 4.8, 0.2), Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE), timber);
        m.add_flowing_cloak(
            3.2,
            3.0,
            2.9,
            0.32,
            !is_ag,
            gt * tr(0.0, 4.78, 0.28),
            if is_ag { banner_w } else { banner_b },
        );
        m.add_sphere(0.24, 7, 5, gt * tr(0.0, 6.1, 0.2), if is_ag { crystal } else { ember_forge });
        // Timber Pier Dock & Supply Crates on the Outer Moat Bank beside the ship
        let dock_x = gx + if gx > 0.0 { 3.1 } else { -3.1 };
        m.add_box(Vec3::new(2.2, 0.22, 1.5), tr(dock_x, -2.55, gz), timber);
        m.add_box(Vec3::new(0.45, 0.45, 0.45), tr(dock_x + 0.6, -1.95, gz - 0.5), timber);
        m.add_box(Vec3::new(0.38, 0.38, 0.38), tr(dock_x - 0.4, -2.02, gz + 0.6), gold);
    }

    // 6d. 2 Sunlit Medieval Windmill Towers on the Southern Hills (4-Blade Lattice Sails spin live in real time!)
    for (wx, wz, yaw) in [(-31.0f32, 22.0f32, 0.48f32), (31.5, 20.5, -0.52)] {
        let wt = tf(Vec3::new(wx, -2.86, wz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE);
        m.add_cylinder(2.2, 1.5, 6.4, 10, wt * tr(0.0, 3.2, 0.0), stone);
        m.add_cone(2.1, 2.6, 10, wt * tr(0.0, 7.6, 0.0), agatha_roof);
        m.add_box(Vec3::new(0.42, 0.72, 0.22), wt * tr(0.0, 3.1, 1.85), window_glow);
        m.add_sphere(0.42, 7, 5, wt * tr(0.0, 6.2, 1.75), timber);
    }

    // 6e. 4 Agatha Sunlit Highland Village Cottages (South) & 4 Mason Molten Forge Foundries (North)!
    for (cx, cz, yaw) in [
        (-24.5f32, 26.0f32, 0.35f32), (-19.5, 31.0, -0.22),
        ( 24.5,    26.0,   -0.35),    ( 19.5, 31.0,  0.22),
    ] {
        let ct = tf(Vec3::new(cx, -2.86, cz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE);
        m.add_box(Vec3::new(1.85, 1.35, 1.45), ct * tr(0.0, 1.35, 0.0), stone);
        m.add_cone(2.65, 2.35, 4, ct * tf(Vec3::new(0.0, 3.85, 0.0), Vec3::new(0.0, PI * 0.25, 0.0), Vec3::ONE), agatha_roof);
        m.add_box(Vec3::new(0.42, 0.50, 0.16), ct * tr(-0.7, 1.45, 1.48), window_glow);
        m.add_box(Vec3::new(0.42, 0.50, 0.16), ct * tr( 0.7, 1.45, 1.48), window_glow);
        m.add_box(Vec3::new(0.36, 1.80, 0.36), ct * tr(1.1, 3.55, -0.5), stone_dark);
    }
    for (fx, fz, yaw) in [
        (-24.5f32, -25.5f32, PI - 0.35f32), (-19.5, -30.5, PI + 0.25),
        ( 24.5,    -25.5,    PI + 0.35),    ( 19.5, -30.5, PI - 0.25),
    ] {
        let ft = tf(Vec3::new(fx, -2.86, fz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE);
        m.add_box(Vec3::new(2.05, 1.45, 1.65), ft * tr(0.0, 1.45, 0.0), stone_dark);
        m.add_cone(2.80, 2.15, 4, ft * tf(Vec3::new(0.0, 3.90, 0.0), Vec3::new(0.0, PI * 0.25, 0.0), Vec3::ONE), mason_roof);
        m.add_box(Vec3::new(0.95, 0.75, 0.18), ft * tr(0.0, 1.10, 1.68), ember_forge); // Glowing furnace mouth!
        m.add_cylinder(0.42, 0.32, 4.4, 7, ft * tr(1.2, 3.8, -0.6), stone_dark);
        m.add_sphere(0.42, 7, 5, ft * tr(1.2, 6.1, -0.6), ember_forge);
    }

    // 6f. 2 Alpine Mountain Waterfall Cascades tumbling shimmering sapphire water into the valley!
    for sx in [-1.0f32, 1.0] {
        let wx = sx * 37.0;
        let wz = sx * 4.5;
        m.add_box(Vec3::new(1.5, 6.4, 0.55), tf(Vec3::new(wx, 1.2, wz), Vec3::new(0.0, sx * 1.45, sx * 0.24), Vec3::ONE), water_c);
        m.add_sphere(2.2, 8, 5, tr(wx - sx * 2.2, -2.7, wz), [0.85, 0.96, 1.0, MAT_MATTE]); // Foaming splash pool
    }

    // 6g. 16 Mossy Granite Boulders & Flowering Meadow Bush Clusters framing the outer moat & approaches!
    let flower_gold = [0.96, 0.80, 0.28, MAT_MATTE];
    let flower_blue = [0.30, 0.70, 0.96, MAT_MATTE];
    let flower_red  = [0.92, 0.20, 0.24, MAT_MATTE];
    for i in 0..16 {
        let a = (i as f32 / 16.0) * TAU + 0.21;
        let r = 26.2 + ((i * 3) % 4) as f32 * 0.8;
        let (bx, bz) = (a.cos() * r, a.sin() * r);
        let sc = 0.65 + ((i * 7) % 5) as f32 * 0.16;
        m.add_sphere(0.85 * sc, 7, 5, tf(Vec3::new(bx, -2.55, bz), Vec3::ZERO, Vec3::new(1.3, 0.75, 1.1)), rock);
        m.add_sphere(0.68 * sc, 7, 5, tr(bx + 0.8 * sc, -2.42, bz + 0.5 * sc), pine_hi);
        m.add_sphere(0.24 * sc, 5, 4, tr(bx + 0.9 * sc, -1.95, bz + 0.6 * sc), if i % 2 == 0 { flower_gold } else { flower_blue });
    }

    // ==================== 7. v6.2 CLOSE-UP COURTYARD STORYTELLING (VISIBLE AT NORMAL CHESS ZOOM!) ====================
    // 7a. Ceremonial Stepped Stone Mounting Stairs & Royal Faction Carpet Runners leading up to the War-Table!
    for (sz, is_ag) in [(1.0f32, true), (-1.0f32, false)] {
        let carp = if is_ag { agatha_roof } else { mason_roof };
        for step in 0..4 {
            let f = step as f32;
            let sy = -0.82 - f * 0.17;
            let sr = 4.98 + f * 0.44;
            let sw = 2.05 + f * 0.22;
            m.add_box(Vec3::new(sw, 0.10, 0.28), tr(0.0, sy, sz * sr), stone);
            m.add_box(Vec3::new(1.10, 0.025, 0.30), tr(0.0, sy + 0.105, sz * sr), carp);
            for bx in [-1.14f32, 1.14] {
                m.add_box(Vec3::new(0.05, 0.028, 0.30), tr(bx, sy + 0.108, sz * sr), gold);
            }
        }
        // Flanking Low Carved Stair Balustrades with Golden Sphere Finials!
        for sx in [-2.35f32, 2.35] {
            m.add_box(Vec3::new(0.22, 0.36, 0.96), tr(sx, -1.06, sz * 5.65), stone_dark);
            m.add_sphere(0.18, 8, 6, tr(sx, -0.62, sz * 6.45), gold);
        }
    }

    // 7b. 4 Heraldic Courtyard Tournament Command Canopies right on the Council Terrace (framed at normal zoom!)
    for (tx, tz, is_ag, yaw) in [
        (-9.6f32,  5.8f32, true,   0.48f32),
        ( 9.6,     5.8,    true,  -0.48),
        (-9.6,    -5.8,    false,  PI - 0.48),
        ( 9.6,    -5.8,    false,  PI + 0.48),
    ] {
        let ct = tf(Vec3::new(tx, -1.46, tz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE);
        let roof_c = if is_ag { agatha_roof } else { mason_roof };
        // 4 Timber Corner Pavilion Posts + Carved Stone Bases
        for (px, pz) in [(-1.05f32, -0.85f32), (1.05, -0.85), (-1.05, 0.85), (1.05, 0.85)] {
            m.add_cylinder(0.075, 0.065, 2.15, 6, ct * tr(px, 1.08, pz), timber);
            m.add_box(Vec3::new(0.14, 0.10, 0.14), ct * tr(px, 0.10, pz), stone_dark);
        }
        // Gilded Canopy Eave Valance + Peaked Faction Pavilion Roof + Finial Orb!
        m.add_box(Vec3::new(1.18, 0.14, 0.98), ct * tr(0.0, 2.16, 0.0), roof_c);
        m.add_box(Vec3::new(1.20, 0.04, 1.00), ct * tr(0.0, 2.02, 0.0), gold);
        m.add_cone(1.62, 1.48, 4, ct * tf(Vec3::new(0.0, 2.98, 0.0), Vec3::new(0.0, PI * 0.25, 0.0), Vec3::ONE), roof_c);
        m.add_sphere(0.18, 7, 5, ct * tr(0.0, 3.78, 0.0), gold);
        // Back War-Table inside the Pavilion + Lantern!
        m.add_box(Vec3::new(0.75, 0.36, 0.38), ct * tr(0.0, 0.36, -0.35), timber);
        m.add_sphere(0.14, 6, 5, ct * tr(0.0, 0.86, -0.35), if is_ag { crystal } else { ember_forge });
    }

    // 7c. 8 Carved Stone Courtyard Pedestal Flower Urns ringing the Plaza Mosaic (r = 8.9)!
    for i in 0..8 {
        let a = (i as f32 / 8.0) * TAU + PI / 8.0;
        let (ux, uz) = (a.cos() * 8.9, a.sin() * 8.9);
        let bloom_c = if uz > 0.0 {
            if i % 2 == 0 { flower_gold } else { flower_blue }
        } else if i % 2 == 0 {
            flower_red
        } else {
            flower_gold
        };
        m.add_cylinder(0.36, 0.28, 0.42, 8, tr(ux, -1.25, uz), stone);
        m.add_cylinder(0.24, 0.48, 0.46, 10, tr(ux, -0.82, uz), stone_dark);
        m.add_torus(0.46, 0.055, 12, 5, tr(ux, -0.58, uz), gold);
        m.add_sphere(0.44, 8, 6, tr(ux, -0.36, uz), pine_hi);
        for k in 0..3 {
            let ba = (k as f32 / 3.0) * TAU + a;
            m.add_sphere(0.16, 6, 4, tr(ux + ba.cos() * 0.26, -0.10, uz + ba.sin() * 0.26), bloom_c);
        }
    }

    // 7d. 4 Courtyard Armorer Supply Clusters (Oak Barrels, Iron-Banded Crates & Forged Anvils beside the Weapon Racks!)
    for (ax, az, is_ag) in [(-8.3f32, 1.5f32, true), (8.3, 1.5, true), (-8.3, -1.5, false), (8.3, -1.5, false)] {
        // Oak Supply Barrel with Brass Hoops
        m.add_cylinder(0.28, 0.28, 0.68, 10, tr(ax, -1.12, az), timber);
        m.add_torus(0.29, 0.025, 10, 4, tr(ax, -1.28, az), gold);
        m.add_torus(0.29, 0.025, 10, 4, tr(ax, -0.96, az), gold);
        // Stacked Supply Crate + Iron Blacksmith Anvil on Oak Stump
        m.add_box(Vec3::new(0.32, 0.30, 0.32), tr(ax + if ax > 0.0 { 0.62 } else { -0.62 }, -1.16, az + 0.38), timber);
        let vx = ax - if ax > 0.0 { 0.52 } else { -0.52 };
        m.add_cylinder(0.22, 0.24, 0.42, 8, tr(vx, -1.25, az - 0.45), timber);
        m.add_box(Vec3::new(0.30, 0.14, 0.16), tr(vx, -0.92, az - 0.45), obsidian_statue);
        m.add_cone(0.11, 0.26, 6, tf(Vec3::new(vx + 0.34, -0.88, az - 0.45), Vec3::new(0.0, 0.0, -PI * 0.5), Vec3::ONE), obsidian_statue);
        m.add_sphere(0.12, 6, 4, tr(vx, -0.76, az - 0.45), if is_ag { crystal } else { ember_forge });
    }

    // 7e. 2 Cascading Stone Aqueduct Waterfall Spouts pouring from the East & West Roman Viaducts into the Sapphire Moat + 2 Moored Timber Rowboats!
    for sx in [-1.0f32, 1.0] {
        // Viaduct Waterfall Spillway pouring into the outer moat
        m.add_box(Vec3::new(0.85, 2.35, 0.45), tf(Vec3::new(sx * 26.2, -0.65, 0.0), Vec3::new(0.0, 0.0, sx * 0.32), Vec3::ONE), water_c);
        m.add_sphere(1.35, 8, 5, tr(sx * 24.8, -2.92, 0.0), [0.86, 0.97, 1.0, MAT_MATTE]);
        // Moored Wooden Supply Rowboat near each dock
        let rx = sx * 21.6;
        let rz = -sx * 7.8;
        let rt = tf(Vec3::new(rx, -2.92, rz), Vec3::new(0.0, sx * 0.65, 0.0), Vec3::ONE);
        m.add_box(Vec3::new(0.55, 0.22, 1.25), rt * tr(0.0, 0.12, 0.0), timber);
        m.add_cone(0.52, 0.85, 5, rt * tf(Vec3::new(0.0, 0.18, 1.62), Vec3::new(PI * 0.44, 0.0, 0.0), Vec3::ONE), timber);
        m.add_box(Vec3::new(0.46, 0.06, 0.18), rt * tr(0.0, 0.26, 0.0), gold);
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
        Vec3::new( s, 0.0, -s),
        Vec3::new( s, 0.0,  s),
        Vec3::new(-s, 0.0,  s),
        Vec3::Y,
        [1.0, 1.0, 1.0, 1.0],
    );
    m
}
