use serde::Deserialize;
use std::io::{BufRead, BufReader};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum LichessEvent {
    TvFeatured {
        white: String,
        black: String,
        white_elo: i32,
        black_elo: i32,
        fen: String,
    },
    TvMove {
        fen: String,
        last_move: Option<String>,
    },
    DailyPuzzle {
        id: String,
        rating: i32,
        fen: String,
        solution_uci: Vec<String>,
        themes: String,
    },
    Profile {
        username: String,
        blitz_elo: i32,
        rapid_elo: i32,
    },
    Error(String),
}

pub struct LichessClient {
    tx: Sender<LichessEvent>,
    pub rx: Receiver<LichessEvent>,
    tv_stop: Arc<AtomicBool>,
    pub token: String,
    pub username: Option<String>,
}

impl LichessClient {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            tv_stop: Arc::new(AtomicBool::new(false)),
            token: String::new(),
            username: None,
        }
    }

    pub fn stop_tv(&self) {
        self.tv_stop.store(true, Ordering::Relaxed);
    }

    pub fn start_tv_stream(&mut self, channel: &str) {
        self.tv_stop.store(true, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        self.tv_stop = stop.clone();
        let tx = self.tx.clone();
        let ch = channel.to_string();

        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(8))
                .build();
            let url = if ch.is_empty() || ch == "top" {
                "https://lichess.org/api/tv/feed".to_string()
            } else {
                format!("https://lichess.org/api/tv/{ch}/feed")
            };
            let resp = match agent
                .get(&url)
                .set("Accept", "application/x-ndjson")
                .call()
            {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!("Lichess TV offline: {e}")));
                    return;
                }
            };
            let reader = BufReader::new(resp.into_reader());
            for line in reader.lines() {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(line) = line else { break };
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
                    let t = val.get("t").and_then(|v| v.as_str()).unwrap_or("");
                    if let Some(d) = val.get("d") {
                        if t == "featured" {
                            let fen = d
                                .get("fen")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            let mut white = "White GM".to_string();
                            let mut black = "Black GM".to_string();
                            let mut w_elo = 2600;
                            let mut b_elo = 2600;
                            if let Some(players) = d.get("players").and_then(|v| v.as_array()) {
                                for p in players {
                                    let col = p.get("color").and_then(|v| v.as_str()).unwrap_or("");
                                    let name = p
                                        .get("user")
                                        .and_then(|u| u.get("name"))
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("GM")
                                        .to_string();
                                    let rating =
                                        p.get("rating").and_then(|v| v.as_i64()).unwrap_or(2500)
                                            as i32;
                                    if col == "white" {
                                        white = name;
                                        w_elo = rating;
                                    } else if col == "black" {
                                        black = name;
                                        b_elo = rating;
                                    }
                                }
                            }
                            if !fen.is_empty() {
                                let _ = tx.send(LichessEvent::TvFeatured {
                                    white,
                                    black,
                                    white_elo: w_elo,
                                    black_elo: b_elo,
                                    fen,
                                });
                            }
                        } else if t == "fen" {
                            if let Some(fen) = d.get("fen").and_then(|v| v.as_str()) {
                                let lm = d
                                    .get("lm")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string());
                                let _ = tx.send(LichessEvent::TvMove {
                                    fen: fen.to_string(),
                                    last_move: lm,
                                });
                            }
                        }
                    }
                }
            }
        });
    }

    pub fn fetch_daily_puzzle(&self) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(8))
                .timeout_read(Duration::from_secs(10))
                .build();
            let resp = match agent.get("https://lichess.org/api/puzzle/daily").call() {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!(
                        "Daily puzzle unreachable: {e}"
                    )));
                    return;
                }
            };
            #[derive(Deserialize)]
            struct PuzzleWrap {
                game: PuzzleGame,
                puzzle: PuzzleBody,
            }
            #[derive(Deserialize)]
            struct PuzzleGame {
                pgn: String,
            }
            #[derive(Deserialize)]
            struct PuzzleBody {
                id: String,
                rating: i32,
                #[serde(rename = "initialPly")]
                initial_ply: usize,
                solution: Vec<String>,
                themes: Vec<String>,
            }
            match resp.into_json::<PuzzleWrap>() {
                Ok(pw) => {
                    // Replay PGN cleanly up to initialPly using our pure-Rust chess engine!
                    let mut board = crate::chess_core::Board::starting();
                    let tokens: Vec<&str> = pw
                        .game
                        .pgn
                        .split_whitespace()
                        .filter(|s| !s.ends_with('.') && !s.starts_with('{'))
                        .collect();
                    let limit = pw.puzzle.initial_ply.min(tokens.len());
                    for tok in tokens.iter().take(limit) {
                        if let Some(mv) = board.parse_san(tok) {
                            board.make_move(mv);
                        }
                    }
                    let _ = tx.send(LichessEvent::DailyPuzzle {
                        id: pw.puzzle.id,
                        rating: pw.puzzle.rating,
                        fen: board.to_fen(),
                        solution_uci: pw.puzzle.solution,
                        themes: pw.puzzle.themes.join(" · "),
                    });
                }
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!("Puzzle parse error: {e}")));
                }
            }
        });
    }

    pub fn verify_token(&mut self, token: String) {
        self.token = token.trim().to_string();
        if self.token.is_empty() {
            return;
        }
        let tok = self.token.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(8))
                .build();
            let resp = match agent
                .get("https://lichess.org/api/account")
                .set("Authorization", &format!("Bearer {tok}"))
                .call()
            {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!("Lichess auth failed: {e}")));
                    return;
                }
            };
            if let Ok(v) = resp.into_json::<serde_json::Value>() {
                let username = v
                    .get("username")
                    .and_then(|s| s.as_str())
                    .unwrap_or("Player")
                    .to_string();
                let blitz_elo = v
                    .pointer("/perfs/blitz/rating")
                    .and_then(|r| r.as_i64())
                    .unwrap_or(1500) as i32;
                let rapid_elo = v
                    .pointer("/perfs/rapid/rating")
                    .and_then(|r| r.as_i64())
                    .unwrap_or(1500) as i32;
                let _ = tx.send(LichessEvent::Profile {
                    username,
                    blitz_elo,
                    rapid_elo,
                });
            }
        });
    }
}
