use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

use crate::chess_core::{Color, PieceKind};

// Material kinds encoded in Vertex.color[3] (drives PBR, GPU wind cloaks, glinting steel, marble tiles & water!)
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
        let seg_x = 8usize;
        let seg_y = 10usize;
        let cols = seg_x + 1;

        for side in [1.0f32, -1.0f32] {
            let base = self.vertices.len() as u32;
            for iy in 0..=seg_y {
                let hang = iy as f32 / seg_y as f32;
                let v = 1.0 - hang; // 1.0 top shoulder -> 0.0 hem
                for ix in 0..=seg_x {
                    let u = ix as f32 / seg_x as f32;
                    let nx = (u - 0.5) * 2.0;
                    let half_w = (top_w + (bot_w - top_w) * hang.powf(0.85)) * 0.5;
                    let x = nx * half_w;
                    let extra = if tattered && hang > 0.72 {
                        ((u * PI * 5.0).sin() * 0.045 - nx.abs() * 0.03) * ((hang - 0.72) / 0.28)
                    } else if !tattered && hang > 0.75 {
                        (1.0 - nx * nx) * 0.045 * ((hang - 0.75) / 0.25)
                    } else {
                        0.0
                    };
                    let y = -(hang * len + extra);
                    let arch_z = (1.0 - nx * nx) * (-curve_depth * (0.55 + hang * 0.65));
                    let drape_z = -hang * (0.065 + len * 0.14) + (nx * PI * 2.0).cos() * 0.015 * hang;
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
    cloth: [f32; 4],
    cloak: [f32; 4],
    gold: [f32; 4],
    blade: [f32; 4],
    core: [f32; 4],
    skin: [f32; 4],
}

fn faction_colors(color: Color) -> FactionColors {
    match color {
        Color::White => FactionColors {
            // AGATHA KNIGHTS — Gleaming Silver-Ivory Plate, Royal Cobalt Blue, Lion Gold & Sapphire Core
            body: [0.89, 0.91, 0.95, MAT_MATTE],
            armor: [0.80, 0.85, 0.92, MAT_STEEL_GLINT],
            cloth: [0.11, 0.34, 0.76, MAT_MATTE],
            cloak: [1.0, 1.0, 1.0, MAT_CLOAK_AGATHA],
            gold: [0.92, 0.74, 0.28, MAT_GOLD_GLINT],
            blade: [0.92, 0.96, 1.0, MAT_STEEL_GLINT],
            core: [0.28, 0.78, 1.0, MAT_EMISSIVE],
            skin: [0.90, 0.76, 0.64, MAT_MATTE],
        },
        Color::Black => FactionColors {
            // MASON ORDER — Blackened Forged Iron, Blood-Crimson, Burnished War-Bronze & Ember Core
            body: [0.17, 0.19, 0.24, MAT_MATTE],
            armor: [0.32, 0.35, 0.42, MAT_STEEL_GLINT],
            cloth: [0.70, 0.09, 0.13, MAT_MATTE],
            cloak: [1.0, 1.0, 1.0, MAT_CLOAK_MASON],
            gold: [0.88, 0.56, 0.22, MAT_GOLD_GLINT],
            blade: [0.72, 0.80, 0.92, MAT_STEEL_GLINT],
            core: [1.0, 0.24, 0.28, MAT_EMISSIVE],
            skin: [0.82, 0.64, 0.49, MAT_MATTE],
        },
    }
}

fn add_sculpted_plinth(m: &mut MeshData, radius: f32, height: f32, fc: &FactionColors) {
    m.add_lathe(
        &[
            (0.0, 0.0),
            (radius, 0.0),
            (radius + 0.012, height * 0.25),
            (radius - 0.015, height * 0.45),
            (radius - 0.038, height * 0.62),
            (radius - 0.018, height * 0.80),
            (radius - 0.056, height),
            (0.0, height + 0.004),
        ],
        24,
        Mat4::IDENTITY,
        fc.body,
    );
    // Double gilded crown collar + 12 octagonal relief studs
    m.add_torus(radius - 0.006, 0.019, 24, 8, tr(0.0, 0.024, 0.0), fc.gold);
    m.add_torus(radius - 0.044, 0.013, 24, 6, tr(0.0, height * 0.82, 0.0), fc.gold);
    for i in 0..12 {
        let a = (i as f32 / 12.0) * TAU;
        m.add_sphere(0.020, 6, 4, tr(a.cos() * (radius - 0.004), 0.026, a.sin() * (radius - 0.004)), fc.gold);
    }
}

fn add_humanoid_legs(m: &mut MeshData, hip_y: f32, sep: f32, fc: &FactionColors) {
    for sx in [-sep, sep] {
        m.add_cylinder(0.046, 0.055, hip_y * 0.52, 10, tr(sx, hip_y * 0.74, 0.0), fc.cloth);
        m.add_sphere(0.052, 8, 6, tr(sx, hip_y * 0.49, 0.016), fc.gold);
        m.add_cylinder(0.042, 0.046, hip_y * 0.48, 10, tr(sx, hip_y * 0.26, 0.0), fc.armor);
        m.add_box(Vec3::new(0.044, 0.028, 0.078), tr(sx, 0.135, 0.036), fc.armor);
    }
}

fn add_sculpted_head(m: &mut MeshData, y: f32, scale: f32, fc: &FactionColors) {
    m.add_sphere(0.098 * scale, 12, 10, tr(0.0, y + 0.018 * scale, 0.0), fc.skin);
    m.add_cylinder(0.058 * scale, 0.074 * scale, 0.08 * scale, 10, tr(0.0, y - 0.042 * scale, 0.012 * scale), fc.skin);
}

// Build complete, museum-grade sculpted Agatha Knight (White) or Mason Order (Black) 3D Warrior!
pub fn build_piece_mesh(kind: PieceKind, color: Color) -> MeshData {
    let mut m = MeshData::new();
    let fc = faction_colors(color);
    let is_w = color == Color::White;

    match kind {
        PieceKind::Pawn => {
            add_sculpted_plinth(&mut m, 0.34, 0.115, &fc);
            add_humanoid_legs(&mut m, 0.34, 0.082, &fc);
            // Armored cuirass + layered Gothic waist faulds + tabard + belt
            m.add_lathe(
                &[(0.0, 0.32), (0.165, 0.34), (0.16, 0.44), (0.215, 0.62), (0.19, 0.71), (0.11, 0.76), (0.0, 0.77)],
                20,
                Mat4::IDENTITY,
                if is_w { fc.armor } else { fc.body },
            );
            m.add_torus(0.18, 0.022, 20, 8, tr(0.0, 0.45, 0.0), fc.gold);
            m.add_torus(0.188, 0.015, 18, 6, tr(0.0, 0.38, 0.0), fc.armor);
            m.add_box(Vec3::new(0.082, 0.125, 0.022), tr(0.0, 0.35, 0.155), fc.cloth);
            // Flowing GPU-Wind Battle-Cloak pinned at shoulders!
            m.add_flowing_cloak(0.24, 0.40, 0.48, 0.075, !is_w, tr(0.0, 0.71, -0.145), fc.cloak);
            // Studded Pauldrons
            for sx in [-1.0f32, 1.0] {
                m.add_sphere(0.105, 12, 8, tf(Vec3::new(sx * 0.195, 0.66, 0.0), Vec3::new(0.0, 0.0, -sx * 0.42), Vec3::new(1.0, 0.75, 1.0)), fc.armor);
                if !is_w {
                    m.add_cone(0.024, 0.11, 6, tf(Vec3::new(sx * 0.225, 0.76, 0.0), Vec3::new(0.0, 0.0, -sx * 0.42), Vec3::ONE), fc.blade);
                }
            }
            add_sculpted_head(&mut m, 0.83, 0.96, &fc);

            if is_w {
                // AGATHA FOOTMAN: Wide Morion Kettle Helm + Gold Comb + Cross Heater Shield + Halberd!
                m.add_sphere(0.145, 16, 10, tr(0.0, 0.89, 0.0), fc.armor);
                m.add_cylinder(0.245, 0.152, 0.056, 20, tr(0.0, 0.885, 0.0), fc.armor);
                m.add_box(Vec3::new(0.016, 0.085, 0.135), tr(0.0, 1.01, 0.0), fc.gold);
                m.add_torus(0.154, 0.015, 18, 6, tr(0.0, 0.905, 0.0), fc.gold);
                // Heater shield with golden Agatha cross
                let sh_tf = tf(Vec3::new(-0.14, 0.48, 0.21), Vec3::new(-0.1, -0.22, 0.0), Vec3::ONE);
                m.add_box(Vec3::new(0.145, 0.195, 0.022), sh_tf, fc.cloth);
                m.add_box(Vec3::new(0.022, 0.165, 0.030), sh_tf, fc.gold);
                m.add_box(Vec3::new(0.120, 0.022, 0.030), sh_tf, fc.gold);
                m.add_sphere(0.034, 8, 6, sh_tf * tr(0.0, 0.0, 0.022), fc.core);
                // Halberd polearm
                m.add_cylinder(0.018, 0.015, 1.32, 8, tr(0.23, 0.68, 0.08), fc.gold);
                m.add_cone(0.030, 0.26, 4, tr(0.23, 1.44, 0.08), fc.blade);
                m.add_box(Vec3::new(0.016, 0.125, 0.11), tr(0.23, 1.24, 0.14), fc.blade);
                m.add_cone(0.022, 0.14, 4, tf(Vec3::new(0.23, 1.24, -0.02), Vec3::new(-PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.blade);
            } else {
                // MASON RAIDER / CORSAIR: Swept Tricorne Skull Hat + Flintlock Pistol + Broad Cutlass!
                m.add_sphere(0.128, 16, 10, tr(0.0, 0.92, 0.0), fc.body);
                m.add_cylinder(0.235, 0.175, 0.068, 16, tr(0.0, 0.945, 0.01), fc.body);
                m.add_torus(0.135, 0.016, 16, 6, tr(0.0, 0.94, 0.0), fc.gold);
                m.add_sphere(0.036, 8, 6, tr(0.0, 1.00, 0.165), fc.skin); // skull emblem
                m.add_cone(0.044, 0.24, 8, tf(Vec3::new(0.15, 1.10, -0.02), Vec3::new(-0.22, 0.0, -0.52), Vec3::ONE), fc.cloth);
                // Flintlock pistol in left hand
                m.add_cylinder(0.016, 0.022, 0.30, 8, tf(Vec3::new(-0.21, 0.56, 0.30), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.blade);
                m.add_box(Vec3::new(0.022, 0.036, 0.095), tr(-0.21, 0.53, 0.24), fc.gold);
                // Broad Mason Cutlass in right hand
                let sw_tf = tf(Vec3::new(0.25, 0.72, 0.19), Vec3::new(0.24, 0.22, -0.26), Vec3::ONE);
                m.add_cylinder(0.020, 0.018, 0.15, 8, sw_tf * tr(0.0, -0.14, 0.0), fc.cloth);
                m.add_sphere(0.052, 10, 8, sw_tf * tr(0.0, -0.05, 0.0), fc.gold);
                m.add_box(Vec3::new(0.016, 0.34, 0.045), sw_tf * tr(0.0, 0.28, 0.03), fc.blade);
            }
        }

        PieceKind::Rook => {
            if is_w {
                // AGATHA STONE FORTRESS TOWER: 4 Corner Turrets, Portcullis, Cannons & Wind-Fluttering Agatha Pennant!
                m.add_lathe(
                    &[(0.0, 0.0), (0.38, 0.0), (0.36, 0.10), (0.28, 0.22), (0.25, 0.80), (0.33, 0.94), (0.33, 1.08), (0.23, 1.08), (0.0, 0.98)],
                    24,
                    Mat4::IDENTITY,
                    fc.body,
                );
                m.add_torus(0.295, 0.022, 24, 8, tr(0.0, 0.88, 0.0), fc.gold);
                m.add_torus(0.32, 0.022, 24, 8, tr(0.0, 0.22, 0.0), fc.gold);
                // 4 Corner Turrets with Royal Agatha Blue Conical Spires
                for i in 0..4 {
                    let a = (i as f32 / 4.0) * TAU + PI * 0.25;
                    let (tx, tz) = (a.cos() * 0.26, a.sin() * 0.26);
                    m.add_cylinder(0.082, 0.072, 0.88, 12, tr(tx, 0.56, tz), fc.armor);
                    m.add_cone(0.095, 0.24, 12, tr(tx, 1.12, tz), fc.cloth);
                    m.add_sphere(0.028, 8, 6, tr(tx, 1.25, tz), fc.gold);
                }
                // 8 Crenellated Merlons + 4 Glowing Arrow Slits + Hanging Tapestries
                for i in 0..8 {
                    let a = (i as f32 / 8.0) * TAU;
                    let mt = tf(Vec3::new(a.cos() * 0.285, 1.15, a.sin() * 0.285), Vec3::new(0.0, -a, 0.0), Vec3::ONE);
                    m.add_box(Vec3::new(0.048, 0.085, 0.068), mt, fc.body);
                    m.add_box(Vec3::new(0.056, 0.018, 0.076), mt * tr(0.0, 0.09, 0.0), fc.gold);
                }
                for i in 0..4 {
                    let a = (i as f32 / 4.0) * TAU;
                    let st = tf(Vec3::new(a.cos() * 0.255, 0.58, a.sin() * 0.255), Vec3::new(0.0, -a, 0.0), Vec3::ONE);
                    m.add_box(Vec3::new(0.015, 0.11, 0.028), st, fc.core);
                }
                // Central Spear Flagpole + GPU-Wind Billowing Agatha Pennant!
                m.add_cylinder(0.016, 0.013, 0.58, 8, tr(0.0, 1.30, 0.0), fc.gold);
                m.add_cone(0.028, 0.11, 6, tr(0.0, 1.62, 0.0), fc.blade);
                m.add_flowing_cloak(0.18, 0.26, 0.34, 0.025, false, tf(Vec3::new(0.0, 1.52, -0.02), Vec3::new(0.15, 0.0, 0.0), Vec3::ONE), fc.cloak);
            } else {
                // MASON IRON SCYTHED WAR-CHARIOT: Spiked Bronze Wheels, Armored Driver & Crimson Standards!
                add_sculpted_plinth(&mut m, 0.38, 0.115, &fc);
                m.add_cylinder(0.042, 0.042, 0.74, 10, tf(Vec3::new(0.0, 0.42, 0.0), Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE), fc.armor);
                m.add_box(Vec3::new(0.23, 0.04, 0.28), tr(0.0, 0.46, 0.0), fc.body);
                // Spiked Armored Chariot Breastwork Cab
                m.add_cylinder(0.24, 0.255, 0.52, 16, tr(0.0, 0.72, 0.04), fc.armor);
                m.add_torus(0.255, 0.025, 18, 8, tr(0.0, 0.99, 0.04), fc.gold);
                m.add_box(Vec3::new(0.21, 0.17, 0.03), tr(0.0, 0.68, 0.26), fc.cloth);
                m.add_sphere(0.062, 8, 6, tr(0.0, 0.78, 0.285), fc.core);
                // Rolling Spoked Wheels with Scythe Blades
                for sx in [-0.32f32, 0.32] {
                    let wt = tf(Vec3::new(sx, 0.42, -0.02), Vec3::new(0.0, 0.0, PI * 0.5), Vec3::ONE);
                    m.add_torus(0.28, 0.036, 20, 8, wt, fc.gold);
                    for k in 0..4 {
                        let ang = (k as f32 / 4.0) * PI;
                        m.add_cylinder(0.015, 0.015, 0.54, 6, tf(Vec3::new(sx, 0.42, -0.02), Vec3::new(ang, 0.0, 0.0), Vec3::ONE), fc.gold);
                    }
                    m.add_cone(0.035, 0.26, 4, tf(Vec3::new(sx + sx.signum() * 0.12, 0.42, -0.02), Vec3::new(0.0, 0.0, -sx.signum() * PI * 0.5), Vec3::ONE), fc.blade);
                }
                // Armored Mason Driver inside cab + Flowing Tattered Cloak + Twin War-Standards!
                m.add_cylinder(0.11, 0.115, 0.28, 12, tr(0.0, 0.98, -0.04), fc.cloth);
                m.add_sphere(0.095, 12, 8, tr(0.0, 1.19, -0.04), fc.armor);
                m.add_cone(0.038, 0.18, 6, tr(0.0, 1.34, -0.04), fc.gold);
                m.add_flowing_cloak(0.24, 0.38, 0.44, 0.06, true, tr(0.0, 1.09, -0.15), fc.cloak);
                for sx in [-0.22f32, 0.22] {
                    m.add_cylinder(0.016, 0.014, 0.96, 8, tr(sx, 1.04, -0.18), fc.gold);
                    m.add_cone(0.034, 0.17, 4, tr(sx, 1.56, -0.18), fc.blade);
                    m.add_flowing_cloak(0.14, 0.19, 0.34, 0.02, true, tr(sx, 1.44, -0.20), fc.cloak);
                }
            }
        }

        PieceKind::Knight => {
            add_sculpted_plinth(&mut m, 0.37, 0.115, &fc);
            // Sculpted Armored Warhorse (barrel + 4 legs + crinet-armored neck + head + chamfron horn!)
            m.add_cylinder(0.155, 0.155, 0.46, 14, tf(Vec3::new(0.0, 0.50, 0.0), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.body);
            m.add_sphere(0.155, 12, 8, tr(0.0, 0.50, 0.22), if is_w { fc.armor } else { fc.body });
            m.add_sphere(0.155, 12, 8, tr(0.0, 0.50, -0.22), fc.body);
            // Caparison / Saddle Cloth
            m.add_box(Vec3::new(0.172, 0.125, 0.26), tr(0.0, 0.48, 0.01), fc.cloth);
            m.add_box(Vec3::new(0.178, 0.018, 0.27), tr(0.0, 0.36, 0.01), fc.gold);
            // 4 Warhorse legs & hooves
            for (lx, lz) in [(-0.10, 0.17), (0.10, 0.17), (-0.10, -0.17), (0.10, -0.17)] {
                m.add_cylinder(0.036, 0.044, 0.34, 8, tr(lx, 0.29, lz), fc.body);
                m.add_cylinder(0.042, 0.036, 0.055, 8, tr(lx, 0.135, lz), fc.armor);
            }
            // Neck with Overlapping Crinet Plates + Head + Horned Chamfron!
            m.add_cylinder(0.125, 0.088, 0.40, 12, tf(Vec3::new(0.0, 0.72, 0.22), Vec3::new(0.42, 0.0, 0.0), Vec3::ONE), fc.body);
            for k in 0..3 {
                let fy = 0.64 + k as f32 * 0.075;
                let fz = 0.20 + k as f32 * 0.032;
                m.add_torus(0.108 - k as f32 * 0.01, 0.017, 14, 6, tf(Vec3::new(0.0, fy, fz), Vec3::new(0.42, 0.0, 0.0), Vec3::ONE), if k == 2 { fc.gold } else { fc.armor });
            }
            m.add_box(Vec3::new(0.068, 0.076, 0.145), tf(Vec3::new(0.0, 0.88, 0.33), Vec3::new(0.38, 0.0, 0.0), Vec3::ONE), if is_w { fc.armor } else { fc.body });
            m.add_cone(0.022, 0.12, 4, tf(Vec3::new(0.0, 0.96, 0.38), Vec3::new(0.75, 0.0, 0.0), Vec3::ONE), fc.blade);

            // Mounted Rider + Flowing GPU-Wind Cavalry Cloak!
            m.add_cylinder(0.105, 0.118, 0.34, 14, tr(0.0, 0.85, -0.02), if is_w { fc.armor } else { fc.cloth });
            m.add_flowing_cloak(0.25, 0.44, 0.56, 0.085, !is_w, tf(Vec3::new(0.0, 0.99, -0.13), Vec3::new(0.24, 0.0, 0.0), Vec3::ONE), fc.cloak);

            if is_w {
                // AGATHA VANGUARD KNIGHT: Winged Greathelm + Sapphire Visor + Couched Tournament Lance!
                m.add_cylinder(0.095, 0.090, 0.18, 14, tr(0.0, 1.11, -0.01), fc.armor);
                m.add_sphere(0.092, 12, 8, tr(0.0, 1.19, -0.01), fc.gold);
                m.add_box(Vec3::new(0.072, 0.014, 0.024), tr(0.0, 1.12, 0.078), fc.core);
                for sx in [-1.0f32, 1.0] {
                    m.add_cone(0.032, 0.20, 4, tf(Vec3::new(sx * 0.115, 1.24, -0.03), Vec3::new(-0.22, 0.0, -sx * 0.55), Vec3::ONE), fc.gold);
                }
                // Tournament Jousting Lance + Vamplate Guard + Fluttering Agatha Pennon
                let l_tf = tf(Vec3::new(0.19, 1.02, 0.18), Vec3::new(0.45, 0.0, -0.05), Vec3::ONE);
                m.add_cylinder(0.030, 0.012, 1.24, 10, l_tf, fc.gold);
                m.add_cone(0.026, 0.24, 4, l_tf * tr(0.0, 0.72, 0.0), fc.blade);
                m.add_cone(0.078, 0.18, 12, l_tf * tr(0.0, -0.22, 0.0), fc.blade);
                m.add_box(Vec3::new(0.022, 0.165, 0.12), tr(-0.17, 0.86, 0.05), fc.cloth);
                m.add_box(Vec3::new(0.026, 0.12, 0.024), tr(-0.175, 0.86, 0.05), fc.gold);
            } else {
                // MASON DREAD CAVALRY / COSSACK: Horned Papakha + Gazyr Tubes + Curved Shashka Saber!
                add_sculpted_head(&mut m, 1.09, 0.90, &fc);
                m.add_cylinder(0.102, 0.108, 0.21, 14, tr(0.0, 1.22, -0.02), fc.armor);
                m.add_cone(0.088, 0.16, 10, tf(Vec3::new(0.04, 1.33, -0.05), Vec3::new(-0.45, 0.0, -0.35), Vec3::ONE), fc.cloth);
                for sx in [-1.0f32, 1.0] {
                    m.add_cone(0.026, 0.18, 5, tf(Vec3::new(sx * 0.115, 1.28, -0.01), Vec3::new(0.18, 0.0, -sx * 0.58), Vec3::ONE), fc.blade);
                }
                // Raised gleaming curved Shashka Cavalry Saber
                let s_tf = tf(Vec3::new(0.24, 1.18, 0.08), Vec3::new(0.16, 0.22, -0.32), Vec3::ONE);
                m.add_cylinder(0.020, 0.018, 0.15, 8, s_tf * tr(0.0, -0.08, 0.0), fc.gold);
                m.add_box(Vec3::new(0.018, 0.38, 0.046), s_tf * tr(0.0, 0.30, 0.03), fc.blade);
            }
        }

        PieceKind::Bishop => {
            add_sculpted_plinth(&mut m, 0.355, 0.115, &fc);
            add_humanoid_legs(&mut m, 0.34, 0.085, &fc);
            m.add_lathe(
                &[(0.0, 0.29), (0.255, 0.30), (0.20, 0.62), (0.23, 0.80), (0.18, 0.90), (0.11, 0.95), (0.0, 0.96)],
                22,
                Mat4::IDENTITY,
                fc.body,
            );
            m.add_flowing_cloak(0.29, 0.50, 0.65, 0.095, !is_w, tr(0.0, 0.90, -0.155), fc.cloak);

            if is_w {
                // AGATHA TEMPLAR CLERIC: Tall Cleft Mitre + Gold Stole + Gospel + Spiral Pastoral Crozier!
                m.add_box(Vec3::new(0.072, 0.26, 0.022), tr(0.0, 0.58, 0.195), fc.cloth);
                m.add_box(Vec3::new(0.018, 0.11, 0.020), tr(0.0, 0.70, 0.22), fc.gold);
                m.add_box(Vec3::new(0.072, 0.018, 0.020), tr(0.0, 0.73, 0.22), fc.gold);
                add_sculpted_head(&mut m, 1.00, 0.96, &fc);
                m.add_torus(0.146, 0.021, 20, 8, tr(0.0, 1.09, 0.0), fc.gold);
                m.add_cone(0.145, 0.42, 12, tr(0.0, 1.31, 0.04), fc.body);
                m.add_cone(0.140, 0.40, 12, tr(0.0, 1.30, -0.04), fc.cloth);
                m.add_sphere(0.048, 8, 6, tr(0.0, 1.25, 0.115), fc.core);
                // Crozier Staff
                m.add_cylinder(0.019, 0.016, 1.50, 10, tr(0.24, 0.84, 0.07), fc.gold);
                m.add_torus(0.095, 0.020, 16, 8, tf(Vec3::new(0.24, 1.58, 0.07), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.gold);
                m.add_sphere(0.045, 8, 6, tr(0.24, 1.58, 0.07), fc.core);
            } else {
                // MASON DARK INQUISITOR: Spiked Pauldrons, Iron Halo, Hooded Cowl, Glowing Crimson Eyes & Barbed Staff!
                m.add_torus(0.20, 0.022, 18, 8, tf(Vec3::new(0.0, 0.52, 0.0), Vec3::new(0.18, 0.0, 0.0), Vec3::ONE), fc.gold);
                for sx in [-1.0f32, 1.0] {
                    m.add_sphere(0.11, 10, 8, tr(sx * 0.22, 0.84, 0.0), fc.armor);
                    m.add_cone(0.026, 0.15, 4, tf(Vec3::new(sx * 0.27, 0.96, 0.0), Vec3::new(0.0, 0.0, -sx * 0.38), Vec3::ONE), fc.blade);
                }
                m.add_cylinder(0.25, 0.21, 0.055, 16, tr(0.0, 1.08, 0.0), fc.armor);
                m.add_cone(0.21, 0.50, 14, tf(Vec3::new(0.0, 1.33, -0.03), Vec3::new(-0.14, 0.0, 0.0), Vec3::ONE), fc.cloth);
                m.add_box(Vec3::new(0.058, 0.072, 0.024), tr(0.0, 1.01, 0.11), fc.armor);
                m.add_sphere(0.026, 8, 6, tr(-0.036, 1.03, 0.132), fc.core);
                m.add_sphere(0.026, 8, 6, tr( 0.036, 1.03, 0.132), fc.core);
                // Barbed Inquisitor Censer-Halberd Staff
                m.add_cylinder(0.020, 0.017, 1.56, 10, tr(0.24, 0.86, 0.07), fc.armor);
                m.add_torus(0.095, 0.019, 14, 8, tf(Vec3::new(0.24, 1.56, 0.07), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), fc.gold);
                m.add_cone(0.034, 0.26, 4, tr(0.24, 1.76, 0.07), fc.blade);
                m.add_sphere(0.056, 8, 6, tr(0.24, 1.56, 0.07), fc.core);
            }
        }

        PieceKind::Queen => {
            add_sculpted_plinth(&mut m, 0.385, 0.12, &fc);
            add_humanoid_legs(&mut m, 0.34, 0.09, &fc);
            m.add_lathe(
                &[(0.0, 0.28), (0.31, 0.30), (0.27, 0.50), (0.165, 0.75), (0.22, 0.96), (0.19, 1.06), (0.105, 1.14), (0.0, 1.15)],
                24,
                Mat4::IDENTITY,
                fc.body,
            );
            m.add_torus(0.185, 0.025, 22, 8, tr(0.0, 0.77, 0.0), fc.gold);
            m.add_sphere(0.054, 8, 6, tr(0.0, 0.96, 0.22), fc.core);
            // Grand Sweeping Royal GPU-Wind Cloak!
            m.add_flowing_cloak(0.34, 0.60, 0.86, 0.115, !is_w, tr(0.0, 1.08, -0.155), fc.cloak);
            add_sculpted_head(&mut m, 1.22, 0.98, &fc);

            if is_w {
                // AGATHA SOVEREIGN QUEEN: 8-Spire Arched Fleur Crown + Orb + Jeweled Scepter!
                m.add_torus(0.148, 0.024, 22, 8, tr(0.0, 1.33, 0.0), fc.gold);
                for i in 0..8 {
                    let a = (i as f32 / 8.0) * TAU;
                    m.add_cone(0.034, 0.22, 6, tf(Vec3::new(a.cos() * 0.148, 1.44, a.sin() * 0.148), Vec3::new(a.sin() * 0.25, 0.0, -a.cos() * 0.25), Vec3::ONE), fc.gold);
                    m.add_sphere(0.026, 8, 6, tr(a.cos() * 0.175, 1.55, a.sin() * 0.175), fc.body);
                }
                m.add_sphere(0.058, 8, 6, tr(0.0, 1.56, 0.0), fc.core);
                // Scepter & Sovereign Orb
                m.add_cylinder(0.020, 0.015, 1.34, 10, tr(0.26, 0.84, 0.08), fc.gold);
                m.add_sphere(0.062, 8, 6, tr(0.26, 1.52, 0.08), fc.core);
                m.add_sphere(0.078, 12, 8, tr(-0.22, 0.88, 0.15), fc.cloth);
                m.add_torus(0.080, 0.012, 16, 6, tr(-0.22, 0.88, 0.15), fc.gold);
            } else {
                // MASON DREAD EMPRESS KHATUN: Tall Horned Boqta Imperial Headdress + War-Dao + Buckler!
                m.add_torus(0.185, 0.042, 20, 8, tr(0.0, 1.09, 0.0), fc.armor);
                m.add_torus(0.140, 0.025, 18, 8, tr(0.0, 1.30, 0.0), fc.gold);
                m.add_cylinder(0.076, 0.12, 0.36, 14, tr(0.0, 1.48, 0.0), fc.cloth);
                m.add_box(Vec3::new(0.15, 0.052, 0.075), tr(0.0, 1.67, 0.0), fc.gold);
                m.add_cone(0.058, 0.28, 8, tr(0.0, 1.84, -0.02), fc.core);
                for sx in [-1.0f32, 1.0] {
                    m.add_cone(0.026, 0.18, 4, tf(Vec3::new(sx * 0.16, 1.72, 0.0), Vec3::new(0.0, 0.0, -sx * 0.45), Vec3::ONE), fc.blade);
                }
                // War-Dao Saber & Spiked Buckler
                let s_tf = tf(Vec3::new(0.26, 1.08, 0.12), Vec3::new(0.14, 0.22, -0.15), Vec3::ONE);
                m.add_cylinder(0.022, 0.018, 0.18, 8, s_tf * tr(0.0, -0.18, 0.0), fc.gold);
                m.add_box(Vec3::new(0.018, 0.42, 0.050), s_tf * tr(0.0, 0.30, 0.03), fc.blade);
                m.add_cylinder(0.155, 0.155, 0.032, 16, tf(Vec3::new(-0.24, 0.86, 0.16), Vec3::new(PI * 0.5, 0.0, 0.40), Vec3::ONE), fc.armor);
                m.add_sphere(0.048, 8, 6, tr(-0.25, 0.86, 0.185), fc.core);
            }
        }

        PieceKind::King => {
            add_sculpted_plinth(&mut m, 0.415, 0.128, &fc);
            add_humanoid_legs(&mut m, 0.36, 0.105, &fc);
            m.add_lathe(
                &[(0.0, 0.30), (0.30, 0.32), (0.22, 0.72), (0.295, 1.04), (0.27, 1.15), (0.145, 1.23), (0.0, 1.24)],
                24,
                Mat4::IDENTITY,
                fc.body,
            );
            m.add_torus(0.245, 0.028, 22, 8, tr(0.0, 0.76, 0.0), fc.gold);
            // Colossal Sweeping GPU-Wind Sovereign Cloak!
            m.add_flowing_cloak(0.39, 0.68, 0.98, 0.125, !is_w, tr(0.0, 1.17, -0.185), fc.cloak);
            for sx in [-1.0f32, 1.0] {
                m.add_sphere(0.14, 12, 8, tf(Vec3::new(sx * 0.275, 1.10, 0.0), Vec3::new(0.0, 0.0, -sx * 0.40), Vec3::new(1.15, 0.85, 1.15)), if is_w { fc.armor } else { fc.gold });
                if !is_w {
                    m.add_cone(0.034, 0.22, 4, tf(Vec3::new(sx * 0.32, 1.24, 0.0), Vec3::new(0.0, 0.0, -sx * 0.48), Vec3::ONE), fc.blade);
                }
            }
            add_sculpted_head(&mut m, 1.33, 1.12, &fc);

            if is_w {
                // AGATHA HIGH KING ARGON: Closed Imperial Crown + Cross Pattée + 2H Agatha Greatsword!
                m.add_torus(0.248, 0.050, 22, 10, tr(0.0, 1.16, 0.0), fc.body); // Ermine collar
                m.add_box(Vec3::new(0.024, 0.14, 0.024), tr(0.0, 0.95, 0.275), fc.gold);
                m.add_box(Vec3::new(0.10, 0.024, 0.024), tr(0.0, 0.97, 0.275), fc.gold);
                m.add_sphere(0.064, 8, 6, tr(0.0, 0.97, 0.285), fc.core);
                m.add_torus(0.186, 0.028, 24, 10, tr(0.0, 1.47, 0.0), fc.gold);
                for i in 0..8 {
                    let a = (i as f32 / 8.0) * TAU;
                    m.add_cone(0.032, 0.15, 5, tr(a.cos() * 0.184, 1.56, a.sin() * 0.184), fc.gold);
                }
                m.add_sphere(0.072, 12, 8, tr(0.0, 1.66, 0.0), fc.core);
                m.add_box(Vec3::new(0.030, 0.14, 0.024), tr(0.0, 1.84, 0.0), fc.gold);
                m.add_box(Vec3::new(0.115, 0.030, 0.024), tr(0.0, 1.87, 0.0), fc.gold);
                // Legendary Two-Handed Agatha Greatsword!
                let g_tf = tf(Vec3::new(0.30, 1.24, 0.20), Vec3::new(0.12, 0.18, -0.08), Vec3::ONE);
                m.add_cylinder(0.022, 0.020, 0.24, 8, g_tf * tr(0.0, -0.34, 0.0), fc.cloth);
                m.add_sphere(0.044, 10, 8, g_tf * tr(0.0, -0.47, 0.0), fc.gold);
                m.add_box(Vec3::new(0.18, 0.022, 0.026), g_tf * tr(0.0, -0.22, 0.0), fc.gold);
                m.add_box(Vec3::new(0.032, 0.48, 0.016), g_tf * tr(0.0, 0.24, 0.0), fc.blade);
                m.add_cone(0.036, 0.16, 4, g_tf * tr(0.0, 0.78, 0.0), fc.blade);
                m.add_box(Vec3::new(0.012, 0.34, 0.022), g_tf * tr(0.0, 0.24, 0.0), fc.core);
            } else {
                // MASON DREAD WARLORD MALRIC / SULTAN: Horned War-Crown/Kavuk + Sorguç Plume + Ember Kilij!
                m.add_torus(0.228, 0.054, 22, 10, tr(0.0, 1.15, 0.0), fc.armor);
                for fy in [0.84f32, 0.92, 1.00, 1.07] {
                    m.add_box(Vec3::new(0.115, 0.018, 0.024), tr(0.0, fy, 0.28), fc.gold);
                }
                m.add_sphere(0.24, 18, 12, tf(Vec3::new(0.0, 1.52, 0.0), Vec3::ZERO, Vec3::new(1.12, 0.86, 1.12)), fc.body);
                m.add_sphere(0.21, 18, 12, tf(Vec3::new(0.0, 1.67, 0.0), Vec3::ZERO, Vec3::new(1.04, 0.82, 1.04)), fc.cloth);
                m.add_torus(0.228, 0.032, 20, 8, tf(Vec3::new(0.0, 1.54, 0.0), Vec3::new(0.24, 0.0, 0.12), Vec3::ONE), fc.gold);
                m.add_cone(0.11, 0.19, 12, tr(0.0, 1.83, 0.0), fc.gold);
                m.add_sphere(0.070, 8, 6, tr(0.0, 1.59, 0.265), fc.core);
                m.add_cone(0.062, 0.36, 8, tf(Vec3::new(0.0, 1.90, 0.19), Vec3::new(-0.22, 0.0, 0.0), Vec3::ONE), fc.core);
                // Twin Dread Warlord Horns!
                for sx in [-1.0f32, 1.0] {
                    m.add_cone(0.032, 0.26, 5, tf(Vec3::new(sx * 0.23, 1.72, 0.04), Vec3::new(0.15, 0.0, -sx * 0.62), Vec3::ONE), fc.blade);
                }
                // Colossal Ember-Veined Imperial Kilij Greatsword!
                let k_tf = tf(Vec3::new(0.30, 1.20, 0.20), Vec3::new(0.16, 0.25, -0.22), Vec3::ONE);
                m.add_cylinder(0.024, 0.020, 0.20, 8, k_tf * tr(0.0, -0.30, 0.0), fc.cloth);
                m.add_box(Vec3::new(0.15, 0.022, 0.026), k_tf * tr(0.0, -0.19, 0.0), fc.gold);
                m.add_box(Vec3::new(0.036, 0.48, 0.018), k_tf * tr(0.02, 0.28, 0.0), fc.blade);
                m.add_box(Vec3::new(0.014, 0.32, 0.024), k_tf * tr(0.02, 0.28, 0.0), fc.core);
            }
        }
    }

    m
}

// 2-Tier Sculpted Chamfered Marble Chessboard Tile (1 mesh instanced 32x Light + 32x Dark!)
pub fn build_tile_mesh(is_light: bool) -> MeshData {
    let mut m = MeshData::new();
    let mat = if is_light { MAT_TILE_LIGHT } else { MAT_TILE_DARK };
    let col = [1.0, 1.0, 1.0, mat];
    let gold = [0.88, 0.70, 0.28, MAT_GOLD_GLINT];
    // Lower brass mounting plinth collar
    m.add_box(Vec3::new(0.485, 0.035, 0.485), tr(0.0, -0.065, 0.0), gold);
    // Main marble tile body
    m.add_box(Vec3::new(0.468, 0.052, 0.468), tr(0.0, -0.018, 0.0), col);
    // Crisp beveled top slab with exact 0..1 UVs for procedural filigree/compass shader
    let a = Vec3::new(-0.454, 0.038, -0.454);
    let b = Vec3::new( 0.454, 0.038, -0.454);
    let c = Vec3::new( 0.454, 0.038,  0.454);
    let d = Vec3::new(-0.454, 0.038,  0.454);
    m.push_quad(a, b, c, d, Vec3::Y, col);
    m
}

// Complete Sunlit Golden-Hour Chivalry Siege Valley + Ornate Gothic War-Table Frame + 4 GPU-Wind Banners
// (ALL merged into ONE single ultra-fast static mesh = 1 draw call at 120 FPS!)
pub fn build_chivalry_world_mesh() -> MeshData {
    let mut m = MeshData::new();

    let frame = [0.16, 0.19, 0.25, MAT_MATTE];
    let gold = [0.90, 0.72, 0.30, MAT_GOLD_GLINT];
    let stone = [0.58, 0.55, 0.50, MAT_MATTE]; // Warm sunlit medieval limestone!
    let stone_dark = [0.44, 0.42, 0.38, MAT_MATTE];
    let agatha_roof = [0.13, 0.36, 0.76, MAT_MATTE];
    let mason_roof = [0.72, 0.11, 0.15, MAT_MATTE];
    let meadow = [0.26, 0.38, 0.23, MAT_MATTE];
    let pine = [0.18, 0.39, 0.23, MAT_MATTE];
    let snow = [0.90, 0.93, 0.97, MAT_MATTE];
    let flame = [1.0, 0.76, 0.30, MAT_EMISSIVE];
    let window_glow = [1.0, 0.85, 0.48, MAT_EMISSIVE];
    let crystal = [0.40, 0.85, 1.0, MAT_EMISSIVE];
    let plaza_c = [1.0, 1.0, 1.0, MAT_PLAZA];
    let water_c = [1.0, 1.0, 1.0, MAT_WATER];
    let banner_w = [1.0, 1.0, 1.0, MAT_CLOAK_AGATHA];
    let banner_b = [1.0, 1.0, 1.0, MAT_CLOAK_MASON];

    // ==================== 1. ORNATE GOTHIC WAR-TABLE CHASSIS & BRASS ARCHES ====================
    m.add_box(Vec3::new(4.72, 0.20, 4.72), tr(0.0, -0.26, 0.0), frame);
    m.add_box(Vec3::new(4.32, 0.14, 4.32), tr(0.0, -0.58, 0.0), frame);
    m.add_cylinder(3.2, 5.4, 0.92, 16, tr(0.0, -1.16, 0.0), frame);
    // Glowing brass grout bed & double perimeter rails
    m.add_box(Vec3::new(4.06, 0.04, 4.06), tr(0.0, -0.10, 0.0), gold);
    for s in [-4.64f32, 4.64] {
        m.add_box(Vec3::new(4.68, 0.045, 0.05), tr(0.0, -0.06, s), gold);
        m.add_box(Vec3::new(0.05, 0.045, 4.68), tr(s, -0.06, 0.0), gold);
    }
    // 24 Gothic side relief brackets & brass studs
    for s in [-3.3f32, -2.2, -1.1, 1.1, 2.2, 3.3] {
        for side in [-4.68f32, 4.68] {
            m.add_sphere(0.055, 8, 6, tr(s, -0.03, side), gold);
            m.add_sphere(0.055, 8, 6, tr(side, -0.03, s), gold);
            m.add_torus(0.24, 0.035, 10, 6, tf(Vec3::new(s, -0.34, side), Vec3::new(PI * 0.5, 0.0, 0.0), Vec3::ONE), gold);
            m.add_torus(0.24, 0.035, 10, 6, tf(Vec3::new(side, -0.34, s), Vec3::new(PI * 0.5, PI * 0.5, 0.0), Vec3::ONE), gold);
        }
    }
    // 4 Corner Gothic Crystal Lanterns
    for (cx, cz) in [(-4.62, -4.62), (4.62, -4.62), (-4.62, 4.62), (4.62, 4.62)] {
        m.add_cylinder(0.42, 0.28, 0.44, 8, tr(cx, -0.12, cz), frame);
        m.add_torus(0.24, 0.028, 16, 6, tr(cx, 0.14, cz), gold);
        m.add_sphere(0.13, 8, 6, tr(cx, 0.46, cz), crystal);
        m.add_cone(0.065, 0.16, 6, tr(cx, 0.84, cz), gold);
    }
    // 4 Towering GPU-Wind Billowing Agatha & Mason Courtyard War-Banners!
    for (bx, bz, is_w, yaw) in [
        (-5.25f32,  4.25f32, true,   0.42f32),
        ( 5.25,     4.25,    true,  -0.42),
        (-5.25,    -4.25,    false,  PI - 0.42),
        ( 5.25,    -4.25,    false,  PI + 0.42),
    ] {
        m.add_cylinder(0.032, 0.024, 2.50, 8, tr(bx, 0.85, bz), gold);
        m.add_cylinder(0.018, 0.018, 0.62, 8, tf(Vec3::new(bx, 1.96, bz), Vec3::new(0.0, yaw, PI * 0.5), Vec3::ONE), gold);
        m.add_cone(0.055, 0.20, 6, tr(bx, 2.20, bz), gold);
        m.add_flowing_cloak(
            0.48,
            0.34,
            1.28,
            0.03,
            !is_w,
            tf(Vec3::new(bx, 1.94, bz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE),
            if is_w { banner_w } else { banner_b },
        );
    }

    // ==================== 2. GRAND SUNLIT COUNCIL TERRACE, VALLEY MEADOWS & RIVER MOAT ====================
    m.add_cylinder(12.8, 11.8, 0.58, 24, tr(0.0, -1.78, 0.0), stone);
    m.add_cylinder(19.6, 18.0, 0.96, 24, tr(0.0, -2.46, 0.0), stone_dark);
    m.add_ring(0.0, 11.74, 32, tr(0.0, -1.48, 0.0), plaza_c);
    // Sunlit Highland Valley Basin + Winding Sapphire Moat River Ring
    m.add_ring(25.2, 68.0, 40, tr(0.0, -2.86, 0.0), meadow);
    m.add_ring(18.6, 26.0, 48, tr(0.0, -3.08, 0.0), water_c);

    // 8 Colonnade Terrace Columns & 16 Perimeter Parapet Battlements
    for i in 0..8 {
        let a = (i as f32 / 8.0) * TAU + PI / 8.0;
        let (cx, cz) = (a.cos() * 12.1, a.sin() * 12.1);
        m.add_cylinder(0.40, 0.32, 3.2, 8, tr(cx, 0.25, cz), stone);
        m.add_box(Vec3::new(0.48, 0.14, 0.48), tr(cx, 1.92, cz), stone);
        m.add_sphere(0.22, 8, 6, tr(cx, 2.30, cz), gold);
    }
    for i in 0..16 {
        let a = (i as f32 / 16.0) * TAU;
        let wt = tf(Vec3::new(a.cos() * 17.6, -1.38, a.sin() * 17.6), Vec3::new(0.0, -a + PI * 0.5, 0.0), Vec3::ONE);
        m.add_box(Vec3::new(3.4, 0.62, 0.42), wt, stone);
    }

    // ==================== 3. CAUSEWAY BRIDGES, GATEHOUSES & EAST/WEST VIADUCTS ====================
    for sz in [-1.0f32, 1.0] {
        m.add_box(Vec3::new(2.8, 0.28, 4.4), tr(0.0, -2.24, sz * 21.0), stone);
        m.add_box(Vec3::new(0.24, 0.48, 4.4), tr(-2.75, -1.72, sz * 21.0), stone);
        m.add_box(Vec3::new(0.24, 0.48, 4.4), tr( 2.75, -1.72, sz * 21.0), stone);
        // Triumphal Causeway Gatehouse
        let gz = sz * 18.2;
        m.add_box(Vec3::new(0.90, 2.25, 0.95), tr(-3.45, 0.10, gz), stone);
        m.add_box(Vec3::new(0.90, 2.25, 0.95), tr( 3.45, 0.10, gz), stone);
        m.add_box(Vec3::new(3.65, 0.60, 0.90), tr(0.0, 1.95, gz), stone);
        m.add_box(Vec3::new(0.22, 0.30, 0.22), tr(-3.45, 1.2, gz - sz * 0.98), window_glow);
        m.add_box(Vec3::new(0.22, 0.30, 0.22), tr( 3.45, 1.2, gz - sz * 0.98), window_glow);
        // Bridge Torch Braziers
        for bz in [19.5f32, 23.0] {
            for bx in [-2.85f32, 2.85] {
                m.add_cylinder(0.32, 0.22, 1.45, 8, tr(bx, -1.0, sz * bz), stone);
                m.add_sphere(0.34, 8, 6, tr(bx, 0.05, sz * bz), flame);
            }
        }
    }
    // East & West Roman/Gothic Stone Viaducts + Signal Beacon Watchtowers
    for sx in [-1.0f32, 1.0] {
        let vx = sx * 27.5;
        m.add_box(Vec3::new(0.70, 0.50, 11.2), tr(vx, 1.35, 0.0), stone);
        for vz in [-8.8f32, -4.4, 0.0, 4.4, 8.8] {
            m.add_box(Vec3::new(0.58, 3.2, 0.58), tr(vx, -1.7, vz), stone);
        }
        for tz in [-11.5f32, 11.5] {
            m.add_cylinder(1.65, 1.25, 8.6, 8, tr(vx, 0.85, tz), stone);
            m.add_cylinder(1.40, 1.58, 0.95, 8, tr(vx, 5.25, tz), gold);
            m.add_sphere(0.76, 8, 6, tr(vx, 6.25, tz), flame);
        }
    }

    // ==================== 4. AGATHA SOUTH CATHEDRAL KEEP & MASON NORTH SPIKED CITADEL ====================
    // Agatha Knights Southern Gothic Castle Complex (Blue Spires + Warm Limestone + Rose Window)
    m.add_box(Vec3::new(14.0, 1.65, 0.72), tr(0.0, -0.85, 26.2), stone);
    m.add_box(Vec3::new(5.2, 2.6, 2.1), tr(0.0, 1.6, 28.4), stone);
    m.add_cone(2.7, 6.4, 8, tr(0.0, 7.2, 28.4), agatha_roof);
    m.add_sphere(0.92, 12, 8, tr(0.0, 2.2, 26.2), window_glow);
    for sx in [-7.0f32, 7.0] {
        m.add_cylinder(1.85, 1.55, 8.2, 10, tr(sx, 1.7, 25.8), stone);
        m.add_cone(1.98, 4.8, 10, tr(sx, 8.1, 25.8), agatha_roof);
        m.add_box(Vec3::new(0.24, 0.72, 0.14), tr(sx, 3.2, 24.1), window_glow);
    }
    for sx in [-13.8f32, 13.8] {
        m.add_cylinder(1.38, 1.15, 6.2, 8, tr(sx, 0.7, 25.5), stone);
        m.add_cone(1.48, 3.4, 8, tr(sx, 5.4, 25.5), agatha_roof);
    }

    // Mason Order Northern Spiked Citadel & Imperial Palace (Crimson Domes + 4 Minarets)
    m.add_box(Vec3::new(14.0, 1.65, 0.72), tr(0.0, -0.85, -26.2), stone_dark);
    m.add_cylinder(4.5, 4.0, 5.2, 14, tr(0.0, 0.5, -27.2), stone_dark);
    m.add_sphere(3.9, 16, 10, tr(0.0, 3.05, -27.2), mason_roof);
    m.add_cone(0.30, 2.0, 6, tr(0.0, 7.8, -27.2), gold);
    for (mx, mz, mh) in [(-7.6f32, -25.4f32, 1.0f32), (7.6, -25.4, 1.0), (-13.6, -26.4, 0.85), (13.6, -26.4, 0.85)] {
        m.add_cylinder(0.70, 0.46, 11.2 * mh, 10, tr(mx, 2.7 * mh, mz), stone_dark);
        m.add_cone(0.62, 2.9 * mh, 10, tr(mx, 9.6 * mh, mz), mason_roof);
        m.add_torus(0.74, 0.14, 12, 6, tr(mx, 5.4 * mh, mz), gold);
        m.add_cylinder(0.62, 0.62, 0.36, 8, tr(mx, 5.65 * mh, mz), window_glow);
    }

    // ==================== 5. 4 MEDIEVAL SIEGE TREBUCHETS, 4 HILLTOP KEEPS, CAMPFIRES & ALPS ====================
    for (tx, tz, yaw) in [
        (-17.2f32,  13.8f32, -0.58f32), ( 17.2,  13.8,  0.58),
        (-17.2,    -13.8,    -2.56),    ( 17.2, -13.8,  2.56),
    ] {
        m.add_box(Vec3::new(1.3, 0.18, 1.7), tf(Vec3::new(tx, -2.65, tz), Vec3::new(0.0, yaw, 0.0), Vec3::ONE), stone_dark);
        m.add_box(Vec3::new(0.15, 1.85, 0.15), tf(Vec3::new(tx - 0.85, -1.0, tz), Vec3::new(0.22, yaw, -0.18), Vec3::ONE), stone_dark);
        m.add_box(Vec3::new(0.15, 1.85, 0.15), tf(Vec3::new(tx + 0.85, -1.0, tz), Vec3::new(0.22, yaw,  0.18), Vec3::ONE), stone_dark);
        m.add_box(Vec3::new(0.14, 0.15, 2.75), tf(Vec3::new(tx, 0.65, tz), Vec3::new(-0.46, yaw, 0.0), Vec3::ONE), gold);
        m.add_sphere(0.45, 8, 6, tr(tx, 1.88, tz + if tz > 0.0 { 1.8 } else { -1.8 }), flame);
    }
    // 4 Distant Alpine Hilltop Signal Fortresses
    for (kx, kz, is_ag) in [(-34.5f32, 15.5f32, true), (34.5, 15.5, true), (-34.5, -15.5, false), (34.5, -15.5, false)] {
        m.add_cylinder(2.25, 1.85, 7.2, 8, tr(kx, 2.2, kz), stone);
        m.add_cone(2.35, 4.4, 8, tr(kx, 7.9, kz), if is_ag { agatha_roof } else { mason_roof });
        m.add_sphere(0.65, 8, 6, tr(kx, 10.5, kz), flame);
    }
    // 8 War-Camp Campfires + Siege Tents
    for (fx, fz, is_ag) in [
        (-11.8f32, 16.8f32, true), (11.8, 16.8, true), (-16.2, 19.5, true), (16.2, 19.5, true),
        (-11.8, -16.8, false), (11.8, -16.8, false), (-16.2, -19.5, false), (16.2, -19.5, false),
    ] {
        m.add_torus(0.68, 0.16, 10, 6, tr(fx, -2.72, fz), stone_dark);
        m.add_sphere(0.48, 8, 6, tr(fx, -2.22, fz), flame);
        let tx = fx + if fx < 0.0 { -2.2 } else { 2.2 };
        m.add_cylinder(1.55, 1.35, 1.35, 8, tr(tx, -2.05, fz), stone);
        m.add_cone(1.68, 1.9, 8, tr(tx, -0.45, fz), if is_ag { agatha_roof } else { mason_roof });
    }
    // Cypress & Pine Valley Groves
    for i in 0..36 {
        let side = if i % 2 == 0 { -1.0f32 } else { 1.0 };
        let a = (if side > 0.0 { 0.0 } else { PI }) + (((i >> 1) as f32 / 18.0) - 0.5) * 1.8;
        let r = 27.0 + ((i * 7) % 12) as f32;
        let sc = 0.78 + ((i * 5) % 5) as f32 * 0.14;
        let (tx, tz) = (a.cos() * r, a.sin() * r);
        m.add_cone(1.18 * sc, 3.9 * sc, 7, tr(tx, -0.5 + sc * 0.5, tz), pine);
        m.add_cone(0.85 * sc, 3.0 * sc, 7, tr(tx, 1.0 + sc * 0.8, tz), pine);
    }
    // 360-Degree Snow-Capped Sunlit Alpine Mountain Range!
    for i in 0..24 {
        let a = (i as f32 / 24.0) * TAU + 0.12;
        let outer = i % 2 == 0;
        let r = if outer { 45.0 + ((i * 7) % 10) as f32 } else { 35.0 + ((i * 5) % 7) as f32 };
        let hs = (if outer { 1.12 } else { 0.66 }) + ((i * 11) % 6) as f32 * 0.11;
        let ws = (if outer { 1.20 } else { 0.86 }) + ((i * 5) % 5) as f32 * 0.12;
        let (px, py, pz) = (a.cos() * r, -2.5 + hs * 4.5, a.sin() * r);
        m.add_cone(7.2 * ws, 16.0 * hs, 6, tr(px, py, pz), stone_dark);
        if outer {
            m.add_cone(2.55 * ws, 5.6 * hs, 6, tr(px, py + hs * 5.32, pz), snow);
        }
    }

    m
}

// Reusable VFX Unit Meshes (Shockwave Ring, Crescent Slash Arc, Legal Orb, Shard Octahedron, Square Highlight)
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
