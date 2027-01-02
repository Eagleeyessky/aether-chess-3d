use std::collections::HashMap;
use std::f32::consts::PI;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowAttributes, WindowId};

use crate::audio::{SoundCue, SoundEngine};
use crate::board2d::{
    render_lichess_board_2d, Anim2D, Arrow2D, Board2DAction, Board2DState, LichessPieceAtlas,
    LICHESS_PALETTES,
};
use crate::chess_core::{
    ai_level_info, analyze_full_game, detect_opening_name, format_pgn_full, lookup_opening_book,
    make_sq, parse_pgn_full, sq_file, sq_name, sq_rank, Board, ChessMove, Color, GameReviewReport,
    GameStatus, MoveClass, MoveReview, PieceKind, SearchContext, BUILTIN_PUZZLES, CINEMA_GAMES,
};
use crate::geometry::InstanceRaw;
use crate::lichess::{
    BookMove, BroadcastGame, BroadcastTourney, FollowedPlayer, IncomingChallenge,
    LichessArchivedGame, LichessClient, LichessEvent, OngoingGame, OnlineChatMsg,
};
use crate::pixel_art::{
    ov_capture_swords_uv, ov_check_sigil_uv, ov_last_move_uv, ov_legal_gem_uv,
    ov_selection_rune_uv, ov_slash_burst_uv, ov_torch_glow_uv, prop_arch_gate_b_uv,
    prop_arch_gate_w_uv, prop_banner_b_uv, prop_banner_w_uv, prop_bird_uv,
    prop_boulder_flowers_uv, prop_butterfly_uv, prop_campfire_uv, prop_castle_b_uv,
    prop_castle_w_uv, prop_cottage_b_uv, prop_cottage_w_uv, prop_crystal_shrine_uv, prop_flame_uv,
    prop_galley_b_uv, prop_galley_w_uv, prop_lantern_post_uv, prop_oak_uv, prop_palisade_uv,
    prop_pine_uv, prop_runestone_uv, prop_shadow_uv, prop_statue_b_uv, prop_statue_w_uv,
    prop_stone_well_uv, prop_tent_b_uv, prop_tent_w_uv, prop_trebuchet_uv, prop_watchtower_b_uv,
    prop_watchtower_w_uv, prop_weapon_rack_uv, prop_windmill_uv, warrior_uv,
};
use crate::renderer::{
    CameraUniform, FrameDrawLists, GlassPanelInstance, GpuRenderer, SpriteInstance,
};
use crate::storage::{
    self, format_utc_timestamp, unix_timestamp_secs, ActiveGameSnapshot, ArchivedGame,
    SavedSettings,
};
use crate::uci::UciEngine;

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

    pub fn short(self) -> &'static str {
        match self {
            MoveStyle::March => "March",
            MoveStyle::StepByStep => "1-Sq",
            MoveStyle::HeroicVault => "Vault",
            MoveStyle::RoyalGlide => "Glide",
            MoveStyle::ArcaneBlink => "Blink",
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
    LichessOnline,
    LichessTv,
    Puzzle,
    Cinema,
    Sandbox,
    Vision,
}

impl GameMode {
    pub fn label(self) -> &'static str {
        match self {
            GameMode::VsAi => "Play vs AI",
            GameMode::Local2P => "Local 2P",
            GameMode::LichessOnline => "Lichess Live",
            GameMode::LichessTv => "Lichess TV",
            GameMode::Puzzle => "Puzzles",
            GameMode::Cinema => "Cinema",
            GameMode::Sandbox => "Sandbox",
            GameMode::Vision => "Vision Blitz",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LedgerTab {
    Moves,
    Engine,
    Book,
    Tools,
    Overlays,
    Chat,
    Archive,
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
        sky_top: [0.11, 0.28, 0.58, 1.0],
        sky_mid: [0.84, 0.75, 0.62, 1.0],
        fog: [0.52, 0.56, 0.64, 0.0046],
        light_tint: [1.00, 0.98, 0.94],
        dark_tint: [0.95, 1.00, 1.04],
    },
    ThemeSpec {
        name: "Songs of Conquest",
        sky_top: [0.08, 0.28, 0.34, 1.0],
        sky_mid: [0.68, 0.76, 0.58, 1.0],
        fog: [0.34, 0.50, 0.44, 0.0052],
        light_tint: [0.98, 0.94, 0.82],
        dark_tint: [0.68, 0.98, 0.84],
    },
    ThemeSpec {
        name: "Cyber Holodeck",
        sky_top: [0.04, 0.13, 0.30, 1.0],
        sky_mid: [0.18, 0.52, 0.72, 1.0],
        fog: [0.09, 0.28, 0.44, 0.0076],
        light_tint: [0.90, 0.98, 1.05],
        dark_tint: [0.60, 0.86, 1.12],
    },
    ThemeSpec {
        name: "Arcane Sanctum",
        sky_top: [0.19, 0.10, 0.28, 1.0],
        sky_mid: [0.78, 0.44, 0.38, 1.0],
        fog: [0.42, 0.25, 0.34, 0.0078],
        light_tint: [0.98, 0.90, 0.84],
        dark_tint: [1.14, 0.74, 0.88],
    },
    ThemeSpec {
        name: "Grandmaster Walnut",
        sky_top: [0.22, 0.18, 0.14, 1.0],
        sky_mid: [0.78, 0.62, 0.44, 1.0],
        fog: [0.48, 0.38, 0.28, 0.0074],
        light_tint: [1.04, 0.95, 0.78],
        dark_tint: [1.34, 0.88, 0.56],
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
    CamPreset { name: "Classic", dist: 14.4, elev_deg: 43.0, az_off: 0.0, fov_deg: 43.0, auto_orbit: false },
    CamPreset { name: "Grandmaster", dist: 13.0, elev_deg: 58.0, az_off: 0.0, fov_deg: 39.0, auto_orbit: false },
    CamPreset { name: "Lichess Tilt", dist: 12.4, elev_deg: 72.0, az_off: 0.0, fov_deg: 36.0, auto_orbit: false },
    CamPreset { name: "Tactical Top", dist: 12.0, elev_deg: 84.0, az_off: 0.0, fov_deg: 35.0, auto_orbit: false },
    CamPreset { name: "Cinematic", dist: 13.4, elev_deg: 27.0, az_off: 0.42, fov_deg: 46.0, auto_orbit: false },
    CamPreset { name: "Orbit", dist: 16.0, elev_deg: 36.0, az_off: 0.0, fov_deg: 44.0, auto_orbit: true },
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
    captured_sq: u8,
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

struct SlashBurstVfx {
    pos: Vec3,
    elapsed: f32,
    duration: f32,
}

struct AiReply {
    mv: Option<ChessMove>,
    eval_cp: i32,
    is_hint: bool,
    is_multi_pv: bool,
    multi_pv: Vec<(ChessMove, i32, String)>,
}

enum ReviewMsg {
    Progress(usize, usize),
    Done(GameReviewReport),
}

fn move_class_color(c: MoveClass) -> egui::Color32 {
    match c {
        MoveClass::Brilliant => egui::Color32::from_rgb(38, 228, 218),
        MoveClass::Great => egui::Color32::from_rgb(104, 182, 255),
        MoveClass::Best => egui::Color32::from_rgb(110, 242, 160),
        MoveClass::Good => egui::Color32::from_rgb(168, 226, 182),
        MoveClass::Book => egui::Color32::from_rgb(224, 190, 134),
        MoveClass::Inaccuracy => egui::Color32::from_rgb(252, 214, 98),
        MoveClass::Mistake => egui::Color32::from_rgb(255, 148, 72),
        MoveClass::Blunder => egui::Color32::from_rgb(255, 82, 96),
    }
}

fn fmt_cp_eval(cp: i32) -> String {
    if cp.abs() > 90_000 {
        if cp > 0 { "+M".to_string() } else { "-M".to_string() }
    } else if cp >= 0 {
        format!("+{:.2}", cp as f32 / 100.0)
    } else {
        format!("{:.2}", cp as f32 / 100.0)
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConfirmAction {
    Resign,
    Abort,
    NewGame,
    SignOut,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PromptTarget {
    LichessToken,
    FriendName,
    ChatMsg,
    Fen,
    Pgn,
}

pub struct ChivalryApp {
    window: Option<Arc<Window>>,
    renderer: Option<GpuRenderer>,
    egui_ctx: egui::Context,
    egui_state: Option<egui_winit::State>,
    lichess_atlas: Option<LichessPieceAtlas>,

    // Game & Chess State
    board: Board,
    // Each entry: (board_before_move, san, mv, board_after_move)
    history: Vec<(Board, String, ChessMove, Board)>,
    // None = live latest position; Some(idx) = reviewing history[idx].0 (or 0 = initial)
    review_ply: Option<usize>,
    redo_stack: Vec<(Board, String, ChessMove, Board)>,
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
    resigned_winner: Option<Color>,
    drawn_by_agreement: bool,

    // Puzzle state
    puzzle_idx: usize,
    puzzle_title: String,
    puzzle_rating: i32,
    puzzle_sol: Vec<String>,
    puzzle_step: usize,
    puzzle_streak: u32,
    puzzle_best_streak: u32,
    puzzle_revealed: bool,

    // Cinema Classics state
    cinema_idx: usize,
    cinema_step: usize,
    cinema_playing: bool,
    cinema_speed: f32,
    cinema_timer: f32,

    // Lichess TV channel
    tv_channel: String,

    // Clocks & Names
    white_name: String,
    black_name: String,
    white_elo: i32,
    black_elo: i32,
    clock_base_sec: f32,
    clock_inc_sec: f32,
    white_time: f32,
    black_time: f32,

    // Visual & Camera State
    visual_mode: VisualMode,
    move_style: MoveStyle,
    theme_idx: usize,
    lichess_palette_idx: usize,
    graphics_quality: u8, // 0 = 120Hz Esports, 1 = Balanced, 2 = Ultra Crisp
    weather_mode: u8,     // 0 = Dynamic Battle, 1 = Sunlit Clear, 2 = Overcast Mist, 3 = Siege Rain, 4 = Thunderstorm, 5 = Highland Snow
    weather_rain: f32,
    weather_snow: f32,
    weather_mist: f32,
    weather_wind: f32,
    weather_flash: f32,
    weather_lightning_cd: f32,
    weather_thunder_delay: f32,
    weather_bed_timer: f32,
    cam_preset_idx: usize,
    orientation: Color,
    cam_dist: f32,
    cam_yaw: f32,
    cam_pitch: f32,
    cam_fov: f32,
    cam_locked: bool,
    board2d_zoom: f32,
    hd2d_pixel_scale: f32,

    // Tactical Overlays & 2D Arrows
    show_heatmap: bool,
    show_threats: bool,
    show_coords_3d: bool,
    tactical_clarity_3d: bool,
    show_pv_arrows: bool,
    arrows: Vec<Arrow2D>,
    right_drag_from_2d: Option<u8>,
    arrow_draw_mode_2d: bool,
    arrow_color_idx_2d: usize,

    // Pro Engine Analysis, Opening Book, Premove & Move Confirmation
    eval_history: Vec<i32>,
    multi_pv: Vec<(ChessMove, i32, String)>,
    opening_name: String,
    book_moves: Vec<BookMove>,
    book_masters: bool,
    premove: Option<(u8, u8)>,
    confirm_moves: bool,
    pending_confirm: Option<ChessMove>,
    lichess_ai_level: u8,

    // Coordinate Vision Blitz 30s
    vision_active: bool,
    vision_target: u8,
    vision_timer: f32,
    vision_score: u32,
    vision_best: u32,
    vision_seed: u64,

    // Cinematic Callout Banner
    callout_text: String,
    callout_timer: f32,
    callout_color: egui::Color32,

    // Pointer / Multi-Touch Pinch-Zoom / Drag state
    cursor_pos: Vec2,
    left_down: bool,
    right_down: bool,
    orbit_dragging: bool,
    drag_origin_px: Vec2,
    dragging_sq: Option<u8>,
    drag_world_pos: Vec3,
    drag_started_on_selected: bool,
    active_touches: HashMap<u64, Vec2>,
    pinch_prev_dist: Option<f32>,
    primary_touch_id: Option<u64>,

    // Animations & VFX
    tile_y_off: [f32; 64],
    tile_y_vel: [f32; 64],
    move_anims: Vec<ActiveMoveAnim>,
    knockbacks: Vec<KnockbackAnim>,
    shockwaves: Vec<ShockwaveVfx>,
    sparks: Vec<SparkVfx>,
    slash_bursts: Vec<SlashBurstVfx>,
    shadow_dirty: bool,
    shake_amp: f32,

    // UI toggles & inputs
    zen_mode: bool,
    deck_collapsed: bool,
    show_dock_extra: bool,
    show_ledger: bool,
    ledger_tab: LedgerTab,
    show_settings: bool,
    settings_tab: u8, // 0 = Display, 1 = Gameplay, 2 = Audio & Keys
    show_lobby: bool,
    show_mode_menu: bool,
    show_cmd_palette: bool,
    cmd_query: String,
    show_accuracy: bool,
    show_mobile_actions: bool,
    confirm_action: Option<ConfirmAction>,
    active_prompt_target: Option<PromptTarget>,
    ime_shown: bool,
    last_back_press: Option<Instant>,
    san_input: String,
    focus_san_next: bool,
    toast_msg: String,
    toast_timer: f32,
    lichess_token_input: String,
    fen_input: String,
    pgn_input: String,

    // Live Lichess Board API Online Play State!
    online_game_id: Option<String>,
    online_initial_fen: String,
    online_status: String,
    online_winner: Option<Color>,
    online_rated: bool,
    online_speed: String,
    online_clock_base_sec: f32,
    online_clock_inc_sec: f32,
    online_wdraw: bool,
    online_bdraw: bool,
    online_wtakeback: bool,
    online_btakeback: bool,
    online_opponent_gone: bool,
    online_claim_win_secs: Option<u32>,
    online_claim_accum: f32,
    online_opponent_username: String,
    online_stream_status: String,
    online_seeking: bool,
    online_seek_status: String,
    online_seek_rated: bool,
    online_seek_mins: u32,
    online_seek_inc: u32,
    online_seek_color: String,
    online_challenge_mins: u32,
    online_challenge_inc: u32,
    online_friend_input: String,
    online_ongoing: Vec<OngoingGame>,
    online_challenges: Vec<IncomingChallenge>,
    online_chat: Vec<OnlineChatMsg>,
    online_chat_input: String,
    tv_clock_base: f32,
    broadcasts: Vec<BroadcastTourney>,
    broadcast_round_name: String,
    broadcast_games: Vec<BroadcastGame>,
    followed_players: Vec<FollowedPlayer>,
    lichess_user_archive: Vec<LichessArchivedGame>,
    cloud_eval: Option<(String, u8, u64, Vec<(i32, String)>)>,
    initial_board_fen: Option<String>,

    // Async AI & Lichess & Audio
    search_ctx: Arc<Mutex<SearchContext>>,
    use_uci_engine: bool,
    uci_engine_path: String,
    uci_engine_name: String,
    uci_engine: Arc<Mutex<Option<UciEngine>>>,
    retry_mistake: Option<(usize, Board, ChessMove, String)>,
    ai_tx: Sender<AiReply>,
    ai_rx: Receiver<AiReply>,
    ai_thinking: bool,
    review_tx: Sender<ReviewMsg>,
    review_rx: Receiver<ReviewMsg>,
    review_running: bool,
    review_progress: (usize, usize),
    game_review: Option<GameReviewReport>,
    lichess: LichessClient,
    sound: SoundEngine,

    // Persistent Storage & Local Game Archive (v7.2)
    data_dir: PathBuf,
    last_saved_settings: SavedSettings,
    save_check_timer: f32,
    archived_games: Vec<ArchivedGame>,
    archived_current_game: bool,

    // Timing & FPS
    start_time: Instant,
    last_frame: Instant,
    next_idle_redraw: Instant,
    redraw_pending_2d: bool,
    fps_accum: f32,
    fps_frames: u32,
    current_fps: u32,
}

fn apply_dark_glass_theme(egui_ctx: &egui::Context) {
    // Modern 2026 Spatial Frosted Glass UI Theme — locked permanently to Dark Mode for both Dark & Light OS themes!
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = egui::Color32::TRANSPARENT;
    visuals.panel_fill = egui::Color32::TRANSPARENT;
    visuals.extreme_bg_color = egui::Color32::from_rgba_unmultiplied(16, 20, 30, 240);
    visuals.faint_bg_color = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 14);
    visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 22);
    visuals.widgets.noninteractive.fg_stroke =
        egui::Stroke::new(1.2, egui::Color32::from_rgb(244, 246, 252));
    visuals.widgets.noninteractive.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 34));
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 22);
    visuals.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
    visuals.widgets.inactive.fg_stroke =
        egui::Stroke::new(1.4, egui::Color32::from_rgb(236, 240, 250));
    visuals.widgets.inactive.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 36));
    visuals.widgets.inactive.rounding = egui::Rounding::same(99.0);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 36);
    visuals.widgets.hovered.weak_bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 26);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.5, egui::Color32::WHITE);
    visuals.widgets.hovered.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(248, 212, 118, 120));
    visuals.widgets.hovered.rounding = egui::Rounding::same(99.0);
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(246, 208, 108);
    visuals.widgets.active.fg_stroke =
        egui::Stroke::new(1.5, egui::Color32::from_rgb(16, 14, 8));
    visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
    visuals.widgets.active.rounding = egui::Rounding::same(99.0);
    visuals.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(246, 208, 108, 232);
    visuals.selection.stroke = egui::Stroke::new(1.5, egui::Color32::from_rgb(16, 14, 8));
    visuals.slider_trailing_fill = true;
    egui_ctx.options_mut(|o| o.theme_preference = egui::ThemePreference::Dark);
    egui_ctx.set_visuals_of(egui::Theme::Dark, visuals.clone());
    egui_ctx.set_visuals_of(egui::Theme::Light, visuals);
}

/// Sleek 2026 Spatial Glass grouped settings card with strict width clamping so it NEVER overflows mobile screens.
fn ui_settings_card(ui: &mut egui::Ui, max_w: f32, caption: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(egui::Color32::from_rgba_unmultiplied(24, 29, 42, 188))
        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 24)))
        .rounding(egui::Rounding::same(14.0))
        .inner_margin(egui::Margin::symmetric(10.0, 9.0))
        .show(ui, |ui| {
            let inner_w = (max_w - 22.0).max(180.0);
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.label(
                egui::RichText::new(caption)
                    .size(10.2)
                    .strong()
                    .color(egui::Color32::from_rgb(156, 170, 196)),
            );
            ui.add_space(6.0);
            add_contents(ui);
        });
    ui.add_space(8.0);
}

/// Modern iOS / VisionOS-style animated pill toggle switch with primary label + muted subtitle.
fn ui_modern_toggle(ui: &mut egui::Ui, value: &mut bool, title: &str, subtitle: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width((ui.available_width() - 52.0).max(120.0));
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(
                egui::RichText::new(title)
                    .size(13.0)
                    .strong()
                    .color(egui::Color32::from_rgb(242, 246, 252)),
            );
            ui.label(
                egui::RichText::new(subtitle)
                    .size(10.8)
                    .color(egui::Color32::from_rgb(152, 165, 190)),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let desired = egui::vec2(42.0, 24.0);
            let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
            if resp.clicked() {
                *value = !*value;
                changed = true;
            }
            let anim_t = ui.ctx().animate_bool_with_time(resp.id, *value, 0.14);
            let track_off = egui::Color32::from_rgba_unmultiplied(64, 72, 92, 210);
            let track_on = egui::Color32::from_rgb(244, 202, 98);
            let r_c = track_off.r() as f32 + (track_on.r() as f32 - track_off.r() as f32) * anim_t;
            let g_c = track_off.g() as f32 + (track_on.g() as f32 - track_off.g() as f32) * anim_t;
            let b_c = track_off.b() as f32 + (track_on.b() as f32 - track_off.b() as f32) * anim_t;
            let track_col = egui::Color32::from_rgb(r_c as u8, g_c as u8, b_c as u8);
            let p = ui.painter();
            let rad = rect.height() * 0.5;
            p.rect_filled(rect, egui::Rounding::same(rad), track_col);
            p.rect_stroke(
                rect,
                egui::Rounding::same(rad),
                egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, if *value { 64 } else { 28 })),
            );
            let knob_x = egui::lerp((rect.left() + rad)..=(rect.right() - rad), anim_t);
            let knob_c = egui::pos2(knob_x, rect.center().y);
            p.circle_filled(knob_c + egui::vec2(0.0, 1.0), rad - 3.0, egui::Color32::from_rgba_unmultiplied(0, 0, 0, 72));
            p.circle_filled(knob_c, rad - 3.2, egui::Color32::from_rgb(252, 252, 255));
        });
    });
    changed
}

/// Tactile dual-tone color-swatch pill chip constrained cleanly to its column width (NEVER overflows horizontally!).
fn ui_theme_chip(ui: &mut egui::Ui, selected: bool, label: &str, c_a: egui::Color32, c_b: egui::Color32) -> bool {
    let w = ui.available_width().max(80.0);
    let desired = egui::vec2(w, 28.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    let fill = if selected {
        egui::Color32::from_rgba_unmultiplied(246, 208, 108, 42)
    } else if resp.hovered() {
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 24)
    } else {
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 13)
    };
    let stroke = if selected {
        egui::Stroke::new(1.4, egui::Color32::from_rgb(248, 212, 114))
    } else {
        egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 24))
    };
    let text_col = if selected {
        egui::Color32::from_rgb(255, 232, 158)
    } else {
        egui::Color32::from_rgb(228, 234, 246)
    };
    let p = ui.painter();
    p.rect_filled(rect, egui::Rounding::same(10.0), fill);
    p.rect_stroke(rect, egui::Rounding::same(10.0), stroke);
    let dot_c = egui::pos2(rect.left() + 14.0, rect.center().y);
    p.circle_filled(dot_c, 6.2, c_a);
    p.circle_filled(dot_c + egui::vec2(1.8, 1.8), 3.1, c_b);
    p.circle_stroke(dot_c, 6.2, egui::Stroke::new(0.8, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 84)));
    let galley = p.layout_no_wrap(label.to_string(), egui::FontId::proportional(11.4), text_col);
    let text_pos = egui::pos2(rect.left() + 26.0, rect.center().y - galley.size().y * 0.5);
    p.with_clip_rect(rect.shrink2(egui::vec2(4.0, 2.0))).galley(text_pos, galley, text_col);
    resp.clicked()
}

/// Crisp modern selectable option pill filling its grid column cleanly.
fn ui_option_pill(ui: &mut egui::Ui, selected: bool, label: &str) -> bool {
    let w = ui.available_width().max(72.0);
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .size(11.6)
            .strong()
            .color(if selected {
                egui::Color32::from_rgb(18, 15, 8)
            } else {
                egui::Color32::from_rgb(228, 234, 246)
            }),
    )
    .min_size(egui::vec2(w, 27.0))
    .fill(if selected {
        egui::Color32::from_rgb(246, 208, 108)
    } else {
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 15)
    })
    .stroke(if selected {
        egui::Stroke::NONE
    } else {
        egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 24))
    })
    .rounding(egui::Rounding::same(10.0));
    ui.add(btn).clicked()
}

impl ChivalryApp {
    pub fn new(data_dir: PathBuf) -> Self {
        let (ai_tx, ai_rx) = mpsc::channel();
        let (review_tx, review_rx) = mpsc::channel();
        let egui_ctx = egui::Context::default();
        apply_dark_glass_theme(&egui_ctx);

        let mut style = (*egui_ctx.style()).clone();
        style.spacing.button_padding = egui::vec2(11.0, 6.0);
        style.spacing.item_spacing = egui::vec2(6.0, 6.0);
        style.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::new(13.5, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::new(13.5, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
        );
        egui_ctx.set_style(style);

        let saved = storage::load_settings(&data_dir);
        let archived_games = storage::load_archive(&data_dir);

        let visual_mode = match saved.visual_mode {
            1 => VisualMode::Hd2D,
            2 => VisualMode::LichessFlat,
            _ => VisualMode::Mode3D,
        };
        let move_style = match saved.move_style {
            1 => MoveStyle::StepByStep,
            2 => MoveStyle::HeroicVault,
            3 => MoveStyle::RoyalGlide,
            4 => MoveStyle::ArcaneBlink,
            _ => MoveStyle::March,
        };
        let theme_idx = saved.theme_idx % THEMES.len();
        let lichess_palette_idx = saved.lichess_palette_idx % LICHESS_PALETTES.len();
        let graphics_quality = saved.graphics_quality.min(2);
        let weather_mode = saved.weather_mode.min(5);
        let ai_depth = saved.ai_depth.clamp(1, 6);
        let hd2d_pixel_scale = saved.hd2d_pixel_scale.clamp(2.0, 5.5);
        let board2d_zoom = saved.board2d_zoom.clamp(0.58, 1.32);
        let clock_base_sec = saved.clock_base_sec.max(0.0);
        let clock_inc_sec = saved.clock_inc_sec.max(0.0);
        let seek_color = if matches!(saved.online_seek_color.as_str(), "random" | "white" | "black") {
            saved.online_seek_color.clone()
        } else {
            "random".to_string()
        };

        let mut lichess = LichessClient::new();
        let has_saved_token = !saved.lichess_token.trim().is_empty();
        if has_saved_token {
            lichess.verify_token(saved.lichess_token.clone());
        }
        let mut sound = SoundEngine::new();
        sound.set_muted(saved.muted);
        sound.volume = saved.volume.clamp(0.0, 1.0);
        sound.haptics_enabled = saved.haptics_enabled;
        sound.weather_audio_enabled = saved.weather_audio;

        let startup_toast = if has_saved_token {
            format!(
                "ChivalryChess v9.0 — Reconnecting Lichess ({} Archived Games)",
                archived_games.len()
            )
        } else if !archived_games.is_empty() {
            format!(
                "ChivalryChess v9.0 — Persistent Engine, Opening Book, UCI Stockfish & Android 15 ({} Archived)",
                archived_games.len()
            )
        } else {
            "ChivalryChess v9.0 — Persistent Engine, Opening Book, UCI Stockfish & Android 15".to_string()
        };

        let now = Instant::now();
        let start_board = Board::starting();
        let start_fen = start_board.to_fen();

        let mut app = Self {
            window: None,
            renderer: None,
            egui_ctx,
            egui_state: None,
            lichess_atlas: None,
            board: start_board,
            history: Vec::new(),
            review_ply: None,
            redo_stack: Vec::new(),
            captured_by_white: Vec::new(),
            captured_by_black: Vec::new(),
            game_mode: GameMode::VsAi,
            player_color: Color::White,
            ai_depth,
            eval_cp: 0,
            hint_move: None,
            last_move: None,
            selected_sq: None,
            legal_for_selected: Vec::new(),
            pending_promo: None,
            resigned_winner: None,
            drawn_by_agreement: false,
            puzzle_idx: 0,
            puzzle_title: String::new(),
            puzzle_rating: 1400,
            puzzle_sol: Vec::new(),
            puzzle_step: 0,
            puzzle_streak: saved.puzzle_streak,
            puzzle_best_streak: saved.puzzle_best_streak.max(saved.puzzle_streak),
            puzzle_revealed: false,
            cinema_idx: 0,
            cinema_step: 0,
            cinema_playing: false,
            cinema_speed: 1.0,
            cinema_timer: 0.0,
            tv_channel: "top".to_string(),
            white_name: "Agatha Vanguard".to_string(),
            black_name: "Mason Warlord AI".to_string(),
            white_elo: 1850,
            black_elo: ai_level_info(ai_depth).1,
            clock_base_sec,
            clock_inc_sec,
            white_time: clock_base_sec,
            black_time: clock_base_sec,
            visual_mode,
            move_style,
            theme_idx,
            lichess_palette_idx,
            graphics_quality,
            weather_mode,
            weather_rain: 0.0,
            weather_snow: 0.0,
            weather_mist: 0.0,
            weather_wind: 0.95,
            weather_flash: 0.0,
            weather_lightning_cd: 6.5,
            weather_thunder_delay: 0.0,
            weather_bed_timer: 0.4,
            cam_preset_idx: 0,
            orientation: Color::White,
            cam_dist: CAM_PRESETS[0].dist,
            cam_yaw: 0.0,
            cam_pitch: CAM_PRESETS[0].elev_deg.to_radians(),
            cam_fov: CAM_PRESETS[0].fov_deg,
            cam_locked: false,
            board2d_zoom,
            hd2d_pixel_scale,
            show_heatmap: false,
            show_threats: false,
            show_coords_3d: saved.show_coords_3d,
            tactical_clarity_3d: saved.tactical_clarity_3d,
            show_pv_arrows: saved.show_pv_arrows,
            arrows: Vec::new(),
            right_drag_from_2d: None,
            arrow_draw_mode_2d: false,
            arrow_color_idx_2d: 0,
            eval_history: vec![0],
            multi_pv: Vec::new(),
            opening_name: "Starting Position".to_string(),
            book_moves: Vec::new(),
            book_masters: true,
            premove: None,
            confirm_moves: saved.confirm_moves,
            pending_confirm: None,
            lichess_ai_level: 4,
            vision_active: false,
            vision_target: make_sq(4, 3),
            vision_timer: 30.0,
            vision_score: 0,
            vision_best: saved.vision_best,
            vision_seed: 0x9E37_79B9_7F4A_7C15,
            callout_text: String::new(),
            callout_timer: 0.0,
            callout_color: egui::Color32::from_rgb(255, 224, 124),
            cursor_pos: Vec2::ZERO,
            left_down: false,
            right_down: false,
            orbit_dragging: false,
            drag_origin_px: Vec2::ZERO,
            dragging_sq: None,
            drag_world_pos: Vec3::ZERO,
            drag_started_on_selected: false,
            active_touches: HashMap::new(),
            pinch_prev_dist: None,
            primary_touch_id: None,
            tile_y_off: [0.0; 64],
            tile_y_vel: [0.0; 64],
            move_anims: Vec::new(),
            knockbacks: Vec::new(),
            shockwaves: Vec::new(),
            sparks: Vec::new(),
            slash_bursts: Vec::new(),
            shadow_dirty: true,
            shake_amp: 0.0,
            zen_mode: false,
            deck_collapsed: false,
            show_dock_extra: false,
            show_ledger: false,
            ledger_tab: LedgerTab::Moves,
            show_settings: false,
            settings_tab: 0,
            show_lobby: false,
            show_mode_menu: false,
            show_cmd_palette: false,
            cmd_query: String::new(),
            show_accuracy: false,
            show_mobile_actions: false,
            confirm_action: None,
            active_prompt_target: None,
            ime_shown: false,
            last_back_press: None,
            san_input: String::new(),
            focus_san_next: false,
            toast_msg: startup_toast,
            toast_timer: 3.4,
            lichess_token_input: saved.lichess_token.clone(),
            fen_input: start_fen,
            pgn_input: String::new(),
            online_game_id: None,
            online_initial_fen: "startpos".to_string(),
            online_status: String::new(),
            online_winner: None,
            online_rated: false,
            online_speed: "rapid".to_string(),
            online_clock_base_sec: 0.0,
            online_clock_inc_sec: 0.0,
            online_wdraw: false,
            online_bdraw: false,
            online_wtakeback: false,
            online_btakeback: false,
            online_opponent_gone: false,
            online_claim_win_secs: None,
            online_claim_accum: 0.0,
            online_opponent_username: String::new(),
            online_stream_status: String::new(),
            online_seeking: false,
            online_seek_status: String::new(),
            online_seek_rated: saved.online_seek_rated,
            online_seek_mins: saved.online_seek_mins.max(5),
            online_seek_inc: saved.online_seek_inc,
            online_seek_color: seek_color,
            online_challenge_mins: 5,
            online_challenge_inc: 3,
            online_friend_input: String::new(),
            online_ongoing: Vec::new(),
            online_challenges: Vec::new(),
            online_chat: Vec::new(),
            online_chat_input: String::new(),
            tv_clock_base: 0.0,
            broadcasts: Vec::new(),
            broadcast_round_name: String::new(),
            broadcast_games: Vec::new(),
            followed_players: Vec::new(),
            lichess_user_archive: Vec::new(),
            cloud_eval: None,
            initial_board_fen: None,
            search_ctx: Arc::new(Mutex::new(SearchContext::new())),
            use_uci_engine: saved.use_uci_engine,
            uci_engine_path: saved.uci_engine_path.clone(),
            uci_engine_name: String::new(),
            uci_engine: Arc::new(Mutex::new(None)),
            retry_mistake: None,
            ai_tx,
            ai_rx,
            ai_thinking: false,
            review_tx,
            review_rx,
            review_running: false,
            review_progress: (0, 0),
            game_review: None,
            lichess,
            sound,
            data_dir,
            last_saved_settings: saved,
            save_check_timer: 0.0,
            archived_games,
            archived_current_game: false,
            start_time: now,
            last_frame: now,
            next_idle_redraw: now,
            redraw_pending_2d: true,
            fps_accum: 0.0,
            fps_frames: 0,
            current_fps: 120,
        };
        if app.visual_mode == VisualMode::Hd2D {
            app.cam_dist = 15.6;
            app.cam_pitch = 56.0f32.to_radians();
            app.cam_fov = 38.0;
        }
        if let Some(snap) = storage::load_active_game(&app.data_dir) {
            if !snap.uci_moves.is_empty() {
                app.restore_active_game_snapshot(snap);
            }
        }
        app.last_saved_settings = app.capture_settings();
        app
    }

    #[cfg(target_os = "android")]
    pub fn attach_android_haptics(
        &mut self,
        vm_ptr: *mut std::ffi::c_void,
        activity_ptr: *mut std::ffi::c_void,
    ) {
        self.sound.attach_android_haptics(vm_ptr, activity_ptr);
    }

    fn capture_settings(&self) -> SavedSettings {
        SavedSettings {
            visual_mode: match self.visual_mode {
                VisualMode::Mode3D => 0,
                VisualMode::Hd2D => 1,
                VisualMode::LichessFlat => 2,
            },
            move_style: match self.move_style {
                MoveStyle::March => 0,
                MoveStyle::StepByStep => 1,
                MoveStyle::HeroicVault => 2,
                MoveStyle::RoyalGlide => 3,
                MoveStyle::ArcaneBlink => 4,
            },
            theme_idx: self.theme_idx,
            lichess_palette_idx: self.lichess_palette_idx,
            graphics_quality: self.graphics_quality,
            weather_mode: self.weather_mode,
            weather_audio: self.sound.weather_audio_enabled,
            ai_depth: self.ai_depth,
            use_uci_engine: self.use_uci_engine,
            uci_engine_path: self.uci_engine_path.clone(),
            hd2d_pixel_scale: self.hd2d_pixel_scale,
            board2d_zoom: self.board2d_zoom,
            confirm_moves: self.confirm_moves,
            show_coords_3d: self.show_coords_3d,
            tactical_clarity_3d: self.tactical_clarity_3d,
            show_pv_arrows: self.show_pv_arrows,
            muted: self.sound.muted,
            volume: self.sound.volume,
            haptics_enabled: self.sound.haptics_enabled,
            clock_base_sec: self.clock_base_sec,
            clock_inc_sec: self.clock_inc_sec,
            online_seek_rated: self.online_seek_rated,
            online_seek_mins: self.online_seek_mins,
            online_seek_inc: self.online_seek_inc,
            online_seek_color: self.online_seek_color.clone(),
            lichess_token: self.lichess.token.clone(),
            puzzle_streak: self.puzzle_streak,
            puzzle_best_streak: self.puzzle_best_streak,
            vision_best: self.vision_best,
        }
    }

    fn flush_settings_if_dirty(&mut self, force: bool) {
        let cur = self.capture_settings();
        if force || cur != self.last_saved_settings {
            storage::save_settings(&self.data_dir, &cur);
            self.last_saved_settings = cur;
        }
    }

    fn infer_game_result(&self) -> String {
        if let Some(w) = self.resigned_winner.or(self.online_winner) {
            return if w == Color::White { "1-0" } else { "0-1" }.to_string();
        }
        if self.drawn_by_agreement {
            return "1/2-1/2".to_string();
        }
        if self.game_mode == GameMode::LichessOnline
            && matches!(self.online_status.as_str(), "draw" | "stalemate")
        {
            return "1/2-1/2".to_string();
        }
        if self.is_threefold_repetition() {
            return "1/2-1/2".to_string();
        }
        match self.board.status() {
            GameStatus::Checkmate(Color::White) => "1-0".to_string(),
            GameStatus::Checkmate(Color::Black) => "0-1".to_string(),
            GameStatus::Stalemate
            | GameStatus::DrawFiftyMove
            | GameStatus::DrawInsufficient
            | GameStatus::DrawThreefold => "1/2-1/2".to_string(),
            GameStatus::Ongoing => {
                let eff_base = self.active_clock_base_sec();
                if eff_base > 0.0 && self.white_time <= 0.0 {
                    if self.board.has_mating_material(Color::Black) {
                        "0-1".to_string()
                    } else {
                        "1/2-1/2".to_string()
                    }
                } else if eff_base > 0.0 && self.black_time <= 0.0 {
                    if self.board.has_mating_material(Color::White) {
                        "1-0".to_string()
                    } else {
                        "1/2-1/2".to_string()
                    }
                } else {
                    "*".to_string()
                }
            }
        }
    }

    fn archive_current_game(&mut self, reason: &str) {
        let pgn = self.export_pgn();
        if pgn.is_empty() {
            return;
        }
        let ts = unix_timestamp_secs();
        let entry = ArchivedGame {
            id: ts,
            date_label: format_utc_timestamp(ts),
            mode: self.game_mode.label().to_string(),
            white: self.white_name.clone(),
            black: self.black_name.clone(),
            result: self.infer_game_result(),
            reason: reason.to_string(),
            opening: self.opening_name.clone(),
            plies: self.history.len(),
            pgn,
        };
        self.archived_games.insert(0, entry);
        if self.archived_games.len() > 100 {
            self.archived_games.truncate(100);
        }
        storage::save_archive(&self.data_dir, &self.archived_games);
        self.archived_current_game = true;
        if matches!(self.game_mode, GameMode::VsAi | GameMode::Local2P | GameMode::Sandbox) {
            storage::clear_active_game(&self.data_dir);
        }
    }

    fn active_clock_base_sec(&self) -> f32 {
        match self.game_mode {
            GameMode::LichessOnline => self.online_clock_base_sec,
            GameMode::LichessTv => self.tv_clock_base,
            _ => self.clock_base_sec,
        }
    }

    fn save_offline_snapshot(&self) {
        let mode_code = match self.game_mode {
            GameMode::VsAi => 0u8,
            GameMode::Local2P => 1u8,
            GameMode::Sandbox => 2u8,
            _ => return,
        };
        if self.game_over_status().is_some() {
            storage::clear_active_game(&self.data_dir);
            return;
        }
        if self.history.is_empty() {
            return;
        }
        let initial_fen = self
            .initial_board_fen
            .clone()
            .or_else(|| self.history.first().map(|h| h.0.to_fen()))
            .unwrap_or_else(|| Board::starting().to_fen());
        let uci_moves: Vec<String> = self.history.iter().map(|h| h.2.uci()).collect();
        let snap = ActiveGameSnapshot {
            mode: mode_code,
            player_color_white: self.player_color == Color::White,
            initial_fen,
            uci_moves,
            white_name: self.white_name.clone(),
            black_name: self.black_name.clone(),
            clock_base_sec: self.clock_base_sec,
            clock_inc_sec: self.clock_inc_sec,
            white_time: self.white_time,
            black_time: self.black_time,
            saved_at: unix_timestamp_secs(),
        };
        storage::save_active_game(&self.data_dir, &snap);
    }

    fn restore_active_game_snapshot(&mut self, snap: ActiveGameSnapshot) {
        let mode = match snap.mode {
            0 => GameMode::VsAi,
            1 => GameMode::Local2P,
            2 => GameMode::Sandbox,
            _ => return,
        };
        let mut b = Board::from_fen(&snap.initial_fen).unwrap_or_else(Board::starting);
        let mut hist = Vec::with_capacity(snap.uci_moves.len());
        let mut evals = Vec::with_capacity(snap.uci_moves.len() + 1);
        evals.push(b.evaluate_cp());
        for uci in &snap.uci_moves {
            let Some(mv) = b.parse_uci(uci) else {
                break;
            };
            let before = b.clone();
            let san = b.move_to_san(mv);
            b.make_move(mv);
            evals.push(b.evaluate_cp());
            hist.push((before, san, mv, b.clone()));
        }
        if hist.is_empty() {
            return;
        }
        self.game_mode = mode;
        self.player_color = if snap.player_color_white {
            Color::White
        } else {
            Color::Black
        };
        self.orientation = self.player_color;
        self.initial_board_fen = Some(snap.initial_fen);
        self.board = b;
        self.history = hist;
        self.eval_history = evals;
        self.eval_cp = self.board.evaluate_cp();
        self.white_name = snap.white_name;
        self.black_name = snap.black_name;
        self.clock_base_sec = snap.clock_base_sec.max(0.0);
        self.clock_inc_sec = snap.clock_inc_sec.max(0.0);
        self.white_time = snap.white_time.max(0.0);
        self.black_time = snap.black_time.max(0.0);
        self.last_move = self.history.last().map(|x| (x.2.from, x.2.to));
        self.fen_input = self.board.to_fen();
        self.recompute_captures();
        let sans: Vec<String> = self.history.iter().map(|(_, s, _, _)| s.clone()).collect();
        self.opening_name = detect_opening_name(&sans).to_string();
        self.shadow_dirty = true;
        self.apply_cam_preset(self.cam_preset_idx);
        self.show_toast(format!(
            "Resumed interrupted {} match ({} plies)!",
            mode.label(),
            self.history.len()
        ));
    }

    fn request_online_rematch(&mut self) {
        if self.game_mode == GameMode::LichessOnline && !self.online_opponent_username.is_empty() {
            let opp = self.online_opponent_username.clone();
            let opp_col = if self.player_color == Color::White {
                "black"
            } else {
                "white"
            };
            let (mins, inc) = if self.online_clock_base_sec >= 60.0 {
                (
                    ((self.online_clock_base_sec / 60.0).round() as u32).clamp(1, 180),
                    (self.online_clock_inc_sec.round() as u32).min(180),
                )
            } else {
                (self.online_challenge_mins, self.online_challenge_inc)
            };
            self.lichess
                .challenge_user(&opp, mins, inc, self.online_rated, opp_col);
            self.show_toast(format!("Rematch challenge sent to {opp} ({mins}+{inc})!"));
        } else {
            self.show_lobby = true;
        }
    }

    fn displayed_board(&self) -> &Board {
        if let Some((_, ref rboard, _, _)) = self.retry_mistake {
            return rboard;
        }
        if let Some(ply) = self.review_ply {
            if ply == 0 {
                if let Some(first) = self.history.first() {
                    return &first.0;
                }
            } else if let Some(entry) = self.history.get(ply - 1) {
                return &entry.3;
            }
        }
        &self.board
    }

    fn is_reviewing(&self) -> bool {
        self.review_ply.is_some()
    }

    fn is_online_active(&self) -> bool {
        self.game_mode == GameMode::LichessOnline
            && self.online_game_id.is_some()
            && self.online_status == "started"
    }

    fn join_online_game(&mut self, game_id: String) {
        self.lichess.stop_tv();
        self.lichess.cancel_seek();
        self.online_seeking = false;
        self.online_seek_status.clear();
        self.cinema_playing = false;
        self.game_mode = GameMode::LichessOnline;
        self.online_game_id = Some(game_id.clone());
        self.online_initial_fen = "startpos".to_string();
        self.online_status = "started".to_string();
        self.online_winner = None;
        self.online_clock_base_sec = 0.0;
        self.online_clock_inc_sec = 0.0;
        self.online_wdraw = false;
        self.online_bdraw = false;
        self.online_wtakeback = false;
        self.online_btakeback = false;
        self.online_opponent_gone = false;
        self.online_claim_win_secs = None;
        self.online_claim_accum = 0.0;
        self.online_opponent_username.clear();
        self.online_stream_status.clear();
        self.online_chat.clear();
        self.archived_current_game = false;
        self.game_review = None;
        self.review_running = false;
        self.retry_mistake = None;
        self.board = Board::starting();
        self.initial_board_fen = None;
        self.tv_clock_base = 0.0;
        self.cloud_eval = None;
        self.history.clear();
        self.review_ply = None;
        self.redo_stack.clear();
        self.captured_by_white.clear();
        self.captured_by_black.clear();
        self.move_anims.clear();
        self.knockbacks.clear();
        self.arrows.clear();
        self.multi_pv.clear();
        self.hint_move = None;
        self.selected_sq = None;
        self.legal_for_selected.clear();
        self.last_move = None;
        self.premove = None;
        self.pending_promo = None;
        self.pending_confirm = None;
        self.resigned_winner = None;
        self.drawn_by_agreement = false;
        self.eval_cp = 0;
        self.eval_history = vec![0];
        self.white_name = "Connecting Lichess...".into();
        self.black_name = format!("Game #{game_id}");
        self.shadow_dirty = true;
        self.show_lobby = false;
        self.lichess.start_game_stream(&game_id);
        self.show_toast(format!("Joining live Lichess game #{game_id}..."));
    }

    fn sync_online_state(
        &mut self,
        moves_str: &str,
        wtime_ms: Option<u64>,
        btime_ms: Option<u64>,
        status: String,
        winner: Option<String>,
        wdraw: bool,
        bdraw: bool,
        wtakeback: bool,
        btakeback: bool,
        force_rebuild: bool,
    ) {
        if let Some(wt) = wtime_ms {
            self.white_time = (wt as f32) / 1000.0;
        }
        if let Some(bt) = btime_ms {
            self.black_time = (bt as f32) / 1000.0;
        }
        let prev_status = self.online_status.clone();
        self.online_status = status.clone();
        self.online_winner = match winner.as_deref() {
            Some("white") => Some(Color::White),
            Some("black") => Some(Color::Black),
            _ => None,
        };
        let opp_offered_draw = if self.player_color == Color::White {
            bdraw && !self.online_bdraw
        } else {
            wdraw && !self.online_wdraw
        };
        let opp_offered_tb = if self.player_color == Color::White {
            btakeback && !self.online_btakeback
        } else {
            wtakeback && !self.online_wtakeback
        };
        self.online_wdraw = wdraw;
        self.online_bdraw = bdraw;
        self.online_wtakeback = wtakeback;
        self.online_btakeback = btakeback;
        if opp_offered_draw {
            self.show_toast("Opponent offered a draw! Check Match Deck to Accept/Decline.");
        }
        if opp_offered_tb {
            self.show_toast("Opponent requested a takeback! Accept or Decline in Match Deck.");
        }

        let uci_list: Vec<&str> = moves_str.split_whitespace().collect();
        let mut prefix_matches = !force_rebuild && uci_list.len() >= self.history.len();
        if prefix_matches {
            for (idx, h) in self.history.iter().enumerate() {
                if h.2.uci() != uci_list[idx] {
                    prefix_matches = false;
                    break;
                }
            }
        }

        if !prefix_matches {
            let mut b = if self.online_initial_fen == "startpos" || self.online_initial_fen.is_empty() {
                Board::starting()
            } else {
                Board::from_fen(&self.online_initial_fen).unwrap_or_else(Board::starting)
            };
            self.history.clear();
            self.eval_history.clear();
            self.eval_history.push(b.evaluate_cp());
            self.move_anims.clear();
            self.knockbacks.clear();
            self.last_move = None;
            for uci in &uci_list {
                if let Some(mv) = b.parse_uci(uci) {
                    let before = b.clone();
                    let san = b.move_to_san(mv);
                    b.make_move(mv);
                    self.history.push((before, san, mv, b.clone()));
                    self.eval_history.push(b.evaluate_cp());
                    self.last_move = Some((mv.from, mv.to));
                }
            }
            self.board = b;
            self.recompute_captures();
            self.fen_input = self.board.to_fen();
            self.eval_cp = self.board.evaluate_cp();
            self.shadow_dirty = true;
            self.refresh_opening_and_book();
        } else if uci_list.len() > self.history.len() {
            let start_idx = self.history.len();
            for uci in &uci_list[start_idx..] {
                if let Some(mv) = self.board.parse_uci(uci) {
                    self.execute_move(mv, true);
                }
            }
        }

        // Fire queued Lichess Premove the instant it becomes our turn!
        if self.is_online_active() && self.board.side == self.player_color {
            if let Some((pf, pt)) = self.premove.take() {
                if let Some(pmv) = self
                    .board
                    .legal_moves()
                    .into_iter()
                    .find(|m| m.from == pf && m.to == pt && (m.promotion.is_none() || m.promotion == Some(PieceKind::Queen)))
                {
                    self.execute_move(pmv, false);
                }
            }
        }

        if prev_status == "started" && status != "started" {
            self.online_opponent_gone = false;
            self.online_claim_win_secs = None;
            self.sound.play_victory();
            if let Some(msg) = self.game_over_status() {
                self.trigger_callout(msg.clone(), egui::Color32::from_rgb(255, 224, 112));
                self.show_toast(msg);
            }
            self.lichess.fetch_ongoing_games();
        }
    }

    fn position_hashes(&self) -> Vec<u64> {
        let mut hashes = Vec::with_capacity(self.history.len() + 1);
        for (before, _, _, _) in &self.history {
            hashes.push(before.zobrist_hash());
        }
        hashes.push(self.board.zobrist_hash());
        hashes
    }

    fn is_threefold_repetition(&self) -> bool {
        if self.history.len() < 4 || self.game_mode == GameMode::LichessOnline {
            return false;
        }
        let cur = self.board.zobrist_hash();
        let mut count = 1usize;
        for (before, _, _, _) in &self.history {
            if before.zobrist_hash() == cur {
                count += 1;
                if count >= 3 {
                    return true;
                }
            }
        }
        false
    }

    fn game_over_status(&self) -> Option<String> {
        if self.game_mode == GameMode::LichessOnline && !self.online_status.is_empty() && self.online_status != "started" {
            return Some(match self.online_status.as_str() {
                "mate" => match self.online_winner {
                    Some(Color::White) => format!("Checkmate — {} Wins!", self.white_name),
                    Some(Color::Black) => format!("Checkmate — {} Wins!", self.black_name),
                    None => "Checkmate!".to_string(),
                },
                "resign" => match self.online_winner {
                    Some(Color::White) => format!("{} Wins by Resignation", self.white_name),
                    Some(Color::Black) => format!("{} Wins by Resignation", self.black_name),
                    None => "Game Resigned".to_string(),
                },
                "outoftime" => match self.online_winner {
                    Some(Color::White) => format!("{} Wins on Time", self.white_name),
                    Some(Color::Black) => format!("{} Wins on Time", self.black_name),
                    None => "Time Out".to_string(),
                },
                "timeout" => match self.online_winner {
                    Some(Color::White) => format!("{} Wins (Opponent Left)", self.white_name),
                    Some(Color::Black) => format!("{} Wins (Opponent Left)", self.black_name),
                    None => "Game Timed Out".to_string(),
                },
                "stalemate" => "Stalemate — Draw".to_string(),
                "draw" => "Draw Agreed".to_string(),
                "aborted" | "noStart" => "Game Aborted".to_string(),
                other => format!("Online Game Ended ({other})"),
            });
        }
        if let Some(w) = self.resigned_winner {
            return Some(if w == Color::White {
                "Agatha Wins by Resignation".to_string()
            } else {
                "Mason Wins by Resignation".to_string()
            });
        }
        if self.drawn_by_agreement {
            return Some("Draw by Agreement".to_string());
        }
        if self.clock_base_sec > 0.0
            && !matches!(
                self.game_mode,
                GameMode::Puzzle | GameMode::Cinema | GameMode::Sandbox | GameMode::LichessOnline
            )
        {
            if self.white_time <= 0.0 {
                return Some(if self.board.has_mating_material(Color::Black) {
                    "Mason Wins on Time".to_string()
                } else {
                    "Draw (Timeout vs Insufficient Material)".to_string()
                });
            }
            if self.black_time <= 0.0 {
                return Some(if self.board.has_mating_material(Color::White) {
                    "Agatha Wins on Time".to_string()
                } else {
                    "Draw (Timeout vs Insufficient Material)".to_string()
                });
            }
        }
        if self.is_threefold_repetition() {
            return Some("Draw (Threefold Repetition)".to_string());
        }
        match self.board.status() {
            GameStatus::Checkmate(Color::White) => Some("Checkmate — Agatha Knights Win!".to_string()),
            GameStatus::Checkmate(Color::Black) => Some("Checkmate — Mason Order Wins!".to_string()),
            GameStatus::Stalemate => Some("Stalemate — Draw".to_string()),
            GameStatus::DrawFiftyMove => Some("Draw (50-Move Rule)".to_string()),
            GameStatus::DrawInsufficient => Some("Draw (Insufficient Material)".to_string()),
            GameStatus::DrawThreefold => Some("Draw (Threefold Repetition)".to_string()),
            GameStatus::Ongoing => None,
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast_msg = msg.into();
        self.toast_timer = 2.8;
    }

    fn trigger_callout(&mut self, msg: impl Into<String>, col: egui::Color32) {
        self.callout_text = msg.into();
        self.callout_color = col;
        self.callout_timer = 1.65;
    }

    fn world_to_screen(&self, world: Vec3, vp: Mat4, screen: egui::Rect) -> Option<egui::Pos2> {
        let clip = vp * Vec4::new(world.x, world.y, world.z, 1.0);
        if clip.w <= 0.05 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        if ndc.x < -1.25 || ndc.x > 1.25 || ndc.y < -1.25 || ndc.y > 1.25 {
            return None;
        }
        let x = screen.min.x + (ndc.x * 0.5 + 0.5) * screen.width();
        let y = screen.min.y + (0.5 - ndc.y * 0.5) * screen.height();
        Some(egui::pos2(x, y))
    }

    fn refresh_opening_and_book(&mut self) {
        let sans: Vec<String> = self.history.iter().map(|h| h.1.clone()).collect();
        self.opening_name = detect_opening_name(&sans).to_string();
        if !self.is_online_active() && ((self.show_ledger && self.ledger_tab == LedgerTab::Book) || self.history.len() <= 16) {
            self.lichess
                .fetch_opening_book(self.board.to_fen(), self.book_masters);
        }
    }

    fn trigger_multi_pv(&mut self) {
        if self.is_online_active() {
            self.show_toast("Engine analysis is disabled during live Lichess games (Fair Play)!");
            return;
        }
        let b = self.displayed_board().clone();
        let tx = self.ai_tx.clone();
        let use_uci = self.use_uci_engine && !cfg!(target_os = "android");
        let uci_path = self.uci_engine_path.clone();
        let uci_arc = Arc::clone(&self.uci_engine);
        thread::spawn(move || {
            let mut lines: Vec<(ChessMove, i32, String)> = Vec::new();
            if use_uci {
                if let Ok(mut guard) = uci_arc.lock() {
                    if guard.is_none() {
                        if let Some(p) = UciEngine::discover_binary(&uci_path) {
                            if let Ok(eng) = UciEngine::spawn(&p) {
                                *guard = Some(eng);
                            }
                        }
                    }
                    if let Some(uci) = guard.as_mut() {
                        let fen = b.to_fen();
                        match uci.search_fen(&fen, b.side == Color::White, 20, 3, 650) {
                            Ok(res) => {
                                for pv in res.pvs.iter().take(3) {
                                    let Some(first_uci) = pv.pv_uci.first() else {
                                        continue;
                                    };
                                    let Some(first_mv) = b.parse_uci(first_uci) else {
                                        continue;
                                    };
                                    let mut sim = b.clone();
                                    let mut san_parts = Vec::with_capacity(4);
                                    for uci_mv in pv.pv_uci.iter().take(4) {
                                        let Some(m) = sim.parse_uci(uci_mv) else {
                                            break;
                                        };
                                        san_parts.push(sim.move_to_san(m));
                                        sim.make_move(m);
                                    }
                                    let preview = if san_parts.is_empty() {
                                        b.move_to_san(first_mv)
                                    } else {
                                        san_parts.join(" ")
                                    };
                                    lines.push((first_mv, pv.score_cp_white, preview));
                                }
                            }
                            Err(_) => {
                                *guard = None;
                            }
                        }
                    }
                }
            }
            if lines.is_empty() {
                lines = b.search_multi_pv(4, 3, 600);
            }
            let eval_cp = lines.first().map(|x| x.1).unwrap_or_else(|| b.evaluate_cp());
            let _ = tx.send(AiReply {
                mv: None,
                eval_cp,
                is_hint: false,
                is_multi_pv: true,
                multi_pv: lines,
            });
        });
    }

    fn start_game_review(&mut self) {
        if self.is_online_active() {
            self.show_toast("Game Review unlocks as soon as your live Lichess match finishes (Fair Play)!");
            return;
        }
        if self.history.is_empty() {
            self.show_toast("Play or load a game first to run Deep Coach Review!");
            return;
        }
        if self.review_running {
            return;
        }
        self.review_running = true;
        self.review_progress = (0, self.history.len());
        let hist = self.history.clone();
        let tx = self.review_tx.clone();
        self.show_toast(format!(
            "Running Deep Coach Review ({} plies)...",
            hist.len()
        ));
        thread::spawn(move || {
            let report = analyze_full_game(&hist, |cur, tot| {
                let _ = tx.send(ReviewMsg::Progress(cur, tot));
            });
            let _ = tx.send(ReviewMsg::Done(report));
        });
    }

    fn active_move_review(&self) -> Option<&MoveReview> {
        let report = self.game_review.as_ref()?;
        let cur_ply = self.review_ply.unwrap_or(self.history.len());
        if cur_ply == 0 {
            return None;
        }
        report.moves.get(cur_ply - 1)
    }

    fn jump_key_moment(&mut self, forward: bool) {
        let Some(report) = self.game_review.as_ref() else {
            return;
        };
        if report.key_moments.is_empty() {
            self.show_toast("No blunders or turning points found — super clean game!");
            return;
        }
        let cur = self.review_ply.unwrap_or(self.history.len());
        let target = if forward {
            report
                .key_moments
                .iter()
                .copied()
                .find(|&p| p > cur)
                .unwrap_or(report.key_moments[0])
        } else {
            report
                .key_moments
                .iter()
                .rev()
                .copied()
                .find(|&p| p < cur)
                .unwrap_or(*report.key_moments.last().unwrap())
        };
        self.retry_mistake = None;
        self.review_ply = if target >= self.history.len() {
            None
        } else {
            Some(target)
        };
        if let Some(mr) = report.moves.get(target.saturating_sub(1)) {
            self.eval_cp = mr.eval_after_cp;
        }
        self.shadow_dirty = true;
    }

    fn retry_reviewed_mistake(&mut self, ply: usize) {
        if ply == 0 || ply > self.history.len() {
            return;
        }
        let bad_san = self.history[ply - 1].1.clone();
        let before_board = self.history[ply - 1].0.clone();
        let Some(best_mv) = self
            .game_review
            .as_ref()
            .and_then(|r| r.moves.get(ply - 1))
            .map(|mr| mr.best_move)
        else {
            self.show_toast("Run Coach Review first to identify the best move!");
            return;
        };
        let status = format!("Find a stronger move than {bad_san}!");
        self.retry_mistake = Some((ply, before_board.clone(), best_mv, status.clone()));
        self.review_ply = Some(ply - 1);
        self.orientation = before_board.side;
        self.apply_cam_preset(self.cam_preset_idx);
        self.selected_sq = None;
        self.legal_for_selected.clear();
        self.hint_move = None;
        self.shadow_dirty = true;
        self.show_toast(format!("Retry Mode (non-destructive): {status}"));
    }

    fn evaluate_retry_move(&mut self, mv: ChessMove) {
        let Some((ply_idx, mut rboard, best_mv, status)) = self.retry_mistake.take() else {
            return;
        };
        if status.starts_with("Spot on!") {
            self.retry_mistake = Some((ply_idx, rboard, best_mv, status));
            return;
        }
        let tried_san = rboard.move_to_san(mv);
        self.selected_sq = None;
        self.legal_for_selected.clear();
        if mv == best_mv {
            rboard.make_move(mv);
            let msg = format!("Spot on! You found {tried_san}!");
            self.last_move = Some((mv.from, mv.to));
            self.hint_move = Some(best_mv);
            self.sound.play_victory();
            self.trigger_callout(
                format!("BEST MOVE — {tried_san}!"),
                egui::Color32::from_rgb(122, 245, 194),
            );
            self.show_toast(msg.clone());
            self.retry_mistake = Some((ply_idx, rboard, best_mv, msg));
            self.shadow_dirty = true;
        } else {
            let msg = format!(
                "You tried {tried_san} — best was stronger. Try again or tap Reveal!"
            );
            self.sound.play_select();
            self.show_toast(msg.clone());
            self.retry_mistake = Some((ply_idx, rboard, best_mv, msg));
        }
    }

    fn next_retry_mistake(&mut self) {
        let cur_ply = self.retry_mistake.as_ref().map(|x| x.0).unwrap_or(0);
        let next_ply = self.game_review.as_ref().and_then(|r| {
            r.key_moments
                .iter()
                .copied()
                .find(|&p| p > cur_ply)
                .or_else(|| r.key_moments.first().copied())
        });
        if let Some(p) = next_ply {
            self.retry_reviewed_mistake(p);
        }
    }

    fn next_vision_target(&mut self) {
        let prev = self.vision_target;
        for _ in 0..8 {
            self.vision_seed ^= self.vision_seed << 13;
            self.vision_seed ^= self.vision_seed >> 7;
            self.vision_seed ^= self.vision_seed << 17;
            let cand = (self.vision_seed & 63) as u8;
            if cand != prev {
                self.vision_target = cand;
                return;
            }
        }
        self.vision_target = (prev + 17) & 63;
    }

    fn start_vision_blitz(&mut self) {
        self.lichess.stop_tv();
        self.cinema_playing = false;
        self.game_mode = GameMode::Vision;
        self.board = Board::starting();
        self.initial_board_fen = None;
        self.tv_clock_base = 0.0;
        self.cloud_eval = None;
        self.history.clear();
        self.review_ply = None;
        self.selected_sq = None;
        self.legal_for_selected.clear();
        self.premove = None;
        self.pending_confirm = None;
        self.vision_active = true;
        self.vision_timer = 30.0;
        self.vision_score = 0;
        self.vision_seed = self
            .vision_seed
            .wrapping_add(self.start_time.elapsed().as_nanos() as u64 | 1);
        self.next_vision_target();
        self.white_name = "Vision Trainer".into();
        self.black_name = format!("Best: {}", self.vision_best);
        self.shadow_dirty = true;
        self.trigger_callout(
            format!("FIND {}", sq_name(self.vision_target).to_uppercase()),
            egui::Color32::from_rgb(122, 245, 212),
        );
        self.show_toast("Coordinate Vision Blitz — Tap the target square!");
    }

    fn compute_accuracy_report(&self) -> (f32, f32, [u32; 5], [u32; 5]) {
        // Buckets: [Best, Good, Inaccuracy, Mistake, Blunder]
        let mut w_counts = [0u32; 5];
        let mut b_counts = [0u32; 5];
        let mut w_loss_sum = 0.0f32;
        let mut w_moves = 0u32;
        let mut b_loss_sum = 0.0f32;
        let mut b_moves = 0u32;

        for i in 1..self.eval_history.len() {
            let prev = self.eval_history[i - 1];
            let curr = self.eval_history[i];
            let is_white = (i % 2) == 1;
            let drop = if is_white {
                (prev - curr).max(0)
            } else {
                (curr - prev).max(0)
            };
            let bucket = if drop <= 25 {
                0
            } else if drop <= 65 {
                1
            } else if drop <= 130 {
                2
            } else if drop <= 260 {
                3
            } else {
                4
            };
            if is_white {
                w_counts[bucket] += 1;
                w_loss_sum += (drop as f32).min(450.0);
                w_moves += 1;
            } else {
                b_counts[bucket] += 1;
                b_loss_sum += (drop as f32).min(450.0);
                b_moves += 1;
            }
        }
        let calc_acc = |sum: f32, n: u32| -> f32 {
            if n == 0 {
                return 100.0;
            }
            let acpl = sum / n as f32;
            (103.16 * (-0.00435 * acpl).exp() - 3.16).clamp(12.0, 99.8)
        };
        (
            calc_acc(w_loss_sum, w_moves),
            calc_acc(b_loss_sum, b_moves),
            w_counts,
            b_counts,
        )
    }

    fn zoom_by(&mut self, factor: f32) {
        if self.visual_mode == VisualMode::LichessFlat {
            self.board2d_zoom = (self.board2d_zoom * factor).clamp(0.58, 1.32);
        } else {
            self.cam_dist = (self.cam_dist / factor).clamp(5.8, 42.0);
        }
    }

    fn set_visual_mode(&mut self, mode: VisualMode) {
        if self.visual_mode == mode {
            return;
        }
        self.visual_mode = mode;
        self.dragging_sq = None;
        self.orbit_dragging = false;
        self.shadow_dirty = true;
        match mode {
            VisualMode::Mode3D => {
                self.apply_cam_preset(self.cam_preset_idx);
                self.show_toast("4K 3D Sunlit Siege Valley");
            }
            VisualMode::Hd2D => {
                // Exact v4.3.0 Songs-of-Conquest HD-2D Tactician Framing (Board fills view cleanly!)
                let base_yaw = if self.orientation == Color::White { 0.0 } else { PI };
                self.cam_yaw = base_yaw;
                self.cam_pitch = 49.0f32.to_radians();
                self.cam_dist = 15.2;
                self.cam_fov = 40.0;
                self.show_toast("Songs of Conquest HD-2D Pixel-Art Diorama");
            }
            VisualMode::LichessFlat => {
                self.show_toast("Lichess 2D Vector Tournament Board");
            }
        }
    }

    fn apply_cam_preset(&mut self, idx: usize) {
        self.cam_preset_idx = idx % CAM_PRESETS.len();
        let p = CAM_PRESETS[self.cam_preset_idx];
        let base_yaw = if self.orientation == Color::White { 0.0 } else { PI };
        if self.visual_mode == VisualMode::Hd2D {
            self.cam_dist = 15.2;
            self.cam_pitch = 49.0f32.to_radians();
            self.cam_yaw = base_yaw + p.az_off * 0.4;
            self.cam_fov = 40.0;
        } else {
            self.cam_dist = p.dist;
            self.cam_pitch = p.elev_deg.to_radians();
            self.cam_yaw = base_yaw + p.az_off;
            self.cam_fov = p.fov_deg;
        }
    }

    fn camera_matrices(&self, aspect: f32) -> (Mat4, Mat4, Vec3) {
        let portrait_mul = if aspect < 0.95 {
            (1.06 / aspect.max(0.48)).min(1.85)
        } else {
            1.0
        };
        let dist = self.cam_dist * portrait_mul;
        let pitch = self.cam_pitch;
        let yaw = self.cam_yaw;
        let fov_deg = if self.visual_mode == VisualMode::Hd2D {
            40.0
        } else {
            self.cam_fov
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
        let proj = Mat4::perspective_rh(fov_deg.to_radians(), aspect.max(0.1), 0.15, 290.0);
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
        // Sample NDC z = 0.5 (midpoint in [0..1] Vulkan/DX12 clip space) for maximum precision!
        let p_mid = inv_vp * Vec4::new(ndc_x, ndc_y, 0.5, 1.0);
        if p_mid.w.abs() < 1e-6 {
            return None;
        }
        let world_mid = p_mid.truncate() / p_mid.w;
        let dir = (world_mid - eye).normalize_or_zero();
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

        if kind == PieceKind::Knight
            && ((df.abs() == 2 && dr.abs() == 1) || (df.abs() == 1 && dr.abs() == 2))
        {
            let build_l = |long_first: bool| {
                let mut pts = vec![mk(f0, r0, false)];
                let (mut cf, mut cr) = (f0, r0);
                let (sf, sr) = (df.signum(), dr.signum());
                let horiz_long = df.abs() == 2;
                let do_h = |pts: &mut Vec<StepWaypoint>, cf: &mut i32, cr: i32| {
                    for _ in 0..df.abs() {
                        *cf += sf;
                        pts.push(mk(*cf, cr, *cf != f1 || cr != r1));
                    }
                };
                let do_v = |pts: &mut Vec<StepWaypoint>, cf: i32, cr: &mut i32| {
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

    fn execute_move(&mut self, mv: ChessMove, from_auto: bool) {
        if self.is_reviewing() {
            self.review_ply = None;
        }
        let Some(piece) = self.board.squares[mv.from as usize] else {
            return;
        };

        // Puzzle validation when player moves (accept any legal checkmate on the final ply!)
        if self.game_mode == GameMode::Puzzle && !from_auto && self.puzzle_step < self.puzzle_sol.len() {
            let expected = &self.puzzle_sol[self.puzzle_step];
            let is_alt_mate = if self.puzzle_step + 1 == self.puzzle_sol.len() {
                let mut probe = self.board.clone();
                probe.make_move(mv);
                matches!(probe.status(), GameStatus::Checkmate(_))
            } else {
                false
            };
            if mv.uci() != *expected && !is_alt_mate {
                self.puzzle_streak = 0;
                self.show_toast("Not the best tactic — try again!");
                self.sound.play_select();
                return;
            }
            self.puzzle_step += 1;
        }

        let before = self.board.clone();
        let san = self.board.move_to_san(mv);
        let from_pos = sq_to_world(mv.from);
        let to_pos = sq_to_world(mv.to);
        let cap_sq = if mv.is_en_passant {
            make_sq(sq_file(mv.to), sq_rank(mv.from))
        } else {
            mv.to
        };
        let captured = mv
            .captured
            .or_else(|| self.board.squares[cap_sq as usize].map(|p| p.kind));
        let cap_pos = sq_to_world(cap_sq);

        let waypoints = self.build_step_waypoints(mv.from, mv.to, piece.kind);
        let num_steps = (waypoints.len().saturating_sub(1)).max(1) as f32;
        let dist = from_pos.distance(to_pos);
        let style = self.move_style;
        let duration = match style {
            MoveStyle::StepByStep => (num_steps * if num_steps >= 5.0 { 0.16 } else { 0.21 }).max(0.18),
            MoveStyle::ArcaneBlink => 0.32,
            MoveStyle::RoyalGlide => if self.visual_mode == VisualMode::LichessFlat { 0.16 } else { 0.26 + dist * 0.025 },
            MoveStyle::HeroicVault => 0.44 + dist * 0.03,
            MoveStyle::March => if self.visual_mode == VisualMode::LichessFlat { 0.18 } else { (0.34 + dist * 0.036).min(0.56) },
        };

        // Add Fischer clock increment to side that just moved (offline timed games only; Lichess server is authoritative online!)
        if self.game_mode != GameMode::LichessOnline && self.clock_inc_sec > 0.0 && self.clock_base_sec > 0.0 {
            if piece.color == Color::White {
                self.white_time += self.clock_inc_sec;
            } else {
                self.black_time += self.clock_inc_sec;
            }
        }

        self.board.make_move(mv);
        self.history.push((before, san, mv, self.board.clone()));
        self.redo_stack.clear();
        self.fen_input = self.board.to_fen();
        self.arrows.clear();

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
            captured_sq: cap_sq,
            captured_pos: cap_pos,
        });

        // Synchronized Castling Rook Animation + Royal Fortress Shockwave (ZERO teleporting rook!)
        if mv.is_castle_k || mv.is_castle_q {
            let rank = sq_rank(mv.from);
            let (r_from, r_to) = if mv.is_castle_k {
                (make_sq(7, rank), make_sq(5, rank))
            } else {
                (make_sq(0, rank), make_sq(3, rank))
            };
            let rf_pos = sq_to_world(r_from);
            let rt_pos = sq_to_world(r_to);
            let r_wps = self.build_step_waypoints(r_from, r_to, PieceKind::Rook);
            self.move_anims.push(ActiveMoveAnim {
                kind: PieceKind::Rook,
                color: piece.color,
                dest_sq: r_to,
                from: rf_pos,
                to: rt_pos,
                style: if style == MoveStyle::ArcaneBlink { MoveStyle::ArcaneBlink } else { MoveStyle::HeroicVault },
                waypoints: r_wps,
                last_step_idx: 0,
                elapsed: 0.0,
                duration: (duration * 1.08).max(0.32),
                is_capture: false,
                impact_fired: true,
                captured_kind: None,
                captured_color: piece.color.opp(),
                captured_sq: r_to,
                captured_pos: rt_pos,
            });
            self.shockwaves.push(ShockwaveVfx {
                pos: to_pos,
                color: if piece.color == Color::White { [0.38, 0.84, 1.0] } else { [1.0, 0.42, 0.22] },
                max_scale: 1.05,
                elapsed: 0.0,
                duration: 0.55,
            });
        }

        // Radiant Golden Coronation Burst on Pawn Promotion!
        if mv.promotion.is_some() {
            self.shockwaves.push(ShockwaveVfx {
                pos: to_pos,
                color: [1.0, 0.84, 0.30],
                max_scale: 1.45,
                elapsed: 0.0,
                duration: 0.68,
            });
            for k in 0..16u32 {
                let a = (k as f32 / 16.0) * std::f32::consts::TAU;
                self.sparks.push(SparkVfx {
                    pos: to_pos + Vec3::Y * 0.25,
                    vel: Vec3::new(a.cos() * 2.2, 2.4 + (k % 3) as f32 * 0.8, a.sin() * 2.2),
                    color: [1.0, 0.86, 0.34],
                    scale: 0.34,
                    elapsed: 0.0,
                    duration: 0.78,
                });
            }
        }

        self.last_move = Some((mv.from, mv.to));
        self.selected_sq = None;
        self.legal_for_selected.clear();
        self.hint_move = None;
        self.pending_confirm = None;
        self.multi_pv.clear();
        self.shadow_dirty = true;
        self.eval_cp = self.board.evaluate_cp();
        self.eval_history.push(self.eval_cp);
        self.refresh_opening_and_book();
        if self.show_ledger && self.ledger_tab == LedgerTab::Engine {
            self.trigger_multi_pv();
        }

        match self.board.status() {
            GameStatus::Checkmate(winner) => {
                let player_lost = matches!(self.game_mode, GameMode::VsAi | GameMode::LichessOnline)
                    && winner != self.player_color;
                if player_lost {
                    self.sound.play_defeat();
                } else {
                    self.sound.play_victory();
                }
                // Celebratory Golden & Faction Victory Shockwaves + Fireworks!
                let w_col = if winner == Color::White { [0.34, 0.82, 1.0] } else { [1.0, 0.26, 0.24] };
                self.shockwaves.push(ShockwaveVfx {
                    pos: to_pos,
                    color: [1.0, 0.84, 0.30],
                    max_scale: 2.1,
                    elapsed: 0.0,
                    duration: 0.95,
                });
                self.shockwaves.push(ShockwaveVfx {
                    pos: to_pos,
                    color: w_col,
                    max_scale: 1.65,
                    elapsed: 0.0,
                    duration: 0.82,
                });
                for k in 0..24u32 {
                    let a = (k as f32 / 24.0) * std::f32::consts::TAU;
                    let spd = 2.0 + (k % 4) as f32 * 0.75;
                    self.sparks.push(SparkVfx {
                        pos: to_pos + Vec3::Y * 0.35,
                        vel: Vec3::new(a.cos() * spd, 2.8 + (k % 3) as f32 * 1.0, a.sin() * spd),
                        color: if k % 2 == 0 { [1.0, 0.86, 0.32] } else { w_col },
                        scale: 0.40,
                        elapsed: 0.0,
                        duration: 1.15,
                    });
                }
                self.trigger_callout(
                    if winner == Color::White { "CHECKMATE — AGATHA WINS!" } else { "CHECKMATE — MASON WINS!" },
                    egui::Color32::from_rgb(255, 224, 112),
                );
                self.show_toast(if winner == Color::White {
                    "CHECKMATE — AGATHA KNIGHTS VICTORIOUS!"
                } else {
                    "CHECKMATE — MASON ORDER VICTORIOUS!"
                });
            }
            GameStatus::Stalemate => {
                self.sound.play_defeat();
                self.trigger_callout("STALEMATE", egui::Color32::from_rgb(210, 220, 240));
                self.show_toast("STALEMATE — DRAW");
            }
            GameStatus::DrawFiftyMove | GameStatus::DrawInsufficient | GameStatus::DrawThreefold => {
                self.sound.play_defeat();
                self.trigger_callout("DRAW", egui::Color32::from_rgb(210, 220, 240));
                self.show_toast("DRAW");
            }
            GameStatus::Ongoing => {
                if self.is_threefold_repetition() {
                    self.sound.play_defeat();
                    self.trigger_callout("THREEFOLD DRAW", egui::Color32::from_rgb(210, 220, 240));
                    self.show_toast("DRAW — Threefold Repetition!");
                } else if self.board.in_check(self.board.side) {
                    self.sound.play_check();
                    self.trigger_callout("CHECK!", egui::Color32::from_rgb(255, 92, 102));
                    self.show_toast("CHECK!");
                } else if mv.promotion.is_some() {
                    self.sound.play_promote();
                    self.trigger_callout("PROMOTION!", egui::Color32::from_rgb(255, 226, 120));
                } else if mv.is_castle_k || mv.is_castle_q {
                    self.sound.play_castle();
                    self.trigger_callout("CASTLED!", egui::Color32::from_rgb(132, 230, 255));
                } else if captured.is_none() {
                    self.sound.play_move();
                }
            }
        }

        // Persist offline match snapshot for crash recovery (or clear once completed!)
        if matches!(
            self.game_mode,
            GameMode::VsAi | GameMode::Local2P | GameMode::Sandbox
        ) {
            self.save_offline_snapshot();
        }

        // If playing Live Online on Lichess, submit player move directly to the Lichess Board API!
        if self.game_mode == GameMode::LichessOnline && !from_auto {
            if let Some(gid) = self.online_game_id.clone() {
                self.lichess.send_move(&gid, &mv.uci());
            }
        }

        // Execute queued Premove automatically once it is the player's turn again!
        if self.game_mode == GameMode::VsAi
            && self.board.side == self.player_color
            && self.board.status() == GameStatus::Ongoing
        {
            if let Some((pf, pt)) = self.premove.take() {
                if let Some(pmv) = self
                    .board
                    .legal_moves()
                    .into_iter()
                    .find(|m| m.from == pf && m.to == pt && (m.promotion.is_none() || m.promotion == Some(PieceKind::Queen)))
                {
                    self.execute_move(pmv, false);
                    return;
                }
            }
        }

        // Puzzle auto-reply or Native Rust AI trigger
        if self.game_mode == GameMode::Puzzle {
            if self.puzzle_step < self.puzzle_sol.len() {
                if !from_auto {
                    let reply_uci = self.puzzle_sol[self.puzzle_step].clone();
                    self.puzzle_step += 1;
                    if let Some(rmv) = self.board.parse_uci(&reply_uci) {
                        self.execute_move(rmv, true);
                    }
                }
            } else if !self.puzzle_revealed {
                self.puzzle_streak += 1;
                if self.puzzle_streak > self.puzzle_best_streak {
                    self.puzzle_best_streak = self.puzzle_streak;
                }
                self.flush_settings_if_dirty(false);
                self.sound.play_victory();
                self.show_toast(format!(
                    "PUZZLE SOLVED! Streak: {} (Best {}) — Tap Next!",
                    self.puzzle_streak, self.puzzle_best_streak
                ));
            } else {
                self.sound.play_select();
                self.show_toast("Puzzle revealed (streak not incremented) — Tap Next!");
            }
        } else if self.game_mode == GameMode::VsAi
            && self.board.side != self.player_color
            && self.board.status() == GameStatus::Ongoing
            && !self.is_threefold_repetition()
        {
            self.trigger_ai_search(false);
        }
    }

    fn trigger_ai_search(&mut self, is_hint: bool) {
        if self.is_online_active() {
            if is_hint {
                self.show_toast("Hints are disabled during live Lichess games (Fair Play)!");
            }
            return;
        }
        if self.ai_thinking {
            return;
        }
        let b = self.board.clone();
        // Fast embedded opening book lookup for built-in engine moves (varied per match/ply!)
        if !is_hint && !self.use_uci_engine {
            let seed = unix_timestamp_secs()
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ (self.history.len() as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
                ^ b.zobrist_hash();
            if let Some(book_mv) = lookup_opening_book(&b, seed) {
                let mut after = b.clone();
                after.make_move(book_mv);
                self.ai_thinking = true;
                let _ = self.ai_tx.send(AiReply {
                    mv: Some(book_mv),
                    eval_cp: after.evaluate_cp(),
                    is_hint: false,
                    is_multi_pv: false,
                    multi_pv: Vec::new(),
                });
                return;
            }
        }
        self.ai_thinking = true;
        let hashes = self.position_hashes();
        let depth = if is_hint { 5 } else { self.ai_depth.clamp(1, 6) };
        let time_ms = if is_hint {
            550
        } else {
            match depth {
                1 => 100,
                2 => 170,
                3 => 280,
                4 => 450,
                5 => 750,
                _ => 1100,
            }
        };
        let tx = self.ai_tx.clone();
        let search_ctx = Arc::clone(&self.search_ctx);
        let use_uci = self.use_uci_engine && !cfg!(target_os = "android");
        let uci_path = self.uci_engine_path.clone();
        let uci_arc = Arc::clone(&self.uci_engine);
        thread::spawn(move || {
            let mut uci_res: Option<(ChessMove, i32)> = None;
            if use_uci {
                let skill = if is_hint {
                    20
                } else {
                    match depth {
                        1 => 2,
                        2 => 6,
                        3 => 10,
                        4 => 14,
                        5 => 18,
                        _ => 20,
                    }
                };
                if let Ok(mut guard) = uci_arc.lock() {
                    if guard.is_none() {
                        if let Some(p) = UciEngine::discover_binary(&uci_path) {
                            if let Ok(eng) = UciEngine::spawn(&p) {
                                *guard = Some(eng);
                            }
                        }
                    }
                    if let Some(uci) = guard.as_mut() {
                        let fen = b.to_fen();
                        match uci.search_fen(&fen, b.side == Color::White, skill, 1, time_ms) {
                            Ok(res) => {
                                if let Some(bm_uci) = res.best_move_uci.as_deref() {
                                    if let Some(mv) = b.parse_uci(bm_uci) {
                                        uci_res = Some((mv, res.score_cp_white));
                                    }
                                }
                            }
                            Err(_) => {
                                *guard = None;
                            }
                        }
                    }
                }
            }
            let res = uci_res.or_else(|| {
                search_ctx
                    .lock()
                    .ok()
                    .and_then(|mut ctx| ctx.search_best_move_with_history(&b, &hashes, depth, time_ms))
            });
            let (mv, eval_cp) = match res {
                Some((m, e)) => (Some(m), e),
                None => (None, b.evaluate_cp()),
            };
            let _ = tx.send(AiReply {
                mv,
                eval_cp,
                is_hint,
                is_multi_pv: false,
                multi_pv: Vec::new(),
            });
        });
    }

    fn recompute_captures(&mut self) {
        self.captured_by_white.clear();
        self.captured_by_black.clear();
        for (before, _, mv, _) in &self.history {
            if let Some(cap) = mv.captured {
                if before.side == Color::White {
                    self.captured_by_white.push(cap);
                } else {
                    self.captured_by_black.push(cap);
                }
            }
        }
    }

    fn export_pgn(&self) -> String {
        let sans: Vec<String> = self.history.iter().map(|(_, san, _, _)| san.clone()).collect();
        let initial_fen = self.initial_board_fen.as_deref().or_else(|| {
            if self.game_mode == GameMode::LichessOnline
                && !self.online_initial_fen.is_empty()
                && self.online_initial_fen != "startpos"
            {
                Some(self.online_initial_fen.as_str())
            } else {
                None
            }
        });
        if sans.is_empty() && initial_fen.is_none() {
            return String::new();
        }
        let event = format!("ChivalryChess — {}", self.game_mode.label());
        let result = self.infer_game_result();
        let date_utc = format_utc_timestamp(unix_timestamp_secs());
        format_pgn_full(
            &event,
            &self.white_name,
            &self.black_name,
            &result,
            &date_utc,
            initial_fen,
            &sans,
        )
    }

    fn load_pgn(&mut self, pgn: &str) {
        match parse_pgn_full(pgn) {
            Ok(parsed) => {
                self.initial_board_fen = parsed.initial_fen.clone();
                if let Some(w) = parsed.white.filter(|s| !s.trim().is_empty()) {
                    self.white_name = w;
                }
                if let Some(b) = parsed.black.filter(|s| !s.trim().is_empty()) {
                    self.black_name = b;
                }
                let start_eval = parsed
                    .moves
                    .first()
                    .map(|(before, _, _, _)| before.evaluate_cp())
                    .unwrap_or_else(|| parsed.final_board.evaluate_cp());
                self.eval_history = vec![start_eval];
                for (_, _, _, after) in &parsed.moves {
                    self.eval_history.push(after.evaluate_cp());
                }
                self.board = parsed.final_board;
                self.history = parsed.moves;
                self.review_ply = None;
                self.retry_mistake = None;
                self.game_review = None;
                self.review_running = false;
                if let Ok(mut ctx) = self.search_ctx.lock() {
                    ctx.clear_for_new_game();
                }
                self.redo_stack.clear();
                self.move_anims.clear();
                self.knockbacks.clear();
                self.arrows.clear();
                self.selected_sq = None;
                self.legal_for_selected.clear();
                self.resigned_winner = None;
                self.drawn_by_agreement = false;
                self.recompute_captures();
                self.last_move = self.history.last().map(|x| (x.2.from, x.2.to));
                self.fen_input = self.board.to_fen();
                self.eval_cp = self.board.evaluate_cp();
                self.refresh_opening_and_book();
                self.shadow_dirty = true;
                self.show_toast(format!("Loaded {} moves from PGN!", self.history.len()));
            }
            Err(err) => {
                self.show_toast(format!("PGN parse error: {err}"));
            }
        }
    }

    fn start_cinema(&mut self, idx: usize) {
        self.lichess.stop_tv();
        self.cinema_idx = idx % CINEMA_GAMES.len();
        let cg = &CINEMA_GAMES[self.cinema_idx];
        self.game_mode = GameMode::Cinema;
        self.board = Board::starting();
        self.initial_board_fen = None;
        self.tv_clock_base = 0.0;
        self.cloud_eval = None;
        self.history.clear();
        self.review_ply = None;
        self.redo_stack.clear();
        self.captured_by_white.clear();
        self.captured_by_black.clear();
        self.move_anims.clear();
        self.knockbacks.clear();
        self.selected_sq = None;
        self.legal_for_selected.clear();
        self.last_move = None;
        self.resigned_winner = None;
        self.drawn_by_agreement = false;
        self.cinema_step = 0;
        self.cinema_playing = true;
        self.cinema_timer = 0.65;
        self.white_name = cg.white.to_string();
        self.black_name = cg.black.to_string();
        self.fen_input = self.board.to_fen();
        self.shadow_dirty = true;
        self.show_toast(format!("Cinema: {}", cg.title));
    }

    fn new_game(&mut self, mode: GameMode, as_color: Color) {
        self.lichess.stop_tv();
        if mode != GameMode::LichessOnline {
            self.lichess.stop_game_stream();
            self.online_game_id = None;
            self.online_status.clear();
        }
        self.cinema_playing = false;
        self.game_mode = mode;
        self.player_color = as_color;
        self.orientation = as_color;
        self.board = Board::starting();
        self.initial_board_fen = None;
        self.tv_clock_base = 0.0;
        self.cloud_eval = None;
        self.retry_mistake = None;
        if let Ok(mut ctx) = self.search_ctx.lock() {
            ctx.clear_for_new_game();
        }
        if let Ok(mut guard) = self.uci_engine.lock() {
            if let Some(uci) = guard.as_mut() {
                uci.new_game();
            }
        }
        storage::clear_active_game(&self.data_dir);
        self.history.clear();
        self.review_ply = None;
        self.redo_stack.clear();
        self.captured_by_white.clear();
        self.captured_by_black.clear();
        self.move_anims.clear();
        self.knockbacks.clear();
        self.arrows.clear();
        self.selected_sq = None;
        self.legal_for_selected.clear();
        self.last_move = None;
        self.hint_move = None;
        self.pending_promo = None;
        self.pending_confirm = None;
        self.premove = None;
        self.resigned_winner = None;
        self.drawn_by_agreement = false;
        self.eval_cp = 0;
        self.eval_history = vec![0];
        self.multi_pv.clear();
        self.opening_name = "Starting Position".to_string();
        self.book_moves.clear();
        self.vision_active = false;
        self.archived_current_game = false;
        self.game_review = None;
        self.review_running = false;
        self.white_time = self.clock_base_sec;
        self.black_time = self.clock_base_sec;
        self.fen_input = self.board.to_fen();
        self.shadow_dirty = true;
        self.apply_cam_preset(self.cam_preset_idx);

        match mode {
            GameMode::VsAi => {
                let (ai_title, ai_elo) = ai_level_info(self.ai_depth);
                self.white_name = if as_color == Color::White {
                    "Agatha Vanguard".into()
                } else {
                    format!("Agatha {ai_title}")
                };
                self.black_name = if as_color == Color::Black {
                    "Mason Warlord".into()
                } else {
                    format!("Mason {ai_title}")
                };
                if as_color == Color::White {
                    self.black_elo = ai_elo;
                } else {
                    self.white_elo = ai_elo;
                }
                if self.use_uci_engine && !cfg!(target_os = "android") && !self.uci_engine_name.is_empty() {
                    self.show_toast(format!("New Match vs {} (Lvl {})", self.uci_engine_name, self.ai_depth));
                } else {
                    self.show_toast(format!("New Match vs {ai_title} ({ai_elo} Elo)"));
                }
                if as_color == Color::Black {
                    self.trigger_ai_search(false);
                }
            }
            GameMode::Local2P => {
                self.white_name = "Agatha Knights".into();
                self.black_name = "Mason Order".into();
                self.show_toast("Local 2-Player Pass & Play");
            }
            GameMode::LichessOnline => {
                self.white_name = "Lichess Online".into();
                self.black_name = "Open Lobby to Seek / Resume".into();
                self.show_lobby = true;
                if self.lichess.is_authenticated() {
                    self.lichess.fetch_ongoing_games();
                    self.show_toast("Pick a time control in Lobby to seek a live Lichess match!");
                } else {
                    self.show_toast("Link your Lichess API token (board:play) in Lobby to play online!");
                }
            }
            GameMode::LichessTv => {
                self.white_name = "Connecting Lichess TV...".into();
                self.black_name = format!("Channel: {}", self.tv_channel);
                let ch = self.tv_channel.clone();
                self.lichess.start_tv_stream(&ch);
                self.show_toast(format!("Connecting Lichess TV ({})...", self.tv_channel));
            }
            GameMode::Puzzle => {
                self.load_next_puzzle();
            }
            GameMode::Cinema => {
                self.start_cinema(self.cinema_idx);
            }
            GameMode::Sandbox => {
                self.white_name = "Sandbox (Agatha)".into();
                self.black_name = "Sandbox (Mason)".into();
                self.show_toast("Sandbox Analysis Board — Move Any Side!");
            }
            GameMode::Vision => {
                self.start_vision_blitz();
            }
        }
    }

    fn load_next_puzzle(&mut self) {
        self.retry_mistake = None;
        if let Ok(mut ctx) = self.search_ctx.lock() {
            ctx.clear_for_new_game();
        }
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
            self.puzzle_revealed = false;
            self.resigned_winner = None;
            self.drawn_by_agreement = false;
            self.pending_promo = None;
            self.pending_confirm = None;
            self.hint_move = None;
            self.history.clear();
            self.review_ply = None;
            self.redo_stack.clear();
            self.captured_by_white.clear();
            self.captured_by_black.clear();
            self.last_move = None;
            self.selected_sq = None;
            self.legal_for_selected.clear();
            self.fen_input = self.board.to_fen();
            self.shadow_dirty = true;
            self.white_name = format!("Tactic: {}", p.title);
            self.black_name = format!("Rating {}", p.rating);
            self.show_toast(format!("Puzzle: {} ({})", p.title, p.rating));
        }
    }

    fn undo_move(&mut self) {
        if self.is_online_active() {
            self.show_toast("Undo is not available during live Lichess games!");
            return;
        }
        self.review_ply = None;
        if let Some((prev_board, san, mv, after)) = self.history.pop() {
            self.redo_stack.push((prev_board.clone(), san, mv, after));
            self.board = prev_board;
            if self.game_mode == GameMode::VsAi && self.board.side != self.player_color {
                if let Some((prev2, san2, mv2, after2)) = self.history.pop() {
                    self.redo_stack.push((prev2.clone(), san2, mv2, after2));
                    self.board = prev2;
                }
            }
            self.recompute_captures();
            self.last_move = self.history.last().map(|x| (x.2.from, x.2.to));
            self.selected_sq = None;
            self.legal_for_selected.clear();
            self.resigned_winner = None;
            self.drawn_by_agreement = false;
            self.fen_input = self.board.to_fen();
            self.shadow_dirty = true;
            self.eval_cp = self.board.evaluate_cp();
            self.eval_history.truncate(self.history.len() + 1);
            self.premove = None;
            self.pending_confirm = None;
            self.refresh_opening_and_book();
        }
    }

    fn redo_move(&mut self) {
        self.review_ply = None;
        if let Some((prev_board, san, mv, after)) = self.redo_stack.pop() {
            self.board = after.clone();
            self.history.push((prev_board, san, mv, after));
            self.recompute_captures();
            self.last_move = self.history.last().map(|x| (x.2.from, x.2.to));
            self.selected_sq = None;
            self.legal_for_selected.clear();
            self.fen_input = self.board.to_fen();
            self.shadow_dirty = true;
            self.eval_cp = self.board.evaluate_cp();
            self.eval_history.push(self.eval_cp);
            self.refresh_opening_and_book();
        }
    }

    fn scrub_history(&mut self, delta: i32) {
        if self.history.is_empty() {
            return;
        }
        let max_ply = self.history.len();
        let cur = self.review_ply.unwrap_or(max_ply) as i32;
        let next = (cur + delta).clamp(0, max_ply as i32) as usize;
        self.retry_mistake = None;
        self.review_ply = if next >= max_ply { None } else { Some(next) };
        self.selected_sq = None;
        self.legal_for_selected.clear();
        self.shadow_dirty = true;
    }

    fn can_pick_piece(&self, sq: u8) -> bool {
        if let Some((_, ref rboard, _, ref status)) = self.retry_mistake {
            if status.starts_with("Spot on!") || self.pending_promo.is_some() {
                return false;
            }
            return rboard.squares[sq as usize]
                .map(|p| p.color == rboard.side)
                .unwrap_or(false);
        }
        if self.is_reviewing()
            || self.game_mode == GameMode::LichessTv
            || self.game_mode == GameMode::Cinema
            || self.game_mode == GameMode::Vision
            || self.pending_promo.is_some()
            || self.game_over_status().is_some()
        {
            return false;
        }
        if let Some(p) = self.board.squares[sq as usize] {
            if matches!(self.game_mode, GameMode::VsAi | GameMode::LichessOnline)
                && self.board.side != self.player_color
            {
                // Allow selecting own piece to queue a Premove while AI or Online opponent thinks!
                return p.color == self.player_color;
            }
            p.color == self.board.side
                && (self.game_mode == GameMode::Local2P
                    || self.game_mode == GameMode::Sandbox
                    || p.color == self.player_color)
        } else {
            false
        }
    }

    fn handle_square_tap(&mut self, sq: u8) {
        // Coordinate Vision Blitz mode: check tapped square directly!
        if self.game_mode == GameMode::Vision {
            if !self.vision_active {
                self.start_vision_blitz();
                return;
            }
            if sq == self.vision_target {
                self.vision_score += 1;
                if self.vision_score > self.vision_best {
                    self.vision_best = self.vision_score;
                    self.black_name = format!("Best: {}", self.vision_best);
                    self.flush_settings_if_dirty(false);
                }
                self.sound.play_select();
                self.next_vision_target();
                self.trigger_callout(
                    format!("FIND {}", sq_name(self.vision_target).to_uppercase()),
                    egui::Color32::from_rgb(120, 250, 200),
                );
            } else {
                self.sound.play_check();
                self.show_toast(format!(
                    "That was {} — Find {}!",
                    sq_name(sq),
                    sq_name(self.vision_target).to_uppercase()
                ));
            }
            return;
        }

        if let Some((_, ref rboard, _, ref status)) = self.retry_mistake {
            if status.starts_with("Spot on!") || self.pending_promo.is_some() {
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
                        self.evaluate_retry_move(matching[0]);
                    }
                    return;
                }
            }
            if self.can_pick_piece(sq) {
                self.selected_sq = Some(sq);
                self.legal_for_selected = rboard.legal_moves_from(sq);
                self.sound.play_select();
            } else {
                self.selected_sq = None;
                self.legal_for_selected.clear();
            }
            return;
        }

        if self.is_reviewing()
            || self.game_mode == GameMode::LichessTv
            || self.game_mode == GameMode::Cinema
            || self.pending_promo.is_some()
            || self.game_over_status().is_some()
        {
            return;
        }

        // Queue a Premove when playing VsAi or LichessOnline while opponent is thinking!
        if matches!(self.game_mode, GameMode::VsAi | GameMode::LichessOnline)
            && self.board.side != self.player_color
        {
            if let Some(sel) = self.selected_sq {
                if sel != sq {
                    self.premove = Some((sel, sq));
                    self.sound.play_premove();
                    self.selected_sq = None;
                    self.legal_for_selected.clear();
                    self.show_toast(format!("Premove queued: {} -> {}", sq_name(sel), sq_name(sq)));
                    return;
                }
            }
            if self.can_pick_piece(sq) {
                self.selected_sq = Some(sq);
                self.legal_for_selected.clear();
                self.sound.play_select();
            } else {
                self.selected_sq = None;
            }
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
                } else if self.confirm_moves
                    && matches!(
                        self.game_mode,
                        GameMode::VsAi | GameMode::Local2P | GameMode::LichessOnline
                    )
                {
                    // Tapping the pending destination square a second time confirms and plays immediately!
                    if self.pending_confirm == Some(matching[0]) {
                        self.pending_confirm = None;
                        self.execute_move(matching[0], false);
                    } else {
                        self.pending_confirm = Some(matching[0]);
                        self.sound.play_select();
                    }
                } else {
                    self.execute_move(matching[0], false);
                }
                return;
            }
        }
        if self.can_pick_piece(sq) {
            self.selected_sq = Some(sq);
            self.legal_for_selected = self.board.legal_moves_from(sq);
            self.sound.play_select();
            return;
        }
        self.selected_sq = None;
        self.legal_for_selected.clear();
    }

    fn toggle_arrow(&mut self, from: u8, to: u8, color: egui::Color32) {
        if let Some(idx) = self.arrows.iter().position(|a| a.from == from && a.to == to) {
            self.arrows.remove(idx);
        } else {
            self.arrows.push(Arrow2D { from, to, color });
        }
    }

    fn spawn_capture_vfx(&mut self, pos: Vec3, color: Color) {
        let burst = if color == Color::White {
            [0.35, 0.78, 1.0]
        } else {
            [1.0, 0.34, 0.22]
        };
        self.slash_bursts.push(SlashBurstVfx {
            pos,
            elapsed: 0.0,
            duration: 0.32,
        });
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
                vel: Vec3::new(
                    a.cos() * spd,
                    2.8 + (i % 4) as f32 * 0.85,
                    a.sin() * spd,
                ),
                color: if i % 2 == 0 {
                    burst
                } else {
                    [1.0, 0.84, 0.38]
                },
                scale: 0.55 + (i % 3) as f32 * 0.25,
                elapsed: 0.0,
                duration: 0.56,
            });
        }
        self.shake_amp = 0.16;
        self.sound.play_capture();
    }

    fn sample_anim_transform(&self, a: &ActiveMoveAnim) -> (Vec3, Quat, Vec3) {
        let t = (a.elapsed / a.duration.max(0.01)).clamp(0.0, 1.0);
        let base_yaw = if a.color == Color::White { PI } else { 0.0 };
        let dir = (a.to - a.from).normalize_or_zero();
        let travel_yaw = dir.x.atan2(dir.z);
        // Smooth shortest-arc yaw turn into travel direction & crisp settle back into combat stance!
        let blend_yaw = |from_y: f32, to_y: f32, w: f32| -> f32 {
            let mut d = (to_y - from_y) % (PI * 2.0);
            if d > PI { d -= PI * 2.0; }
            if d < -PI { d += PI * 2.0; }
            from_y + d * w.clamp(0.0, 1.0)
        };
        let smooth_turn_w = (t / 0.16).min(1.0) * ((1.0 - t) / 0.20).min(1.0);
        let smooth_yaw = blend_yaw(base_yaw, travel_yaw, smooth_turn_w);
        // Subtle landing weight settle squash-and-stretch on touchdown (t = 0.88..1.0)!
        let land_s = if t > 0.86 {
            let lt = (t - 0.86) / 0.14;
            let dip = (lt * PI).sin() * 0.075;
            Vec3::new(1.0 + dip * 0.65, 1.0 - dip, 1.0 + dip * 0.65)
        } else {
            Vec3::ONE
        };
        match a.style {
            MoveStyle::ArcaneBlink => {
                if t < 0.45 {
                    let bt = t / 0.45;
                    let s = (1.0 - bt * bt).max(0.04);
                    (
                        a.from + Vec3::Y * (bt * 0.45),
                        Quat::from_rotation_y(base_yaw + bt * PI * 2.5),
                        Vec3::new(s, 1.0 + bt * 0.6, s),
                    )
                } else {
                    let bt = (t - 0.45) / 0.55;
                    let e = 1.0 - (1.0 - bt).powi(3);
                    let s = 0.04 + e * 0.96;
                    (
                        a.to + Vec3::Y * ((1.0 - e) * 0.45),
                        Quat::from_rotation_y(base_yaw + (1.0 - e) * PI * 2.5),
                        Vec3::new(s, 1.0 + (1.0 - e) * 0.5, s),
                    )
                }
            }
            MoveStyle::StepByStep if a.waypoints.len() >= 2 => {
                let n = a.waypoints.len() - 1;
                let scaled = t * n as f32;
                let seg = (scaled.floor() as usize).min(n - 1);
                let seg_raw = scaled - seg as f32;
                let u = (seg_raw / 0.82).min(1.0);
                let eu = if u < 0.5 {
                    2.0 * u * u
                } else {
                    1.0 - (-2.0 * u + 2.0).powi(2) * 0.5
                };
                let wp_a = &a.waypoints[seg];
                let wp_b = &a.waypoints[seg + 1];
                let vault = wp_a.occupied || wp_b.occupied;
                let hop = if vault {
                    0.85
                } else if a.kind == PieceKind::Knight {
                    0.38
                } else {
                    0.20
                };
                let mut p = wp_a.pos.lerp(wp_b.pos, eu);
                p.y += (u * PI).sin() * hop;
                let sd = wp_b.pos - wp_a.pos;
                let syaw = blend_yaw(base_yaw, sd.x.atan2(sd.z), ((1.0 - t) / 0.16).min(1.0));
                let lean = (u * PI).sin() * 0.16;
                let roll = (u * PI * 2.0).sin() * 0.06;
                (
                    p,
                    Quat::from_euler(glam::EulerRot::YXZ, syaw, lean, roll),
                    land_s,
                )
            }
            MoveStyle::HeroicVault => {
                let e = if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
                };
                let mut p = a.from.lerp(a.to, e);
                p.y += (t * PI).sin() * 1.65;
                let pitch = (t * PI).cos() * 0.28;
                (
                    p,
                    Quat::from_euler(glam::EulerRot::YXZ, smooth_yaw, pitch, 0.0),
                    land_s,
                )
            }
            MoveStyle::RoyalGlide => {
                let e = 1.0 - (1.0 - t).powf(2.4);
                (
                    a.from.lerp(a.to, e),
                    Quat::from_rotation_y(base_yaw),
                    land_s,
                )
            }
            _ => {
                // Chivalry March (articulated bounding stride / cavalry gallop + heroic capture strike lunge!)
                let e = if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
                };
                let mut p = a.from.lerp(a.to, e);
                let hop = if a.kind == PieceKind::Knight {
                    (t * PI).sin() * 1.42
                } else {
                    (t * 6.0 * PI).sin().abs() * 0.13 * (t * PI).sin()
                };
                p.y += hop;
                // Dramatic forward combat strike lunge right at impact (t = 0.60..0.84) when capturing!
                let strike_pitch = if a.is_capture && t > 0.58 && t < 0.88 {
                    (((t - 0.58) / 0.30) * PI).sin() * 0.26
                } else {
                    0.0
                };
                let pitch = (t * PI).sin() * if a.is_capture { 0.22 } else { 0.15 } + strike_pitch;
                let roll = (t * 6.0 * PI).sin() * 0.075 * (t * PI).sin();
                (
                    p,
                    Quat::from_euler(glam::EulerRot::YXZ, smooth_yaw, pitch, roll),
                    land_s,
                )
            }
        }
    }

    fn is_window_minimized(&self) -> bool {
        let Some(win) = self.window.as_ref() else {
            return true;
        };
        let sz = win.inner_size();
        sz.width == 0 || sz.height == 0 || win.is_minimized() == Some(true)
    }

    fn needs_continuous_redraw(&self) -> bool {
        if self.visual_mode != VisualMode::LichessFlat {
            return true;
        }
        !self.move_anims.is_empty()
            || self.dragging_sq.is_some()
            || self.right_drag_from_2d.is_some()
            || self.toast_timer > 0.0
            || self.callout_timer > 0.0
            || self.ai_thinking
            || self.review_running
            || self.cinema_playing
            || (self.game_mode == GameMode::Vision && self.vision_active)
            || self.online_seeking
    }

    fn update_and_render(&mut self) {
        let Some(window) = self.window.clone() else { return };
        let inner_sz = window.inner_size();
        if inner_sz.width == 0 || inner_sz.height == 0 || window.is_minimized() == Some(true) {
            self.last_frame = Instant::now();
            return;
        }

        let now = Instant::now();
        let raw_dt = (now - self.last_frame).as_secs_f32().max(0.0);
        let dt = raw_dt.min(0.05);
        let clock_dt = raw_dt.min(0.5);
        self.last_frame = now;
        let elapsed = (now - self.start_time).as_secs_f32();

        // FPS counter (reflects real rendered cadence, capped at 120 FPS display)
        self.fps_accum += raw_dt;
        self.fps_frames += 1;
        if self.fps_accum >= 0.45 {
            self.current_fps = (((self.fps_frames as f32) / self.fps_accum).round() as u32).min(120);
            self.fps_accum = 0.0;
            self.fps_frames = 0;
        }
        if self.toast_timer > 0.0 {
            self.toast_timer = (self.toast_timer - clock_dt).max(0.0);
        }
        if self.callout_timer > 0.0 {
            self.callout_timer = (self.callout_timer - clock_dt).max(0.0);
        }
        if self.game_mode == GameMode::Vision && self.vision_active {
            self.vision_timer = (self.vision_timer - clock_dt).max(0.0);
            if self.vision_timer <= 0.0 {
                self.vision_active = false;
                if self.vision_score > self.vision_best {
                    self.vision_best = self.vision_score;
                    self.black_name = format!("Best: {}", self.vision_best);
                    self.flush_settings_if_dirty(false);
                }
                self.sound.play_victory();
                self.trigger_callout(
                    format!("TIME UP — SCORE {}", self.vision_score),
                    egui::Color32::from_rgb(255, 224, 118),
                );
                self.show_toast(format!(
                    "Vision Blitz Complete! Score: {} (Best: {})",
                    self.vision_score, self.vision_best
                ));
            }
        }
        if self.shake_amp > 0.001 {
            self.shake_amp *= (-11.0 * dt).exp();
        } else {
            self.shake_amp = 0.0;
        }

        // Dynamic Battlefield Weather Simulation (smooth transitions, battle escalation, lightning + thunder & ambient rain/wind!)
        let (t_rain, t_snow, t_mist, t_wind, storm_active) = match self.weather_mode {
            0 => {
                // Dynamic Battle Weather: Sunlit Opening -> Overcast Midgame -> Siege Rain (or Highland Snowfall on winter/frost/alpine realms!) -> Clears on Victory!
                if self.game_over_status().is_some() {
                    (0.0f32, 0.0f32, 0.0f32, 0.90f32, false)
                } else {
                    let piece_cnt = self.board.squares.iter().filter(|s| s.is_some()).count();
                    let captured_cnt = 32usize.saturating_sub(piece_cnt);
                    let in_check = self.board.in_check(self.board.side);
                    let theme_lower = THEMES[self.theme_idx % THEMES.len()]
                        .name
                        .to_ascii_lowercase();
                    let is_winter_realm = theme_lower.contains("frost")
                        || theme_lower.contains("winter")
                        || theme_lower.contains("alpine")
                        || theme_lower.contains("snow")
                        || theme_lower.contains("cyber");
                    if is_winter_realm {
                        if in_check || captured_cnt >= 14 {
                            (0.0, 0.92, 0.42, 1.85, false)
                        } else if captured_cnt >= 6 {
                            (0.0, 0.64, 0.30, 1.42, false)
                        } else if self.history.len() >= 10 || captured_cnt >= 2 {
                            (0.0, 0.32, 0.46, 1.12, false)
                        } else {
                            (0.0, 0.14, 0.0, 0.92, false)
                        }
                    } else if in_check || captured_cnt >= 14 {
                        (1.0, 0.0, 0.44, 2.15, true)
                    } else if captured_cnt >= 6 {
                        (0.76, 0.0, 0.30, 1.65, false)
                    } else if self.history.len() >= 10 || captured_cnt >= 2 {
                        (0.14, 0.0, 0.56, 1.18, false)
                    } else {
                        (0.0, 0.0, 0.0, 0.92, false)
                    }
                }
            }
            1 => (0.0, 0.0, 0.0, 0.90, false),   // Sunlit Clear
            2 => (0.12, 0.0, 0.78, 1.16, false), // Overcast Mist
            3 => (0.82, 0.0, 0.32, 1.68, false), // Siege Rain
            4 => (1.00, 0.0, 0.45, 2.20, true),  // Thunderstorm
            _ => (0.0, 1.00, 0.34, 1.35, false), // Highland Snowfall
        };
        let w_lerp = (dt * 0.72).min(1.0);
        self.weather_rain += (t_rain - self.weather_rain) * w_lerp;
        self.weather_snow += (t_snow - self.weather_snow) * w_lerp;
        self.weather_mist += (t_mist - self.weather_mist) * w_lerp;
        self.weather_wind += (t_wind - self.weather_wind) * w_lerp;

        if self.weather_flash > 0.004 {
            self.weather_flash *= (-8.8 * dt).exp();
        } else {
            self.weather_flash = 0.0;
        }
        if !storm_active {
            self.weather_thunder_delay = 0.0;
        } else if self.weather_thunder_delay > 0.0 {
            self.weather_thunder_delay -= dt;
            if self.weather_thunder_delay <= 0.0 {
                self.weather_thunder_delay = 0.0;
                if self.visual_mode != VisualMode::LichessFlat {
                    self.sound.play_thunder();
                }
            }
        }
        if storm_active && self.weather_rain > 0.78 && self.visual_mode != VisualMode::LichessFlat {
            self.weather_lightning_cd -= dt;
            if self.weather_lightning_cd <= 0.0 {
                self.weather_flash = 1.0;
                let pseudo = ((elapsed * 17.3).sin() * 0.5 + 0.5);
                self.weather_lightning_cd = 5.2 + pseudo * 6.8;
                self.weather_thunder_delay = 0.38 + pseudo * 0.55;
            }
        }
        if self.visual_mode != VisualMode::LichessFlat {
            self.weather_bed_timer -= dt;
            if self.weather_bed_timer <= 0.0 {
                self.weather_bed_timer = 2.15;
                if self.weather_rain > 0.22 {
                    self.sound.play_weather_scaled(SoundCue::RainBed, self.weather_rain * 0.44);
                } else if self.weather_snow > 0.22 || self.weather_mist > 0.38 {
                    let level = self.weather_snow.max(self.weather_mist * 0.85);
                    self.sound.play_weather_scaled(SoundCue::WindBed, level * 0.36);
                }
            }
        }
        if CAM_PRESETS[self.cam_preset_idx].auto_orbit
            && !self.cam_locked
            && self.visual_mode != VisualMode::LichessFlat
        {
            self.cam_yaw += dt * 0.24;
        }

        // Periodic dirty-diff settings auto-save + automatic archival of completed games!
        self.save_check_timer += clock_dt;
        if self.save_check_timer >= 1.5 {
            self.save_check_timer = 0.0;
            self.flush_settings_if_dirty(false);
        }
        if !self.archived_current_game
            && self.history.len() >= 2
            && matches!(
                self.game_mode,
                GameMode::VsAi | GameMode::Local2P | GameMode::LichessOnline
            )
        {
            if let Some(reason) = self.game_over_status() {
                self.archive_current_game(&reason);
            }
        }

        // Clocks tick in live timed games (and in active LichessOnline games after move 1!)
        let eff_clock_base = self.active_clock_base_sec();
        if eff_clock_base > 0.0
            && self.game_over_status().is_none()
            && !self.is_reviewing()
            && (matches!(self.game_mode, GameMode::VsAi | GameMode::Local2P)
                || (self.is_online_active() && self.history.len() >= 2))
        {
            if self.board.side == Color::White {
                let prev = self.white_time;
                self.white_time = (self.white_time - clock_dt).max(0.0);
                let is_human = self.game_mode == GameMode::Local2P || self.player_color == Color::White;
                if is_human && self.white_time > 0.0 && self.white_time <= 30.0
                    && (prev.ceil() as i32) != (self.white_time.ceil() as i32)
                {
                    self.sound.play_low_clock();
                }
            } else {
                let prev = self.black_time;
                self.black_time = (self.black_time - clock_dt).max(0.0);
                let is_human = self.game_mode == GameMode::Local2P || self.player_color == Color::Black;
                if is_human && self.black_time > 0.0 && self.black_time <= 30.0
                    && (prev.ceil() as i32) != (self.black_time.ceil() as i32)
                {
                    self.sound.play_low_clock();
                }
            }
        }

        // Tick down OpponentGone claim-victory countdown when opponent disconnects online
        if self.online_opponent_gone {
            if let Some(secs) = self.online_claim_win_secs.as_mut() {
                if *secs > 0 {
                    self.online_claim_accum += clock_dt;
                    while self.online_claim_accum >= 1.0 && *secs > 0 {
                        self.online_claim_accum -= 1.0;
                        *secs -= 1;
                    }
                }
            }
        }

        // Cinema Classics auto-playback!
        if self.game_mode == GameMode::Cinema && self.cinema_playing && self.move_anims.is_empty() {
            self.cinema_timer -= clock_dt * self.cinema_speed;
            if self.cinema_timer <= 0.0 {
                let cg = &CINEMA_GAMES[self.cinema_idx % CINEMA_GAMES.len()];
                if self.cinema_step < cg.moves.len() {
                    let san = cg.moves[self.cinema_step];
                    self.cinema_step += 1;
                    if let Some(mv) = self.board.parse_san(san) {
                        self.execute_move(mv, true);
                    }
                    self.cinema_timer = 1.05;
                } else {
                    self.cinema_playing = false;
                    self.show_toast(format!("Cinema Complete: {}", cg.title));
                }
            }
        }

        // Poll async Deep Coach Game Review messages
        while let Ok(rmsg) = self.review_rx.try_recv() {
            match rmsg {
                ReviewMsg::Progress(cur, tot) => {
                    self.review_progress = (cur, tot);
                }
                ReviewMsg::Done(report) => {
                    self.review_running = false;
                    self.eval_history = report.eval_curve.clone();
                    let toast = format!(
                        "Coach Review Ready! Agatha {:.1}% (~{}) vs Mason {:.1}% (~{})",
                        report.white_acc, report.white_est_elo, report.black_acc, report.black_est_elo
                    );
                    self.game_review = Some(report);
                    self.show_toast(toast);
                }
            }
        }

        // Poll async Native Rust AI & Multi-PV results
        while let Ok(reply) = self.ai_rx.try_recv() {
            if reply.is_multi_pv {
                self.multi_pv = reply.multi_pv;
                self.eval_cp = reply.eval_cp;
                continue;
            }
            self.ai_thinking = false;
            self.eval_cp = reply.eval_cp;
            if reply.is_hint {
                self.hint_move = reply.mv;
                if let Some(m) = reply.mv {
                    self.show_toast(format!("Best Move Hint: {}", self.board.move_to_san(m)));
                }
            } else if let Some(m) = reply.mv {
                if (self.game_mode == GameMode::VsAi && self.board.side != self.player_color)
                    || self.game_mode == GameMode::Sandbox
                {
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
                LichessEvent::TvFeatured {
                    white,
                    black,
                    white_title,
                    black_title,
                    white_elo,
                    black_elo,
                    fen,
                    wc,
                    bc,
                } => {
                    self.white_name = if white_title.is_empty() {
                        white
                    } else {
                        format!("{white_title} {white}")
                    };
                    self.black_name = if black_title.is_empty() {
                        black
                    } else {
                        format!("{black_title} {black}")
                    };
                    self.white_elo = white_elo;
                    self.black_elo = black_elo;
                    if wc.is_some() || bc.is_some() {
                        let w_s = wc.unwrap_or(0) as f32;
                        let b_s = bc.unwrap_or(0) as f32;
                        self.white_time = w_s;
                        self.black_time = b_s;
                        self.tv_clock_base = w_s.max(b_s).max(60.0);
                    } else {
                        self.tv_clock_base = 0.0;
                    }
                    if let Some(b) = Board::from_fen(&fen) {
                        self.board = b;
                        self.review_ply = None;
                        self.last_move = None;
                        self.fen_input = fen;
                        self.shadow_dirty = true;
                        self.show_toast("Lichess TV Live Connected!");
                    }
                }
                LichessEvent::TvMove {
                    fen,
                    last_move,
                    wc,
                    bc,
                } => {
                    if let Some(w_s) = wc {
                        self.white_time = w_s as f32;
                        self.tv_clock_base = self.tv_clock_base.max(self.white_time).max(60.0);
                    }
                    if let Some(b_s) = bc {
                        self.black_time = b_s as f32;
                        self.tv_clock_base = self.tv_clock_base.max(self.black_time).max(60.0);
                    }
                    if let Some(b) = Board::from_fen(&fen) {
                        self.board = b;
                        self.review_ply = None;
                        self.fen_input = fen;
                        self.last_move = last_move.and_then(|s| {
                            if s.len() >= 4 {
                                Some((
                                    crate::chess_core::parse_sq(&s[0..2])?,
                                    crate::chess_core::parse_sq(&s[2..4])?,
                                ))
                            } else {
                                None
                            }
                        });
                        self.shadow_dirty = true;
                        self.sound.play_move();
                    }
                }
                LichessEvent::DailyPuzzle {
                    id,
                    rating,
                    fen,
                    solution_uci,
                    themes,
                } => {
                    if let Some(b) = Board::from_fen(&fen) {
                        self.lichess.stop_tv();
                        self.lichess.stop_game_stream();
                        self.online_game_id = None;
                        self.online_status.clear();
                        self.game_mode = GameMode::Puzzle;
                        self.board = b;
                        self.history.clear();
                        self.redo_stack.clear();
                        self.captured_by_white.clear();
                        self.captured_by_black.clear();
                        self.move_anims.clear();
                        self.knockbacks.clear();
                        self.arrows.clear();
                        self.last_move = None;
                        self.selected_sq = None;
                        self.legal_for_selected.clear();
                        self.hint_move = None;
                        self.pending_promo = None;
                        self.pending_confirm = None;
                        self.premove = None;
                        self.resigned_winner = None;
                        self.drawn_by_agreement = false;
                        self.eval_cp = self.board.evaluate_cp();
                        self.eval_history = vec![self.eval_cp];
                        self.game_review = None;
                        self.review_running = false;
                        self.review_ply = None;
                        self.retry_mistake = None;
                        if let Ok(mut ctx) = self.search_ctx.lock() {
                            ctx.clear_for_new_game();
                        }
                        self.player_color = self.board.side;
                        self.orientation = self.board.side;
                        self.apply_cam_preset(self.cam_preset_idx);
                        self.puzzle_title = format!("Lichess Daily #{id}");
                        self.puzzle_rating = rating;
                        self.puzzle_sol = solution_uci;
                        self.puzzle_step = 0;
                        self.puzzle_revealed = false;
                        self.white_name = self.puzzle_title.clone();
                        self.black_name = format!("{rating} · {themes}");
                        self.fen_input = fen;
                        self.shadow_dirty = true;
                        self.show_toast(format!("Lichess Daily Puzzle ({rating}) Loaded!"));
                    }
                }
                LichessEvent::OpeningBook {
                    opening_name,
                    moves,
                } => {
                    if let Some(name) = opening_name {
                        if !name.is_empty() {
                            self.opening_name = name;
                        }
                    }
                    self.book_moves = moves;
                }
                LichessEvent::ChallengeCreated { game_id, url } => {
                    if !game_id.is_empty() {
                        self.join_online_game(game_id);
                    } else {
                        self.show_toast(format!("Lichess Game Created: {url}"));
                    }
                }
                LichessEvent::OAuthToken(tok) => {
                    self.lichess_token_input = tok.clone();
                    self.lichess.verify_token(tok);
                }
                LichessEvent::StreamStatus(st) => {
                    self.online_stream_status = st;
                }
                LichessEvent::Profile {
                    token,
                    id,
                    username,
                    blitz_elo,
                    rapid_elo,
                    classical_elo,
                    bullet_elo,
                } => {
                    self.lichess.set_verified_token(token.clone());
                    self.lichess_token_input = token;
                    self.lichess.user_id = Some(id);
                    self.lichess.username = Some(username.clone());
                    self.lichess.blitz_elo = blitz_elo;
                    self.lichess.rapid_elo = rapid_elo;
                    self.lichess.classical_elo = classical_elo;
                    self.lichess.bullet_elo = bullet_elo;
                    if !matches!(
                        self.game_mode,
                        GameMode::LichessTv | GameMode::LichessOnline
                    ) {
                        self.white_name = username.clone();
                        self.white_elo = rapid_elo.max(blitz_elo).max(bullet_elo);
                    }
                    self.lichess.start_event_stream();
                    self.lichess.fetch_ongoing_games();
                    self.lichess.fetch_following();
                    self.lichess.fetch_user_games(&username);
                    self.flush_settings_if_dirty(true);
                    self.show_toast(format!(
                        "Signed in to Lichess as {username} (Bullet {bullet_elo} · Blitz {blitz_elo} · Rapid {rapid_elo} · Classical {classical_elo})!"
                    ));
                }
                LichessEvent::OngoingGames(games) => {
                    self.online_ongoing = games;
                }
                LichessEvent::SeekStatus(active, msg) => {
                    self.online_seeking = active;
                    self.online_seek_status = msg.clone();
                    if !msg.is_empty() {
                        self.show_toast(msg);
                    }
                }
                LichessEvent::IncomingChallenge(ch) => {
                    let banner = format!(
                        "Challenge from {} ({}) — {}!",
                        ch.challenger, ch.rating, ch.time_control
                    );
                    self.online_challenges.retain(|c| c.id != ch.id);
                    self.online_challenges.push(ch);
                    self.sound.play_check();
                    self.show_toast(banner);
                }
                LichessEvent::ChallengeCanceled(cid) => {
                    self.online_challenges.retain(|c| c.id != cid);
                }
                LichessEvent::OnlineGameStart { game_id } => {
                    if self.online_game_id.as_deref() != Some(game_id.as_str()) {
                        self.join_online_game(game_id);
                    }
                }
                LichessEvent::OnlineGameFull {
                    game_id,
                    initial_fen,
                    rated,
                    speed,
                    white_id,
                    white_name,
                    white_rating,
                    black_id,
                    black_name,
                    black_rating,
                    clock_initial_ms,
                    clock_inc_ms,
                    moves,
                    wtime_ms,
                    btime_ms,
                    status,
                    winner,
                    wdraw,
                    bdraw,
                    wtakeback,
                    btakeback,
                } => {
                    if self.online_game_id.as_deref() == Some(game_id.as_str()) {
                        self.online_initial_fen = initial_fen;
                        self.online_rated = rated;
                        self.online_speed = speed;
                        self.white_name = format!("{white_name} ({white_rating})");
                        self.black_name = format!("{black_name} ({black_rating})");
                        self.white_elo = white_rating;
                        self.black_elo = black_rating;
                        self.online_clock_base_sec = (clock_initial_ms as f32) / 1000.0;
                        self.online_clock_inc_sec = (clock_inc_ms as f32) / 1000.0;
                        let my_id = self.lichess.user_id.as_deref().unwrap_or("");
                        self.player_color = if !my_id.is_empty() && black_id == my_id {
                            Color::Black
                        } else if !my_id.is_empty() && white_id == my_id {
                            Color::White
                        } else {
                            Color::White
                        };
                        self.online_opponent_username = if self.player_color == Color::White {
                            if !black_id.is_empty() {
                                black_name.clone()
                            } else {
                                String::new()
                            }
                        } else if !white_id.is_empty() {
                            white_name.clone()
                        } else {
                            String::new()
                        };
                        self.orientation = self.player_color;
                        self.apply_cam_preset(self.cam_preset_idx);
                        self.sync_online_state(
                            &moves, wtime_ms, btime_ms, status, winner, wdraw, bdraw, wtakeback,
                            btakeback, true,
                        );
                        self.show_toast(format!(
                            "Live Lichess {}: {} vs {}",
                            if rated { "Rated" } else { "Casual" },
                            white_name,
                            black_name
                        ));
                    }
                }
                LichessEvent::OnlineGameState {
                    game_id,
                    moves,
                    wtime_ms,
                    btime_ms,
                    status,
                    winner,
                    wdraw,
                    bdraw,
                    wtakeback,
                    btakeback,
                } => {
                    if self.online_game_id.as_deref() == Some(game_id.as_str()) {
                        self.sync_online_state(
                            &moves, wtime_ms, btime_ms, status, winner, wdraw, bdraw, wtakeback,
                            btakeback, false,
                        );
                    }
                }
                LichessEvent::OpponentGone {
                    gone,
                    claim_win_in_secs,
                } => {
                    self.online_opponent_gone = gone;
                    self.online_claim_win_secs = claim_win_in_secs;
                    self.online_claim_accum = 0.0;
                    if gone {
                        if claim_win_in_secs == Some(0) {
                            self.show_toast("Opponent left — tap Claim Victory in Match Controls!");
                        } else if let Some(s) = claim_win_in_secs {
                            self.show_toast(format!(
                                "Opponent disconnected — Claim Victory available in {s}s"
                            ));
                        } else {
                            self.show_toast("Opponent disconnected!");
                        }
                    } else {
                        self.show_toast("Opponent reconnected!");
                    }
                }
                LichessEvent::OnlineChat { game_id, msg } => {
                    if self.online_game_id.as_deref() == Some(game_id.as_str()) {
                        let is_other = self
                            .lichess
                            .username
                            .as_deref()
                            .map(|u| !u.eq_ignore_ascii_case(&msg.username))
                            .unwrap_or(true);
                        if is_other && msg.room == "player" {
                            self.show_toast(format!("{}: {}", msg.username, msg.text));
                        }
                        self.online_chat.push(msg);
                    }
                }
                LichessEvent::OnlineMoveRejected { uci, reason } => {
                    self.show_toast(format!("Lichess rejected {uci}: {reason}"));
                    if let Some(gid) = self.online_game_id.clone() {
                        self.lichess.start_game_stream(&gid);
                    }
                }
                LichessEvent::BroadcastList(list) => {
                    let n = list.len();
                    self.broadcasts = list;
                    self.show_toast(format!("Loaded {n} GM Broadcast tournaments!"));
                }
                LichessEvent::BroadcastGames { round_name, games } => {
                    let n = games.len();
                    self.broadcast_round_name = round_name.clone();
                    self.broadcast_games = games;
                    self.show_toast(format!("{round_name}: {n} broadcast games loaded"));
                }
                LichessEvent::CloudEval {
                    fen,
                    depth,
                    knodes,
                    pvs,
                } => {
                    self.cloud_eval = Some((fen, depth, knodes, pvs));
                }
                LichessEvent::UserArchive(games) => {
                    let n = games.len();
                    self.lichess_user_archive = games;
                    self.show_toast(format!("Synced {n} Lichess online games!"));
                }
                LichessEvent::FollowingList(list) => {
                    self.followed_players = list;
                }
                LichessEvent::Notice(msg) => self.show_toast(msg),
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
        let mut pending_landings: Vec<(Vec3, bool)> = Vec::new();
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
                pending_impacts.push((
                    a.captured_kind,
                    a.captured_color,
                    a.captured_pos,
                    (a.to - a.from).normalize_or_zero(),
                ));
            }
            if t >= 1.0 {
                let sq = a.dest_sq as usize;
                let is_heavy = a.kind == PieceKind::Knight
                    || a.kind == PieceKind::Rook
                    || a.style == MoveStyle::HeroicVault;
                pending_landings.push((a.to, is_heavy));
                self.tile_y_vel[sq] -= 1.85;
                self.shadow_dirty = true;
                self.move_anims.remove(i);
            }
        }
        for _ in 0..step_sounds {
            self.sound.play_step();
        }
        for (lpos, heavy) in pending_landings {
            let count = if heavy { 8 } else { 5 };
            for k in 0..count {
                let ang = (k as f32 / count as f32) * std::f32::consts::TAU + 0.31 * k as f32;
                let spd = if heavy { 1.35 } else { 0.85 } + (k % 3) as f32 * 0.18;
                self.sparks.push(SparkVfx {
                    pos: lpos + Vec3::new(0.0, 0.08, 0.0),
                    vel: Vec3::new(ang.cos() * spd, 0.65 + (k % 2) as f32 * 0.35, ang.sin() * spd),
                    color: [0.92, 0.84, 0.68],
                    scale: if heavy { 0.42 } else { 0.30 },
                    elapsed: 0.0,
                    duration: 0.28,
                });
            }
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

        let had_knockbacks = !self.knockbacks.is_empty();
        self.knockbacks.retain_mut(|k| {
            k.elapsed += dt;
            k.elapsed < k.duration
        });
        if had_knockbacks && self.knockbacks.is_empty() {
            self.shadow_dirty = true;
        }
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
        self.slash_bursts.retain_mut(|b| {
            b.elapsed += dt;
            b.elapsed < b.duration
        });

        // Build egui UI (including crisp 2D Lichess Vector Board & 3D/HD-2D projected overlays!)
        let (cfg_w, cfg_h) = match self.renderer.as_ref() {
            Some(r) => (r.config.width.max(1), r.config.height.max(1)),
            None => return,
        };
        let aspect = (cfg_w as f32) / (cfg_h as f32);
        let (vp_for_ui, _, _) = self.camera_matrices(aspect);
        let native_ppp = window.scale_factor() as f32;
        // Auto-apply touch-friendly UI zoom on high-DPI Android screens when winit reports 1.0 scale!
        let auto_zoom = if cfg!(target_os = "android") && native_ppp < 1.5 && cfg_w.min(cfg_h) >= 900 {
            (cfg_w.min(cfg_h) as f32 / 720.0).clamp(1.25, 2.25)
        } else {
            1.0
        };
        self.egui_ctx.set_zoom_factor(auto_zoom);
        let eff_ppp = native_ppp * auto_zoom;

        let raw_input = {
            let Some(egui_state) = self.egui_state.as_mut() else { return };
            egui_state.take_egui_input(&window)
        };
        let mut glass_panels: Vec<GlassPanelInstance> = Vec::with_capacity(24);
        let egui_ctx = self.egui_ctx.clone();
        let full_output = egui_ctx.run(raw_input, |ctx| {
            self.build_liquid_glass_ui(ctx, eff_ppp, vp_for_ui, &mut glass_panels);
        });
        let egui_wants_immediate = full_output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|v| v.repaint_delay.is_zero());
        if let Some(egui_state) = self.egui_state.as_mut() {
            egui_state.handle_platform_output(&window, full_output.platform_output);
        }
        let egui_tris = egui_ctx.tessellate(full_output.shapes, full_output.pixels_per_point);

        // Assemble GPU Draw Lists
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

        // Compute 64-bit board piece occupancy mask for real-time per-square Contact Ambient Occlusion!
        let mut occ_lo: u32 = 0;
        let mut occ_hi: u32 = 0;
        {
            let b_occ = self.displayed_board();
            for sq in 0..64u8 {
                if b_occ.squares[sq as usize].is_some()
                    && self.dragging_sq != Some(sq)
                    && (self.is_reviewing() || !self.move_anims.iter().any(|a| a.dest_sq == sq))
                {
                    if sq < 32 {
                        occ_lo |= 1u32 << sq;
                    } else {
                        occ_hi |= 1u32 << (sq - 32);
                    }
                }
            }
        }

        let theme_param = if self.visual_mode == VisualMode::LichessFlat {
            self.lichess_palette_idx as f32
        } else {
            self.theme_idx as f32
        };
        // Modulate valley fog smoothly with Overcast Mist, Siege Rain & Highland Snowfall
        let mut fog = theme.fog;
        let rain_f = self.weather_rain;
        let snow_f = self.weather_snow;
        let mist_f = self.weather_mist;
        fog[0] = fog[0] * (1.0 - rain_f * 0.50) + 0.14 * rain_f * 0.50;
        fog[1] = fog[1] * (1.0 - rain_f * 0.46) + 0.17 * rain_f * 0.46;
        fog[2] = fog[2] * (1.0 - rain_f * 0.38) + 0.23 * rain_f * 0.38;
        fog[0] = fog[0] * (1.0 - snow_f * 0.45) + 0.72 * snow_f * 0.45;
        fog[1] = fog[1] * (1.0 - snow_f * 0.45) + 0.78 * snow_f * 0.45;
        fog[2] = fog[2] * (1.0 - snow_f * 0.45) + 0.86 * snow_f * 0.45;
        fog[3] = fog[3] * (1.0 + mist_f * 0.92 + rain_f * 0.45 + snow_f * 0.48);

        let cam_u = CameraUniform {
            view_proj: vp.to_cols_array_2d(),
            inv_view_proj: inv_vp.to_cols_array_2d(),
            light_view_proj: light_vp.to_cols_array_2d(),
            cam_pos: [eye.x, eye.y, eye.z, 1.0],
            sun_dir: [sun_dir.x, sun_dir.y, sun_dir.z, 0.0],
            sky_top: theme.sky_top,
            sky_mid: theme.sky_mid,
            fog_col: fog,
            params: [elapsed, mode_f, aspect, theme_param],
            occ_mask: [occ_lo, occ_hi, 0, 0],
            weather: [self.weather_rain, self.weather_snow, self.weather_wind, self.weather_flash],
        };

        let mut lists = FrameDrawLists::new(cam_u);
        let is_lichess_2d = self.visual_mode == VisualMode::LichessFlat;
        let is_hd2d = self.visual_mode == VisualMode::Hd2D;
        lists.show_3d_board = !is_lichess_2d;
        lists.show_world = !is_lichess_2d && !is_hd2d;
        lists.hd2d_mode = is_hd2d;
        if !self.move_anims.is_empty()
            || self.dragging_sq.is_some()
            || !self.knockbacks.is_empty()
        {
            self.shadow_dirty = true;
        }
        lists.shadow_dirty = self.shadow_dirty;
        self.shadow_dirty = false;
        lists.glass_panels = glass_panels;

        if is_hd2d {
            // ==================== TRUE v4.3.0 SONGS OF CONQUEST HD-2D PIXEL-ART DIORAMA ====================
            let disp_board = self.displayed_board().clone();
            let cam_yaw = self.cam_yaw;
            let idle_f = ((elapsed * 2.1) as usize) & 1;
            let flame_f = ((elapsed * 7.0) as usize) & 3;
            let sh_uv = prop_shadow_uv();

            let piece_scale = |k: PieceKind| -> f32 {
                match k {
                    PieceKind::King => 1.24,
                    PieceKind::Queen => 1.15,
                    PieceKind::Bishop => 1.06,
                    PieceKind::Pawn => 0.94,
                    _ => 1.05,
                }
            };

            let mut sprites: Vec<(f32, SpriteInstance)> = Vec::with_capacity(96);
            let mut push_bb = |pos: Vec3, w_u: f32, h_u: f32, uv: [f32; 4], alpha: f32| {
                let d2 = (eye - pos).length_squared();
                sprites.push((
                    d2,
                    SpriteInstance {
                        pos_size: [pos.x, pos.y, pos.z, w_u],
                        params: [h_u, 0.0, cam_yaw, alpha],
                        uv_rect: uv,
                    },
                ));
            };

            // 1. Standing 64x88 Pixel-Art Warriors + Height-Responsive Dynamic Ground Shadows!
            for sq in 0..64u8 {
                let Some(p) = disp_board.squares[sq as usize] else { continue };
                if !self.is_reviewing() && self.move_anims.iter().any(|a| a.dest_sq == sq) {
                    continue;
                }
                let mut pos = sq_to_world(sq);
                pos.y = 0.01;
                if self.dragging_sq == Some(sq) {
                    pos = self.drag_world_pos;
                } else if self.selected_sq == Some(sq) {
                    pos.y += 0.18 + (elapsed * 5.2).sin() * 0.04;
                }
                let sc = piece_scale(p.kind);
                let hop_h = (pos.y - 0.01).max(0.0);
                let sh_shrink = (1.0 - hop_h * 0.24).clamp(0.48, 1.0);
                let sh_alpha = (0.94 - hop_h * 0.36).clamp(0.32, 0.94);
                lists.hd2d_shadows.push(SpriteInstance {
                    pos_size: [pos.x + 0.06, 0.015, pos.z - 0.04, 0.94 * sc * sh_shrink],
                    params: [0.68 * sc * sh_shrink, 1.0, 0.0, sh_alpha],
                    uv_rect: sh_uv,
                });
                push_bb(pos, 1.12 * sc, 1.54 * sc, warrior_uv(p.color, p.kind, idle_f), 1.0);
            }

            // 2. Actively Moving Warriors (Striding / Galloping + Height-Responsive Shadows) + Bracing Hit-Flash Defenders!
            if !self.is_reviewing() {
                for a in &self.move_anims {
                    let prog = (a.elapsed / a.duration.max(0.01)).min(1.0);
                    if let Some(ck) = a.captured_kind {
                        if !a.impact_fired {
                            let sc = piece_scale(ck);
                            lists.hd2d_shadows.push(SpriteInstance {
                                pos_size: [a.captured_pos.x + 0.06, 0.015, a.captured_pos.z - 0.04, 0.92 * sc],
                                params: [0.66 * sc, 1.0, 0.0, 0.90],
                                uv_rect: sh_uv,
                            });
                            // Crisp pre-impact white hit-flash on bracing defender right before strike!
                            let def_alpha = if prog > 0.54 {
                                2.0 + ((prog - 0.54) / 0.18).clamp(0.0, 1.0)
                            } else {
                                1.0
                            };
                            push_bb(
                                Vec3::new(a.captured_pos.x, 0.01, a.captured_pos.z),
                                1.12 * sc,
                                1.54 * sc,
                                warrior_uv(a.captured_color, ck, idle_f),
                                def_alpha,
                            );
                        }
                    }
                    let (pos, _, scale) = self.sample_anim_transform(a);
                    let stride_f = 2 + (((a.elapsed * 9.5) as usize) & 1);
                    let sc = piece_scale(a.kind) * scale.x;
                    let hop_h = (pos.y - 0.01).max(0.0);
                    let sh_shrink = (1.0 - hop_h * 0.28).clamp(0.42, 1.0);
                    let sh_alpha = (0.90 - hop_h * 0.42).clamp(0.24, 0.90);
                    lists.hd2d_shadows.push(SpriteInstance {
                        pos_size: [pos.x + 0.06, 0.015, pos.z - 0.04, 0.94 * sc * sh_shrink],
                        params: [0.68 * sc * sh_shrink, 1.0, 0.0, sh_alpha],
                        uv_rect: sh_uv,
                    });
                    push_bb(pos, 1.12 * sc, 1.54 * sc, warrior_uv(a.color, a.kind, stride_f), 1.0);
                }
            }

            // 3. DOUBLED Songs of Conquest Surrounding Pixel-Art Diorama Props!
            // Agatha Western Gatehouse Keep (South) & Mason Ottoman Palace (North)
            // South Keep & Arch Gate positioned cleanly south of A-H rim so all 8 file plaques remain 100% unobstructed!
            push_bb(Vec3::new(0.0, 0.0, 10.1), 4.2, 6.2, prop_castle_w_uv(), 1.0);
            push_bb(Vec3::new(0.0, 0.0, -9.2), 4.2, 6.2, prop_castle_b_uv(), 1.0);
            push_bb(Vec3::new(0.0, 0.0, 8.45), 2.6, 2.55, prop_arch_gate_w_uv(), 1.0);
            push_bb(Vec3::new(0.0, 0.0, -6.95), 2.8, 2.85, prop_arch_gate_b_uv(), 1.0);
            // 4 Towering Stone Siege Watchtowers flanking the Agatha & Mason Keeps!
            for (wx, wz, is_w) in [
                (-4.6f32, 8.6f32, true), (4.6, 8.6, true),
                (-4.6, -8.6, false), (4.6, -8.6, false),
            ] {
                let uv = if is_w { prop_watchtower_w_uv() } else { prop_watchtower_b_uv() };
                push_bb(Vec3::new(wx, 0.0, wz), 2.2, 4.4, uv, 1.0);
            }
            // 4 Corner Animated Pixel Brazier Flames + Pulsing Pixel-Dithered Torchlight Ground Glows!
            let torch_pulse = 0.80 + (elapsed * 6.5).sin() * 0.14;
            for (fx, fz) in [(-4.72f32, -4.72f32), (4.72, -4.72), (-4.72, 4.72), (4.72, 4.72)] {
                lists.hd2d_shadows.push(SpriteInstance {
                    pos_size: [fx, 0.018, fz, 2.75],
                    params: [2.75, 1.0, 0.0, torch_pulse],
                    uv_rect: ov_torch_glow_uv(),
                });
                push_bb(Vec3::new(fx, 0.0, fz), 1.18, 1.76, prop_flame_uv(flame_f), 1.0);
            }
            // 4 Glowing Animated 2-Frame War-Camp Campfires + Warm Hearth Glow Pools!
            let fire_f = ((elapsed * 5.5) as usize) & 1;
            for (ci, &(cx, cz)) in [(-5.4f32, 6.5f32), (5.4, 6.5), (-5.4, -6.5), (5.4, -6.5)].iter().enumerate() {
                lists.hd2d_shadows.push(SpriteInstance {
                    pos_size: [cx, 0.016, cz, 2.20],
                    params: [2.20, 1.0, 0.0, torch_pulse * 0.85],
                    uv_rect: ov_torch_glow_uv(),
                });
                push_bb(Vec3::new(cx, 0.0, cz), 1.15, 1.30, prop_campfire_uv(fire_f ^ (ci & 1)), 1.0);
            }
            // 8 Sharpened Timber Siege Palisades guarding the East & West approaches!
            for (px, pz) in [
                (-6.8f32, -3.2f32), (-6.8, -0.4), (-6.8, 0.8), (-6.8, 3.2),
                ( 6.8, -3.2), ( 6.8, -0.4), ( 6.8, 0.8), ( 6.8, 3.2),
            ] {
                push_bb(Vec3::new(px, 0.0, pz), 1.65, 1.65, prop_palisade_uv(), 1.0);
            }
            // 4 Flanking Live-Fluttering Agatha & Mason War-Banners (2-Frame Wind Wave!)
            let ban_f = ((elapsed * 3.4) as usize) & 1;
            for (bi, &(bx, bz, is_w)) in [
                (-5.6f32, 3.6f32, true),
                (5.6, 3.6, true),
                (-5.6, -3.6, false),
                (5.6, -3.6, false),
            ].iter().enumerate() {
                let bf = ban_f ^ (bi & 1);
                let uv = if is_w { prop_banner_w_uv(bf) } else { prop_banner_b_uv(bf) };
                push_bb(Vec3::new(bx, 0.0, bz), 1.25, 2.50, uv, 1.0);
            }
            // 8 Wrought-Iron Medieval Courtyard Lantern Posts lining the Causeways with Warm Flickering Glow Pools!
            for &(lx, lz) in &[
                (-1.65f32, 5.85f32), (1.65, 5.85), (-1.65, -5.85), (1.65, -5.85),
                (-5.65, 0.95), (5.65, 0.95), (-5.65, -0.95), (5.65, -0.95),
            ] {
                lists.hd2d_shadows.push(SpriteInstance {
                    pos_size: [lx, 0.017, lz, 1.75],
                    params: [1.75, 1.0, 0.0, torch_pulse * 0.62],
                    uv_rect: ov_torch_glow_uv(),
                });
                push_bb(Vec3::new(lx, 0.0, lz), 0.72, 1.68, prop_lantern_post_uv(), 1.0);
            }
            // 4 Glowing Cyan Runestone Obelisks flanking the East & West arena approaches!
            for (rx, rz) in [(-6.1f32, -1.8f32), (-6.1, 1.8), (6.1, -1.8), (6.1, 1.8)] {
                push_bb(Vec3::new(rx, 0.0, rz), 1.48, 2.20, prop_runestone_uv(), 1.0);
            }
            // 4 Medieval Siege Trebuchets overlooking Agatha & Mason flanks!
            for (tx, tz) in [(-7.6f32, 4.8f32), (7.6, 4.8), (-7.6, -4.8), (7.6, -4.8)] {
                push_bb(Vec3::new(tx, 0.0, tz), 2.55, 3.05, prop_trebuchet_uv(), 1.0);
            }
            // 4 War-Camp Pavilions (Agatha South & Mason North)
            for (tx, tz, is_w) in [
                (-6.6f32, 7.6f32, true),
                (6.6, 7.6, true),
                (-6.6, -7.6, false),
                (6.6, -7.6, false),
            ] {
                let uv = if is_w { prop_tent_w_uv() } else { prop_tent_b_uv() };
                push_bb(Vec3::new(tx, 0.0, tz), 2.2, 2.9, uv, 1.0);
            }
            // 18 Lush Songs-of-Conquest Pine & Sunlit Oak Trees ringing the clearing!
            for (idx, (px, pz, sc)) in [
                (-9.0f32, -5.8f32, 1.15f32), (-9.6, -2.0, 1.05), (-9.2, 2.2, 1.22), (-8.8, 6.0, 1.08),
                ( 9.0, -5.8, 1.15), ( 9.6, -2.0, 1.05), ( 9.2, 2.2, 1.22), ( 8.8, 6.0, 1.08),
                (-3.0, -10.2, 1.12), ( 3.0, -10.2, 1.12), (-3.0, 10.2, 1.12), ( 3.0, 10.2, 1.12),
                (-7.8, -8.6, 1.08), ( 7.8, -8.6, 1.08), (-7.8, 8.6, 1.08), ( 7.8, 8.6, 1.08),
                (-10.2, 0.0, 1.15), ( 10.2, 0.0, 1.15),
            ]
            .iter()
            .enumerate()
            {
                let is_oak = idx % 2 == 1;
                if is_oak {
                    push_bb(Vec3::new(*px, 0.0, *pz), 2.2 * sc, 2.95 * sc, prop_oak_uv(), 1.0);
                } else {
                    push_bb(Vec3::new(*px, 0.0, *pz), 2.1 * sc, 3.15 * sc, prop_pine_uv(), 1.0);
                }
            }

            // v6.0 GRAND CITADEL HD-2D LIVING WORLD LANDMARKS!
            // 2 Gently Bobbing War-Galleys floating in the East & West Shimmering Moat!
            let ship_bob_e = (elapsed * 2.1).sin() * 0.07;
            let ship_bob_w = (elapsed * 2.1 + 1.9).sin() * 0.07;
            push_bb(Vec3::new( 8.15, ship_bob_e, -2.4), 2.45, 2.15, prop_galley_w_uv(), 1.0);
            push_bb(Vec3::new(-8.15, ship_bob_w,  2.4), 2.45, 2.15, prop_galley_b_uv(), 1.0);
            // 4 Carved Heraldic Knight & Warlord Statues flanking the North & South Causeway Gates!
            for (sx, sz, is_w) in [
                (-2.05f32, 6.95f32, true), (2.05, 6.95, true),
                (-2.05, -6.55, false), (2.05, -6.55, false),
            ] {
                let uv = if is_w { prop_statue_w_uv() } else { prop_statue_b_uv() };
                push_bb(Vec3::new(sx, 0.0, sz), 1.12, 2.12, uv, 1.0);
            }
            // 2 Spinning Animated Medieval Windmills on the Southern Highland Meadows + 2 Village Stone Wishing-Wells!
            let mill_f = ((elapsed * 2.4) as usize) & 1;
            push_bb(Vec3::new(-9.6, 0.0, 7.6), 2.45, 3.35, prop_windmill_uv(mill_f), 1.0);
            push_bb(Vec3::new( 9.6, 0.0, 7.6), 2.45, 3.35, prop_windmill_uv(mill_f ^ 1), 1.0);
            push_bb(Vec3::new(-7.4, 0.0, 5.8), 1.15, 1.28, prop_stone_well_uv(), 1.0);
            push_bb(Vec3::new( 7.4, 0.0, 5.8), 1.15, 1.28, prop_stone_well_uv(), 1.0);
            // 2 Agatha Stone Cottages (South) & 2 Glowing Mason Iron Smithy Forges (North)!
            for (cx, cz, is_w) in [
                (-8.6f32, 4.2f32, true), (8.6, 4.2, true),
                (-8.6, -4.2, false), (8.6, -4.2, false),
            ] {
                let uv = if is_w { prop_cottage_w_uv() } else { prop_cottage_b_uv() };
                push_bb(Vec3::new(cx, 0.0, cz), 2.15, 2.15, uv, 1.0);
                if !is_w {
                    lists.hd2d_shadows.push(SpriteInstance {
                        pos_size: [cx, 0.017, cz + 0.4, 2.1],
                        params: [2.1, 1.0, 0.0, torch_pulse * 0.72],
                        uv_rect: ov_torch_glow_uv(),
                    });
                }
            }
            // 4 Medieval Armory Weapon & Shield Racks beside the War-Camp Pavilions!
            for (rx, rz) in [(-5.4f32, 5.2f32), (5.4, 5.2), (-5.4, -5.2), (5.4, -5.2)] {
                push_bb(Vec3::new(rx, 0.0, rz), 1.25, 1.25, prop_weapon_rack_uv(), 1.0);
            }
            // 2 Mystical Levitating Arcane Crystal Shrines pulsing softly in the outer East & West glades!
            let shrine_bob = (elapsed * 2.8).sin() * 0.06;
            push_bb(Vec3::new(-9.6, shrine_bob, -0.2), 1.55, 2.38, prop_crystal_shrine_uv(), 1.0);
            push_bb(Vec3::new( 9.6, -shrine_bob, 0.2), 1.55, 2.38, prop_crystal_shrine_uv(), 1.0);
            // 8 Mossy Granite Boulder & Blooming Wildflower Clusters dotting the meadow clearing!
            for (bx, bz) in [
                (-6.2f32, 8.8f32), (6.2, 8.8), (-6.2, -8.8), (6.2, -8.8),
                (-7.2, 1.4), (7.2, -1.4), (-3.8, 7.6), (3.8, -7.6),
            ] {
                push_bb(Vec3::new(bx, 0.0, bz), 1.28, 1.02, prop_boulder_flowers_uv(), 1.0);
            }
            // 6 Animated Flapping Pixel-Art Hawks gliding smoothly over the twilight clearing!
            for b in 0..6u32 {
                let fb = b as f32;
                let ang = elapsed * (0.28 + (b % 3) as f32 * 0.06) + fb * 1.047;
                let rx = 7.4 + (b % 2) as f32 * 2.6;
                let rz = 6.2 + ((b + 1) % 2) as f32 * 2.8;
                let by = 3.4 + (elapsed * 1.4 + fb).sin() * 0.35 + (b % 3) as f32 * 0.55;
                let flap = ((elapsed * 6.5 + fb * 1.7) as usize) & 1;
                push_bb(Vec3::new(ang.cos() * rx, by, ang.sin() * rz), 0.92, 0.62, prop_bird_uv(flap), 0.95);
            }
            // 6 Fluttering Golden & Cyan Meadow Butterflies dancing over the wildflower clearings!
            for bi in 0..6u32 {
                let fb = bi as f32;
                let a = elapsed * (0.45 + (bi % 3) as f32 * 0.08) + fb * 1.05;
                let bx = a.cos() * (6.2 + (bi % 2) as f32 * 1.6);
                let bz = a.sin() * (5.6 + ((bi + 1) % 2) as f32 * 1.8);
                let by = 0.65 + (elapsed * 3.8 + fb * 2.1).sin().abs() * 0.45;
                let bf = ((elapsed * 9.5 + fb) as usize) & 1;
                push_bb(Vec3::new(bx, by, bz), 0.36, 0.36, prop_butterfly_uv(bf), 0.95);
            }

            // Drifting Golden Sun-Fireflies + Warm Rising Castle Brazier Embers floating over the HD-2D Clearing!
            for k in 0..16u32 {
                let fk = k as f32;
                let ang = fk * 2.399 + elapsed * (0.18 + (k % 3) as f32 * 0.05);
                let rad = 3.8 + (fk * 1.7 % 4.6);
                let y = 0.45 + ((elapsed * (0.45 + (k % 4) as f32 * 0.12) + fk * 0.7) % 2.4);
                let fade = (y / 0.5).min(1.0) * ((2.85 - y) / 0.8).clamp(0.0, 1.0);
                lists.vfx_orbs.push(InstanceRaw::from_mat4(
                    Mat4::from_scale_rotation_translation(
                        Vec3::splat(0.24 + (k % 3) as f32 * 0.08),
                        Quat::IDENTITY,
                        Vec3::new(ang.cos() * rad, y, ang.sin() * rad),
                    ),
                    [1.0, 0.84, 0.36, 0.65 * fade],
                ));
            }
            for (bi, &(fx, fz)) in [(-4.72f32, -4.72f32), (4.72, -4.72), (-4.72, 4.72), (4.72, 4.72)].iter().enumerate() {
                for e in 0..3u32 {
                    let phase = (elapsed * (0.85 + e as f32 * 0.22) + bi as f32 * 0.9 + e as f32 * 0.37) % 1.0;
                    let drift_x = (elapsed * 1.8 + e as f32 * 2.1 + bi as f32).sin() * 0.32 * phase;
                    let drift_z = (elapsed * 1.4 + e as f32 * 1.7).cos() * 0.26 * phase;
                    let y = 1.15 + phase * 2.45;
                    let alpha = (phase * 4.0).min(1.0) * (1.0 - phase) * 0.85;
                    lists.vfx_orbs.push(InstanceRaw::from_mat4(
                        Mat4::from_scale_rotation_translation(
                            Vec3::splat(0.18 * (1.0 - phase * 0.45)),
                            Quat::IDENTITY,
                            Vec3::new(fx + drift_x, y, fz + drift_z),
                        ),
                        [1.0, 0.48 + (1.0 - phase) * 0.32, 0.14, alpha],
                    ));
                }
            }

            // 3B. HD-2D Knockback Tumbling Captured Warriors (with Hit-Flash & Ground Shadow!) + Pixel Capture Slash Bursts!
            for k in &self.knockbacks {
                let t = (k.elapsed / k.duration).min(1.0);
                let e = 1.0 - (1.0 - t).powi(2);
                let hop_y = (t * PI).sin() * 1.10;
                let pos = k.start + k.dir * (e * 1.45) + Vec3::Y * hop_y;
                let sc = piece_scale(k.kind) * (1.0 - t * 0.45);
                let sh_shrink = (1.0 - hop_y * 0.30).clamp(0.35, 1.0);
                lists.hd2d_shadows.push(SpriteInstance {
                    pos_size: [pos.x + 0.06, 0.015, pos.z - 0.04, 0.88 * sc * sh_shrink],
                    params: [0.62 * sc * sh_shrink, 1.0, 0.0, (1.0 - t) * 0.65],
                    uv_rect: sh_uv,
                });
                let kb_alpha = if t < 0.34 {
                    2.0 + (1.0 - t / 0.34)
                } else {
                    (1.0 - t).max(0.1)
                };
                push_bb(pos, 1.12 * sc, 1.54 * sc, warrior_uv(k.color, k.kind, 2), kb_alpha);
            }
            for sb in &self.slash_bursts {
                let t = (sb.elapsed / sb.duration).min(1.0);
                let sz = 1.25 + t * 1.05;
                push_bb(sb.pos + Vec3::Y * 0.55, sz, sz, ov_slash_burst_uv(), (1.0 - t * 0.82).max(0.08));
            }

            // Sort upright pixel-art billboards back-to-front for razor-clean overlap!
            sprites.sort_by(|a, b| b.0.total_cmp(&a.0));
            lists.hd2d_sprites = sprites.into_iter().map(|(_, s)| s).collect();

            // 4. Exact v4.3.0 Pixel-Art Ground Overlays (Last Move Brackets, Golden Rune, Emerald Gems, Crossed Capture Swords, Check Sigil!)
            if let Some((lf, lt)) = self.last_move {
                for sq in [lf, lt] {
                    let p = sq_to_world(sq);
                    lists.hd2d_shadows.push(SpriteInstance {
                        pos_size: [p.x, 0.020, p.z, 0.98],
                        params: [0.98, 1.0, 0.0, 0.92],
                        uv_rect: ov_last_move_uv(),
                    });
                }
            }
            if let Some(hm) = self.hint_move {
                for sq in [hm.from, hm.to] {
                    let p = sq_to_world(sq);
                    lists.hd2d_shadows.push(SpriteInstance {
                        pos_size: [p.x, 0.022, p.z, 0.96],
                        params: [0.96, 1.0, 0.0, 0.88],
                        uv_rect: ov_selection_rune_uv(),
                    });
                }
            }
            if let Some(sel) = self.selected_sq {
                let sp = sq_to_world(sel);
                let rune_sz = 1.04 + (elapsed * 4.2).sin() * 0.05;
                lists.hd2d_shadows.push(SpriteInstance {
                    pos_size: [sp.x, 0.024, sp.z, rune_sz],
                    params: [rune_sz, 1.0, 0.0, 0.98],
                    uv_rect: ov_selection_rune_uv(),
                });
                for mv in &self.legal_for_selected {
                    let tp = sq_to_world(mv.to);
                    if mv.captured.is_some() || mv.is_en_passant {
                        lists.hd2d_shadows.push(SpriteInstance {
                            pos_size: [tp.x, 0.026, tp.z, 0.96],
                            params: [0.96, 1.0, 0.0, 0.98],
                            uv_rect: ov_capture_swords_uv(),
                        });
                    } else {
                        let gsz = 0.56 + (elapsed * 5.0).sin() * 0.04;
                        lists.hd2d_shadows.push(SpriteInstance {
                            pos_size: [tp.x, 0.025, tp.z, gsz],
                            params: [gsz, 1.0, 0.0, 0.96],
                            uv_rect: ov_legal_gem_uv(),
                        });
                    }
                }
            }
            if let Some((pf, pt)) = self.premove {
                for sq in [pf, pt] {
                    lists.vfx_squares.push(InstanceRaw::from_mat4(
                        Mat4::from_translation(sq_to_world(sq) + Vec3::Y * 0.021),
                        [0.64, 0.34, 0.96, 0.44],
                    ));
                }
            }
            if disp_board.in_check(disp_board.side) {
                if let Some(ksq) = disp_board.king_square(disp_board.side) {
                    let kp = sq_to_world(ksq);
                    let csz = 1.06 + (elapsed * 8.0).sin() * 0.08;
                    lists.hd2d_shadows.push(SpriteInstance {
                        pos_size: [kp.x, 0.027, kp.z, csz],
                        params: [csz, 1.0, 0.0, 0.98],
                        uv_rect: ov_check_sigil_uv(),
                    });
                }
            }
            if self.show_heatmap {
                for sq in 0..64u8 {
                    let wa = disp_board.is_square_attacked(sq, Color::White);
                    let ba = disp_board.is_square_attacked(sq, Color::Black);
                    let col = match (wa, ba) {
                        (true, false) => Some([0.22, 0.58, 1.0, 0.22]),
                        (false, true) => Some([1.0, 0.22, 0.26, 0.22]),
                        (true, true) => Some([0.78, 0.38, 1.0, 0.24]),
                        _ => None,
                    };
                    if let Some(c) = col {
                        lists.vfx_squares.push(InstanceRaw::from_mat4(
                            Mat4::from_translation(sq_to_world(sq) + Vec3::Y * 0.012),
                            c,
                        ));
                    }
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
            // HD-2D Dynamic Weather Precipitation (Crisp Slanted Rain Streaks & Drifting Highland Snowflakes!)
            if self.weather_rain > 0.16 {
                let count = ((self.weather_rain * 92.0) as u32).clamp(18, 92);
                let tilt = Quat::from_rotation_z(-0.14 * self.weather_wind);
                for r_i in 0..count {
                    let f = r_i as f32;
                    let sx = ((f * 73.13).sin() * 43758.5453).abs().fract() * 16.0 - 8.0;
                    let sz = ((f * 41.77).cos() * 23421.631).abs().fract() * 16.0 - 8.0;
                    let fall = (elapsed * (1.65 + (r_i % 5) as f32 * 0.18) + f * 0.193) % 1.0;
                    let y = 10.5 * (1.0 - fall);
                    let x = sx + fall * 1.45 * self.weather_wind;
                    lists.vfx_orbs.push(InstanceRaw::from_mat4(
                        Mat4::from_scale_rotation_translation(
                            Vec3::new(0.055, 1.45, 0.055),
                            tilt,
                            Vec3::new(x, y, sz),
                        ),
                        [0.64, 0.80, 0.98, 0.34 * self.weather_rain],
                    ));
                }
            } else if self.weather_snow > 0.16 {
                let count = ((self.weather_snow * 96.0) as u32).clamp(20, 96);
                for s_i in 0..count {
                    let f = s_i as f32;
                    let sx = ((f * 61.37).sin() * 31337.13).abs().fract() * 17.0 - 8.5;
                    let sz = ((f * 29.83).cos() * 19283.71).abs().fract() * 17.0 - 8.5;
                    let fall = (elapsed * (0.18 + (s_i % 4) as f32 * 0.035) + f * 0.137) % 1.0;
                    let y = 9.5 * (1.0 - fall);
                    let sway = (elapsed * 1.6 + f * 1.3).sin() * 0.55;
                    lists.vfx_orbs.push(InstanceRaw::from_mat4(
                        Mat4::from_scale_rotation_translation(
                            Vec3::splat(0.22 + (s_i % 3) as f32 * 0.06),
                            Quat::IDENTITY,
                            Vec3::new(sx + sway + fall * 1.2 * self.weather_wind, y, sz),
                        ),
                        [0.92, 0.96, 1.0, 0.72 * self.weather_snow],
                    ));
                }
            }
        } else if !is_lichess_2d {
            let disp_board = self.displayed_board().clone();

            // 1. 64 Beveled Marble Tiles
            for sq in 0..64u8 {
                let f = sq_file(sq);
                let r = sq_rank(sq);
                let is_light = (f + r) % 2 == 1;
                let pos = Vec3::new(f as f32 - 3.5, self.tile_y_off[sq as usize], 3.5 - r as f32);
                let tint = if is_light {
                    theme.light_tint
                } else {
                    theme.dark_tint
                };
                let inst = InstanceRaw::from_mat4(
                    Mat4::from_translation(pos),
                    [tint[0], tint[1], tint[2], 1.0],
                );
                if is_light {
                    lists.light_tiles.push(inst);
                } else {
                    lists.dark_tiles.push(inst);
                }
            }

            // 2. Standing Pieces (8-Bone GPU Skeletal Idle Breathing, Alert Head Scan, Selected Salute, Check Guard & Victory Flourish!)
            let in_check_king_sq = if disp_board.in_check(disp_board.side) {
                disp_board.king_square(disp_board.side)
            } else {
                None
            };
            let checkmate_winner = match disp_board.status() {
                GameStatus::Checkmate(w) => Some(w),
                _ => None,
            };
            for sq in 0..64u8 {
                let Some(p) = disp_board.squares[sq as usize] else { continue };
                if !self.is_reviewing() && self.move_anims.iter().any(|a| a.dest_sq == sq) {
                    continue;
                }
                let mut pos = sq_to_world(sq);
                let is_drag = self.dragging_sq == Some(sq);
                let is_sel = self.selected_sq == Some(sq);
                if is_drag {
                    pos = self.drag_world_pos;
                } else if is_sel {
                    pos.y += 0.22 + (elapsed * 5.2).sin() * 0.045;
                }
                if in_check_king_sq == Some(sq) && !is_drag {
                    pos.x += (elapsed * 34.0).sin() * 0.018;
                    pos.z += (elapsed * 29.0).cos() * 0.014;
                }
                let base_yaw = if p.color == Color::White { PI } else { 0.0 };
                let is_static_stone = p.kind == PieceKind::Rook && p.color == Color::White;
                let is_chariot = p.kind == PieceKind::Rook && p.color == Color::Black;
                let phase = sq as f32 * 1.67 + if p.color == Color::White { 0.0 } else { 2.1 };
                let (idle_scale, idle_yaw) = if is_static_stone || is_drag {
                    (Vec3::ONE, base_yaw)
                } else {
                    let breath = (elapsed * 2.1 + phase).sin() * 0.012;
                    let sway_amp = if p.kind == PieceKind::Knight { 0.036 } else { 0.016 };
                    let sway = (elapsed * 1.35 + phase * 1.3).sin() * sway_amp;
                    if p.kind == PieceKind::Knight && !is_sel {
                        pos.y += ((elapsed * 2.7 + phase).sin().max(0.0)).powi(2) * 0.022;
                    }
                    (Vec3::new(1.0 - breath * 0.22, 1.0 + breath, 1.0 - breath * 0.22), base_yaw + sway)
                };
                let state_flags = if is_static_stone {
                    0.0
                } else if checkmate_winner == Some(p.color) {
                    5.0
                } else if in_check_king_sq == Some(sq) {
                    3.0
                } else if is_sel || is_drag {
                    4.0
                } else if is_chariot {
                    6.0
                } else {
                    1.0
                };
                let anim_params = if is_chariot && state_flags == 6.0 {
                    [0.0, 0.0, 0.0, 6.0]
                } else {
                    [phase, 0.0, 0.0, state_flags]
                };
                let mat = Mat4::from_scale_rotation_translation(
                    idle_scale,
                    Quat::from_rotation_y(idle_yaw),
                    pos,
                );
                let bucket = (p.color as usize) * 6 + (p.kind as usize);
                lists.pieces[bucket].push(InstanceRaw::from_mat4_anim(
                    mat,
                    [1.0, 1.0, 1.0, if p.color == Color::White { 0.0 } else { 1.0 }],
                    anim_params,
                ));
            }

            // 3. Animating Pieces (Articulated Stride, Warhorse Gallop, Spinning Chariot Wheels, Defender Shield-Brace & Overhead Cleave!)
            if !self.is_reviewing() {
                for a in &self.move_anims {
                    if let Some(ck) = a.captured_kind {
                        if !a.impact_fired {
                            let cyaw = if a.captured_color == Color::White { PI } else { 0.0 };
                            let cb = (a.captured_color as usize) * 6 + (ck as usize);
                            let c_static = ck == PieceKind::Rook && a.captured_color == Color::White;
                            let def_anim = if c_static { [0.0; 4] } else { [0.0, 0.0, 0.0, 2.0] };
                            lists.pieces[cb].push(InstanceRaw::from_mat4_anim(
                                Mat4::from_scale_rotation_translation(
                                    Vec3::ONE,
                                    Quat::from_rotation_y(cyaw),
                                    a.captured_pos,
                                ),
                                [
                                    1.0,
                                    1.0,
                                    1.0,
                                    if a.captured_color == Color::White { 0.0 } else { 1.0 },
                                ],
                                def_anim,
                            ));
                        }
                    }
                    let (pos, rot, scale) = self.sample_anim_transform(a);
                    let t = (a.elapsed / a.duration.max(0.01)).clamp(0.0, 1.0);
                    let dist = a.from.distance(a.to).max(1.0);
                    let is_static_stone = a.kind == PieceKind::Rook && a.color == Color::White;
                    let is_chariot = a.kind == PieceKind::Rook && a.color == Color::Black;
                    let stride_amp = (t / 0.14).min(1.0) * ((1.0 - t) / 0.16).min(1.0);
                    let stride_phase = if is_chariot {
                        t * dist / 0.312
                    } else if a.kind == PieceKind::Knight {
                        t * dist * 5.8
                    } else if a.style == MoveStyle::StepByStep {
                        t * (a.waypoints.len().saturating_sub(1).max(1) as f32) * PI * 2.0
                    } else {
                        t * dist * 4.6
                    };
                    let strike_phase = if a.captured_kind.is_some() {
                        ((t - 0.18) / 0.78).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let state_flags = if is_static_stone {
                        0.0
                    } else if is_chariot {
                        6.0
                    } else {
                        1.0
                    };
                    let bucket = (a.color as usize) * 6 + (a.kind as usize);
                    lists.pieces[bucket].push(InstanceRaw::from_mat4_anim(
                        Mat4::from_scale_rotation_translation(scale, rot, pos),
                        [1.0, 1.0, 1.0, if a.color == Color::White { 0.0 } else { 1.0 }],
                        [stride_phase, stride_amp, strike_phase, state_flags],
                    ));
                }
            }

            // 4. Knockback Tumbling Captured Pieces
            for k in &self.knockbacks {
                let t = (k.elapsed / k.duration).min(1.0);
                let e = 1.0 - (1.0 - t).powi(2);
                let pos = k.start
                    + k.dir * (e * 1.5)
                    + Vec3::Y * ((t * PI).sin() * 1.15 - t * t * 0.45);
                let rot = Quat::from_euler(glam::EulerRot::XYZ, t * 7.5, 0.0, -t * 6.2);
                let s = if t > 0.45 {
                    (1.0 - (t - 0.45) / 0.55).max(0.02)
                } else {
                    1.0
                };
                let k_static = k.kind == PieceKind::Rook && k.color == Color::White;
                let k_anim = if k_static { [0.0; 4] } else { [k.elapsed * 8.0, 0.45, 0.0, 2.0] };
                let bucket = (k.color as usize) * 6 + (k.kind as usize);
                lists.pieces[bucket].push(InstanceRaw::from_mat4_anim(
                    Mat4::from_scale_rotation_translation(Vec3::splat(s), rot, pos),
                    [1.0, 1.0, 1.0, if k.color == Color::White { 0.0 } else { 1.0 }],
                    k_anim,
                ));
            }

            // 5. Tactical Overlays: Last Move, Hint, Heatmap, Threat Radar, Move Wheel, Legal Orbs, Check & Sparks!
            if let Some((lf, lt)) = self.last_move {
                for sq in [lf, lt] {
                    let p = sq_to_world(sq) + Vec3::Y * 0.012;
                    lists.vfx_squares.push(InstanceRaw::from_mat4(
                        Mat4::from_translation(p),
                        [0.35, 0.72, 1.0, 0.34],
                    ));
                }
            }
            if let Some(hm) = self.hint_move {
                for sq in [hm.from, hm.to] {
                    let p = sq_to_world(sq) + Vec3::Y * 0.016;
                    lists.vfx_squares.push(InstanceRaw::from_mat4(
                        Mat4::from_translation(p),
                        [0.26, 0.94, 0.72, 0.46],
                    ));
                }
            }
            if let Some((pf, pt)) = self.premove {
                for sq in [pf, pt] {
                    let p = sq_to_world(sq) + Vec3::Y * 0.018;
                    lists.vfx_squares.push(InstanceRaw::from_mat4(
                        Mat4::from_translation(p),
                        [0.64, 0.34, 0.96, 0.44],
                    ));
                }
            }
            let online_active = self.is_online_active();
            if self.show_heatmap && !online_active {
                for sq in 0..64u8 {
                    let wa = disp_board.is_square_attacked(sq, Color::White);
                    let ba = disp_board.is_square_attacked(sq, Color::Black);
                    let col = match (wa, ba) {
                        (true, false) => Some([0.22, 0.58, 1.0, 0.22]),
                        (false, true) => Some([1.0, 0.22, 0.26, 0.22]),
                        (true, true) => Some([0.78, 0.38, 1.0, 0.24]),
                        _ => None,
                    };
                    if let Some(c) = col {
                        lists.vfx_squares.push(InstanceRaw::from_mat4(
                            Mat4::from_translation(sq_to_world(sq) + Vec3::Y * 0.010),
                            c,
                        ));
                    }
                }
            }
            if self.show_threats && !online_active {
                for sq in 0..64u8 {
                    if let Some(p) = disp_board.squares[sq as usize] {
                        if p.kind != PieceKind::King
                            && disp_board.is_square_attacked(sq, p.color.opp())
                            && !disp_board.is_square_attacked(sq, p.color)
                        {
                            let s = 1.0 + (elapsed * 6.5).sin() * 0.10;
                            lists.vfx_rings.push(InstanceRaw::from_mat4(
                                Mat4::from_scale_rotation_translation(
                                    Vec3::new(s, 1.0, s),
                                    Quat::IDENTITY,
                                    sq_to_world(sq) + Vec3::Y * 0.04,
                                ),
                                [1.0, 0.26, 0.18, 0.92],
                            ));
                        }
                    }
                }
            }
            if let Some(sel) = self.selected_sq {
                let sp = sq_to_world(sel) + Vec3::Y * 0.02;
                lists.vfx_squares.push(InstanceRaw::from_mat4(
                    Mat4::from_translation(sp),
                    [0.98, 0.80, 0.28, 0.44],
                ));
                // Double Counter-Rotating Golden Move Wheel around selected warrior!
                lists.vfx_rings.push(InstanceRaw::from_mat4(
                    Mat4::from_scale_rotation_translation(
                        Vec3::splat(1.16),
                        Quat::from_rotation_y(elapsed * 2.4),
                        sp + Vec3::Y * 0.02,
                    ),
                    [1.0, 0.84, 0.32, 0.88],
                ));
                lists.vfx_rings.push(InstanceRaw::from_mat4(
                    Mat4::from_scale_rotation_translation(
                        Vec3::splat(0.84),
                        Quat::from_rotation_y(-elapsed * 3.1),
                        sp + Vec3::Y * 0.03,
                    ),
                    [0.42, 0.86, 1.0, 0.72],
                ));
                // 4 Orbiting Rising Faction Energy Motes spiraling around the selected warrior!
                let sel_is_w = disp_board.squares[sel as usize].map(|p| p.color == Color::White).unwrap_or(true);
                for k in 0..4u32 {
                    let tk = (elapsed * 0.85 + k as f32 * 0.25) % 1.0;
                    let ka = elapsed * 3.2 + k as f32 * (PI * 0.5);
                    let mp = sp + Vec3::new(ka.cos() * 0.42, 0.14 + tk * 1.15, ka.sin() * 0.42);
                    let mc = if sel_is_w {
                        [0.36, 0.86, 1.0, (1.0 - tk) * 0.82]
                    } else {
                        [1.0, 0.42, 0.18, (1.0 - tk) * 0.86]
                    };
                    lists.vfx_orbs.push(InstanceRaw::from_mat4(
                        Mat4::from_scale_rotation_translation(Vec3::splat(0.24 * (1.0 - tk * 0.45)), Quat::IDENTITY, mp),
                        mc,
                    ));
                }
                for mv in &self.legal_for_selected {
                    let tp = sq_to_world(mv.to);
                    if mv.captured.is_some() || mv.is_en_passant {
                        lists.vfx_rings.push(InstanceRaw::from_mat4(
                            Mat4::from_translation(tp + Vec3::Y * 0.03),
                            [1.0, 0.26, 0.22, 0.94],
                        ));
                    } else {
                        lists.vfx_orbs.push(InstanceRaw::from_mat4(
                            Mat4::from_translation(
                                tp + Vec3::Y * (0.16 + (elapsed * 4.5).sin() * 0.035),
                            ),
                            [0.30, 0.94, 0.78, 0.90],
                        ));
                    }
                }
            }
            // Highlight drop target + pulsing golden landing ring while dragging piece in 3D/HD-2D!
            if self.dragging_sq.is_some() {
                if let Some(hsq) = world_to_sq(self.drag_world_pos) {
                    let hp = sq_to_world(hsq);
                    lists.vfx_squares.push(InstanceRaw::from_mat4(
                        Mat4::from_translation(hp + Vec3::Y * 0.025),
                        [1.0, 0.92, 0.42, 0.52],
                    ));
                    let ds = 1.04 + (elapsed * 7.0).sin() * 0.07;
                    lists.vfx_rings.push(InstanceRaw::from_mat4(
                        Mat4::from_scale_rotation_translation(
                            Vec3::new(ds, 1.0, ds),
                            Quat::from_rotation_y(elapsed * 2.6),
                            hp + Vec3::Y * 0.035,
                        ),
                        [1.0, 0.86, 0.34, 0.92],
                    ));
                }
            }
            if disp_board.in_check(disp_board.side) {
                if let Some(ksq) = disp_board.king_square(disp_board.side) {
                    let kp = sq_to_world(ksq) + Vec3::Y * 0.03;
                    let s = 1.05 + (elapsed * 8.5).sin() * 0.12;
                    lists.vfx_rings.push(InstanceRaw::from_mat4(
                        Mat4::from_scale_rotation_translation(
                            Vec3::new(s, 1.0, s),
                            Quat::from_rotation_y(-elapsed * 3.0),
                            kp,
                        ),
                        [1.0, 0.14, 0.22, 0.96],
                    ));
                    // 4 Dramatic Rising Crimson Check Embers around the threatened King!
                    for k in 0..4u32 {
                        let tc = (elapsed * 1.1 + k as f32 * 0.25) % 1.0;
                        let ca = -elapsed * 4.0 + k as f32 * (PI * 0.5);
                        let ep = kp + Vec3::new(ca.cos() * 0.44, 0.12 + tc * 1.55, ca.sin() * 0.44);
                        lists.vfx_orbs.push(InstanceRaw::from_mat4(
                            Mat4::from_scale_rotation_translation(Vec3::splat(0.28 * (1.0 - tc * 0.5)), Quat::IDENTITY, ep),
                            [1.0, 0.18, 0.22, (1.0 - tc) * 0.90],
                        ));
                    }
                }
            }
            for sw in &self.shockwaves {
                let t = (sw.elapsed / sw.duration).min(1.0);
                let sc = 0.6 + (1.0 - (1.0 - t).powi(3)) * sw.max_scale * 2.2;
                lists.vfx_rings.push(InstanceRaw::from_mat4(
                    Mat4::from_scale_rotation_translation(
                        Vec3::new(sc, 1.0, sc),
                        Quat::IDENTITY,
                        sw.pos + Vec3::Y * 0.05,
                    ),
                    [sw.color[0], sw.color[1], sw.color[2], (1.0 - t) * 0.92],
                ));
            }
            for sp in &self.sparks {
                let t = (sp.elapsed / sp.duration).min(1.0);
                lists.vfx_orbs.push(InstanceRaw::from_mat4(
                    Mat4::from_scale_rotation_translation(
                        Vec3::splat(sp.scale * (1.0 - t * 0.65)),
                        Quat::IDENTITY,
                        sp.pos,
                    ),
                    [sp.color[0], sp.color[1], sp.color[2], (1.0 - t) * 0.95],
                ));
            }
            // Atmospheric Golden Sun-Motes & Rising Brazier Embers across the 3D Siege Valley!
            let ember_cnt: u32 = if cfg!(target_os = "android") { 8 } else { 18 };
            for k in 0..ember_cnt {
                let fk = k as f32;
                let ang = fk * 2.399 + elapsed * (0.14 + (k % 3) as f32 * 0.04);
                let rad = 4.6 + (fk * 1.9 % 6.4);
                let y = 0.5 + ((elapsed * (0.42 + (k % 4) as f32 * 0.11) + fk * 0.85) % 3.6);
                let fade = (y / 0.7).min(1.0) * ((4.1 - y) / 0.9).clamp(0.0, 1.0);
                let ember_col = if k % 3 == 0 {
                    [0.42, 0.86, 1.0, 0.52 * fade]
                } else {
                    [1.0, 0.80, 0.34, 0.62 * fade]
                };
                lists.vfx_orbs.push(InstanceRaw::from_mat4(
                    Mat4::from_scale_rotation_translation(
                        Vec3::splat(0.22 + (k % 3) as f32 * 0.08),
                        Quat::IDENTITY,
                        Vec3::new(ang.cos() * rad, y, ang.sin() * rad),
                    ),
                    ember_col,
                ));
            }
            // Rising Warm Fire-Sparks drifting gently up from the 4 Corner War-Table Lantern Braziers!
            for (bi, &(bx, bz)) in [(-4.68f32, -4.68f32), (4.68, -4.68), (-4.68, 4.68), (4.68, 4.68)].iter().enumerate() {
                let t_sp = (elapsed * 0.72 + bi as f32 * 0.27) % 1.0;
                let sp_pos = Vec3::new(
                    bx + (elapsed * 2.4 + bi as f32).sin() * 0.14 * t_sp,
                    0.56 + t_sp * 1.45,
                    bz + (elapsed * 2.1 + bi as f32 * 1.5).cos() * 0.14 * t_sp,
                );
                let sp_col = if bz > 0.0 {
                    [0.40, 0.88, 1.0, (1.0 - t_sp) * 0.78]
                } else {
                    [1.0, 0.62, 0.22, (1.0 - t_sp) * 0.85]
                };
                lists.vfx_orbs.push(InstanceRaw::from_mat4(
                    Mat4::from_scale_rotation_translation(Vec3::splat(0.20 * (1.0 - t_sp * 0.5)), Quat::IDENTITY, sp_pos),
                    sp_col,
                ));
            }
            // 8 Golden-Hour Soaring Hawks / Eagles circling gracefully over the Twin Castles & Siege Valley!
            for b in 0..8u32 {
                let fb = b as f32;
                let spd = 0.16 + (b % 3) as f32 * 0.035;
                let ang = elapsed * spd + fb * 0.785;
                let rad = 16.5 + (b % 4) as f32 * 4.2;
                let bx = ang.cos() * rad;
                let bz = ang.sin() * rad;
                let by = 9.5 + (b % 3) as f32 * 2.2 + (elapsed * 1.1 + fb).sin() * 0.75;
                let heading = -ang;
                let flap_y = 0.65 + (elapsed * 5.8 + fb * 1.9).sin() * 0.55;
                let bird_rot = Quat::from_euler(glam::EulerRot::YXZ, heading, 0.0, -0.22);
                // Sky hawks tuck away naturally during heavy siege rain & thunderstorms
                if self.weather_rain < 0.68 {
                    lists.sky_birds.push(InstanceRaw::from_mat4(
                        Mat4::from_scale_rotation_translation(
                            Vec3::new(1.05, flap_y, 1.05),
                            bird_rot,
                            Vec3::new(bx, by, bz),
                        ),
                        [0.98, 0.88, 0.70, 0.88 * (1.0 - self.weather_rain)],
                    ));
                }
            }
            // Live-Spinning 3D Medieval Windmill Lattice Sails (synced to expansive Southern Hills at ±45.0!)
            for (mi, &(wx, wz, yaw)) in [(-45.0f32, 31.5f32, 0.48f32), (45.5, 29.8, -0.52)].iter().enumerate() {
                let wt = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), Vec3::new(wx, -2.86, wz));
                let hub = wt
                    * Mat4::from_translation(Vec3::new(0.0, 6.8, 2.15))
                    * Mat4::from_rotation_z(elapsed * (0.62 * self.weather_wind.clamp(0.6, 2.2)) + mi as f32 * 0.9);
                lists.windmill_sails.push(InstanceRaw::from_mat4(hub, [1.0, 1.0, 1.0, 0.0]));
            }
            // 3D Dynamic Weather Precipitation (120Hz Mobile-Safe Instanced Rain Streaks, Board Splash Rings, Snowflakes & Valley Mist!)
            if self.weather_rain > 0.16 {
                let count = ((self.weather_rain * 136.0) as u32).clamp(24, 136);
                let tilt = Quat::from_rotation_z(-0.13 * self.weather_wind);
                for r_i in 0..count {
                    let f = r_i as f32;
                    let sx = ((f * 73.13).sin() * 43758.5453).abs().fract() * 18.0 - 9.0;
                    let sz = ((f * 41.77).cos() * 23421.631).abs().fract() * 18.0 - 9.0;
                    let fall = (elapsed * (1.85 + (r_i % 5) as f32 * 0.22) + f * 0.173) % 1.0;
                    let y = 13.5 * (1.0 - fall);
                    let x = sx + fall * 1.65 * self.weather_wind;
                    let alpha_mul = if self.tactical_clarity_3d && x.abs() < 4.2 && sz.abs() < 4.2 {
                        0.25
                    } else {
                        1.0
                    };
                    lists.vfx_orbs.push(InstanceRaw::from_mat4(
                        Mat4::from_scale_rotation_translation(
                            Vec3::new(0.048, 1.85, 0.048),
                            tilt,
                            Vec3::new(x, y, sz),
                        ),
                        [0.68, 0.82, 1.0, 0.32 * self.weather_rain * alpha_mul],
                    ));
                }
                // Crisp subtle raindrop splash rings on the wet tournament marble board (skipped in 3D Tactical Clarity!)
                if !self.tactical_clarity_3d {
                    for sp_i in 0..10u32 {
                        let f = sp_i as f32;
                        let cycle = (elapsed * 2.1 + f * 0.31) % 1.0;
                        let step_id = (elapsed * 2.1 + f * 0.31).floor();
                        let rx = (((step_id * 19.7 + f * 31.3).sin() * 43758.5).abs().fract()) * 7.6 - 3.8;
                        let rz = (((step_id * 27.1 + f * 17.9).cos() * 23421.6).abs().fract()) * 7.6 - 3.8;
                        let sc = 0.08 + cycle * 0.26;
                        lists.vfx_rings.push(InstanceRaw::from_mat4(
                            Mat4::from_scale_rotation_translation(
                                Vec3::new(sc, 1.0, sc),
                                Quat::IDENTITY,
                                Vec3::new(rx, 0.018, rz),
                            ),
                            [0.74, 0.88, 1.0, (1.0 - cycle) * 0.42 * self.weather_rain],
                        ));
                    }
                }
            }
            if self.weather_snow > 0.16 {
                let count = ((self.weather_snow * 124.0) as u32).clamp(24, 124);
                for s_i in 0..count {
                    let f = s_i as f32;
                    let sx = ((f * 61.37).sin() * 31337.13).abs().fract() * 20.0 - 10.0;
                    let sz = ((f * 29.83).cos() * 19283.71).abs().fract() * 20.0 - 10.0;
                    let fall = (elapsed * (0.16 + (s_i % 4) as f32 * 0.03) + f * 0.127) % 1.0;
                    let y = 12.0 * (1.0 - fall);
                    let sway = (elapsed * 1.45 + f * 1.37).sin() * 0.65;
                    let flake_sz = 0.20 + (s_i % 3) as f32 * 0.07;
                    let fx = sx + sway + fall * 1.5 * self.weather_wind;
                    let fz = sz + sway * 0.4;
                    let alpha_mul = if self.tactical_clarity_3d && fx.abs() < 4.2 && fz.abs() < 4.2 {
                        0.25
                    } else {
                        1.0
                    };
                    lists.vfx_orbs.push(InstanceRaw::from_mat4(
                        Mat4::from_scale_rotation_translation(
                            Vec3::splat(flake_sz),
                            Quat::IDENTITY,
                            Vec3::new(fx, y, fz),
                        ),
                        [0.94, 0.97, 1.0, 0.70 * self.weather_snow * alpha_mul],
                    ));
                }
            }
            if self.weather_mist > 0.28 {
                // Soft low alpine mist wisps drifting outside the expansive terrace around the broad moat (r = 19..28)!
                for m_i in 0..14u32 {
                    let fm = m_i as f32;
                    let ang = fm * 0.448 + elapsed * (0.045 * self.weather_wind);
                    let rad = 19.2 + (m_i % 3) as f32 * 3.8;
                    let my = -0.35 + (elapsed * 0.4 + fm).sin() * 0.35;
                    lists.vfx_orbs.push(InstanceRaw::from_mat4(
                        Mat4::from_scale_rotation_translation(
                            Vec3::new(5.4, 1.10, 5.4),
                            Quat::IDENTITY,
                            Vec3::new(ang.cos() * rad, my, ang.sin() * rad),
                        ),
                        [0.78, 0.84, 0.92, 0.11 * self.weather_mist],
                    ));
                }
            }
            // Live-Spinning 3D Timber River Waterwheel turning in the Broad East Sapphire Moat!
            let wh_mat = Mat4::from_rotation_translation(
                Quat::from_rotation_x(elapsed * 0.95),
                Vec3::new(27.35, -1.90, 13.2),
            );
            lists.waterwheels.push(InstanceRaw::from_mat4(wh_mat, [1.0, 1.0, 1.0, 0.0]));
            // Rising Forge Sparks, Village Chimney Smoke & Waterfall Splash Mist (synced to expansive coordinates!)
            for (fi, &(fx, fz)) in [(-36.0f32, -37.5f32), (36.0, -37.5), (-5.8, -39.2), (5.8, -39.2)].iter().enumerate() {
                let tf_sp = (elapsed * 0.55 + fi as f32 * 0.31) % 1.0;
                let p = Vec3::new(fx + (elapsed + fi as f32).sin() * 0.5, 6.4 + tf_sp * 5.2, fz);
                lists.vfx_orbs.push(InstanceRaw::from_mat4(
                    Mat4::from_scale_rotation_translation(Vec3::splat(0.52 * (1.0 - tf_sp * 0.5)), Quat::IDENTITY, p),
                    [1.0, 0.44, 0.14, (1.0 - tf_sp) * 0.68],
                ));
            }
            for (wi, &sx) in [-1.0f32, 1.0].iter().enumerate() {
                let tm = (elapsed * 0.45 + wi as f32 * 0.5) % 1.0;
                let mp = Vec3::new(sx * 52.0, -2.4 + tm * 2.5, sx * 6.5 + (elapsed * 1.4).sin() * 0.5);
                lists.vfx_orbs.push(InstanceRaw::from_mat4(
                    Mat4::from_scale_rotation_translation(Vec3::splat(1.5 + tm * 1.6), Quat::IDENTITY, mp),
                    [0.72, 0.94, 1.0, (1.0 - tm) * 0.34],
                ));
                // Expanding Shimmering Water Wake Rings around the 2 Moored War-Galleys at x = ±31.0!
                let tw = (elapsed * 0.52 + wi as f32 * 0.5) % 1.0;
                let w_sc = 2.8 + tw * 3.8;
                lists.vfx_rings.push(InstanceRaw::from_mat4(
                    Mat4::from_scale_rotation_translation(
                        Vec3::new(w_sc, 1.0, w_sc * 1.45),
                        Quat::IDENTITY,
                        Vec3::new(sx * 31.0, -3.02, -sx * 3.5),
                    ),
                    [0.72, 0.95, 1.0, (1.0 - tw) * 0.36],
                ));
                let ta = (elapsed * 0.68 + wi as f32 * 0.35) % 1.0;
                let a_sc = 1.4 + ta * 2.6;
                lists.vfx_rings.push(InstanceRaw::from_mat4(
                    Mat4::from_scale_rotation_translation(
                        Vec3::new(a_sc, 1.0, a_sc),
                        Quat::IDENTITY,
                        Vec3::new(sx * 24.8, -3.00, 0.0),
                    ),
                    [0.82, 0.97, 1.0, (1.0 - ta) * 0.42],
                ));
            }
            // Rising Warm Torch Embers drifting up from the 4 Courtyard Pavilion & Gatehouse Braziers!
            for (ci, &(cx, cz)) in [(-9.6f32, 5.8f32), (9.6, 5.8), (-9.6, -5.8), (9.6, -5.8)].iter().enumerate() {
                let tc = (elapsed * 0.62 + ci as f32 * 0.23) % 1.0;
                let cp = Vec3::new(cx + (elapsed * 1.8 + ci as f32).sin() * 0.25, -0.4 + tc * 2.4, cz);
                let col = if cz > 0.0 {
                    [0.42, 0.88, 1.0, (1.0 - tc) * 0.62]
                } else {
                    [1.0, 0.48, 0.16, (1.0 - tc) * 0.72]
                };
                lists.vfx_orbs.push(InstanceRaw::from_mat4(
                    Mat4::from_scale_rotation_translation(Vec3::splat(0.24 * (1.0 - tc * 0.45)), Quat::IDENTITY, cp),
                    col,
                ));
            }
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
            if s.width > 0 && s.height > 0 {
                renderer.resize(s.width, s.height);
            }
        }
        // Native PresentMode::Fifo VSync pacing (no software thread::sleep stutter); adaptive redraw scheduling happens in about_to_wait().
        self.redraw_pending_2d = egui_wants_immediate;
        self.next_idle_redraw = Instant::now() + Duration::from_millis(120);
    }

    // ==================== TRUE GPU APPLE LIQUID GLASS HUD + 2D LICHESS BOARD ====================
    fn build_liquid_glass_ui(
        &mut self,
        ctx: &egui::Context,
        ppp: f32,
        vp: Mat4,
        glass: &mut Vec<GlassPanelInstance>,
    ) {
        let turn_accent = if self.board.side == Color::White { 1.0 } else { 2.0 };
        let push_glass_acc = |glass: &mut Vec<GlassPanelInstance>,
                              rect: egui::Rect,
                              radius_dp: f32,
                              alpha: f32,
                              tint: [f32; 3],
                              accent_mode: f32| {
            glass.push(GlassPanelInstance {
                rect: [
                    rect.min.x * ppp,
                    rect.min.y * ppp,
                    rect.width() * ppp,
                    rect.height() * ppp,
                ],
                style: [radius_dp * ppp, alpha, 1.25, 1.0],
                tint: [tint[0], tint[1], tint[2], accent_mode],
            });
        };
        let push_glass = |glass: &mut Vec<GlassPanelInstance>,
                          rect: egui::Rect,
                          radius_dp: f32,
                          alpha: f32,
                          tint: [f32; 3]| {
            push_glass_acc(glass, rect, radius_dp, alpha, tint, 0.0);
        };

        // Build Multi-PV Candidate Arrows (Gold #1, Cyan #2, Violet #3) OR Coach Best-Move Arrow during Review!
        let mut pv_arrows: Vec<Arrow2D> = if self.show_pv_arrows && !self.multi_pv.is_empty() {
            let pv_cols = [
                egui::Color32::from_rgba_unmultiplied(248, 206, 86, 210),
                egui::Color32::from_rgba_unmultiplied(88, 224, 248, 178),
                egui::Color32::from_rgba_unmultiplied(186, 134, 255, 155),
            ];
            self.multi_pv
                .iter()
                .enumerate()
                .map(|(i, (mv, _, _))| Arrow2D {
                    from: mv.from,
                    to: mv.to,
                    color: pv_cols[i.min(2)],
                })
                .collect()
        } else {
            Vec::new()
        };
        if let Some(mr) = self.active_move_review() {
            if mr.played_move != mr.best_move
                && matches!(
                    mr.class,
                    MoveClass::Inaccuracy | MoveClass::Mistake | MoveClass::Blunder
                )
            {
                pv_arrows.push(Arrow2D {
                    from: mr.best_move.from,
                    to: mr.best_move.to,
                    color: egui::Color32::from_rgba_unmultiplied(92, 244, 168, 225),
                });
            }
        }

        let disp_for_ui = self.displayed_board().clone();
        let online_fair_play = self.is_online_active();

        // Poll OAuth2 PKCE deep-link callback (chivalrychess://oauth?code=...)
        if let Some(cb) = self.sound.poll_oauth_callback() {
            self.lichess.complete_oauth_callback(&cb);
            self.show_toast("Completing Lichess OAuth2 sign-in...");
        }

        // Handle Android native text-input dialog result (bulletproof IME/paste for Token, Chat, Friend, FEN, PGN!)
        if let Some(txt) = self.sound.poll_prompt_result() {
            if let Some(target) = self.active_prompt_target.take() {
                match target {
                    PromptTarget::LichessToken => {
                        self.lichess_token_input = txt.trim().to_string();
                        if !self.lichess_token_input.is_empty() {
                            let tok = self.lichess_token_input.clone();
                            self.lichess.verify_token(tok);
                        }
                    }
                    PromptTarget::FriendName => {
                        self.online_friend_input = txt.trim().to_string();
                    }
                    PromptTarget::ChatMsg => {
                        self.online_chat_input = txt;
                        if !self.online_chat_input.trim().is_empty() {
                            if let Some(gid) = self.online_game_id.clone() {
                                let msg = self.online_chat_input.clone();
                                self.online_chat_input.clear();
                                self.lichess.send_chat(&gid, &msg);
                            }
                        }
                    }
                    PromptTarget::Fen => {
                        self.fen_input = txt.trim().to_string();
                    }
                    PromptTarget::Pgn => {
                        self.pgn_input = txt;
                    }
                }
            }
        }

        // Handle Android hardware/gesture Back press cleanly (close modals/drawers first, double-back to exit!)
        if self.sound.consume_back_press() {
            let dismissed = self.confirm_action.take().is_some()
                || self.pending_promo.take().is_some()
                || self.pending_confirm.take().is_some()
                || self.retry_mistake.take().is_some()
                || std::mem::take(&mut self.show_cmd_palette)
                || std::mem::take(&mut self.show_settings)
                || std::mem::take(&mut self.show_lobby)
                || std::mem::take(&mut self.show_accuracy)
                || std::mem::take(&mut self.show_mobile_actions)
                || std::mem::take(&mut self.show_mode_menu)
                || std::mem::take(&mut self.show_ledger)
                || std::mem::take(&mut self.show_dock_extra)
                || std::mem::take(&mut self.zen_mode)
                || self.selected_sq.take().is_some();
            if dismissed {
                self.legal_for_selected.clear();
            } else {
                let now = Instant::now();
                if self
                    .last_back_press
                    .map(|t| now.duration_since(t) < Duration::from_secs(2))
                    .unwrap_or(false)
                {
                    self.flush_settings_if_dirty(true);
                    self.sound.finish_app();
                } else {
                    self.last_back_press = Some(now);
                    self.show_toast("Swipe back again to exit ChivalryChess");
                }
            }
        }

        // Sync Android soft keyboard when egui TextEdit gains/loses keyboard focus
        let wants_kb = ctx.wants_keyboard_input();
        if wants_kb != self.ime_shown {
            self.ime_shown = wants_kb;
            if wants_kb {
                self.sound.show_soft_input();
            } else {
                self.sound.hide_soft_input();
            }
        }

        // 0. WHEN IN LICHESS 2D MODE: RENDER EXACT v4.3.0 256px BÉZIER GRANDMASTER STAUNTON BOARD!
        if self.visual_mode == VisualMode::LichessFlat {
            if self.lichess_atlas.is_none() {
                self.lichess_atlas = Some(LichessPieceAtlas::build(ctx));
            }
            let anims_2d: Vec<Anim2D> = if !self.is_reviewing() {
                self.move_anims
                    .iter()
                    .map(|a| {
                        let (pos, _, sc) = self.sample_anim_transform(a);
                        let prog = (a.elapsed / a.duration.max(0.01)).min(1.0);
                        Anim2D {
                            kind: a.kind,
                            color: a.color,
                            dest_sq: a.dest_sq,
                            board_pos: [pos.x + 3.5, 3.5 - pos.z],
                            scale: sc.x.clamp(0.25, 1.25),
                            progress: prog,
                            captured_kind: a.captured_kind,
                            captured_color: a.captured_color,
                            captured_sq: a.captured_sq,
                            impact_fired: a.impact_fired,
                        }
                    })
                    .collect()
            } else {
                Vec::new()
            };

            let arrow_palette_colors = [
                egui::Color32::from_rgba_unmultiplied(242, 184, 52, 210),  // Gold
                egui::Color32::from_rgba_unmultiplied(238, 66, 68, 210),   // Crimson
                egui::Color32::from_rgba_unmultiplied(68, 154, 248, 210),  // Sapphire
                egui::Color32::from_rgba_unmultiplied(54, 212, 148, 210),  // Emerald
            ];
            let active_arrow_col = arrow_palette_colors[self.arrow_color_idx_2d % arrow_palette_colors.len()];

            let drag_pos_2d = ctx.input(|i| i.pointer.interact_pos());
            let actions = {
                let atlas = self.lichess_atlas.as_ref().unwrap();
                let mut st = Board2DState {
                    board: &disp_for_ui,
                    atlas,
                    orientation: self.orientation,
                    theme_idx: self.lichess_palette_idx,
                    board_zoom: self.board2d_zoom,
                    selected_sq: self.selected_sq,
                    legal_moves: &self.legal_for_selected,
                    last_move: self.last_move,
                    premove: self.premove,
                    hint_move: self.hint_move,
                    dragging_sq: self.dragging_sq,
                    drag_pos: drag_pos_2d,
                    arrows: &self.arrows,
                    pv_arrows: if online_fair_play { &[] } else { &pv_arrows },
                    show_heatmap: self.show_heatmap && !online_fair_play,
                    show_threats: self.show_threats && !online_fair_play,
                    show_coords: self.game_mode != GameMode::Vision,
                    anims: &anims_2d,
                    right_drag_from: &mut self.right_drag_from_2d,
                    arrow_draw_mode: self.arrow_draw_mode_2d,
                    arrow_draw_color: active_arrow_col,
                };
                render_lichess_board_2d(ctx, &mut st)
            };
            for act in actions {
                match act {
                    Board2DAction::ClickSquare(sq) => {
                        self.dragging_sq = None;
                        self.handle_square_tap(sq);
                    }
                    Board2DAction::DragStart(sq) => {
                        if self.can_pick_piece(sq) {
                            self.selected_sq = Some(sq);
                            self.legal_for_selected = self.displayed_board().legal_moves_from(sq);
                            self.dragging_sq = Some(sq);
                            self.sound.play_select();
                        }
                    }
                    Board2DAction::DragDrop(from, to) => {
                        self.dragging_sq = None;
                        if from != to {
                            self.handle_square_tap(to);
                        }
                    }
                    Board2DAction::DragCancel => {
                        self.dragging_sq = None;
                    }
                    Board2DAction::ToggleArrow(from, to, color) => self.toggle_arrow(from, to, color),
                    Board2DAction::ZoomDelta(d) => {
                        self.board2d_zoom = (self.board2d_zoom + d).clamp(0.58, 1.32);
                    }
                }
            }
        } else {
            // 0B. 3D & HD-2D SCREEN-SPACE PROJECTED LAYER (Golden Rim Coordinates + Multi-PV/User Arrows + Check Vignette!)
            let screen = ctx.screen_rect();
            let bg_painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Background,
                egui::Id::new("world_proj_overlay"),
            ));

            // Crimson Viewport-Edge Check Vignette when King is in Check!
            if disp_for_ui.in_check(disp_for_ui.side) {
                let pulse = 0.65 + (self.start_time.elapsed().as_secs_f32() * 6.0).sin() * 0.35;
                let edge_col = egui::Color32::from_rgba_unmultiplied(
                    235,
                    32,
                    48,
                    (74.0 * pulse) as u8,
                );
                bg_painter.rect_stroke(
                    screen.shrink(3.0),
                    egui::Rounding::same(6.0),
                    egui::Stroke::new(10.0, edge_col),
                );
            }

            // Projected Golden a-h / 1-8 War-Table Rim Coordinates (works in BOTH 3D and HD-2D; hidden in Vision Blitz!)
            if self.show_coords_3d
                && self.game_mode != GameMode::Vision
                && matches!(self.visual_mode, VisualMode::Mode3D | VisualMode::Hd2D)
                && self.cam_pitch > 0.45
                && self.cam_dist > 8.2
            {
                let files = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'];
                let z_edge = if self.orientation == Color::White { 4.30 } else { -4.30 };
                let x_edge = if self.orientation == Color::White { -4.34 } else { 4.34 };
                let coord_font = egui::FontId::new(12.0, egui::FontFamily::Monospace);
                let badge_bg = egui::Color32::from_rgba_unmultiplied(8, 12, 22, 185);
                let gold_col = egui::Color32::from_rgb(252, 226, 146);
                for f in 0..8 {
                    let wp = Vec3::new(f as f32 - 3.5, 0.06, z_edge);
                    if let Some(sp) = self.world_to_screen(wp, vp, screen) {
                        let s = files[f].to_string();
                        bg_painter.rect_filled(egui::Rect::from_center_size(sp, egui::vec2(15.0, 15.0)), egui::Rounding::same(4.0), badge_bg);
                        bg_painter.text(sp, egui::Align2::CENTER_CENTER, s, coord_font.clone(), gold_col);
                    }
                }
                for r in 0..8 {
                    let wp = Vec3::new(x_edge, 0.06, 3.5 - r as f32);
                    if let Some(sp) = self.world_to_screen(wp, vp, screen) {
                        let s = (r + 1).to_string();
                        bg_painter.rect_filled(egui::Rect::from_center_size(sp, egui::vec2(15.0, 15.0)), egui::Rounding::same(4.0), badge_bg);
                        bg_painter.text(sp, egui::Align2::CENTER_CENTER, s, coord_font.clone(), gold_col);
                    }
                }
            }

            // 3D Tactical Clarity: High-Contrast Circular Piece Base Badges (K, Q, R, B, N, P) for Instant Blitz/Bullet Readability!
            if self.tactical_clarity_3d && self.visual_mode == VisualMode::Mode3D {
                let radius = (135.0 / self.cam_dist.max(7.5)).clamp(8.0, 12.5);
                let badge_font = egui::FontId::new(
                    (radius * 1.24).clamp(10.0, 14.5),
                    egui::FontFamily::Monospace,
                );
                let shadow_col = egui::Color32::from_rgba_unmultiplied(0, 0, 0, 142);
                let white_fill = egui::Color32::from_rgba_unmultiplied(20, 62, 146, 236);
                let white_rim = egui::Stroke::new(1.6, egui::Color32::from_rgb(248, 212, 116));
                let white_text = egui::Color32::from_rgb(255, 251, 240);
                let black_fill = egui::Color32::from_rgba_unmultiplied(76, 18, 26, 238);
                let black_rim = egui::Stroke::new(1.6, egui::Color32::from_rgb(236, 188, 92));
                let black_text = egui::Color32::from_rgb(252, 238, 232);

                for sq in 0..64u8 {
                    let Some(p) = disp_for_ui.squares[sq as usize] else {
                        continue;
                    };
                    if self.dragging_sq == Some(sq)
                        || (!self.is_reviewing()
                            && self.move_anims.iter().any(|a| a.dest_sq == sq))
                    {
                        continue;
                    }
                    let wp = sq_to_world(sq) + Vec3::Y * 0.05;
                    if let Some(sp) = self.world_to_screen(wp, vp, screen) {
                        let letter = match p.kind {
                            PieceKind::King => "K",
                            PieceKind::Queen => "Q",
                            PieceKind::Rook => "R",
                            PieceKind::Bishop => "B",
                            PieceKind::Knight => "N",
                            PieceKind::Pawn => "P",
                        };
                        let (fill, rim, text_col) = if p.color == Color::White {
                            (white_fill, white_rim, white_text)
                        } else {
                            (black_fill, black_rim, black_text)
                        };
                        bg_painter.circle_filled(
                            sp + egui::vec2(0.0, 1.2),
                            radius + 0.9,
                            shadow_col,
                        );
                        bg_painter.circle(sp, radius, fill, rim);
                        bg_painter.text(
                            sp,
                            egui::Align2::CENTER_CENTER,
                            letter,
                            badge_font.clone(),
                            text_col,
                        );
                    }
                }
            }

            // Projected Multi-PV & Tactical Arrows onto the 3D/HD-2D Board!
            for arr in pv_arrows.iter().chain(self.arrows.iter()) {
                let p0 = self.world_to_screen(sq_to_world(arr.from) + Vec3::Y * 0.12, vp, screen);
                let p1 = self.world_to_screen(sq_to_world(arr.to) + Vec3::Y * 0.12, vp, screen);
                if let (Some(a), Some(b)) = (p0, p1) {
                    let d = b - a;
                    let len = d.length();
                    if len > 12.0 {
                        let dir = d / len;
                        let perp = egui::vec2(-dir.y, dir.x);
                        let shaft_end = b - dir * 18.0;
                        bg_painter.line_segment([a + dir * 10.0, shaft_end], egui::Stroke::new(6.5, arr.color));
                        bg_painter.add(egui::Shape::convex_polygon(
                            vec![b, shaft_end + perp * 11.0, shaft_end - perp * 11.0],
                            arr.color,
                            egui::Stroke::NONE,
                        ));
                    }
                }
            }
        }

        // In Lichess 2D mode, egui draws the board on Order::Background (above Pass 4b GPU glass), so give egui pills a matching dark-frosted fill!
        let glass_frame = if self.visual_mode == VisualMode::LichessFlat {
            egui::Frame::none()
                .fill(egui::Color32::from_rgba_unmultiplied(15, 19, 29, 238))
                .rounding(egui::Rounding::same(99.0))
                .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 38)))
                .inner_margin(egui::Margin::symmetric(12.0, 6.0))
        } else {
            egui::Frame::none().inner_margin(egui::Margin::symmetric(12.0, 6.0))
        };
        let card_frame = if self.visual_mode == VisualMode::LichessFlat {
            egui::Frame::none()
                .fill(egui::Color32::from_rgba_unmultiplied(15, 19, 29, 242))
                .rounding(egui::Rounding::same(22.0))
                .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 42)))
                .inner_margin(egui::Margin::symmetric(16.0, 14.0))
        } else {
            egui::Frame::none().inner_margin(egui::Margin::symmetric(16.0, 14.0))
        };
        // Modern 2026 Neutral Smoked-Graphite Spatial Glass Tints (clean, timeless, WCAG AAA readability!)
        let clear_tint = [0.052, 0.058, 0.078];
        let deep_tint = [0.040, 0.045, 0.062];
        let ppp = ctx.pixels_per_point().max(1.0);
        let safe_px = self.sound.get_safe_insets_px();
        let top_safe: f32 = if cfg!(target_os = "android") {
            ((safe_px[0] as f32 / ppp) + 8.0).max(20.0)
        } else {
            12.0
        };
        let bot_safe: f32 = if cfg!(target_os = "android") {
            -(((safe_px[1] as f32 / ppp) + 12.0).max(28.0))
        } else {
            -14.0
        };

        // ZEN MODE: Clean unobstructed view with single Exit Zen capsule
        if self.zen_mode {
            let r = egui::Area::new(egui::Id::new("exit_zen"))
                .anchor(egui::Align2::RIGHT_TOP, [-14.0, top_safe])
                .show(ctx, |ui| {
                    glass_frame.show(ui, |ui| {
                        if ui.button("Exit Zen [Z]").clicked() {
                            self.zen_mode = false;
                        }
                    });
                })
                .response
                .rect;
            push_glass_acc(glass, r, 99.0, 0.72, clear_tint, turn_accent);
            return;
        }

        let screen = ctx.screen_rect();
        // Use 2-Row Unified Responsive Header whenever width < 980dp (Portrait Tablets, Phones & Narrow Windows) -> ZERO OVERLAP GUARANTEED!
        let compact = screen.width() < 980.0;

        // Crisp Dark-Frosted Solid Modal Backing (Order::Foreground + interactive scrim blocks clicks to chessboard!)
        let any_modal = self.show_settings
            || self.show_lobby
            || self.show_cmd_palette
            || self.show_accuracy
            || self.show_mobile_actions
            || self.confirm_action.is_some()
            || self.pending_promo.is_some();
        let modal_frame = egui::Frame::none()
            .fill(egui::Color32::from_rgba_unmultiplied(15, 19, 29, 248))
            .rounding(egui::Rounding::same(22.0))
            .stroke(egui::Stroke::new(1.2_f32, egui::Color32::from_rgba_unmultiplied(248, 208, 108, 145)))
            .inner_margin(egui::Margin::symmetric(18.0, 16.0));
        if any_modal {
            egui::Area::new(egui::Id::new("modal_scrim"))
                .fixed_pos(screen.min)
                .order(egui::Order::Middle)
                .show(ctx, |ui| {
                    let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                    ui.painter().rect_filled(
                        rect,
                        egui::Rounding::ZERO,
                        egui::Color32::from_rgba_unmultiplied(4, 7, 14, 178),
                    );
                    if resp.clicked() {
                        self.show_settings = false;
                        self.show_lobby = false;
                        self.show_cmd_palette = false;
                        self.show_accuracy = false;
                        self.show_mobile_actions = false;
                        self.confirm_action = None;
                        self.pending_promo = None;
                    }
                });
        }

        // 1. LEFT-EDGE DUAL-FACTION ADVANTAGE GAUGE RIBBON (Fair Play: hidden during live Lichess matches!)
        if !compact && !online_fair_play {
            let bar_h = (screen.height() - 190.0).clamp(160.0, 360.0);
            let r = egui::Area::new(egui::Id::new("eval_bar"))
                .anchor(egui::Align2::LEFT_CENTER, [12.0, 0.0])
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .inner_margin(egui::Margin::symmetric(6.0, 9.0))
                        .show(ui, |ui| {
                            ui.vertical_centered(|ui| {
                                let lbl = fmt_cp_eval(self.eval_cp);
                                let eval_col = if self.eval_cp > 40 {
                                    egui::Color32::from_rgb(134, 214, 255)
                                } else if self.eval_cp < -40 {
                                    egui::Color32::from_rgb(255, 130, 140)
                                } else {
                                    egui::Color32::from_rgb(252, 224, 136)
                                };
                                ui.label(
                                    egui::RichText::new(lbl)
                                        .monospace()
                                        .size(11.5)
                                        .strong()
                                        .color(eval_col),
                                );
                                let (rail, _) = ui.allocate_exact_size(
                                    egui::vec2(14.0, bar_h),
                                    egui::Sense::hover(),
                                );
                                let p = ui.painter();
                                let w_frac = (0.5 + (self.eval_cp as f32 / 900.0).tanh() * 0.48)
                                    .clamp(0.04, 0.96);
                                let fill_h = rail.height() * w_frac;
                                let (w_rect, border_y) = if self.orientation == Color::White {
                                    let by = rail.max.y - fill_h;
                                    (
                                        egui::Rect::from_min_max(egui::pos2(rail.min.x, by), rail.max),
                                        by,
                                    )
                                } else {
                                    let by = rail.min.y + fill_h;
                                    (
                                        egui::Rect::from_min_max(rail.min, egui::pos2(rail.max.x, by)),
                                        by,
                                    )
                                };
                                p.rect_filled(
                                    rail,
                                    egui::Rounding::same(7.0),
                                    egui::Color32::from_rgb(64, 24, 34),
                                );
                                p.rect_filled(
                                    w_rect,
                                    egui::Rounding::same(7.0),
                                    egui::Color32::from_rgb(234, 244, 255),
                                );
                                p.line_segment(
                                    [egui::pos2(rail.min.x, border_y), egui::pos2(rail.max.x, border_y)],
                                    egui::Stroke::new(2.2_f32, egui::Color32::from_rgb(248, 206, 92)),
                                );
                                let mid_y = rail.center().y;
                                p.line_segment(
                                    [egui::pos2(rail.min.x - 2.0, mid_y), egui::pos2(rail.max.x + 2.0, mid_y)],
                                    egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(245, 204, 102)),
                                );
                            });
                        });
                })
                .response
                .rect;
            push_glass_acc(glass, r, 16.0, 0.78, deep_tint, turn_accent);
        }

        // 2, 3, 4. RESPONSIVE TOP NAVIGATION SYSTEM (ZERO OVERLAP AT EVERY RESOLUTION!)
        let draw_mode_switcher = |ui: &mut egui::Ui, current: VisualMode| -> Option<VisualMode> {
            let mut picked = None;
            for (m, lbl) in [
                (VisualMode::Mode3D, "3D"),
                (VisualMode::Hd2D, "HD-2D"),
                (VisualMode::LichessFlat, "Lichess"),
            ] {
                let active = current == m;
                let fg = if active {
                    egui::Color32::from_rgb(16, 14, 8)
                } else {
                    egui::Color32::from_rgb(232, 238, 248)
                };
                let (btn_r, resp) = ui.allocate_exact_size(
                    egui::vec2(if lbl == "Lichess" { 82.0 } else { 72.0 }, 28.0),
                    egui::Sense::click(),
                );
                let p = ui.painter();
                let bg = if active {
                    egui::Color32::from_rgb(246, 208, 108)
                } else if resp.hovered() {
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 26)
                } else {
                    egui::Color32::TRANSPARENT
                };
                p.rect_filled(btn_r, egui::Rounding::same(99.0), bg);
                let ic = egui::pos2(btn_r.min.x + 14.0, btn_r.center().y);
                match m {
                    VisualMode::Mode3D => {
                        p.circle_stroke(ic, 5.0, egui::Stroke::new(1.4_f32, fg));
                        p.line_segment([ic, egui::pos2(ic.x, ic.y - 5.0)], egui::Stroke::new(1.2_f32, fg));
                        p.line_segment([ic, egui::pos2(ic.x - 4.3, ic.y + 2.7)], egui::Stroke::new(1.2_f32, fg));
                        p.line_segment([ic, egui::pos2(ic.x + 4.3, ic.y + 2.7)], egui::Stroke::new(1.2_f32, fg));
                    }
                    VisualMode::Hd2D => {
                        p.add(egui::Shape::convex_polygon(
                            vec![
                                egui::pos2(ic.x, ic.y - 5.4),
                                egui::pos2(ic.x + 5.4, ic.y),
                                egui::pos2(ic.x, ic.y + 5.4),
                                egui::pos2(ic.x - 5.4, ic.y),
                            ],
                            egui::Color32::TRANSPARENT,
                            egui::Stroke::new(1.5_f32, fg),
                        ));
                        p.rect_filled(egui::Rect::from_center_size(ic, egui::vec2(3.0, 3.0)), egui::Rounding::ZERO, fg);
                    }
                    VisualMode::LichessFlat => {
                        p.rect_filled(egui::Rect::from_min_size(egui::pos2(ic.x - 4.8, ic.y - 4.8), egui::vec2(4.6, 4.6)), egui::Rounding::ZERO, fg);
                        p.rect_filled(egui::Rect::from_min_size(egui::pos2(ic.x + 0.3, ic.y + 0.3), egui::vec2(4.6, 4.6)), egui::Rounding::ZERO, fg);
                        p.rect_stroke(egui::Rect::from_center_size(ic, egui::vec2(9.8, 9.8)), egui::Rounding::ZERO, egui::Stroke::new(1.1_f32, fg));
                    }
                }
                p.text(
                    egui::pos2(btn_r.min.x + 24.0, btn_r.center().y),
                    egui::Align2::LEFT_CENTER,
                    lbl,
                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                    fg,
                );
                if resp.clicked() {
                    picked = Some(m);
                }
            }
            picked
        };

        let draw_shield = |ui: &mut egui::Ui, is_white_turn: bool| {
            let (crest_r, _) = ui.allocate_exact_size(egui::vec2(18.0, 20.0), egui::Sense::hover());
            let cp = ui.painter();
            let c = crest_r.center();
            let shield_fill = if is_white_turn {
                egui::Color32::from_rgb(32, 98, 218)
            } else {
                egui::Color32::from_rgb(192, 34, 46)
            };
            cp.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(c.x - 6.8, c.y - 8.2),
                    egui::pos2(c.x + 6.8, c.y - 8.2),
                    egui::pos2(c.x + 6.8, c.y + 1.2),
                    egui::pos2(c.x, c.y + 8.6),
                    egui::pos2(c.x - 6.8, c.y + 1.2),
                ],
                shield_fill,
                egui::Stroke::new(1.4_f32, egui::Color32::from_rgb(246, 208, 108)),
            ));
            cp.line_segment(
                [egui::pos2(c.x, c.y - 5.5), egui::pos2(c.x, c.y + 5.2)],
                egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(255, 228, 134)),
            );
            cp.line_segment(
                [egui::pos2(c.x - 3.8, c.y - 1.2), egui::pos2(c.x + 3.8, c.y - 1.2)],
                egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(255, 228, 134)),
            );
        };

        let fps_col = if self.current_fps >= 85 {
            egui::Color32::from_rgb(104, 248, 192)
        } else if self.current_fps >= 55 {
            egui::Color32::from_rgb(250, 218, 114)
        } else {
            egui::Color32::from_rgb(255, 118, 120)
        };

        if compact {
            // PORTRAIT / NARROW HEADER ROW 1: Single Unified Bar (Mode + Lobby + Ledger + Settings — ZERO OVERLAP!)
            let r1 = egui::Area::new(egui::Id::new("top_unified_row1"))
                .anchor(egui::Align2::CENTER_TOP, [0.0, top_safe])
                .show(ctx, |ui| {
                    glass_frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            draw_shield(ui, self.board.side == Color::White);
                            if ui.button(format!("{} v", self.game_mode.label())).clicked() {
                                let next = !self.show_mode_menu;
                                self.show_mode_menu = next;
                                if next {
                                    self.show_lobby = false;
                                    self.show_ledger = false;
                                    self.show_settings = false;
                                }
                            }
                            ui.separator();
                            if ui.selectable_label(self.show_lobby, "Lobby").clicked() {
                                let next = !self.show_lobby;
                                self.show_lobby = next;
                                if next {
                                    self.show_mode_menu = false;
                                    self.show_ledger = false;
                                    self.show_settings = false;
                                }
                            }
                            if ui.selectable_label(self.show_ledger, "Ledger").clicked() {
                                let next = !self.show_ledger;
                                self.show_ledger = next;
                                if next {
                                    self.show_mode_menu = false;
                                    self.show_lobby = false;
                                    self.show_settings = false;
                                }
                            }
                            if ui.selectable_label(self.show_settings, "Settings").clicked() {
                                let next = !self.show_settings;
                                self.show_settings = next;
                                if next {
                                    self.show_mode_menu = false;
                                    self.show_lobby = false;
                                    self.show_ledger = false;
                                }
                            }
                        });
                    });
                })
                .response
                .rect;
            push_glass_acc(glass, r1, 99.0, 0.80, clear_tint, turn_accent);

            // PORTRAIT / NARROW HEADER ROW 2: Centered Mode Switcher + Clean FPS Readout!
            let mut switched_mode = None;
            let r2 = egui::Area::new(egui::Id::new("top_unified_row2"))
                .anchor(egui::Align2::CENTER_TOP, [0.0, top_safe + 46.0])
                .show(ctx, |ui| {
                    glass_frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            switched_mode = draw_mode_switcher(ui, self.visual_mode);
                            ui.separator();
                            ui.label(
                                egui::RichText::new(format!("{} FPS", self.current_fps))
                                    .monospace()
                                    .strong()
                                    .size(11.5)
                                    .color(fps_col),
                            );
                        });
                    });
                })
                .response
                .rect;
            push_glass(glass, r2, 99.0, 0.78, clear_tint);
            if let Some(m) = switched_mode {
                self.set_visual_mode(m);
            }
        } else {
            // WIDE LANDSCAPE (>= 980dp): Spacious 3-Island Spatial Header!
            let r = egui::Area::new(egui::Id::new("top_left"))
                .anchor(egui::Align2::LEFT_TOP, [14.0, top_safe])
                .show(ctx, |ui| {
                    glass_frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            draw_shield(ui, self.board.side == Color::White);
                            ui.label(
                                egui::RichText::new("CHIVALRY")
                                    .strong()
                                    .size(14.0)
                                    .color(egui::Color32::from_rgb(248, 214, 122)),
                            );
                            ui.separator();
                            if ui.button(format!("{} v", self.game_mode.label())).clicked() {
                                let next = !self.show_mode_menu;
                                self.show_mode_menu = next;
                                if next {
                                    self.show_lobby = false;
                                    self.show_settings = false;
                                }
                            }
                            ui.separator();
                            ui.label(
                                egui::RichText::new(format!("{} FPS", self.current_fps))
                                    .monospace()
                                    .strong()
                                    .size(11.5)
                                    .color(fps_col),
                            );
                        });
                    });
                })
                .response
                .rect;
            push_glass_acc(glass, r, 99.0, 0.78, clear_tint, turn_accent);

            let mut switched_mode = None;
            let r = egui::Area::new(egui::Id::new("top_center"))
                .anchor(egui::Align2::CENTER_TOP, [0.0, top_safe])
                .show(ctx, |ui| {
                    glass_frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            switched_mode = draw_mode_switcher(ui, self.visual_mode);
                        });
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 99.0, 0.78, clear_tint);
            if let Some(m) = switched_mode {
                self.set_visual_mode(m);
            }

            let r = egui::Area::new(egui::Id::new("top_right"))
                .anchor(egui::Align2::RIGHT_TOP, [-14.0, top_safe])
                .show(ctx, |ui| {
                    glass_frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.selectable_label(self.show_lobby, "Lobby").clicked() {
                                let next = !self.show_lobby;
                                self.show_lobby = next;
                                if next {
                                    self.show_mode_menu = false;
                                    self.show_settings = false;
                                }
                            }
                            if ui.selectable_label(self.show_ledger, "Ledger").clicked() {
                                self.show_ledger = !self.show_ledger;
                            }
                            if ui.selectable_label(self.show_settings, "Settings").clicked() {
                                let next = !self.show_settings;
                                self.show_settings = next;
                                if next {
                                    self.show_mode_menu = false;
                                    self.show_lobby = false;
                                }
                            }
                            if ui.button("Zen").clicked() {
                                self.zen_mode = true;
                            }
                        });
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 99.0, 0.78, clear_tint);
        }

        // Mode dropdown sheet when clicked (drops cleanly BELOW ALL header rows + opaque dark-glass backing!)
        if self.show_mode_menu {
            let mode_y = if compact { top_safe + 140.0 } else { top_safe + 50.0 };
            let r = egui::Area::new(egui::Id::new("mode_dropdown"))
                .anchor(
                    if compact { egui::Align2::CENTER_TOP } else { egui::Align2::LEFT_TOP },
                    [if compact { 0.0 } else { 14.0 }, mode_y],
                )
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    modal_frame.show(ui, |ui| {
                        ui.set_max_width((screen.width() - 32.0).min(420.0));
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Select Game Mode")
                                    .strong()
                                    .size(13.5)
                                    .color(egui::Color32::from_rgb(248, 214, 122)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Close").clicked() {
                                    self.show_mode_menu = false;
                                }
                            });
                        });
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            for m in [
                                GameMode::VsAi,
                                GameMode::Local2P,
                                GameMode::LichessOnline,
                                GameMode::LichessTv,
                                GameMode::Puzzle,
                                GameMode::Cinema,
                                GameMode::Sandbox,
                                GameMode::Vision,
                            ] {
                                if ui
                                    .selectable_label(self.game_mode == m, m.label())
                                    .clicked()
                                {
                                    self.show_mode_menu = false;
                                    self.new_game(m, self.player_color);
                                }
                            }
                        });
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 22.0, 0.88, deep_tint);
        }

        // 5. CONTEXTUAL MODE STRIP (Cleanly spaced below Top Bar / Compact Clock Ribbon — ZERO OVERLAP!)
        let has_context = matches!(
            self.game_mode,
            GameMode::LichessTv | GameMode::Puzzle | GameMode::Cinema | GameMode::Sandbox | GameMode::Vision
        ) || self.premove.is_some()
            || self.pending_confirm.is_some()
            || self.retry_mistake.is_some();
        if has_context {
            let ctx_y = if compact { top_safe + 138.0 } else { top_safe + 50.0 };
            let r = egui::Area::new(egui::Id::new("context_strip"))
                .anchor(egui::Align2::CENTER_TOP, [0.0, ctx_y])
                .show(ctx, |ui| {
                    glass_frame.show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if let Some((ply_idx, rboard, best_mv, status)) = self.retry_mistake.clone() {
                                let solved = status.starts_with("Spot on!");
                                ui.label(
                                    egui::RichText::new(format!("RETRY PLY {ply_idx}: {status}"))
                                        .strong()
                                        .size(12.0)
                                        .color(if solved {
                                            egui::Color32::from_rgb(122, 245, 194)
                                        } else {
                                            egui::Color32::from_rgb(255, 224, 128)
                                        }),
                                );
                                if !solved && ui.small_button("Reveal Best").clicked() {
                                    let best_san = rboard.move_to_san(best_mv);
                                    self.hint_move = Some(best_mv);
                                    self.retry_mistake = Some((
                                        ply_idx,
                                        rboard,
                                        best_mv,
                                        format!("Best move: {best_san} — play it on the board!"),
                                    ));
                                    self.show_toast(format!("Best move was {best_san}"));
                                }
                                if self
                                    .game_review
                                    .as_ref()
                                    .is_some_and(|r| !r.key_moments.is_empty())
                                    && ui.small_button("Next Mistake").clicked()
                                {
                                    self.next_retry_mistake();
                                }
                                if ui.small_button("Exit Retry").clicked() {
                                    self.retry_mistake = None;
                                    self.hint_move = None;
                                    self.selected_sq = None;
                                    self.legal_for_selected.clear();
                                    self.shadow_dirty = true;
                                }
                                return;
                            }
                            if let Some(cmv) = self.pending_confirm {
                                let san = self.board.move_to_san(cmv);
                                ui.label(
                                    egui::RichText::new(format!("Confirm Move {san}?"))
                                        .strong()
                                        .color(egui::Color32::from_rgb(255, 224, 128)),
                                );
                                if ui.button("Play").clicked() {
                                    self.pending_confirm = None;
                                    self.execute_move(cmv, false);
                                }
                                if ui.button("Cancel").clicked() {
                                    self.pending_confirm = None;
                                }
                                return;
                            }
                            if let Some((pf, pt)) = self.premove {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "PREMOVE: {} -> {}",
                                        sq_name(pf),
                                        sq_name(pt)
                                    ))
                                    .strong()
                                    .color(egui::Color32::from_rgb(208, 152, 255)),
                                );
                                if ui.small_button("Clear").clicked() {
                                    self.premove = None;
                                }
                                return;
                            }
                            match self.game_mode {
                                GameMode::LichessTv => {
                                    ui.label(
                                        egui::RichText::new("LIVE TV")
                                            .strong()
                                            .color(egui::Color32::from_rgb(255, 108, 108)),
                                    );
                                    for ch in ["top", "bullet", "blitz", "rapid", "classical"] {
                                        if ui
                                            .selectable_label(self.tv_channel == ch, ch.to_uppercase())
                                            .clicked()
                                        {
                                            self.tv_channel = ch.to_string();
                                            self.lichess.start_tv_stream(ch);
                                            self.show_toast(format!("Switching Lichess TV to {ch}..."));
                                        }
                                    }
                                }
                                GameMode::Puzzle => {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} ({}) | Streak {}",
                                            self.puzzle_title, self.puzzle_rating, self.puzzle_streak
                                        ))
                                        .strong()
                                        .size(11.5),
                                    );
                                    if ui.button("Hint").clicked() {
                                        if let Some(uci) = self.puzzle_sol.get(self.puzzle_step) {
                                            if let Some(m) = self.board.parse_uci(uci) {
                                                self.hint_move = Some(m);
                                                self.show_toast(format!(
                                                    "Tactic Hint: {}",
                                                    self.board.move_to_san(m)
                                                ));
                                            }
                                        }
                                    }
                                    if ui.button("Reveal").clicked() {
                                        if let Some(uci) = self.puzzle_sol.get(self.puzzle_step).cloned() {
                                            if let Some(m) = self.board.parse_uci(&uci) {
                                                self.puzzle_revealed = true;
                                                self.puzzle_streak = 0;
                                                self.execute_move(m, false);
                                            }
                                        }
                                    }
                                    if ui.button("Next >").clicked() {
                                        self.load_next_puzzle();
                                    }
                                    if ui.button("Lichess Daily").clicked() {
                                        self.lichess.fetch_daily_puzzle();
                                    }
                                }
                                GameMode::Cinema => {
                                    let cg = &CINEMA_GAMES[self.cinema_idx % CINEMA_GAMES.len()];
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} ({}/{})",
                                            cg.title,
                                            self.cinema_step,
                                            cg.moves.len()
                                        ))
                                        .strong()
                                        .size(11.5),
                                    );
                                    if ui
                                        .button(if self.cinema_playing { "Pause" } else { "Play" })
                                        .clicked()
                                    {
                                        self.cinema_playing = !self.cinema_playing;
                                    }
                                    if ui.button("Next Game").clicked() {
                                        self.start_cinema(self.cinema_idx + 1);
                                    }
                                    ui.add(
                                        egui::Slider::new(&mut self.cinema_speed, 0.4..=2.5)
                                            .text("Spd"),
                                    );
                                }
                                GameMode::Sandbox => {
                                    ui.label(egui::RichText::new("SANDBOX").strong());
                                    if ui.button("Reset").clicked() {
                                        self.new_game(GameMode::Sandbox, self.orientation);
                                    }
                                    if ui.button("Play Engine Move").clicked() {
                                        self.trigger_ai_search(false);
                                    }
                                }
                                GameMode::Vision => {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "TAP: {}",
                                            sq_name(self.vision_target).to_uppercase()
                                        ))
                                        .strong()
                                        .size(15.0)
                                        .color(egui::Color32::from_rgb(122, 255, 206)),
                                    );
                                    ui.separator();
                                    ui.label(
                                        egui::RichText::new(format!("{:.1}s", self.vision_timer))
                                            .monospace()
                                            .strong()
                                            .color(if self.vision_timer < 8.0 {
                                                egui::Color32::from_rgb(255, 112, 112)
                                            } else {
                                                egui::Color32::WHITE
                                            }),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Score {} (Best {})",
                                            self.vision_score, self.vision_best
                                        ))
                                        .strong()
                                        .color(egui::Color32::from_rgb(255, 224, 128)),
                                    );
                                    if ui.button("Restart").clicked() {
                                        self.start_vision_blitz();
                                    }
                                }
                                _ => {}
                            }
                        });
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 99.0, 0.68, deep_tint);
        }

        // 5B. CINEMATIC CENTER-TOP CALLOUT BANNER (CHECK!, CHECKMATE!, CASTLED!, PROMOTION!)
        if self.callout_timer > 0.0 && !self.callout_text.is_empty() {
            let alpha_f = (self.callout_timer / 0.45).min(1.0);
            let banner_y = if has_context {
                if compact { top_safe + 186.0 } else { top_safe + 102.0 }
            } else if compact {
                top_safe + 140.0
            } else {
                top_safe + 56.0
            };
            let r = egui::Area::new(egui::Id::new("callout_banner"))
                .anchor(egui::Align2::CENTER_TOP, [0.0, banner_y])
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .inner_margin(egui::Margin::symmetric(22.0, 8.0))
                        .show(ui, |ui| {
                            let c = self.callout_color;
                            ui.label(
                                egui::RichText::new(self.callout_text.as_str())
                                    .strong()
                                    .size(19.0)
                                    .color(egui::Color32::from_rgba_unmultiplied(
                                        c.r(),
                                        c.g(),
                                        c.b(),
                                        (255.0 * alpha_f) as u8,
                                    )),
                            );
                        });
                })
                .response
                .rect;
            push_glass(glass, r, 99.0, 0.78 * alpha_f, deep_tint);
        }

        // 6. ZERO-OVERLAP ADAPTIVE MATCH DECK!
        // - Landscape (>= 900px): Anchored cleanly at BOTTOM-LEFT [54.0, -14.0] (beside Eval Bar, clear of Top Bar, Sky, Mode Dropdown & Bottom Dock!)
        // - Compact / Portrait (< 900px): Slim 1-row Horizontal Clock Ribbon at CENTER_TOP [0.0, 58.0] (never covers the chessboard!)
        let fmt_t = |s: f32, unlimited: bool| {
            if unlimited {
                "--:--".to_string()
            } else if s < 20.0 {
                let clamped = s.max(0.0);
                let sec = clamped.floor() as u32;
                let tenths = ((clamped - sec as f32) * 10.0) as u32;
                format!("0:{:02}.{}", sec, tenths)
            } else {
                let sec = s.max(0.0) as u32;
                format!("{:02}:{:02}", sec / 60, sec % 60)
            }
        };
        let eff_clock_base = self.active_clock_base_sec();
        let unlim = eff_clock_base <= 0.0;

        if compact {
            let short_name = |name: &str| -> String {
                let trimmed = name.trim();
                if trimmed.chars().count() <= 13 {
                    trimmed.to_string()
                } else {
                    let s: String = trimmed.chars().take(12).collect();
                    format!("{s}…")
                }
            };
            let w_mat: i32 = self.captured_by_white.iter().map(|k| k.value() / 100).sum();
            let b_mat: i32 = self.captured_by_black.iter().map(|k| k.value() / 100).sum();
            let w_diff = if w_mat > b_mat { format!(" +{}", w_mat - b_mat) } else { String::new() };
            let b_diff = if b_mat > w_mat { format!(" +{}", b_mat - w_mat) } else { String::new() };
            let opp_draw = self.is_online_active()
                && if self.player_color == Color::White {
                    self.online_bdraw
                } else {
                    self.online_wdraw
                };
            let opp_tb = self.is_online_active()
                && if self.player_color == Color::White {
                    self.online_btakeback
                } else {
                    self.online_wtakeback
                };
            let opp_gone = self.is_online_active() && self.online_opponent_gone;
            let urgent_online = opp_draw || opp_tb || opp_gone;

            let r = egui::Area::new(egui::Id::new("clock_ribbon_compact"))
                .anchor(egui::Align2::CENTER_TOP, [0.0, top_safe + 94.0])
                .show(ctx, |ui| {
                    glass_frame.show(ui, |ui| {
                        ui.set_max_width((screen.width() - 20.0).max(260.0));
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                let w_active = self.board.side == Color::White;
                                let b_active = !w_active;
                                let w_low = !unlim && self.white_time < 20.0;
                                let b_low = !unlim && self.black_time < 20.0;
                                ui.label(
                                    egui::RichText::new(format!(
                                        "W: {}{} {}",
                                        short_name(&self.white_name),
                                        w_diff,
                                        fmt_t(self.white_time, unlim)
                                    ))
                                    .monospace()
                                    .strong()
                                    .size(12.5)
                                    .color(if w_low {
                                        egui::Color32::from_rgb(255, 102, 108)
                                    } else if w_active {
                                        egui::Color32::from_rgb(122, 206, 255)
                                    } else {
                                        egui::Color32::from_rgb(200, 210, 228)
                                    }),
                                );
                                ui.separator();
                                ui.label(
                                    egui::RichText::new(format!(
                                        "B: {}{} {}",
                                        short_name(&self.black_name),
                                        b_diff,
                                        fmt_t(self.black_time, unlim)
                                    ))
                                    .monospace()
                                    .strong()
                                    .size(12.5)
                                    .color(if b_low {
                                        egui::Color32::from_rgb(255, 102, 108)
                                    } else if b_active {
                                        egui::Color32::from_rgb(255, 130, 140)
                                    } else {
                                        egui::Color32::from_rgb(200, 210, 228)
                                    }),
                                );
                                let act_lbl = if opp_gone {
                                    "Claim Win!"
                                } else if opp_tb {
                                    "Takeback!"
                                } else if opp_draw {
                                    "Draw Offer!"
                                } else if self.is_online_active() {
                                    "Match"
                                } else {
                                    "Actions"
                                };
                                let act_btn = egui::Button::new(
                                    egui::RichText::new(act_lbl).strong().size(12.0).color(
                                        if urgent_online {
                                            egui::Color32::from_rgb(18, 14, 6)
                                        } else {
                                            egui::Color32::from_rgb(248, 220, 134)
                                        },
                                    ),
                                )
                                .min_size(egui::vec2(58.0, 28.0))
                                .fill(if urgent_online {
                                    egui::Color32::from_rgb(248, 208, 102)
                                } else {
                                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                                })
                                .rounding(99.0);
                                if ui.add(act_btn).clicked() {
                                    self.show_mobile_actions = !self.show_mobile_actions;
                                }
                            });

                            // Slim horizontal advantage gauge on mobile (hidden during live Lichess Fair Play!)
                            if !online_fair_play {
                                ui.add_space(2.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(fmt_cp_eval(self.eval_cp))
                                            .monospace()
                                            .size(10.5)
                                            .strong()
                                            .color(egui::Color32::from_rgb(248, 224, 142)),
                                    );
                                    let bar_w = (ui.available_width()).max(90.0);
                                    let (rail, _) = ui.allocate_exact_size(
                                        egui::vec2(bar_w, 5.0),
                                        egui::Sense::hover(),
                                    );
                                    let p = ui.painter();
                                    p.rect_filled(
                                        rail,
                                        egui::Rounding::same(3.0),
                                        egui::Color32::from_rgb(64, 24, 34),
                                    );
                                    let w_frac = (0.5 + (self.eval_cp as f32 / 900.0).tanh() * 0.48)
                                        .clamp(0.04, 0.96);
                                    p.rect_filled(
                                        egui::Rect::from_min_size(
                                            rail.min,
                                            egui::vec2(rail.width() * w_frac, rail.height()),
                                        ),
                                        egui::Rounding::same(3.0),
                                        egui::Color32::from_rgb(234, 244, 255),
                                    );
                                });
                            }
                        });
                    });
                })
                .response
                .rect;
            push_glass_acc(glass, r, 99.0, 0.82, deep_tint, turn_accent);
        } else {
            let r = egui::Area::new(egui::Id::new("clock_plate"))
                .anchor(egui::Align2::LEFT_BOTTOM, [54.0, bot_safe])
                .show(ctx, |ui| {
                    card_frame.show(ui, |ui| {
                        ui.set_min_width(236.0);
                        ui.horizontal(|ui| {
                            let status_txt = if self.is_reviewing() {
                                format!(
                                    "Review {}/{}",
                                    self.review_ply.unwrap_or(0),
                                    self.history.len()
                                )
                            } else if self.ai_thinking {
                                "AI Thinking...".to_string()
                            } else if self.board.side == Color::White {
                                "Agatha to move".to_string()
                            } else {
                                "Mason to move".to_string()
                            };
                            ui.label(
                                egui::RichText::new(status_txt)
                                    .size(13.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(252, 222, 132)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .small_button(if self.deck_collapsed { "+" } else { "-" })
                                    .clicked()
                                {
                                    self.deck_collapsed = !self.deck_collapsed;
                                }
                            });
                        });

                        if !self.deck_collapsed {
                            // Clean clickable Opening Name Pill right inside the Match Deck (zero Top-Bar crowding!)
                            if !self.opening_name.is_empty() && self.opening_name != "Starting Position" {
                                ui.add_space(2.0);
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new(self.opening_name.as_str())
                                                .size(11.5)
                                                .color(egui::Color32::from_rgb(152, 234, 255)),
                                        )
                                        .fill(egui::Color32::from_rgba_unmultiplied(30, 88, 164, 96))
                                        .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(120, 210, 255, 115)))
                                        .rounding(99.0),
                                    )
                                    .clicked()
                                {
                                    if online_fair_play {
                                        self.show_toast("Opening Explorer is disabled during live Lichess games (Fair Play)!");
                                    } else {
                                        self.show_ledger = true;
                                        self.ledger_tab = LedgerTab::Book;
                                        self.lichess.fetch_opening_book(self.board.to_fen(), self.book_masters);
                                    }
                                }
                            }

                            let draw_clock_bar = |ui: &mut egui::Ui, rem: f32, base: f32, active: bool, col: egui::Color32| {
                                if base <= 0.0 {
                                    return;
                                }
                                let frac = (rem / base).clamp(0.0, 1.0);
                                let (bar_r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), egui::Sense::hover());
                                let p = ui.painter();
                                p.rect_filled(bar_r, egui::Rounding::same(2.0), egui::Color32::from_rgba_unmultiplied(255, 255, 255, 28));
                                let fill_col = if rem < 20.0 {
                                    egui::Color32::from_rgb(255, 76, 86)
                                } else if active {
                                    col
                                } else {
                                    egui::Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 125)
                                };
                                let filled = egui::Rect::from_min_size(bar_r.min, egui::vec2(bar_r.width() * frac, bar_r.height()));
                                p.rect_filled(filled, egui::Rounding::same(2.0), fill_col);
                            };
                            let fmt_caps = |caps: &[PieceKind]| -> String {
                                let mut s = String::new();
                                for k in [
                                    PieceKind::Queen,
                                    PieceKind::Rook,
                                    PieceKind::Bishop,
                                    PieceKind::Knight,
                                    PieceKind::Pawn,
                                ] {
                                    for &c in caps {
                                        if c == k {
                                            s.push(k.char_upper());
                                        }
                                    }
                                }
                                s
                            };
                            let w_mat: i32 = self.captured_by_white.iter().map(|k| k.value() / 100).sum();
                            let b_mat: i32 = self.captured_by_black.iter().map(|k| k.value() / 100).sum();

                            ui.separator();
                            // Mason (Black) Row
                            let b_active = self.board.side == Color::Black;
                            egui::Frame::none()
                                .fill(if b_active {
                                    egui::Color32::from_rgba_unmultiplied(245, 76, 88, 38)
                                } else {
                                    egui::Color32::TRANSPARENT
                                })
                                .rounding(egui::Rounding::same(9.0))
                                .inner_margin(egui::Margin::symmetric(6.0, 4.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (dot, _) = ui.allocate_exact_size(egui::vec2(15.0, 17.0), egui::Sense::hover());
                                        let dc = dot.center();
                                        ui.painter().add(egui::Shape::convex_polygon(
                                            vec![
                                                egui::pos2(dc.x - 5.5, dc.y - 6.5),
                                                egui::pos2(dc.x + 5.5, dc.y - 6.5),
                                                egui::pos2(dc.x + 5.5, dc.y + 1.0),
                                                egui::pos2(dc.x, dc.y + 7.0),
                                                egui::pos2(dc.x - 5.5, dc.y + 1.0),
                                            ],
                                            egui::Color32::from_rgb(186, 28, 38),
                                            egui::Stroke::new(1.2_f32, egui::Color32::from_rgb(248, 204, 102)),
                                        ));
                                        ui.label(
                                            egui::RichText::new(self.black_name.as_str())
                                                .strong()
                                                .size(13.5)
                                                .color(if b_active {
                                                    egui::Color32::from_rgb(255, 228, 146)
                                                } else {
                                                    egui::Color32::WHITE
                                                }),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(
                                                egui::RichText::new(fmt_t(self.black_time, unlim))
                                                    .monospace()
                                                    .strong()
                                                    .size(15.5)
                                                    .color(if !unlim && self.black_time < 20.0 {
                                                        egui::Color32::from_rgb(255, 118, 118)
                                                    } else {
                                                        egui::Color32::WHITE
                                                    }),
                                            );
                                        });
                                    });
                                    draw_clock_bar(ui, self.black_time, eff_clock_base, b_active, egui::Color32::from_rgb(245, 92, 98));
                                });
                            if !self.captured_by_black.is_empty() {
                                let diff = b_mat - w_mat;
                                let suffix = if diff > 0 { format!(" +{diff}") } else { String::new() };
                                ui.label(
                                    egui::RichText::new(format!("{}{}", fmt_caps(&self.captured_by_black), suffix))
                                        .monospace()
                                        .size(11.5)
                                        .color(egui::Color32::from_rgb(245, 178, 178)),
                                );
                            }

                            ui.separator();
                            // Agatha (White) Row
                            let w_active = self.board.side == Color::White;
                            egui::Frame::none()
                                .fill(if w_active {
                                    egui::Color32::from_rgba_unmultiplied(64, 154, 255, 38)
                                } else {
                                    egui::Color32::TRANSPARENT
                                })
                                .rounding(egui::Rounding::same(9.0))
                                .inner_margin(egui::Margin::symmetric(6.0, 4.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (dot, _) = ui.allocate_exact_size(egui::vec2(15.0, 17.0), egui::Sense::hover());
                                        let dc = dot.center();
                                        ui.painter().add(egui::Shape::convex_polygon(
                                            vec![
                                                egui::pos2(dc.x - 5.5, dc.y - 6.5),
                                                egui::pos2(dc.x + 5.5, dc.y - 6.5),
                                                egui::pos2(dc.x + 5.5, dc.y + 1.0),
                                                egui::pos2(dc.x, dc.y + 7.0),
                                                egui::pos2(dc.x - 5.5, dc.y + 1.0),
                                            ],
                                            egui::Color32::from_rgb(28, 96, 214),
                                            egui::Stroke::new(1.2_f32, egui::Color32::from_rgb(248, 204, 102)),
                                        ));
                                        ui.label(
                                            egui::RichText::new(self.white_name.as_str())
                                                .strong()
                                                .size(13.5)
                                                .color(if w_active {
                                                    egui::Color32::from_rgb(255, 228, 146)
                                                } else {
                                                    egui::Color32::WHITE
                                                }),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(
                                                egui::RichText::new(fmt_t(self.white_time, unlim))
                                                    .monospace()
                                                    .strong()
                                                    .size(15.5)
                                                    .color(if !unlim && self.white_time < 20.0 {
                                                        egui::Color32::from_rgb(255, 118, 118)
                                                    } else {
                                                        egui::Color32::WHITE
                                                    }),
                                            );
                                        });
                                    });
                                    draw_clock_bar(ui, self.white_time, eff_clock_base, w_active, egui::Color32::from_rgb(104, 186, 255));
                                });
                            if !self.captured_by_white.is_empty() {
                                let diff = w_mat - b_mat;
                                let suffix = if diff > 0 { format!(" +{diff}") } else { String::new() };
                                ui.label(
                                    egui::RichText::new(format!("{}{}", fmt_caps(&self.captured_by_white), suffix))
                                        .monospace()
                                        .size(11.5)
                                        .color(egui::Color32::from_rgb(178, 220, 255)),
                                );
                            }

                            if matches!(self.game_mode, GameMode::VsAi | GameMode::Local2P) {
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if ui.small_button("Draw").clicked() {
                                        self.drawn_by_agreement = true;
                                        storage::clear_active_game(&self.data_dir);
                                        self.show_toast("Game Drawn by Agreement");
                                    }
                                    if ui.small_button("Resign").clicked() {
                                        self.confirm_action = Some(ConfirmAction::Resign);
                                    }
                                    if !self.history.is_empty() && ui.small_button("Report").clicked() {
                                        self.show_accuracy = true;
                                    }
                                });
                            } else if self.game_mode == GameMode::LichessOnline {
                                ui.add_space(4.0);
                                let badge = format!(
                                    "LIVE · {} · {}",
                                    self.online_speed.to_uppercase(),
                                    if self.online_rated { "RATED" } else { "CASUAL" }
                                );
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        egui::RichText::new(badge)
                                            .monospace()
                                            .strong()
                                            .size(10.5)
                                            .color(egui::Color32::from_rgb(112, 245, 186)),
                                    );
                                    if !self.online_stream_status.is_empty() {
                                        ui.label(
                                            egui::RichText::new(format!("· {}", self.online_stream_status))
                                                .size(10.0)
                                                .color(egui::Color32::from_rgb(255, 214, 122)),
                                        );
                                    }
                                });
                                let opp_draw = if self.player_color == Color::White {
                                    self.online_bdraw
                                } else {
                                    self.online_wdraw
                                };
                                let opp_tb = if self.player_color == Color::White {
                                    self.online_btakeback
                                } else {
                                    self.online_wtakeback
                                };
                                if self.is_online_active() {
                                    if opp_draw {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new("Draw offered:")
                                                    .strong()
                                                    .size(11.5)
                                                    .color(egui::Color32::from_rgb(255, 224, 118)),
                                            );
                                            if let Some(gid) = self.online_game_id.clone() {
                                                if ui.small_button("Accept").clicked() {
                                                    self.lichess.handle_draw(&gid, true);
                                                }
                                                if ui.small_button("Decline").clicked() {
                                                    self.lichess.handle_draw(&gid, false);
                                                }
                                            }
                                        });
                                    }
                                    if opp_tb {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new("Takeback requested:")
                                                    .strong()
                                                    .size(11.5)
                                                    .color(egui::Color32::from_rgb(152, 234, 255)),
                                            );
                                            if let Some(gid) = self.online_game_id.clone() {
                                                if ui.small_button("Accept").clicked() {
                                                    self.lichess.handle_takeback(&gid, true);
                                                }
                                                if ui.small_button("Decline").clicked() {
                                                    self.lichess.handle_takeback(&gid, false);
                                                }
                                            }
                                        });
                                    }
                                    if self.online_opponent_gone {
                                        ui.horizontal_wrapped(|ui| {
                                            let gone_lbl = match self.online_claim_win_secs {
                                                Some(s) if s > 0 => format!("Opponent left ({s}s)"),
                                                _ => "Opponent left!".to_string(),
                                            };
                                            ui.label(
                                                egui::RichText::new(gone_lbl)
                                                    .strong()
                                                    .size(11.2)
                                                    .color(egui::Color32::from_rgb(255, 198, 108)),
                                            );
                                            if let Some(gid) = self.online_game_id.clone() {
                                                if ui.small_button("Claim Victory").clicked() {
                                                    self.lichess.claim_victory(&gid);
                                                }
                                            }
                                        });
                                    }
                                    ui.horizontal_wrapped(|ui| {
                                        if let Some(gid) = self.online_game_id.clone() {
                                            if self.history.len() < 2 {
                                                if ui.small_button("Abort").clicked() {
                                                    self.confirm_action = Some(ConfirmAction::Abort);
                                                }
                                            } else {
                                                if ui.small_button("Offer Draw").clicked() {
                                                    self.lichess.handle_draw(&gid, true);
                                                }
                                                if ui.small_button("Request Takeback").clicked() {
                                                    self.lichess.handle_takeback(&gid, true);
                                                    self.show_toast("Takeback requested");
                                                }
                                                if ui.small_button("Resign").clicked() {
                                                    self.confirm_action = Some(ConfirmAction::Resign);
                                                }
                                            }
                                        }
                                        if ui.small_button(format!("Chat ({})", self.online_chat.len())).clicked() {
                                            self.show_ledger = true;
                                            self.ledger_tab = LedgerTab::Chat;
                                        }
                                    });
                                } else {
                                    ui.horizontal_wrapped(|ui| {
                                        if !self.online_opponent_username.is_empty()
                                            && ui.small_button("Rematch").clicked()
                                        {
                                            self.request_online_rematch();
                                        }
                                        if ui.small_button("New Online Match").clicked() {
                                            self.show_lobby = true;
                                        }
                                        if !self.history.is_empty() && ui.small_button("Analyze").clicked() {
                                            self.show_ledger = true;
                                            self.ledger_tab = LedgerTab::Engine;
                                            self.trigger_multi_pv();
                                        }
                                    });
                                }
                            }
                        }
                    });
                })
                .response
                .rect;
            push_glass_acc(glass, r, 22.0, 0.82, deep_tint, turn_accent);
        }

        // 7. GAME-OVER QUICK BAR (Stacks cleanly above Armory Shelf & Android Gesture Bar!)
        let is_gameover = self.game_over_status().is_some();
        if let Some(go_title) = self.game_over_status() {
            let go_y = if self.show_dock_extra { bot_safe - 112.0 } else { bot_safe - 56.0 };
            let r = egui::Area::new(egui::Id::new("gameover_bar"))
                .anchor(egui::Align2::CENTER_BOTTOM, [0.0, go_y])
                .show(ctx, |ui| {
                    glass_frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(go_title)
                                    .strong()
                                    .size(14.5)
                                    .color(egui::Color32::from_rgb(255, 226, 130)),
                            );
                            if ui.button("Rematch").clicked() {
                                if self.game_mode == GameMode::LichessOnline {
                                    self.request_online_rematch();
                                } else {
                                    self.new_game(self.game_mode, self.player_color.opp());
                                }
                            }
                            if ui.button("Review").clicked() {
                                self.review_ply = Some(0);
                                self.show_ledger = true;
                                self.ledger_tab = LedgerTab::Moves;
                                if self.game_review.is_none() && !self.review_running {
                                    self.start_game_review();
                                }
                            }
                            if ui.button("Coach Report").clicked() {
                                self.show_accuracy = true;
                                if self.game_review.is_none() && !self.review_running {
                                    self.start_game_review();
                                }
                            }
                            if ui.button("Lobby").clicked() {
                                self.show_lobby = true;
                            }
                        });
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 99.0, 0.84, deep_tint);
        }

        // 8A. EXPANDABLE ARMORY SHELF ABOVE DOCK (ZERO OVERLAP!)
        if self.show_dock_extra {
            let r = egui::Area::new(egui::Id::new("dock_extra_shelf"))
                .anchor(egui::Align2::CENTER_BOTTOM, [0.0, bot_safe - 56.0])
                .show(ctx, |ui| {
                    glass_frame.show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let san_resp = ui.add(
                                egui::TextEdit::singleline(&mut self.san_input)
                                    .desired_width(82.0)
                                    .hint_text("e4, Nf3 [/]"),
                            );
                            if self.focus_san_next {
                                san_resp.request_focus();
                                self.focus_san_next = false;
                            }
                            if san_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                let txt = self.san_input.trim().to_string();
                                if !txt.is_empty() {
                                    if let Some(mv) = self.board.parse_san(&txt).or_else(|| self.board.parse_uci(&txt)) {
                                        self.san_input.clear();
                                        self.execute_move(mv, false);
                                    } else {
                                        self.show_toast(format!("Illegal or unknown move: {txt}"));
                                    }
                                }
                            }
                            ui.separator();
                            if ui.button("Z-").clicked() {
                                self.zoom_by(0.86);
                            }
                            if ui.button("Z+").clicked() {
                                self.zoom_by(1.16);
                            }
                            if ui
                                .button(format!("Anim: {}", self.move_style.short()))
                                .clicked()
                            {
                                self.move_style = self.move_style.next();
                                self.show_toast(format!("Move Animation: {}", self.move_style.label()));
                            }
                            if self.visual_mode != VisualMode::LichessFlat
                                && ui
                                    .button(format!("Cam: {}", CAM_PRESETS[self.cam_preset_idx].name))
                                    .clicked()
                            {
                                self.apply_cam_preset(self.cam_preset_idx + 1);
                            }
                            if ui.button("Flip").clicked() {
                                self.orientation = self.orientation.opp();
                                self.apply_cam_preset(self.cam_preset_idx);
                            }
                            // 5 Tactile Circular Theme Swatches (Lichess 2D Board Palettes in Lichess mode; 3D Realms otherwise!)
                            if self.visual_mode == VisualMode::LichessFlat {
                                let l_swatches: &[(egui::Color32, egui::Color32, &str)] = &[
                                    (egui::Color32::from_rgb(238, 228, 206), egui::Color32::from_rgb(76, 114, 126), "Agatha Slate"),
                                    (egui::Color32::from_rgb(242, 220, 184), egui::Color32::from_rgb(176, 130, 92), "Tournament Walnut"),
                                    (egui::Color32::from_rgb(232, 238, 226), egui::Color32::from_rgb(84, 136, 98), "Championship Emerald"),
                                    (egui::Color32::from_rgb(226, 232, 240), egui::Color32::from_rgb(104, 126, 158), "Lichess Blue-Steel"),
                                    (egui::Color32::from_rgb(234, 226, 210), egui::Color32::from_rgb(86, 82, 92), "Royal Obsidian-Gold"),
                                    (egui::Color32::from_rgb(240, 217, 181), egui::Color32::from_rgb(181, 136, 99), "Classic Lichess Brown"),
                                    (egui::Color32::from_rgb(238, 234, 222), egui::Color32::from_rgb(56, 98, 168), "Agatha Royal Cobalt"),
                                ];
                                for (si, &(c_a, c_b, name)) in l_swatches.iter().enumerate() {
                                    let (sr, sresp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::click());
                                    let sp = ui.painter();
                                    sp.circle_filled(sr.center(), 7.5, c_a);
                                    sp.circle_filled(sr.center() + egui::vec2(2.0, 2.0), 3.6, c_b);
                                    if self.lichess_palette_idx == si {
                                        sp.circle_stroke(sr.center(), 8.8, egui::Stroke::new(1.8, egui::Color32::from_rgb(248, 214, 112)));
                                    }
                                    if sresp.on_hover_text(name).clicked() {
                                        self.lichess_palette_idx = si;
                                        self.show_toast(format!("Lichess Board: {name}"));
                                    }
                                }
                            } else {
                                let swatches: &[(egui::Color32, egui::Color32, &str)] = &[
                                    (egui::Color32::from_rgb(66, 146, 248), egui::Color32::from_rgb(232, 62, 74), "Agatha vs Mason"),
                                    (egui::Color32::from_rgb(68, 194, 152), egui::Color32::from_rgb(245, 202, 92), "Songs of Conquest"),
                                    (egui::Color32::from_rgb(44, 212, 245), egui::Color32::from_rgb(120, 96, 255), "Cyber Holodeck"),
                                    (egui::Color32::from_rgb(186, 108, 245), egui::Color32::from_rgb(246, 120, 140), "Arcane Sanctum"),
                                    (egui::Color32::from_rgb(218, 168, 108), egui::Color32::from_rgb(132, 82, 46), "Grandmaster Walnut"),
                                ];
                                for (si, &(c_a, c_b, name)) in swatches.iter().enumerate() {
                                    let (sr, sresp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::click());
                                    let sp = ui.painter();
                                    sp.circle_filled(sr.center(), 7.5, c_a);
                                    sp.circle_filled(sr.center() + egui::vec2(2.0, 2.0), 3.4, c_b);
                                    if self.theme_idx == si {
                                        sp.circle_stroke(sr.center(), 8.8, egui::Stroke::new(1.8, egui::Color32::from_rgb(248, 214, 112)));
                                    }
                                    if sresp.on_hover_text(name).clicked() {
                                        self.theme_idx = si;
                                        self.show_toast(format!("Realm: {name}"));
                                    }
                                }
                            }
                            if ui
                                .selectable_label(self.show_heatmap, "Heatmap")
                                .clicked()
                            {
                                self.show_heatmap = !self.show_heatmap;
                            }
                            if ui
                                .selectable_label(self.show_threats, "Radar")
                                .clicked()
                            {
                                self.show_threats = !self.show_threats;
                            }
                            if ui
                                .selectable_label(!self.sound.muted, if self.sound.muted { "Muted" } else { "Audio" })
                                .clicked()
                            {
                                let next_m = !self.sound.muted;
                                self.sound.set_muted(next_m);
                            }
                            if ui.button("Cmd").clicked() {
                                self.show_cmd_palette = true;
                            }
                        });
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 22.0, 0.84, deep_tint);
        }

        // 8A2. LICHESS 2D TOUCH TACTICAL ARROW PALETTE PILL (Only shown when drawing arrows or when arrows exist!)
        if self.visual_mode == VisualMode::LichessFlat
            && !self.show_dock_extra
            && (self.arrow_draw_mode_2d || !self.arrows.is_empty())
        {
            let r = egui::Area::new(egui::Id::new("arrow_tools_2d"))
                .anchor(egui::Align2::CENTER_BOTTOM, [0.0, bot_safe - 46.0])
                .show(ctx, |ui| {
                    glass_frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(if self.arrow_draw_mode_2d { "Drag/Tap Arrow:" } else { "Arrows:" })
                                    .size(11.5)
                                    .color(egui::Color32::from_rgb(225, 232, 245)),
                            );
                            let swatches = [
                                ("Gold", egui::Color32::from_rgb(242, 184, 52)),
                                ("Red", egui::Color32::from_rgb(238, 66, 68)),
                                ("Blue", egui::Color32::from_rgb(68, 154, 248)),
                                ("Green", egui::Color32::from_rgb(54, 212, 148)),
                            ];
                            for (ci, (lbl, col)) in swatches.iter().enumerate() {
                                let sel = self.arrow_color_idx_2d == ci;
                                let btn = egui::Button::new(
                                    egui::RichText::new(*lbl)
                                        .size(11.0)
                                        .strong()
                                        .color(if sel { egui::Color32::from_rgb(16, 16, 20) } else { *col }),
                                )
                                .fill(if sel { *col } else { egui::Color32::from_rgba_unmultiplied(28, 32, 42, 210) })
                                .stroke(egui::Stroke::new(1.0, *col))
                                .rounding(99.0);
                                if ui.add(btn).clicked() {
                                    self.arrow_color_idx_2d = ci;
                                    self.arrow_draw_mode_2d = true;
                                }
                            }
                            if !self.arrows.is_empty() && ui.small_button("Clear").clicked() {
                                self.arrows.clear();
                            }
                            if self.arrow_draw_mode_2d && ui.small_button("Done").clicked() {
                                self.arrow_draw_mode_2d = false;
                            }
                        });
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 99.0, 0.84, deep_tint);
        }

        // 8B. COMPACT PRIMARY BOTTOM COMMAND DOCK (ANDROID GESTURE-BAR SAFE & WRAPS ON NARROW PHONES!)
        let r = egui::Area::new(egui::Id::new("bottom_dock"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, bot_safe])
            .show(ctx, |ui| {
                glass_frame.show(ui, |ui| {
                    ui.set_max_width((screen.width() - 18.0).max(260.0));
                    ui.horizontal_wrapped(|ui| {
                        let new_btn = egui::Button::new(
                            egui::RichText::new("+ New")
                                .strong()
                                .color(egui::Color32::from_rgb(18, 14, 6)),
                        )
                        .fill(egui::Color32::from_rgba_unmultiplied(248, 208, 108, 245))
                        .stroke(egui::Stroke::NONE)
                        .rounding(99.0);
                        if ui.add(new_btn).clicked() {
                            if (self.is_online_active() || self.history.len() >= 4)
                                && self.game_over_status().is_none()
                            {
                                self.confirm_action = Some(ConfirmAction::NewGame);
                            } else {
                                self.new_game(self.game_mode, self.player_color);
                            }
                        }
                        if ui.button("Undo").clicked() {
                            self.undo_move();
                        }
                        if ui.button("Hint").clicked() {
                            self.trigger_ai_search(true);
                        }
                        ui.separator();
                        if ui.button("<").clicked() {
                            self.scrub_history(-1);
                        }
                        if ui.button(">").clicked() {
                            self.scrub_history(1);
                        }
                        if self.visual_mode != VisualMode::LichessFlat {
                            if ui
                                .button(if self.cam_locked { "Locked" } else { "Orbit" })
                                .clicked()
                            {
                                self.cam_locked = !self.cam_locked;
                            }
                        } else if ui
                            .selectable_label(self.arrow_draw_mode_2d, "Arrows")
                            .clicked()
                        {
                            self.arrow_draw_mode_2d = !self.arrow_draw_mode_2d;
                            self.dragging_sq = None;
                        }
                        if ui
                            .selectable_label(self.show_dock_extra, "More...")
                            .clicked()
                        {
                            self.show_dock_extra = !self.show_dock_extra;
                        }
                    });
                });
            })
            .response
            .rect;
        push_glass(glass, r, 99.0, 0.80, clear_tint);

        // 9. 5-TAB PRO BATTLE LEDGER (Order::Foreground + Solid Dark-Glass Backing — NEVER occluded by Lichess 2D!)
        if self.show_ledger {
            let ledger_y = if compact { top_safe + 140.0 } else { top_safe + 50.0 };
            let ledger_w = if compact { (screen.width() - 28.0).min(380.0) } else { 338.0 };
            let r = egui::Area::new(egui::Id::new("ledger_sheet"))
                .anchor(
                    if compact { egui::Align2::CENTER_TOP } else { egui::Align2::RIGHT_TOP },
                    [if compact { 0.0 } else { -14.0 }, ledger_y],
                )
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    modal_frame.show(ui, |ui| {
                        ui.set_width(ledger_w);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Battle Ledger")
                                    .strong()
                                    .size(14.5)
                                    .color(egui::Color32::from_rgb(248, 214, 122)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Close").clicked() {
                                    self.show_ledger = false;
                                }
                            });
                        });
                        ui.add_space(2.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.selectable_label(self.ledger_tab == LedgerTab::Moves, "Moves").clicked() {
                                self.ledger_tab = LedgerTab::Moves;
                            }
                            if ui.selectable_label(self.ledger_tab == LedgerTab::Engine, "Engine").clicked() {
                                self.ledger_tab = LedgerTab::Engine;
                                self.trigger_multi_pv();
                            }
                            if ui.selectable_label(self.ledger_tab == LedgerTab::Book, "Book").clicked() {
                                self.ledger_tab = LedgerTab::Book;
                                self.lichess.fetch_opening_book(self.board.to_fen(), self.book_masters);
                            }
                            if ui.selectable_label(self.ledger_tab == LedgerTab::Tools, "FEN").clicked() {
                                self.ledger_tab = LedgerTab::Tools;
                            }
                            if ui.selectable_label(self.ledger_tab == LedgerTab::Overlays, "Tactics").clicked() {
                                self.ledger_tab = LedgerTab::Overlays;
                            }
                            if ui.selectable_label(self.ledger_tab == LedgerTab::Chat, "Chat").clicked() {
                                self.ledger_tab = LedgerTab::Chat;
                            }
                            if ui
                                .selectable_label(
                                    self.ledger_tab == LedgerTab::Archive,
                                    format!("Archive ({})", self.archived_games.len()),
                                )
                                .clicked()
                            {
                                self.ledger_tab = LedgerTab::Archive;
                            }
                        });
                        ui.separator();

                        match self.ledger_tab {
                            LedgerTab::Moves => {
                                // Interactive Advantage Sparkline Graph (click any ply to scrub!)
                                if self.eval_history.len() >= 2 {
                                    let (srect, sresp) = ui.allocate_exact_size(
                                        egui::vec2(ui.available_width(), 44.0),
                                        egui::Sense::click(),
                                    );
                                    let sp = ui.painter();
                                    sp.rect_filled(
                                        srect,
                                        egui::Rounding::same(6.0),
                                        egui::Color32::from_rgba_unmultiplied(14, 18, 28, 175),
                                    );
                                    let mid_y = srect.center().y;
                                    sp.line_segment(
                                        [egui::pos2(srect.min.x, mid_y), egui::pos2(srect.max.x, mid_y)],
                                        egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 45)),
                                    );
                                    let n = self.eval_history.len();
                                    let mut pts = Vec::with_capacity(n);
                                    for (i, &cp) in self.eval_history.iter().enumerate() {
                                        let fx = i as f32 / (n - 1).max(1) as f32;
                                        let fy = 0.5 - (cp as f32 / 750.0).tanh() * 0.44;
                                        let pt = egui::pos2(
                                            srect.min.x + fx * srect.width(),
                                            srect.min.y + fy * srect.height(),
                                        );
                                        // Dual-Faction Momentum Area Bars (Agatha Sapphire above 0, Mason Crimson below 0!)
                                        let fill_c = if cp >= 0 {
                                            egui::Color32::from_rgba_unmultiplied(74, 164, 255, 72)
                                        } else {
                                            egui::Color32::from_rgba_unmultiplied(245, 74, 88, 72)
                                        };
                                        sp.line_segment(
                                            [egui::pos2(pt.x, mid_y), pt],
                                            egui::Stroke::new((srect.width() / n as f32).max(2.0), fill_c),
                                        );
                                        pts.push(pt);
                                    }
                                    if pts.len() >= 2 {
                                        sp.add(egui::Shape::line(
                                            pts.clone(),
                                            egui::Stroke::new(2.0, egui::Color32::from_rgb(246, 206, 98)),
                                        ));
                                    }
                                    let cur_ply = self.review_ply.unwrap_or(self.history.len()).min(n - 1);
                                    sp.circle_filled(pts[cur_ply], 3.8, egui::Color32::from_rgb(108, 245, 212));
                                    if sresp.clicked() {
                                        if let Some(pos) = sresp.interact_pointer_pos() {
                                            let frac = ((pos.x - srect.min.x) / srect.width().max(1.0)).clamp(0.0, 1.0);
                                            let target = (frac * (n - 1) as f32).round() as usize;
                                            self.review_ply = if target >= self.history.len() { None } else { Some(target) };
                                            self.shadow_dirty = true;
                                        }
                                    }
                                    ui.add_space(4.0);
                                }

                                ui.horizontal(|ui| {
                                    if ui.small_button("|<").clicked() {
                                        self.review_ply = Some(0);
                                        self.shadow_dirty = true;
                                    }
                                    if ui.small_button("<").clicked() {
                                        self.scrub_history(-1);
                                    }
                                    if ui.small_button(">").clicked() {
                                        self.scrub_history(1);
                                    }
                                    if ui.small_button(">|").clicked() {
                                        self.review_ply = None;
                                        self.shadow_dirty = true;
                                    }
                                    if !self.history.is_empty() && ui.small_button("Coach").clicked() {
                                        self.show_accuracy = true;
                                        if self.game_review.is_none() && !self.review_running {
                                            self.start_game_review();
                                        }
                                    }
                                    if self.is_reviewing() && !online_fair_play && ui.small_button("Branch").clicked() {
                                        if let Some(ply) = self.review_ply.take() {
                                            let target_board = if ply == 0 {
                                                self.history.first().map(|h| h.0.clone()).unwrap_or_else(Board::starting)
                                            } else {
                                                self.history[ply - 1].3.clone()
                                            };
                                            self.history.truncate(ply);
                                            self.eval_history.truncate(ply + 1);
                                            self.game_review = None;
                                            self.board = target_board;
                                            self.recompute_captures();
                                            self.refresh_opening_and_book();
                                            self.shadow_dirty = true;
                                            self.show_toast("Branched from reviewed move!");
                                        }
                                    }
                                });

                                // LIVE BLUNDER COACH CARD (Progress Bar / Active Move Feedback / Key Moment Navigator!)
                                if self.review_running {
                                    let (cur, tot) = self.review_progress;
                                    let frac = if tot > 0 { cur as f32 / tot as f32 } else { 0.0 };
                                    ui.add_space(3.0);
                                    ui.add(
                                        egui::ProgressBar::new(frac)
                                            .text(format!("Coach scanning ply {cur}/{tot}..."))
                                            .desired_height(14.0),
                                    );
                                } else if let Some(mr) = self.active_move_review().cloned() {
                                    let ccol = move_class_color(mr.class);
                                    let mut do_prev_key = false;
                                    let mut do_next_key = false;
                                    let mut do_retry = false;
                                    ui.add_space(3.0);
                                    ui.group(|ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{} {}  ({})",
                                                    mr.class.symbol(),
                                                    mr.class.label(),
                                                    mr.played_san
                                                ))
                                                .strong()
                                                .size(11.5)
                                                .color(ccol),
                                            );
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{} -> {}",
                                                    fmt_cp_eval(mr.eval_before_cp),
                                                    fmt_cp_eval(mr.eval_after_cp)
                                                ))
                                                .monospace()
                                                .size(10.5)
                                                .color(egui::Color32::from_rgb(190, 206, 228)),
                                            );
                                        });
                                        ui.label(
                                            egui::RichText::new(&mr.coach_note)
                                                .size(11.0)
                                                .color(egui::Color32::from_rgb(232, 238, 248)),
                                        );
                                        ui.horizontal(|ui| {
                                            if ui.small_button("< Key").clicked() {
                                                do_prev_key = true;
                                            }
                                            if ui.small_button("Key >").clicked() {
                                                do_next_key = true;
                                            }
                                            if matches!(
                                                mr.class,
                                                MoveClass::Inaccuracy | MoveClass::Mistake | MoveClass::Blunder
                                            ) && ui.small_button("Retry Mistake").clicked()
                                            {
                                                do_retry = true;
                                            }
                                        });
                                    });
                                    if do_prev_key {
                                        self.jump_key_moment(false);
                                    }
                                    if do_next_key {
                                        self.jump_key_moment(true);
                                    }
                                    if do_retry {
                                        self.retry_reviewed_mistake(mr.ply);
                                    }
                                } else if self.game_review.is_some() {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new("Coach Review Ready:")
                                                .size(11.0)
                                                .color(egui::Color32::from_rgb(132, 245, 194)),
                                        );
                                        if ui.small_button("First Key Moment").clicked() {
                                            self.jump_key_moment(true);
                                        }
                                    });
                                }

                                ui.add_space(4.0);
                                let mut jump_ply: Option<usize> = None;
                                egui::ScrollArea::vertical().max_height(215.0).show(ui, |ui| {
                                    let mut idx = 0;
                                    while idx < self.history.len() {
                                        let num = idx / 2 + 1;
                                        let w_san = self.history[idx].1.clone();
                                        let b_san = self.history.get(idx + 1).map(|x| x.1.clone());
                                        let w_cls = self
                                            .game_review
                                            .as_ref()
                                            .and_then(|r| r.moves.get(idx))
                                            .map(|m| m.class);
                                        let b_cls = self
                                            .game_review
                                            .as_ref()
                                            .and_then(|r| r.moves.get(idx + 1))
                                            .map(|m| m.class);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(format!("{num:>2}."))
                                                    .monospace()
                                                    .color(egui::Color32::from_rgb(175, 185, 205)),
                                            );
                                            let w_sel = self.review_ply == Some(idx + 1);
                                            let w_lbl = if let Some(c) = w_cls {
                                                let sym = if matches!(c, MoveClass::Best | MoveClass::Good | MoveClass::Book) {
                                                    ""
                                                } else {
                                                    c.symbol()
                                                };
                                                egui::RichText::new(format!("{w_san}{sym}"))
                                                    .color(if sym.is_empty() { egui::Color32::WHITE } else { move_class_color(c) })
                                            } else {
                                                egui::RichText::new(w_san)
                                            };
                                            if ui.selectable_label(w_sel, w_lbl).clicked() {
                                                jump_ply = Some(idx + 1);
                                            }
                                            if let Some(bs) = b_san {
                                                let b_sel = self.review_ply == Some(idx + 2);
                                                let b_lbl = if let Some(c) = b_cls {
                                                    let sym = if matches!(c, MoveClass::Best | MoveClass::Good | MoveClass::Book) {
                                                        ""
                                                    } else {
                                                        c.symbol()
                                                    };
                                                    egui::RichText::new(format!("{bs}{sym}"))
                                                        .color(if sym.is_empty() { egui::Color32::WHITE } else { move_class_color(c) })
                                                } else {
                                                    egui::RichText::new(bs)
                                                };
                                                if ui.selectable_label(b_sel, b_lbl).clicked() {
                                                    jump_ply = Some(idx + 2);
                                                }
                                            }
                                        });
                                        idx += 2;
                                    }
                                });
                                if let Some(jp) = jump_ply {
                                    self.review_ply = if jp >= self.history.len() { None } else { Some(jp) };
                                    self.shadow_dirty = true;
                                }
                            }
                            LedgerTab::Engine => {
                                if online_fair_play {
                                    ui.label(
                                        egui::RichText::new("Engine & Cloud Eval are disabled during live Lichess games (Fair Play).")
                                            .strong()
                                            .size(12.0)
                                            .color(egui::Color32::from_rgb(255, 208, 118)),
                                    );
                                } else {
                                let phase = disp_for_ui.game_phase_label();
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!("Phase: {phase}"))
                                            .strong()
                                            .color(egui::Color32::from_rgb(248, 218, 128)),
                                    );
                                    if ui.small_button("Analyze Top-3").clicked() {
                                        self.trigger_multi_pv();
                                    }
                                    if ui.small_button("Cloud Eval (Lichess SF)").clicked() {
                                        self.lichess.fetch_cloud_eval(disp_for_ui.to_fen());
                                        self.show_toast("Fetching Lichess Stockfish Cloud Eval...");
                                    }
                                });
                                ui.checkbox(&mut self.show_pv_arrows, "Draw Multi-PV Candidate Arrows");
                                ui.separator();
                                if self.multi_pv.is_empty() {
                                    ui.label(
                                        egui::RichText::new("Tap 'Analyze Top-3' to compute local lines, or 'Cloud Eval (Lichess SF)' for GM-depth cloud analysis.")
                                            .size(11.5)
                                            .color(egui::Color32::from_rgb(190, 200, 220)),
                                    );
                                } else {
                                    let pv_tags = [
                                        ("#1", egui::Color32::from_rgb(248, 206, 86)),
                                        ("#2", egui::Color32::from_rgb(88, 224, 248)),
                                        ("#3", egui::Color32::from_rgb(186, 134, 255)),
                                    ];
                                    let mut play_mv: Option<ChessMove> = None;
                                    for (idx, (mv, cp, line)) in self.multi_pv.iter().enumerate() {
                                        let (tag, col) = pv_tags[idx.min(2)];
                                        let sc_str = fmt_cp_eval(*cp);
                                        ui.horizontal(|ui| {
                                            ui.label(egui::RichText::new(tag).strong().color(col));
                                            ui.label(egui::RichText::new(sc_str).monospace().strong().size(11.5));
                                            if ui.selectable_label(false, line.as_str()).clicked() {
                                                play_mv = Some(*mv);
                                            }
                                        });
                                    }
                                    if let Some(m) = play_mv {
                                        self.execute_move(m, false);
                                    }
                                }
                                if let Some((cfen, depth, knodes, pvs)) = self.cloud_eval.clone() {
                                    ui.add_space(6.0);
                                    ui.separator();
                                    let cur_fen = disp_for_ui.to_fen();
                                    let stale_tag = if cfen == cur_fen { "" } else { " (other pos)" };
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Lichess Cloud SF · d{depth} · {knodes}k nodes{stale_tag}"
                                        ))
                                        .strong()
                                        .size(11.5)
                                        .color(egui::Color32::from_rgb(122, 245, 194)),
                                    );
                                    let pv_tags = [
                                        ("SF#1", egui::Color32::from_rgb(248, 206, 86)),
                                        ("SF#2", egui::Color32::from_rgb(88, 224, 248)),
                                        ("SF#3", egui::Color32::from_rgb(186, 134, 255)),
                                    ];
                                    let mut cloud_play_uci: Option<String> = None;
                                    for (idx, (cp, pv_line)) in pvs.iter().take(3).enumerate() {
                                        let (tag, col) = pv_tags[idx.min(2)];
                                        ui.horizontal(|ui| {
                                            ui.label(egui::RichText::new(tag).strong().size(11.0).color(col));
                                            ui.label(
                                                egui::RichText::new(fmt_cp_eval(*cp))
                                                    .monospace()
                                                    .strong()
                                                    .size(11.5),
                                            );
                                            if ui.selectable_label(false, pv_line.as_str()).clicked() && cfen == cur_fen {
                                                if let Some(first_uci) = pv_line.split_whitespace().next() {
                                                    cloud_play_uci = Some(first_uci.to_string());
                                                }
                                            }
                                        });
                                    }
                                    if let Some(uci) = cloud_play_uci {
                                        if let Some(m) = self.board.parse_uci(&uci) {
                                            self.execute_move(m, false);
                                        }
                                    }
                                }
                                }
                            }
                            LedgerTab::Book => {
                                if online_fair_play {
                                    ui.label(
                                        egui::RichText::new("Opening Explorer is disabled during live Lichess games (Fair Play).")
                                            .strong()
                                            .size(12.0)
                                            .color(egui::Color32::from_rgb(255, 208, 118)),
                                    );
                                } else {
                                ui.label(
                                    egui::RichText::new(self.opening_name.as_str())
                                        .strong()
                                        .size(12.5)
                                        .color(egui::Color32::from_rgb(168, 232, 255)),
                                );
                                ui.horizontal(|ui| {
                                    if ui.selectable_label(self.book_masters, "Masters").clicked() {
                                        self.book_masters = true;
                                        self.lichess.fetch_opening_book(self.board.to_fen(), true);
                                    }
                                    if ui.selectable_label(!self.book_masters, "Lichess").clicked() {
                                        self.book_masters = false;
                                        self.lichess.fetch_opening_book(self.board.to_fen(), false);
                                    }
                                    if ui.small_button("Sync").clicked() {
                                        self.lichess.fetch_opening_book(self.board.to_fen(), self.book_masters);
                                    }
                                });
                                ui.separator();
                                let mut play_uci: Option<String> = None;
                                egui::ScrollArea::vertical().max_height(250.0).show(ui, |ui| {
                                    if self.book_moves.is_empty() {
                                        ui.label(
                                            egui::RichText::new("Tap Sync to fetch live Lichess Explorer moves.")
                                                .size(11.5)
                                                .color(egui::Color32::from_rgb(190, 200, 220)),
                                        );
                                    }
                                    for bm in &self.book_moves {
                                        let total = (bm.white + bm.draws + bm.black).max(1) as f32;
                                        let wf = bm.white as f32 / total;
                                        let df = bm.draws as f32 / total;
                                        ui.horizontal(|ui| {
                                            if ui.button(egui::RichText::new(bm.san.as_str()).strong().monospace()).clicked() {
                                                play_uci = Some(bm.uci.clone());
                                            }
                                            let (bar_r, _) = ui.allocate_exact_size(egui::vec2(126.0, 12.0), egui::Sense::hover());
                                            let p = ui.painter();
                                            let w_end = bar_r.min.x + bar_r.width() * wf;
                                            let d_end = w_end + bar_r.width() * df;
                                            p.rect_filled(
                                                egui::Rect::from_min_max(bar_r.min, egui::pos2(w_end, bar_r.max.y)),
                                                egui::Rounding::same(2.0),
                                                egui::Color32::from_rgb(236, 240, 248),
                                            );
                                            p.rect_filled(
                                                egui::Rect::from_min_max(egui::pos2(w_end, bar_r.min.y), egui::pos2(d_end, bar_r.max.y)),
                                                egui::Rounding::ZERO,
                                                egui::Color32::from_rgb(138, 148, 165),
                                            );
                                            p.rect_filled(
                                                egui::Rect::from_min_max(egui::pos2(d_end, bar_r.min.y), bar_r.max),
                                                egui::Rounding::same(2.0),
                                                egui::Color32::from_rgb(42, 46, 58),
                                            );
                                            ui.label(
                                                egui::RichText::new(format!("{:.0}%", wf * 100.0))
                                                    .monospace()
                                                    .size(10.5),
                                            );
                                        });
                                    }
                                });
                                if let Some(uci) = play_uci {
                                    if let Some(m) = self.board.parse_uci(&uci) {
                                        self.execute_move(m, false);
                                    }
                                }
                                }
                            }
                            LedgerTab::Tools => {
                                ui.label(egui::RichText::new("FEN Position:").strong().size(11.5));
                                ui.text_edit_singleline(&mut self.fen_input);
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button("Load FEN").clicked() {
                                        if online_fair_play {
                                            self.show_toast("Cannot load FEN during an active Lichess match!");
                                        } else {
                                            let f = self.fen_input.trim().to_string();
                                            if let Some(b) = Board::from_fen(&f) {
                                                self.board = b;
                                                self.initial_board_fen = Some(self.board.to_fen());
                                                self.cloud_eval = None;
                                                self.history.clear();
                                                self.eval_history = vec![self.board.evaluate_cp()];
                                                self.review_ply = None;
                                                self.recompute_captures();
                                                self.refresh_opening_and_book();
                                                self.shadow_dirty = true;
                                                self.show_toast("Loaded FEN Position!");
                                            } else {
                                                self.show_toast("Invalid FEN string");
                                            }
                                        }
                                    }
                                    if ui.button("Sync FEN").clicked() {
                                        self.fen_input = self.board.to_fen();
                                        self.sound.set_clipboard_text(&self.fen_input);
                                    }
                                    #[cfg(target_os = "android")]
                                    if ui.button("Paste").clicked() {
                                        if let Some(clip) = self.sound.get_clipboard_text() {
                                            if !clip.trim().is_empty() {
                                                self.fen_input = clip.trim().to_string();
                                                self.show_toast("Pasted FEN from clipboard");
                                            }
                                        }
                                    }
                                    #[cfg(target_os = "android")]
                                    if ui.button("Type").clicked() {
                                        self.active_prompt_target = Some(PromptTarget::Fen);
                                        self.sound.prompt_text_input("Enter FEN Position", &self.fen_input, false);
                                    }
                                });
                                ui.add_space(6.0);
                                ui.label(egui::RichText::new("PGN Moves:").strong().size(11.5));
                                ui.add(egui::TextEdit::multiline(&mut self.pgn_input).desired_rows(4));
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button("Export PGN").clicked() {
                                        self.pgn_input = self.export_pgn();
                                        self.sound.set_clipboard_text(&self.pgn_input);
                                        self.show_toast("Exported game PGN");
                                    }
                                    if ui.button("Share PGN").clicked() {
                                        let pgn = self.export_pgn();
                                        if pgn.is_empty() {
                                            self.show_toast("Play or load moves before sharing PGN");
                                        } else {
                                            self.pgn_input = pgn.clone();
                                            self.sound.set_clipboard_text(&pgn);
                                            let title = format!(
                                                "{} vs {} — ChivalryChess PGN",
                                                self.white_name, self.black_name
                                            );
                                            self.sound.share_text(&title, &pgn);
                                            self.show_toast("Copied & shared PGN!");
                                        }
                                    }
                                    if ui.button("Load PGN").clicked() {
                                        if online_fair_play {
                                            self.show_toast("Cannot load PGN during an active Lichess match!");
                                        } else {
                                            let p = self.pgn_input.clone();
                                            self.load_pgn(&p);
                                        }
                                    }
                                    #[cfg(target_os = "android")]
                                    if ui.button("Paste").clicked() {
                                        if let Some(clip) = self.sound.get_clipboard_text() {
                                            if !clip.trim().is_empty() {
                                                self.pgn_input = clip;
                                                self.show_toast("Pasted PGN from clipboard");
                                            }
                                        }
                                    }
                                });
                            }
                            LedgerTab::Overlays => {
                                ui.checkbox(&mut self.show_heatmap, "Territory Control Heatmap [V]");
                                ui.checkbox(&mut self.show_threats, "Hanging-Piece Threat Radar");
                                ui.checkbox(&mut self.show_coords_3d, "3D / HD-2D Rim Coordinates");
                                ui.checkbox(&mut self.show_pv_arrows, "Multi-PV Candidate Arrows");
                                if ui.button("Clear Tactical Arrows").clicked() {
                                    self.arrows.clear();
                                }
                                ui.add_space(6.0);
                                ui.label(egui::RichText::new("Board / Realm Theme [T]:").strong().size(11.5));
                                for (ti, th) in THEMES.iter().enumerate() {
                                    if ui.selectable_label(self.theme_idx == ti, th.name).clicked() {
                                        self.theme_idx = ti;
                                    }
                                }
                            }
                            LedgerTab::Chat => {
                                if let Some(gid) = self.online_game_id.clone() {
                                    ui.label(
                                        egui::RichText::new(format!("Lichess Game #{gid} Chat"))
                                            .strong()
                                            .size(12.0)
                                            .color(egui::Color32::from_rgb(138, 232, 255)),
                                    );
                                    egui::ScrollArea::vertical().max_height(190.0).show(ui, |ui| {
                                        if self.online_chat.is_empty() {
                                            ui.label(
                                                egui::RichText::new("No messages yet. Say glhf!")
                                                    .size(11.5)
                                                    .color(egui::Color32::from_rgb(180, 192, 212)),
                                            );
                                        }
                                        for cm in &self.online_chat {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(
                                                    egui::RichText::new(format!("{}:", cm.username))
                                                        .strong()
                                                        .size(11.5)
                                                        .color(egui::Color32::from_rgb(248, 214, 122)),
                                                );
                                                ui.label(egui::RichText::new(&cm.text).size(11.5));
                                            });
                                        }
                                    });
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        for quick in ["glhf", "gg", "wp"] {
                                            if ui.small_button(quick).clicked() {
                                                self.lichess.send_chat(&gid, quick);
                                            }
                                        }
                                    });
                                    ui.horizontal_wrapped(|ui| {
                                        let resp = ui.add(
                                            egui::TextEdit::singleline(&mut self.online_chat_input)
                                                .desired_width(185.0)
                                                .hint_text("Message opponent..."),
                                        );
                                        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                        if (ui.button("Send").clicked() || enter) && !self.online_chat_input.trim().is_empty() {
                                            let msg = self.online_chat_input.clone();
                                            self.online_chat_input.clear();
                                            self.lichess.send_chat(&gid, &msg);
                                        }
                                        #[cfg(target_os = "android")]
                                        if ui.button("Type").clicked() {
                                            self.active_prompt_target = Some(PromptTarget::ChatMsg);
                                            self.sound.prompt_text_input("Chat Message", &self.online_chat_input, false);
                                        }
                                    });
                                } else {
                                    ui.label(
                                        egui::RichText::new("Join or start a Live Lichess match in Lobby to chat with your opponent!")
                                            .size(12.0)
                                            .color(egui::Color32::from_rgb(190, 200, 220)),
                                    );
                                    if ui.button("Open Lichess Online Lobby").clicked() {
                                        self.show_ledger = false;
                                        self.show_lobby = true;
                                    }
                                }
                            }
                            LedgerTab::Archive => {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        egui::RichText::new("Game Archive")
                                            .strong()
                                            .size(12.5)
                                            .color(egui::Color32::from_rgb(248, 214, 122)),
                                    );
                                    if !self.history.is_empty() && ui.small_button("Save Current").clicked() {
                                        let reason = self
                                            .game_over_status()
                                            .unwrap_or_else(|| "Manual Save".to_string());
                                        self.archive_current_game(&reason);
                                        self.show_toast("Saved current game to Local Archive!");
                                    }
                                    if ui.small_button("Sync Lichess").clicked() {
                                        if let Some(uname) = self.lichess.username.clone() {
                                            self.lichess.fetch_user_games(&uname);
                                            self.show_toast(format!("Syncing Lichess games for {uname}..."));
                                        } else {
                                            self.show_toast("Sign in to Lichess in Lobby to sync online games!");
                                        }
                                    }
                                });
                                ui.label(
                                    egui::RichText::new("Finished AI, 2P & Lichess Online matches auto-save locally (up to 100 games).")
                                        .size(10.5)
                                        .color(egui::Color32::from_rgb(176, 188, 208)),
                                );
                                ui.add_space(4.0);
                                let mut review_entry: Option<(String, String, String)> = None;
                                let mut delete_id: Option<u64> = None;
                                egui::ScrollArea::vertical().max_height(265.0).show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(format!("Local Saved Games ({})", self.archived_games.len()))
                                            .strong()
                                            .size(11.5)
                                            .color(egui::Color32::from_rgb(152, 234, 255)),
                                    );
                                    if self.archived_games.is_empty() {
                                        ui.label(
                                            egui::RichText::new("No local archived games yet. Finish a match or tap Save Current!")
                                                .size(11.0)
                                                .color(egui::Color32::from_rgb(190, 200, 220)),
                                        );
                                    }
                                    for g in &self.archived_games {
                                        ui.group(|ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    egui::RichText::new(format!("[{}]", g.result))
                                                        .strong()
                                                        .monospace()
                                                        .size(11.5)
                                                        .color(egui::Color32::from_rgb(122, 245, 194)),
                                                );
                                                ui.label(
                                                    egui::RichText::new(format!("{} vs {}", g.white, g.black))
                                                        .strong()
                                                        .size(11.5),
                                                );
                                            });
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{} · {} · {} plies · {}",
                                                    g.date_label, g.mode, g.plies, g.opening
                                                ))
                                                .size(10.2)
                                                .color(egui::Color32::from_rgb(184, 196, 216)),
                                            );
                                            ui.horizontal(|ui| {
                                                if ui.small_button("Review").clicked() {
                                                    review_entry = Some((g.white.clone(), g.black.clone(), g.pgn.clone()));
                                                }
                                                if ui.small_button("Del").clicked() {
                                                    delete_id = Some(g.id);
                                                }
                                            });
                                        });
                                        ui.add_space(3.0);
                                    }

                                    ui.add_space(6.0);
                                    ui.separator();
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Lichess Online Games ({})",
                                            self.lichess_user_archive.len()
                                        ))
                                        .strong()
                                        .size(11.5)
                                        .color(egui::Color32::from_rgb(122, 245, 194)),
                                    );
                                    if self.lichess_user_archive.is_empty() {
                                        ui.label(
                                            egui::RichText::new("Tap 'Sync Lichess' to pull your recent rated & casual Lichess games.")
                                                .size(11.0)
                                                .color(egui::Color32::from_rgb(190, 200, 220)),
                                        );
                                    }
                                    for lg in &self.lichess_user_archive {
                                        ui.group(|ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    egui::RichText::new(format!("[{}]", lg.result))
                                                        .strong()
                                                        .monospace()
                                                        .size(11.5)
                                                        .color(egui::Color32::from_rgb(248, 214, 122)),
                                                );
                                                ui.label(
                                                    egui::RichText::new(format!("{} vs {}", lg.white, lg.black))
                                                        .strong()
                                                        .size(11.5),
                                                );
                                            });
                                            let dt_lbl = if lg.created_at > 0 {
                                                format_utc_timestamp(lg.created_at / 1000)
                                            } else {
                                                String::new()
                                            };
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{} · {} · {}",
                                                    dt_lbl, lg.speed, lg.opening
                                                ))
                                                .size(10.2)
                                                .color(egui::Color32::from_rgb(184, 196, 216)),
                                            );
                                            if ui.small_button("Review Lichess Game").clicked() {
                                                review_entry = Some((
                                                    lg.white.clone(),
                                                    lg.black.clone(),
                                                    lg.pgn.clone(),
                                                ));
                                            }
                                        });
                                        ui.add_space(3.0);
                                    }
                                });
                                if let Some((w_nm, b_nm, pgn)) = review_entry {
                                    self.lichess.stop_tv();
                                    self.lichess.stop_game_stream();
                                    self.online_game_id = None;
                                    self.cinema_playing = false;
                                    self.game_mode = GameMode::Sandbox;
                                    self.white_name = w_nm;
                                    self.black_name = b_nm;
                                    self.pgn_input = pgn.clone();
                                    self.load_pgn(&pgn);
                                    self.review_ply = Some(0);
                                    self.archived_current_game = true;
                                    self.ledger_tab = LedgerTab::Moves;
                                    self.show_toast("Loaded archived game into Review mode!");
                                }
                                if let Some(did) = delete_id {
                                    self.archived_games.retain(|g| g.id != did);
                                    storage::save_archive(&self.data_dir, &self.archived_games);
                                    self.show_toast("Removed game from archive");
                                }
                            }
                        }
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 24.0, 0.78, deep_tint);
        }

        // 10. MODERN 2026 SPATIAL GLASS SETTINGS CONTROL CENTER (STRICTLY WIDTH-CLAMPED 2-COLUMN CARDS!)
        if self.show_settings {
            let set_w = (screen.width() - 28.0).min(410.0).max(260.0);
            let r = egui::Area::new(egui::Id::new("settings_sheet"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    modal_frame.show(ui, |ui| {
                        ui.set_min_width(set_w);
                        ui.set_max_width(set_w);
                        // Header Row: Title + Live Telemetry FPS Pill + Done Button
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Settings")
                                    .strong()
                                    .size(17.5)
                                    .color(egui::Color32::from_rgb(248, 218, 134)),
                            );
                            let fps_col = if self.current_fps >= 90 {
                                egui::Color32::from_rgb(104, 242, 174)
                            } else if self.current_fps >= 55 {
                                egui::Color32::from_rgb(250, 210, 102)
                            } else {
                                egui::Color32::from_rgb(252, 114, 116)
                            };
                            egui::Frame::none()
                                .fill(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 16))
                                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 28)))
                                .rounding(egui::Rounding::same(99.0))
                                .inner_margin(egui::Margin::symmetric(8.0, 2.5))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(format!("{} FPS", self.current_fps))
                                            .monospace()
                                            .strong()
                                            .size(11.0)
                                            .color(fps_col),
                                    );
                                });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let close_btn = egui::Button::new(
                                    egui::RichText::new("Done")
                                        .strong()
                                        .size(12.0)
                                        .color(egui::Color32::from_rgb(240, 244, 252)),
                                )
                                .fill(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 22))
                                .rounding(egui::Rounding::same(99.0));
                                if ui.add(close_btn).clicked() {
                                    self.show_settings = false;
                                }
                            });
                        });
                        ui.add_space(6.0);

                        // Modern Recessed Segmented Control Bar (Display | Gameplay | Audio & Keys)
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgba_unmultiplied(10, 13, 21, 225))
                            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 22)))
                            .rounding(egui::Rounding::same(99.0))
                            .inner_margin(egui::Margin::same(3.0))
                            .show(ui, |ui| {
                                ui.set_min_width((set_w - 8.0).max(200.0));
                                ui.set_max_width((set_w - 8.0).max(200.0));
                                ui.columns(3, |cols| {
                                    for (ti, lbl) in [(0u8, "Display"), (1u8, "Gameplay"), (2u8, "Audio & Keys")] {
                                        let active = self.settings_tab == ti;
                                        let btn = egui::Button::new(
                                            egui::RichText::new(lbl)
                                                .size(12.0)
                                                .strong()
                                                .color(if active {
                                                    egui::Color32::from_rgb(16, 14, 8)
                                                } else {
                                                    egui::Color32::from_rgb(196, 206, 224)
                                                }),
                                        )
                                        .min_size(egui::vec2(cols[ti as usize].available_width(), 27.0))
                                        .fill(if active {
                                            egui::Color32::from_rgb(246, 208, 108)
                                        } else {
                                            egui::Color32::TRANSPARENT
                                        })
                                        .stroke(egui::Stroke::NONE)
                                        .rounding(egui::Rounding::same(99.0));
                                        if cols[ti as usize].add(btn).clicked() {
                                            self.settings_tab = ti;
                                        }
                                    }
                                });
                            });
                        ui.add_space(8.0);

                        egui::ScrollArea::vertical()
                            .max_height((screen.height() - 210.0).max(260.0))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let card_w = (set_w - 6.0).max(220.0);
                                ui.set_max_width(card_w);
                                match self.settings_tab {
                                    // TAB 0: DISPLAY, QUALITY TIERS & THEMES
                                    0 => {
                                        ui_settings_card(ui, card_w, "3D PERFORMANCE & SHARPNESS", |ui| {
                                            let mut quality_changed = None;
                                            let tiers: [(u8, &str, &str); 3] = if cfg!(target_os = "android") {
                                                [
                                                    (0, "Esports", "0.64x · Max FPS"),
                                                    (1, "Balanced", "0.74x · FXAA"),
                                                    (2, "Ultra", "0.92x · FXAA"),
                                                ]
                                            } else {
                                                [
                                                    (0, "Esports", "0.85x · 4x"),
                                                    (1, "Balanced", "Native · 4x"),
                                                    (2, "Ultra", "4x + FXAA"),
                                                ]
                                            };
                                            ui.columns(3, |cols| {
                                                for (idx, (q, title, sub)) in tiers.iter().enumerate() {
                                                    let active = self.graphics_quality == *q;
                                                    let cw = cols[idx].available_width().max(64.0);
                                                    let (rect, resp) = cols[idx].allocate_exact_size(egui::vec2(cw, 44.0), egui::Sense::click());
                                                    let p = cols[idx].painter();
                                                    p.rect_filled(
                                                        rect,
                                                        egui::Rounding::same(11.0),
                                                        if active {
                                                            egui::Color32::from_rgba_unmultiplied(246, 208, 108, 38)
                                                        } else {
                                                            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 11)
                                                        },
                                                    );
                                                    p.rect_stroke(
                                                        rect,
                                                        egui::Rounding::same(11.0),
                                                        if active {
                                                            egui::Stroke::new(1.5, egui::Color32::from_rgb(248, 212, 114))
                                                        } else {
                                                            egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 22))
                                                        },
                                                    );
                                                    p.text(
                                                        egui::pos2(rect.center().x, rect.top() + 14.0),
                                                        egui::Align2::CENTER_CENTER,
                                                        *title,
                                                        egui::FontId::proportional(12.0),
                                                        if active {
                                                            egui::Color32::from_rgb(255, 232, 152)
                                                        } else {
                                                            egui::Color32::from_rgb(236, 240, 250)
                                                        },
                                                    );
                                                    p.text(
                                                        egui::pos2(rect.center().x, rect.top() + 31.0),
                                                        egui::Align2::CENTER_CENTER,
                                                        *sub,
                                                        egui::FontId::proportional(9.8),
                                                        egui::Color32::from_rgb(156, 170, 196),
                                                    );
                                                    if resp.clicked() {
                                                        self.graphics_quality = *q;
                                                        quality_changed = Some(*q);
                                                    }
                                                }
                                            });
                                            if let Some(q) = quality_changed {
                                                if let Some(rend) = self.renderer.as_mut() {
                                                    rend.set_graphics_quality(q);
                                                }
                                                self.flush_settings_if_dirty(false);
                                            }
                                            if let Some(rend) = &self.renderer {
                                                let (sw, sh) = rend.active_scene_dims();
                                                let aa_lbl = if cfg!(target_os = "android") {
                                                    if self.graphics_quality == 0 { "SpecAA · 120Hz" } else { "Fast FXAA · SpecAA" }
                                                } else if self.graphics_quality >= 2 {
                                                    "4x MSAA + FXAA"
                                                } else {
                                                    "4x MSAA + SpecAA"
                                                };
                                                ui.add_space(6.0);
                                                ui.label(
                                                    egui::RichText::new(format!(
                                                        "{} · {}×{} ({})",
                                                        rend.adapter_name, sw, sh, aa_lbl
                                                    ))
                                                    .monospace()
                                                    .size(10.2)
                                                    .color(egui::Color32::from_rgb(126, 238, 192)),
                                                );
                                            }
                                            ui.add_space(8.0);
                                            if ui_modern_toggle(
                                                ui,
                                                &mut self.tactical_clarity_3d,
                                                "3D Tactical Clarity (Base Badges & Quiet Board Rain)",
                                                "Project K/Q/R/B/N/P piece badges & calm inner-board precipitation",
                                            ) {
                                                self.flush_settings_if_dirty(false);
                                            }
                                        });

                                        ui_settings_card(ui, card_w, "BATTLEFIELD WEATHER  [W]", |ui| {
                                            let weathers: [(u8, &str, egui::Color32, egui::Color32); 6] = [
                                                (0, "Dynamic Battle", egui::Color32::from_rgb(248, 206, 98), egui::Color32::from_rgb(88, 152, 232)),
                                                (1, "Sunlit Clear", egui::Color32::from_rgb(252, 214, 108), egui::Color32::from_rgb(72, 148, 236)),
                                                (2, "Overcast Mist", egui::Color32::from_rgb(186, 198, 214), egui::Color32::from_rgb(104, 118, 138)),
                                                (3, "Siege Rain", egui::Color32::from_rgb(108, 162, 224), egui::Color32::from_rgb(44, 72, 114)),
                                                (4, "Thunderstorm", egui::Color32::from_rgb(148, 178, 246), egui::Color32::from_rgb(38, 44, 72)),
                                                (5, "Highland Snow", egui::Color32::from_rgb(234, 244, 255), egui::Color32::from_rgb(132, 176, 222)),
                                            ];
                                            for row in weathers.chunks(2) {
                                                ui.columns(2, |cols| {
                                                    for (ci, &(wm, lbl, ca, cb)) in row.iter().enumerate() {
                                                        if ui_theme_chip(&mut cols[ci], self.weather_mode == wm, lbl, ca, cb) {
                                                            self.weather_mode = wm;
                                                            self.flush_settings_if_dirty(false);
                                                        }
                                                    }
                                                });
                                                ui.add_space(4.0);
                                            }
                                        });

                                        ui_settings_card(ui, card_w, "3D REALM THEME  [T]", |ui| {
                                            let realm_cols = [
                                                (egui::Color32::from_rgb(66, 146, 248), egui::Color32::from_rgb(232, 62, 74)),
                                                (egui::Color32::from_rgb(68, 194, 152), egui::Color32::from_rgb(245, 202, 92)),
                                                (egui::Color32::from_rgb(44, 212, 245), egui::Color32::from_rgb(120, 96, 255)),
                                                (egui::Color32::from_rgb(186, 108, 245), egui::Color32::from_rgb(246, 120, 140)),
                                                (egui::Color32::from_rgb(218, 168, 108), egui::Color32::from_rgb(132, 82, 46)),
                                            ];
                                            for row in (0..THEMES.len()).collect::<Vec<_>>().chunks(2) {
                                                ui.columns(2, |cols| {
                                                    for (ci, &ti) in row.iter().enumerate() {
                                                        let (ca, cb) = realm_cols[ti % realm_cols.len()];
                                                        if ui_theme_chip(&mut cols[ci], self.theme_idx == ti, THEMES[ti].name, ca, cb) {
                                                            self.theme_idx = ti;
                                                        }
                                                    }
                                                });
                                                ui.add_space(4.0);
                                            }
                                        });

                                        ui_settings_card(ui, card_w, "LICHESS 2D PALETTE & SCALE", |ui| {
                                            let p_cols = [
                                                (egui::Color32::from_rgb(238, 228, 206), egui::Color32::from_rgb(76, 114, 126)),
                                                (egui::Color32::from_rgb(242, 220, 184), egui::Color32::from_rgb(176, 130, 92)),
                                                (egui::Color32::from_rgb(232, 238, 226), egui::Color32::from_rgb(84, 136, 98)),
                                                (egui::Color32::from_rgb(226, 232, 240), egui::Color32::from_rgb(104, 126, 158)),
                                                (egui::Color32::from_rgb(234, 226, 210), egui::Color32::from_rgb(86, 82, 92)),
                                                (egui::Color32::from_rgb(240, 217, 181), egui::Color32::from_rgb(181, 136, 99)),
                                                (egui::Color32::from_rgb(238, 234, 222), egui::Color32::from_rgb(56, 98, 168)),
                                            ];
                                            for row in (0..LICHESS_PALETTES.len()).collect::<Vec<_>>().chunks(2) {
                                                ui.columns(2, |cols| {
                                                    for (ci, &pi) in row.iter().enumerate() {
                                                        let (ca, cb) = p_cols[pi % p_cols.len()];
                                                        if ui_theme_chip(&mut cols[ci], self.lichess_palette_idx == pi, LICHESS_PALETTES[pi], ca, cb) {
                                                            self.lichess_palette_idx = pi;
                                                        }
                                                    }
                                                });
                                                ui.add_space(4.0);
                                            }
                                            ui.add_space(4.0);
                                            ui.add(
                                                egui::Slider::new(&mut self.hd2d_pixel_scale, 2.0..=5.5)
                                                    .text("HD-2D Pixel Size"),
                                            );
                                            ui.add(
                                                egui::Slider::new(&mut self.board2d_zoom, 0.58..=1.32)
                                                    .text("Lichess 2D Zoom"),
                                            );
                                        });
                                    }

                                    // TAB 1: GAMEPLAY, ANIMATION & RUST ENGINE
                                    1 => {
                                        ui_settings_card(ui, card_w, "PIECE MOVE ANIMATION  [Y]", |ui| {
                                            let styles = [
                                                MoveStyle::March,
                                                MoveStyle::StepByStep,
                                                MoveStyle::HeroicVault,
                                                MoveStyle::RoyalGlide,
                                                MoveStyle::ArcaneBlink,
                                            ];
                                            for row in styles.chunks(2) {
                                                ui.columns(2, |cols| {
                                                    for (ci, &st) in row.iter().enumerate() {
                                                        if ui_option_pill(&mut cols[ci], self.move_style == st, st.label()) {
                                                            self.move_style = st;
                                                        }
                                                    }
                                                });
                                                ui.add_space(4.0);
                                            }
                                        });

                                        ui_settings_card(ui, card_w, "NATIVE RUST GRANDMASTER ENGINE", |ui| {
                                            for row in [1u8, 2, 3, 4, 5, 6].chunks(2) {
                                                ui.columns(2, |cols| {
                                                    for (ci, &d) in row.iter().enumerate() {
                                                        let (name, elo) = ai_level_info(d);
                                                        let lbl = format!("{name} · {elo}");
                                                        if ui_option_pill(&mut cols[ci], self.ai_depth == d, &lbl) {
                                                            self.ai_depth = d;
                                                            if self.game_mode == GameMode::VsAi {
                                                                if self.player_color == Color::White {
                                                                    self.black_elo = elo;
                                                                } else {
                                                                    self.white_elo = elo;
                                                                }
                                                            }
                                                            self.flush_settings_if_dirty(false);
                                                        }
                                                    }
                                                });
                                                ui.add_space(4.0);
                                            }
                                        });

                                        #[cfg(not(target_os = "android"))]
                                        ui_settings_card(ui, card_w, "EXTERNAL UCI ENGINE (STOCKFISH)", |ui| {
                                            if ui_modern_toggle(
                                                ui,
                                                &mut self.use_uci_engine,
                                                "Use External UCI Stockfish",
                                                "Routes offline AI & Multi-PV through a local UCI binary",
                                            ) {
                                                self.flush_settings_if_dirty(false);
                                            }
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                ui.add(
                                                    egui::TextEdit::singleline(&mut self.uci_engine_path)
                                                        .desired_width((card_w - 130.0).max(120.0))
                                                        .hint_text("Auto-detect stockfish in PATH or enter full path..."),
                                                );
                                                if ui.button("Detect / Test").clicked() {
                                                    if let Some(path) = UciEngine::discover_binary(&self.uci_engine_path) {
                                                        match UciEngine::spawn(&path) {
                                                            Ok(eng) => {
                                                                let ename = eng.engine_name().to_string();
                                                                self.uci_engine_name = ename.clone();
                                                                if self.uci_engine_path.trim().is_empty() {
                                                                    self.uci_engine_path = path.display().to_string();
                                                                }
                                                                if let Ok(mut slot) = self.uci_engine.lock() {
                                                                    *slot = Some(eng);
                                                                }
                                                                self.flush_settings_if_dirty(false);
                                                                self.show_toast(format!("UCI Engine Connected: {ename}"));
                                                            }
                                                            Err(err) => {
                                                                self.uci_engine_name.clear();
                                                                self.show_toast(format!("UCI Error: {err}"));
                                                            }
                                                        }
                                                    } else {
                                                        self.uci_engine_name.clear();
                                                        self.show_toast("Stockfish binary not found in PATH or custom path.");
                                                    }
                                                }
                                            });
                                            ui.add_space(4.0);
                                            if !self.uci_engine_name.is_empty() {
                                                ui.label(
                                                    egui::RichText::new(format!("Active: {}", self.uci_engine_name))
                                                        .monospace()
                                                        .size(10.5)
                                                        .color(egui::Color32::from_rgb(122, 245, 194)),
                                                );
                                            } else {
                                                ui.label(
                                                    egui::RichText::new("Fallback: built-in Rust engine + opening book if Stockfish is absent")
                                                        .size(10.2)
                                                        .color(egui::Color32::from_rgb(156, 170, 196)),
                                                );
                                            }
                                        });

                                        ui_settings_card(ui, card_w, "BOARD ASSISTS & TACTICS", |ui| {
                                            ui_modern_toggle(
                                                ui,
                                                &mut self.confirm_moves,
                                                "Move Confirmation",
                                                "Tap destination twice to prevent misclicks",
                                            );
                                            ui.add_space(6.0);
                                            ui_modern_toggle(
                                                ui,
                                                &mut self.show_coords_3d,
                                                "3D / HD-2D Rim Coordinates",
                                                "Display A–H and 1–8 board edge labels",
                                            );
                                            ui.add_space(6.0);
                                            ui_modern_toggle(
                                                ui,
                                                &mut self.show_pv_arrows,
                                                "Multi-PV Engine Arrows",
                                                "Show top candidate lines during analysis",
                                            );
                                        });
                                    }

                                    // TAB 2: MEDIEVAL AUDIO, HAPTICS & SHORTCUTS
                                    _ => {
                                        ui_settings_card(ui, card_w, "MEDIEVAL FOLEY & TACTILE HAPTICS", |ui| {
                                            let mut sound_on = !self.sound.muted;
                                            if ui_modern_toggle(
                                                ui,
                                                &mut sound_on,
                                                "Synthesized Audio  [M]",
                                                "48kHz steel clashes, marches & fanfares",
                                            ) {
                                                self.sound.set_muted(!sound_on);
                                            }
                                            ui.add_space(6.0);
                                            ui_modern_toggle(
                                                ui,
                                                &mut self.sound.haptics_enabled,
                                                "Tactile Haptics",
                                                "Android vibration feedback on moves & checks",
                                            );
                                            ui.add_space(6.0);
                                            ui_modern_toggle(
                                                ui,
                                                &mut self.sound.weather_audio_enabled,
                                                "Weather Ambience",
                                                "Rain patter, alpine wind & distant thunder",
                                            );
                                            ui.add_space(8.0);
                                            ui.add(
                                                egui::Slider::new(&mut self.sound.volume, 0.0..=1.0)
                                                    .text("Master Volume"),
                                            );
                                            ui.add_space(6.0);
                                            if ui_option_pill(ui, false, "Test Medieval Steel Clash") {
                                                self.sound.play_capture();
                                            }
                                        });

                                        ui_settings_card(ui, card_w, "SHORTCUTS & GESTURES", |ui| {
                                            let keys = [
                                                ("Drag / Tap", "Pick & move pieces"),
                                                ("Pinch / Scroll", "Smooth camera & 2D zoom"),
                                                ("Ctrl + K", "Command palette"),
                                                ("/", "Quick SAN move input"),
                                                ("X / Y", "Cycle HD-2D / Move style"),
                                                ("C / F", "Camera angle / Flip board"),
                                                ("T / V / Z", "Theme / Heatmap / Zen UI"),
                                                ("W", "Cycle battlefield weather"),
                                            ];
                                            for (k, desc) in keys {
                                                ui.horizontal(|ui| {
                                                    egui::Frame::none()
                                                        .fill(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18))
                                                        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 34)))
                                                        .rounding(egui::Rounding::same(6.0))
                                                        .inner_margin(egui::Margin::symmetric(6.0, 2.0))
                                                        .show(ui, |ui| {
                                                            ui.label(
                                                                egui::RichText::new(k)
                                                                    .monospace()
                                                                    .strong()
                                                                    .size(10.5)
                                                                    .color(egui::Color32::from_rgb(248, 218, 134)),
                                                            );
                                                        });
                                                    ui.label(
                                                        egui::RichText::new(desc)
                                                            .size(11.5)
                                                            .color(egui::Color32::from_rgb(206, 215, 232)),
                                                    );
                                                });
                                            }
                                        });
                                    }
                                }
                            });
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 26.0, 0.84, deep_tint);
        }

        // 11. NEW GAME & LICHESS ONLINE LOBBY MODAL (BOARD API MATCHMAKING + ONGOING GAMES + CHALLENGES!)
        if self.show_lobby {
            let lob_w = (screen.width() - 32.0).min(430.0);
            let r = egui::Area::new(egui::Id::new("lobby_sheet"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    modal_frame.show(ui, |ui| {
                        ui.set_width(lob_w);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Battle Arena & Lichess Online")
                                    .strong()
                                    .size(16.0)
                                    .color(egui::Color32::from_rgb(248, 214, 122)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Close").clicked() {
                                    self.show_lobby = false;
                                }
                            });
                        });
                        ui.separator();
                        egui::ScrollArea::vertical()
                            .max_height((screen.height() - 180.0).max(280.0))
                            .show(ui, |ui| {
                        // A. LIVE LICHESS BOARD API ACCOUNT & ONLINE MATCHMAKING!
                        ui.label(
                            egui::RichText::new("Lichess Online Play (Board API — Real Rated & Casual Games)")
                                .strong()
                                .color(egui::Color32::from_rgb(122, 245, 194)),
                        );
                        if let Some(uname) = self.lichess.username.clone() {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Signed in: {uname}  |  Bullet {} · Blitz {} · Rapid {} · Classical {}",
                                        self.lichess.bullet_elo,
                                        self.lichess.blitz_elo,
                                        self.lichess.rapid_elo,
                                        self.lichess.classical_elo
                                    ))
                                    .size(11.5)
                                    .color(egui::Color32::from_rgb(184, 240, 255)),
                                );
                                if ui.small_button("Refresh Games").clicked() {
                                    self.lichess.fetch_ongoing_games();
                                    self.lichess.fetch_following();
                                }
                                if ui.small_button("Sign Out").clicked() {
                                    self.confirm_action = Some(ConfirmAction::SignOut);
                                }
                            });
                        } else {
                            let oauth_btn = egui::Button::new(
                                egui::RichText::new("Sign in with Lichess (1-Tap OAuth2)")
                                    .strong()
                                    .size(13.0)
                                    .color(egui::Color32::from_rgb(14, 18, 28)),
                            )
                            .min_size(egui::vec2((lob_w - 24.0).max(210.0), 36.0))
                            .fill(egui::Color32::from_rgb(246, 208, 108))
                            .rounding(10.0);
                            if ui.add(oauth_btn).clicked() {
                                let url = self.lichess.start_oauth_login();
                                self.sound.open_external_url(&url);
                                self.show_toast("Opening Lichess OAuth2 sign-in in browser...");
                            }
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new("Or paste a Lichess Personal Access Token (board:play + challenge:write + follow:read):")
                                    .size(10.8)
                                    .color(egui::Color32::from_rgb(198, 208, 226)),
                            );
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.lichess_token_input)
                                    .password(true)
                                    .desired_width((lob_w - 175.0).max(140.0))
                                    .hint_text("lip_xxxxxxxxxxxxxxxx..."),
                            );
                            #[cfg(target_os = "android")]
                            if ui.button("Paste").clicked() {
                                if let Some(clip) = self.sound.get_clipboard_text() {
                                    let trimmed = clip.trim().to_string();
                                    if !trimmed.is_empty() {
                                        self.lichess_token_input = trimmed;
                                        self.show_toast("Token pasted from clipboard — tap Link Account!");
                                    } else {
                                        self.show_toast("Clipboard is empty");
                                    }
                                }
                            }
                            #[cfg(target_os = "android")]
                            if ui.button("Type").clicked() {
                                self.active_prompt_target = Some(PromptTarget::LichessToken);
                                self.sound.prompt_text_input("Lichess API Token", &self.lichess_token_input, true);
                            }
                            if ui.button("Link Account").clicked() {
                                let tok = self.lichess_token_input.clone();
                                self.lichess.verify_token(tok);
                            }
                        });

                        // Incoming Friend Challenges Banner!
                        if !self.online_challenges.is_empty() {
                            ui.add_space(4.0);
                            let chs = self.online_challenges.clone();
                            for ch in chs {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Challenge: {} ({}) {} {}",
                                            ch.challenger,
                                            ch.rating,
                                            ch.time_control,
                                            if ch.rated { "Rated" } else { "Casual" }
                                        ))
                                        .size(11.5)
                                        .color(egui::Color32::from_rgb(255, 224, 118)),
                                    );
                                    if ui.small_button("Accept").clicked() {
                                        self.lichess.accept_challenge(&ch.id);
                                        self.online_challenges.retain(|c| c.id != ch.id);
                                    }
                                    if ui.small_button("Decline").clicked() {
                                        self.lichess.decline_challenge(&ch.id);
                                    }
                                });
                            }
                        }

                        // Active / Ongoing Lichess Games (1-Tap Resume into 3D / HD-2D / 2D!)
                        if !self.online_ongoing.is_empty() {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new("Your Ongoing Lichess Games:")
                                    .strong()
                                    .size(12.0)
                                    .color(egui::Color32::from_rgb(248, 214, 122)),
                            );
                            let mut join_id: Option<String> = None;
                            for g in &self.online_ongoing {
                                ui.horizontal(|ui| {
                                    let turn_tag = if g.is_my_turn { "YOUR TURN" } else { "Waiting" };
                                    let side_tag = if g.is_white { "W" } else { "B" };
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "[{}] vs {} ({}) · {} · {}",
                                            side_tag, g.opponent, g.opponent_rating, g.speed, turn_tag
                                        ))
                                        .size(11.5)
                                        .color(if g.is_my_turn {
                                            egui::Color32::from_rgb(132, 248, 192)
                                        } else {
                                            egui::Color32::from_rgb(200, 210, 228)
                                        }),
                                    );
                                    if ui.small_button("Resume").clicked() {
                                        join_id = Some(g.game_id.clone());
                                    }
                                });
                            }
                            if let Some(gid) = join_id {
                                self.join_online_game(gid);
                            }
                        }

                        // Online Matchmaking Seek Controls (Rapid & Classical per Lichess Board API)
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.checkbox(&mut self.online_seek_rated, "Rated");
                            ui.separator();
                            for (cval, clbl) in [("random", "Random"), ("white", "White"), ("black", "Black")] {
                                if ui.selectable_label(self.online_seek_color == cval, clbl).clicked() {
                                    self.online_seek_color = cval.to_string();
                                }
                            }
                        });
                        if self.online_seeking {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(&self.online_seek_status)
                                        .strong()
                                        .color(egui::Color32::from_rgb(255, 222, 112)),
                                );
                                if ui.button("Cancel Seek").clicked() {
                                    self.lichess.cancel_seek();
                                }
                            });
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                for (mins, inc, lbl) in [
                                    (10u32, 0u32, "Seek 10+0"),
                                    (10, 5, "Seek 10+5"),
                                    (15, 10, "Seek 15+10"),
                                    (30, 0, "Seek 30+0"),
                                ] {
                                    if ui.button(lbl).clicked() {
                                        self.online_seek_mins = mins;
                                        self.online_seek_inc = inc;
                                        let col = self.online_seek_color.clone();
                                        self.lichess.start_seek(mins, inc, self.online_seek_rated, &col);
                                    }
                                }
                            });
                        }
                        // Challenge a Specific Friend + Live Lichess Stockfish (Bullet / Blitz / Rapid presets!)
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new("Direct Challenge & Stockfish Time Control:")
                                .strong()
                                .size(11.5)
                                .color(egui::Color32::from_rgb(152, 234, 255)),
                        );
                        ui.horizontal_wrapped(|ui| {
                            for (mins, inc, lbl) in [
                                (1u32, 0u32, "1+0"),
                                (2, 1, "2+1"),
                                (3, 0, "3+0"),
                                (3, 2, "3+2"),
                                (5, 0, "5+0"),
                                (5, 3, "5+3"),
                                (10, 0, "10+0"),
                                (15, 10, "15+10"),
                            ] {
                                let sel = self.online_challenge_mins == mins && self.online_challenge_inc == inc;
                                if ui.selectable_label(sel, lbl).clicked() {
                                    self.online_challenge_mins = mins;
                                    self.online_challenge_inc = inc;
                                }
                            }
                        });
                        ui.add_space(3.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.online_friend_input)
                                    .desired_width(140.0)
                                    .hint_text("Lichess username..."),
                            );
                            #[cfg(target_os = "android")]
                            if ui.button("Type").clicked() {
                                self.active_prompt_target = Some(PromptTarget::FriendName);
                                self.sound.prompt_text_input("Lichess Opponent Username", &self.online_friend_input, false);
                            }
                            if ui.button("Challenge Friend").clicked() {
                                let opp = self.online_friend_input.clone();
                                let col = self.online_seek_color.clone();
                                self.lichess.challenge_user(
                                    &opp,
                                    self.online_challenge_mins,
                                    self.online_challenge_inc,
                                    self.online_seek_rated,
                                    &col,
                                );
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.add(egui::Slider::new(&mut self.lichess_ai_level, 1..=8).text("SF Lvl"));
                            if ui.button("Play Lichess Stockfish Live").clicked() {
                                let col = if self.online_seek_color == "random" {
                                    if self.player_color == Color::White { "white" } else { "black" }
                                } else {
                                    self.online_seek_color.as_str()
                                };
                                self.lichess.challenge_ai(
                                    self.lichess_ai_level,
                                    col,
                                    self.online_challenge_mins,
                                    self.online_challenge_inc,
                                );
                            }
                        });

                        // LIVE GM BROADCASTS & FRIENDS WATCHLIST
                        ui.add_space(6.0);
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new("Live GM Broadcasts & Friends")
                                    .strong()
                                    .color(egui::Color32::from_rgb(248, 214, 122)),
                            );
                            if ui.small_button("Load GM Broadcasts").clicked() {
                                self.lichess.fetch_broadcasts();
                            }
                            if self.lichess.is_authenticated() && ui.small_button("Refresh Friends").clicked() {
                                self.lichess.fetch_following();
                            }
                        });
                        if !self.broadcasts.is_empty() {
                            let mut open_round: Option<(String, String)> = None;
                            for bt in self.broadcasts.iter().take(6) {
                                ui.horizontal_wrapped(|ui| {
                                    let live_tag = if bt.ongoing { "LIVE" } else { "REPLAY" };
                                    let live_col = if bt.ongoing {
                                        egui::Color32::from_rgb(122, 245, 194)
                                    } else {
                                        egui::Color32::from_rgb(180, 192, 212)
                                    };
                                    ui.label(egui::RichText::new(live_tag).monospace().strong().size(10.0).color(live_col));
                                    let lbl = format!("{} — {}", bt.name, bt.round_name);
                                    if ui.selectable_label(false, lbl.as_str()).clicked() {
                                        open_round = Some((bt.round_id.clone(), lbl));
                                    }
                                });
                            }
                            if let Some((rid, rname)) = open_round {
                                self.lichess.fetch_broadcast_round(&rid, rname);
                            }
                        }
                        if !self.broadcast_games.is_empty() {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(format!("Round: {}", self.broadcast_round_name))
                                    .strong()
                                    .size(11.5)
                                    .color(egui::Color32::from_rgb(152, 234, 255)),
                            );
                            let mut watch_bg: Option<BroadcastGame> = None;
                            for bg in self.broadcast_games.iter().take(8) {
                                ui.horizontal_wrapped(|ui| {
                                    let w_elo = if bg.white_elo.is_empty() { String::new() } else { format!(" ({})", bg.white_elo) };
                                    let b_elo = if bg.black_elo.is_empty() { String::new() } else { format!(" ({})", bg.black_elo) };
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{}{} vs {}{} [{}]",
                                            bg.white, w_elo, bg.black, b_elo, bg.result
                                        ))
                                        .size(11.0),
                                    );
                                    if ui.small_button("Watch").clicked() {
                                        watch_bg = Some(bg.clone());
                                    }
                                });
                            }
                            if let Some(bg) = watch_bg {
                                self.lichess.stop_tv();
                                self.lichess.stop_game_stream();
                                self.online_game_id = None;
                                self.cinema_playing = false;
                                self.game_mode = GameMode::Sandbox;
                                self.white_name = bg.white;
                                self.black_name = bg.black;
                                self.pgn_input = bg.pgn.clone();
                                self.load_pgn(&bg.pgn);
                                self.show_lobby = false;
                            }
                        }
                        if self.lichess.is_authenticated() && !self.followed_players.is_empty() {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(format!(
                                    "Followed Players ({}):",
                                    self.followed_players.len()
                                ))
                                .strong()
                                .size(11.5)
                                .color(egui::Color32::from_rgb(184, 240, 255)),
                            );
                            let mut challenge_friend: Option<String> = None;
                            for fp in self.followed_players.iter().take(10) {
                                ui.horizontal(|ui| {
                                    let dot_col = if fp.online {
                                        egui::Color32::from_rgb(92, 244, 152)
                                    } else {
                                        egui::Color32::from_rgb(122, 132, 152)
                                    };
                                    ui.label(egui::RichText::new("●").size(10.0).color(dot_col));
                                    let title_prefix = if fp.title.is_empty() {
                                        String::new()
                                    } else {
                                        format!("{} ", fp.title)
                                    };
                                    ui.label(
                                        egui::RichText::new(format!("{title_prefix}{}", fp.username))
                                            .size(11.5),
                                    );
                                    if ui.small_button("Challenge").clicked() {
                                        challenge_friend = Some(fp.username.clone());
                                    }
                                });
                            }
                            if let Some(opp) = challenge_friend {
                                let col = self.online_seek_color.clone();
                                self.lichess.challenge_user(
                                    &opp,
                                    self.online_challenge_mins,
                                    self.online_challenge_inc,
                                    self.online_seek_rated,
                                    &col,
                                );
                                self.show_toast(format!(
                                    "Challenged {opp} ({}+{})!",
                                    self.online_challenge_mins, self.online_challenge_inc
                                ));
                            }
                        }

                        ui.add_space(6.0);
                        ui.separator();
                        // B. OFFLINE MODES, LICHESS TV & PUZZLES
                        ui.label(
                            egui::RichText::new("Offline Time Control & Modes:")
                                .strong()
                                .color(egui::Color32::from_rgb(248, 214, 122)),
                        );
                        ui.horizontal(|ui| {
                            for (base, inc, lbl) in [
                                (0.0f32, 0.0f32, "Unlim"),
                                (180.0, 2.0, "3+2"),
                                (300.0, 3.0, "5+3"),
                                (600.0, 0.0, "10+0"),
                                (900.0, 10.0, "15+10"),
                            ] {
                                if ui
                                    .selectable_label((self.clock_base_sec - base).abs() < 1.0, lbl)
                                    .clicked()
                                {
                                    self.clock_base_sec = base;
                                    self.clock_inc_sec = inc;
                                }
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.button("Agatha (White) vs AI").clicked() {
                                self.new_game(GameMode::VsAi, Color::White);
                                self.show_lobby = false;
                            }
                            if ui.button("Mason (Black) vs AI").clicked() {
                                self.new_game(GameMode::VsAi, Color::Black);
                                self.show_lobby = false;
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Local 2-Player").clicked() {
                                self.new_game(GameMode::Local2P, Color::White);
                                self.show_lobby = false;
                            }
                            if ui.button("Tactical Puzzles").clicked() {
                                self.new_game(GameMode::Puzzle, Color::White);
                                self.show_lobby = false;
                            }
                            if ui.button("Lichess TV").clicked() {
                                self.new_game(GameMode::LichessTv, Color::White);
                                self.show_lobby = false;
                            }
                            if ui.button("Daily Puzzle").clicked() {
                                self.lichess.fetch_daily_puzzle();
                                self.show_lobby = false;
                            }
                            if ui.button("Cinema").clicked() {
                                self.start_cinema(0);
                                self.show_lobby = false;
                            }
                            if ui.button("Vision Blitz").clicked() {
                                self.start_vision_blitz();
                                self.show_lobby = false;
                            }
                            if ui.button("Sandbox").clicked() {
                                self.new_game(GameMode::Sandbox, Color::White);
                                self.show_lobby = false;
                            }
                        });
                        ui.add_space(6.0);
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Saved Records: Puzzle Best {} · Vision Best {} · Archive {} games",
                                    self.puzzle_best_streak,
                                    self.vision_best,
                                    self.archived_games.len()
                                ))
                                .size(11.0)
                                .color(egui::Color32::from_rgb(184, 232, 255)),
                            );
                            if ui.small_button("Open Archive").clicked() {
                                self.show_lobby = false;
                                self.show_ledger = true;
                                self.ledger_tab = LedgerTab::Archive;
                            }
                        });
                        });
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 26.0, 0.82, deep_tint);
        }

        // 11B. COMPACT MOBILE MATCH ACTIONS SHEET (Resign, Draw, Accept/Decline Draw, Abort, Chat, Report, Zen!)
        if self.show_mobile_actions {
            let r = egui::Area::new(egui::Id::new("mobile_actions_sheet"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    modal_frame.show(ui, |ui| {
                        ui.set_width((screen.width() - 40.0).clamp(260.0, 340.0));
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Match Actions")
                                    .strong()
                                    .size(15.5)
                                    .color(egui::Color32::from_rgb(248, 214, 122)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Close").clicked() {
                                    self.show_mobile_actions = false;
                                }
                            });
                        });
                        ui.separator();
                        ui.label(
                            egui::RichText::new(format!(
                                "{}  vs  {}",
                                self.white_name, self.black_name
                            ))
                            .strong()
                            .size(12.5)
                            .color(egui::Color32::from_rgb(218, 228, 246)),
                        );
                        if !self.opening_name.is_empty() && self.opening_name != "Starting Position" {
                            ui.label(
                                egui::RichText::new(self.opening_name.as_str())
                                    .size(11.5)
                                    .color(egui::Color32::from_rgb(152, 234, 255)),
                            );
                        }
                        ui.add_space(6.0);

                        if self.game_mode == GameMode::LichessOnline && self.is_online_active() {
                            let opp_draw = if self.player_color == Color::White {
                                self.online_bdraw
                            } else {
                                self.online_wdraw
                            };
                            let opp_tb = if self.player_color == Color::White {
                                self.online_btakeback
                            } else {
                                self.online_wtakeback
                            };
                            if opp_draw {
                                ui.label(
                                    egui::RichText::new("Your opponent offered a draw:")
                                        .strong()
                                        .color(egui::Color32::from_rgb(255, 224, 118)),
                                );
                                ui.horizontal(|ui| {
                                    if let Some(gid) = self.online_game_id.clone() {
                                        if ui.add(egui::Button::new("Accept Draw").min_size(egui::vec2(110.0, 38.0))).clicked() {
                                            self.lichess.handle_draw(&gid, true);
                                            self.show_mobile_actions = false;
                                        }
                                        if ui.add(egui::Button::new("Decline").min_size(egui::vec2(96.0, 38.0))).clicked() {
                                            self.lichess.handle_draw(&gid, false);
                                            self.show_mobile_actions = false;
                                        }
                                    }
                                });
                                ui.add_space(6.0);
                            }
                            if opp_tb {
                                ui.label(
                                    egui::RichText::new("Your opponent requested a takeback:")
                                        .strong()
                                        .color(egui::Color32::from_rgb(152, 234, 255)),
                                );
                                ui.horizontal(|ui| {
                                    if let Some(gid) = self.online_game_id.clone() {
                                        if ui.add(egui::Button::new("Accept Takeback").min_size(egui::vec2(124.0, 38.0))).clicked() {
                                            self.lichess.handle_takeback(&gid, true);
                                            self.show_mobile_actions = false;
                                        }
                                        if ui.add(egui::Button::new("Decline").min_size(egui::vec2(92.0, 38.0))).clicked() {
                                            self.lichess.handle_takeback(&gid, false);
                                            self.show_mobile_actions = false;
                                        }
                                    }
                                });
                                ui.add_space(6.0);
                            }
                            if self.online_opponent_gone {
                                let gone_lbl = match self.online_claim_win_secs {
                                    Some(s) if s > 0 => format!("Opponent disconnected ({s}s):"),
                                    _ => "Opponent disconnected:".to_string(),
                                };
                                ui.label(
                                    egui::RichText::new(gone_lbl)
                                        .strong()
                                        .color(egui::Color32::from_rgb(255, 198, 108)),
                                );
                                if let Some(gid) = self.online_game_id.clone() {
                                    if ui
                                        .add(
                                            egui::Button::new("Claim Victory")
                                                .min_size(egui::vec2(140.0, 38.0)),
                                        )
                                        .clicked()
                                    {
                                        self.lichess.claim_victory(&gid);
                                        self.show_mobile_actions = false;
                                    }
                                }
                                ui.add_space(6.0);
                            }
                            ui.horizontal_wrapped(|ui| {
                                if let Some(gid) = self.online_game_id.clone() {
                                    if self.history.len() < 2 {
                                        if ui.add(egui::Button::new("Abort Game").min_size(egui::vec2(115.0, 38.0))).clicked() {
                                            self.show_mobile_actions = false;
                                            self.confirm_action = Some(ConfirmAction::Abort);
                                        }
                                    } else {
                                        if ui.add(egui::Button::new("Offer Draw").min_size(egui::vec2(110.0, 38.0))).clicked() {
                                            self.lichess.handle_draw(&gid, true);
                                            self.show_mobile_actions = false;
                                        }
                                        if ui.add(egui::Button::new("Request Takeback").min_size(egui::vec2(130.0, 38.0))).clicked() {
                                            self.lichess.handle_takeback(&gid, true);
                                            self.show_mobile_actions = false;
                                            self.show_toast("Takeback requested");
                                        }
                                        if ui.add(egui::Button::new("Resign").min_size(egui::vec2(96.0, 38.0))).clicked() {
                                            self.show_mobile_actions = false;
                                            self.confirm_action = Some(ConfirmAction::Resign);
                                        }
                                    }
                                }
                                if ui
                                    .add(
                                        egui::Button::new(format!("Chat ({})", self.online_chat.len()))
                                            .min_size(egui::vec2(96.0, 38.0)),
                                    )
                                    .clicked()
                                {
                                    self.show_mobile_actions = false;
                                    self.show_ledger = true;
                                    self.ledger_tab = LedgerTab::Chat;
                                }
                            });
                        } else if matches!(self.game_mode, GameMode::VsAi | GameMode::Local2P) {
                            ui.horizontal_wrapped(|ui| {
                                if ui.add(egui::Button::new("Agree Draw").min_size(egui::vec2(106.0, 38.0))).clicked() {
                                    self.drawn_by_agreement = true;
                                    storage::clear_active_game(&self.data_dir);
                                    self.show_mobile_actions = false;
                                    self.show_toast("Game Drawn by Agreement");
                                }
                                if ui.add(egui::Button::new("Resign").min_size(egui::vec2(96.0, 38.0))).clicked() {
                                    self.show_mobile_actions = false;
                                    self.confirm_action = Some(ConfirmAction::Resign);
                                }
                                if !self.history.is_empty()
                                    && ui.add(egui::Button::new("Coach Report").min_size(egui::vec2(118.0, 38.0))).clicked()
                                {
                                    self.show_mobile_actions = false;
                                    self.show_accuracy = true;
                                }
                            });
                        }
                        ui.add_space(6.0);
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            if ui.add(egui::Button::new("Flip Board").min_size(egui::vec2(96.0, 36.0))).clicked() {
                                self.orientation = self.orientation.opp();
                                self.apply_cam_preset(self.cam_preset_idx);
                                self.show_mobile_actions = false;
                            }
                            if ui.add(egui::Button::new("Zen Mode").min_size(egui::vec2(96.0, 36.0))).clicked() {
                                self.zen_mode = true;
                                self.show_mobile_actions = false;
                            }
                            if ui.add(egui::Button::new("Lobby").min_size(egui::vec2(84.0, 36.0))).clicked() {
                                self.show_mobile_actions = false;
                                self.show_lobby = true;
                            }
                        });
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 22.0, 0.84, deep_tint);
        }

        // 11C. DESTRUCTIVE ACTION CONFIRMATION MODAL (Prevents accidental 1-tap Resign / Abort / New Game / Sign Out!)
        if let Some(act) = self.confirm_action {
            let (title, body, confirm_lbl) = match act {
                ConfirmAction::Resign => (
                    "Resign Match?",
                    "Are you sure you want to resign the current game?",
                    "Yes, Resign",
                ),
                ConfirmAction::Abort => (
                    "Abort Online Game?",
                    "Abort this Lichess match before move 2 completes?",
                    "Yes, Abort",
                ),
                ConfirmAction::NewGame => (
                    "Start New Game?",
                    "Your current match is still in progress. Start a new game?",
                    "Start New",
                ),
                ConfirmAction::SignOut => (
                    "Sign Out of Lichess?",
                    "This will clear your saved Lichess API token from this device.",
                    "Sign Out",
                ),
            };
            let r = egui::Area::new(egui::Id::new("confirm_action_modal"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    modal_frame.show(ui, |ui| {
                        ui.set_width((screen.width() - 48.0).clamp(250.0, 340.0));
                        ui.label(
                            egui::RichText::new(title)
                                .strong()
                                .size(15.5)
                                .color(egui::Color32::from_rgb(255, 206, 118)),
                        );
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(body).size(13.0));
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            let danger = egui::Button::new(
                                egui::RichText::new(confirm_lbl)
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            )
                            .min_size(egui::vec2(110.0, 36.0))
                            .fill(egui::Color32::from_rgb(192, 46, 56))
                            .rounding(10.0);
                            if ui.add(danger).clicked() {
                                self.confirm_action = None;
                                match act {
                                    ConfirmAction::Resign => {
                                        if self.game_mode == GameMode::LichessOnline {
                                            if let Some(gid) = self.online_game_id.clone() {
                                                self.lichess.resign_game(&gid);
                                            }
                                        } else {
                                            self.resigned_winner = Some(self.board.side.opp());
                                            storage::clear_active_game(&self.data_dir);
                                            self.show_toast("Match Resigned");
                                        }
                                    }
                                    ConfirmAction::Abort => {
                                        if let Some(gid) = self.online_game_id.clone() {
                                            self.lichess.abort_game(&gid);
                                        }
                                    }
                                    ConfirmAction::NewGame => {
                                        self.new_game(self.game_mode, self.player_color);
                                    }
                                    ConfirmAction::SignOut => {
                                        self.lichess.sign_out();
                                        self.lichess_token_input.clear();
                                        self.online_ongoing.clear();
                                        self.online_challenges.clear();
                                        self.followed_players.clear();
                                        self.lichess_user_archive.clear();
                                        self.online_stream_status.clear();
                                        self.online_seeking = false;
                                        self.online_seek_status.clear();
                                        self.flush_settings_if_dirty(true);
                                        self.show_toast("Signed out of Lichess (saved token cleared)");
                                    }
                                }
                            }
                            if ui
                                .add(egui::Button::new("Cancel").min_size(egui::vec2(88.0, 36.0)))
                                .clicked()
                            {
                                self.confirm_action = None;
                            }
                        });
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 22.0, 0.86, deep_tint);
        }

        // 12. PROMOTION PICKER (with piece glyphs + Cancel button!)
        if let Some((from, to)) = self.pending_promo {
            let r = egui::Area::new(egui::Id::new("promo_sheet"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    modal_frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Promote Pawn")
                                    .strong()
                                    .size(15.5)
                                    .color(egui::Color32::from_rgb(248, 214, 122)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Cancel").clicked() {
                                    self.pending_promo = None;
                                }
                            });
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            for (pk, lbl) in [
                                (PieceKind::Queen, "Q  Queen"),
                                (PieceKind::Rook, "R  Rook"),
                                (PieceKind::Bishop, "B  Bishop"),
                                (PieceKind::Knight, "N  Knight"),
                            ] {
                                if ui
                                    .add(
                                        egui::Button::new(egui::RichText::new(lbl).strong().size(13.5))
                                            .min_size(egui::vec2(78.0, 42.0))
                                            .rounding(12.0),
                                    )
                                    .clicked()
                                {
                                    let chosen = self.displayed_board().legal_moves().into_iter().find(|m| {
                                        m.from == from && m.to == to && m.promotion == Some(pk)
                                    });
                                    self.pending_promo = None;
                                    if let Some(mv) = chosen {
                                        if self.retry_mistake.is_some() {
                                            self.evaluate_retry_move(mv);
                                        } else {
                                            self.execute_move(mv, false);
                                        }
                                    }
                                }
                            }
                        });
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 22.0, 0.84, deep_tint);
        }

        // 13. COMMAND PALETTE MODAL (Ctrl+K)
        if self.show_cmd_palette {
            let r = egui::Area::new(egui::Id::new("cmd_palette"))
                .anchor(egui::Align2::CENTER_TOP, [0.0, 86.0])
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    modal_frame.show(ui, |ui| {
                        ui.set_width(380.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Command Palette [Ctrl+K]").strong().size(14.0));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("X").clicked() {
                                    self.show_cmd_palette = false;
                                }
                            });
                        });
                        ui.text_edit_singleline(&mut self.cmd_query);
                        ui.separator();
                        let q = self.cmd_query.to_ascii_lowercase();
                        let mut picked: Option<&'static str> = None;
                        let cmds: &[(&str, &str)] = &[
                            ("mode_3d", "Switch to 4K 3D Sunlit Siege Valley"),
                            ("mode_hd2d", "Switch to Songs of Conquest HD-2D Pixel Art"),
                            ("mode_lichess", "Switch to Lichess 2D Tournament Board"),
                            ("game_ai", "New Match: Play vs Native Rust AI"),
                            ("game_2p", "New Match: Local 2-Player Pass & Play"),
                            ("game_tv", "Watch Live Lichess TV"),
                            ("game_puzzle", "Play Tactical Puzzles"),
                            ("game_cinema", "Watch Cinema Classics"),
                            ("game_vision", "Start Coordinate Vision Blitz (30s)"),
                            ("game_sandbox", "Open Sandbox Analysis Board"),
                            ("analyze_pv", "Run Multi-PV Top-3 Engine Analysis"),
                            ("open_book", "Open Lichess Masters Opening Explorer"),
                            ("accuracy", "Show Game Accuracy Report"),
                            ("cycle_theme", "Cycle 3D / 2D Realm Theme"),
                            ("cycle_anim", "Cycle Piece Move Animation Style"),
                            ("cycle_cam", "Cycle 3D Camera Preset"),
                            ("flip", "Flip Board Orientation"),
                            ("zen", "Toggle Zen Mode"),
                        ];
                        egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                            for &(id, label) in cmds {
                                if q.is_empty() || label.to_ascii_lowercase().contains(&q) {
                                    if ui.selectable_label(false, label).clicked() {
                                        picked = Some(id);
                                    }
                                }
                            }
                        });
                        if let Some(cmd) = picked {
                            self.show_cmd_palette = false;
                            self.cmd_query.clear();
                            match cmd {
                                "mode_3d" => self.set_visual_mode(VisualMode::Mode3D),
                                "mode_hd2d" => self.set_visual_mode(VisualMode::Hd2D),
                                "mode_lichess" => self.set_visual_mode(VisualMode::LichessFlat),
                                "game_ai" => self.new_game(GameMode::VsAi, Color::White),
                                "game_2p" => self.new_game(GameMode::Local2P, Color::White),
                                "game_tv" => self.new_game(GameMode::LichessTv, Color::White),
                                "game_puzzle" => self.new_game(GameMode::Puzzle, Color::White),
                                "game_cinema" => self.start_cinema(0),
                                "game_vision" => self.start_vision_blitz(),
                                "game_sandbox" => self.new_game(GameMode::Sandbox, Color::White),
                                "analyze_pv" => {
                                    self.show_ledger = true;
                                    self.ledger_tab = LedgerTab::Engine;
                                    self.trigger_multi_pv();
                                }
                                "open_book" => {
                                    if online_fair_play {
                                        self.show_toast("Opening Explorer is disabled during live Lichess games (Fair Play)!");
                                    } else {
                                        self.show_ledger = true;
                                        self.ledger_tab = LedgerTab::Book;
                                        self.lichess.fetch_opening_book(self.board.to_fen(), self.book_masters);
                                    }
                                }
                                "accuracy" => self.show_accuracy = true,
                                "cycle_theme" => {
                                    self.theme_idx = (self.theme_idx + 1) % THEMES.len();
                                    self.show_toast(format!("Theme: {}", THEMES[self.theme_idx].name));
                                }
                                "cycle_anim" => {
                                    self.move_style = self.move_style.next();
                                    self.show_toast(format!("Move Animation: {}", self.move_style.label()));
                                }
                                "cycle_cam" => self.apply_cam_preset(self.cam_preset_idx + 1),
                                "flip" => {
                                    self.orientation = self.orientation.opp();
                                    self.apply_cam_preset(self.cam_preset_idx);
                                }
                                "zen" => self.zen_mode = !self.zen_mode,
                                _ => {}
                            }
                        }
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 24.0, 0.84, deep_tint);
        }

        // 14. PRO GAME REVIEW & BLUNDER COACH MODAL (DEEP ASYNC ENGINE ANALYSIS!)
        if self.show_accuracy {
            let modal_w = (screen.width() - 32.0).min(410.0);
            let mut want_run_review = false;
            let mut jump_to_ply: Option<usize> = None;
            let r = egui::Area::new(egui::Id::new("accuracy_modal"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    modal_frame.show(ui, |ui| {
                        ui.set_width(modal_w);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Game Review & Blunder Coach")
                                    .strong()
                                    .size(15.5)
                                    .color(egui::Color32::from_rgb(248, 214, 122)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Close").clicked() {
                                    self.show_accuracy = false;
                                }
                                if !self.review_running
                                    && !self.history.is_empty()
                                    && !self.is_online_active()
                                    && ui.small_button("Run Deep Scan").clicked()
                                {
                                    want_run_review = true;
                                }
                            });
                        });
                        ui.separator();

                        if self.review_running {
                            let (cur, tot) = self.review_progress;
                            let frac = if tot > 0 { cur as f32 / tot as f32 } else { 0.0 };
                            ui.add(
                                egui::ProgressBar::new(frac)
                                    .text(format!("Deep Engine Analyzing Ply {cur} / {tot}..."))
                                    .desired_height(18.0),
                            );
                            ui.add_space(6.0);
                        }

                        if let Some(rep) = self.game_review.clone() {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!("Agatha: {:.1}%", rep.white_acc))
                                            .strong()
                                            .size(16.0)
                                            .color(egui::Color32::from_rgb(138, 206, 255)),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!("Est. Rating ~{}", rep.white_est_elo))
                                            .size(11.5)
                                            .color(egui::Color32::from_rgb(186, 218, 255)),
                                    );
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            egui::RichText::new(format!("Mason: {:.1}%", rep.black_acc))
                                                .strong()
                                                .size(16.0)
                                                .color(egui::Color32::from_rgb(255, 138, 138)),
                                        );
                                        ui.label(
                                            egui::RichText::new(format!("Est. Rating ~{}", rep.black_est_elo))
                                                .size(11.5)
                                                .color(egui::Color32::from_rgb(255, 186, 186)),
                                        );
                                    });
                                });
                            });
                            ui.add_space(6.0);
                            let classes = [
                                MoveClass::Brilliant,
                                MoveClass::Great,
                                MoveClass::Best,
                                MoveClass::Good,
                                MoveClass::Book,
                                MoveClass::Inaccuracy,
                                MoveClass::Mistake,
                                MoveClass::Blunder,
                            ];
                            for cls in classes {
                                let bi = cls.bucket_idx();
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(format!("{:>3}", rep.white_counts[bi])).monospace().strong());
                                    ui.add_space(14.0);
                                    ui.label(
                                        egui::RichText::new(format!("{}  {}", cls.symbol(), cls.label()))
                                            .strong()
                                            .color(move_class_color(cls)),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(egui::RichText::new(format!("{:>3}", rep.black_counts[bi])).monospace().strong());
                                    });
                                });
                            }
                            if !rep.key_moments.is_empty() {
                                ui.add_space(6.0);
                                ui.separator();
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Key Turning Points ({}) — Tap to inspect on board:",
                                        rep.key_moments.len()
                                    ))
                                    .strong()
                                    .size(12.0)
                                    .color(egui::Color32::from_rgb(248, 214, 122)),
                                );
                                egui::ScrollArea::vertical().max_height(145.0).show(ui, |ui| {
                                    for &ply in &rep.key_moments {
                                        if let Some(mr) = rep.moves.get(ply - 1) {
                                            let mnum = (ply + 1) / 2;
                                            let dots = if mr.mover == Color::White { "." } else { "..." };
                                            let text = if mr.played_move != mr.best_move
                                                && matches!(mr.class, MoveClass::Mistake | MoveClass::Blunder)
                                            {
                                                format!(
                                                    "{mnum}{dots} {}{}  ->  Better: {}",
                                                    mr.played_san,
                                                    mr.class.symbol(),
                                                    mr.best_san
                                                )
                                            } else {
                                                format!(
                                                    "{mnum}{dots} {}{}  ({})",
                                                    mr.played_san,
                                                    mr.class.symbol(),
                                                    mr.class.label()
                                                )
                                            };
                                            if ui
                                                .selectable_label(
                                                    false,
                                                    egui::RichText::new(text)
                                                        .size(11.5)
                                                        .color(move_class_color(mr.class)),
                                                )
                                                .clicked()
                                            {
                                                jump_to_ply = Some(ply);
                                            }
                                        }
                                    }
                                });
                            }
                        } else {
                            let (w_acc, b_acc, wc, bc) = self.compute_accuracy_report();
                            ui.label(
                                egui::RichText::new("Quick Static Preview — tap 'Run Deep Scan' for move-by-move Blunder Coach, Brilliant moves & Best-Move arrows!")
                                    .size(11.0)
                                    .color(egui::Color32::from_rgb(190, 206, 228)),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("Agatha: {:.1}%", w_acc))
                                        .strong()
                                        .size(15.5)
                                        .color(egui::Color32::from_rgb(138, 206, 255)),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(
                                        egui::RichText::new(format!("Mason: {:.1}%", b_acc))
                                            .strong()
                                            .size(15.5)
                                            .color(egui::Color32::from_rgb(255, 138, 138)),
                                    );
                                });
                            });
                            let labels = [
                                ("Best", egui::Color32::from_rgb(104, 245, 178)),
                                ("Good", egui::Color32::from_rgb(148, 212, 255)),
                                ("Inaccuracy", egui::Color32::from_rgb(250, 214, 102)),
                                ("Mistake", egui::Color32::from_rgb(255, 152, 76)),
                                ("Blunder", egui::Color32::from_rgb(255, 86, 98)),
                            ];
                            for (i, &(lbl, col)) in labels.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(format!("{:>3}", wc[i])).monospace().strong());
                                    ui.add_space(16.0);
                                    ui.label(egui::RichText::new(lbl).strong().color(col));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(egui::RichText::new(format!("{:>3}", bc[i])).monospace().strong());
                                    });
                                });
                            }
                        }
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 24.0, 0.84, deep_tint);
            if want_run_review {
                self.start_game_review();
            }
            if let Some(ply) = jump_to_ply {
                self.show_accuracy = false;
                self.show_ledger = true;
                self.ledger_tab = LedgerTab::Moves;
                self.review_ply = if ply >= self.history.len() { None } else { Some(ply) };
                if let Some(mr) = self.game_review.as_ref().and_then(|r| r.moves.get(ply - 1)) {
                    self.eval_cp = mr.eval_after_cp;
                }
                self.shadow_dirty = true;
            }
        }

        // 15. FLOATING NON-BLOCKING LIQUID GLASS TOAST CALLOUT (DYNAMICALLY STACKS ABOVE DOCK/SHELF/GAMEOVER!)
        if self.toast_timer > 0.0 && !self.toast_msg.is_empty() {
            let toast_y = match (self.show_dock_extra, is_gameover) {
                (true, true) => bot_safe - 168.0,
                (true, false) | (false, true) => bot_safe - 112.0,
                (false, false) => bot_safe - 56.0,
            };
            let r = egui::Area::new(egui::Id::new("toast_pill"))
                .anchor(egui::Align2::CENTER_BOTTOM, [0.0, toast_y])
                .interactable(false)
                .show(ctx, |ui| {
                    glass_frame.show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(self.toast_msg.as_str())
                                .strong()
                                .size(13.5)
                                .color(egui::Color32::from_rgb(255, 244, 206)),
                        );
                    });
                })
                .response
                .rect;
            push_glass(glass, r, 99.0, 0.84, deep_tint);
        }
    }
}

impl ApplicationHandler for ChivalryApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.sound.set_suspended(false);
        if self.lichess.is_authenticated() {
            self.lichess.start_event_stream();
            if self.is_online_active() {
                if let Some(gid) = self.online_game_id.clone() {
                    self.lichess.start_game_stream(&gid);
                }
            }
        }
        if self.window.is_some() {
            return;
        }
        let attrs = WindowAttributes::default()
            .with_title("ChivalryChess v9.0 — Persistent Engine, Opening Book, UCI Stockfish & Android 15")
            .with_inner_size(winit::dpi::LogicalSize::new(1360.0, 860.0));
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        let egui_state = egui_winit::State::new(
            self.egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            Some(winit::window::Theme::Dark),
            None,
        );
        // Re-lock dark glass theme after egui_winit::State::new so Android Light Mode NEVER turns headings black!
        apply_dark_glass_theme(&self.egui_ctx);
        let mut renderer = GpuRenderer::new(window.clone());
        renderer.set_graphics_quality(self.graphics_quality);
        self.window = Some(window);
        self.renderer = Some(renderer);
        self.egui_state = Some(egui_state);
        self.redraw_pending_2d = true;
        self.next_idle_redraw = Instant::now();
    }

    #[cfg(target_os = "android")]
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.sound.set_suspended(true);
        self.sound.hide_soft_input();
        self.ime_shown = false;
        self.flush_settings_if_dirty(true);
        self.save_offline_snapshot();
        // Drop GPU renderer AND reset egui_ctx + 2D piece atlas so resumed() re-uploads all font & piece textures cleanly!
        self.renderer = None;
        self.egui_state = None;
        self.lichess_atlas = None;
        self.egui_ctx = egui::Context::default();
        apply_dark_glass_theme(&self.egui_ctx);
        let mut style = (*self.egui_ctx.style()).clone();
        style.spacing.button_padding = egui::vec2(11.0, 6.0);
        style.spacing.item_spacing = egui::vec2(6.0, 6.0);
        style.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::new(13.5, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::new(13.5, egui::FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
        );
        self.egui_ctx.set_style(style);
        self.window = None;
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let mut consumed = false;
        if let (Some(win), Some(st)) = (self.window.as_ref(), self.egui_state.as_mut()) {
            let resp = st.on_window_event(win, &event);
            consumed = resp.consumed;
        }
        if !matches!(event, WindowEvent::RedrawRequested) {
            self.redraw_pending_2d = true;
        }
        let over_ui = self.egui_ctx.is_pointer_over_area() || self.egui_ctx.wants_pointer_input();

        match event {
            WindowEvent::CloseRequested => {
                self.flush_settings_if_dirty(true);
                self.save_offline_snapshot();
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                if new_size.width > 0 && new_size.height > 0 {
                    if let Some(r) = self.renderer.as_mut() {
                        r.resize(new_size.width, new_size.height);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.update_and_render();
            }

            // MOUSE WHEEL ZOOM — ALWAYS WORKS IN 3D, HD-2D & LICHESS!
            WindowEvent::MouseWheel { delta, .. } => {
                if !over_ui {
                    let scroll = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(PhysicalPosition { y, .. }) => (y as f32) * 0.025,
                    };
                    let factor = (1.0 + scroll * 0.11).clamp(0.75, 1.32);
                    self.zoom_by(factor);
                }
            }

            // 3D / HD-2D MOUSE INTERACTION (Lichess 2D board handles its own crisp interaction inside board2d.rs!)
            WindowEvent::CursorMoved { position, .. } => {
                let next = Vec2::new(position.x as f32, position.y as f32);
                let delta = next - self.cursor_pos;
                self.cursor_pos = next;
                if self.visual_mode == VisualMode::LichessFlat {
                    return;
                }
                if self.orbit_dragging && !self.cam_locked {
                    self.cam_yaw -= delta.x * 0.006;
                    self.cam_pitch = (self.cam_pitch + delta.y * 0.005).clamp(0.22, 1.46);
                } else if self.left_down && !over_ui {
                    if self.dragging_sq.is_some() {
                        if let Some((hit, _)) = self.raycast_board(self.cursor_pos) {
                            self.drag_world_pos =
                                Vec3::new(hit.x.clamp(-4.2, 4.2), 0.78, hit.z.clamp(-4.2, 4.2));
                        }
                    } else if (self.cursor_pos - self.drag_origin_px).length() > 8.0
                        && !self.cam_locked
                    {
                        self.orbit_dragging = true;
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if self.visual_mode == VisualMode::LichessFlat {
                    return;
                }
                if consumed || over_ui {
                    if state == ElementState::Released {
                        self.left_down = false;
                        self.right_down = false;
                        self.orbit_dragging = false;
                        if self.dragging_sq.take().is_some() {
                            self.shadow_dirty = true;
                        }
                    }
                    return;
                }
                match (button, state) {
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
                        self.drag_started_on_selected = false;
                        if let Some((hit, Some(sq))) = self.raycast_board(self.cursor_pos) {
                            // Allow dragging ANY own piece (even if already selected!)
                            if self.can_pick_piece(sq) {
                                self.drag_started_on_selected = self.selected_sq == Some(sq);
                                self.selected_sq = Some(sq);
                                self.legal_for_selected = self.displayed_board().legal_moves_from(sq);
                                self.dragging_sq = Some(sq);
                                self.drag_world_pos = hit + Vec3::Y * 0.72;
                                self.sound.play_select();
                            }
                        }
                    }
                    (MouseButton::Left, ElementState::Released) => {
                        self.left_down = false;
                        let was_orbit = self.orbit_dragging;
                        self.orbit_dragging = false;
                        let dragged = self.dragging_sq.take();
                        if dragged.is_some() {
                            self.shadow_dirty = true;
                        }
                        let moved_dist = (self.cursor_pos - self.drag_origin_px).length();
                        if !was_orbit {
                            if let Some((_, Some(sq))) = self.raycast_board(self.cursor_pos) {
                                if let Some(from_sq) = dragged {
                                    if from_sq != sq {
                                        self.handle_square_tap(sq);
                                    } else if moved_dist < 10.0 && self.drag_started_on_selected {
                                        // Clicking already-selected piece toggles selection off cleanly
                                        self.selected_sq = None;
                                        self.legal_for_selected.clear();
                                    }
                                } else {
                                    self.handle_square_tap(sq);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }

            // FULL MULTI-TOUCH SUPPORT (ANDROID 13 TABLETS & PHONES):
            // - 2 FINGERS = SMOOTH PINCH-TO-ZOOM (works in 3D, HD-2D & Lichess!)
            // - 1 FINGER ON OWN PIECE = PICK UP & DRAG PIECE TO TARGET SQUARE (or Tap-to-Move!)
            // - 1 FINGER ON EMPTY BOARD/SKY = SMOOTH 3D CAMERA ORBIT!
            WindowEvent::Touch(touch) => {
                let p = Vec2::new(touch.location.x as f32, touch.location.y as f32);
                match touch.phase {
                    TouchPhase::Started => {
                        self.active_touches.insert(touch.id, p);
                        if self.active_touches.len() >= 2 {
                            // Enter 2-finger pinch-to-zoom! Cancel single-finger drag/orbit cleanly.
                            if self.dragging_sq.take().is_some() {
                                self.shadow_dirty = true;
                            }
                            self.orbit_dragging = false;
                            let pts: Vec<Vec2> = self.active_touches.values().copied().collect();
                            self.pinch_prev_dist = Some(pts[0].distance(pts[1]).max(1.0));
                            return;
                        }
                        if consumed || over_ui || self.visual_mode == VisualMode::LichessFlat {
                            return;
                        }
                        self.primary_touch_id = Some(touch.id);
                        self.cursor_pos = p;
                        self.drag_origin_px = p;
                        self.orbit_dragging = false;
                        self.drag_started_on_selected = false;
                        if let Some((hit, Some(sq))) = self.raycast_board(p) {
                            if self.can_pick_piece(sq) {
                                self.drag_started_on_selected = self.selected_sq == Some(sq);
                                self.selected_sq = Some(sq);
                                self.legal_for_selected = self.displayed_board().legal_moves_from(sq);
                                self.dragging_sq = Some(sq);
                                self.drag_world_pos = hit + Vec3::Y * 0.78;
                                self.sound.play_select();
                            }
                        }
                    }
                    TouchPhase::Moved => {
                        let prev = self.active_touches.insert(touch.id, p);
                        if self.active_touches.len() >= 2 {
                            let pts: Vec<Vec2> = self.active_touches.values().copied().collect();
                            let dist = pts[0].distance(pts[1]).max(1.0);
                            if let Some(prev_d) = self.pinch_prev_dist {
                                let ratio = (dist / prev_d).clamp(0.82, 1.22);
                                if (ratio - 1.0).abs() > 0.002 {
                                    self.zoom_by(ratio);
                                }
                            }
                            self.pinch_prev_dist = Some(dist);
                            return;
                        }
                        if consumed || over_ui || self.visual_mode == VisualMode::LichessFlat {
                            return;
                        }
                        if self.primary_touch_id == Some(touch.id) {
                            self.cursor_pos = p;
                            if self.dragging_sq.is_some() {
                                if let Some((hit, _)) = self.raycast_board(p) {
                                    self.drag_world_pos = Vec3::new(
                                        hit.x.clamp(-4.2, 4.2),
                                        0.82,
                                        hit.z.clamp(-4.2, 4.2),
                                    );
                                }
                            } else if let Some(prev_p) = prev {
                                let d = p - prev_p;
                                let scale = self.window.as_ref().map(|w| w.scale_factor() as f32).unwrap_or(1.0);
                                let orbit_slop = (10.0 * scale).max(14.0);
                                if (p - self.drag_origin_px).length() > orbit_slop && !self.cam_locked {
                                    self.orbit_dragging = true;
                                    self.cam_yaw -= d.x * 0.0055;
                                    self.cam_pitch = (self.cam_pitch + d.y * 0.0048).clamp(0.22, 1.46);
                                }
                            }
                        }
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled => {
                        self.active_touches.remove(&touch.id);
                        if self.active_touches.len() < 2 {
                            self.pinch_prev_dist = None;
                        }
                        if self.primary_touch_id == Some(touch.id) {
                            self.primary_touch_id = None;
                            let was_orbit = self.orbit_dragging;
                            self.orbit_dragging = false;
                            let dragged = self.dragging_sq.take();
                            if dragged.is_some() {
                                self.shadow_dirty = true;
                            }
                            let scale = self.window.as_ref().map(|w| w.scale_factor() as f32).unwrap_or(1.0);
                            let tap_slop = (10.0 * scale).max(12.0);
                            let moved_dist = (p - self.drag_origin_px).length();
                            if !was_orbit
                                && !consumed
                                && !over_ui
                                && self.visual_mode != VisualMode::LichessFlat
                            {
                                if let Some((_, Some(sq))) = self.raycast_board(p) {
                                    if let Some(from_sq) = dragged {
                                        if from_sq != sq {
                                            self.handle_square_tap(sq);
                                        } else if moved_dist < tap_slop && self.drag_started_on_selected {
                                            self.selected_sq = None;
                                            self.legal_for_selected.clear();
                                        }
                                    } else {
                                        self.handle_square_tap(sq);
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // FULL KEYBOARD SHORTCUT PARITY!
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed =>
            {
                let ctrl = self.egui_ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
                if let PhysicalKey::Code(code) = event.physical_key {
                    if ctrl && code == KeyCode::KeyK {
                        self.show_cmd_palette = !self.show_cmd_palette;
                        return;
                    }
                    if code == KeyCode::Escape {
                        self.show_cmd_palette = false;
                        self.show_settings = false;
                        self.show_lobby = false;
                        self.show_accuracy = false;
                        self.show_mode_menu = false;
                        self.show_mobile_actions = false;
                        self.confirm_action = None;
                        self.pending_promo = None;
                        self.pending_confirm = None;
                        self.retry_mistake = None;
                        return;
                    }
                    if self.egui_ctx.wants_keyboard_input() {
                        return;
                    }
                    match code {
                        KeyCode::Slash => {
                            self.show_dock_extra = true;
                            self.focus_san_next = true;
                        }
                        KeyCode::Space if self.game_mode == GameMode::Cinema => {
                            self.cinema_playing = !self.cinema_playing;
                        }
                        KeyCode::Equal | KeyCode::NumpadAdd => self.zoom_by(1.16),
                        KeyCode::Minus | KeyCode::NumpadSubtract => self.zoom_by(0.86),
                        KeyCode::KeyX => {
                            let next = if self.visual_mode == VisualMode::Hd2D {
                                VisualMode::Mode3D
                            } else {
                                VisualMode::Hd2D
                            };
                            self.set_visual_mode(next);
                        }
                        KeyCode::KeyY => {
                            self.move_style = self.move_style.next();
                            self.show_toast(format!("Move Animation: {}", self.move_style.label()));
                        }
                        KeyCode::KeyC => self.apply_cam_preset(self.cam_preset_idx + 1),
                        KeyCode::KeyF => {
                            self.orientation = self.orientation.opp();
                            self.apply_cam_preset(self.cam_preset_idx);
                        }
                        KeyCode::KeyT => {
                            if self.visual_mode == VisualMode::LichessFlat {
                                self.lichess_palette_idx = (self.lichess_palette_idx + 1) % LICHESS_PALETTES.len();
                                self.show_toast(format!("Lichess Board: {}", LICHESS_PALETTES[self.lichess_palette_idx]));
                            } else {
                                self.theme_idx = (self.theme_idx + 1) % THEMES.len();
                                self.show_toast(format!("Theme: {}", THEMES[self.theme_idx].name));
                            }
                        }
                        KeyCode::KeyW => {
                            self.weather_mode = (self.weather_mode + 1) % 6;
                            let w_lbl = match self.weather_mode {
                                0 => "Dynamic Battle (Auto)",
                                1 => "Sunlit Clear",
                                2 => "Overcast Mist",
                                3 => "Siege Rain",
                                4 => "Thunderstorm",
                                _ => "Highland Snowfall",
                            };
                            self.flush_settings_if_dirty(false);
                            self.show_toast(format!("Weather: {w_lbl}"));
                        }
                        KeyCode::KeyV => {
                            self.show_heatmap = !self.show_heatmap;
                            self.show_toast(if self.show_heatmap {
                                "Territory Heatmap ON"
                            } else {
                                "Territory Heatmap OFF"
                            });
                        }
                        KeyCode::KeyH => self.trigger_ai_search(true),
                        KeyCode::KeyR => self.apply_cam_preset(0),
                        KeyCode::KeyL => self.cam_locked = !self.cam_locked,
                        KeyCode::KeyM => {
                            let next_m = !self.sound.muted;
                            self.sound.set_muted(next_m);
                        }
                        KeyCode::KeyZ => self.zen_mode = !self.zen_mode,
                        KeyCode::Tab => self.show_ledger = !self.show_ledger,
                        KeyCode::ArrowLeft => self.scrub_history(-1),
                        KeyCode::ArrowRight => self.scrub_history(1),
                        KeyCode::ArrowUp => {
                            self.review_ply = Some(0);
                            self.shadow_dirty = true;
                        }
                        KeyCode::ArrowDown => {
                            self.review_ply = None;
                            self.shadow_dirty = true;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.is_window_minimized() {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        if self.needs_continuous_redraw() {
            event_loop.set_control_flow(ControlFlow::Wait);
            if let Some(win) = self.window.as_ref() {
                win.request_redraw();
            }
            return;
        }
        // Idle Lichess 2D adaptive pacing: ~8Hz (120ms) clock/network poll cadence, waking immediately on any user input!
        let now = Instant::now();
        if self.redraw_pending_2d || now >= self.next_idle_redraw {
            self.redraw_pending_2d = false;
            self.next_idle_redraw = now + Duration::from_millis(120);
            if let Some(win) = self.window.as_ref() {
                win.request_redraw();
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_idle_redraw));
    }
}
