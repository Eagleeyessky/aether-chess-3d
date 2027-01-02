use std::path::{Path, PathBuf};
#[cfg(not(target_os = "android"))]
use std::io::{BufRead, BufReader, Write};
#[cfg(not(target_os = "android"))]
use std::process::{Child, ChildStdin, Command, Stdio};
#[cfg(not(target_os = "android"))]
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
#[cfg(not(target_os = "android"))]
use std::thread;
#[cfg(not(target_os = "android"))]
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UciPvLine {
    pub multipv: usize,
    pub depth: u8,
    pub score_cp_white: i32, // mate scores mapped to +/- (100_000 - ply)
    pub pv_uci: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct UciSearchResult {
    pub best_move_uci: Option<String>,
    pub score_cp_white: i32,
    pub depth: u8,
    pub pvs: Vec<UciPvLine>,
}

/// Parse a UCI `info ...` line into a `UciPvLine`.
/// UCI scores are from the side-to-move's perspective; this negates when `!side_is_white`
/// so `score_cp_white` is always from White's perspective.
pub fn parse_uci_info_line(line: &str, side_is_white: bool) -> Option<UciPvLine> {
    let trimmed = line.trim();
    if !trimmed.starts_with("info ") {
        return None;
    }

    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    let mut depth: u8 = 0;
    let mut multipv: usize = 1;
    let mut raw_score: Option<i32> = None;
    let mut pv_uci: Vec<String> = Vec::new();

    let mut i = 1;
    while i < tokens.len() {
        match tokens[i] {
            "string" => return None,
            "depth" if i + 1 < tokens.len() => {
                if let Ok(d) = tokens[i + 1].parse::<u32>() {
                    depth = d.min(255) as u8;
                }
                i += 2;
            }
            "multipv" if i + 1 < tokens.len() => {
                if let Ok(mpv) = tokens[i + 1].parse::<usize>() {
                    multipv = mpv.max(1);
                }
                i += 2;
            }
            "score" if i + 2 < tokens.len() => {
                match tokens[i + 1] {
                    "cp" => {
                        if let Ok(cp) = tokens[i + 2].parse::<i32>() {
                            raw_score = Some(cp);
                        }
                    }
                    "mate" => {
                        if let Ok(m) = tokens[i + 2].parse::<i32>() {
                            let mapped = if m > 0 {
                                100_000 - m.min(500)
                            } else if m < 0 {
                                -(100_000 - m.saturating_abs().min(500))
                            } else {
                                -100_000
                            };
                            raw_score = Some(mapped);
                        }
                    }
                    _ => {}
                }
                i += 3;
            }
            "pv" => {
                for mv in &tokens[i + 1..] {
                    if mv.len() >= 4 {
                        pv_uci.push((*mv).to_string());
                    }
                }
                break;
            }
            _ => {
                i += 1;
            }
        }
    }

    let raw = raw_score?;
    if pv_uci.is_empty() {
        return None;
    }
    let score_cp_white = if side_is_white { raw } else { -raw };
    Some(UciPvLine {
        multipv,
        depth,
        score_cp_white,
        pv_uci,
    })
}

#[cfg(not(target_os = "android"))]
pub struct UciEngine {
    child: Child,
    stdin: ChildStdin,
    stdout_rx: Receiver<String>,
    name: String,
    last_skill: Option<u8>,
    last_multipv: Option<usize>,
}

#[cfg(target_os = "android")]
pub struct UciEngine {
    name: String,
}

#[cfg(not(target_os = "android"))]
fn find_stockfish_in_dir(dir: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    const CANDIDATES: &[&str] = &[
        "stockfish.exe",
        "stockfish-windows-x86-64-avx2.exe",
        "stockfish-windows-x86-64-sse41-popcnt.exe",
        "stockfish-windows-x86-64.exe",
    ];
    #[cfg(not(windows))]
    const CANDIDATES: &[&str] = &[
        "stockfish",
        "stockfish-ubuntu-x86-64-avx2",
        "stockfish-macos-m1-apple-silicon",
    ];

    for name in CANDIDATES {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    // Also match versioned Stockfish binaries dropped directly into the directory (e.g. stockfish_17_x64.exe)
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            if let Some(fname) = path.file_name().and_then(|s| s.to_str()) {
                let lower = fname.to_ascii_lowercase();
                #[cfg(windows)]
                let matches = lower.starts_with("stockfish") && lower.ends_with(".exe");
                #[cfg(not(windows))]
                let matches = lower.starts_with("stockfish")
                    && !lower.ends_with(".txt")
                    && !lower.ends_with(".md")
                    && !lower.ends_with(".zip")
                    && !lower.ends_with(".tar")
                    && !lower.ends_with(".gz");
                if matches {
                    return Some(path);
                }
            }
        }
    }
    None
}

