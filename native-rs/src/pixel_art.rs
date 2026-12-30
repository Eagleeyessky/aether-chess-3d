// DIRECT 1-TO-1 PORT OF v4.3.0 src/scene/pixelSprites.js + src/scene/pixelBoard.js!
// Hand-crafted 64x88 4-frame historical Songs-of-Conquest HD-2D pixel-art warriors,
// 640x640 chiseled stone flagstone board, 1024x1024 courtyard + moat + faction causeways,
// and pixel diorama props (Agatha Gatehouse Keep, Mason Ottoman Palace, Pines, Oaks, Tents, Trebuchets, Flames, Banners)!

use crate::chess_core::{Color, PieceKind};

pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl RgbaImage {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            data: vec![0u8; (width * height * 4) as usize],
        }
    }

    #[inline]
    pub fn px(&mut self, x: i32, y: i32, col: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let idx = ((y as u32 * self.width + x as u32) * 4) as usize;
        if col[3] == 255 {
            self.data[idx..idx + 4].copy_from_slice(&col);
        } else if col[3] > 0 {
            let a = col[3] as u32;
            let inv = 255 - a;
            self.data[idx] = ((col[0] as u32 * a + self.data[idx] as u32 * inv) / 255) as u8;
            self.data[idx + 1] = ((col[1] as u32 * a + self.data[idx + 1] as u32 * inv) / 255) as u8;
            self.data[idx + 2] = ((col[2] as u32 * a + self.data[idx + 2] as u32 * inv) / 255) as u8;
            self.data[idx + 3] = (self.data[idx + 3] as u32 + ((255 - self.data[idx + 3] as u32) * a) / 255) as u8;
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, col: [u8; 4]) {
        if w <= 0 || h <= 0 {
            return;
        }
        for dy in 0..h {
            for dx in 0..w {
                self.px(x + dx, y + dy, col);
            }
        }
    }

    #[inline]
    pub fn hline(&mut self, x: i32, y: i32, len: i32, col: [u8; 4]) {
        self.rect(x, y, len, 1, col);
    }

    #[inline]
    pub fn vline(&mut self, x: i32, y: i32, len: i32, col: [u8; 4]) {
        self.rect(x, y, 1, len, col);
    }

    pub fn cyl_bar(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        hi: [u8; 4],
        mid_hi: [u8; 4],
        mid: [u8; 4],
        shade: [u8; 4],
        deep: [u8; 4],
    ) {
        if w <= 0 {
            return;
        }
        for i in 0..w {
            let t = if w > 1 { i as f32 / (w - 1) as f32 } else { 0.5 };
            let dither = ((x + i + y) & 1) == 0;
            let col = if t < 0.16 {
                hi
            } else if t < 0.28 {
                if dither { hi } else { mid_hi }
            } else if t < 0.48 {
                mid_hi
            } else if t < 0.60 {
                if dither { mid_hi } else { mid }
            } else if t < 0.78 {
                mid
            } else if t < 0.88 {
                if dither { mid } else { shade }
            } else if t < 0.95 {
                shade
            } else {
                deep
            };
            self.px(x + i, y, col);
        }
    }

    pub fn cloth_bar(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        hi: [u8; 4],
        mid: [u8; 4],
        dark: [u8; 4],
        fold_phase: f32,
    ) {
        if w <= 0 {
            return;
        }
        for i in 0..w {
            let t = if w > 1 { i as f32 / (w - 1) as f32 } else { 0.5 };
            let wave = ((i as f32) * 0.65 + fold_phase).sin();
            let dither = ((x + i + y) & 1) == 0;
            let col = if t < 0.22 || wave > 0.55 {
                if dither { hi } else { mid }
            } else if t > 0.78 || wave < -0.45 || (t > 0.62 && !dither) {
                dark
            } else {
                mid
            };
            self.px(x + i, y, col);
        }
    }

    pub fn apply_outline(&mut self, outline: [u8; 4]) {
        let w = self.width as i32;
        let h = self.height as i32;
        let src = self.data.clone();
        let is_opaque = |x: i32, y: i32| -> bool {
            if x < 0 || y < 0 || x >= w || y >= h {
                return false;
            }
            src[((y * w + x) * 4 + 3) as usize] > 24
        };
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                if src[idx + 3] > 24 {
                    continue;
                }
                if is_opaque(x - 1, y)
                    || is_opaque(x + 1, y)
                    || is_opaque(x, y - 1)
                    || is_opaque(x, y + 1)
                {
                    self.data[idx..idx + 4].copy_from_slice(&outline);
                }
            }
        }
    }

    pub fn blit(&mut self, src: &RgbaImage, ox: u32, oy: u32) {
        for y in 0..src.height {
            if oy + y >= self.height {
                break;
            }
            let sw = src.width.min(self.width.saturating_sub(ox));
            let s_off = (y * src.width * 4) as usize;
            let d_off = (((oy + y) * self.width + ox) * 4) as usize;
            let len = (sw * 4) as usize;
            self.data[d_off..d_off + len].copy_from_slice(&src.data[s_off..s_off + len]);
        }
    }
}

#[inline]
const fn hex(v: u32) -> [u8; 4] {
    [((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8, 255]
}

#[inline]
const fn hexa(v: u32, a: u8) -> [u8; 4] {
    [((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8, a]
}

struct SeededRng(u64);
impl SeededRng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1) % 2147483647)
    }
    fn next(&mut self) -> f32 {
        self.0 = (self.0 * 16807) % 2147483647;
        (self.0 - 1) as f32 / 2147483646.0
    }
}

#[derive(Clone, Copy)]
struct Pal {
    spec: [u8; 4],
    hi: [u8; 4],
    mid_hi: [u8; 4],
    mid: [u8; 4],
    shade: [u8; 4],
    deep: [u8; 4],
    cloth_h: [u8; 4],
    cloth: [u8; 4],
    cloth_d: [u8; 4],
    gold_s: [u8; 4],
    gold_hi: [u8; 4],
    gold: [u8; 4],
    gold_d: [u8; 4],
    steel_h: [u8; 4],
    steel: [u8; 4],
    steel_d: [u8; 4],
    skin_h: [u8; 4],
    skin: [u8; 4],
    skin_d: [u8; 4],
    wood_h: [u8; 4],
    wood: [u8; 4],
    wood_d: [u8; 4],
    fur_h: [u8; 4],
    fur: [u8; 4],
    fur_d: [u8; 4],
    gem_hi: [u8; 4],
    gem: [u8; 4],
    gem_d: [u8; 4],
    outline: [u8; 4],
}

const PAL_WHITE: Pal = Pal {
    spec: hex(0xffffff),
    hi: hex(0xf6f8fc),
    mid_hi: hex(0xdce5f2),
    mid: hex(0xb3c3db),
    shade: hex(0x7588a8),
    deep: hex(0x3f4c66),
    cloth_h: hex(0x4692ff),
    cloth: hex(0x1b5ce0),
    cloth_d: hex(0x0c2f7d),
    gold_s: hex(0xfff7bd),
    gold_hi: hex(0xffd24d),
    gold: hex(0xd99b24),
    gold_d: hex(0x825312),
    steel_h: hex(0xf5f9ff),
    steel: hex(0xb8cae2),
    steel_d: hex(0x637794),
    skin_h: hex(0xfad4b6),
    skin: hex(0xe3ad86),
    skin_d: hex(0xab7454),
    wood_h: hex(0xc28a52),
    wood: hex(0x8c5c32),
    wood_d: hex(0x57361b),
    fur_h: hex(0xf7efe0),
    fur: hex(0xd4c5ab),
    fur_d: hex(0x948470),
    gem_hi: hex(0xdcf7ff),
    gem: hex(0x36c2ff),
    gem_d: hex(0x0f66ad),
    outline: hex(0x0c111d),
};

const PAL_BLACK: Pal = Pal {
    spec: hex(0xffe0d6),
    hi: hex(0x4a4f5c),
    mid_hi: hex(0x30343e),
    mid: hex(0x1c1e26),
    shade: hex(0x101117),
    deep: hex(0x07070b),
    cloth_h: hex(0xf52e3a),
    cloth: hex(0xc4101c),
    cloth_d: hex(0x69060e),
    gold_s: hex(0xffe39c),
    gold_hi: hex(0xf28d2c),
    gold: hex(0xbf5b18),
    gold_d: hex(0x66290c),
    steel_h: hex(0xc9d4e8),
    steel: hex(0x6b7488),
    steel_d: hex(0x303542),
    skin_h: hex(0xe8ba96),
    skin: hex(0xc48e68),
    skin_d: hex(0x8a5a3c),
    wood_h: hex(0x8f5d34),
    wood: hex(0x5e381c),
    wood_d: hex(0x361e0e),
    fur_h: hex(0x4a342a),
    fur: hex(0x2e1e18),
    fur_d: hex(0x170e0b),
    gem_hi: hex(0xffd2cc),
    gem: hex(0xff2424),
    gem_d: hex(0x940a10),
    outline: hex(0x050508),
};

fn draw_gem(p: &mut RgbaImage, cx: i32, cy: i32, r: i32, pal: &Pal, f: usize) {
    p.rect(cx - r, cy - r, r * 2 + 1, r * 2 + 1, pal.gem_d);
    if r >= 1 {
        p.rect(cx - r + 1, cy - r + 1, (r * 2 - 1).max(1), (r * 2 - 1).max(1), pal.gem);
    }
    p.px(cx - (r - 1).max(0), cy - (r - 1).max(0), pal.gem_hi);
    if f == 1 {
        p.px(cx, cy - r - 1, pal.spec);
        p.px(cx - r - 1, cy, pal.gem_hi);
        p.px(cx + r + 1, cy, pal.gem_hi);
    }
}

fn draw_face(p: &mut RgbaImage, cx: i32, y_top: i32, pal: &Pal, beard: bool, mustache: bool, eye_patch: bool) {
    p.rect(cx - 5, y_top, 10, 9, pal.skin);
    p.rect(cx - 5, y_top, 3, 8, pal.skin_h);
    p.rect(cx + 3, y_top, 2, 9, pal.skin_d);
    p.px(cx - 2, y_top + 3, hex(0x17151c));
    p.px(cx + 2, y_top + 3, hex(0x17151c));
    if eye_patch {
        p.rect(cx + 1, y_top + 2, 3, 3, hex(0x111118));
        p.hline(cx - 5, y_top + 2, 10, hex(0x181822));
    }
    if mustache {
        p.rect(cx - 4, y_top + 6, 8, 2, pal.fur_d);
        p.px(cx - 5, y_top + 7, pal.fur);
        p.px(cx + 4, y_top + 7, pal.fur);
    }
    if beard {
        p.rect(cx - 5, y_top + 6, 10, 4, pal.fur);
        p.rect(cx - 3, y_top + 9, 6, 3, pal.fur_d);
        p.hline(cx - 2, y_top + 6, 4, pal.fur_h);
    }
}

