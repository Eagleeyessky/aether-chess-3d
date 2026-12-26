use egui::{Color32, FontId, Pos2, Rect, Rounding, Sense, Shape, Stroke, Vec2};

use crate::chess_core::{make_sq, sq_file, sq_rank, Board, ChessMove, Color, PieceKind};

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
    pub captured_kind: Option<PieceKind>,
    pub captured_color: Color,
    pub captured_sq: u8,
    pub impact_fired: bool,
}

pub enum Board2DAction {
    ClickSquare(u8),
    DragStart(u8),
    DragDrop(u8, u8),
    ToggleArrow(u8, u8),
    ZoomDelta(f32),
}

pub struct Board2DState<'a> {
    pub board: &'a Board,
    pub orientation: Color,
    pub theme_idx: usize,
    pub board_zoom: f32, // 0.60 .. 1.30
    pub selected_sq: Option<u8>,
    pub legal_moves: &'a [ChessMove],
    pub last_move: Option<(u8, u8)>,
    pub hint_move: Option<ChessMove>,
    pub dragging_sq: Option<u8>,
    pub drag_pos: Option<Pos2>,
    pub arrows: &'a [Arrow2D],
    pub show_heatmap: bool,
    pub show_threats: bool,
    pub anims: &'a [Anim2D],
    pub right_drag_from: &'a mut Option<u8>,
}