impl UciEngine {
    /// Auto-detect Stockfish on desktop (`custom_path` if non-empty, else exe dir / CWD / PATH).
    /// Returns `None` on Android or if not found.
    pub fn discover_binary(custom_path: &str) -> Option<PathBuf> {
        #[cfg(target_os = "android")]
        {
            let _ = custom_path;
            None
        }

        #[cfg(not(target_os = "android"))]
        {
            let custom = custom_path.trim();
            if !custom.is_empty() {
                let p = PathBuf::from(custom);
                if p.is_file() {
                    return Some(p);
                }
            }

            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    if let Some(found) = find_stockfish_in_dir(dir) {
                        return Some(found);
                    }
                    let engines_dir = dir.join("engines");
                    if engines_dir.is_dir() {
                        if let Some(found) = find_stockfish_in_dir(&engines_dir) {
                            return Some(found);
                        }
                    }
                }
            }

            if let Ok(cwd) = std::env::current_dir() {
                if let Some(found) = find_stockfish_in_dir(&cwd) {
                    return Some(found);
                }
                let engines_dir = cwd.join("engines");
                if engines_dir.is_dir() {
                    if let Some(found) = find_stockfish_in_dir(&engines_dir) {
                        return Some(found);
                    }
                }
            }

            if let Some(path_var) = std::env::var_os("PATH") {
                for dir in std::env::split_paths(&path_var) {
                    if dir.is_dir() {
                        if let Some(found) = find_stockfish_in_dir(&dir) {
                            return Some(found);
                        }
                    }
                }
            }

            #[cfg(not(windows))]
            {
                for fallback in ["/usr/games", "/usr/local/bin", "/usr/bin", "/opt/homebrew/bin"] {
                    let dir = Path::new(fallback);
                    if dir.is_dir() {
                        if let Some(found) = find_stockfish_in_dir(dir) {
                            return Some(found);
                        }
                    }
                }
            }

