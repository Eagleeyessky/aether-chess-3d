use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedSettings {
    pub visual_mode: u8, // 0 = 3D, 1 = HD-2D, 2 = Lichess 2D
    pub move_style: u8,  // 0..4
    pub theme_idx: usize,
    pub lichess_palette_idx: usize,
    pub graphics_quality: u8, // 0 = 120Hz Esports, 1 = Balanced, 2 = Ultra Crisp
    pub weather_mode: u8,     // 0 = Dynamic Battle, 1 = Clear, 2 = Mist, 3 = Rain, 4 = Storm, 5 = Snow
    pub weather_audio: bool,
    pub ai_depth: u8,
    #[serde(default)]
    pub use_uci_engine: bool,
    #[serde(default)]
    pub uci_engine_path: String,
    pub hd2d_pixel_scale: f32,
    pub board2d_zoom: f32,
    pub confirm_moves: bool,
    pub show_coords_3d: bool,
    #[serde(default)]
    pub tactical_clarity_3d: bool,
    pub show_pv_arrows: bool,
    pub muted: bool,
    pub volume: f32,
    pub haptics_enabled: bool,
    pub clock_base_sec: f32,
    pub clock_inc_sec: f32,
    pub online_seek_rated: bool,
    pub online_seek_mins: u32,
    pub online_seek_inc: u32,
    pub online_seek_color: String,
    pub lichess_token: String,
    pub puzzle_streak: u32,
    pub puzzle_best_streak: u32,
    pub vision_best: u32,
}

impl Default for SavedSettings {
    fn default() -> Self {
        Self {
            visual_mode: 0,
            move_style: 0,
            theme_idx: 0,
            lichess_palette_idx: 0,
            graphics_quality: 1,
            weather_mode: 0,
            weather_audio: true,
            ai_depth: 3,
            use_uci_engine: false,
            uci_engine_path: String::new(),
            hd2d_pixel_scale: 3.4,
            board2d_zoom: 1.0,
            confirm_moves: false,
            show_coords_3d: true,
            tactical_clarity_3d: false,
            show_pv_arrows: true,
            muted: false,
            volume: 0.85,
            haptics_enabled: true,
            clock_base_sec: 600.0,
            clock_inc_sec: 0.0,
            online_seek_rated: true,
            online_seek_mins: 10,
            online_seek_inc: 0,
            online_seek_color: "random".to_string(),
            lichess_token: String::new(),
            puzzle_streak: 0,
            puzzle_best_streak: 0,
            vision_best: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchivedGame {
    pub id: u64,
    pub date_label: String,
    pub mode: String,
    pub white: String,
    pub black: String,
    pub result: String, // "1-0", "0-1", "1/2-1/2", "*"
    pub reason: String,
    pub opening: String,
    pub plies: usize,
    pub pgn: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveGameSnapshot {
    pub mode: u8, // 0 = VsAi, 1 = Local2P, 2 = Sandbox, 3 = Puzzle
    pub player_color_white: bool,
    pub initial_fen: String,
    pub uci_moves: Vec<String>,
    pub white_name: String,
    pub black_name: String,
    pub clock_base_sec: f32,
    pub clock_inc_sec: f32,
    pub white_time: f32,
    pub black_time: f32,
    pub saved_at: u64,
}

/// Resolve the OS-appropriate persistent app data directory on Desktop (Windows %APPDATA%, Linux/macOS ~/.local/share).
pub fn desktop_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("ChivalryChess");
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(".local").join("share").join("ChivalryChess");
        }
    }
    PathBuf::from("chivalry_chess_data")
}

fn with_added_ext(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

fn atomic_write(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let bak = with_added_ext(path, ".bak");
    if path.exists() {
        let _ = fs::copy(path, &bak);
    }
    let tmp = with_added_ext(path, ".tmp");
    let wrote_tmp = fs::File::create(&tmp)
        .and_then(|mut file| {
            file.write_all(contents.as_bytes())?;
            file.sync_all()
        })
        .is_ok();
    if wrote_tmp {
        if fs::rename(&tmp, path).is_err() {
            let _ = fs::File::create(path).and_then(|mut file| {
                file.write_all(contents.as_bytes())?;
                file.sync_all()
            });
            let _ = fs::remove_file(&tmp);
        }
    } else {
        let _ = fs::File::create(path).and_then(|mut file| {
            file.write_all(contents.as_bytes())?;
            file.sync_all()
        });
        let _ = fs::remove_file(&tmp);
    }
}

fn read_json_with_backup<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    if let Ok(text) = fs::read_to_string(path) {
        if let Ok(val) = serde_json::from_str::<T>(&text) {
            return Some(val);
        }
    }
    let bak = with_added_ext(path, ".bak");
    if let Ok(text) = fs::read_to_string(&bak) {
        if let Ok(val) = serde_json::from_str::<T>(&text) {
            return Some(val);
        }
    }
    None
}

pub fn load_settings(dir: &Path) -> SavedSettings {
    read_json_with_backup(&dir.join("settings.json")).unwrap_or_default()
}

pub fn save_settings(dir: &Path, settings: &SavedSettings) {
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        atomic_write(&dir.join("settings.json"), &json);
    }
}

