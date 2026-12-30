// DIRECT 1-TO-1 PORT OF v4.3.0 src/scene/lichessSprites.js!
// Ultra-Crisp 256x256 Anti-Aliased Grandmaster Staunton Bézier Vector Piece Set for Lichess Mode!
// Exact cubic/quadratic Bézier silhouettes, warm studio ivory-champagne vs obsidian-graphite gradients,
// inner engraving lines, specular highlights, and soft radial contact drop shadow via pure-Rust tiny-skia.

use tiny_skia::{
    Color as SkColor, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path,
    PathBuilder, Pixmap, Point, SpreadMode, Stroke, Transform,
};

use crate::chess_core::{Color, PieceKind};

#[inline]
fn rgba(r: u8, g: u8, b: u8, a: u8) -> SkColor {
    SkColor::from_rgba8(r, g, b, a)
}

fn fill_and_stroke(
    pm: &mut Pixmap,
    path: &Path,
    fill_paint: &Paint<'_>,
    outline_col: SkColor,
    line_width: f32,
) {
    pm.fill_path(path, fill_paint, FillRule::Winding, Transform::identity(), None);
    let mut sp = Paint::default();
    sp.set_color(outline_col);
    sp.anti_alias = true;
    let mut stroke = Stroke::default();
    stroke.width = line_width;
    stroke.line_join = LineJoin::Round;
    stroke.line_cap = LineCap::Round;
    pm.stroke_path(path, &sp, &stroke, Transform::identity(), None);
}

fn stroke_only(pm: &mut Pixmap, path: &Path, col: SkColor, width: f32) {
    let mut sp = Paint::default();
    sp.set_color(col);
    sp.anti_alias = true;
    let mut stroke = Stroke::default();
    stroke.width = width;
    stroke.line_join = LineJoin::Round;
    stroke.line_cap = LineCap::Round;
    pm.stroke_path(path, &sp, &stroke, Transform::identity(), None);
}

