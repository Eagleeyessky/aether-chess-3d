use std::f32::consts::PI;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowAttributes, WindowId};

use crate::audio::SoundEngine;
use crate::chess_core::{
    make_sq, sq_file, sq_rank, Board, ChessMove, Color, GameStatus, PieceKind, BUILTIN_PUZZLES,
};
use crate::geometry::InstanceRaw;
use crate::lichess::{LichessClient, LichessEvent};
use crate::renderer::{CameraUniform, FrameDrawLists, GlassPanelInstance, GpuRenderer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualMode {
    Mode3D,
    Hd2D,
    LichessFlat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveStyle {
    March,
    StepByStep,
    HeroicVault,
    RoyalGlide,
    ArcaneBlink,
}

impl MoveStyle {
    pub fn label(self) -> &'static str {
        match self {
            MoveStyle::March => "Chivalry March",
            MoveStyle::StepByStep => "Square-by-Square (1 Sq)",
            MoveStyle::HeroicVault => "Heroic Vault",
            MoveStyle::RoyalGlide => "Royal Glide",
            MoveStyle::ArcaneBlink => "Arcane Blink",
        }
    }

    pub fn next(self) -> Self {
        match self {
            MoveStyle::March => MoveStyle::StepByStep,
            MoveStyle::StepByStep => MoveStyle::HeroicVault,
            MoveStyle::HeroicVault => MoveStyle::RoyalGlide,
            MoveStyle::RoyalGlide => MoveStyle::ArcaneBlink,
            MoveStyle::ArcaneBlink => MoveStyle::March,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    VsAi,
    Local2P,
    LichessTv,
    Puzzle,
}

#[derive(Debug, Clone, Copy)]
struct ThemeSpec {
    name: &'static str,
    sky_top: [f32; 4],
    sky_mid: [f32; 4],
    fog: [f32; 4],
    light_tint: [f32; 3],
    dark_tint: [f32; 3],
}

const THEMES: &[ThemeSpec] = &[
    ThemeSpec {
        name: "Agatha vs Mason",
        sky_top: [0.12, 0.25, 0.48, 1.0],
        sky_mid: [0.64, 0.68, 0.76, 1.0],
        fog: [0.42, 0.52, 0.66, 0.0078],
        light_tint: [1.0, 0.99, 0.96],
        dark_tint: [0.95, 0.98, 1.06],
    },
    ThemeSpec {
        name: "Songs of Conquest",
        sky_top: [0.10, 0.26, 0.28, 1.0],
        sky_mid: [0.54, 0.68, 0.58, 1.0],
        fog: [0.32, 0.46, 0.42, 0.0082],
        light_tint: [0.96, 0.92, 0.80],
        dark_tint: [0.62, 0.92, 0.82],
    },
    ThemeSpec {
        name: "Grandmaster Walnut",
        sky_top: [0.22, 0.19, 0.16, 1.0],
        sky_mid: [0.66, 0.54, 0.40, 1.0],
        fog: [0.44, 0.36, 0.28, 0.0080],
        light_tint: [1.02, 0.94, 0.78],
        dark_tint: [1.28, 0.88, 0.58],
    },
    ThemeSpec {
        name: "Arcane Sanctum",
        sky_top: [0.18, 0.10, 0.22, 1.0],
        sky_mid: [0.68, 0.38, 0.34, 1.0],
        fog: [0.36, 0.22, 0.28, 0.0085],
        light_tint: [0.94, 0.88, 0.84],
        dark_tint: [1.10, 0.74, 0.86],
    },
];

#[derive(Debug, Clone, Copy)]
struct CamPreset {
    name: &'static str,
    dist: f32,
    elev_deg: f32,
    az_off: f32,
    fov_deg: f32,
    auto_orbit: bool,
}

const CAM_PRESETS: &[CamPreset] = &[
    CamPreset { name: "Classic 3D", dist: 15.8, elev_deg: 41.0, az_off: 0.0, fov_deg: 45.0, auto_orbit: false },
    CamPreset { name: "Grandmaster", dist: 13.8, elev_deg: 58.0, az_off: 0.0, fov_deg: 40.0, auto_orbit: false },
    CamPreset { name: "Cinematic Low", dist: 14.4, elev_deg: 26.0, az_off: 0.42, fov_deg: 48.0, auto_orbit: false },
    CamPreset { name: "Cinema Orbit", dist: 16.8, elev_deg: 35.0, az_off: 0.0, fov_deg: 46.0, auto_orbit: true },
];

struct StepWaypoint {
    sq: u8,
    pos: Vec3,
    occupied: bool,
}

struct ActiveMoveAnim {
    kind: PieceKind,
    color: Color,
    dest_sq: u8,
    from: Vec3,
    to: Vec3,
    style: MoveStyle,
    waypoints: Vec<StepWaypoint>,
    last_step_idx: usize,
    elapsed: f32,
    duration: f32,
    is_capture: bool,
    impact_fired: bool,
    captured_kind: Option<PieceKind>,
    captured_color: Color,
    captured_pos: Vec3,
}

struct KnockbackAnim {
    kind: PieceKind,
    color: Color,
    start: Vec3,
    dir: Vec3,
    elapsed: f32,
    duration: f32,
}

struct ShockwaveVfx {
    pos: Vec3,
    color: [f32; 3],
    max_scale: f32,
    elapsed: f32,
    duration: f32,
}

struct SparkVfx {
    pos: Vec3,
    vel: Vec3,
    color: [f32; 3],
    scale: f32,
    elapsed: f32,
    duration: f32,
}

struct AiReply {
    mv: Option<ChessMove>,
    eval_cp: i32,
    is_hint: bool,
}

pub fn sq_to_world(sq: u8) -> Vec3 {
    let f = sq_file(sq) as f32;
    let r = sq_rank(sq) as f32;
    Vec3::new(f - 3.5, 0.038, 3.5 - r)
}

pub fn world_to_sq(p: Vec3) -> Option<u8> {
    let f = (p.x + 4.0).floor() as i32;
    let r = (4.0 - p.z).floor() as i32;
    if (0..8).contains(&f) && (0..8).contains(&r) {
        Some(make_sq(f, r))
    } else {
        None
    }
}

pub struct ChivalryApp {
    window: Option<Arc<Window>>,
    renderer: Option<GpuRenderer>,
    egui_ctx: egui::Context,
    egui_state: Option<egui_winit::State>,

    // Game & Chess State
    board: Board,
    history: Vec<(Board, String, ChessMove)>,
    redo_stack: Vec<(Board, String, ChessMove)>,
    captured_by_white: Vec<PieceKind>,
    captured_by_black: Vec<PieceKind>,
    game_mode: GameMode,
    player_color: Color,
    ai_depth: u8,
    eval_cp: i32,
    hint_move: Option<ChessMove>,
    last_move: Option<(u8, u8)>,
    selected_sq: Option<u8>,
    legal_for_selected: Vec<ChessMove>,
    pending_promo: Option<(u8, u8)>,

    // Puzzle state
    puzzle_idx: usize,
    puzzle_title: String,
    puzzle_rating: i32,
    puzzle_sol: Vec<String>,
    puzzle_step: usize,

    // Clocks & Names
    white_name: String,
    black_name: String,
    white_elo: i32,
    black_elo: i32,
    white_time: f32,
    black_time: f32,

    // Visual & Camera State
    visual_mode: VisualMode,
    move_style: MoveStyle,
    theme_idx: usize,
    cam_preset_idx: usize,
    orientation: Color,
    cam_dist: f32,
    cam_yaw: f32,
    cam_pitch: f32,
    cam_fov: f32,
    cam_locked: bool,

    // Pointer / Touch / Drag state
    cursor_pos: Vec2,
    left_down: bool,
    right_down: bool,
    orbit_dragging: bool,
    drag_origin_px: Vec2,
    dragging_sq: Option<u8>,
    drag_world_pos: Vec3,
    last_touch_pos: Option<Vec2>,

    // Animations & VFX
    tile_y_off: [f32; 64],
    tile_y_vel: [f32; 64],
    move_anims: Vec<ActiveMoveAnim>,
    knockbacks: Vec<KnockbackAnim>,
    shockwaves: Vec<ShockwaveVfx>,
    sparks: Vec<SparkVfx>,
    shadow_dirty: bool,
    shake_amp: f32,

    // UI toggles & notices
    show_ledger: bool,
    show_settings: bool,
    show_lobby: bool,
    toast_msg: String,
    toast_timer: f32,
    lichess_token_input: String,

    // Async AI & Lichess & Audio
    ai_tx: Sender<AiReply>,
    ai_rx: Receiver<AiReply>,
    ai_thinking: bool,
    lichess: LichessClient,
    sound: SoundEngine,

    // Timing & FPS
    start_time: Instant,
    last_frame: Instant,
    fps_accum: f32,
    fps_frames: u32,
    current_fps: u32,
}

impl ChivalryApp {
    pub fn new() -> Self {
        let (ai_tx, ai_rx) = mpsc::channel();
        let egui_ctx = egui::Context::default();
        // Configure clean crisp white Liquid Glass typography defaults
        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = egui::Color32::TRANSPARENT;
        visuals.panel_fill = egui::Color32::TRANSPARENT;
        visuals.widgets.noninteractive.fg_stroke.color = egui::Color32::from_rgb(248, 250, 255);
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 34);
        visuals.widgets.inactive.fg_stroke.color = egui::Color32::WHITE;
        visuals.widgets.inactive.rounding = egui::Rounding::same(99.0);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 62);
        visuals.widgets.hovered.fg_stroke.color = egui::Color32::WHITE;
        visuals.widgets.hovered.rounding = egui::Rounding::same(99.0);
        visuals.widgets.active.bg_fill = egui::Color32::from_rgba_unmultiplied(248, 212, 118, 220);
        visuals.widgets.active.fg_stroke.color = egui::Color32::from_rgb(20, 16, 8);
        visuals.widgets.active.rounding = egui::Rounding::same(99.0);
        egui_ctx.set_visuals(visuals);

        let now = Instant::now();
        Self {
            window: None,
            renderer: None,
            egui_ctx,
            egui_state: None,
            board: Board::starting(),
            history: Vec::new(),
            redo_stack: Vec::new(),
            captured_by_white: Vec::new(),
            captured_by_black: Vec::new(),
            game_mode: GameMode::VsAi,
            player_color: Color::White,
            ai_depth: 3,
            eval_cp: 0,
            hint_move: None,
            last_move: None,
            selected_sq: None,
            legal_for_selected: Vec::new(),
            pending_promo: None,
            puzzle_idx: 0,
            puzzle_title: String::new(),
            puzzle_rating: 1400,
            puzzle_sol: Vec::new(),
            puzzle_step: 0,
            white_name: "Agatha Vanguard".to_string(),
            black_name: "Mason Warlord AI".to_string(),
            white_elo: 1850,
            black_elo: 1900,
            white_time: 600.0,
            black_time: 600.0,
            visual_mode: VisualMode::Mode3D,
            move_style: MoveStyle::March,
            theme_idx: 0,
            cam_preset_idx: 0,
            orientation: Color::White,
            cam_dist: CAM_PRESETS[0].dist,
            cam_yaw: 0.0,
            cam_pitch: CAM_PRESETS[0].elev_deg.to_radians(),
            cam_fov: CAM_PRESETS[0].fov_deg,
            cam_locked: false,
            cursor_pos: Vec2::ZERO,
            left_down: false,
            right_down: false,
            orbit_dragging: false,
            drag_origin_px: Vec2::ZERO,
            dragging_sq: None,
            drag_world_pos: Vec3::ZERO,
            last_touch_pos: None,
            tile_y_off: [0.0; 64],
            tile_y_vel: [0.0; 64],
            move_anims: Vec::new(),
            knockbacks: Vec::new(),
            shockwaves: Vec::new(),
            sparks: Vec::new(),
            shadow_dirty: true,
            shake_amp: 0.0,
            show_ledger: false,
            show_settings: false,
            show_lobby: false,
            toast_msg: "Chivalry Chess Native DX12/Vulkan — Zero WebView".to_string(),
            toast_timer: 3.5,
            lichess_token_input: String::new(),
            ai_tx,
            ai_rx,
            ai_thinking: false,
            lichess: LichessClient::new(),
            sound: SoundEngine::new(),
            start_time: now,
            last_frame: now,
            fps_accum: 0.0,
            fps_frames: 0,
            current_fps: 120,
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast_msg = msg.into();
        self.toast_timer = 2.8;
    }

    fn apply_cam_preset(&mut self, idx: usize) {
        self.cam_preset_idx = idx % CAM_PRESETS.len();
        let p = CAM_PRESETS[self.cam_preset_idx];
        let base_yaw = if self.orientation == Color::White { 0.0 } else { PI };
        self.cam_dist = p.dist;
        self.cam_pitch = p.elev_deg.to_radians();
        self.cam_yaw = base_yaw + p.az_off;
        self.cam_fov = p.fov_deg;
    }

    fn camera_matrices(&self, aspect: f32) -> (Mat4, Mat4, Vec3) {
        let (dist, pitch, yaw, fov_deg) = if self.visual_mode == VisualMode::LichessFlat {
            let y = if self.orientation == Color::White { 0.0 } else { PI };
            let d = if aspect < 0.95 { 18.5 / aspect.max(0.55) } else { 17.5 };
            (d, 89.2f32.to_radians(), y, 30.0)
        } else {
            let portrait_mul = if aspect < 0.95 { (1.08 / aspect.max(0.48)).min(1.85) } else { 1.0 };
            (self.cam_dist * portrait_mul, self.cam_pitch, self.cam_yaw, self.cam_fov)
        };

        let target = Vec3::new(0.0, 0.25, 0.0);
        let horiz = dist * pitch.cos();
        let mut eye = Vec3::new(horiz * yaw.sin(), dist * pitch.sin(), horiz * yaw.cos());
        if self.shake_amp > 0.002 {
            let t = self.start_time.elapsed().as_secs_f32() * 58.0;
            eye.x += t.sin() * self.shake_amp;
            eye.y += (t * 1.3).cos() * self.shake_amp;
        }
        let view = Mat4::look_at_rh(eye, target, Vec3::Y);
        let proj = Mat4::perspective_rh(fov_deg.to_radians(), aspect.max(0.1), 0.15, 180.0);
        let vp = proj * view;
        (vp, vp.inverse(), eye)
    }

    fn raycast_board(&self, px: Vec2) -> Option<(Vec3, Option<u8>)> {
        let r = self.renderer.as_ref()?;
        let w = r.config.width.max(1) as f32;
        let h = r.config.height.max(1) as f32;
        let aspect = w / h;
        let (_, inv_vp, eye) = self.camera_matrices(aspect);
        let ndc_x = (px.x / w) * 2.0 - 1.0;
        let ndc_y = 1.0 - (px.y / h) * 2.0;
        let p_far = inv_vp * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
        let world_far = p_far.truncate() / p_far.w.max(0.0001);
        let dir = (world_far - eye).normalize_or_zero();
        if dir.y.abs() < 0.0001 {
            return None;
        }
        let t = (0.04 - eye.y) / dir.y;
        if t < 0.0 {
            return None;
        }
        let hit = eye + dir * t;
        Some((hit, world_to_sq(hit)))
    }

    fn build_step_waypoints(&self, from: u8, to: u8, kind: PieceKind) -> Vec<StepWaypoint> {
        let (f0, r0) = (sq_file(from), sq_rank(from));
        let (f1, r1) = (sq_file(to), sq_rank(to));
        let (df, dr) = (f1 - f0, r1 - r0);
        let mk = |f: i32, r: i32, mid: bool| {
            let sq = make_sq(f, r);
            StepWaypoint {
                sq,
                pos: sq_to_world(sq),
                occupied: mid && self.board.squares[sq as usize].is_some(),
            }
        };

        if kind == PieceKind::Knight && ((df.abs() == 2 && dr.abs() == 1) || (df.abs() == 1 && dr.abs() == 2)) {
            let build_l = |long_first: bool| {
                let mut pts = vec![mk(f0, r0, false)];
                let (mut cf, mut cr) = (f0, r0);
                let (sf, sr) = (df.signum(), dr.signum());
                let horiz_long = df.abs() == 2;
                let mut do_h = |pts: &mut Vec<StepWaypoint>, cf: &mut i32, cr: i32| {
                    for _ in 0..df.abs() {
                        *cf += sf;
                        pts.push(mk(*cf, cr, *cf != f1 || cr != r1));
                    }
                };
                let mut do_v = |pts: &mut Vec<StepWaypoint>, cf: i32, cr: &mut i32| {
                    for _ in 0..dr.abs() {
                        *cr += sr;
                        pts.push(mk(cf, *cr, cf != f1 || *cr != r1));
                    }
                };
                if (long_first && horiz_long) || (!long_first && !horiz_long) {
                    do_h(&mut pts, &mut cf, cr);
                    do_v(&mut pts, cf, &mut cr);
                } else {
                    do_v(&mut pts, cf, &mut cr);
                    do_h(&mut pts, &mut cf, cr);
                }
                pts
            };
            let a = build_l(true);
            let b = build_l(false);
            let occ_a = a.iter().filter(|p| p.occupied).count();
            let occ_b = b.iter().filter(|p| p.occupied).count();
            return if occ_b < occ_a { b } else { a };
        }

        let steps = df.abs().max(dr.abs());
        if steps <= 1 {
            return vec![mk(f0, r0, false), mk(f1, r1, false)];
        }
        let (sf, sr) = (df.signum(), dr.signum());
        (0..=steps)
            .map(|s| mk(f0 + sf * s, r0 + sr * s, s > 0 && s < steps))
            .collect()
    }

    fn execute_move(&mut self, mv: ChessMove, from_ai: bool) {
        let Some(piece) = self.board.squares[mv.from as usize] else {
            return;
        };

        // Puzzle validation when player moves
        if self.game_mode == GameMode::Puzzle && !from_ai && self.puzzle_step < self.puzzle_sol.len() {
            let expected = &self.puzzle_sol[self.puzzle_step];
            if mv.uci() != *expected {
                self.show_toast("Not the best tactic — try again!");
                self.sound.play_select();
                return;
            }
            self.puzzle_step += 1;
        }

        let san = self.board.move_to_san(mv);
        let from_pos = sq_to_world(mv.from);
        let to_pos = sq_to_world(mv.to);
        let cap_sq = if mv.is_en_passant {
            make_sq(sq_file(mv.to), sq_rank(mv.from))
        } else {
            mv.to
        };
        let captured = mv.captured.or_else(|| self.board.squares[cap_sq as usize].map(|p| p.kind));
        let cap_pos = sq_to_world(cap_sq);

        let waypoints = self.build_step_waypoints(mv.from, mv.to, piece.kind);
        let num_steps = (waypoints.len().saturating_sub(1)).max(1) as f32;
        let dist = from_pos.distance(to_pos);
        let style = self.move_style;
        let duration = if self.visual_mode == VisualMode::LichessFlat {
            0.14
        } else {
            match style {
                MoveStyle::StepByStep => (num_steps * if num_steps >= 5.0 { 0.16 } else { 0.20 }).max(0.18),
                MoveStyle::ArcaneBlink => 0.34,
                MoveStyle::RoyalGlide => 0.28 + dist * 0.025,
                MoveStyle::HeroicVault => 0.44 + dist * 0.03,
                MoveStyle::March => (0.34 + dist * 0.036).min(0.56),
            }
        };

        self.history.push((self.board.clone(), san, mv));
        self.redo_stack.clear();
        self.board.make_move(mv);

        if let Some(ck) = captured {
            if piece.color == Color::White {
                self.captured_by_white.push(ck);
            } else {
                self.captured_by_black.push(ck);
            }
        }

        self.move_anims.push(ActiveMoveAnim {
            kind: mv.promotion.unwrap_or(piece.kind),
            color: piece.color,
            dest_sq: mv.to,
            from: from_pos,
            to: to_pos,
            style,
            waypoints,
            last_step_idx: 0,
            elapsed: 0.0,
            duration,
            is_capture: captured.is_some(),
            impact_fired: false,
            captured_kind: captured,
            captured_color: piece.color.opp(),
            captured_pos: cap_pos,
        });

        self.last_move = Some((mv.from, mv.to));
        self.selected_sq = None;
        self.legal_for_selected.clear();
        self.hint_move = None;
        self.shadow_dirty = true;
        self.eval_cp = self.board.evaluate_cp();

        // Check game status
        match self.board.status() {
            GameStatus::Checkmate(winner) => {
                self.sound.play_victory();
                self.show_toast(if winner == Color::White {
                    "CHECKMATE — AGATHA KNIGHTS VICTORIOUS!"
                } else {
                    "CHECKMATE — MASON ORDER VICTORIOUS!"
                });
            }
            GameStatus::Stalemate => self.show_toast("STALEMATE — DRAW"),
            GameStatus::DrawFiftyMove | GameStatus::DrawInsufficient => self.show_toast("DRAW"),
            GameStatus::Ongoing => {
                if self.board.in_check(self.board.side) {
                    self.sound.play_check();
                    self.show_toast("CHECK!");
                } else if captured.is_none() {
                    self.sound.play_move();
                }
            }
        }

        // Auto-reply in Puzzle mode or trigger Native Rust AI!
        if self.game_mode == GameMode::Puzzle {
            if self.puzzle_step < self.puzzle_sol.len() {
                if !from_ai {
                    let reply_uci = self.puzzle_sol[self.puzzle_step].clone();
                    self.puzzle_step += 1;
                    if let Some(rmv) = self.board.parse_uci(&reply_uci) {
                        self.execute_move(rmv, true);
                    }
                }
            } else {
                self.sound.play_victory();
                self.show_toast("PUZZLE SOLVED! Loading next tactic...");
            }
        } else if self.game_mode == GameMode::VsAi
            && self.board.side != self.player_color
            && self.board.status() == GameStatus::Ongoing
        {
            self.trigger_ai_search(false);
        }
    }

    fn trigger_ai_search(&mut self, is_hint: bool) {
        if self.ai_thinking {
            return;
        }
        self.ai_thinking = true;
        let b = self.board.clone();
        let depth = if is_hint { 4 } else { self.ai_depth };
        let tx = self.ai_tx.clone();
        thread::spawn(move || {
            let res = b.search_best_move(depth, if is_hint { 450 } else { 320 });
            let (mv, eval_cp) = match res {
                Some((m, e)) => (Some(m), e),
                None => (None, b.evaluate_cp()),
            };
            let _ = tx.send(AiReply { mv, eval_cp, is_hint });
        });
    }

    fn new_game(&mut self, mode: GameMode, as_color: Color) {
        self.lichess.stop_tv();
        self.game_mode = mode;
        self.player_color = as_color;
        self.orientation = as_color;
        self.board = Board::starting();
        self.history.clear();
        self.redo_stack.clear();
        self.captured_by_white.clear();
        self.captured_by_black.clear();
        self.move_anims.clear();
        self.knockbacks.clear();
        self.selected_sq = None;
        self.legal_for_selected.clear();
        self.last_move = None;
        self.hint_move = None;
        self.pending_promo = None;
        self.eval_cp = 0;
        self.white_time = 600.0;
        self.black_time = 600.0;
        self.shadow_dirty = true;
        self.apply_cam_preset(self.cam_preset_idx);

        match mode {
            GameMode::VsAi => {
                self.white_name = if as_color == Color::White { "Agatha Vanguard" } else { "Agatha AI" }.into();
                self.black_name = if as_color == Color::Black { "Mason Warlord" } else { "Mason Warlord AI" }.into();
                self.show_toast("New Match vs Native Rust AI");
                if as_color == Color::Black {
                    self.trigger_ai_search(false);
                }
            }
            GameMode::Local2P => {
                self.white_name = "Agatha Knights".into();
                self.black_name = "Mason Order".into();
                self.show_toast("Local Pass & Play");
            }
            GameMode::LichessTv => {
                self.white_name = "Connecting Lichess TV...".into();
                self.black_name = "Live GM Feed".into();
                self.lichess.start_tv_stream();
                self.show_toast("Connecting to live Lichess TV...");
            }
            GameMode::Puzzle => {
                self.load_next_puzzle();
            }
        }
    }

    fn load_next_puzzle(&mut self) {
        let p = &BUILTIN_PUZZLES[self.puzzle_idx % BUILTIN_PUZZLES.len()];
        self.puzzle_idx = self.puzzle_idx.wrapping_add(1);
        if let Some(b) = Board::from_fen(p.fen) {
            self.board = b;
            self.player_color = self.board.side;
            self.orientation = self.board.side;
            self.apply_cam_preset(self.cam_preset_idx);
            self.puzzle_title = p.title.to_string();
            self.puzzle_rating = p.rating;
            self.puzzle_sol = p.solution.iter().map(|s| s.to_string()).collect();
            self.puzzle_step = 0;
            self.history.clear();
            self.last_move = None;
            self.selected_sq = None;
            self.legal_for_selected.clear();
            self.shadow_dirty = true;
            self.white_name = format!("Tactic: {}", p.title);
            self.black_name = format!("Rating {}", p.rating);
            self.show_toast(format!("Puzzle: {} ({})", p.title, p.rating));
        }
    }

    fn undo_move(&mut self) {
        if let Some((prev_board, san, mv)) = self.history.pop() {
            self.redo_stack.push((self.board.clone(), san, mv));
            self.board = prev_board;
            if self.game_mode == GameMode::VsAi && self.board.side != self.player_color {
                if let Some((prev2, san2, mv2)) = self.history.pop() {
                    self.redo_stack.push((self.board.clone(), san2, mv2));
                    self.board = prev2;
                }
            }
            self.last_move = self.history.last().map(|x| (x.2.from, x.2.to));
            self.selected_sq = None;
            self.legal_for_selected.clear();
            self.shadow_dirty = true;
            self.eval_cp = self.board.evaluate_cp();
        }
    }

    fn handle_square_tap(&mut self, sq: u8) {
        if self.game_mode == GameMode::LichessTv || self.pending_promo.is_some() {
            return;
        }
        if let Some(sel) = self.selected_sq {
            let matching: Vec<ChessMove> = self
                .legal_for_selected
                .iter()
                .copied()
                .filter(|m| m.to == sq)
                .collect();
            if !matching.is_empty() {
                if matching.len() > 1 && matching[0].promotion.is_some() {
                    self.pending_promo = Some((sel, sq));
                } else {
                    self.execute_move(matching[0], false);
                }
                return;
            }
        }
        if let Some(p) = self.board.squares[sq as usize] {
            let can_pick = p.color == self.board.side
                && (self.game_mode == GameMode::Local2P || p.color == self.player_color);
            if can_pick {
                self.selected_sq = Some(sq);
                self.legal_for_selected = self.board.legal_moves_from(sq);
                self.sound.play_select();
                return;
            }
        }
        self.selected_sq = None;
        self.legal_for_selected.clear();
    }

    fn spawn_capture_vfx(&mut self, pos: Vec3, color: Color) {
        let burst = if color == Color::White {
            [0.35, 0.78, 1.0]
        } else {
            [1.0, 0.34, 0.22]
        };
        self.shockwaves.push(ShockwaveVfx {
            pos,
            color: burst,
            max_scale: 2.6,
            elapsed: 0.0,
            duration: 0.46,
        });
        for i in 0..18 {
            let a = (i as f32 / 18.0) * std::f32::consts::TAU + (i as f32 * 0.37);
            let spd = 2.0 + ((i * 7) % 10) as f32 * 0.32;
            self.sparks.push(SparkVfx {
                pos: pos + Vec3::new(0.0, 0.42, 0.0),
                vel: Vec3::new(a.cos() * spd, 2.8 + (i % 4) as f32 * 0.85, a.sin() * spd),
                color: if i % 2 == 0 { burst } else { [1.0, 0.84, 0.38] },
                scale: 0.55 + (i % 3) as f32 * 0.25,
                elapsed: 0.0,
                duration: 0.56,
            });
        }
        self.shake_amp = 0.16;
        self.sound.play_capture();
    }

    fn update_and_render(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.05);
        self.last_frame = now;
        let elapsed = (now - self.start_time).as_secs_f32();

        // FPS counter
        self.fps_accum += dt;
        self.fps_frames += 1;
        if self.fps_accum >= 0.45 {
            self.current_fps = ((self.fps_frames as f32) / self.fps_accum).round() as u32;
            self.fps_accum = 0.0;
            self.fps_frames = 0;
        }
        if self.toast_timer > 0.0 {
            self.toast_timer = (self.toast_timer - dt).max(0.0);
        }
        if self.shake_amp > 0.001 {
            self.shake_amp *= (-11.0 * dt).exp();
        } else {
            self.shake_amp = 0.0;
        }
        if CAM_PRESETS[self.cam_preset_idx].auto_orbit && !self.cam_locked && self.visual_mode != VisualMode::LichessFlat {
            self.cam_yaw += dt * 0.24;
        }
        if self.board.status() == GameStatus::Ongoing && self.game_mode != GameMode::Puzzle {
            if self.board.side == Color::White {
                self.white_time = (self.white_time - dt).max(0.0);
            } else {
                self.black_time = (self.black_time - dt).max(0.0);
            }
        }

        // Poll async Native Rust AI results
        while let Ok(reply) = self.ai_rx.try_recv() {
            self.ai_thinking = false;
            self.eval_cp = reply.eval_cp;
            if reply.is_hint {
                self.hint_move = reply.mv;
                if let Some(m) = reply.mv {
                    self.show_toast(format!("Best Move Hint: {}", self.board.move_to_san(m)));
                }
            } else if let Some(m) = reply.mv {
                if self.game_mode == GameMode::VsAi && self.board.side != self.player_color {
                    self.execute_move(m, true);
                }
            }
        }

        // Poll async Lichess TV / Daily Puzzle / Profile events
        let mut lichess_events = Vec::new();
        while let Ok(ev) = self.lichess.rx.try_recv() {
            lichess_events.push(ev);
        }
        for ev in lichess_events {
            match ev {
                LichessEvent::TvFeatured { white, black, white_elo, black_elo, fen } => {
                    self.white_name = white;
                    self.black_name = black;
                    self.white_elo = white_elo;
                    self.black_elo = black_elo;
                    if let Some(b) = Board::from_fen(&fen) {
                        self.board = b;
                        self.shadow_dirty = true;
                        self.show_toast("Lichess TV Live Connected!");
                    }
                }
                LichessEvent::TvMove { fen, last_move } => {
                    if let Some(b) = Board::from_fen(&fen) {
                        self.board = b;
                        self.last_move = last_move.and_then(|s| {
                            if s.len() >= 4 {
                                Some((crate::chess_core::parse_sq(&s[0..2])?, crate::chess_core::parse_sq(&s[2..4])?))
                            } else {
                                None
                            }
                        });
                        self.shadow_dirty = true;
                        self.sound.play_move();
                    }
                }
                LichessEvent::DailyPuzzle { id, rating, fen, solution_uci, themes } => {
                    if let Some(b) = Board::from_fen(&fen) {
                        self.game_mode = GameMode::Puzzle;
                        self.board = b;
                        self.player_color = self.board.side;
                        self.orientation = self.board.side;
                        self.apply_cam_preset(self.cam_preset_idx);
                        self.puzzle_title = format!("Lichess Daily #{id}");
                        self.puzzle_rating = rating;
                        self.puzzle_sol = solution_uci;
                        self.puzzle_step = 0;
                        self.white_name = self.puzzle_title.clone();
                        self.black_name = format!("{rating} · {themes}");
                        self.shadow_dirty = true;
                        self.show_toast(format!("Lichess Daily Puzzle ({rating}) Loaded!"));
                    }
                }
                LichessEvent::Profile { username, blitz_elo, rapid_elo } => {
                    self.lichess.username = Some(username.clone());
                    self.white_name = username.clone();
                    self.white_elo = rapid_elo.max(blitz_elo);
                    self.show_toast(format!("Signed in to Lichess as {username}!"));
                }
                LichessEvent::Error(e) => self.show_toast(e),
            }
        }

        // Update tile spring recoil physics
        for i in 0..64 {
            if self.tile_y_off[i] != 0.0 || self.tile_y_vel[i] != 0.0 {
                let f = -self.tile_y_off[i] * 105.0 - self.tile_y_vel[i] * 14.0;
                self.tile_y_vel[i] += f * dt;
                self.tile_y_off[i] += self.tile_y_vel[i] * dt;
                if self.tile_y_off[i].abs() < 0.0005 && self.tile_y_vel[i].abs() < 0.001 {
                    self.tile_y_off[i] = 0.0;
                    self.tile_y_vel[i] = 0.0;
                }
            }
        }

        // Step active piece animations & capture impacts
        let mut pending_impacts = Vec::new();
        let mut step_sounds = 0u32;
        let mut i = self.move_anims.len();
        while i > 0 {
            i -= 1;
            let a = &mut self.move_anims[i];
            a.elapsed += dt;
            let t = (a.elapsed / a.duration.max(0.01)).min(1.0);
            if a.style == MoveStyle::StepByStep && a.waypoints.len() >= 2 {
                let n = a.waypoints.len() - 1;
                let seg = ((t * n as f32).floor() as usize).min(n - 1);
                if seg > a.last_step_idx {
                    a.last_step_idx = seg;
                    let sq = a.waypoints[seg].sq as usize;
                    self.tile_y_vel[sq] -= 1.25;
                    step_sounds += 1;
                }
            }
            if a.is_capture && !a.impact_fired && t >= 0.72 {
                a.impact_fired = true;
                pending_impacts.push((a.captured_kind, a.captured_color, a.captured_pos, (a.to - a.from).normalize_or_zero()));
            }
            if t >= 1.0 {
                let sq = a.dest_sq as usize;
                self.tile_y_vel[sq] -= 1.85;
                self.shadow_dirty = true;
                self.move_anims.remove(i);
            }
        }
        for _ in 0..step_sounds {
            self.sound.play_step();
        }
        for (ck, ccol, cpos, dir) in pending_impacts {
            if let Some(kind) = ck {
                self.knockbacks.push(KnockbackAnim {
                    kind,
                    color: ccol,
                    start: cpos,
                    dir,
                    elapsed: 0.0,
                    duration: 0.38,
                });
            }
            self.spawn_capture_vfx(cpos, ccol);
        }

        self.knockbacks.retain_mut(|k| {
            k.elapsed += dt;
            k.elapsed < k.duration
        });
        self.shockwaves.retain_mut(|s| {
            s.elapsed += dt;
            s.elapsed < s.duration
        });
        self.sparks.retain_mut(|p| {
            p.elapsed += dt;
            p.vel.y -= 12.5 * dt;
            p.pos += p.vel * dt;
            p.elapsed < p.duration
        });

        // Build egui UI & collect Liquid Glass Panel Rects!
        let Some(window) = self.window.clone() else { return };
        let raw_input = {
            let Some(egui_state) = self.egui_state.as_mut() else { return };
            egui_state.take_egui_input(&window)
        };
        let ppp = window.scale_factor() as f32;
        let mut glass_panels: Vec<GlassPanelInstance> = Vec::with_capacity(16);

        let egui_ctx = self.egui_ctx.clone();
        let full_output = egui_ctx.run(raw_input, |ctx| {
            self.build_liquid_glass_ui(ctx, ppp, &mut glass_panels);
        });
        if let Some(egui_state) = self.egui_state.as_mut() {
            egui_state.handle_platform_output(&window, full_output.platform_output);
        }
        let egui_tris = egui_ctx.tessellate(full_output.shapes, full_output.pixels_per_point);

        // Assemble GPU Draw Lists (read viewport size before mutable renderer borrow)
        let (cfg_w, cfg_h) = match self.renderer.as_ref() {
            Some(r) => (r.config.width.max(1), r.config.height.max(1)),
            None => return,
        };
        let w = cfg_w as f32;
        let h = cfg_h as f32;
        let aspect = w / h;
        let (vp, inv_vp, eye) = self.camera_matrices(aspect);
        let sun_dir = Vec3::new(0.45, 0.82, 0.40).normalize();
        let light_view = Mat4::look_at_rh(sun_dir * 16.0, Vec3::ZERO, Vec3::Y);
        let light_proj = Mat4::orthographic_rh(-6.5, 6.5, -6.5, 6.5, 1.0, 36.0);
        let light_vp = light_proj * light_view;
        let theme = THEMES[self.theme_idx % THEMES.len()];
        let mode_f = match self.visual_mode {
            VisualMode::Mode3D => 0.0,
            VisualMode::Hd2D => 1.0,
            VisualMode::LichessFlat => 2.0,
        };

        let cam_u = CameraUniform {
            view_proj: vp.to_cols_array_2d(),
            inv_view_proj: inv_vp.to_cols_array_2d(),
            light_view_proj: light_vp.to_cols_array_2d(),
            cam_pos: [eye.x, eye.y, eye.z, 1.0],
            sun_dir: [sun_dir.x, sun_dir.y, sun_dir.z, 0.0],
            sky_top: theme.sky_top,
            sky_mid: theme.sky_mid,
            fog_col: theme.fog,
            params: [elapsed, mode_f, aspect, self.theme_idx as f32],
        };

        let mut lists = FrameDrawLists::new(cam_u);
        lists.show_world = self.visual_mode != VisualMode::LichessFlat;
        lists.shadow_dirty = self.shadow_dirty;
        self.shadow_dirty = false;
        lists.glass_panels = glass_panels;

        // 1. 64 Beveled Marble Tiles
        for sq in 0..64u8 {
            let f = sq_file(sq);
            let r = sq_rank(sq);
            let is_light = (f + r) % 2 == 1;
            let pos = Vec3::new(f as f32 - 3.5, self.tile_y_off[sq as usize], 3.5 - r as f32);
            let tint = if is_light { theme.light_tint } else { theme.dark_tint };
            let inst = InstanceRaw::from_mat4(Mat4::from_translation(pos), [tint[0], tint[1], tint[2], 1.0]);
            if is_light {
                lists.light_tiles.push(inst);
            } else {
                lists.dark_tiles.push(inst);
            }
        }

        // 2. Standing Pieces (skip squares currently mid-animation or being dragged)
        for sq in 0..64u8 {
            let Some(p) = self.board.squares[sq as usize] else { continue };
            if self.move_anims.iter().any(|a| a.dest_sq == sq) {
                continue;
            }
            let mut pos = sq_to_world(sq);
            if self.dragging_sq == Some(sq) {
                pos = self.drag_world_pos;
            } else if self.selected_sq == Some(sq) && self.visual_mode != VisualMode::LichessFlat {
                pos.y += 0.22 + (elapsed * 5.2).sin() * 0.045;
            }
            let base_yaw = if p.color == Color::White { PI } else { 0.0 };
            let scale = if self.visual_mode == VisualMode::LichessFlat {
                Vec3::new(1.0, 0.25, 1.0)
            } else {
                Vec3::ONE
            };
            let mat = Mat4::from_scale_rotation_translation(scale, Quat::from_rotation_y(base_yaw), pos);
            let bucket = (p.color as usize) * 6 + (p.kind as usize);
            lists.pieces[bucket].push(InstanceRaw::from_mat4(
                mat,
                [1.0, 1.0, 1.0, if p.color == Color::White { 0.0 } else { 1.0 }],
            ));
        }

        // 3. Animating Pieces (ALL 5 MOVEMENT STYLES: March, Square-by-Square, Heroic Vault, Royal Glide, Arcane Blink!)
        for a in &self.move_anims {
            let t = (a.elapsed / a.duration.max(0.01)).clamp(0.0, 1.0);
            let base_yaw = if a.color == Color::White { PI } else { 0.0 };
            let dir = (a.to - a.from).normalize_or_zero();
            let travel_yaw = dir.x.atan2(dir.z);
            let (pos, rot, scale) = match a.style {
                MoveStyle::ArcaneBlink => {
                    if t < 0.45 {
                        let bt = t / 0.45;
                        let s = (1.0 - bt * bt).max(0.04);
                        (a.from + Vec3::Y * (bt * 0.45), Quat::from_rotation_y(base_yaw + bt * PI * 2.5), Vec3::new(s, 1.0 + bt * 0.6, s))
                    } else {
                        let bt = (t - 0.45) / 0.55;
                        let e = 1.0 - (1.0 - bt).powi(3);
                        let s = 0.04 + e * 0.96;
                        (a.to + Vec3::Y * ((1.0 - e) * 0.45), Quat::from_rotation_y(base_yaw + (1.0 - e) * PI * 2.5), Vec3::new(s, 1.0 + (1.0 - e) * 0.5, s))
                    }
                }
                MoveStyle::StepByStep if a.waypoints.len() >= 2 => {
                    let n = a.waypoints.len() - 1;
                    let scaled = t * n as f32;
                    let seg = (scaled.floor() as usize).min(n - 1);
                    let seg_raw = scaled - seg as f32;
                    let u = (seg_raw / 0.82).min(1.0);
                    let eu = if u < 0.5 { 2.0 * u * u } else { 1.0 - (-2.0 * u + 2.0).powi(2) * 0.5 };
                    let wp_a = &a.waypoints[seg];
                    let wp_b = &a.waypoints[seg + 1];
                    let vault = wp_a.occupied || wp_b.occupied;
                    let hop = if vault { 0.85 } else if a.kind == PieceKind::Knight { 0.38 } else { 0.19 };
                    let mut p = wp_a.pos.lerp(wp_b.pos, eu);
                    p.y += (u * PI).sin() * hop;
                    let sd = wp_b.pos - wp_a.pos;
                    let syaw = sd.x.atan2(sd.z);
                    let lean = (u * PI).sin() * 0.14;
                    (p, Quat::from_euler(glam::EulerRot::YXZ, syaw, lean, 0.0), Vec3::ONE)
                }
                MoveStyle::HeroicVault => {
                    let e = if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) * 0.5 };
                    let mut p = a.from.lerp(a.to, e);
                    p.y += (t * PI).sin() * 1.65;
                    let pitch = (t * PI).cos() * 0.25;
                    (p, Quat::from_euler(glam::EulerRot::YXZ, travel_yaw, pitch, 0.0), Vec3::ONE)
                }
                MoveStyle::RoyalGlide => {
                    let e = 1.0 - (1.0 - t).powf(2.4);
                    (a.from.lerp(a.to, e), Quat::from_rotation_y(base_yaw), Vec3::ONE)
                }
                _ => {
                    // Chivalry March (articulated bounding stride / cavalry gallop!)
                    let e = if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) * 0.5 };
                    let mut p = a.from.lerp(a.to, e);
                    let hop = if a.kind == PieceKind::Knight {
                        (t * PI).sin() * 1.42
                    } else {
                        (t * 6.0 * PI).sin().abs() * 0.10 * (t * PI).sin()
                    };
                    p.y += hop;
                    let pitch = (t * PI).sin() * if a.is_capture { 0.26 } else { 0.14 };
                    (p, Quat::from_euler(glam::EulerRot::YXZ, travel_yaw, pitch, 0.0), Vec3::ONE)
                }
            };
            let bucket = (a.color as usize) * 6 + (a.kind as usize);
            lists.pieces[bucket].push(InstanceRaw::from_mat4(
                Mat4::from_scale_rotation_translation(scale, rot, pos),
                [1.0, 1.0, 1.0, if a.color == Color::White { 0.0 } else { 1.0 }],
            ));
        }

        // 4. Knockback Tumbling Captured Pieces
        for k in &self.knockbacks {
            let t = (k.elapsed / k.duration).min(1.0);
            let e = 1.0 - (1.0 - t).powi(2);
            let pos = k.start + k.dir * (e * 1.5) + Vec3::Y * ((t * PI).sin() * 1.15 - t * t * 0.45);
            let rot = Quat::from_euler(glam::EulerRot::XYZ, t * 7.5, 0.0, -t * 6.2);
            let s = if t > 0.45 { (1.0 - (t - 0.45) / 0.55).max(0.02) } else { 1.0 };
            let bucket = (k.color as usize) * 6 + (k.kind as usize);
            lists.pieces[bucket].push(InstanceRaw::from_mat4(
                Mat4::from_scale_rotation_translation(Vec3::splat(s), rot, pos),
                [1.0, 1.0, 1.0, if k.color == Color::White { 0.0 } else { 1.0 }],
            ));
        }

        // 5. Tactical Overlays & Additive Combat VFX
        if let Some((lf, lt)) = self.last_move {
            for sq in [lf, lt] {
                let p = sq_to_world(sq) + Vec3::Y * 0.012;
                lists.vfx_squares.push(InstanceRaw::from_mat4(Mat4::from_translation(p), [0.35, 0.72, 1.0, 0.32]));
            }
        }
        if let Some(hm) = self.hint_move {
            for sq in [hm.from, hm.to] {
                let p = sq_to_world(sq) + Vec3::Y * 0.016;
                lists.vfx_squares.push(InstanceRaw::from_mat4(Mat4::from_translation(p), [0.28, 0.92, 0.72, 0.42]));
            }
        }
        if let Some(sel) = self.selected_sq {
            let sp = sq_to_world(sel) + Vec3::Y * 0.02;
            lists.vfx_squares.push(InstanceRaw::from_mat4(Mat4::from_translation(sp), [0.98, 0.80, 0.28, 0.42]));
            lists.vfx_rings.push(InstanceRaw::from_mat4(
                Mat4::from_scale_rotation_translation(Vec3::splat(1.12), Quat::from_rotation_y(elapsed * 2.2), sp + Vec3::Y * 0.02),
                [1.0, 0.84, 0.32, 0.85],
            ));
            for mv in &self.legal_for_selected {
                let tp = sq_to_world(mv.to);
                if mv.captured.is_some() || mv.is_en_passant {
                    lists.vfx_rings.push(InstanceRaw::from_mat4(
                        Mat4::from_translation(tp + Vec3::Y * 0.03),
                        [1.0, 0.28, 0.22, 0.92],
                    ));
                } else {
                    lists.vfx_orbs.push(InstanceRaw::from_mat4(
                        Mat4::from_translation(tp + Vec3::Y * (0.16 + (elapsed * 4.5).sin() * 0.035)),
                        [0.30, 0.92, 0.76, 0.88],
                    ));
                }
            }
        }
        if self.board.in_check(self.board.side) {
            if let Some(ksq) = self.board.king_square(self.board.side) {
                let kp = sq_to_world(ksq) + Vec3::Y * 0.03;
                let s = 1.05 + (elapsed * 8.5).sin() * 0.12;
                lists.vfx_rings.push(InstanceRaw::from_mat4(
                    Mat4::from_scale_rotation_translation(Vec3::new(s, 1.0, s), Quat::from_rotation_y(-elapsed * 3.0), kp),
                    [1.0, 0.14, 0.22, 0.95],
                ));
            }
        }
        for sw in &self.shockwaves {
            let t = (sw.elapsed / sw.duration).min(1.0);
            let sc = 0.6 + (1.0 - (1.0 - t).powi(3)) * sw.max_scale * 2.2;
            lists.vfx_rings.push(InstanceRaw::from_mat4(
                Mat4::from_scale_rotation_translation(Vec3::new(sc, 1.0, sc), Quat::IDENTITY, sw.pos + Vec3::Y * 0.05),
                [sw.color[0], sw.color[1], sw.color[2], (1.0 - t) * 0.92],
            ));
        }
        for sp in &self.sparks {
            let t = (sp.elapsed / sp.duration).min(1.0);
            lists.vfx_orbs.push(InstanceRaw::from_mat4(
                Mat4::from_scale_rotation_translation(Vec3::splat(sp.scale * (1.0 - t * 0.65)), Quat::IDENTITY, sp.pos),
                [sp.color[0], sp.color[1], sp.color[2], (1.0 - t) * 0.95],
            ));
        }

        let Some(renderer) = self.renderer.as_mut() else { return };
        let screen_desc = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [renderer.config.width, renderer.config.height],
            pixels_per_point: full_output.pixels_per_point,
        };
        if let Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) =
            renderer.render(&lists, &egui_tris, &full_output.textures_delta, &screen_desc)
        {
            let s = window.inner_size();
            renderer.resize(s.width, s.height);
        }
        window.request_redraw();
    }

    // ==================== TRUE GPU APPLE LIQUID GLASS HUD ====================
    fn build_liquid_glass_ui(
        &mut self,
        ctx: &egui::Context,
        ppp: f32,
        glass: &mut Vec<GlassPanelInstance>,
    ) {
        let push_glass = |glass: &mut Vec<GlassPanelInstance>, rect: egui::Rect, radius_dp: f32, alpha: f32, tint: [f32; 3]| {
            glass.push(GlassPanelInstance {
                rect: [rect.min.x * ppp, rect.min.y * ppp, rect.width() * ppp, rect.height() * ppp],
                style: [radius_dp * ppp, alpha, 1.18, 1.0],
                tint: [tint[0], tint[1], tint[2], 1.0],
            });
        };

        let glass_frame = egui::Frame::none().inner_margin(egui::Margin::symmetric(12.0, 6.0));
        let card_frame = egui::Frame::none().inner_margin(egui::Margin::symmetric(14.0, 10.0));
        let clear_tint = [0.82, 0.90, 1.0];
        let deep_tint = [0.12, 0.18, 0.30];

        // 1. TOP-LEFT FLOATING LIQUID GLASS BRAND & MODE CAPSULE
        let r = egui::Area::new(egui::Id::new("top_left"))
            .anchor(egui::Align2::LEFT_TOP, [14.0, 12.0])
            .show(ctx, |ui| {
                glass_frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("♞ CHIVALRY CHESS").strong().size(15.0).color(egui::Color32::WHITE));
                        ui.separator();
                        let fps_col = if self.current_fps >= 90 {
                            egui::Color32::from_rgb(120, 255, 195)
                        } else {
                            egui::Color32::from_rgb(255, 220, 120)
                        };
                        ui.label(egui::RichText::new(format!("{} FPS · NATIVE", self.current_fps)).monospace().size(11.5).color(fps_col));
                    });
                });
            })
            .response
            .rect;
        push_glass(glass, r, 99.0, 0.16, clear_tint);

        // 2. TOP-CENTER 3-WAY ENGINE SWITCHER CAPSULE (3D | HD-2D | LICHESS)
        let r = egui::Area::new(egui::Id::new("top_center"))
            .anchor(egui::Align2::CENTER_TOP, [0.0, 12.0])
            .show(ctx, |ui| {
                glass_frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (m, lbl) in [
                            (VisualMode::Mode3D, "4K 3D"),
                            (VisualMode::Hd2D, "HD-2D"),
                            (VisualMode::LichessFlat, "Lichess"),
                        ] {
                            let active = self.visual_mode == m;
                            let btn = egui::Button::new(
                                egui::RichText::new(lbl)
                                    .strong()
                                    .size(12.0)
                                    .color(if active { egui::Color32::from_rgb(16, 20, 32) } else { egui::Color32::WHITE }),
                            )
                            .fill(if active {
                                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 232)
                            } else {
                                egui::Color32::TRANSPARENT
                            })
                            .rounding(99.0);
                            if ui.add(btn).clicked() {
                                self.visual_mode = m;
                                self.shadow_dirty = true;
                            }
                        }
                    });
                });
            })
            .response
            .rect;
        push_glass(glass, r, 99.0, 0.16, clear_tint);

        // 3. TOP-RIGHT UTILITY CAPSULE (LEDGER, LOBBY, SETTINGS)
        let r = egui::Area::new(egui::Id::new("top_right"))
            .anchor(egui::Align2::RIGHT_TOP, [-14.0, 12.0])
            .show(ctx, |ui| {
                glass_frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Lobby / Lichess").clicked() {
                            self.show_lobby = !self.show_lobby;
                        }
                        if ui.button("Moves").clicked() {
                            self.show_ledger = !self.show_ledger;
                        }
                        if ui.button("⚙").clicked() {
                            self.show_settings = !self.show_settings;
                        }
                    });
                });
            })
            .response
            .rect;
        push_glass(glass, r, 99.0, 0.16, clear_tint);

        // 4. LEFT FLOATING MATCH CLOCK & AGATHA vs MASON PLATE
        let r = egui::Area::new(egui::Id::new("clock_plate"))
            .anchor(egui::Align2::LEFT_TOP, [14.0, 62.0])
            .show(ctx, |ui| {
                card_frame.show(ui, |ui| {
                    ui.set_min_width(198.0);
                    let fmt_t = |s: f32| {
                        let sec = s.max(0.0) as u32;
                        format!("{:02}:{:02}", sec / 60, sec % 60)
                    };
                    // Mason (Black) Row
                    ui.horizontal(|ui| {
                        let active = self.board.side == Color::Black;
                        ui.label(egui::RichText::new("●").color(egui::Color32::from_rgb(235, 52, 62)));
                        ui.label(egui::RichText::new(self.black_name.as_str()).strong().color(if active { egui::Color32::from_rgb(255, 224, 138) } else { egui::Color32::WHITE }));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(fmt_t(self.black_time)).monospace().strong());
                        });
                    });
                    ui.separator();
                    // Agatha (White) Row
                    ui.horizontal(|ui| {
                        let active = self.board.side == Color::White;
                        ui.label(egui::RichText::new("●").color(egui::Color32::from_rgb(82, 162, 255)));
                        ui.label(egui::RichText::new(self.white_name.as_str()).strong().color(if active { egui::Color32::from_rgb(255, 224, 138) } else { egui::Color32::WHITE }));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(fmt_t(self.white_time)).monospace().strong());
                        });
                    });
                    ui.add_space(4.0);
                    let eval_str = if self.eval_cp >= 0 {
                        format!("Eval +{:.1}", self.eval_cp as f32 / 100.0)
                    } else {
                        format!("Eval {:.1}", self.eval_cp as f32 / 100.0)
                    };
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(eval_str).monospace().size(11.0).color(egui::Color32::from_rgb(175, 225, 255)));
                        ui.label(egui::RichText::new(format!("· {}", self.move_style.label())).size(10.5).color(egui::Color32::from_rgb(220, 226, 240)));
                    });
                });
            })
            .response
            .rect;
        push_glass(glass, r, 20.0, 0.24, deep_tint);

        // 5. BOTTOM-CENTER FLOATING LIQUID GLASS COMMAND DOCK
        let r = egui::Area::new(egui::Id::new("bottom_dock"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -14.0])
            .show(ctx, |ui| {
                glass_frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let new_btn = egui::Button::new(
                            egui::RichText::new("+ New").strong().color(egui::Color32::from_rgb(18, 14, 6)),
                        )
                        .fill(egui::Color32::from_rgba_unmultiplied(248, 208, 108, 240))
                        .rounding(99.0);
                        if ui.add(new_btn).clicked() {
                            self.new_game(GameMode::VsAi, self.player_color);
                        }
                        if ui.button("↶ Undo").clicked() {
                            self.undo_move();
                        }
                        if ui.button("✦ Hint").clicked() {
                            self.trigger_ai_search(true);
                        }
                        if ui.button(format!("Move: {}", match self.move_style {
                            MoveStyle::March => "March",
                            MoveStyle::StepByStep => "1-Sq",
                            MoveStyle::HeroicVault => "Vault",
                            MoveStyle::RoyalGlide => "Glide",
                            MoveStyle::ArcaneBlink => "Blink",
                        })).clicked() {
                            self.move_style = self.move_style.next();
                            self.show_toast(format!("Move Style: {}", self.move_style.label()));
                        }
                        if ui.button(format!("Cam: {}", CAM_PRESETS[self.cam_preset_idx].name)).clicked() {
                            self.apply_cam_preset(self.cam_preset_idx + 1);
                        }
                        if ui.button("Flip").clicked() {
                            self.orientation = self.orientation.opp();
                            self.apply_cam_preset(self.cam_preset_idx);
                        }
                        if ui.button(if self.cam_locked { "🔒" } else { "🔓" }).clicked() {
                            self.cam_locked = !self.cam_locked;
                        }
                    });
                });
            })
            .response
            .rect;
        push_glass(glass, r, 99.0, 0.16, clear_tint);

        // 6. OPTIONAL SLIDE-OUT MOVE LEDGER (RIGHT LIQUID GLASS SHEET)
        if self.show_ledger {
            let r = egui::Area::new(egui::Id::new("ledger_sheet"))
                .anchor(egui::Align2::RIGHT_TOP, [-14.0, 62.0])
                .show(ctx, |ui| {
                    card_frame.show(ui, |ui| {
                        ui.set_width(230.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Battle Ledger").strong().size(14.0));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("✕").clicked() {
                                    self.show_ledger = false;
                                }
                            });
                        });
                        ui.separator();
                        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                            let mut idx = 0;
                            while idx < self.history.len() {
                                let num = idx / 2 + 1;
                                let w_san = &self.history[idx].1;
                                let b_san = self.history.get(idx + 1).map(|x| x.1.as_str()).unwrap_or("");
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(format!("{num:>2}.")).monospace().color(egui::Color32::from_rgb(185, 195, 215)));
                                    ui.label(egui::RichText::new(format!("{w_san:<8}")).monospace().strong());
                                    ui.label(egui::RichText::new(b_san).monospace());
                                });
                                idx += 2;
                            }
                        });
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 24.0, 0.28, deep_tint);
        }

        // 7. SETTINGS MODAL (LIQUID GLASS SHEET)
        if self.show_settings {
            let r = egui::Area::new(egui::Id::new("settings_sheet"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    card_frame.show(ui, |ui| {
                        ui.set_width(350.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Chivalry Chess Settings").strong().size(16.0));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("✕").clicked() {
                                    self.show_settings = false;
                                }
                            });
                        });
                        ui.separator();
                        if let Some(rend) = &self.renderer {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Native GPU: {} ({}x MSAA · Zero WebView)",
                                    rend.adapter_name, rend.msaa_samples
                                ))
                                .monospace()
                                .size(11.0)
                                .color(egui::Color32::from_rgb(130, 248, 198)),
                            );
                        }
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("Piece Move Animation Style [Y]:").strong());
                        ui.horizontal_wrapped(|ui| {
                            for st in [
                                MoveStyle::March,
                                MoveStyle::StepByStep,
                                MoveStyle::HeroicVault,
                                MoveStyle::RoyalGlide,
                                MoveStyle::ArcaneBlink,
                            ] {
                                if ui.selectable_label(self.move_style == st, st.label()).clicked() {
                                    self.move_style = st;
                                }
                            }
                        });
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("3D Realm Theme [T]:").strong());
                        ui.horizontal_wrapped(|ui| {
                            for (ti, th) in THEMES.iter().enumerate() {
                                if ui.selectable_label(self.theme_idx == ti, th.name).clicked() {
                                    self.theme_idx = ti;
                                }
                            }
                        });
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("Native Rust AI Depth:").strong());
                        ui.horizontal(|ui| {
                            for (d, lbl) in [(2, "Squire"), (3, "Knight"), (4, "Master")] {
                                if ui.selectable_label(self.ai_depth == d, lbl).clicked() {
                                    self.ai_depth = d;
                                }
                            }
                        });
                        ui.add_space(6.0);
                        ui.checkbox(&mut self.sound.muted, "Mute Synthesized Medieval Audio");
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 26.0, 0.34, deep_tint);
        }

        // 8. NEW GAME & LICHESS LOBBY MODAL
        if self.show_lobby {
            let r = egui::Area::new(egui::Id::new("lobby_sheet"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    card_frame.show(ui, |ui| {
                        ui.set_width(360.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Battle Arena & Lichess").strong().size(16.0));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("✕").clicked() {
                                    self.show_lobby = false;
                                }
                            });
                        });
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.button("Play Agatha (White) vs AI").clicked() {
                                self.new_game(GameMode::VsAi, Color::White);
                                self.show_lobby = false;
                            }
                            if ui.button("Play Mason (Black) vs AI").clicked() {
                                self.new_game(GameMode::VsAi, Color::Black);
                                self.show_lobby = false;
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.button("Local 2-Player").clicked() {
                                self.new_game(GameMode::Local2P, Color::White);
                                self.show_lobby = false;
                            }
                            if ui.button("Tactical Puzzles").clicked() {
                                self.new_game(GameMode::Puzzle, Color::White);
                                self.show_lobby = false;
                            }
                        });
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("Native Lichess Integration (Pure Rust TLS):").strong());
                        ui.horizontal(|ui| {
                            if ui.button("📺 Watch Live Lichess TV").clicked() {
                                self.new_game(GameMode::LichessTv, Color::White);
                                self.show_lobby = false;
                            }
                            if ui.button("🧩 Lichess Daily Puzzle").clicked() {
                                self.lichess.fetch_daily_puzzle();
                                self.show_lobby = false;
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.text_edit_singleline(&mut self.lichess_token_input);
                            if ui.button("Link Token").clicked() {
                                let tok = self.lichess_token_input.clone();
                                self.lichess.verify_token(tok);
                            }
                        });
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 26.0, 0.34, deep_tint);
        }

        // 9. PROMOTION PICKER
        if let Some((from, to)) = self.pending_promo {
            let r = egui::Area::new(egui::Id::new("promo_sheet"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    card_frame.show(ui, |ui| {
                        ui.label(egui::RichText::new("Promote Pawn:").strong().size(15.0));
                        ui.horizontal(|ui| {
                            for (pk, lbl) in [
                                (PieceKind::Queen, "♕ Queen"),
                                (PieceKind::Rook, "♖ Rook"),
                                (PieceKind::Bishop, "♗ Bishop"),
                                (PieceKind::Knight, "♘ Knight"),
                            ] {
                                if ui.button(lbl).clicked() {
                                    let chosen = self
                                        .board
                                        .legal_moves()
                                        .into_iter()
                                        .find(|m| m.from == from && m.to == to && m.promotion == Some(pk));
                                    self.pending_promo = None;
                                    if let Some(mv) = chosen {
                                        self.execute_move(mv, false);
                                    }
                                }
                            }
                        });
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 22.0, 0.36, deep_tint);
        }

        // 10. FLOATING LIQUID GLASS TOAST CALLOUT
        if self.toast_timer > 0.0 && !self.toast_msg.is_empty() {
            let r = egui::Area::new(egui::Id::new("toast_pill"))
                .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -64.0])
                .show(ctx, |ui| {
                    glass_frame.show(ui, |ui| {
                        ui.label(egui::RichText::new(self.toast_msg.as_str()).strong().color(egui::Color32::from_rgb(255, 242, 198)));
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 99.0, 0.22, deep_tint);
        }
    }
}

impl ApplicationHandler for ChivalryApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = WindowAttributes::default()
            .with_title("Chivalry Chess — Pure Native DX12/Vulkan")
            .with_inner_size(winit::dpi::LogicalSize::new(1360.0, 860.0));
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        let egui_state = egui_winit::State::new(
            self.egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        let renderer = GpuRenderer::new(window.clone());
        self.window = Some(window);
        self.renderer = Some(renderer);
        self.egui_state = Some(egui_state);
    }

    #[cfg(target_os = "android")]
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.renderer = None;
        self.egui_state = None;
        self.window = None;
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let mut consumed = false;
        if let (Some(win), Some(st)) = (self.window.as_ref(), self.egui_state.as_mut()) {
            let resp = st.on_window_event(win, &event);
            consumed = resp.consumed;
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(new_size) => {
                if let Some(r) = self.renderer.as_mut() {
                    r.resize(new_size.width, new_size.height);
                }
            }
            WindowEvent::RedrawRequested => {
                self.update_and_render();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let next = Vec2::new(position.x as f32, position.y as f32);
                let delta = next - self.cursor_pos;
                self.cursor_pos = next;
                if self.orbit_dragging && !self.cam_locked && self.visual_mode != VisualMode::LichessFlat {
                    self.cam_yaw -= delta.x * 0.006;
                    self.cam_pitch = (self.cam_pitch + delta.y * 0.005).clamp(0.24, 1.48);
                } else if self.left_down && !consumed {
                    if let Some(sq) = self.dragging_sq {
                        if let Some((hit, _)) = self.raycast_board(self.cursor_pos) {
                            self.drag_world_pos = Vec3::new(hit.x.clamp(-4.2, 4.2), 0.72, hit.z.clamp(-4.2, 4.2));
                        }
                        let _ = sq;
                    } else if (self.cursor_pos - self.drag_origin_px).length() > 8.0 && !self.cam_locked && self.visual_mode != VisualMode::LichessFlat {
                        self.orbit_dragging = true;
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } if !consumed => match (button, state) {
                (MouseButton::Right, ElementState::Pressed) => {
                    self.right_down = true;
                    self.orbit_dragging = true;
                }
                (MouseButton::Right, ElementState::Released) => {
                    self.right_down = false;
                    self.orbit_dragging = false;
                }
                (MouseButton::Left, ElementState::Pressed) => {
                    self.left_down = true;
                    self.drag_origin_px = self.cursor_pos;
                    if let Some((hit, Some(sq))) = self.raycast_board(self.cursor_pos) {
                        if let Some(p) = self.board.squares[sq as usize] {
                            let mine = p.color == self.board.side
                                && (self.game_mode == GameMode::Local2P || p.color == self.player_color);
                            if mine && self.selected_sq != Some(sq) {
                                self.selected_sq = Some(sq);
                                self.legal_for_selected = self.board.legal_moves_from(sq);
                                self.dragging_sq = Some(sq);
                                self.drag_world_pos = hit + Vec3::Y * 0.65;
                                self.sound.play_select();
                            }
                        }
                    }
                }
                (MouseButton::Left, ElementState::Released) => {
                    self.left_down = false;
                    let was_orbit = self.orbit_dragging;
                    self.orbit_dragging = false;
                    let dragged = self.dragging_sq.take();
                    if !was_orbit {
                        if let Some((_, Some(sq))) = self.raycast_board(self.cursor_pos) {
                            if let Some(from_sq) = dragged {
                                if from_sq != sq {
                                    self.handle_square_tap(sq);
                                }
                            } else {
                                self.handle_square_tap(sq);
                            }
                        }
                    }
                }
                _ => {}
            },
            WindowEvent::MouseWheel { delta, .. } if !consumed && !self.cam_locked => {
                let scroll = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(PhysicalPosition { y, .. }) => (y as f32) * 0.02,
                };
                self.cam_dist = (self.cam_dist - scroll * 1.1).clamp(6.5, 42.0);
            }
            WindowEvent::Touch(touch) if !consumed => {
                let p = Vec2::new(touch.location.x as f32, touch.location.y as f32);
                match touch.phase {
                    TouchPhase::Started => {
                        self.cursor_pos = p;
                        self.drag_origin_px = p;
                        self.last_touch_pos = Some(p);
                        self.orbit_dragging = false;
                    }
                    TouchPhase::Moved => {
                        if let Some(prev) = self.last_touch_pos {
                            let d = p - prev;
                            if (p - self.drag_origin_px).length() > 14.0
                                && !self.cam_locked
                                && self.visual_mode != VisualMode::LichessFlat
                            {
                                self.orbit_dragging = true;
                                self.cam_yaw -= d.x * 0.0055;
                                self.cam_pitch = (self.cam_pitch + d.y * 0.0048).clamp(0.24, 1.48);
                            }
                        }
                        self.last_touch_pos = Some(p);
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled => {
                        if !self.orbit_dragging {
                            if let Some((_, Some(sq))) = self.raycast_board(p) {
                                self.handle_square_tap(sq);
                            }
                        }
                        self.orbit_dragging = false;
                        self.last_touch_pos = None;
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && !consumed => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    match code {
                        KeyCode::KeyY => {
                            self.move_style = self.move_style.next();
                            self.show_toast(format!("Move Style: {}", self.move_style.label()));
                        }
                        KeyCode::KeyC => self.apply_cam_preset(self.cam_preset_idx + 1),
                        KeyCode::KeyF => {
                            self.orientation = self.orientation.opp();
                            self.apply_cam_preset(self.cam_preset_idx);
                        }
                        KeyCode::KeyT => {
                            self.theme_idx = (self.theme_idx + 1) % THEMES.len();
                            self.show_toast(format!("Theme: {}", THEMES[self.theme_idx].name));
                        }
                        KeyCode::KeyH => self.trigger_ai_search(true),
                        KeyCode::KeyR => self.apply_cam_preset(0),
                        KeyCode::KeyL => self.cam_locked = !self.cam_locked,
                        KeyCode::KeyM => self.sound.muted = !self.sound.muted,
                        KeyCode::Tab => self.show_ledger = !self.show_ledger,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}