pub fn load_archive(dir: &Path) -> Vec<ArchivedGame> {
    read_json_with_backup(&dir.join("games_archive.json")).unwrap_or_default()
}

pub fn save_archive(dir: &Path, games: &[ArchivedGame]) {
    if let Ok(json) = serde_json::to_string_pretty(games) {
        atomic_write(&dir.join("games_archive.json"), &json);
    }
}

pub fn load_active_game(data_dir: &Path) -> Option<ActiveGameSnapshot> {
    read_json_with_backup(&data_dir.join("active_game.json"))
}

pub fn save_active_game(data_dir: &Path, snap: &ActiveGameSnapshot) {
    if let Ok(json) = serde_json::to_string_pretty(snap) {
        atomic_write(&data_dir.join("active_game.json"), &json);
    }
}

pub fn clear_active_game(data_dir: &Path) {
    let path = data_dir.join("active_game.json");
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(with_added_ext(&path, ".bak"));
    let _ = fs::remove_file(with_added_ext(&path, ".tmp"));
}

pub fn unix_timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Pure-Rust UTC date-time formatter ("YYYY-MM-DD HH:MM UTC") using Howard Hinnant's civil-from-days algorithm (zero external crates!).
pub fn format_utc_timestamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hh = rem / 3_600;
    let mm = (rem % 3_600) / 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "chivalry_chess_storage_test_{}_{}_{}",
            std::process::id(),
            unix_timestamp_secs(),
            label
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn active_game_snapshot_save_load_and_clear() {
        let dir = test_dir("active_snapshot");
        assert!(load_active_game(&dir).is_none());

        let snap = ActiveGameSnapshot {
            mode: 0,
            player_color_white: true,
            initial_fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string(),
            uci_moves: vec!["e2e4".to_string(), "e7e5".to_string(), "g1f3".to_string()],
            white_name: "Agatha Commander".to_string(),
            black_name: "Mason AI (Depth 4)".to_string(),
            clock_base_sec: 600.0,
            clock_inc_sec: 5.0,
            white_time: 582.5,
            black_time: 591.0,
            saved_at: 1_700_000_000,
        };

        save_active_game(&dir, &snap);
        let loaded = load_active_game(&dir).expect("should load saved snapshot");
        assert_eq!(loaded, snap);

        // Save a second time to ensure .bak is also created, then clear removes both.
        let mut snap2 = snap.clone();
        snap2.uci_moves.push("b8c6".to_string());
        save_active_game(&dir, &snap2);
        assert_eq!(load_active_game(&dir), Some(snap2));

        clear_active_game(&dir);
        assert!(load_active_game(&dir).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_and_archive_recover_from_bak_on_corrupted_json() {
        let dir = test_dir("bak_recovery");

        // Write valid settings v1, then v2 (which rotates v1 into settings.json.bak)
        let mut s1 = SavedSettings::default();
        s1.ai_depth = 5;
        s1.puzzle_best_streak = 17;
        s1.lichess_token = "tok_backup_ok".to_string();
        save_settings(&dir, &s1);

        let mut s2 = s1.clone();
        s2.ai_depth = 6;
        save_settings(&dir, &s2);

        // Corrupt main settings.json -> must fall back to settings.json.bak (s1)
        fs::write(dir.join("settings.json"), "{ corrupted json !!!").expect("corrupt settings");
        let recovered_settings = load_settings(&dir);
        assert_eq!(recovered_settings.ai_depth, 5);
        assert_eq!(recovered_settings.puzzle_best_streak, 17);
        assert_eq!(recovered_settings.lichess_token, "tok_backup_ok");

        // Write valid archive v1, then v2 (rotates v1 into games_archive.json.bak)
        let g1 = ArchivedGame {
            id: 42,
            date_label: "2026-04-01 12:00".to_string(),
            mode: "VsAi".to_string(),
            white: "Agatha".to_string(),
            black: "Mason".to_string(),
            result: "1-0".to_string(),
            reason: "Checkmate".to_string(),
            opening: "Italian Game".to_string(),
            plies: 24,
            pgn: "1. e4 e5 1-0".to_string(),
        };
        save_archive(&dir, &[g1.clone()]);
        let mut g2 = g1.clone();
        g2.id = 43;
        save_archive(&dir, &[g1.clone(), g2]);

        // Corrupt main games_archive.json -> must fall back to games_archive.json.bak
        fs::write(dir.join("games_archive.json"), "[truncated").expect("corrupt archive");
        let recovered_archive = load_archive(&dir);
        assert_eq!(recovered_archive.len(), 1);
        assert_eq!(recovered_archive[0].id, 42);
        assert_eq!(recovered_archive[0].opening, "Italian Game");

        let _ = fs::remove_dir_all(&dir);
    }
}