fn draw_plinth(p: &mut RgbaImage, pal: &Pal, cx: i32, base_y: i32, hw: i32) {
    p.cyl_bar(cx - hw, base_y, hw * 2, pal.mid, pal.shade, pal.shade, pal.deep, pal.deep);
    p.cyl_bar(cx - hw, base_y - 1, hw * 2, pal.hi, pal.mid_hi, pal.mid, pal.shade, pal.deep);
    p.cyl_bar(cx - hw + 1, base_y - 2, hw * 2 - 2, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
    p.cyl_bar(cx - hw + 2, base_y - 3, hw * 2 - 4, pal.hi, pal.mid_hi, pal.mid, pal.shade, pal.deep);
    p.cyl_bar(cx - hw + 4, base_y - 4, hw * 2 - 8, pal.mid_hi, pal.mid, pal.shade, pal.deep, pal.deep);
}

fn draw_stride_boots(p: &mut RgbaImage, pal: &Pal, cx: i32, base_y: i32, frame: usize, c: [u8; 4], hi: [u8; 4], dk: [u8; 4]) {
    if frame < 2 {
        p.rect(cx - 8, base_y - 7, 5, 4, c);
        p.vline(cx - 8, base_y - 7, 4, hi);
        p.rect(cx + 3, base_y - 7, 5, 4, dk);
        p.vline(cx + 3, base_y - 7, 4, c);
        return;
    }
    let stride = if frame == 2 { -1 } else { 1 };
    let lx = cx - 5 + stride * 6;
    let ly = base_y - if stride < 0 { 8 } else { 6 };
    p.rect(lx - 3, ly, 6, 5, c);
    p.hline(lx - 3, ly, 6, hi);
    p.hline(lx - 3, ly + 4, 6, pal.outline);
    let rx = cx + 4 - stride * 6;
    let ry = base_y - if stride > 0 { 8 } else { 6 };
    p.rect(rx - 3, ry, 6, 5, dk);
    p.hline(rx - 3, ry, 6, c);
    p.hline(rx - 3, ry + 4, 6, pal.outline);
    let dx = cx - stride * 12;
    p.rect(dx, base_y - 4, 3, 2, pal.mid_hi);
    p.px(dx - stride * 2, base_y - 6, pal.hi);
}

fn draw_white_pawn(p: &mut RgbaImage, pal: &Pal, f: usize) {
    let cx = 31;
    let is_m = f >= 2;
    let stride = if f == 2 { -1 } else if f == 3 { 1 } else { 0 };
    let bob = stride;
    draw_plinth(p, pal, cx, 84, 16);
    draw_stride_boots(p, pal, cx, 84, f, pal.steel, pal.steel_h, pal.steel_d);

    for y in (65 + bob)..=(76 + bob) {
        let hw = 10 + ((y - (65 + bob)) as f32 * 0.24) as i32;
        p.cloth_bar(cx - hw, y, hw * 2, pal.cloth_h, pal.cloth, pal.cloth_d, 0.3 + stride as f32 * 0.5);
    }
    p.cyl_bar(cx - 11, 63 + bob, 22, pal.wood_h, pal.wood, pal.wood, pal.wood_d, pal.deep);
    p.rect(cx - 2, 62 + bob, 4, 4, pal.gold_hi);
    p.px(cx - 1, 63 + bob, pal.gold_s);

    for y in (47 + bob)..=(62 + bob) {
        p.cyl_bar(cx - 10, y, 20, pal.steel_h, pal.steel, pal.steel, pal.steel_d, pal.deep);
        if y % 4 == 0 { p.px(cx - 1, y, pal.spec); }
    }
    p.cyl_bar(cx - 14, 48 + bob, 6, pal.steel_h, pal.steel, pal.steel_d, pal.deep, pal.deep);
    p.cyl_bar(cx + 8, 48 + bob, 6, pal.steel, pal.steel_d, pal.steel_d, pal.deep, pal.deep);
    p.hline(cx - 8, 47 + bob, 16, pal.gold_hi);
    draw_face(p, cx, 37 + bob, pal, true, false, false);

    // Authentic 15th-century German Tail-Sallet Helmet (rounded skull + sweeping rear neck-tail + visor slit!)
    for y in (26 + bob)..=(34 + bob) {
        let hw = 6 + (y - (26 + bob)).min(5);
        p.cyl_bar(cx - hw, y, hw * 2, pal.steel_h, pal.steel, pal.steel, pal.steel_d, pal.deep);
    }
    p.cyl_bar(cx - 14, 34 + bob, 28, pal.steel_h, pal.steel_h, pal.steel, pal.steel_d, pal.deep);
    p.rect(cx - 16, 35 + bob, 7, 3, pal.steel); // Sweeping rear sallet lobster-tail!
    p.cyl_bar(cx - 13, 35 + bob, 26, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
    p.hline(cx - 3, 37 + bob, 8, pal.gem); // Sallet eye-slit
    p.cyl_bar(cx - 2, 23 + bob, 4, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);

    let sh_y = bob - stride;
    for y in (51 + sh_y)..=(72 + sh_y) {
        let hw = if y < 62 + sh_y { 9 } else { (9 - ((y - (61 + sh_y)) as f32 * 0.85) as i32).max(2) };
        p.cloth_bar(cx - 11 - hw, y, hw * 2, pal.cloth_h, pal.cloth, pal.cloth_d, 0.0);
        p.px(cx - 11 - hw, y, pal.gold_hi);
        p.px(cx - 12 + hw, y, pal.gold_d);
    }
    p.rect(cx - 13, 53 + sh_y, 3, 16, pal.gold_hi);
    p.rect(cx - 18, 58 + sh_y, 13, 3, pal.gold_hi);
    p.px(cx - 12, 59 + sh_y, pal.spec);

    let hx = cx + 16 + if is_m { stride * 2 } else { 0 };
    let hy = bob + if is_m { -2 + stride } else { 0 };
    p.vline(hx, 16 + hy, 62, pal.wood_h);
    p.vline(hx + 1, 16 + hy, 62, pal.wood_d);
    p.rect(hx - 1, 12 + hy, 4, 14, if f == 1 || is_m { pal.spec } else { pal.steel_h });
    for y in (20 + hy)..=(34 + hy) {
        let bw = 7 - ((y - (27 + hy)).abs() as f32 * 0.65) as i32;
        p.rect(hx + 2, y, bw, 1, if y < 27 + hy { pal.steel_h } else { pal.steel });
        p.px(hx + 2 + bw, y, if f == 1 || is_m { pal.spec } else { pal.steel_h });
    }
    p.rect(hx - 5, 25 + hy, 5, 3, pal.steel_d);
    p.rect(hx - 2, 34 + hy, 4, 3, pal.cloth_h);
}

fn draw_black_pawn(p: &mut RgbaImage, pal: &Pal, f: usize) {
    let cx = 31;
    let is_m = f >= 2;
    let stride = if f == 2 { -1 } else if f == 3 { 1 } else { 0 };
    let bob = stride;
    draw_plinth(p, pal, cx, 84, 16);
    draw_stride_boots(p, pal, cx, 84, f, hex(0x3b2416), hex(0x694328), hex(0x1f120b));

    for y in (63 + bob)..=(76 + bob) {
        let hw = 10 + ((y - (63 + bob)) as f32 * 0.28) as i32;
        p.cyl_bar(cx - hw, y, hw * 2, pal.mid_hi, pal.mid, pal.shade, pal.deep, pal.deep);
        p.rect(cx - 4, y, 8, 1, if y < 70 + bob { pal.cloth_d } else { hex(0x181a24) });
        p.px(cx - 5, y, pal.gold);
        p.px(cx + 4, y, pal.gold_d);
    }
    for y in (58 + bob)..=(63 + bob) {
        p.cloth_bar(cx - 11, y, 22, pal.cloth_h, pal.cloth, pal.cloth_d, 0.5 + stride as f32 * 0.6);
    }
    p.rect(cx - 13 - stride, 62 + bob, 5, 13, pal.cloth);
    p.rect(cx - 12 - stride, 62 + bob, 2, 12, pal.cloth_h);
    p.rect(cx - 3, 59 + bob, 6, 4, pal.gold_hi);
    p.px(cx - 2, 60 + bob, pal.gold_s);

    for y in (46 + bob)..=(58 + bob) {
        p.cyl_bar(cx - 10, y, 20, pal.mid_hi, pal.mid, pal.shade, pal.deep, pal.deep);
        let vw = (5 - ((y - (46 + bob)) as f32 * 0.35) as i32).max(2);
        p.rect(cx - vw, y, vw * 2, 1, if y % 2 == 0 { hex(0xefe3cc) } else { hex(0xcfbda0) });
        p.rect(cx - vw - 2, y, 2, 1, pal.cloth_h);
        p.rect(cx + vw, y, 2, 1, pal.cloth);
        let bx = cx - 8 + ((y - (46 + bob)) as f32 * 1.3) as i32;
        if bx >= cx - 9 && bx <= cx + 7 {
            p.rect(bx, y, 2, 1, pal.wood_h);
            if y == 52 + bob { p.rect(bx, y, 3, 2, pal.gold_s); }
        }
    }

    draw_face(p, cx, 36 + bob, pal, true, true, true);
    p.rect(cx - 7, 40 + bob, 2, 3, pal.gold_s);
    p.hline(cx - 8, 35 + bob, 16, pal.cloth_h);
    p.hline(cx - 8, 36 + bob, 16, pal.cloth);
    p.rect(cx - 11 - stride, 37 + bob, 3, 6, pal.cloth);

    // Swept Pirate Tricorne Hat + White Skull & Crossbones + Crimson Plume!
    for y in (21 + bob)..=(34 + bob) {
        let t = y - (21 + bob);
        let hw = if t < 5 { 8 + t } else if t < 10 { 13 + (t - 5) } else { 18 - (t - 10) / 2 };
        p.cyl_bar(cx - hw, y, hw * 2, pal.mid_hi, pal.mid, pal.shade, pal.deep, pal.deep);
    }
    p.hline(cx - 18, 29 + bob, 36, pal.gold_hi);
    p.hline(cx - 16, 34 + bob, 32, pal.gold);
    p.px(cx - 4, 25 + bob, hex(0xf5efe2)); p.px(cx + 4, 25 + bob, hex(0xf5efe2));
    p.px(cx - 4, 31 + bob, hex(0xf5efe2)); p.px(cx + 4, 31 + bob, hex(0xf5efe2));
    p.rect(cx - 3, 25 + bob, 7, 5, hex(0xffffff));
    p.rect(cx - 2, 30 + bob, 5, 2, hex(0xe6dcc8));
    p.px(cx - 2, 27 + bob, hex(0x0e0e14)); p.px(cx + 2, 27 + bob, hex(0x0e0e14));
    let fs = if f == 1 || f == 3 { 2 } else if f == 2 { -1 } else { 0 };
    p.rect(cx + 12 + fs, 13 + bob, 6, 13, pal.cloth_h);
    p.rect(cx + 15 + fs, 15 + bob, 5, 10, pal.cloth);
    p.rect(cx + 17 + fs, 11 + bob, 4, 5, pal.gem_hi);

    // Flintlock Pistol + Raised Curved Cutlass!
    let py = 50 + bob - stride;
    p.rect(cx - 15, py + 3, 5, 4, pal.cloth);
    p.rect(cx - 19, py + 3, 4, 6, pal.wood_h);
    p.rect(cx - 26, py + 1, 10, 3, pal.steel_h);
    p.hline(cx - 26, py + 3, 9, pal.wood);
    let sw_lift = if is_m { if stride > 0 { -4 } else { -2 } } else { 0 };
    for i in 0..27i32 {
        let bx = cx + 13 + ((i as f32 * 0.14).sin() * 5.0 + i as f32 * if is_m { 0.34 } else { 0.25 }).round() as i32;
        let by = 52 + bob + sw_lift - i;
        p.rect(bx, by, 4, 2, if i > 17 && (f == 1 || is_m) { pal.spec } else { pal.steel_h });
        p.px(bx + 3, by, pal.steel_d);
    }
    p.rect(cx + 10, 51 + bob + sw_lift, 7, 5, pal.gold_hi);
    p.hline(cx + 10, 51 + bob + sw_lift, 7, pal.gold_s);
}

fn draw_white_rook(p: &mut RgbaImage, pal: &Pal, f: usize) {
    let cx = 32;
    let is_m = f >= 2;
    let rmb = if f == 2 { -1 } else if f == 3 { 1 } else { 0 };
    draw_plinth(p, pal, cx, 84, 19);

    for y in (30 + rmb)..=79 {
        let hw = if y > 70 { 15 } else { 13 };
        p.cyl_bar(cx - hw, y, hw * 2, pal.hi, pal.mid_hi, pal.mid, pal.shade, pal.deep);
        if y % 6 == 0 {
            p.hline(cx - hw + 1, y, hw * 2 - 2, pal.deep);
        } else {
            let sh = ((y / 6) % 2) * 4;
            let mut bx = cx - hw + 4 + sh;
            while bx < cx + hw - 2 { p.px(bx, y, pal.deep); bx += 8; }
        }
    }
    for sx in [-1, 1] {
        let tx = cx + sx * 16;
        for y in (32 + rmb)..=78 {
            p.cyl_bar(tx - 4, y, 8, pal.hi, pal.mid_hi, pal.mid, pal.shade, pal.deep);
        }
        for y in (18 + rmb)..=(31 + rmb) {
            let hw = (((y - (17 + rmb)) as f32 * 0.42) as i32).max(1);
            p.cloth_bar(tx - hw, y, hw * 2, pal.cloth_h, pal.cloth, pal.cloth_d, 0.0);
        }
        p.px(tx, 16 + rmb, pal.gold_s);
    }
    p.cyl_bar(cx - 15, 29 + rmb, 30, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
    for mx in [cx - 12, cx - 3, cx + 6] {
        for y in (21 + rmb)..=(28 + rmb) {
            p.cyl_bar(mx, y, 6, pal.hi, pal.mid_hi, pal.mid, pal.shade, pal.deep);
        }
        p.hline(mx, 21 + rmb, 6, pal.gold_s);
    }
    p.vline(cx, 5 + rmb, 21, pal.gold_hi);
    let fw = if f == 1 || f == 3 { 1 } else if f == 2 { -1 } else { 0 };
    p.rect(cx + 1, 6 + rmb + fw, if is_m { 13 } else { 11 }, 7, pal.cloth);
    p.hline(cx + 1, 6 + rmb + fw, if is_m { 12 } else { 10 }, pal.cloth_h);
    p.rect(cx + 4, 8 + rmb + fw, 4, 3, pal.gold_hi);

    for y in (60 + rmb)..=79 {
        let gw = if y < 65 + rmb { 3 + (y - (60 + rmb)) } else { 7 };
        p.rect(cx - gw, y, gw * 2, 1, pal.deep);
    }
    for gx in [cx - 4, cx, cx + 4] { p.vline(gx, 62 + rmb, 17 - rmb, pal.steel); }
    p.hline(cx - 6, 68 + rmb, 12, pal.steel_d);
    p.hline(cx - 6, 74 + rmb, 12, pal.steel_d);
    p.rect(cx - 6, 42 + rmb, 3, 10, pal.deep); p.rect(cx - 5, 43 + rmb, 1, 8, pal.gem);
    p.rect(cx + 4, 42 + rmb, 3, 10, pal.deep); p.rect(cx + 5, 43 + rmb, 1, 8, pal.gem);
}

fn draw_black_rook(p: &mut RgbaImage, pal: &Pal, f: usize) {
    let cx = 32;
    let is_m = f >= 2;
    let bnc = if f == 2 { -1 } else if f == 3 { 1 } else { 0 };
    let spk = match f { 2 => 2, 3 => 4, 1 => 1, _ => 0 };
    draw_plinth(p, pal, cx, 84, 21);

    for sx in [-1, 1] {
        let wx = cx + sx * 19;
        let wy = 65;
        for dy in -14..=14i32 {
            p.rect(wx - 4, wy + dy, 8, 1, if dy.abs() > 10 { pal.gold_hi } else { pal.wood_d });
            p.px(wx - 4, wy + dy, pal.gold_s);
            p.px(wx + 3, wy + dy, pal.gold_d);
            if (dy + 20 + spk) % 5 == 0 { p.hline(wx - 3, wy + dy, 6, pal.gold_hi); }
        }
        let scx = if sx < 0 { wx - 10 } else { wx + 4 };
        p.rect(scx, wy - 2 + if is_m { bnc } else { 0 }, 7, 4, if f == 1 || is_m { pal.spec } else { pal.steel_h });
    }

    p.cyl_bar(cx - 17, 63 + bnc, 34, pal.gold_hi, pal.gold, pal.gold_d, pal.deep, pal.deep);
    for y in (36 + bnc)..=(68 + bnc) {
        let hw = if y < 44 + bnc { 14 } else if y > 60 + bnc { 15 } else { 13 };
        p.cyl_bar(cx - hw, y, hw * 2, pal.hi, pal.mid_hi, pal.mid, pal.shade, pal.deep);
        if y == 36 + bnc || y == 37 + bnc || y == 58 + bnc {
            p.cyl_bar(cx - hw, y, hw * 2, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
        }
    }
    for y in (40 + bnc)..=(63 + bnc) {
        let hw = if y > 56 + bnc { 9 - (y - (56 + bnc)) } else { 9 };
        p.cloth_bar(cx - hw, y, hw * 2, pal.cloth_h, pal.cloth, pal.cloth_d, 0.2);
    }
    draw_gem(p, cx, 49 + bnc, 3, pal, f & 1);
    p.cyl_bar(cx - 9, 32 + bnc, 18, pal.cloth_h, pal.cloth, pal.cloth_d, pal.deep, pal.deep);
    p.cyl_bar(cx - 6, 25 + bnc, 12, pal.steel_h, pal.steel, pal.steel_d, pal.deep, pal.deep);
    p.hline(cx - 4, 30 + bnc, 8, pal.gem);
    p.rect(cx - 1, 20 + bnc, 3, 6, pal.gold_hi);

    for sx in [-1, 1] {
        let lx = cx + sx * 13;
        p.vline(lx, 7 + bnc, 32, pal.gold_hi);
        p.rect(lx - 1, 4 + bnc, 3, 5, pal.steel_h);
        let fw = if f == 1 || f == 3 { 2 } else if f == 2 { -1 } else { 0 };
        let fx = if sx < 0 { lx - 9 + fw } else { lx + 1 + fw };
        p.rect(fx, 11 + bnc, 8, 13, pal.cloth);
        p.hline(fx, 11 + bnc, 8, pal.cloth_h);
        p.hline(fx, 23 + bnc, 8, pal.gold_hi);
    }
}

fn draw_white_knight(p: &mut RgbaImage, pal: &Pal, f: usize) {
    let cx = 31;
    let is_m = f >= 2;
    let bob = if f == 2 { -2 } else if f == 3 { 1 } else { 0 };
    draw_plinth(p, pal, cx, 84, 19);

    if f == 2 {
        p.rect(cx - 18, 63, 6, 13, pal.mid); p.rect(cx - 10, 66, 4, 12, pal.shade);
        p.rect(cx + 9, 62, 5, 13, pal.mid); p.rect(cx + 15, 58, 5, 12, pal.hi);
    } else if f == 3 {
        p.rect(cx - 11, 65, 5, 13, pal.mid); p.rect(cx - 4, 67, 4, 12, pal.shade);
        p.rect(cx + 3, 65, 5, 13, pal.mid); p.rect(cx + 9, 64, 4, 12, pal.hi);
    } else {
        p.rect(cx - 14, 65, 5, 14, pal.mid); p.rect(cx - 7, 67, 4, 12, pal.shade);
        p.rect(cx + 6, 65, 5, 14, pal.mid); p.rect(cx + 12, 62 - if f == 1 { 2 } else { 0 }, 4, 13, pal.hi);
    }

    for y in (50 + bob)..=(68 + bob) {
        let hw = if y < 56 + bob { 15 } else { 16 };
        p.cloth_bar(cx - hw, y, hw * 2, pal.cloth_h, pal.cloth, pal.cloth_d, 0.4);
    }
    p.hline(cx - 16, 67 + bob, 32, pal.gold_hi);
    p.hline(cx - 16, 68 + bob, 32, pal.gold_d);

    let hn = if is_m { if f == 2 { -2 } else { 1 } } else { 0 };
    for y in (36 + bob + hn)..=(52 + bob) {
        p.cyl_bar(cx + 7, y, 10, pal.hi, pal.mid_hi, pal.mid, pal.shade, pal.deep);
    }
    p.cyl_bar(cx + 11, 32 + bob + hn, 12, pal.steel_h, pal.steel, pal.steel_d, pal.deep, pal.deep);
    p.rect(cx + 16, 36 + bob + hn, 9, 6, pal.mid_hi);
    p.px(cx + 17, 35 + bob + hn, pal.gem_hi);
    p.rect(cx + 10, 28 + bob + hn, 3, 5, pal.hi);

    for y in (32 + bob)..=(50 + bob) {
        p.cyl_bar(cx - 8, y, 14, pal.steel_h, pal.steel, pal.steel, pal.steel_d, pal.deep);
    }
    for y in (38 + bob)..=(55 + bob) {
        let hw = if y < 48 + bob { 6 } else { (6 - (y - (48 + bob))).max(2) };
        p.cloth_bar(cx - 9 - hw, y, hw * 2, pal.cloth_h, pal.cloth, pal.cloth_d, 0.0);
    }
    p.rect(cx - 10, 40 + bob, 2, 12, pal.gold_hi);
    p.rect(cx - 14, 44 + bob, 10, 2, pal.gold_hi);

    for y in (19 + bob)..=(31 + bob) {
        p.cyl_bar(cx - 6, y, 11, pal.steel_h, pal.steel, pal.steel_d, pal.deep, pal.deep);
    }
    p.hline(cx - 2, 24 + bob, 7, pal.gem);
    p.hline(cx - 6, 19 + bob, 11, pal.gold_hi);
    let pf = if f == 1 || f == 3 { 1 } else if f == 2 { -1 } else { 0 };
    p.rect(cx - 14 - if is_m { 2 } else { 0 }, 17 + bob + pf, 10, 5, pal.cloth_h);
    p.rect(cx - 17 - if is_m { 3 } else { 0 }, 20 + bob + pf, 6, 6, pal.cloth);

    if is_m {
        for i in 0..34i32 {
            p.rect(cx - 4 + i, 42 + bob - (i as f32 * 0.45) as i32, 2, 2, if i > 29 { pal.spec } else { pal.gold_hi });
        }
        p.rect(cx + 14, 30 + bob + pf, 10, 6, pal.cloth_h);
    } else {
        p.vline(cx + 4, 5 + bob, 45, pal.gold_hi);
        p.vline(cx + 5, 5 + bob, 45, pal.gold_d);
        p.rect(cx + 3, 3 + bob, 3, 5, pal.spec);
        p.rect(cx - 6, 8 + bob + pf, 10, 6, pal.cloth_h);
        p.hline(cx - 6, 12 + bob + pf, 10, pal.gold_hi);
    }
}

fn draw_black_knight(p: &mut RgbaImage, pal: &Pal, f: usize) {
    let cx = 31;
    let is_m = f >= 2;
    let bob = if f == 2 { -2 } else if f == 3 { 1 } else { 0 };
    draw_plinth(p, pal, cx, 84, 19);

    if f == 2 {
        p.rect(cx - 18, 63, 6, 13, pal.shade); p.rect(cx - 10, 66, 4, 12, pal.deep);
        p.rect(cx + 9, 62, 5, 13, pal.shade); p.rect(cx + 15, 57, 5, 13, pal.mid_hi);
    } else if f == 3 {
        p.rect(cx - 11, 65, 5, 13, pal.shade); p.rect(cx - 4, 67, 4, 12, pal.deep);
        p.rect(cx + 3, 65, 5, 13, pal.shade); p.rect(cx + 9, 63, 4, 12, pal.mid_hi);
    } else {
        p.rect(cx - 14, 65, 5, 14, pal.shade); p.rect(cx - 6, 67, 4, 12, pal.deep);
        p.rect(cx + 7, 64, 5, 15, pal.shade); p.rect(cx + 13, 60 - if f == 1 { 2 } else { 0 }, 4, 14, pal.mid_hi);
    }
    for y in (51 + bob)..=(66 + bob) {
        p.cyl_bar(cx - 16, y, 31, pal.mid_hi, pal.mid, pal.shade, pal.deep, pal.deep);
    }
    for y in (49 + bob)..=(61 + bob) {
        p.cloth_bar(cx - 10, y, 18, pal.cloth_h, pal.cloth, pal.cloth_d, 0.3);
    }
    p.hline(cx - 10, 61 + bob, 18, pal.gold_hi);

    let hn = if is_m { if f == 2 { -2 } else { 1 } } else { 0 };
    for y in (37 + bob + hn)..=(52 + bob) {
        p.cyl_bar(cx + 8, y, 9, pal.mid_hi, pal.mid, pal.shade, pal.deep, pal.deep);
    }
    p.cyl_bar(cx + 12, 33 + bob + hn, 11, pal.mid_hi, pal.mid, pal.shade, pal.deep, pal.deep);
    p.rect(cx + 17, 37 + bob + hn, 8, 5, pal.mid);
    p.px(cx + 18, 36 + bob + hn, pal.gem_hi);

    for y in (32 + bob)..=(50 + bob) {
        p.cloth_bar(cx - 9, y, 15, pal.cloth_h, pal.cloth, pal.cloth_d, 0.2);
    }
    for bx in (cx - 6..=cx + 3).step_by(2) { p.vline(bx, 35 + bob, 6, pal.gold_hi); }
    draw_face(p, cx - 2, 23 + bob, pal, false, true, false);
    for y in (11 + bob)..=(23 + bob) {
        p.cyl_bar(cx - 9, y, 14, pal.fur_h, pal.fur, pal.fur, pal.fur_d, pal.deep);
    }
    let ff = if f == 1 || f == 3 { 1 } else if f == 2 { -1 } else { 0 };
    p.rect(cx - 13, 12 + bob + ff, 6, 8, pal.cloth_h);
    let sw_x = if is_m { if f == 2 { 3 } else { -1 } } else { 0 };
    for i in 0..24i32 {
        let sx = cx + 6 + sw_x + (i as f32 * 0.65 - (i as f32 * 0.14).sin() * 3.0).round() as i32;
        let sy = 31 + bob - i;
        p.rect(sx, sy, 3, 2, if (f == 1 || is_m) && i > 14 { pal.spec } else { pal.steel_h });
    }
    p.rect(cx + 4 + sw_x, 30 + bob, 5, 4, pal.gold_hi);
}

fn draw_white_bishop(p: &mut RgbaImage, pal: &Pal, f: usize) {
    let cx = 31;
    let is_m = f >= 2;
    let stride = if f == 2 { -1 } else if f == 3 { 1 } else { 0 };
    let bob = stride;
    draw_plinth(p, pal, cx, 84, 17);
    draw_stride_boots(p, pal, cx, 84, f, pal.wood, pal.wood_h, pal.wood_d);

    for y in (44 + bob)..=(76 + bob) {
        let hw = 10 + ((y - (44 + bob)) as f32 * 0.17) as i32;
        p.cyl_bar(cx - hw, y, hw * 2, pal.hi, pal.mid_hi, pal.mid, pal.shade, pal.deep);
    }
    for y in (44 + bob)..=(75 + bob) {
        p.cloth_bar(cx - 5, y, 10, pal.cloth_h, pal.cloth, pal.cloth_d, stride as f32 * 0.4);
        p.px(cx - 5, y, pal.gold_hi);
        p.px(cx + 4, y, pal.gold);
    }
    p.rect(cx - 1, 50 + bob, 3, 12, pal.gold_s);
    p.rect(cx - 4, 53 + bob, 9, 3, pal.gold_s);
    p.rect(cx - 15, 53 + bob - stride, 8, 11, pal.gold);
    p.rect(cx - 14, 54 + bob - stride, 6, 9, pal.cloth);
    draw_face(p, cx, 34 + bob, pal, false, false, false);

    p.cyl_bar(cx - 9, 32 + bob, 18, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
    for y in (13 + bob)..=(31 + bob) {
        let hw = (((y - (11 + bob)) as f32 * 0.55) as i32).clamp(1, 9);
        p.cyl_bar(cx - hw, y, hw * 2, pal.hi, pal.mid_hi, pal.mid, pal.shade, pal.deep);
    }
    p.vline(cx, 15 + bob, 17, pal.gold_hi);
    p.hline(cx - 4, 22 + bob, 9, pal.gold_hi);
    draw_gem(p, cx, 22 + bob, 1, pal, f & 1);

    let sx = cx + 16 + if is_m { stride * 2 } else { 0 };
    let sy = bob + if is_m { -1 } else { 0 };
    p.vline(sx, 18 + sy, 60, pal.gold_hi);
    p.vline(sx + 1, 18 + sy, 60, pal.gold_d);
    p.rect(sx - 4, 9 + sy, 10, 3, pal.gold_s);
    p.rect(sx + 4, 11 + sy, 3, 7, pal.gold_hi);
    p.rect(sx - 5, 11 + sy, 3, 6, pal.gold_hi);
    p.rect(sx - 3, 15 + sy, 6, 3, pal.gold);
    draw_gem(p, sx, 13 + sy, 1, pal, f & 1);
}

fn draw_black_bishop(p: &mut RgbaImage, pal: &Pal, f: usize) {
    let cx = 31;
    let is_m = f >= 2;
    let stride = if f == 2 { -1 } else if f == 3 { 1 } else { 0 };
    let bob = stride;
    draw_plinth(p, pal, cx, 84, 17);
    draw_stride_boots(p, pal, cx, 84, f, pal.steel_d, pal.steel, pal.deep);

    for y in (42 + bob)..=(76 + bob) {
        let hw = 10 + ((y - (42 + bob)) as f32 * 0.18) as i32;
        p.cyl_bar(cx - hw, y, hw * 2, pal.mid_hi, pal.mid, pal.shade, pal.deep, pal.deep);
        if y > 46 + bob { p.rect(cx - 4, y, 8, 1, if y % 2 == 0 { pal.cloth } else { pal.cloth_d }); }
    }
    p.rect(cx - 1, 49 + bob, 3, 14, pal.gold_hi);
    p.rect(cx - 6, 53 + bob, 13, 3, pal.gold_hi);
    for y in (33 + bob)..=(44 + bob) {
        let hw = 11 + (((44 + bob - y) as f32) * 0.3) as i32;
        p.cloth_bar(cx - hw, y, hw * 2, pal.cloth_h, pal.cloth, pal.cloth_d, 0.0);
    }
    // Austere Draped Obsidian Monastic Hood/Cowl with Crimson-Gold Hem (replaces pointy traffic-cone hat!)
    p.rect(cx - 6, 29 + bob, 12, 11, hex(0x06060b));
    p.rect(cx - 4, 33 + bob, 3, 2, if f == 1 || is_m { pal.spec } else { pal.gem });
    p.rect(cx + 2, 33 + bob, 3, 2, if f == 1 || is_m { pal.spec } else { pal.gem });
    for y in (19 + bob)..=(31 + bob) {
        let t = (y - (19 + bob)) as f32 / 12.0;
        let hw = (5.0 + (t * std::f32::consts::PI * 0.65).sin() * 7.5).round() as i32;
        p.cyl_bar(cx - hw, y, hw * 2, pal.mid_hi, pal.mid, pal.shade, pal.deep, pal.deep);
        if y >= 29 + bob {
            p.px(cx - hw, y, pal.cloth_h);
            p.px(cx + hw - 1, y, pal.cloth_h);
        }
    }
    p.hline(cx - 10, 31 + bob, 20, pal.cloth_h);
    p.hline(cx - 9, 32 + bob, 18, pal.gold);
    let sx = cx + 16 + if is_m { stride * 2 } else { 0 };
    let sy = bob + if is_m { -1 } else { 0 };
    p.vline(sx, 19 + sy, 59, pal.steel);
    p.vline(sx + 1, 19 + sy, 59, pal.steel_d);
    p.rect(sx - 5, 16 + sy, 11, 3, pal.gold_hi);
    p.rect(sx - 1, 6 + sy, 3, 12, pal.steel_h);
    p.rect(sx - 4, 10 + sy, 9, 2, pal.steel_h);
    draw_gem(p, sx, 14 + sy, 2, pal, f & 1);
}

fn draw_white_queen(p: &mut RgbaImage, pal: &Pal, f: usize) {
    let cx = 32;
    let is_m = f >= 2;
    let stride = if f == 2 { -1 } else if f == 3 { 1 } else { 0 };
    let bob = stride;
    draw_plinth(p, pal, cx, 84, 18);
    draw_stride_boots(p, pal, cx, 84, f, pal.gold, pal.gold_hi, pal.gold_d);

    for y in (48 + bob)..=(76 + bob) {
        let hw = 9 + ((y - (48 + bob)) as f32 * 0.30) as i32;
        p.cloth_bar(cx - hw, y, hw * 2, pal.cloth_h, pal.cloth, pal.cloth_d, 0.3 + stride as f32 * 0.5);
        let iw = ((hw as f32 * 0.42) as i32).max(3);
        p.cyl_bar(cx - iw, y, iw * 2, pal.hi, pal.mid_hi, pal.mid, pal.shade, pal.deep);
    }
    p.cyl_bar(cx - 10, 48 + bob, 20, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
    for y in (39 + bob)..=(47 + bob) {
        p.cyl_bar(cx - 11, y, 22, pal.fur_h, pal.fur, pal.fur, pal.fur_d, pal.deep);
    }
    draw_gem(p, cx, 44 + bob, 2, pal, f & 1);
    p.rect(cx - 8, 27 + bob, 16, 13, pal.gold);
    draw_face(p, cx, 28 + bob, pal, false, false, false);

    p.cyl_bar(cx - 10, 24 + bob, 20, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
    p.cyl_bar(cx - 9, 21 + bob, 18, pal.gold_hi, pal.gold, pal.gold, pal.gold_d, pal.deep);
    for (ox, h) in [(-9, 8), (-4, 11), (0, 14), (4, 11), (9, 8)] {
        p.rect(cx + ox - 1, 21 + bob - h, 3, h, pal.gold_hi);
        p.px(cx + ox, 20 + bob - h, pal.spec);
    }
    draw_gem(p, cx, 22 + bob, 1, pal, f & 1);

    let sx = cx + 16 + if is_m { stride * 2 } else { 0 };
    p.vline(sx, 18 + bob, 58, pal.gold_hi);
    draw_gem(p, sx, 16 + bob, 2, pal, f & 1);
    p.rect(cx - 18, 49 + bob - stride, 7, 7, pal.gold_hi);
    p.rect(cx - 16, 44 + bob - stride, 3, 5, pal.gold_s);
}

fn draw_black_queen(p: &mut RgbaImage, pal: &Pal, f: usize) {
    let cx = 32;
    let is_m = f >= 2;
    let stride = if f == 2 { -1 } else if f == 3 { 1 } else { 0 };
    let bob = stride;
    draw_plinth(p, pal, cx, 84, 18);
    draw_stride_boots(p, pal, cx, 84, f, pal.fur, pal.fur_h, pal.fur_d);

    for y in (44 + bob)..=(76 + bob) {
        let hw = 10 + ((y - (44 + bob)) as f32 * 0.25) as i32;
        p.cloth_bar(cx - hw, y, hw * 2, pal.cloth_h, pal.cloth, pal.cloth_d, 0.4 + stride as f32 * 0.5);
        if y % 6 == 0 { p.hline(cx - hw + 3, y, hw * 2 - 6, pal.gold); }
    }
    p.cyl_bar(cx - 11, 52 + bob, 22, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
    p.cyl_bar(cx - 13, 41 + bob, 26, pal.fur_h, pal.fur, pal.fur, pal.fur_d, pal.deep);
    draw_gem(p, cx, 46 + bob, 2, pal, f & 1);
    draw_face(p, cx, 31 + bob, pal, false, false, false);

    p.cyl_bar(cx - 8, 28 + bob, 16, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
    for y in (13 + bob)..=(27 + bob) {
        let hw = if y < 18 + bob { 9 } else { 5 + ((27 + bob - y) as f32 * 0.25) as i32 };
        p.cloth_bar(cx - hw, y, hw * 2, pal.cloth_h, pal.cloth, pal.cloth_d, 0.0);
        p.px(cx - hw, y, pal.gold_hi);
        p.px(cx + hw - 1, y, pal.gold);
    }
    p.cyl_bar(cx - 12, 12 + bob, 24, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
    draw_gem(p, cx, 13 + bob, 2, pal, f & 1);
    let pf = if f == 1 || f == 3 { 2 } else if f == 2 { -1 } else { 0 };
    p.rect(cx - 2 + pf, 4 + bob, 5, 8, hex(0x38e8c8));
    p.rect(cx - 1 + pf, 3 + bob, 3, 4, hex(0xd9fff8));

    let sw_lift = if is_m { if stride > 0 { -3 } else { -1 } } else { 0 };
    for i in 0..29i32 {
        let bx = cx + 15 + if is_m { stride } else { 0 } + ((i as f32 * 0.12).sin() * 4.0).round() as i32;
        let by = 56 + bob + sw_lift - i;
        let bw = if i > 18 { 5 } else { 3 };
        p.rect(bx, by, bw, 2, if (f == 1 || is_m) && i > 17 { pal.spec } else { pal.steel_h });
    }
    p.rect(cx + 13 + if is_m { stride } else { 0 }, 56 + bob + sw_lift, 7, 3, pal.gold_s);
}

fn draw_white_king(p: &mut RgbaImage, pal: &Pal, f: usize) {
    let cx = 32;
    let is_m = f >= 2;
    let stride = if f == 2 { -1 } else if f == 3 { 1 } else { 0 };
    let bob = stride;
    draw_plinth(p, pal, cx, 84, 20);
    draw_stride_boots(p, pal, cx, 84, f, pal.steel, pal.steel_h, pal.steel_d);

    for y in (43 + bob)..=(76 + bob) {
        let hw = 13 + ((y - (43 + bob)) as f32 * 0.18) as i32;
        p.cloth_bar(cx - hw, y, hw * 2, pal.cloth_h, pal.cloth, pal.cloth_d, 0.25 + stride as f32 * 0.4);
        p.cyl_bar(cx - 10, y, 20, pal.hi, pal.mid_hi, pal.mid, pal.shade, pal.deep);
    }
    for y in (39 + bob)..=(46 + bob) {
        p.cyl_bar(cx - 16, y, 32, pal.fur_h, pal.fur, pal.fur, pal.fur_d, pal.deep);
    }
    p.cyl_bar(cx - 17, 42 + bob, 7, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
    p.cyl_bar(cx + 10, 42 + bob, 7, pal.gold_hi, pal.gold, pal.gold_d, pal.deep, pal.deep);
    draw_face(p, cx, 28 + bob, pal, true, false, false);

    p.cyl_bar(cx - 11, 24 + bob, 22, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
    for y in (17 + bob)..=(23 + bob) {
        let hw = if y < 20 + bob { 8 } else { 10 };
        p.cloth_bar(cx - hw, y, hw * 2, pal.cloth_h, pal.cloth, pal.cloth_d, 0.0);
    }
    p.cyl_bar(cx - 9, 17 + bob, 18, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
    p.rect(cx - 2, 3 + bob, 4, 14, pal.gold_hi);
    p.rect(cx - 6, 6 + bob, 12, 4, pal.gold_hi);
    p.hline(cx - 5, 6 + bob, 10, pal.spec);
    p.vline(cx - 1, 3 + bob, 12, pal.gold_s);
    draw_gem(p, cx, 7 + bob, 1, pal, f & 1);

    let sw_x = if is_m { cx + 15 + stride } else { cx };
    let sw_y = if is_m { 34 + bob } else { 50 + bob };
    for i in 0..27i32 {
        let bw = if i > 21 { (6 - (i - 21)).max(1) } else { 6 };
        let bx = sw_x - bw / 2;
        p.rect(bx, sw_y + i, bw, 1, pal.steel);
        p.px(bx, sw_y + i, pal.steel_h);
        if i > 2 && i < 21 { p.px(sw_x, sw_y + i, if f == 1 || is_m { pal.spec } else { pal.gem_hi }); }
    }
    p.cyl_bar(sw_x - 10, sw_y - 3, 20, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
    p.rect(sw_x - 2, sw_y - 9, 4, 6, pal.cloth);
    p.rect(sw_x - 3, sw_y - 12, 6, 4, pal.gold_hi);
}

fn draw_black_king(p: &mut RgbaImage, pal: &Pal, f: usize) {
    let cx = 32;
    let is_m = f >= 2;
    let stride = if f == 2 { -1 } else if f == 3 { 1 } else { 0 };
    let bob = stride;
    draw_plinth(p, pal, cx, 84, 20);
    draw_stride_boots(p, pal, cx, 84, f, pal.gold_d, pal.gold, pal.deep);

    for y in (42 + bob)..=(76 + bob) {
        let hw = 13 + ((y - (42 + bob)) as f32 * 0.19) as i32;
        p.cloth_bar(cx - hw, y, hw * 2, pal.cloth_h, pal.cloth, pal.cloth_d, 0.3 + stride as f32 * 0.4);
        p.rect(cx - 15, y, 4, 1, pal.fur);
        p.rect(cx + 11, y, 4, 1, pal.fur_d);
    }
    // Gleaming Ottoman Krug (Circular Mirror-Steel Breast Disc) over Royal Kaftan!
    for fy in [48, 56, 64] {
        p.cyl_bar(cx - 8, fy + bob, 16, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
    }
    p.rect(cx - 5, 48 + bob, 10, 10, pal.gold_hi);
    p.rect(cx - 4, 49 + bob, 8, 8, pal.steel_h);
    p.rect(cx - 3, 50 + bob, 6, 6, pal.steel);
    draw_gem(p, cx, 53 + bob, 1, pal, f & 1);
    for y in (38 + bob)..=(44 + bob) {
        p.cyl_bar(cx - 15, y, 30, pal.fur_h, pal.fur, pal.fur, pal.fur_d, pal.deep);
    }
    draw_face(p, cx, 28 + bob, pal, true, true, false);

    for y in (13 + bob)..=(28 + bob) {
        let t = ((y as f32) - (20.5 + bob as f32)).abs() / 8.0;
        let hw = ((16.0 * (1.0 - t * t * 0.72).max(0.15).sqrt()).round() as i32).max(7);
        p.cyl_bar(cx - hw, y, hw * 2, pal.hi, pal.mid_hi, pal.mid, pal.shade, pal.deep);
        if y == 19 + bob || y == 23 + bob { p.hline(cx - hw + 2, y, hw * 2 - 4, pal.cloth_h); }
    }
    p.rect(cx - 5, 10 + bob, 10, 4, pal.cloth_h);
    p.hline(cx - 4, 10 + bob, 8, pal.gold_s); // Gleaming Ottoman Sultan crown band!
    draw_gem(p, cx, 17 + bob, 3, pal, f & 1);
    let pf = if f == 1 || f == 3 { 2 } else if f == 2 { -1 } else { 0 };
    p.rect(cx - 1 + pf, 2 + bob, 4, 8, pal.spec);
    p.rect(cx + 1 + pf, 4 + bob, 3, 6, pal.gold_s);
    p.px(cx + pf, 1 + bob, pal.spec);

    let sw_lift = if is_m { if stride > 0 { -5 } else { -2 } } else { 0 };
    for i in 0..33i32 {
        let bx = cx + 14 + if is_m { stride } else { 0 } + ((i as f32 * 0.12).sin() * 5.0).round() as i32;
        let by = 66 + bob + sw_lift - i;
        let bw = if i > 20 { 6 } else { 4 };
        p.rect(bx, by, bw, 2, if (f == 1 || is_m) && i > 18 { pal.spec } else { pal.steel_h });
    }
    p.rect(cx + 10 + if is_m { stride } else { 0 }, 66 + bob + sw_lift, 11, 3, pal.gold_s);
}

fn generate_warrior_sprite(kind: PieceKind, color: Color, frame: usize) -> RgbaImage {
    let mut img = RgbaImage::new(64, 88);
    let is_w = color == Color::White;
    let pal = if is_w { &PAL_WHITE } else { &PAL_BLACK };

    // Live Billowing Agatha Royal Blue / Mason Blood-Crimson Cloak behind warrior!
    if kind != PieceKind::Rook {
        let wind_shift = match frame { 0 => -1.0, 1 => 2.0, 2 => -3.0, _ => 3.0 };
        let cape_top = match kind {
            PieceKind::King | PieceKind::Queen => 38,
            PieceKind::Bishop => 42,
            PieceKind::Knight => 34,
            _ => 46,
        };
        let cape_bot = if kind == PieceKind::Knight { 66 } else { 78 };
        let base_hw = match kind {
            PieceKind::King | PieceKind::Queen => 16.0,
            PieceKind::Knight => 14.0,
            _ => 13.0,
        };
        for y in cape_top..=cape_bot {
            let hang = (y - cape_top) as f32 / (cape_bot - cape_top).max(1) as f32;
            let sway = (wind_shift * hang * hang + (hang * 5.2 + frame as f32 * 1.4).sin() * 1.6 * hang).round() as i32;
            let hw = (base_hw + hang * 5.0).round() as i32;
            img.cloth_bar(32 - hw + sway, y, 5, pal.cloth_h, pal.cloth, pal.cloth_d, hang * 2.5 + frame as f32 * 0.9);
            img.cloth_bar(32 + hw - 5 + sway, y, 5, pal.cloth_h, pal.cloth, pal.cloth_d, hang * 2.5 + frame as f32 * 0.9);
            if y >= cape_bot - 2 {
                let hem = if is_w { pal.gold_hi } else if y % 2 == 0 { pal.gold } else { pal.deep };
                img.rect(32 - hw + sway, y, 5, 1, hem);
                img.rect(32 + hw - 5 + sway, y, 5, 1, hem);
            }
        }
    }

    match (kind, is_w) {
        (PieceKind::Pawn, true) => draw_white_pawn(&mut img, pal, frame),
        (PieceKind::Pawn, false) => draw_black_pawn(&mut img, pal, frame),
        (PieceKind::Rook, true) => draw_white_rook(&mut img, pal, frame),
        (PieceKind::Rook, false) => draw_black_rook(&mut img, pal, frame),
        (PieceKind::Knight, true) => draw_white_knight(&mut img, pal, frame),
        (PieceKind::Knight, false) => draw_black_knight(&mut img, pal, frame),
        (PieceKind::Bishop, true) => draw_white_bishop(&mut img, pal, frame),
        (PieceKind::Bishop, false) => draw_black_bishop(&mut img, pal, frame),
        (PieceKind::Queen, true) => draw_white_queen(&mut img, pal, frame),
        (PieceKind::Queen, false) => draw_black_queen(&mut img, pal, frame),
        (PieceKind::King, true) => draw_white_king(&mut img, pal, frame),
        (PieceKind::King, false) => draw_black_king(&mut img, pal, frame),
    }

    // Glinting Steel & Gold Star-Sparkle across Weapons, Helms & Crowns!
    let (gx, gy) = match (kind, is_w, frame % 4) {
        (PieceKind::Pawn, true, 0) => (46, 20), (PieceKind::Pawn, true, 1) => (31, 30),
        (PieceKind::Pawn, false, 0) => (48, 34), (PieceKind::Pawn, false, 1) => (32, 24),
        (PieceKind::King, true, _) => (32, 8), (PieceKind::King, false, _) => (48, 38),
        (_, _, 0) => (46, 22), (_, _, 1) => (32, 16), (_, _, 2) => (22, 44), _ => (46, 28),
    };
    img.px(gx, gy, hex(0xffffff));
    img.px(gx - 1, gy, pal.spec); img.px(gx + 1, gy, pal.spec);
    img.px(gx, gy - 1, pal.spec); img.px(gx, gy + 1, pal.spec);
    if frame == 1 || frame == 3 {
        img.px(gx - 2, gy, pal.gold_s); img.px(gx + 2, gy, pal.gold_s);
        img.px(gx, gy - 2, pal.gold_s); img.px(gx, gy + 2, pal.gold_s);
    }

    img.apply_outline(pal.outline);
    img
}

// ==================== PIXEL DIORAMA PROPS (Castles, Pines, Tents, Trebuchet, Flames, Banners, Shadow!) ====================
fn generate_castle_w() -> RgbaImage {
    let mut p = RgbaImage::new(64, 96);
    for y in 34..=90 {
        p.cyl_bar(14, y, 36, hex(0xb8b0a0), hex(0x8c867a), hex(0x635f59), hex(0x3f3d3c), hex(0x232226));
        if y % 6 == 0 { p.hline(15, y, 34, hex(0x2d2b30)); }
    }
    for tx in [12, 52] {
        for y in 36..=90 { p.cyl_bar(tx - 7, y, 14, hex(0xc7bfb0), hex(0x968f82), hex(0x6b665f), hex(0x424040), hex(0x232226)); }
        for y in 14..=35 {
            let hw = (((y - 13) as f32 * 0.42) as i32).max(1);
            p.cloth_bar(tx - hw, y, hw * 2, hex(0x5d96eb), hex(0x2e5cb0), hex(0x183063), 0.0);
        }
        p.vline(tx, 6, 9, hex(0xf0be46));
        p.rect(tx + 1, 7, 7, 4, hex(0x5d96eb));
    }
    for y in 8..=33 {
        let hw = (((y - 7) as f32 * 0.48) as i32).max(1);
        p.cloth_bar(32 - hw, y, hw * 2, hex(0x5d96eb), hex(0x2e5cb0), hex(0x183063), 0.3);
    }
    for mx in [19, 27, 35, 43] { p.rect(mx, 30, 5, 5, hex(0xb8b0a0)); }
    for wx in [22, 39] {
        p.rect(wx, 46, 5, 11, hex(0x221c18));
        p.rect(wx + 1, 47, 3, 9, hex(0xffbe4f));
        p.rect(wx + 2, 48, 1, 7, hex(0xfff4b8));
    }
    for y in 68..=90 {
        let gw = if y < 74 { 4 + (y - 68) } else { 10 };
        p.rect(32 - gw, y, gw * 2, 1, hex(0x141318));
    }
    for gx in (25..=39).step_by(4) { p.vline(gx, 70, 20, hex(0x78869c)); }
    p.apply_outline(hex(0x0e1018));
    p
}

fn generate_castle_b() -> RgbaImage {
    let mut p = RgbaImage::new(64, 96);
    for y in 44..=90 {
        p.cyl_bar(12, y, 40, hex(0x8d8594), hex(0x665e6e), hex(0x46404f), hex(0x2b2733), hex(0x17151f));
        if y % 7 == 0 { p.hline(13, y, 38, hex(0x23202b)); }
    }
    for y in 20..=43 {
        let t = (y - 20) as f32 / 23.0;
        let hw = (((t * std::f32::consts::PI * 0.52).sin() * 19.0).round() as i32).max(2);
        p.cloth_bar(32 - hw, y, hw * 2, hex(0xeb4d68), hex(0xad1f3c), hex(0x5e1022), 0.2);
        if y >= 42 { p.hline(32 - hw, y, hw * 2, hex(0xeba242)); }
    }
    p.vline(32, 9, 12, hex(0xffe69e));
    for mx in [8, 56] {
        for y in 22..=90 { p.cyl_bar(mx - 4, y, 8, hex(0xa098a8), hex(0x756d7d), hex(0x4f4859), hex(0x302b38), hex(0x17151f)); }
        p.rect(mx - 6, 36, 12, 3, hex(0xeba242));
        for y in 8..=21 {
            let hw = (((y - 7) as f32 * 0.34) as i32).max(1);
            p.cloth_bar(mx - hw, y, hw * 2, hex(0xeb4d68), hex(0xad1f3c), hex(0x5e1022), 0.0);
        }
    }
    for y in 64..=90 {
        let gw = if y < 72 { 3 + (y - 64) } else { 11 };
        p.rect(32 - gw, y, gw * 2, 1, hex(0x1a1018));
        if y > 68 && gw > 4 { p.rect(32 - gw + 3, y, (gw - 3) * 2, 1, if y > 80 { hex(0xff9d3b) } else { hex(0xe05336) }); }
    }
    for wx in [18, 42] { p.rect(wx, 50, 4, 8, hex(0xffbe4f)); }
    p.apply_outline(hex(0x0b0a12));
    p
}

fn generate_pine() -> RgbaImage {
    let mut p = RgbaImage::new(48, 72);
    for y in 48..=68 { p.cyl_bar(21, y, 6, hex(0x7a573b), hex(0x5c3f29), hex(0x3d281a), hex(0x261810), hex(0x170e09)); }
    for (y0, y1, max_w) in [(8, 18, 9), (16, 28, 13), (25, 38, 16), (34, 48, 19), (43, 56, 21)] {
        for y in y0..=y1 {
            let t = (y - y0) as f32 / (y1 - y0) as f32;
            let hw = ((t * max_w as f32).round() as i32).max(2);
            for dx in -hw..=hw {
                if y >= y1 - 1 && ((dx + 30) % 4 == 0) { continue; }
                let st = (dx + hw) as f32 / (hw * 2).max(1) as f32;
                let d = ((dx + y) & 1) == 0;
                let c = if t < 0.25 && st < 0.45 { hex(0x82bd55) }
                    else if st < 0.35 { if d { hex(0x6ca64b) } else { hex(0x4a8042) } }
                    else if st < 0.68 { if d { hex(0x4a8042) } else { hex(0x2d5c3b) } }
                    else if d { hex(0x254a34) } else { hex(0x163026) };
                p.px(24 + dx, y, c);
            }
        }
    }
    p.apply_outline(hex(0x0b1412));
    p
}

fn generate_tent(is_w: bool) -> RgbaImage {
    let mut p = RgbaImage::new(48, 64);
    let pal = if is_w { &PAL_WHITE } else { &PAL_BLACK };
    for y in 34..=58 {
        let hw = 14 + ((y - 34) as f32 * 0.14) as i32;
        for dx in -hw..=hw {
            let stripe = ((dx + 30) >> 2) & 1;
            p.px(24 + dx, y, if stripe != 0 { pal.hi } else { pal.cloth });
        }
    }
    p.rect(20, 42, 8, 16, hex(0x141218));
    p.rect(22, 48, 4, 5, hex(0xffbe4f));
    for y in 14..=34 {
        let t = (y - 14) as f32 / 20.0;
        let hw = if is_w { ((t * 17.0).round() as i32).max(1) } else { (((t * std::f32::consts::PI * 0.55).sin() * 17.0).round() as i32).max(2) };
        p.cloth_bar(24 - hw, y, hw * 2, pal.cloth_h, pal.cloth, pal.cloth_d, 0.2);
        if y == 34 { p.hline(24 - hw, y, hw * 2, pal.gold_hi); }
    }
    p.vline(24, 5, 10, pal.gold_s);
    p.rect(25, 6, 8, 4, pal.cloth_h);
    p.apply_outline(pal.outline);
    p
}

fn generate_flame(frame: usize) -> RgbaImage {
    let mut p = RgbaImage::new(32, 48);
    let sway = match frame % 4 { 1 => 1, 3 => -1, _ => 0 };
    let lift = (frame % 2) as i32;
    p.cyl_bar(8, 41, 16, hex(0x8c94a8), hex(0x5c6478), hex(0x393f4f), hex(0x202430), hex(0x11141c));
    p.cyl_bar(6, 38, 20, hex(0xd9a441), hex(0xa67024), hex(0x6e4516), hex(0x3b240c), hex(0x1c1208));
    p.rect(8, 29, 16, 8, hex(0xc9381e));
    p.rect(9 + sway, 22, 14, 11, hex(0xe85d22));
    p.rect(11 + sway, 15, 10, 11, hex(0xf78f28));
    p.rect(13 + sway, 9 + lift, 6, 9, hex(0xffc13b));
    p.rect(14 + sway, 5 + lift, 3, 6, hex(0xffe57a));
    p.rect(12 + sway, 23, 8, 9, hex(0xffe473));
    p.rect(14, 27, 4, 7, hex(0xfffce0));
    p.apply_outline(hex(0x120d0c));
    p
}

fn generate_banner_frame(is_w: bool, frame: usize) -> RgbaImage {
    let mut p = RgbaImage::new(32, 64);
    let pal = if is_w { &PAL_WHITE } else { &PAL_BLACK };
    let phase = if frame == 0 { 0.0f32 } else { std::f32::consts::PI };
    p.vline(15, 4, 58, pal.gold_s);
    p.vline(16, 4, 58, pal.gold);
    p.rect(14, 2, 4, 3, pal.gold_hi); // Spearhead finial
    p.cyl_bar(4, 11, 24, pal.gold_s, pal.gold_hi, pal.gold, pal.gold_d, pal.deep);
    for y in 13..=50 {
        let wave = (((y - 13) as f32 * 0.25 + phase).sin() * if y > 26 { 2.2 } else { 1.1 }).round() as i32;
        let cut = if y > 42 { y - 42 } else { 0 };
        for i in 0..20i32 {
            if cut > 0 && ((i as f32) - 9.5).abs() < cut as f32 { continue; }
            let border = i < 2 || i >= 18 || y == 13;
            let emblem = if is_w {
                ((i == 9 || i == 10) && y >= 21 && y <= 34) || (y >= 25 && y <= 26 && i >= 6 && i <= 13)
            } else {
                (y >= 23 && y <= 32) && ((i - 9).abs() == (y - 23) / 2 || (i - 10).abs() == (y - 23) / 2)
            };
            let c = if border || emblem {
                pal.gold_hi
            } else if (i + y + frame as i32 * 2) % 5 == 0 {
                pal.cloth_h
            } else if i > 14 {
                pal.cloth_d
            } else {
                pal.cloth
            };
            p.px(6 + wave + i, y, c);
        }
    }
    p.apply_outline(pal.outline);
    p
}

fn generate_lantern_post() -> RgbaImage {
    let mut p = RgbaImage::new(24, 56);
    // Stone Base Plinth + Wrought-Iron Curved Street Lamp Post
    p.cyl_bar(7, 48, 10, hex(0x88909c), hex(0x626a76), hex(0x424854), hex(0x282d36), hex(0x161920));
    p.cyl_bar(8, 45, 8, hex(0x9ea6b2), hex(0x707884), hex(0x4c535e), hex(0x2e333c), hex(0x181b22));
    p.vline(11, 10, 36, hex(0x3a404d));
    p.vline(12, 10, 36, hex(0x1c2029));
    // Curved Cross-Arm & Glowing Amber Medieval Lantern Cage!
    p.hline(11, 11, 8, hex(0x4c5463));
    p.vline(18, 11, 5, hex(0x3a404d));
    p.rect(14, 15, 9, 2, hex(0xf2c14e));
    p.rect(15, 17, 7, 9, hex(0xffb83d));
    p.rect(16, 18, 5, 7, hex(0xfff0a8));
    p.rect(17, 20, 3, 3, hex(0xffffff));
    p.rect(14, 26, 9, 2, hex(0x3a404d));
    p.rect(10, 7, 4, 4, hex(0xf2c14e));
    p.apply_outline(hex(0x0a0c12));
    p
}

fn generate_butterfly(frame: usize) -> RgbaImage {
    let mut p = RgbaImage::new(16, 16);
    let wing = if frame == 0 { hex(0xffdf6b) } else { hex(0x78f5e8) };
    let rim = if frame == 0 { hex(0xf29f24) } else { hex(0x24b8db) };
    p.vline(8, 6, 5, hex(0x1e222e));
    if frame == 0 {
        p.rect(3, 4, 5, 4, wing);
        p.rect(9, 4, 5, 4, wing);
        p.rect(4, 8, 4, 3, rim);
        p.rect(9, 8, 4, 3, rim);
    } else {
        p.rect(5, 3, 3, 5, wing);
        p.rect(9, 3, 3, 5, wing);
        p.rect(5, 8, 3, 3, rim);
        p.rect(9, 8, 3, 3, rim);
    }
    p
}

fn generate_shadow() -> RgbaImage {
    let mut p = RgbaImage::new(32, 24);
    for y in 0..24 {
        for x in 0..32 {
            let dx = (x as f32 - 15.5) / 13.5;
            let dy = (y as f32 - 11.5) / 9.5;
            let d = dx * dx + dy * dy;
            if d < 0.45 { p.px(x, y, hexa(0x07090e, 198)); }
            else if d < 0.78 { p.px(x, y, hexa(0x0a0c12, 122)); }
            else if d < 0.96 && ((x + y) & 1) == 0 { p.px(x, y, hexa(0x0a0c12, 86)); }
        }
    }
    p
}

/// UV rectangle `[u0, v0, u1, v1]` inside our 1024x512 Songs of Conquest HD-2D Sprite Atlas!
pub const ATLAS_W: f32 = 1024.0;
pub const ATLAS_H: f32 = 512.0;

#[inline]
pub fn uv_rect(x: u32, y: u32, w: u32, h: u32) -> [f32; 4] {
    [x as f32 / ATLAS_W, y as f32 / ATLAS_H, (x + w) as f32 / ATLAS_W, (y + h) as f32 / ATLAS_H]
}

/// Returns UV rect for warrior `(color, kind, frame 0..3)` inside the 1024x512 atlas.
pub fn warrior_uv(color: Color, kind: PieceKind, frame: usize) -> [f32; 4] {
    let slot = (color as u32) * 6 + (kind as u32); // 0..11
    let idx = slot * 4 + (frame as u32 & 3);       // 0..47
    let col = idx % 16;
    let row = idx / 16; // 0..2
    uv_rect(col * 64, row * 96, 64, 88)
}

fn generate_oak() -> RgbaImage {
    let mut p = RgbaImage::new(48, 64);
    for y in 38..=59 {
        let hw = if y > 54 { 5 } else { 3 };
        p.cyl_bar(24 - hw, y, hw * 2, hex(0x8c623d), hex(0x634329), hex(0x422b19), hex(0x291a0f), hex(0x170e09));
    }
    for (cx, cy, r) in [(24, 22, 13), (14, 28, 10), (34, 28, 10), (19, 16, 9), (29, 17, 9), (24, 32, 11)] {
        for y in (cy - r)..=(cy + r) {
            for x in (cx - r)..=(cx + r) {
                let d = ((x - cx) as f32).hypot((y - cy) as f32);
                if d <= r as f32 {
                    let dit = ((x + y) & 1) == 0;
                    let col = if (y as f32) < (cy as f32 - r as f32 * 0.35) && x < cx + 2 {
                        if dit { hex(0xa8d65e) } else { hex(0x7cb84e) }
                    } else if (y as f32) < (cy as f32 + r as f32 * 0.15) {
                        if dit { hex(0x6ca848) } else { hex(0x4a823c) }
                    } else if dit {
                        hex(0x2f5e36)
                    } else {
                        hex(0x1d3d29)
                    };
                    p.px(x, y, col);
                }
            }
        }
    }
    p.apply_outline(hex(0x0b1410));
    p
}

fn generate_runestone() -> RgbaImage {
    let mut p = RgbaImage::new(48, 72);
    for y in 12..=67 {
        let hw = if y < 18 {
            ((y - 10) as f32 * 1.4) as i32
        } else if y > 58 {
            14
        } else {
            11 + ((y as f32 * 0.2).sin() * 1.5).round() as i32
        };
        p.cyl_bar(24 - hw, y, hw * 2, hex(0x7d8a86), hex(0x54615e), hex(0x384543), hex(0x232e2d), hex(0x141c1c));
        if y % 9 == 0 {
            p.hline(24 - hw + 2, y, hw * 2 - 4, hex(0x1b2424));
        }
    }
    for x in 14..=34i32 {
        let mh = 4 + ((x * 7) % 5);
        for dy in 0..mh {
            let yy = 15 + dy + ((x - 24).abs() as f32 * 0.25) as i32;
            p.px(x, yy, if dy < 2 { hex(0x87c45e) } else if dy < 4 { hex(0x4d8744) } else { hex(0x2d5932) });
        }
    }
    p.vline(24, 24, 30, hex(0x3cf2de));
    p.vline(23, 25, 28, hex(0x17948f));
    p.hline(19, 31, 11, hex(0x3cf2de));
    p.hline(20, 41, 9, hex(0x3cf2de));
    p.rect(22, 29, 4, 4, hex(0xd9fff9));
    p.px(24, 48, hex(0xd9fff9));
    p.apply_outline(hex(0x0c1214));
    p
}

fn generate_trebuchet() -> RgbaImage {
    let mut p = RgbaImage::new(64, 76);
    p.rect(8, 64, 48, 6, hex(0x523319));
    p.rect(10, 65, 44, 2, hex(0x855730));
    for wx in [15, 49] {
        p.rect(wx - 4, 62, 8, 9, hex(0x2a221c));
        p.rect(wx - 2, 64, 4, 5, hex(0xb5843a));
    }
    for i in 0..36i32 {
        let y = 64 - i;
        let lx = 16 + (i as f32 * 0.42).round() as i32;
        let rx = 48 - (i as f32 * 0.42).round() as i32;
        p.rect(lx, y, 4, 2, hex(0x6e4524));
        p.px(lx, y, hex(0x9c683c));
        p.rect(rx - 4, y, 4, 2, hex(0x523319));
    }
    p.rect(28, 27, 8, 6, hex(0x7a879e));
    p.rect(30, 29, 4, 2, hex(0xe6b84c));
    for i in 0..42i32 {
        let bx = 10 + i;
        let by = 44 - (i as f32 * 0.62).round() as i32;
        p.rect(bx, by, 3, 3, hex(0x855730));
        p.px(bx, by, hex(0xb8824d));
    }
    p.rect(10, 44, 13, 14, hex(0x3c2e28));
    p.rect(12, 46, 9, 10, hex(0x5a463c));
    p.hline(10, 50, 13, hex(0xb5843a));
    p.rect(49, 12, 7, 7, hex(0xff6a2b));
    p.rect(50, 11, 5, 5, hex(0xffd452));
    p.rect(51, 13, 3, 2, hex(0xffffff));
    p.apply_outline(hex(0x0e0c0a));
    p
}

fn generate_slash_burst() -> RgbaImage {
    let mut p = RgbaImage::new(48, 48);
    for i in 4..44i32 {
        let w = if i > 14 && i < 34 { 4 } else { 2 };
        p.rect(i, i, w, w, if i > 16 && i < 32 { hex(0xffffff) } else { hex(0xffb838) });
        p.rect(47 - i, i, w, w, if i > 16 && i < 32 { hex(0xffffff) } else { hex(0xff5238) });
    }
    for (sx, sy) in [(24, 6), (24, 40), (6, 24), (40, 24), (12, 34), (36, 12)] {
        p.rect(sx - 1, sy - 1, 3, 3, hex(0xffe87a));
    }
    p
}

fn generate_ov_selection_rune() -> RgbaImage {
    let mut p = RgbaImage::new(32, 32);
    for y in 0..32i32 {
        for x in 0..32i32 {
            let d = (x as f32 - 15.5).hypot(y as f32 - 15.5);
            if d >= 12.2 && d <= 14.5 {
                p.px(x, y, if d > 13.6 { hex(0xfff2a6) } else { hex(0xf2b83d) });
            } else if d >= 8.2 && d <= 9.6 && ((x + y) & 1) == 0 {
                p.px(x, y, hex(0xffe37d));
            }
        }
    }
    p.rect(15, 0, 2, 4, hex(0xffffff));
    p.rect(15, 28, 2, 4, hex(0xffffff));
    p.rect(0, 15, 4, 2, hex(0xffffff));
    p.rect(28, 15, 4, 2, hex(0xffffff));
    p
}

fn generate_ov_legal_gem() -> RgbaImage {
    let mut p = RgbaImage::new(24, 24);
    for y in 0..24i32 {
        for x in 0..24i32 {
            let m = (x as f32 - 11.5).abs() + (y as f32 - 11.5).abs();
            if m <= 7.5 {
                let col = if m > 6.0 { hex(0x0d2624) }
                    else if m > 4.2 { hex(0x23bfa3) }
                    else if m > 2.2 { hex(0x5cf7dc) }
                    else { hex(0xffffff) };
                p.px(x, y, col);
            }
        }
    }
    p
}

fn generate_ov_capture_swords() -> RgbaImage {
    let mut p = RgbaImage::new(32, 32);
    let red = hex(0xff3858);
    for (bx, by, bw, bh) in [
        (1, 1, 8, 2), (1, 1, 2, 8), (23, 1, 8, 2), (29, 1, 2, 8),
        (1, 29, 8, 2), (1, 23, 2, 8), (23, 29, 8, 2), (29, 23, 2, 8),
    ] {
        p.rect(bx, by, bw, bh, red);
    }
    for i in 6..=25i32 {
        let col = if i < 12 { hex(0xffffff) } else if i < 21 { hex(0xffd8dc) } else { hex(0xf2b83d) };
        p.rect(i - 1, i - 1, 3, 3, hex(0x140c10));
        p.rect(i, i, 2, 2, col);
        let rx = 31 - i;
        p.rect(rx - 1, i - 1, 3, 3, hex(0x140c10));
        p.rect(rx, i, 2, 2, col);
    }
    p.rect(19, 23, 5, 2, hex(0xffd159));
    p.rect(8, 23, 5, 2, hex(0xffd159));
    p
}

fn generate_ov_last_move() -> RgbaImage {
    let mut p = RgbaImage::new(32, 32);
    p.rect(2, 2, 28, 28, hexa(0xf5c64c, 64));
    let gold = hex(0xffd86b);
    for (bx, by, bw, bh) in [
        (1, 1, 7, 2), (1, 1, 2, 7), (24, 1, 7, 2), (29, 1, 2, 7),
        (1, 29, 7, 2), (1, 24, 2, 7), (24, 29, 7, 2), (29, 24, 2, 7),
    ] {
        p.rect(bx, by, bw, bh, gold);
    }
    p
}

fn generate_ov_check_sigil() -> RgbaImage {
    let mut p = RgbaImage::new(32, 32);
    for y in 0..32i32 {
        for x in 0..32i32 {
            let d = (x as f32 - 15.5).hypot(y as f32 - 15.5);
            if d >= 11.5 && d <= 15.0 {
                p.px(x, y, if d > 13.8 { hex(0xff99a8) } else { hex(0xff2244) });
            } else if d < 11.5 && ((x + y) & 3) == 0 {
                p.px(x, y, hexa(0xff2244, 88));
            }
        }
    }
    p
}

fn generate_ov_torch_glow() -> RgbaImage {
    let mut p = RgbaImage::new(32, 32);
    for y in 0..32i32 {
        for x in 0..32i32 {
            let d = ((x as f32 - 15.5) / 15.5).hypot((y as f32 - 15.5) / 15.5);
            let dit = ((x + y) & 1) == 0;
            if d < 0.35 { p.px(x, y, hexa(0xffc85f, 120)); }
            else if d < 0.65 && (d < 0.5 || dit) { p.px(x, y, hexa(0xff9132, 76)); }
            else if d < 0.92 && dit { p.px(x, y, hexa(0xdc5f1e, 38)); }
        }
    }
    p
}

fn generate_watchtower(is_white: bool) -> RgbaImage {
    let mut p = RgbaImage::new(48, 96);
    let roof = if is_white { hex(0x1f5ad6) } else { hex(0xba1c28) };
    let roof_hi = if is_white { hex(0x5292ff) } else { hex(0xe84852) };
    let roof_dk = if is_white { hex(0x0f2d75) } else { hex(0x6b0b12) };
    // Tapered Stone Masonry Tower Shaft with Ashlar Bricks & Warm Lit Arrow Slit!
    for y in 30..=89i32 {
        let hw = 10 + ((y - 30) / 14);
        p.cyl_bar(24 - hw, y, hw * 2, hex(0x9ca4ad), hex(0x7c848f), hex(0x5a626e), hex(0x3a404a), hex(0x22262e));
        if y % 6 == 0 {
            p.hline(24 - hw + 1, y, hw * 2 - 2, hex(0x2e343d));
        }
    }
    // Warm Glowing Windows
    p.rect(22, 46, 4, 9, hex(0xffd25a));
    p.rect(23, 47, 2, 7, hex(0xfff6c4));
    p.rect(22, 66, 4, 8, hex(0xffa438));
    // Machicolated Timber/Stone Parapet Crown
    p.rect(10, 26, 28, 6, hex(0x6a727d));
    p.hline(10, 26, 28, hex(0xb0b8c2));
    for bx in (11..=35).step_by(6) {
        p.rect(bx, 22, 4, 4, hex(0x88909c));
    }
    // Conical Faction Roof Spire + Golden Pennant Finial!
    for y in 6..=22i32 {
        let hw = ((y - 5) as f32 * 0.92) as i32;
        p.cyl_bar(24 - hw, y, hw * 2 + 1, roof_hi, roof, roof, roof_dk, hex(0x141824));
    }
    p.vline(24, 1, 6, hex(0xf2c14e));
    p.rect(25, 1, 8, 4, roof_hi);
    p.apply_outline(hex(0x0b0e14));
    p
}

fn generate_palisade() -> RgbaImage {
    let mut p = RgbaImage::new(48, 48);
    // 6 Sharpened Medieval Timber Stakes with Iron Strapping
    for i in 0..6i32 {
        let x = 5 + i * 6;
        let h = 24 + ((i * 5) % 5);
        let y0 = 42 - h;
        p.rect(x, y0 + 4, 5, h - 4, hex(0x5c3a21));
        p.vline(x + 1, y0 + 4, h - 4, hex(0x875a35));
        p.vline(x + 4, y0 + 4, h - 4, hex(0x362010));
        // Sharpened stake tip
        p.rect(x + 1, y0 + 2, 3, 2, hex(0xb07d4a));
        p.px(x + 2, y0 + 1, hex(0xd9ae73));
    }
    // Horizontal cross-beams & forged iron bands
    p.rect(4, 28, 38, 4, hex(0x4a2c16));
    p.hline(4, 28, 38, hex(0x855530));
    p.rect(4, 36, 38, 3, hex(0x3a2212));
    for rx in [8, 22, 36] {
        p.rect(rx, 27, 3, 6, hex(0x788496));
    }
    p.apply_outline(hex(0x0d0a08));
    p
}

fn generate_campfire_frame(frame: usize) -> RgbaImage {
    let mut p = RgbaImage::new(32, 36);
    let sway: i32 = if frame == 0 { 0 } else { 1 };
    // Ring of Chiseled Hearth Stones
    for (sx, sy) in [(7, 28), (11, 30), (16, 31), (21, 30), (24, 28), (9, 25), (22, 25)] {
        p.rect(sx - 2, sy - 1, 5, 4, hex(0x525a66));
        p.rect(sx - 1, sy - 1, 3, 2, hex(0x8892a0));
    }
    // Crossed Charred Firewood Logs
    p.rect(10, 25, 12, 3, hex(0x4d2b16));
    p.rect(12, 23, 8, 3, hex(0x6e3f20));
    // Crackling 2-Frame Pixel Flame & Rising Golden Embers!
    for y in (11 + sway)..=25i32 {
        let hw = ((y - 10) as f32 * 0.42).min(5.0) as i32;
        p.hline(16 - hw + sway, y, hw * 2 + 1, if y < 17 { hex(0xff5226) } else { hex(0xff9c2b) });
    }
    p.rect(14 + sway, 17, 4, 7, hex(0xffe159));
    p.rect(15, 20, 2, 3, hex(0xffffff));
    p.px(12 + sway * 2, 8 - sway, hex(0xffcb52));
    p.px(20 - sway, 6 + sway, hex(0xff8c38));
    p.px(16 + sway, 3, hex(0xfff0a8));
    p
}

fn generate_arch_gate(is_white: bool) -> RgbaImage {
    let mut p = RgbaImage::new(64, 72);
    let accent = if is_white { hex(0x1f5ad6) } else { hex(0xb81a24) };
    let gold = hex(0xf2c14e);
    // Left & Right Stone Gate Piers
    for px in [6, 44] {
        for y in 18..=66i32 {
            p.cyl_bar(px, y, 14, hex(0x9aa2ab), hex(0x78808c), hex(0x545c68), hex(0x363c46), hex(0x20242c));
            if y % 7 == 0 {
                p.hline(px + 1, y, 12, hex(0x2c323b));
            }
        }
        p.rect(px - 1, 14, 16, 5, hex(0x88909c));
        p.rect(px + 2, 8, 4, 6, accent);
        p.rect(px + 8, 8, 4, 6, accent);
    }
    // Overhead Stone Bridge Arch Lintel + Battlements + Faction Crest!
    p.rect(6, 16, 52, 12, hex(0x6c7480));
    p.hline(6, 16, 52, hex(0xb2bac4));
    for bx in (8..=52).step_by(8) {
        p.rect(bx, 11, 5, 5, hex(0x88909c));
    }
    // Iron Portcullis Teeth under Arch
    for tx in (22..=40).step_by(4) {
        p.rect(tx, 28, 2, 8, hex(0x2d333d));
    }
    // Central Heraldic Banner Shield on Gatehouse
    p.rect(27, 17, 10, 11, accent);
    p.hline(27, 17, 10, gold);
    p.vline(31, 18, 9, gold);
    p.hline(28, 22, 8, gold);
    p.apply_outline(hex(0x0c0f14));
    p
}

fn generate_windmill_frame(frame: usize) -> RgbaImage {
    let mut p = RgbaImage::new(64, 88);
    // Stone & Timber Tapered Windmill Tower
    for y in 26..=82i32 {
        let hw = 9 + ((y - 26) / 9);
        p.cyl_bar(32 - hw, y, hw * 2, hex(0xb8aea0), hex(0x948a7c), hex(0x6e665c), hex(0x47423d), hex(0x262426));
        if y % 8 == 0 { p.hline(32 - hw + 1, y, hw * 2 - 2, hex(0x3a3532)); }
    }
    // Conical Agatha Blue Slate Roof + Timber Door + Warm Lit Windows
    for y in 12..=26i32 {
        let hw = ((y - 11) as f32 * 0.85) as i32;
        p.cyl_bar(32 - hw, y, hw * 2 + 1, hex(0x4e8ef7), hex(0x2258bf), hex(0x163d8a), hex(0x0d2459), hex(0x091636));
    }
    p.rect(28, 69, 8, 13, hex(0x4d2e18));
    p.rect(29, 70, 6, 11, hex(0x704626));
    p.rect(30, 44, 4, 7, hex(0xffcf54));
    p.rect(31, 45, 2, 5, hex(0xfff6c4));
    if frame == 0 {
        // Frame 0: Diagonal X Sail Pose!
        for d in -22..=22i32 {
            let x1 = 32 + d;
            let y1 = 27 + d;
            let x2 = 32 + d;
            let y2 = 27 - d;
            p.rect(x1 - 1, y1 - 1, 3, 3, hex(0x6e4422));
            p.rect(x2 - 1, y2 - 1, 3, 3, hex(0x6e4422));
            if d.abs() > 4 {
                p.rect(x1 + 2, y1 - 2, 4, 3, if (d & 2) == 0 { hex(0xf5edd8) } else { hex(0xd4c6a8) });
                p.rect(x2 + 2, y2 + 1, 4, 3, if (d & 2) == 0 { hex(0xf5edd8) } else { hex(0xd4c6a8) });
            }
        }
    } else {
        // Frame 1: Upright + Cross Sail Pose (spins live when alternated with Frame 0!)
        for d in -25..=25i32 {
            p.rect(31, 27 + d - 1, 3, 3, hex(0x6e4422));
            p.rect(32 + d - 1, 26, 3, 3, hex(0x6e4422));
            if d.abs() > 5 {
                let c = if (d & 2) == 0 { hex(0xf5edd8) } else { hex(0xd4c6a8) };
                p.rect(34, 27 + d - 1, 5, 2, c);
                p.rect(32 + d - 1, 29, 2, 5, c);
            }
        }
    }
    p.rect(30, 25, 5, 5, hex(0xf2c14e));
    p.apply_outline(hex(0x0c0e14));
    p
}

fn generate_stone_well() -> RgbaImage {
    let mut p = RgbaImage::new(36, 40);
    // Circular Chiseled Stone Well Basin + Sparkling Water Rim
    for y in 24..=36i32 {
        p.cyl_bar(8, y, 20, hex(0xb0b8c2), hex(0x88909c), hex(0x626a76), hex(0x3e444e), hex(0x22262e));
        if y % 4 == 0 { p.hline(9, y, 18, hex(0x2e343e)); }
    }
    p.hline(10, 24, 16, hex(0x46b8db));
    // Timber Roof Posts + Crank Rope + Pitched Blue Shingle Roof!
    p.vline(10, 12, 13, hex(0x6e4422));
    p.vline(25, 12, 13, hex(0x4d2e18));
    p.hline(11, 17, 14, hex(0x8c5a32));
    p.vline(18, 17, 7, hex(0xd4c094));
    p.rect(16, 21, 5, 4, hex(0x6e4422));
    for y in 4..=13i32 {
        let hw = ((y - 3) as f32 * 1.45).min(14.0) as i32;
        p.cloth_bar(18 - hw, y, hw * 2, hex(0x4e8ef7), hex(0x2258bf), hex(0x0e2a66), 0.1);
    }
    p.apply_outline(hex(0x0c0e14));
    p
}

fn generate_galley(is_white: bool) -> RgbaImage {
    let mut p = RgbaImage::new(64, 56);
    let pal = if is_white { &PAL_WHITE } else { &PAL_BLACK };
    // Curved Dark Oak Longship Hull + Gilded Dragon/Lion Prow
    for y in 36..=49i32 {
        let inset = ((y - 36) as f32 * 0.72) as i32;
        p.cyl_bar(6 + inset, y, 52 - inset * 2, hex(0x8c5a32), hex(0x6e4322), hex(0x4f2e16), hex(0x331d0e), hex(0x1c1008));
    }
    // Swept Prow & Stern Spires
    p.rect(4, 28, 4, 10, hex(0x6e4322));
    p.rect(2, 25, 5, 5, pal.gold_hi);
    p.rect(56, 30, 4, 8, hex(0x6e4322));
    p.rect(57, 27, 4, 4, pal.gold);
    // Row of 5 Heraldic Round Shields along Gunwale!
    for i in 0..5i32 {
        let sx = 14 + i * 9;
        p.rect(sx, 36, 6, 6, pal.gold_hi);
        p.rect(sx + 1, 37, 4, 4, pal.cloth);
        p.rect(sx + 2, 38, 2, 2, pal.gold_s);
    }
    // Tall Mast + Billowing Heraldic Square Sail!
    p.vline(31, 6, 32, hex(0x5c381c));
    p.vline(32, 6, 32, hex(0x8c5a32));
    p.hline(14, 11, 36, hex(0x8c5a32));
    for y in 12..=32i32 {
        let bulge = (((y - 12) as f32 / 20.0 * std::f32::consts::PI).sin() * 3.0).round() as i32;
        let stripe_w = 32;
        for dx in 0..stripe_w {
            let is_stripe = ((dx / 5) & 1) == 0;
            let c = if dx == 0 || dx == stripe_w - 1 || y == 32 {
                pal.gold_hi
            } else if is_stripe {
                pal.cloth
            } else if is_white {
                pal.hi
            } else {
                pal.mid
            };
            p.px(16 + dx + bulge, y, c);
        }
    }
    // Masthead Pennant
    p.rect(33, 5, 9, 3, pal.cloth_h);
    // Waterline foam sparkles
    for fx in [10, 22, 36, 48] {
        p.hline(fx, 50, 5, hex(0x7ef2e6));
    }
    p.apply_outline(hex(0x0b1018));
    p
}

fn generate_statue(is_white: bool) -> RgbaImage {
    let mut p = RgbaImage::new(36, 68);
    let accent = if is_white { hex(0x36c2ff) } else { hex(0xff3838) };
    let stone_hi = if is_white { hex(0xdce2e8) } else { hex(0x6e7482) };
    let stone_mid = if is_white { hex(0xa6b0bc) } else { hex(0x484d59) };
    let stone_dk = if is_white { hex(0x687280) } else { hex(0x272a33) };
    // Carved Pedestal Base
    for y in 46..=63i32 {
        p.cyl_bar(6, y, 24, stone_hi, stone_mid, stone_mid, stone_dk, hex(0x181b22));
    }
    p.hline(5, 45, 26, hex(0xf2c14e));
    p.hline(5, 63, 26, hex(0xc98d24));
    // Sculpted Armored Knight Statue + Raised Sword!
    for y in 22..=44i32 {
        let hw = if y < 30 { 7 } else { 6 };
        p.cyl_bar(18 - hw, y, hw * 2, stone_hi, stone_mid, stone_mid, stone_dk, hex(0x181b22));
    }
    p.cyl_bar(13, 13, 10, stone_hi, stone_mid, stone_mid, stone_dk, hex(0x181b22));
    p.rect(14, 10, 8, 4, hex(0xf2c14e));
    p.rect(16, 16, 4, 2, accent);
    // Upright Ceremonial Greatsword centered in front
    p.vline(18, 22, 22, hex(0xf2f6ff));
    p.hline(13, 24, 11, hex(0xf2c14e));
    p.apply_outline(hex(0x0c0e14));
    p
}

fn generate_cottage(is_white: bool) -> RgbaImage {
    let mut p = RgbaImage::new(56, 56);
    let roof_hi = if is_white { hex(0x4e8ef7) } else { hex(0xe83b46) };
    let roof = if is_white { hex(0x2054b8) } else { hex(0xa8141e) };
    let roof_dk = if is_white { hex(0x0e2963) } else { hex(0x5c0810) };
    // Stone & Timber Cottage / Mason Smithy Walls
    for y in 28..=50i32 {
        if is_white {
            p.cyl_bar(8, y, 40, hex(0xd4c8b4), hex(0xb5a68e), hex(0x8c7e6a), hex(0x5e5447), hex(0x332d28));
        } else {
            p.cyl_bar(8, y, 40, hex(0x6e6a75), hex(0x524e59), hex(0x3b3842), hex(0x25232b), hex(0x141218));
        }
    }
    // Timber Beam Framing
    p.vline(10, 28, 22, hex(0x4d2e18));
    p.vline(45, 28, 22, hex(0x4d2e18));
    p.hline(8, 28, 40, hex(0x4d2e18));
    // Pitched Roof + Stone Chimney + Rising Smoke / Forge Sparks!
    p.rect(38, 8, 7, 16, hex(0x525660));
    p.rect(39, 4, 4, 4, if is_white { hexa(0xdce4ed, 165) } else { hex(0xff6b2b) });
    for y in 12..=28i32 {
        let hw = ((y - 11) as f32 * 1.48).min(24.0) as i32;
        p.cloth_bar(28 - hw, y, hw * 2, roof_hi, roof, roof_dk, 0.2);
    }
    // Warm Glowing Windows & Arched Door (or Glowing Furnace Mouth for Mason Smithy!)
    if is_white {
        p.rect(24, 37, 8, 13, hex(0x5c361b));
        p.rect(14, 35, 6, 7, hex(0xffcf54));
        p.rect(15, 36, 4, 5, hex(0xfff6c4));
        p.rect(36, 35, 6, 7, hex(0xffcf54));
        p.rect(37, 36, 4, 5, hex(0xfff6c4));
    } else {
        p.rect(20, 35, 16, 15, hex(0x181014));
        p.rect(22, 38, 12, 11, hex(0xff5226));
        p.rect(24, 41, 8, 7, hex(0xffc947));
        p.rect(26, 44, 4, 4, hex(0xffffff));
    }
    p.apply_outline(hex(0x0c0d12));
    p
}

fn generate_weapon_rack() -> RgbaImage {
    let mut p = RgbaImage::new(40, 40);
    // Timber A-Frame Rack
    p.rect(4, 32, 32, 4, hex(0x5c381c));
    p.vline(7, 10, 24, hex(0x784b26));
    p.vline(32, 10, 24, hex(0x5c381c));
    p.rect(6, 13, 28, 3, hex(0x8c5a32));
    // 4 Upright Gleaming Spears/Halberds + Central Heraldic Shield
    for sx in [11, 17, 23, 29] {
        p.vline(sx, 7, 26, hex(0x855530));
        p.rect(sx - 1, 3, 3, 5, hex(0xe8f2ff));
    }
    p.rect(15, 16, 10, 13, hex(0xf2c14e));
    p.rect(16, 17, 8, 11, hex(0x1f5ad6));
    p.vline(19, 18, 9, hex(0xf2c14e));
    p.hline(17, 22, 6, hex(0xf2c14e));
    p.apply_outline(hex(0x0c0b0a));
    p
}

fn generate_boulder_flowers() -> RgbaImage {
    let mut p = RgbaImage::new(40, 32);
    // Mossy Granite Boulder Cluster
    for (cx, cy, rx, ry) in [(16, 21, 11, 7), (27, 23, 8, 6)] {
        for y in (cy - ry)..=(cy + ry) {
            for x in (cx - rx)..=(cx + rx) {
                let d = ((x - cx) as f32 / rx as f32).hypot((y - cy) as f32 / ry as f32);
                if d <= 1.0 {
                    let c = if y < cy - 2 { hex(0x9ca4ab) } else if y < cy + 2 { hex(0x6e7680) } else { hex(0x3f4650) };
                    p.px(x, y, c);
                }
            }
        }
    }
    // Lush Moss Cap + Blooming Wildflowers
    p.rect(9, 14, 13, 3, hex(0x529446));
    p.rect(11, 13, 8, 2, hex(0x88cc5e));
    for (fx, fy, col) in [(7, 23, hex(0xffd859)), (22, 26, hex(0x6ef5dc)), (33, 21, hex(0xff7b89)), (15, 12, hex(0xfff4c2))] {
        p.rect(fx, fy, 3, 3, col);
        p.vline(fx + 1, fy + 3, 3, hex(0x3b7342));
    }
    p.apply_outline(hex(0x0c1210));
    p
}

fn generate_crystal_shrine() -> RgbaImage {
    let mut p = RgbaImage::new(44, 68);
    // Carved Stone Pedestal Basin
    for y in 44..=62i32 {
        let hw = 10 + ((y - 44) / 4);
        p.cyl_bar(22 - hw, y, hw * 2, hex(0x8e99a3), hex(0x646f7a), hex(0x424b54), hex(0x282e36), hex(0x161a20));
    }
    p.hline(10, 44, 24, hex(0xf2c14e));
    // Levitating Radiant Arcane Crystal Diamond!
    for y in 8..=38i32 {
        let t = 1.0 - ((y - 23).abs() as f32 / 15.0);
        let hw = (t * 9.0).round() as i32;
        if hw > 0 {
            p.cyl_bar(22 - hw, y, hw * 2, hex(0xe8ffff), hex(0x70f5ff), hex(0x24b8db), hex(0x126b94), hex(0x0a385c));
        }
    }
    // Orbiting Golden Halo Sparkles
    p.rect(7, 21, 3, 3, hex(0xffe680));
    p.rect(34, 18, 3, 3, hex(0xffe680));
    p.rect(21, 4, 2, 2, hex(0xffffff));
    p.apply_outline(hex(0x0a1018));
    p
}

fn generate_bird(frame: usize) -> RgbaImage {
    let mut p = RgbaImage::new(24, 16);
    let body = hex(0x1e222e);
    let wing = hex(0xdbe4f0);
    let tip = hex(0x464e63);
    p.rect(9, 7, 6, 3, body);
    p.px(15, 7, hex(0xf2c14e)); // Golden beak
    if frame == 0 {
        // Wings swept UP
        p.rect(4, 3, 6, 4, wing);
        p.rect(1, 1, 4, 3, tip);
        p.rect(13, 3, 6, 4, wing);
        p.rect(18, 1, 4, 3, tip);
    } else {
        // Wings swept DOWN
        p.rect(4, 9, 6, 4, wing);
        p.rect(1, 11, 4, 3, tip);
        p.rect(13, 9, 6, 4, wing);
        p.rect(18, 11, 4, 3, tip);
    }
    p
}

pub fn prop_castle_w_uv() -> [f32; 4] { uv_rect(0, 300, 64, 96) }
pub fn prop_castle_b_uv() -> [f32; 4] { uv_rect(64, 300, 64, 96) }
pub fn prop_pine_uv() -> [f32; 4] { uv_rect(128, 300, 48, 72) }
pub fn prop_tent_w_uv() -> [f32; 4] { uv_rect(176, 300, 48, 64) }
pub fn prop_tent_b_uv() -> [f32; 4] { uv_rect(224, 300, 48, 64) }
pub fn prop_flame_uv(f: usize) -> [f32; 4] { uv_rect(272 + (f as u32 & 3) * 32, 300, 32, 48) }
pub fn prop_banner_w_uv(f: usize) -> [f32; 4] {
    if (f & 1) == 0 { uv_rect(400, 300, 32, 64) } else { uv_rect(928, 300, 32, 64) }
}
pub fn prop_banner_b_uv(f: usize) -> [f32; 4] {
    if (f & 1) == 0 { uv_rect(432, 300, 32, 64) } else { uv_rect(960, 300, 32, 64) }
}
pub fn prop_lantern_post_uv() -> [f32; 4] { uv_rect(992, 300, 24, 56) }
pub fn prop_butterfly_uv(f: usize) -> [f32; 4] { uv_rect(992 + (f as u32 & 1) * 16, 360, 16, 16) }
pub fn prop_shadow_uv() -> [f32; 4] { uv_rect(464, 300, 32, 24) }
pub fn ov_selection_rune_uv() -> [f32; 4] { uv_rect(512, 300, 32, 32) }
pub fn ov_legal_gem_uv() -> [f32; 4] { uv_rect(544, 300, 24, 24) }
pub fn ov_capture_swords_uv() -> [f32; 4] { uv_rect(576, 300, 32, 32) }
pub fn ov_last_move_uv() -> [f32; 4] { uv_rect(608, 300, 32, 32) }
pub fn ov_check_sigil_uv() -> [f32; 4] { uv_rect(640, 300, 32, 32) }
pub fn ov_torch_glow_uv() -> [f32; 4] { uv_rect(672, 300, 32, 32) }
pub fn prop_oak_uv() -> [f32; 4] { uv_rect(720, 300, 48, 64) }
pub fn prop_runestone_uv() -> [f32; 4] { uv_rect(768, 300, 48, 72) }
pub fn prop_trebuchet_uv() -> [f32; 4] { uv_rect(816, 300, 64, 76) }
pub fn ov_slash_burst_uv() -> [f32; 4] { uv_rect(880, 300, 48, 48) }
// Row 4 (y = 404..512): v5.4 + v6.0 Rich HD-2D Living World Props!
pub fn prop_watchtower_w_uv() -> [f32; 4] { uv_rect(0, 404, 48, 96) }
pub fn prop_watchtower_b_uv() -> [f32; 4] { uv_rect(48, 404, 48, 96) }
pub fn prop_palisade_uv() -> [f32; 4] { uv_rect(96, 404, 48, 48) }
pub fn prop_campfire_uv(f: usize) -> [f32; 4] {
    if (f & 1) == 0 { uv_rect(144, 404, 32, 36) } else { uv_rect(980, 404, 32, 36) }
}
pub fn prop_arch_gate_w_uv() -> [f32; 4] { uv_rect(180, 404, 64, 72) }
pub fn prop_arch_gate_b_uv() -> [f32; 4] { uv_rect(248, 404, 64, 72) }
pub fn prop_windmill_uv(f: usize) -> [f32; 4] {
    if (f & 1) == 0 { uv_rect(316, 404, 64, 88) } else { uv_rect(912, 404, 64, 88) }
}
pub fn prop_galley_w_uv() -> [f32; 4] { uv_rect(384, 404, 64, 56) }
pub fn prop_galley_b_uv() -> [f32; 4] { uv_rect(452, 404, 64, 56) }
pub fn prop_statue_w_uv() -> [f32; 4] { uv_rect(520, 404, 36, 68) }
pub fn prop_statue_b_uv() -> [f32; 4] { uv_rect(560, 404, 36, 68) }
pub fn prop_cottage_w_uv() -> [f32; 4] { uv_rect(600, 404, 56, 56) }
pub fn prop_cottage_b_uv() -> [f32; 4] { uv_rect(660, 404, 56, 56) }
pub fn prop_weapon_rack_uv() -> [f32; 4] { uv_rect(720, 404, 40, 40) }
pub fn prop_boulder_flowers_uv() -> [f32; 4] { uv_rect(764, 404, 40, 32) }
pub fn prop_crystal_shrine_uv() -> [f32; 4] { uv_rect(808, 404, 44, 68) }
pub fn prop_bird_uv(f: usize) -> [f32; 4] { uv_rect(856 + (f as u32 & 1) * 28, 404, 24, 16) }
pub fn prop_stone_well_uv() -> [f32; 4] { uv_rect(980, 444, 36, 40) }

/// Builds the complete 1024x512 Songs of Conquest HD-2D Sprite Atlas (48 warrior frames + all diorama props & pixel overlays)!
pub fn build_hd2d_sprite_atlas() -> RgbaImage {
    let mut atlas = RgbaImage::new(1024, 512);
    for color in [Color::White, Color::Black] {
        for kind in [
            PieceKind::Pawn,
            PieceKind::Knight,
            PieceKind::Bishop,
            PieceKind::Rook,
            PieceKind::Queen,
            PieceKind::King,
        ] {
            let slot = (color as u32) * 6 + (kind as u32);
            for frame in 0..4usize {
                let idx = slot * 4 + frame as u32;
                let col = idx % 16;
                let row = idx / 16;
                let spr = generate_warrior_sprite(kind, color, frame);
                atlas.blit(&spr, col * 64, row * 96);
            }
        }
    }
    atlas.blit(&generate_castle_w(), 0, 300);
    atlas.blit(&generate_castle_b(), 64, 300);
    atlas.blit(&generate_pine(), 128, 300);
    atlas.blit(&generate_tent(true), 176, 300);
    atlas.blit(&generate_tent(false), 224, 300);
    for f in 0..4usize {
        atlas.blit(&generate_flame(f), 272 + f as u32 * 32, 300);
    }
    atlas.blit(&generate_banner_frame(true, 0), 400, 300);
    atlas.blit(&generate_banner_frame(false, 0), 432, 300);
    atlas.blit(&generate_banner_frame(true, 1), 928, 300);
    atlas.blit(&generate_banner_frame(false, 1), 960, 300);
    atlas.blit(&generate_lantern_post(), 992, 300);
    atlas.blit(&generate_butterfly(0), 992, 360);
    atlas.blit(&generate_butterfly(1), 1008, 360);
    atlas.blit(&generate_shadow(), 464, 300);
    atlas.blit(&generate_ov_selection_rune(), 512, 300);
    atlas.blit(&generate_ov_legal_gem(), 544, 300);
    atlas.blit(&generate_ov_capture_swords(), 576, 300);
    atlas.blit(&generate_ov_last_move(), 608, 300);
    atlas.blit(&generate_ov_check_sigil(), 640, 300);
    atlas.blit(&generate_ov_torch_glow(), 672, 300);
    atlas.blit(&generate_oak(), 720, 300);
    atlas.blit(&generate_runestone(), 768, 300);
    atlas.blit(&generate_trebuchet(), 816, 300);
    atlas.blit(&generate_slash_burst(), 880, 300);
    atlas.blit(&generate_watchtower(true), 0, 404);
    atlas.blit(&generate_watchtower(false), 48, 404);
    atlas.blit(&generate_palisade(), 96, 404);
    atlas.blit(&generate_campfire_frame(0), 144, 404);
    atlas.blit(&generate_arch_gate(true), 180, 404);
    atlas.blit(&generate_arch_gate(false), 248, 404);
    atlas.blit(&generate_windmill_frame(0), 316, 404);
    atlas.blit(&generate_galley(true), 384, 404);
    atlas.blit(&generate_galley(false), 452, 404);
    atlas.blit(&generate_statue(true), 520, 404);
    atlas.blit(&generate_statue(false), 560, 404);
    atlas.blit(&generate_cottage(true), 600, 404);
    atlas.blit(&generate_cottage(false), 660, 404);
    atlas.blit(&generate_weapon_rack(), 720, 404);
    atlas.blit(&generate_boulder_flowers(), 764, 404);
    atlas.blit(&generate_crystal_shrine(), 808, 404);
    atlas.blit(&generate_bird(0), 856, 404);
    atlas.blit(&generate_bird(1), 884, 404);
    atlas.blit(&generate_windmill_frame(1), 912, 404);
    atlas.blit(&generate_campfire_frame(1), 980, 404);
    atlas.blit(&generate_stone_well(), 980, 444);
    atlas
}

fn draw_pixel_glyph_5x7(img: &mut RgbaImage, ch: char, cx: i32, cy: i32, scale: i32, col: [u8; 4]) {
    let rows: [u8; 7] = match ch {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        _ => [0; 7],
    };
    let x0 = cx - (5 * scale) / 2;
    let y0 = cy - (7 * scale) / 2;
    for (ry, bits) in rows.iter().enumerate() {
        for rx in 0..5 {
            if (bits >> (4 - rx)) & 1 != 0 {
                img.rect(x0 + rx * scale, y0 + ry as i32 * scale, scale, scale, col);
            }
        }
    }
}

// ==================== 640x640 HAND-CRAFTED PIXEL-ART STONE FLAGSTONE CHESSBOARD ====================
pub fn build_hd2d_board_texture() -> RgbaImage {
    const S: u32 = 640;
    const B: i32 = 64;
    let mut img = RgbaImage::new(S, S);
    let mut rng = SeededRng::new(80801);

    let light = [hex(0xe7d9b8), hex(0xd7c39b), hex(0xf2e6cb), hex(0xbfa67a), hex(0x8c7654), hex(0x69553b)];
    let dark = [hex(0x315148), hex(0x253f38), hex(0x41685c), hex(0x1b2f2a), hex(0x13221f), hex(0x0c1614)];
    let moss_l = [hex(0x5c9446), hex(0x427034), hex(0x85c25e), hex(0x2d5026)];
    let moss_d = [hex(0x3c8a64), hex(0x265c44), hex(0x5ec48c), hex(0x1a3f30)];
    let rim_a = hex(0x2f2925);
    let rim_b = hex(0x26211e);
    let rim_hi = hex(0x594c3f);
    let trim_a = hex(0xf2c152);
    let trim_b = hex(0xc98e2c);

    // 1. Stone Fortress Border Rim
    for y in 0..S as i32 {
        for x in 0..S as i32 {
            if x >= B && x < S as i32 - B && y >= B && y < S as i32 - B {
                continue;
            }
            let outer_edge = x <= 2 || y <= 2 || x >= S as i32 - 3 || y >= S as i32 - 3;
            let outer_bevel = x <= 6 || y <= 6 || x >= S as i32 - 7 || y >= S as i32 - 7;
            let inner_rim = x >= B - 5 && x < S as i32 - B + 5 && y >= B - 5 && y < S as i32 - B + 5;
            let dither = ((x + y) & 1) == 0;
            let rv = rng.next();
            let mut col = if dither { rim_a } else { rim_b };
            if rv < 0.08 { col = hex(0x141214); } else if rv > 0.92 { col = rim_hi; }
            if x % 32 == 0 || y % 32 == 0 { col = hex(0x110f10); } else if x % 32 == 1 || y % 32 == 1 { col = rim_hi; }
            if outer_edge { col = hex(0x0a090a); }
            else if outer_bevel { col = if x <= 6 || y <= 6 { rim_hi } else { hex(0x151214) }; }
            if inner_rim {
                let gl = x == B - 3 || x == B - 2 || x == S as i32 - B + 1 || x == S as i32 - B + 2
                    || y == B - 3 || y == B - 2 || y == S as i32 - B + 1 || y == S as i32 - B + 2;
                col = if gl { if dither { trim_a } else { trim_b } } else { hex(0x121010) };
            }
            if !outer_edge && !inner_rim && (x < 18 || x > S as i32 - 19 || y < 18 || y > S as i32 - 19) && rv < 0.14 {
                col = if rv < 0.05 { hex(0x7cb856) } else if rv < 0.10 { hex(0x4a7d3c) } else { hex(0x2e542c) };
            }
            img.px(x, y, col);
        }
    }

    // 2. 4 Corner Bastion Brass Clasps
    for (cx, cy) in [(6, 6), (S as i32 - 58, 6), (6, S as i32 - 58), (S as i32 - 58, S as i32 - 58)] {
        img.rect(cx, cy, 52, 52, hex(0x141114));
        img.rect(cx + 3, cy + 3, 46, 46, rim_a);
        img.rect(cx + 3, cy + 3, 46, 3, trim_b);
        img.rect(cx + 3, cy + 46, 46, 3, trim_b);
        img.rect(cx + 3, cy + 3, 3, 46, trim_b);
        img.rect(cx + 46, cy + 3, 3, 46, trim_b);
        for (rx, ry) in [(8, 8), (40, 8), (8, 40), (40, 40)] {
            img.rect(cx + rx, cy + ry, 4, 4, trim_a);
        }
    }

    // 3. 64 Hand-Chiseled Stone Flagstones (4 variants per color, moss, studs, arcane runes!)
    let mut make_tile = |is_light: bool, variant: usize, seed: u64| -> RgbaImage {
        let mut t = RgbaImage::new(64, 64);
        let mut r = SeededRng::new(seed);
        let pal = if is_light { &light } else { &dark };
        let moss = if is_light { &moss_l } else { &moss_d };
        let gold_hi = if is_light { hex(0xf4c553) } else { hex(0x4df5d8) };
        let gold_d = if is_light { hex(0x9c6e26) } else { hex(0x1b8a78) };

        for y in 0..64i32 {
            for x in 0..64i32 {
                let edge = x <= 1 || y <= 1 || x >= 62 || y >= 62;
                let bevel = x <= 3 || y <= 3 || x >= 60 || y >= 60;
                let dither = ((x + y) & 1) == 0;
                let rv = r.next();
                let mut col = if x + y < 44 {
                    if rv > 0.35 { pal[0] } else { pal[2] }
                } else if x + y > 84 {
                    if dither { pal[1] } else { pal[3] }
                } else if rv > 0.5 { pal[0] } else { pal[1] };
                if rv < 0.055 { col = pal[3]; } else if rv > 0.955 { col = pal[2]; }

                let (mortar, lip) = match variant {
                    0 => ((y == 31 && x > 5 && x < 58) || (x == 34 && y > 31 && y < 58), (y == 32 && x > 5 && x < 58) || (x == 35 && y > 32 && y < 58)),
                    1 => ((y == 22 && x > 5 && x < 58) || (y == 44 && x > 5 && x < 58), (y == 23 && x > 5 && x < 58) || (y == 45 && x > 5 && x < 58)),
                    2 => ((x == 31 && y > 5 && y < 58) || (y == 36 && x > 5 && x < 31), (x == 32 && y > 5 && y < 58)),
                    _ => (((x - y).abs() == 1 && x > 14 && x < 50 && (x + y) % 5 != 0), (x - y == 2 && x > 14 && x < 50)),
                };
                if mortar { col = pal[4]; } else if lip { col = pal[2]; }
                if edge { col = pal[5]; } else if bevel {
                    let lit = (x <= 3 || y <= 3) && !(x >= 60 || y >= 60);
                    col = if lit { pal[2] } else { pal[3] };
                }
                let cdist = (x + y).min((63 - x) + y).min(x + (63 - y)).min((63 - x) + (63 - y));
                let mreach = if variant == 1 || variant == 3 { 15 } else { 11 };
                if !edge && cdist < mreach && rv < (0.64 - cdist as f32 * 0.036) {
                    col = moss[(r.next() * 4.0) as usize % 4];
                }
                let sx = x == 6 || x == 7 || x == 56 || x == 57;
                let sy = y == 6 || y == 7 || y == 56 || y == 57;
                if sx && sy {
                    let tl = (x == 6 || x == 56) && (y == 6 || y == 56);
                    col = if tl { gold_hi } else { gold_d };
                }
                t.px(x, y, col);
            }
        }
        if is_light && (variant == 0 || variant == 2) {
            for i in -7..=7i32 {
                let d = 7 - i.abs();
                t.px(32 + i, 32 - d, pal[3]);
                t.px(32 + i, 32 + d, pal[3]);
            }
            t.rect(31, 31, 2, 2, gold_hi);
        }
        if !is_light {
            let ro: i32 = if variant % 2 == 0 { 10 } else { 8 };
            for i in -ro..=ro {
                let d = ro - i.abs();
                t.px(32 + i, 32 - d, hexa(0x42f5d4, 90));
                t.px(32 + i, 32 + d, hexa(0x42f5d4, 90));
            }
        }
        t
    };

    let l_vars: Vec<RgbaImage> = (0..4).map(|v| make_tile(true, v, 1100 + v as u64 * 313)).collect();
    let d_vars: Vec<RgbaImage> = (0..4).map(|v| make_tile(false, v, 2200 + v as u64 * 419)).collect();
    for rank_idx in 0..8usize {
        for file_idx in 0..8usize {
            let chess_rank = 7 - rank_idx;
            let is_light = (file_idx + chess_rank) % 2 == 1;
            let variant = (file_idx * 3 + chess_rank * 5 + if is_light { 1 } else { 2 }) % 4;
            let stamp = if is_light { &l_vars[variant] } else { &d_vars[variant] };
            img.blit(stamp, (B as usize + file_idx * 64) as u32, (B as usize + rank_idx * 64) as u32);
        }
    }

    // 4. Crisp Engraved Brass Coordinate Plaques inlaid straight into all 4 stone borders (A-H & 1-8!)
    let files = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'];
    let ranks = ['8', '7', '6', '5', '4', '3', '2', '1'];
    let mut draw_plaque = |px: i32, py: i32, ch: char| {
        img.rect(px - 14, py - 13, 28, 26, hex(0x141214));
        img.rect(px - 13, py - 12, 26, 1, trim_b);
        img.rect(px - 13, py + 11, 26, 1, trim_b);
        draw_pixel_glyph_5x7(&mut img, ch, px, py, 2, trim_a);
    };
    for i in 0..8usize {
        let pos = B + i as i32 * 64 + 32;
        draw_plaque(pos, S as i32 - 32, files[i]);
        draw_plaque(pos, 32, files[i]);
        draw_plaque(32, pos, ranks[i]);
        draw_plaque(S as i32 - 32, pos, ranks[i]);
    }
    img
}

// ==================== 1024x1024 SONGS OF CONQUEST COURTYARD CLEARING, MOAT & BRIDGES ====================
pub fn build_hd2d_courtyard_texture() -> RgbaImage {
    const S: i32 = 1024;
    const HALF: f32 = 512.0;
    let mut img = RgbaImage::new(S as u32, S as u32);
    let mut rng = SeededRng::new(44129);

    let turf = [hex(0x1e382b), hex(0x172d24), hex(0x264533), hex(0x11221c), hex(0x2f543b)];
    let water = [hex(0x0f2d36), hex(0x174852), hex(0x266b75), hex(0x7ef2e6)];
    let rim_a = hex(0x2f2925);
    let rim_b = hex(0x26211e);
    let rim_hi = hex(0x594c3f);
    let trim_a = hex(0xf2c152);
    let void_bg = hex(0x091213);

    for y in (0..S).step_by(2) {
        for x in (0..S).step_by(2) {
            let dx = (x as f32 - HALF) / HALF;
            let dy = (y as f32 - HALF) / HALF;
            let dist = dx.hypot(dy);
            let ang = dy.atan2(dx);
            let rv = rng.next();
            let dither = (((x >> 1) + (y >> 1)) & 1) == 0;
            let moat_wave = (ang * 4.0 + 0.5).sin() * 0.022 + (ang * 8.0).cos() * 0.008;
            let moat_dist = (dist - (0.63 + moat_wave)).abs();
            let on_ns = dx.abs() < 0.115;
            let on_ew = dy.abs() < 0.075 && dist < 0.72;

            let col = if dist > 0.96 {
                if ((x + y) & 6) == 0 { hex(0x0c1b1c) } else { void_bg }
            } else if dist > 0.87 {
                if dither { turf[3] } else { hex(0x0d1d1c) }
            } else if !on_ns && !on_ew && moat_dist < 0.056 {
                if moat_dist > 0.047 { hex(0x141318) }
                else if moat_dist > 0.041 { rim_hi }
                else if rv > 0.91 && (((x >> 1) + (y >> 1)) % 5 == 0) { water[3] }
                else if moat_dist > 0.033 && dither { water[2] }
                else if moat_dist < 0.018 { water[0] } else if dither { water[1] } else { water[2] }
            } else if dist > 0.69 {
                let patch = (dx * 9.0).sin() * (dy * 9.0).cos();
                if patch > 0.25 { turf[2] } else if rv > 0.45 { turf[1] } else { turf[3] }
            } else {
                turf[(rv * 5.0) as usize % 5]
            };
            img.rect(x, y, 2, 2, col);
        }
    }

    // Flagstone Citadel Courtyard Apron around 10x10 War-Table (with Subtle Cracks, Corner Moss & Fallen Golden Leaves!)
    let amin = 228;
    let amax = S - 228;
    for y in (amin..amax).step_by(16) {
        for x in (amin..amax).step_by(16) {
            if x > 296 && x < S - 312 && y > 296 && y < S - 312 { continue; }
            let chk = (((x + y) >> 4) & 1) == 0;
            let rv = rng.next();
            img.rect(x, y, 16, 16, hex(0x0d0d10));
            img.rect(x + 1, y + 1, 14, 14, if chk { rim_a } else { rim_b });
            img.hline(x + 1, y + 1, 14, rim_hi);
            // Subtle flagstone cracks, mossy corner tufts & warm golden courtyard leaves!
            if rv < 0.14 {
                img.rect(x + 4, y + 5, 6, 1, hex(0x161416));
                img.rect(x + 9, y + 6, 1, 5, hex(0x161416));
            } else if rv > 0.88 {
                img.rect(x + 2, y + 11, 4, 3, hex(0x3a6e3e));
                img.rect(x + 3, y + 11, 2, 2, hex(0x62a852));
            } else if rv > 0.79 && rv <= 0.85 {
                img.rect(x + 6, y + 7, 3, 2, hex(0xe8a838));
                img.px(x + 8, y + 6, hex(0xffd266));
            }
        }
    }
    // Inlaid Golden Corner Courtyard Medallions framing the outer flagstone corners!
    for &(cx, cy) in &[(248, 248), (S - 248, 248), (248, S - 248), (S - 248, S - 248)] {
        img.rect(cx - 10, cy - 10, 20, 20, hex(0x161314));
        img.rect(cx - 8, cy - 8, 16, 16, trim_a);
        img.rect(cx - 6, cy - 6, 12, 12, rim_a);
        img.rect(cx - 3, cy - 3, 6, 6, hex(0xffdc78));
    }

    // North & South Cobblestone Causeway Bridges + Agatha Blue & Mason Red Runners + Braziers!
    for y in (36..S - 36).step_by(8) {
        if y > 268 && y < S - 268 { continue; }
        let is_north = y < 512;
        img.rect(444, y, 16, 8, hex(0x0e0d12));
        img.rect(564, y, 16, 8, hex(0x0e0d12));
        img.rect(446, y + 1, 12, 6, if y % 16 == 0 { rim_hi } else { rim_a });
        img.rect(566, y + 1, 12, 6, if y % 16 == 0 { rim_hi } else { rim_a });
        if y % 40 == 0 {
            img.rect(450, y + 2, 4, 4, hex(0xffcb57));
            img.rect(570, y + 2, 4, 4, hex(0xffcb57));
        }
        img.rect(462, y, 100, 8, if y % 16 == 0 { rim_a } else { rim_b });
        img.rect(496, y, 32, 8, if is_north { hex(0xa8141e) } else { hex(0x174eb5) });
        img.rect(494, y, 2, 8, trim_a);
        img.rect(528, y, 2, 8, trim_a);
    }

    // East & West Arched Stone Footbridges crossing the shimmering moat to the Highland Villages & Forges!
    for x in (68..S - 68).step_by(8) {
        if x > 224 && x < S - 224 { continue; }
        img.rect(x, 476, 8, 12, hex(0x0e0d12));
        img.rect(x, 536, 8, 12, hex(0x0e0d12));
        img.rect(x + 1, 478, 6, 8, if x % 16 == 0 { rim_hi } else { rim_a });
        img.rect(x + 1, 538, 6, 8, if x % 16 == 0 { rim_hi } else { rim_a });
        img.rect(x, 488, 8, 48, if x % 16 == 0 { rim_a } else { rim_b });
        img.rect(x, 508, 8, 8, hex(0x524536));
        if x % 32 == 0 {
            img.rect(x + 2, 480, 4, 4, hex(0xffcb57));
            img.rect(x + 2, 540, 4, 4, hex(0xffcb57));
        }
    }

    // Warm Cobblestone Footpaths winding from the courtyard out to the outer campfires, windmills & cottages!
    for &(sx, sy) in &[(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        for step in 0..56 {
            let t = step as f32 / 55.0;
            let px = (512.0 + sx * (240.0 + t * 170.0)) as i32;
            let py = (512.0 + sy * (180.0 + t * 195.0 + (t * 4.5).sin() * 24.0)) as i32;
            let dist = ((px as f32 - HALF) / HALF).hypot((py as f32 - HALF) / HALF);
            if (dist - 0.63).abs() < 0.055 { continue; }
            img.rect(px - 6, py - 6, 12, 12, if step % 2 == 0 { hex(0x473a2c) } else { hex(0x3a2f24) });
            img.rect(px - 3, py - 3, 6, 6, hex(0x5c4c3a));
        }
    }

    // Wildflowers, Grass Tufts & Floating Moat Lily Pads across the clearing!
    let flowers = [hex(0xffd859), hex(0x6ef5dc), hex(0xff7b89), hex(0xfff4d4)];
    for _ in 0..540 {
        let fx = 64 + (rng.next() * (S - 128) as f32) as i32;
        let fy = 64 + (rng.next() * (S - 128) as f32) as i32;
        if fx > 218 && fx < S - 218 && fy > 218 && fy < S - 218 { continue; }
        if fx > 438 && fx < 586 { continue; }
        let dist = ((fx as f32 - HALF) / HALF).hypot((fy as f32 - HALF) / HALF);
        if dist > 0.86 { continue; }
        if (dist - 0.63).abs() < 0.044 {
            // Floating emerald moat lily pads with occasional pink lotus blossom!
            if rng.next() < 0.35 {
                img.rect(fx - 3, fy - 2, 7, 5, hex(0x286e46));
                img.rect(fx - 2, fy - 1, 5, 3, hex(0x4cb062));
                if rng.next() < 0.42 {
                    img.rect(fx, fy - 1, 2, 2, hex(0xff9eb5));
                }
            }
            continue;
        }
        if (dist - 0.63).abs() < 0.085 { continue; }
        img.rect(fx, fy, 2, 5, hex(0x3b7342));
        img.rect(fx - 2, fy + 1, 2, 4, hex(0x73bd58));
        if rng.next() < 0.38 {
            img.rect(fx, fy - 1, 3, 3, flowers[(rng.next() * 4.0) as usize % 4]);
        }
    }
    img
}