fn board_palette(theme_idx: usize) -> (Color32, Color32, Color32, Color32) {
    // (light_sq, dark_sq, border, last_move_tint)
    match theme_idx % 4 {
        0 => (
            // Classic Lichess Walnut (iconic tournament clarity!)
            Color32::from_rgb(240, 217, 181),
            Color32::from_rgb(181, 136, 99),
            Color32::from_rgb(56, 42, 30),
            Color32::from_rgba_unmultiplied(205, 210, 106, 135),
        ),
        1 => (
            // Songs of Conquest Emerald Tournament
            Color32::from_rgb(234, 236, 216),
            Color32::from_rgb(112, 152, 114),
            Color32::from_rgb(32, 48, 36),
            Color32::from_rgba_unmultiplied(245, 224, 96, 125),
        ),
        2 => (
            // Agatha Blue-Silver & Sapphire Marble
            Color32::from_rgb(226, 232, 242),
            Color32::from_rgb(114, 142, 178),
            Color32::from_rgb(28, 40, 62),
            Color32::from_rgba_unmultiplied(250, 214, 98, 135),
        ),
        _ => (
            // Mason Obsidian & Crimson Slate
            Color32::from_rgb(212, 206, 202),
            Color32::from_rgb(118, 96, 98),
            Color32::from_rgb(38, 24, 28),
            Color32::from_rgba_unmultiplied(238, 166, 78, 130),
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

// Render crisp, unmistakable handcrafted Staunton 2D tournament pieces using vector polygons!
// Zero font dependencies, razor-sharp at any DPI/zoom, Agatha Royal Blue/Ivory vs Mason Crimson/Obsidian accents!
pub fn draw_vector_piece(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    kind: PieceKind,
    color: Color,
    lifted: bool,
) {
    let s = size * 0.44;
    let is_w = color == Color::White;

    let fill = if is_w {
        Color32::from_rgb(248, 246, 240)
    } else {
        Color32::from_rgb(34, 38, 48)
    };
    let shade = if is_w {
        Color32::from_rgb(208, 214, 226)
    } else {
        Color32::from_rgb(18, 20, 26)
    };
    let accent = if is_w {
        Color32::from_rgb(42, 108, 214) // Agatha Cobalt
    } else {
        Color32::from_rgb(204, 42, 52) // Mason Crimson
    };
    let gold = Color32::from_rgb(236, 186, 68);
    let outline = if is_w {
        Color32::from_rgb(24, 28, 38)
    } else {
        Color32::from_rgb(232, 224, 206)
    };
    let stroke = Stroke::new((size * 0.032).clamp(1.2, 2.8), outline);
    let inner_stroke = Stroke::new((size * 0.022).clamp(1.0, 2.0), outline);

    let pt = |x: f32, y: f32| Pos2::new(center.x + x * s, center.y + y * s);
    let poly = |pts: &[(f32, f32)], col: Color32, st: Stroke| {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| pt(x, y)).collect();
        painter.add(Shape::convex_polygon(v, col, st));
    };

    // Soft grounded drop shadow
    let sh_off = if lifted { s * 0.22 } else { s * 0.08 };
    painter.circle_filled(
        Pos2::new(center.x, center.y + s * 0.78 + sh_off),
        s * 0.68,
        Color32::from_rgba_unmultiplied(0, 0, 0, if lifted { 92 } else { 58 }),
    );

    // Universal sculpted Staunton pedestal base (all pieces)
    let base_rect = Rect::from_min_max(pt(-0.68, 0.56), pt(0.68, 0.84));
    painter.rect(base_rect, Rounding::same(s * 0.16), fill, stroke);
    let trim_rect = Rect::from_min_max(pt(-0.58, 0.44), pt(0.58, 0.60));
    painter.rect(trim_rect, Rounding::same(s * 0.10), accent, inner_stroke);

    match kind {
        PieceKind::Pawn => {
            // Pedestal body + flared collar + round helm sphere
            poly(
                &[(-0.46, 0.46), (-0.22, -0.16), (0.22, -0.16), (0.46, 0.46)],
                fill,
                stroke,
            );
            let collar = Rect::from_min_max(pt(-0.32, -0.22), pt(0.32, -0.06));
            painter.rect(collar, Rounding::same(s * 0.08), gold, inner_stroke);
            painter.circle(pt(0.0, -0.44), s * 0.30, fill, stroke);
            painter.circle_filled(pt(-0.08, -0.52), s * 0.09, shade);
        }
        PieceKind::Rook => {
            // Fortified Tower Shaft + 3 Crenellated Battlements
            poly(
                &[(-0.44, 0.46), (-0.36, -0.34), (0.36, -0.34), (0.44, 0.46)],
                fill,
                stroke,
            );
            let crown = Rect::from_min_max(pt(-0.50, -0.56), pt(0.50, -0.30));
            painter.rect(crown, Rounding::same(s * 0.06), fill, stroke);
            // 3 Distinct Merlon Turrets
            for mx in [-0.50f32, -0.15, 0.22] {
                let m = Rect::from_min_max(pt(mx, -0.82), pt(mx + 0.28, -0.52));
                painter.rect(m, Rounding::same(s * 0.04), fill, stroke);
            }
            // Faction arched gate emblem
            let gate = Rect::from_min_max(pt(-0.15, 0.02), pt(0.15, 0.40));
            painter.rect(gate, Rounding::same(s * 0.12), accent, inner_stroke);
            painter.line_segment([pt(-0.34, -0.24), pt(0.34, -0.24)], Stroke::new(s * 0.08, gold));
        }
        PieceKind::Knight => {
            // Iconic Sculpted Warhorse Neck, Snout, Mane & Ear!
            poly(
                &[(-0.46, 0.46), (-0.42, -0.18), (-0.12, -0.72), (0.28, -0.62), (0.46, 0.46)],
                fill,
                stroke,
            );
            // Horse head / muzzle facing left (classic Staunton!)
            poly(
                &[(-0.62, -0.02), (-0.54, -0.26), (-0.10, -0.68), (0.16, -0.34), (-0.28, 0.08)],
                fill,
                stroke,
            );
            // Pointed ear & flowing faction mane crest
            poly(&[(-0.22, -0.60), (-0.06, -0.90), (0.12, -0.60)], accent, inner_stroke);
            poly(&[(0.06, -0.58), (0.34, -0.44), (0.44, 0.24), (0.16, 0.24)], accent, inner_stroke);
            // Crisp Horse Eye + Golden Bridle
            painter.circle_filled(pt(-0.24, -0.34), s * 0.075, outline);
            painter.line_segment([pt(-0.54, -0.08), pt(-0.14, -0.22)], Stroke::new(s * 0.07, gold));
        }
        PieceKind::Bishop => {
            // Tall Cleft Mitre + Diagonal Slash + Finial Orb!
            poly(
                &[(-0.42, 0.46), (-0.24, -0.08), (0.24, -0.08), (0.42, 0.46)],
                fill,
                stroke,
            );
            // Bulbous pointed mitre head
            poly(
                &[(-0.34, -0.06), (-0.38, -0.36), (0.0, -0.78), (0.38, -0.36), (0.34, -0.06)],
                fill,
                stroke,
            );
            // Iconic diagonal mitre cleft + cross
            painter.line_segment(
                [pt(0.06, -0.54), pt(0.32, -0.22)],
                Stroke::new((size * 0.055).clamp(2.0, 4.5), accent),
            );
            painter.line_segment([pt(0.0, -0.46), pt(0.0, -0.18)], Stroke::new(s * 0.075, gold));
            painter.line_segment([pt(-0.14, -0.34), pt(0.14, -0.34)], Stroke::new(s * 0.075, gold));
            painter.circle(pt(0.0, -0.84), s * 0.12, gold, inner_stroke);
        }
        PieceKind::Queen => {
            // Royal Gown + 5-Point Spired Coronet + 5 Crown Jewels!
            poly(
                &[(-0.46, 0.46), (-0.30, -0.18), (0.30, -0.18), (0.46, 0.46)],
                fill,
                stroke,
            );
            let spikes = [
                (-0.56f32, -0.62f32),
                (-0.28, -0.78),
                (0.0, -0.84),
                (0.28, -0.78),
                (0.56, -0.62),
            ];
            for &(sx, sy) in &spikes {
                poly(&[(sx * 0.55, -0.14), (sx, sy), (sx * 0.25, -0.14)], fill, stroke);
            }
            // Crown headband
            let band = Rect::from_min_max(pt(-0.38, -0.24), pt(0.38, -0.08));
            painter.rect(band, Rounding::same(s * 0.06), gold, inner_stroke);
            // 5 Jewels atop spikes
            for &(sx, sy) in &spikes {
                painter.circle(pt(sx, sy), s * 0.095, accent, inner_stroke);
            }
            painter.circle(pt(0.0, 0.14), s * 0.12, accent, inner_stroke);
        }
        PieceKind::King => {
            // Broad Imperial Shoulders + Closed Sovereign Crown + Iconic Tall Cross!
            poly(
                &[(-0.48, 0.46), (-0.36, -0.16), (0.36, -0.16), (0.48, 0.46)],
                fill,
                stroke,
            );
            // Twin rounded sovereign crown lobes
            painter.circle(pt(-0.24, -0.34), s * 0.28, fill, stroke);
            painter.circle(pt(0.24, -0.34), s * 0.28, fill, stroke);
            let center_crown = Rect::from_min_max(pt(-0.22, -0.58), pt(0.22, -0.14));
            painter.rect(center_crown, Rounding::same(s * 0.08), accent, inner_stroke);
            let band = Rect::from_min_max(pt(-0.42, -0.22), pt(0.42, -0.06));
            painter.rect(band, Rounding::same(s * 0.06), gold, inner_stroke);
            // Bold Royal Cross on Top (unmistakable King silhouette!)
            let v_bar = Rect::from_min_max(pt(-0.08, -0.96), pt(0.08, -0.52));
            let h_bar = Rect::from_min_max(pt(-0.26, -0.84), pt(0.26, -0.68));
            painter.rect(v_bar, Rounding::same(s * 0.03), gold, inner_stroke);
            painter.rect(h_bar, Rounding::same(s * 0.03), gold, inner_stroke);
        }
    }
}

pub fn render_lichess_board_2d(
    ctx: &egui::Context,
    state: &mut Board2DState<'_>,
) -> Vec<Board2DAction> {
    let mut actions = Vec::new();
    let screen = ctx.screen_rect();
    let (light_c, dark_c, border_c, last_c) = board_palette(state.theme_idx);

    // Reserve clean margin for Top Bar & Bottom Dock while keeping board huge & zoomable!
    let avail_w = (screen.width() - 40.0).max(200.0);
    let avail_h = (screen.height() - 140.0).max(200.0);
    let base_side = avail_w.min(avail_h) * 0.92;
    let board_side = (base_side * state.board_zoom).clamp(220.0, screen.width().min(screen.height()) * 0.96);
    let sq_size = board_side / 8.0;
    let board_rect = Rect::from_center_size(
        Pos2::new(screen.center().x, screen.center().y + 4.0),
        Vec2::splat(board_side),
    );

    egui::Area::new(egui::Id::new("lichess_2d_board"))
        .order(egui::Order::Background)
        .fixed_pos(board_rect.min - Vec2::splat(10.0))
        .show(ctx, |ui| {
            let outer_size = Vec2::splat(board_side + 20.0);
            let (outer_rect, response) = ui.allocate_exact_size(outer_size, Sense::click_and_drag());
            let painter = ui.painter_at(outer_rect);

            // Elevation drop shadow + crisp hardwood/marble frame
            painter.rect_filled(
                board_rect.expand(8.0),
                Rounding::same(10.0),
                border_c,
            );
            painter.rect_stroke(
                board_rect.expand(8.0),
                Rounding::same(10.0),
                Stroke::new(1.5, Color32::from_rgba_unmultiplied(240, 204, 118, 120)),
            );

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

                    if let Some((lf, lt)) = state.last_move {
                        if sq == lf || sq == lt {
                            painter.rect_filled(r_sq, Rounding::ZERO, last_c);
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
                                    Stroke::new(3.0, Color32::from_rgb(255, 64, 52)),
                                );
                            }
                        }
                    }
                    if king_in_check_sq == Some(sq) {
                        painter.circle_filled(
                            c_pos,
                            sq_size * 0.48,
                            Color32::from_rgba_unmultiplied(238, 28, 36, 175),
                        );
                    }

                    // Crisp Rank (1-8) on Left Column & File (a-h) on Bottom Row!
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

            // 2. Legal Move Dots & Corner Capture Triangles (authentic Lichess style!)
            for mv in state.legal_moves {
                let c = sq_to_screen(
                    board_rect,
                    sq_size,
                    state.orientation,
                    sq_file(mv.to) as f32,
                    sq_rank(mv.to) as f32,
                );
                if mv.captured.is_some() || mv.is_en_passant {
                    painter.circle_stroke(
                        c,
                        sq_size * 0.42,
                        Stroke::new(sq_size * 0.085, Color32::from_rgba_unmultiplied(32, 130, 62, 175)),
                    );
                } else {
                    painter.circle_filled(
                        c,
                        sq_size * 0.16,
                        Color32::from_rgba_unmultiplied(24, 108, 48, 150),
                    );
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
                draw_vector_piece(&painter, c, sq_size, p.kind, p.color, false);
            }

            // 4. Animating Pieces (and captured defenders bracing until impact!)
            for a in state.anims {
                if let Some(ck) = a.captured_kind {
                    if !a.impact_fired {
                        let cc = sq_to_screen(
                            board_rect,
                            sq_size,
                            state.orientation,
                            sq_file(a.captured_sq) as f32,
                            sq_rank(a.captured_sq) as f32,
                        );
                        draw_vector_piece(&painter, cc, sq_size, ck, a.captured_color, false);
                    }
                }
                let pos = sq_to_screen(
                    board_rect,
                    sq_size,
                    state.orientation,
                    a.board_pos[0],
                    a.board_pos[1],
                );
                draw_vector_piece(&painter, pos, sq_size * a.scale, a.kind, a.color, true);
            }

            // 5. Tactical Arrows (Right-Click Drag!)
            for arr in state.arrows {
                let p0 = sq_to_screen(
                    board_rect,
                    sq_size,
                    state.orientation,
                    sq_file(arr.from) as f32,
                    sq_rank(arr.from) as f32,
                );
                let p1 = sq_to_screen(
                    board_rect,
                    sq_size,
                    state.orientation,
                    sq_file(arr.to) as f32,
                    sq_rank(arr.to) as f32,
                );
                if arr.from == arr.to {
                    painter.circle_stroke(p0, sq_size * 0.44, Stroke::new(4.0, arr.color));
                } else {
                    let dir = (p1 - p0).normalized();
                    let perp = Vec2::new(-dir.y, dir.x);
                    let tip_base = p1 - dir * (sq_size * 0.30);
                    painter.line_segment([p0 + dir * (sq_size * 0.16), tip_base], Stroke::new(sq_size * 0.13, arr.color));
                    painter.add(Shape::convex_polygon(
                        vec![
                            p1,
                            tip_base + perp * (sq_size * 0.22),
                            tip_base - perp * (sq_size * 0.22),
                        ],
                        arr.color,
                        Stroke::NONE,
                    ));
                }
            }

            // 6. Currently Dragged Piece (follows cursor/finger smoothly with lifted drop shadow!)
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
                        painter.rect_stroke(
                            Rect::from_center_size(hc, Vec2::splat(sq_size)),
                            Rounding::ZERO,
                            Stroke::new(3.0, Color32::from_rgba_unmultiplied(255, 232, 120, 210)),
                        );
                    }
                    draw_vector_piece(&painter, dpos, sq_size * 1.12, p.kind, p.color, true);
                }
            }

            // 7. Pointer Interaction: Drag-and-Drop, Click-to-Move, Right-Click Arrows, & Scroll Zoom!
            if response.hovered() {
                let scroll_y = ui.input(|i| i.raw_scroll_delta.y);
                if scroll_y.abs() > 0.5 {
                    actions.push(Board2DAction::ZoomDelta(scroll_y * 0.0018));
                }
            }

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
                        }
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
            if response.drag_started_by(egui::PointerButton::Secondary) {
                if let Some(pos) = response.interact_pointer_pos() {
                    *state.right_drag_from = screen_to_sq(board_rect, sq_size, state.orientation, pos);
                }
            }
            if response.drag_stopped_by(egui::PointerButton::Secondary) {
                if let Some(from) = state.right_drag_from.take() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if let Some(to) = screen_to_sq(board_rect, sq_size, state.orientation, pos) {
                            actions.push(Board2DAction::ToggleArrow(from, to));
                        }
                    }
                }
            }
            if response.clicked_by(egui::PointerButton::Secondary) {
                if let Some(pos) = response.interact_pointer_pos() {
                    if let Some(sq) = screen_to_sq(board_rect, sq_size, state.orientation, pos) {
                        actions.push(Board2DAction::ToggleArrow(sq, sq));
                    }
                }
            }
        });

    actions
}
