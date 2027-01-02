use egui::{Color32, FontId, Pos2, Rect, Rounding, Sense, Shape, Stroke, TextureHandle, Vec2};

use crate::chess_core::{make_sq, sq_file, sq_rank, Board, ChessMove, Color, PieceKind};
use crate::lichess_sprites::generate_lichess_piece_rgba;

pub struct LichessPieceAtlas {
    pub textures: [TextureHandle; 12], // color * 6 + kind
}

impl LichessPieceAtlas {
    pub fn build(ctx: &egui::Context) -> Self {
        let mut vec = Vec::with_capacity(12);
        for color in [Color::White, Color::Black] {
            for kind in [
                PieceKind::Pawn,
                PieceKind::Knight,
                PieceKind::Bishop,
                PieceKind::Rook,
                PieceKind::Queen,
                PieceKind::King,
            ] {
                let (w, h, rgba) = generate_lichess_piece_rgba(kind, color);
                let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                let name = format!("lichess_{:?}_{:?}", color, kind);
                vec.push(ctx.load_texture(name, img, egui::TextureOptions::LINEAR));
            }
        }
        Self {
            textures: vec.try_into().ok().expect("12 lichess textures"),
        }
    }

    pub fn get(&self, color: Color, kind: PieceKind) -> &TextureHandle {
        &self.textures[(color as usize) * 6 + (kind as usize)]
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Arrow2D {
    pub from: u8,
    pub to: u8,
    pub color: Color32,
}

#[derive(Debug, Clone)]
pub struct Anim2D {
    pub kind: PieceKind,
    pub color: Color,
    pub dest_sq: u8,
    pub board_pos: [f32; 2], // fractional (file 0..7, rank 0..7)
    pub scale: f32,
    pub progress: f32,       // 0.0..=1.0
    pub captured_kind: Option<PieceKind>,
    pub captured_color: Color,
    pub captured_sq: u8,
    pub impact_fired: bool,
}

pub enum Board2DAction {
    ClickSquare(u8),
    DragStart(u8),
    DragDrop(u8, u8),
    DragCancel,
    ToggleArrow(u8, u8, Color32),
    ZoomDelta(f32),
}

pub struct Board2DState<'a> {
    pub board: &'a Board,
    pub atlas: &'a LichessPieceAtlas,
    pub orientation: Color,
    pub theme_idx: usize,
    pub board_zoom: f32, // 0.60 .. 1.32
    pub selected_sq: Option<u8>,
    pub legal_moves: &'a [ChessMove],
    pub last_move: Option<(u8, u8)>,
    pub premove: Option<(u8, u8)>,
    pub hint_move: Option<ChessMove>,
    pub dragging_sq: Option<u8>,
    pub drag_pos: Option<Pos2>,
    pub arrows: &'a [Arrow2D],
    pub pv_arrows: &'a [Arrow2D],
    pub show_heatmap: bool,
    pub show_threats: bool,
    pub show_coords: bool,
    pub anims: &'a [Anim2D],
    pub right_drag_from: &'a mut Option<u8>,
    pub arrow_draw_mode: bool,
    pub arrow_draw_color: Color32,
}

pub const LICHESS_PALETTES: [&str; 7] = [
    "Agatha Slate",
    "Tournament Walnut",
    "Championship Emerald",
    "Lichess Blue-Steel",
    "Royal Obsidian-Gold",
    "Classic Lichess Brown",
    "Agatha Royal Cobalt",
];

fn board_palette(theme_idx: usize) -> (Color32, Color32, Color32, Color32) {
    // 7 Pro Tournament Lichess Palettes (White & Black pieces pop unmistakably on every square!)
    match theme_idx % LICHESS_PALETTES.len() {
        0 => (
            // Agatha Slate — Warm Cream-Travertine vs Rich Emerald-Slate
            Color32::from_rgb(238, 228, 206),
            Color32::from_rgb(76, 114, 126),
            Color32::from_rgb(30, 39, 52),
            Color32::from_rgba_unmultiplied(248, 212, 86, 138),
        ),
        1 => (
            // Tournament Walnut — Classic Warm Lichess Championship Wood!
            Color32::from_rgb(242, 220, 184),
            Color32::from_rgb(176, 130, 92),
            Color32::from_rgb(66, 46, 30),
            Color32::from_rgba_unmultiplied(210, 216, 102, 145),
        ),
        2 => (
            // Championship Emerald — Crisp Tournament Green!
            Color32::from_rgb(232, 238, 226),
            Color32::from_rgb(84, 136, 98),
            Color32::from_rgb(28, 48, 36),
            Color32::from_rgba_unmultiplied(248, 226, 92, 138),
        ),
        3 => (
            // Lichess Blue-Steel — Classic Broadcast Slate-Blue!
            Color32::from_rgb(226, 232, 240),
            Color32::from_rgb(104, 126, 158),
            Color32::from_rgb(34, 44, 62),
            Color32::from_rgba_unmultiplied(245, 204, 86, 140),
        ),
        4 => (
            // Royal Obsidian-Gold — Warm Ivory Marble vs Deep Charcoal-Bronze!
            Color32::from_rgb(234, 226, 210),
            Color32::from_rgb(86, 82, 92),
            Color32::from_rgb(26, 24, 30),
            Color32::from_rgba_unmultiplied(242, 194, 72, 145),
        ),
        5 => (
            // Classic Lichess Brown — Iconic lichess.org #F0D9B5 / #B58863!
            Color32::from_rgb(240, 217, 181),
            Color32::from_rgb(181, 136, 99),
            Color32::from_rgb(72, 50, 32),
            Color32::from_rgba_unmultiplied(155, 199, 0, 118),
        ),
        _ => (
            // Agatha Royal Cobalt — Warm Ivory Marble vs Chivalry II Royal Sapphire-Cobalt!
            Color32::from_rgb(238, 234, 222),
            Color32::from_rgb(56, 98, 168),
            Color32::from_rgb(22, 34, 58),
            Color32::from_rgba_unmultiplied(250, 212, 82, 142),
        ),
    }
}

fn palette_move_marker(theme_idx: usize) -> (Color32, Color32, Color32) {
    // Returns (quiet_move_dot, capture_wedge, hover_target_fill) tuned for crisp contrast on every palette.
    match theme_idx % LICHESS_PALETTES.len() {
        0 => (
            // Agatha Slate — Warm Amber-Gold pops clearly on cream-travertine & dark teal-slate
            Color32::from_rgba_unmultiplied(234, 166, 30, 178),
            Color32::from_rgba_unmultiplied(234, 166, 30, 202),
            Color32::from_rgba_unmultiplied(245, 186, 52, 94),
        ),
        4 => (
            // Royal Obsidian-Gold — Crisp Royal Gold-Amber on warm ivory marble & deep charcoal-obsidian
            Color32::from_rgba_unmultiplied(238, 174, 38, 182),
            Color32::from_rgba_unmultiplied(238, 174, 38, 206),
            Color32::from_rgba_unmultiplied(248, 194, 62, 96),
        ),
        6 => (
            // Agatha Royal Cobalt — Luminous Cyan-Mint pops vividly on sapphire-cobalt & ivory
            Color32::from_rgba_unmultiplied(28, 196, 176, 176),
            Color32::from_rgba_unmultiplied(28, 196, 176, 202),
            Color32::from_rgba_unmultiplied(46, 212, 192, 94),
        ),
        _ => (
            // Tournament Walnut (1), Championship Emerald (2), Lichess Blue-Steel (3), Classic Lichess Brown (5)
            // Classic Lichess tournament green
            Color32::from_rgba_unmultiplied(20, 85, 30, 138),
            Color32::from_rgba_unmultiplied(20, 85, 30, 164),
            Color32::from_rgba_unmultiplied(36, 168, 92, 92),
        ),
    }
}

fn sq_to_screen(rect: Rect, sq_size: f32, orientation: Color, file: f32, rank: f32) -> Pos2 {
    let col = if orientation == Color::White { file } else { 7.0 - file };
    let row = if orientation == Color::White { 7.0 - rank } else { rank };
    Pos2::new(
        rect.min.x + (col + 0.5) * sq_size,
        rect.min.y + (row + 0.5) * sq_size,
    )
}

fn screen_to_sq(rect: Rect, sq_size: f32, orientation: Color, pos: Pos2) -> Option<u8> {
    if !rect.contains(pos) {
        return None;
    }
    let col = ((pos.x - rect.min.x) / sq_size).floor() as i32;
    let row = ((pos.y - rect.min.y) / sq_size).floor() as i32;
    if !(0..8).contains(&col) || !(0..8).contains(&row) {
        return None;
    }
    let file = if orientation == Color::White { col } else { 7 - col };
    let rank = if orientation == Color::White { 7 - row } else { row };
    Some(make_sq(file, rank))
}

pub fn draw_lichess_sprite(
    painter: &egui::Painter,
    atlas: &LichessPieceAtlas,
    center: Pos2,
    size: f32,
    kind: PieceKind,
    color: Color,
    lifted: bool,
) {
    // Grounded Contact Ambient Occlusion shadow disc under every 2D piece (softer & wider when lifted!)
    let ao_center = Pos2::new(center.x, center.y + size * if lifted { 0.34 } else { 0.31 });
    let ao_r = size * if lifted { 0.36 } else { 0.31 };
    let (a_outer, a_inner) = if lifted { (26u8, 44u8) } else { (34u8, 66u8) };
    painter.circle_filled(ao_center, ao_r, Color32::from_rgba_unmultiplied(8, 10, 16, a_outer));
    painter.circle_filled(ao_center, ao_r * 0.68, Color32::from_rgba_unmultiplied(4, 6, 12, a_inner));

    let draw_sz = if lifted { size * 1.12 } else { size * 0.96 };
    let rect = Rect::from_center_size(
        Pos2::new(center.x, center.y - if lifted { size * 0.06 } else { 0.0 }),
        Vec2::splat(draw_sz),
    );
    let tex = atlas.get(color, kind);
    painter.image(
        tex.id(),
        rect,
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

pub fn render_lichess_board_2d(
    ctx: &egui::Context,
    state: &mut Board2DState<'_>,
) -> Vec<Board2DAction> {
    let mut actions = Vec::new();
    let screen = ctx.screen_rect();
    let (light_c, dark_c, border_c, last_c) = board_palette(state.theme_idx);

    // Reserve generous safe margins for Top Header (1-row landscape or 3-row portrait) & Bottom Dock!
    let is_compact = screen.width() < 980.0;
    let side_margin = if is_compact { 28.0 } else { 116.0 };
    let top_bot_margin = if is_compact { 236.0 } else { 156.0 };
    let avail_w = (screen.width() - side_margin).max(200.0);
    let avail_h = (screen.height() - top_bot_margin).max(200.0);
    let base_side = avail_w.min(avail_h) * 0.94;
    let board_side = (base_side * state.board_zoom).clamp(220.0, avail_w.min(avail_h) * 1.12);
    let sq_size = board_side / 8.0;
    let y_shift = if is_compact { 20.0 } else { 2.0 };
    let board_rect = Rect::from_center_size(
        Pos2::new(screen.center().x, screen.center().y + y_shift),
        Vec2::splat(board_side),
    );

    egui::Area::new(egui::Id::new("lichess_2d_board"))
        .order(egui::Order::Background)
        .fixed_pos(board_rect.min - Vec2::splat(16.0))
        .show(ctx, |ui| {
            let outer_size = Vec2::splat(board_side + 32.0);
            let (outer_rect, response) = ui.allocate_exact_size(outer_size, Sense::click_and_drag());
            let painter = ui.painter_at(outer_rect);

            // 3-Tier Handcrafted Museum Hardwood & Inlaid Champagne-Brass Tournament Chassis!
            let frame_outer = board_rect.expand(13.0);
            let frame_mid = board_rect.expand(7.5);
            let frame_inner = board_rect.expand(2.5);
            // Soft Multi-Layer Ambient Elevation Shadow beneath the Board Chassis
            painter.rect_filled(
                frame_outer.translate(Vec2::new(0.0, 9.0)).expand(4.0),
                Rounding::same(18.0),
                Color32::from_rgba_unmultiplied(0, 0, 0, 72),
            );
            painter.rect_filled(
                frame_outer.translate(Vec2::new(0.0, 4.0)),
                Rounding::same(15.0),
                Color32::from_rgba_unmultiplied(0, 0, 0, 125),
            );
            // Outer Beveled Hardwood Molding + Warm Top-Edge Light Catch
            painter.rect_filled(frame_outer, Rounding::same(14.0), border_c);
            painter.rect_stroke(
                frame_outer,
                Rounding::same(14.0),
                Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(248, 212, 118, 178)),
            );
            painter.rect_stroke(
                frame_mid,
                Rounding::same(9.0),
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 232, 168, 72)),
            );
            // Recessed Inner Ambient Occlusion Groove framing the 8x8 playing surface!
            painter.rect_filled(
                frame_inner,
                Rounding::same(4.0),
                Color32::from_rgba_unmultiplied(6, 8, 14, 190),
            );
            painter.rect_stroke(
                frame_inner,
                Rounding::same(4.0),
                Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(245, 206, 110, 115)),
            );
            // 4 Inlaid Champagne-Gold Corner Filigree Medallions + Subtle Top/Bottom Royal Brass Nameplate Bars
            let gold_stud = Color32::from_rgb(248, 214, 120);
            for (cx, cy, dx, dy) in [
                (frame_outer.min.x + 6.5, frame_outer.min.y + 6.5,  1.0f32,  1.0f32),
                (frame_outer.max.x - 6.5, frame_outer.min.y + 6.5, -1.0,     1.0),
                (frame_outer.min.x + 6.5, frame_outer.max.y - 6.5,  1.0,    -1.0),
                (frame_outer.max.x - 6.5, frame_outer.max.y - 6.5, -1.0,    -1.0),
            ] {
                let c = Pos2::new(cx, cy);
                painter.circle_filled(c, 2.7, gold_stud);
                painter.line_segment([c, Pos2::new(cx + dx * 14.0, cy)], Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(248, 214, 120, 130)));
                painter.line_segment([c, Pos2::new(cx, cy + dy * 14.0)], Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(248, 214, 120, 130)));
            }
            for py in [frame_outer.min.y + 4.5, frame_outer.max.y - 4.5] {
                let bar = Rect::from_center_size(Pos2::new(board_rect.center().x, py), Vec2::new(46.0, 3.2));
                painter.rect_filled(bar, Rounding::same(2.0), Color32::from_rgba_unmultiplied(248, 214, 120, 145));
            }

            // Precompute Territory Heatmap if enabled
            let mut heat = [0i8; 64];
            if state.show_heatmap {
                for sq in 0..64u8 {
                    let w_att = state.board.is_square_attacked(sq, Color::White);
                    let b_att = state.board.is_square_attacked(sq, Color::Black);
                    heat[sq as usize] = match (w_att, b_att) {
                        (true, false) => 1,
                        (false, true) => -1,
                        (true, true) => 2,
                        _ => 0,
                    };
                }
            }

            // 1. Draw 64 Squares + Coordinates + Last Move + Check + Heatmap + Threat Radar
            let king_in_check_sq = if state.board.in_check(state.board.side) {
                state.board.king_square(state.board.side)
            } else {
                None
            };

            for r in 0..8i32 {
                for f in 0..8i32 {
                    let sq = make_sq(f, r);
                    let is_light = (f + r) % 2 == 1;
                    let c_pos = sq_to_screen(board_rect, sq_size, state.orientation, f as f32, r as f32);
                    let r_sq = Rect::from_center_size(c_pos, Vec2::splat(sq_size));

                    painter.rect_filled(r_sq, Rounding::ZERO, if is_light { light_c } else { dark_c });

                    // Polished Tournament Tile Surface: subtle wood/stone grain + sunlit top-left micro-bevel + bottom-right inset depth!
                    let grain = if is_light {
                        Color32::from_rgba_unmultiplied(90, 62, 32, 11)
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 10)
                    };
                    for k in 0..3i32 {
                        let gy = r_sq.min.y + (((k * 29 + f * 11 + r * 7) % 80) as f32 / 80.0) * sq_size;
                        painter.line_segment(
                            [Pos2::new(r_sq.min.x, gy), Pos2::new(r_sq.max.x, gy)],
                            Stroke::new(1.0_f32, grain),
                        );
                    }
                    painter.line_segment(
                        [r_sq.left_top(), r_sq.right_top()],
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 250, 236, if is_light { 38 } else { 22 })),
                    );
                    painter.line_segment(
                        [r_sq.left_top(), r_sq.left_bottom()],
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 250, 236, if is_light { 28 } else { 16 })),
                    );
                    painter.line_segment(
                        [r_sq.left_bottom(), r_sq.right_bottom()],
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(6, 10, 18, if is_light { 26 } else { 42 })),
                    );
                    // Subtle golden tactical dot at the 4 central squares' inner intersection (e4/d4/e5/d5)!
                    if (f == 3 || f == 4) && (r == 3 || r == 4) {
                        painter.circle_filled(
                            c_pos,
                            sq_size * 0.042,
                            Color32::from_rgba_unmultiplied(248, 214, 120, if is_light { 38 } else { 30 }),
                        );
                    }

                    if let Some((lf, lt)) = state.last_move {
                        if sq == lf || sq == lt {
                            painter.rect_filled(r_sq, Rounding::ZERO, last_c);
                            painter.rect_stroke(
                                r_sq.shrink(1.0),
                                Rounding::ZERO,
                                Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 236, 150, 96)),
                            );
                        }
                    }
                    if let Some((pf, pt)) = state.premove {
                        if sq == pf || sq == pt {
                            painter.rect_filled(
                                r_sq,
                                Rounding::ZERO,
                                Color32::from_rgba_unmultiplied(168, 92, 246, 138),
                            );
                        }
                    }
                    if let Some(hm) = state.hint_move {
                        if sq == hm.from || sq == hm.to {
                            painter.rect_filled(
                                r_sq,
                                Rounding::ZERO,
                                Color32::from_rgba_unmultiplied(52, 218, 172, 115),
                            );
                        }
                    }
                    if state.selected_sq == Some(sq) {
                        painter.rect_filled(
                            r_sq,
                            Rounding::ZERO,
                            Color32::from_rgba_unmultiplied(245, 200, 58, 150),
                        );
                    }
                    if state.show_heatmap {
                        let hc = match heat[sq as usize] {
                            1 => Some(Color32::from_rgba_unmultiplied(58, 154, 255, 78)),
                            -1 => Some(Color32::from_rgba_unmultiplied(235, 58, 68, 78)),
                            2 => Some(Color32::from_rgba_unmultiplied(195, 110, 255, 72)),
                            _ => None,
                        };
                        if let Some(col) = hc {
                            painter.rect_filled(r_sq, Rounding::ZERO, col);
                        }
                    }
                    if state.show_threats {
                        if let Some(p) = state.board.squares[sq as usize] {
                            let attacked = state.board.is_square_attacked(sq, p.color.opp());
                            let defended = state.board.is_square_attacked(sq, p.color);
                            if attacked && !defended && p.kind != PieceKind::King {
                                painter.rect_stroke(
                                    r_sq.shrink(2.5),
                                    Rounding::same(4.0),
                                    Stroke::new(3.0_f32, Color32::from_rgb(255, 64, 52)),
                                );
                            }
                        }
                    }
                    if king_in_check_sq == Some(sq) {
                        // Authentic Lichess soft multi-stop radial red check glow!
                        for (rad, alpha) in [(0.49f32, 55u8), (0.40, 105), (0.29, 155), (0.18, 210)] {
                            painter.circle_filled(
                                c_pos,
                                sq_size * rad,
                                Color32::from_rgba_unmultiplied(245, 18, 24, alpha),
                            );
                        }
                    }

                    // Crisp Rank (1-8) on Left Column & File (a-h) on Bottom Row (hidden during Coordinate Vision Blitz!)
                    if state.show_coords {
                        let vis_col = if state.orientation == Color::White { f } else { 7 - f };
                        let vis_row = if state.orientation == Color::White { 7 - r } else { r };
                        let coord_col = if is_light { dark_c } else { light_c };
                        let font = FontId::proportional((sq_size * 0.19).clamp(10.0, 15.0));
                        if vis_col == 0 {
                            let lbl = ((b'1' + r as u8) as char).to_string();
                            painter.text(
                                r_sq.min + Vec2::new(3.5, 2.0),
                                egui::Align2::LEFT_TOP,
                                lbl,
                                font.clone(),
                                coord_col,
                            );
                        }
                        if vis_row == 7 {
                            let lbl = ((b'a' + f as u8) as char).to_string();
                            painter.text(
                                r_sq.max - Vec2::new(3.5, 2.0),
                                egui::Align2::RIGHT_BOTTOM,
                                lbl,
                                font,
                                coord_col,
                            );
                        }
                    }
                }
            }

            // Recessed Inner-Bezel Ambient Occlusion Shadow along all 4 edges of the 8x8 playing surface!
            let ao_t = (sq_size * 0.14).clamp(4.0, 10.0);
            painter.rect_filled(
                Rect::from_min_max(board_rect.min, Pos2::new(board_rect.max.x, board_rect.min.y + ao_t)),
                Rounding::ZERO,
                Color32::from_rgba_unmultiplied(6, 8, 14, 52),
            );
            painter.rect_filled(
                Rect::from_min_max(board_rect.min, Pos2::new(board_rect.min.x + ao_t, board_rect.max.y)),
                Rounding::ZERO,
                Color32::from_rgba_unmultiplied(6, 8, 14, 42),
            );
            painter.rect_stroke(
                board_rect,
                Rounding::ZERO,
                Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(8, 10, 16, 110)),
            );

            // 2. Authentic Lichess Legal Move Dots, Hover Target Highlight & 4-Corner Capture Wedges!
            let (move_dot_col, capture_wedge_col, hover_fill_col) = palette_move_marker(state.theme_idx);
            let hover_sq_2d = response
                .hover_pos()
                .and_then(|hp| screen_to_sq(board_rect, sq_size, state.orientation, hp));
            for mv in state.legal_moves {
                let c = sq_to_screen(
                    board_rect,
                    sq_size,
                    state.orientation,
                    sq_file(mv.to) as f32,
                    sq_rank(mv.to) as f32,
                );
                let r_sq = Rect::from_center_size(c, Vec2::splat(sq_size));
                if hover_sq_2d == Some(mv.to) {
                    painter.rect_filled(r_sq, Rounding::ZERO, hover_fill_col);
                }
                if mv.captured.is_some() || mv.is_en_passant {
                    let d = sq_size * 0.22;
                    for tri in [
                        vec![r_sq.left_top(), r_sq.left_top() + Vec2::new(d, 0.0), r_sq.left_top() + Vec2::new(0.0, d)],
                        vec![r_sq.right_top(), r_sq.right_top() + Vec2::new(-d, 0.0), r_sq.right_top() + Vec2::new(0.0, d)],
                        vec![r_sq.left_bottom(), r_sq.left_bottom() + Vec2::new(d, 0.0), r_sq.left_bottom() + Vec2::new(0.0, -d)],
                        vec![r_sq.right_bottom(), r_sq.right_bottom() + Vec2::new(-d, 0.0), r_sq.right_bottom() + Vec2::new(0.0, -d)],
                    ] {
                        painter.add(Shape::convex_polygon(tri, capture_wedge_col, Stroke::NONE));
                    }
                } else {
                    painter.circle_filled(c, sq_size * 0.148, move_dot_col);
                }
            }

            // 3. Standing Pieces (skip animating destination or currently dragged piece)
            for sq in 0..64u8 {
                let Some(p) = state.board.squares[sq as usize] else { continue };
                if state.dragging_sq == Some(sq) {
                    continue;
                }
                if state.anims.iter().any(|a| a.dest_sq == sq) {
                    continue;
                }
                let c = sq_to_screen(
                    board_rect,
                    sq_size,
                    state.orientation,
                    sq_file(sq) as f32,
                    sq_rank(sq) as f32,
                );
                draw_lichess_sprite(&painter, state.atlas, c, sq_size, p.kind, p.color, false);
            }

            // 4. Animating Pieces (and captured defenders bracing + crisp tournament impact rings!)
            for a in state.anims {
                if let Some(ck) = a.captured_kind {
                    let cc = sq_to_screen(
                        board_rect,
                        sq_size,
                        state.orientation,
                        sq_file(a.captured_sq) as f32,
                        sq_rank(a.captured_sq) as f32,
                    );
                    if !a.impact_fired {
                        draw_lichess_sprite(&painter, state.atlas, cc, sq_size, ck, a.captured_color, false);
                        if a.progress > 0.56 {
                            let flash_a = (((a.progress - 0.56) / 0.22).clamp(0.0, 1.0) * 155.0) as u8;
                            painter.circle_filled(cc, sq_size * 0.42, Color32::from_rgba_unmultiplied(255, 244, 214, flash_a));
                        }
                    } else {
                        // Crisp expanding capture shockwave ring on the destination square!
                        let ring_t = ((a.progress - 0.65) / 0.35).clamp(0.0, 1.0);
                        let ring_r = sq_size * (0.28 + ring_t * 0.44);
                        let ring_a = ((1.0 - ring_t) * 215.0) as u8;
                        painter.circle_stroke(
                            cc,
                            ring_r,
                            Stroke::new(3.5 * (1.0 - ring_t * 0.55), Color32::from_rgba_unmultiplied(255, 96, 68, ring_a)),
                        );
                        painter.circle_stroke(
                            cc,
                            ring_r * 0.72,
                            Stroke::new(2.2, Color32::from_rgba_unmultiplied(255, 224, 118, (ring_a as f32 * 0.85) as u8)),
                        );
                    }
                } else if a.progress > 0.72 {
                    // Subtle warm golden landing ripple on quiet moves
                    let dc = sq_to_screen(
                        board_rect,
                        sq_size,
                        state.orientation,
                        sq_file(a.dest_sq) as f32,
                        sq_rank(a.dest_sq) as f32,
                    );
                    let rt = ((a.progress - 0.72) / 0.28).clamp(0.0, 1.0);
                    let ra = ((1.0 - rt) * 125.0) as u8;
                    painter.circle_stroke(
                        dc,
                        sq_size * (0.22 + rt * 0.26),
                        Stroke::new(2.2, Color32::from_rgba_unmultiplied(248, 214, 112, ra)),
                    );
                }
                let pos = sq_to_screen(
                    board_rect,
                    sq_size,
                    state.orientation,
                    a.board_pos[0],
                    a.board_pos[1],
                );
                draw_lichess_sprite(&painter, state.atlas, pos, sq_size * a.scale, a.kind, a.color, true);
            }

            // 5. Multi-PV Candidate Arrows, User Tactical Arrows, & Live Arrow Drag Preview!
            let draw_arrow = |from: u8, to: u8, color: Color32| {
                let p0 = sq_to_screen(
                    board_rect,
                    sq_size,
                    state.orientation,
                    sq_file(from) as f32,
                    sq_rank(from) as f32,
                );
                let p1 = sq_to_screen(
                    board_rect,
                    sq_size,
                    state.orientation,
                    sq_file(to) as f32,
                    sq_rank(to) as f32,
                );
                if from == to {
                    painter.circle_stroke(p0, sq_size * 0.44, Stroke::new(4.2_f32, color));
                } else {
                    let dir = (p1 - p0).normalized();
                    let perp = Vec2::new(-dir.y, dir.x);
                    let tip_base = p1 - dir * (sq_size * 0.30);
                    painter.line_segment([p0 + dir * (sq_size * 0.16), tip_base], Stroke::new(sq_size * 0.13, color));
                    painter.add(Shape::convex_polygon(
                        vec![
                            p1,
                            tip_base + perp * (sq_size * 0.22),
                            tip_base - perp * (sq_size * 0.22),
                        ],
                        color,
                        Stroke::NONE,
                    ));
                }
            };
            for arr in state.pv_arrows.iter().chain(state.arrows.iter()) {
                draw_arrow(arr.from, arr.to, arr.color);
            }

            let arrow_color = ui.input(|i| {
                if i.modifiers.shift {
                    Color32::from_rgba_unmultiplied(238, 66, 68, 210) // Crimson
                } else if i.modifiers.ctrl {
                    Color32::from_rgba_unmultiplied(68, 154, 248, 210) // Sapphire
                } else if i.modifiers.alt {
                    Color32::from_rgba_unmultiplied(54, 212, 148, 210) // Emerald
                } else {
                    state.arrow_draw_color
                }
            });

            // Live translucent preview while dragging a tactical arrow (Right-Click or Touch Arrow Mode!)
            if let Some(a_from) = *state.right_drag_from {
                if let Some(cur_pos) = state.drag_pos {
                    if let Some(a_to) = screen_to_sq(board_rect, sq_size, state.orientation, cur_pos) {
                        let preview_col = Color32::from_rgba_unmultiplied(
                            arrow_color.r(),
                            arrow_color.g(),
                            arrow_color.b(),
                            135,
                        );
                        draw_arrow(a_from, a_to, preview_col);
                    }
                }
            }

            // 6. Currently Dragged Piece (mobile touch drag-lift offset, drop target halo, & separated grounded shadow!)
            if !state.arrow_draw_mode {
                if let (Some(dsq), Some(dpos)) = (state.dragging_sq, state.drag_pos) {
                    if let Some(p) = state.board.squares[dsq as usize] {
                        if let Some(hover_sq) = screen_to_sq(board_rect, sq_size, state.orientation, dpos) {
                            let hc = sq_to_screen(
                                board_rect,
                                sq_size,
                                state.orientation,
                                sq_file(hover_sq) as f32,
                                sq_rank(hover_sq) as f32,
                            );
                            let is_legal_drop = state.legal_moves.iter().any(|m| m.to == hover_sq);
                            let (hr, hg, hb) = if is_legal_drop {
                                (255u8, 232u8, 120u8)
                            } else {
                                (228u8, 236u8, 248u8)
                            };
                            // Crisp Lichess-style circular target halo + bright square border on exact drop square
                            let halo_r = sq_size * if cfg!(target_os = "android") { 0.62 } else { 0.52 };
                            painter.circle_filled(
                                hc,
                                halo_r,
                                Color32::from_rgba_unmultiplied(hr, hg, hb, 42),
                            );
                            painter.circle_stroke(
                                hc,
                                halo_r,
                                Stroke::new(2.6_f32, Color32::from_rgba_unmultiplied(hr, hg, hb, 185)),
                            );
                            painter.rect_stroke(
                                Rect::from_center_size(hc, Vec2::splat(sq_size)).shrink(1.5),
                                Rounding::ZERO,
                                Stroke::new(3.0_f32, Color32::from_rgba_unmultiplied(hr, hg, hb, 225)),
                            );
                        }

                        // Offset dragged piece upward on Android so fingers never obscure the piece or target square
                        let drag_lift_y = if cfg!(target_os = "android") {
                            -sq_size * 0.62
                        } else {
                            -sq_size * 0.08
                        };
                        let lifted_center = Pos2::new(dpos.x, dpos.y + drag_lift_y);

                        // Dynamic grounded shadow stays anchored down near the drop plane (separating cleanly when lifted!)
                        let ao_center = Pos2::new(dpos.x, dpos.y + sq_size * 0.30);
                        let ao_r = sq_size * 0.36;
                        painter.circle_filled(
                            ao_center,
                            ao_r,
                            Color32::from_rgba_unmultiplied(8, 10, 16, 24),
                        );
                        painter.circle_filled(
                            ao_center,
                            ao_r * 0.68,
                            Color32::from_rgba_unmultiplied(4, 6, 12, 42),
                        );

                        // Render lifted dragged piece on Foreground layer so top-rank Android lift never clips
                        let drag_painter = ctx.layer_painter(egui::LayerId::new(
                            egui::Order::Foreground,
                            egui::Id::new("lichess_2d_drag_overlay"),
                        ));
                        let draw_sz = sq_size * 1.12;
                        let sprite_rect = Rect::from_center_size(lifted_center, Vec2::splat(draw_sz));
                        let tex = state.atlas.get(p.color, p.kind);
                        drag_painter.image(
                            tex.id(),
                            sprite_rect,
                            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                }
            }

            // 7. Pointer Interaction: Drag-and-Drop, Click-to-Move, Touch Arrow Mode, Multi-Color Right-Click Arrows, & Scroll Zoom!
            if response.hovered() {
                let scroll_y = ui.input(|i| i.raw_scroll_delta.y);
                if scroll_y.abs() > 0.5 {
                    actions.push(Board2DAction::ZoomDelta(scroll_y * 0.0018));
                }
            }

            if state.arrow_draw_mode {
                // Touch-friendly & single-finger tactical arrow & square circle drawing!
                if response.drag_started_by(egui::PointerButton::Primary) {
                    if let Some(pos) = response.interact_pointer_pos() {
                        *state.right_drag_from = screen_to_sq(board_rect, sq_size, state.orientation, pos);
                    }
                }
                if response.drag_stopped_by(egui::PointerButton::Primary) {
                    if let Some(from) = state.right_drag_from.take() {
                        if let Some(pos) = response.interact_pointer_pos() {
                            if let Some(to) = screen_to_sq(board_rect, sq_size, state.orientation, pos) {
                                actions.push(Board2DAction::ToggleArrow(from, to, arrow_color));
                            }
                        }
                    }
                }
                if response.clicked_by(egui::PointerButton::Primary) {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if let Some(sq) = screen_to_sq(board_rect, sq_size, state.orientation, pos) {
                            actions.push(Board2DAction::ToggleArrow(sq, sq, arrow_color));
                        }
                    }
                }
            } else {
                if response.drag_started_by(egui::PointerButton::Primary) {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if let Some(sq) = screen_to_sq(board_rect, sq_size, state.orientation, pos) {
                            actions.push(Board2DAction::DragStart(sq));
                        }
                    }
                }
                if response.drag_stopped_by(egui::PointerButton::Primary) {
                    if let Some(from) = state.dragging_sq {
                        if let Some(pos) = response.interact_pointer_pos() {
                            if let Some(to) = screen_to_sq(board_rect, sq_size, state.orientation, pos) {
                                actions.push(Board2DAction::DragDrop(from, to));
                            } else {
                                actions.push(Board2DAction::DragCancel);
                            }
                        } else {
                            actions.push(Board2DAction::DragCancel);
                        }
                    }
                }
                if response.clicked_by(egui::PointerButton::Primary) {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if let Some(sq) = screen_to_sq(board_rect, sq_size, state.orientation, pos) {
                            actions.push(Board2DAction::ClickSquare(sq));
                        }
                    }
                }
            }
            if response.drag_started_by(egui::PointerButton::Secondary) {
                if let Some(pos) = response.interact_pointer_pos() {
                    *state.right_drag_from = screen_to_sq(board_rect, sq_size, state.orientation, pos);
                }
            }
            if response.drag_stopped_by(egui::PointerButton::Secondary) {
                if let Some(from) = state.right_drag_from.take() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if let Some(to) = screen_to_sq(board_rect, sq_size, state.orientation, pos) {
                            actions.push(Board2DAction::ToggleArrow(from, to, arrow_color));
                        }
                    }
                }
            }
            if response.clicked_by(egui::PointerButton::Secondary) {
                if let Some(pos) = response.interact_pointer_pos() {
                    if let Some(sq) = screen_to_sq(board_rect, sq_size, state.orientation, pos) {
                        actions.push(Board2DAction::ToggleArrow(sq, sq, arrow_color));
                    }
                }
            }
        });

    actions
}