            None
        }
    }

    /// Spawn a UCI engine binary and perform handshake (`uci` -> `uciok`, `isready` -> `readyok`).
    /// Returns `Err` on Android or on spawn/handshake failure.
    pub fn spawn(binary_path: &Path) -> Result<Self, String> {
        #[cfg(target_os = "android")]
        {
            let _ = binary_path;
            Err("External UCI engine is not supported on Android".to_string())
        }

        #[cfg(not(target_os = "android"))]
        {
            let mut cmd = Command::new(binary_path);
            cmd.stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());

            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
            }

            let mut child = cmd
                .spawn()
                .map_err(|e| format!("Failed to spawn UCI engine {}: {e}", binary_path.display()))?;

            let stdin = child
                .stdin
                .take()
                .ok_or_else(|| "Failed to attach stdin to UCI engine".to_string())?;
            let stdout = child
                .stdout
                .take()
                .ok_or_else(|| "Failed to attach stdout to UCI engine".to_string())?;

            let (tx, rx) = mpsc::channel();
            thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines() {
                    match line {
                        Ok(l) => {
                            if tx.send(l).is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
            });

            let mut engine = Self {
                child,
                stdin,
                stdout_rx: rx,
                name: binary_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Stockfish UCI")
                    .to_string(),
                last_skill: None,
                last_multipv: None,
            };

            engine.send_line("uci")?;
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut got_uciok = false;
            while Instant::now() < deadline {
                let rem = deadline.saturating_duration_since(Instant::now());
                match engine.stdout_rx.recv_timeout(rem) {
                    Ok(line) => {
                        let trimmed = line.trim();
                        if let Some(id_name) = trimmed.strip_prefix("id name ") {
                            let clean = id_name.trim();
                            if !clean.is_empty() {
                                engine.name = clean.to_string();
                            }
                        } else if trimmed == "uciok" {
                            got_uciok = true;
                            break;
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => {
                        return Err("UCI engine exited unexpectedly during handshake".to_string());
                    }
                }
            }
            if !got_uciok {
                return Err("UCI engine did not respond with uciok".to_string());
            }

            engine.wait_ready(Duration::from_secs(5))?;
            Ok(engine)
        }
    }

    pub fn engine_name(&self) -> &str {
        &self.name
    }

    /// Configure Skill Level (`0..=20`) and MultiPV (`1..=3`) and run a timed search on `fen`.
    pub fn search_fen(
        &mut self,
        fen: &str,
        side_is_white: bool,
        skill_level: u8,
        multipv: usize,
        movetime_ms: u64,
    ) -> Result<UciSearchResult, String> {
        #[cfg(target_os = "android")]
        {
            let _ = (fen, side_is_white, skill_level, multipv, movetime_ms);
            Err("External UCI engine is not supported on Android".to_string())
        }

        #[cfg(not(target_os = "android"))]
        {
            let skill = skill_level.min(20);
            let mpv = multipv.clamp(1, 3);
            let time_ms = movetime_ms.max(20);

            // Drain any stale unread lines before starting a fresh search
            while self.stdout_rx.try_recv().is_ok() {}

            let mut options_changed = false;
            if self.last_skill != Some(skill) {
                self.send_line(&format!("setoption name Skill Level value {skill}"))?;
                self.last_skill = Some(skill);
                options_changed = true;
            }
            if self.last_multipv != Some(mpv) {
                self.send_line(&format!("setoption name MultiPV value {mpv}"))?;
                self.last_multipv = Some(mpv);
                options_changed = true;
            }
            if options_changed {
                self.wait_ready(Duration::from_secs(3))?;
            }

            self.send_line(&format!("position fen {}", fen.trim()))?;
            self.send_line(&format!("go movetime {time_ms}"))?;

            let mut pvs: Vec<UciPvLine> = Vec::with_capacity(mpv);
            let mut best_move_uci: Option<String> = None;
            let deadline = Instant::now() + Duration::from_millis(time_ms.saturating_add(5_000));

            loop {
                let rem = deadline.saturating_duration_since(Instant::now());
                if rem.is_zero() {
                    let _ = self.send_line("stop");
                    // Give engine up to 1s to emit bestmove after stop
                    let stop_deadline = Instant::now() + Duration::from_secs(1);
                    while Instant::now() < stop_deadline {
                        let srem = stop_deadline.saturating_duration_since(Instant::now());
                        match self.stdout_rx.recv_timeout(srem) {
                            Ok(line) => {
                                if let Some(bm) = parse_bestmove_line(&line) {
                                    best_move_uci = bm;
                                    break;
                                }
                                if let Some(pv) = parse_uci_info_line(&line, side_is_white) {
                                    upsert_pv_line(&mut pvs, pv, mpv);
                                }
                            }
                            Err(_) => break,
                        }
                    }
                    break;
                }

                match self.stdout_rx.recv_timeout(rem) {
                    Ok(line) => {
                        if let Some(bm) = parse_bestmove_line(&line) {
                            best_move_uci = bm;
                            break;
                        }
                        if let Some(pv) = parse_uci_info_line(&line, side_is_white) {
                            upsert_pv_line(&mut pvs, pv, mpv);
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => {
                        return Err("UCI engine process terminated during search".to_string());
                    }
                }
            }

            pvs.sort_by_key(|p| p.multipv);
            if best_move_uci.is_none() {
                best_move_uci = pvs.first().and_then(|p| p.pv_uci.first().cloned());
            }
            let score_cp_white = pvs.first().map(|p| p.score_cp_white).unwrap_or(0);
            let depth = pvs.iter().map(|p| p.depth).max().unwrap_or(0);

            Ok(UciSearchResult {
                best_move_uci,
                score_cp_white,
                depth,
                pvs,
            })
        }
    }

    pub fn new_game(&mut self) {
        #[cfg(not(target_os = "android"))]
        {
            if self.send_line("ucinewgame").is_ok() {
                let _ = self.wait_ready(Duration::from_secs(3));
            }
        }
    }

    #[cfg(not(target_os = "android"))]
    fn send_line(&mut self, cmd: &str) -> Result<(), String> {
        writeln!(self.stdin, "{cmd}").map_err(|e| format!("Failed to write to UCI engine: {e}"))?;
        self.stdin
            .flush()
            .map_err(|e| format!("Failed to flush UCI engine stdin: {e}"))
    }

    #[cfg(not(target_os = "android"))]
    fn wait_ready(&mut self, timeout: Duration) -> Result<(), String> {
        self.send_line("isready")?;
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            let rem = deadline.saturating_duration_since(Instant::now());
            match self.stdout_rx.recv_timeout(rem) {
                Ok(line) => {
                    if line.trim() == "readyok" {
                        return Ok(());
                    }
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("UCI engine closed stdout before readyok".to_string());
                }
            }
        }
        Err("UCI engine timed out waiting for readyok".to_string())
    }
}

#[cfg(not(target_os = "android"))]
fn parse_bestmove_line(line: &str) -> Option<Option<String>> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix("bestmove ")?;
    let mv = rest.split_whitespace().next().unwrap_or("");
    if mv.is_empty() || mv == "(none)" || mv == "0000" {
        Some(None)
    } else {
        Some(Some(mv.to_string()))
    }
}