fn ellipse_path(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<Path> {
    let k = 0.55228475;
    let ox = rx * k;
    let oy = ry * k;
    let mut pb = PathBuilder::new();
    pb.move_to(cx - rx, cy);
    pb.cubic_to(cx - rx, cy - oy, cx - ox, cy - ry, cx, cy - ry);
    pb.cubic_to(cx + ox, cy - ry, cx + rx, cy - oy, cx + rx, cy);
    pb.cubic_to(cx + rx, cy + oy, cx + ox, cy + ry, cx, cy + ry);
    pb.cubic_to(cx - ox, cy + ry, cx - rx, cy + oy, cx - rx, cy);
    pb.close();
    pb.finish()
}

fn draw_base_pedestal(
    pm: &mut Pixmap,
    y_bot: f32,
    half_w: f32,
    main_paint: &Paint<'_>,
    outline: SkColor,
    inner_line: SkColor,
) {
    let mut pb = PathBuilder::new();
    pb.move_to(128.0 - half_w, y_bot);
    pb.quad_to(128.0, y_bot + 8.0, 128.0 + half_w, y_bot);
    pb.line_to(128.0 + half_w - 6.0, y_bot - 20.0);
    pb.quad_to(128.0, y_bot - 14.0, 128.0 - half_w + 6.0, y_bot - 20.0);
    pb.close();
    if let Some(p) = pb.finish() {
        fill_and_stroke(pm, &p, main_paint, outline, 6.0);
    }

    let mut pb2 = PathBuilder::new();
    pb2.move_to(128.0 - half_w + 10.0, y_bot - 10.0);
    pb2.quad_to(128.0, y_bot - 4.0, 128.0 + half_w - 10.0, y_bot - 10.0);
    if let Some(p) = pb2.finish() {
        stroke_only(pm, &p, inner_line, 2.8);
    }
}

/// Generates an exact 256x256 straight-alpha RGBA image for a Lichess Grandmaster Staunton piece.
pub fn generate_lichess_piece_rgba(kind: PieceKind, color: Color) -> (u32, u32, Vec<u8>) {
    const S: u32 = 256;
    let mut pm = Pixmap::new(S, S).expect("pixmap 256");
    let is_w = color == Color::White;

    let main_shader = if is_w {
        LinearGradient::new(
            Point::from_xy(52.0, 32.0),
            Point::from_xy(206.0, 226.0),
            vec![
                GradientStop::new(0.0, rgba(255, 254, 250, 255)),
                GradientStop::new(0.42, rgba(248, 240, 224, 255)),
                GradientStop::new(0.80, rgba(224, 208, 178, 255)),
                GradientStop::new(1.0, rgba(192, 170, 134, 255)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
    } else {
        LinearGradient::new(
            Point::from_xy(52.0, 32.0),
            Point::from_xy(206.0, 226.0),
            vec![
                GradientStop::new(0.0, rgba(78, 86, 104, 255)),
                GradientStop::new(0.30, rgba(38, 43, 55, 255)),
                GradientStop::new(0.72, rgba(18, 21, 28, 255)),
                GradientStop::new(1.0, rgba(9, 10, 14, 255)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
    };
    let mut main_paint = Paint::default();
    main_paint.shader = main_shader.unwrap();
    main_paint.anti_alias = true;

    let hi_stroke = if is_w {
        rgba(255, 255, 255, 232)
    } else {
        rgba(220, 232, 255, 135)
    };
    let inner_line = if is_w {
        rgba(64, 54, 42, 255)
    } else {
        rgba(232, 204, 146, 255)
    };
    let outline = if is_w {
        rgba(24, 21, 18, 255)
    } else {
        rgba(6, 7, 11, 255)
    };
    let accent_col = if is_w {
        rgba(224, 174, 68, 255)
    } else {
        rgba(236, 168, 66, 255)
    };

    // Soft studio contact drop shadow underneath pedestal (3 feathered concentric ellipses!)
    for (rx, ry, alpha) in [(84.0f32, 18.0f32, 34u8), (64.0, 14.0, 44), (42.0, 9.0, 48)] {
        if let Some(sh_path) = ellipse_path(128.0, 226.0, rx, ry) {
            let mut shp = Paint::default();
            shp.set_color(rgba(0, 0, 0, alpha));
            shp.anti_alias = true;
            pm.fill_path(&sh_path, &shp, FillRule::Winding, Transform::identity(), None);
        }
    }

    match kind {
        PieceKind::Pawn => {
            let mut pb = PathBuilder::new();
            pb.move_to(64.0, 222.0);
            pb.quad_to(128.0, 230.0, 192.0, 222.0);
            pb.cubic_to(186.0, 194.0, 162.0, 178.0, 152.0, 158.0);
            pb.cubic_to(146.0, 144.0, 145.0, 130.0, 150.0, 118.0);
            pb.line_to(106.0, 118.0);
            pb.cubic_to(111.0, 130.0, 110.0, 144.0, 104.0, 158.0);
            pb.cubic_to(94.0, 178.0, 70.0, 194.0, 64.0, 222.0);
            pb.close();
            if let Some(p) = pb.finish() {
                fill_and_stroke(&mut pm, &p, &main_paint, outline, 6.5);
            }
            if let Some(p) = ellipse_path(128.0, 118.0, 34.0, 10.0) {
                fill_and_stroke(&mut pm, &p, &main_paint, outline, 5.5);
            }
            if let Some(p) = ellipse_path(128.0, 82.0, 33.0, 33.0) {
                fill_and_stroke(&mut pm, &p, &main_paint, outline, 6.5);
            }
            // Specular highlight arc on sphere
            let mut hi = PathBuilder::new();
            hi.move_to(106.0, 74.0);
            hi.quad_to(108.0, 58.0, 124.0, 58.0);
            if let Some(p) = hi.finish() {
                stroke_only(&mut pm, &p, hi_stroke, 5.0);
            }
            let mut bnd = PathBuilder::new();
            bnd.move_to(80.0, 206.0);
            bnd.quad_to(128.0, 214.0, 176.0, 206.0);
            if let Some(p) = bnd.finish() {
                stroke_only(&mut pm, &p, inner_line, 3.0);
            }
        }
        PieceKind::Rook => {
            let mut pb = PathBuilder::new();
            pb.move_to(58.0, 222.0);
            pb.line_to(198.0, 222.0);
            pb.line_to(190.0, 196.0);
            pb.line_to(174.0, 184.0);
            pb.line_to(168.0, 108.0);
            pb.line_to(186.0, 92.0);
            pb.line_to(186.0, 52.0);
            pb.line_to(162.0, 52.0);
            pb.line_to(162.0, 70.0);
            pb.line_to(142.0, 70.0);
            pb.line_to(142.0, 52.0);
            pb.line_to(114.0, 52.0);
            pb.line_to(114.0, 70.0);
            pb.line_to(94.0, 70.0);
            pb.line_to(94.0, 52.0);
            pb.line_to(70.0, 52.0);
            pb.line_to(70.0, 92.0);
            pb.line_to(88.0, 108.0);
            pb.line_to(82.0, 184.0);
            pb.line_to(66.0, 196.0);
            pb.close();
            if let Some(p) = pb.finish() {
                fill_and_stroke(&mut pm, &p, &main_paint, outline, 6.5);
            }
            for (x1, x2, y) in [
                (74.0, 182.0, 92.0),
                (88.0, 168.0, 108.0),
                (82.0, 174.0, 184.0),
                (68.0, 188.0, 198.0),
            ] {
                let mut l = PathBuilder::new();
                l.move_to(x1, y);
                l.line_to(x2, y);
                if let Some(p) = l.finish() {
                    stroke_only(&mut pm, &p, inner_line, 3.2);
                }
            }
            let mut hi = PathBuilder::new();
            hi.move_to(98.0, 118.0);
            hi.line_to(94.0, 174.0);
            if let Some(p) = hi.finish() {
                stroke_only(&mut pm, &p, hi_stroke, 5.5);
            }
            // Crisp upper merlon bevel glints + recessed fortress window embrasure
            let mut mhi = PathBuilder::new();
            mhi.move_to(78.0, 62.0);
            mhi.line_to(78.0, 84.0);
            mhi.move_to(122.0, 62.0);
            mhi.line_to(122.0, 84.0);
            if let Some(p) = mhi.finish() {
                stroke_only(&mut pm, &p, hi_stroke, 4.0);
            }
            if let Some(win) = ellipse_path(128.0, 144.0, 6.0, 13.0) {
                let mut wp = Paint::default();
                wp.set_color(inner_line);
                wp.anti_alias = true;
                pm.fill_path(&win, &wp, FillRule::Winding, Transform::identity(), None);
            }
        }
        PieceKind::Knight => {
            draw_base_pedestal(&mut pm, 224.0, 74.0, &main_paint, outline, inner_line);
            let mut pb = PathBuilder::new();
            pb.move_to(74.0, 206.0);
            pb.cubic_to(72.0, 166.0, 98.0, 146.0, 110.0, 128.0);
            pb.cubic_to(96.0, 132.0, 76.0, 144.0, 62.0, 140.0);
            pb.cubic_to(50.0, 136.0, 48.0, 120.0, 58.0, 110.0);
            pb.cubic_to(70.0, 94.0, 86.0, 76.0, 102.0, 58.0);
            pb.line_to(106.0, 36.0);
            pb.line_to(124.0, 50.0);
            pb.line_to(138.0, 34.0);
            pb.line_to(146.0, 52.0);
            pb.cubic_to(186.0, 68.0, 202.0, 118.0, 194.0, 168.0);
            pb.cubic_to(190.0, 184.0, 186.0, 196.0, 184.0, 206.0);
            pb.close();
            if let Some(p) = pb.finish() {
                fill_and_stroke(&mut pm, &p, &main_paint, outline, 6.5);
            }
            let mut mane = PathBuilder::new();
            mane.move_to(144.0, 64.0);
            mane.cubic_to(176.0, 86.0, 184.0, 132.0, 172.0, 192.0);
            if let Some(p) = mane.finish() {
                stroke_only(&mut pm, &p, inner_line, 3.5);
            }
            let mut ep = Paint::default();
            ep.set_color(inner_line);
            ep.anti_alias = true;
            if let Some(eye) = ellipse_path(98.0, 86.0, 6.5, 4.5) {
                pm.fill_path(&eye, &ep, FillRule::Winding, Transform::identity(), None);
            }
            if let Some(nos) = ellipse_path(68.0, 123.0, 3.8, 3.8) {
                pm.fill_path(&nos, &ep, FillRule::Winding, Transform::identity(), None);
            }
            let mut jaw = PathBuilder::new();
            jaw.move_to(86.0, 108.0);
            jaw.quad_to(116.0, 114.0, 132.0, 96.0);
            if let Some(p) = jaw.finish() {
                stroke_only(&mut pm, &p, inner_line, 2.8);
            }
            let mut hi = PathBuilder::new();
            hi.move_to(76.0, 96.0);
            hi.quad_to(94.0, 72.0, 112.0, 58.0);
            if let Some(p) = hi.finish() {
                stroke_only(&mut pm, &p, hi_stroke, 4.5);
            }
            // Secondary contoured neck specular highlight & golden knight bridle ring!
            let mut neck_hi = PathBuilder::new();
            neck_hi.move_to(92.0, 152.0);
            neck_hi.quad_to(84.0, 176.0, 88.0, 196.0);
            if let Some(p) = neck_hi.finish() {
                stroke_only(&mut pm, &p, hi_stroke, 4.0);
            }
            if let Some(br) = ellipse_path(78.0, 128.0, 5.0, 5.0) {
                stroke_only(&mut pm, &br, accent_col, 2.8);
            }
        }
        PieceKind::Bishop => {
            draw_base_pedestal(&mut pm, 224.0, 74.0, &main_paint, outline, inner_line);
            let mut stem = PathBuilder::new();
            stem.move_to(82.0, 206.0);
            stem.cubic_to(96.0, 176.0, 104.0, 160.0, 104.0, 146.0);
            stem.line_to(152.0, 146.0);
            stem.cubic_to(152.0, 160.0, 160.0, 176.0, 174.0, 206.0);
            stem.close();
            if let Some(p) = stem.finish() {
                fill_and_stroke(&mut pm, &p, &main_paint, outline, 6.0);
            }
            if let Some(p) = ellipse_path(128.0, 146.0, 36.0, 10.0) {
                fill_and_stroke(&mut pm, &p, &main_paint, outline, 5.5);
            }
            let mut mitre = PathBuilder::new();
            mitre.move_to(96.0, 140.0);
            mitre.cubic_to(78.0, 110.0, 92.0, 66.0, 128.0, 48.0);
            mitre.cubic_to(164.0, 66.0, 178.0, 110.0, 160.0, 140.0);
            mitre.close();
            if let Some(p) = mitre.finish() {
                fill_and_stroke(&mut pm, &p, &main_paint, outline, 6.5);
            }
            let mut slash = PathBuilder::new();
            slash.move_to(148.0, 72.0);
            slash.line_to(126.0, 98.0);
            if let Some(p) = slash.finish() {
                stroke_only(&mut pm, &p, outline, 6.5);
            }
            let mut cr = PathBuilder::new();
            cr.move_to(128.0, 96.0);
            cr.line_to(128.0, 126.0);
            cr.move_to(114.0, 110.0);
            cr.line_to(142.0, 110.0);
            if let Some(p) = cr.finish() {
                stroke_only(&mut pm, &p, inner_line, 4.2);
            }
            if let Some(p) = ellipse_path(128.0, 37.0, 13.0, 13.0) {
                fill_and_stroke(&mut pm, &p, &main_paint, outline, 5.5);
            }
            let mut hi = PathBuilder::new();
            hi.move_to(100.0, 112.0);
            hi.quad_to(102.0, 82.0, 118.0, 66.0);
            if let Some(p) = hi.finish() {
                stroke_only(&mut pm, &p, hi_stroke, 4.5);
            }
        }
        PieceKind::Queen => {
            draw_base_pedestal(&mut pm, 224.0, 78.0, &main_paint, outline, inner_line);
            let mut pb = PathBuilder::new();
            pb.move_to(74.0, 204.0);
            pb.line_to(52.0, 86.0);
            pb.line_to(94.0, 134.0);
            pb.line_to(90.0, 66.0);
            pb.line_to(116.0, 124.0);
            pb.line_to(128.0, 56.0);
            pb.line_to(140.0, 124.0);
            pb.line_to(166.0, 66.0);
            pb.line_to(162.0, 134.0);
            pb.line_to(204.0, 86.0);
            pb.line_to(182.0, 204.0);
            pb.close();
            if let Some(p) = pb.finish() {
                fill_and_stroke(&mut pm, &p, &main_paint, outline, 6.5);
            }
            for (tx, ty) in [
                (52.0, 76.0),
                (90.0, 56.0),
                (128.0, 46.0),
                (166.0, 56.0),
                (204.0, 76.0),
            ] {
                if let Some(p) = ellipse_path(tx, ty, 11.0, 11.0) {
                    fill_and_stroke(&mut pm, &p, &main_paint, outline, 5.0);
                }
                if let Some(gl) = ellipse_path(tx - 3.0, ty - 3.0, 3.2, 3.2) {
                    let mut gp = Paint::default();
                    gp.set_color(hi_stroke);
                    gp.anti_alias = true;
                    pm.fill_path(&gl, &gp, FillRule::Winding, Transform::identity(), None);
                }
            }
            let mut bands = PathBuilder::new();
            bands.move_to(76.0, 174.0);
            bands.quad_to(128.0, 186.0, 180.0, 174.0);
            bands.move_to(74.0, 190.0);
            bands.quad_to(128.0, 202.0, 182.0, 190.0);
            if let Some(p) = bands.finish() {
                stroke_only(&mut pm, &p, inner_line, 3.5);
            }
            let mut gem = PathBuilder::new();
            gem.move_to(128.0, 142.0);
            gem.line_to(138.0, 154.0);
            gem.line_to(128.0, 166.0);
            gem.line_to(118.0, 154.0);
            gem.close();
            let mut gp = Paint::default();
            gp.set_color(accent_col);
            gp.anti_alias = true;
            if let Some(p) = gem.finish() {
                fill_and_stroke(&mut pm, &p, &gp, outline, 2.5);
            }
        }
        PieceKind::King => {
            draw_base_pedestal(&mut pm, 224.0, 80.0, &main_paint, outline, inner_line);
            let mut cross = PathBuilder::new();
            cross.move_to(120.0, 74.0);
            cross.line_to(120.0, 46.0);
            cross.line_to(100.0, 46.0);
            cross.line_to(100.0, 32.0);
            cross.line_to(120.0, 32.0);
            cross.line_to(120.0, 16.0);
            cross.line_to(136.0, 16.0);
            cross.line_to(136.0, 32.0);
            cross.line_to(156.0, 32.0);
            cross.line_to(156.0, 46.0);
            cross.line_to(136.0, 46.0);
            cross.line_to(136.0, 74.0);
            cross.close();
            if let Some(p) = cross.finish() {
                let mut ap = Paint::default();
                ap.set_color(accent_col);
                ap.anti_alias = true;
                fill_and_stroke(&mut pm, &p, &ap, outline, 5.5);
            }
            let mut lobes = PathBuilder::new();
            lobes.move_to(72.0, 204.0);
            lobes.cubic_to(46.0, 152.0, 46.0, 94.0, 88.0, 86.0);
            lobes.cubic_to(108.0, 82.0, 122.0, 96.0, 128.0, 114.0);
            lobes.cubic_to(134.0, 96.0, 148.0, 82.0, 168.0, 86.0);
            lobes.cubic_to(210.0, 94.0, 210.0, 152.0, 184.0, 204.0);
            lobes.close();
            if let Some(p) = lobes.finish() {
                fill_and_stroke(&mut pm, &p, &main_paint, outline, 6.5);
            }
            let mut arch = PathBuilder::new();
            arch.move_to(110.0, 166.0);
            arch.cubic_to(104.0, 110.0, 112.0, 74.0, 128.0, 70.0);
            arch.cubic_to(144.0, 74.0, 152.0, 110.0, 146.0, 166.0);
            arch.close();
            if let Some(p) = arch.finish() {
                fill_and_stroke(&mut pm, &p, &main_paint, outline, 5.5);
            }
            let mut bands = PathBuilder::new();
            bands.move_to(74.0, 174.0);
            bands.quad_to(128.0, 188.0, 182.0, 174.0);
            bands.move_to(72.0, 190.0);
            bands.quad_to(128.0, 204.0, 184.0, 190.0);
            if let Some(p) = bands.finish() {
                stroke_only(&mut pm, &p, inner_line, 3.5);
            }
            let mut hi = PathBuilder::new();
            hi.move_to(72.0, 116.0);
            hi.quad_to(68.0, 144.0, 84.0, 168.0);
            if let Some(p) = hi.finish() {
                stroke_only(&mut pm, &p, hi_stroke, 4.5);
            }
        }
    }

    // Convert tiny-skia premultiplied RGBA bytes -> straight RGBA for egui::ColorImage::from_rgba_unmultiplied
    let mut out = vec![0u8; (S * S * 4) as usize];
    for (src, dst) in pm.data().chunks_exact(4).zip(out.chunks_exact_mut(4)) {
        let a = src[3];
        if a == 0 {
            dst.copy_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            dst.copy_from_slice(src);
        } else {
            let af = a as u32;
            dst[0] = ((src[0] as u32 * 255 + af / 2) / af).min(255) as u8;
            dst[1] = ((src[1] as u32 * 255 + af / 2) / af).min(255) as u8;
            dst[2] = ((src[2] as u32 * 255 + af / 2) / af).min(255) as u8;
            dst[3] = a;
        }
    }
    (S, S, out)
}