#[cfg(not(target_os = "android"))]
fn upsert_pv_line(pvs: &mut Vec<UciPvLine>, line: UciPvLine, max_mpv: usize) {
    if line.multipv > max_mpv {
        return;
    }
    if let Some(existing) = pvs.iter_mut().find(|p| p.multipv == line.multipv) {
        if line.depth >= existing.depth {
            *existing = line;
        }
    } else {
        pvs.push(line);
    }
}

#[cfg(not(target_os = "android"))]
impl Drop for UciEngine {
    fn drop(&mut self) {
        let _ = writeln!(self.stdin, "quit");
        let _ = self.stdin.flush();
        let deadline = Instant::now() + Duration::from_millis(300);
        while Instant::now() < deadline {
            match self.child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) => thread::sleep(Duration::from_millis(20)),
                Err(_) => break,
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_cp_white_and_black_to_move() {
        let line = "info depth 18 seldepth 24 multipv 1 score cp 42 nodes 123456 nps 500000 time 245 pv e2e4 e7e5 g1f3";
        let white_pv = parse_uci_info_line(line, true).expect("should parse white cp line");
        assert_eq!(white_pv.multipv, 1);
        assert_eq!(white_pv.depth, 18);
        assert_eq!(white_pv.score_cp_white, 42);
        assert_eq!(white_pv.pv_uci, vec!["e2e4", "e7e5", "g1f3"]);

        let black_pv = parse_uci_info_line(line, false).expect("should parse black cp line");
        assert_eq!(black_pv.score_cp_white, -42);
    }

    #[test]
    fn parse_mate_white_and_black_to_move() {
        let mate_for_stm = "info depth 22 multipv 2 score mate 3 pv d1h5 g7g6 h5e5";
        let w_mate = parse_uci_info_line(mate_for_stm, true).expect("white mate");
        assert_eq!(w_mate.multipv, 2);
        assert_eq!(w_mate.depth, 22);
        assert_eq!(w_mate.score_cp_white, 99_997);
        assert_eq!(w_mate.pv_uci, vec!["d1h5", "g7g6", "h5e5"]);

        let b_mate = parse_uci_info_line(mate_for_stm, false).expect("black mate");
        assert_eq!(b_mate.score_cp_white, -99_997);

        let getting_mated = "info depth 16 score mate -2 pv e1g1 d8h4";
        let w_mated = parse_uci_info_line(getting_mated, true).expect("white getting mated");
        assert_eq!(w_mated.score_cp_white, -99_998);

        let b_mated = parse_uci_info_line(getting_mated, false).expect("black getting mated");
        assert_eq!(b_mated.score_cp_white, 99_998);
    }

    #[test]
    fn ignore_non_pv_and_string_info_lines() {
        assert!(parse_uci_info_line("info string NNUE evaluation using nn-1234.nnue", true).is_none());
        assert!(parse_uci_info_line("info depth 12 currmove e2e4 currmovenumber 1", true).is_none());
        assert!(parse_uci_info_line("bestmove e2e4 ponder e7e5", true).is_none());
    }

    #[test]
    fn parse_multipv_and_bounds() {
        let line = "info depth 14 multipv 3 score cp -115 lowerbound nodes 9000 pv c7c5 g1f3";
        let pv = parse_uci_info_line(line, false).expect("should parse multipv 3");
        assert_eq!(pv.multipv, 3);
        assert_eq!(pv.depth, 14);
        assert_eq!(pv.score_cp_white, 115);
        assert_eq!(pv.pv_uci, vec!["c7c5", "g1f3"]);
    }
}
