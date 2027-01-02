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
pub struct BookMove {
    pub san: String,
    pub uci: String,
    pub white: u64,
    pub draws: u64,
    pub black: u64,
}

#[derive(Debug, Clone)]
pub struct OngoingGame {
    pub game_id: String,
    pub opponent: String,
    pub opponent_rating: i32,
    pub is_white: bool,
    pub is_my_turn: bool,
    pub speed: String,
    pub rated: bool,
}

#[derive(Debug, Clone)]
pub struct IncomingChallenge {
    pub id: String,
    pub challenger: String,
    pub rating: i32,
    pub rated: bool,
    pub time_control: String,
}

#[derive(Debug, Clone)]
pub struct OnlineChatMsg {
    pub username: String,
    pub text: String,
    pub room: String,
}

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
    OpeningBook {
        opening_name: Option<String>,
        moves: Vec<BookMove>,
    },
    ChallengeCreated {
        game_id: String,
        url: String,
    },
    Profile {
        id: String,
        username: String,
        blitz_elo: i32,
        rapid_elo: i32,
        classical_elo: i32,
    },
    // Lichess Board API Live Online Play Events!
    OngoingGames(Vec<OngoingGame>),
    SeekStatus(bool, String), // (active, message)
    IncomingChallenge(IncomingChallenge),
    ChallengeCanceled(String),
    OnlineGameStart {
        game_id: String,
    },
    OnlineGameFull {
        game_id: String,
        initial_fen: String,
        rated: bool,
        speed: String,
        white_id: String,
        white_name: String,
        white_rating: i32,
        black_id: String,
        black_name: String,
        black_rating: i32,
        clock_initial_ms: u64,
        clock_inc_ms: u64,
        moves: String,
        wtime_ms: u64,
        btime_ms: u64,
        status: String,
        winner: Option<String>,
        wdraw: bool,
        bdraw: bool,
    },
    OnlineGameState {
        game_id: String,
        moves: String,
        wtime_ms: u64,
        btime_ms: u64,
        status: String,
        winner: Option<String>,
        wdraw: bool,
        bdraw: bool,
    },
    OnlineChat {
        game_id: String,
        msg: OnlineChatMsg,
    },
    OnlineMoveRejected {
        uci: String,
        reason: String,
    },
    Notice(String),
    Error(String),
}

pub struct LichessClient {
    tx: Sender<LichessEvent>,
    pub rx: Receiver<LichessEvent>,
    tv_stop: Arc<AtomicBool>,
    event_stop: Arc<AtomicBool>,
    game_stop: Arc<AtomicBool>,
    seek_stop: Arc<AtomicBool>,
    pub token: String,
    pub user_id: Option<String>,
    pub username: Option<String>,
    pub rapid_elo: i32,
    pub blitz_elo: i32,
    pub classical_elo: i32,
}

fn parse_player_info(v: Option<&serde_json::Value>, fallback: &str) -> (String, String, i32) {
    let Some(p) = v else {
        return (String::new(), fallback.to_string(), 1500);
    };
    if let Some(ai_lvl) = p.get("aiLevel").and_then(|n| n.as_i64()) {
        return (
            format!("ai_{ai_lvl}"),
            format!("Stockfish Lvl {ai_lvl}"),
            800 + (ai_lvl as i32) * 260,
        );
    }
    let id = p
        .get("id")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_lowercase();
    let title = p.get("title").and_then(|s| s.as_str()).unwrap_or("");
    let raw_name = p
        .get("name")
        .and_then(|s| s.as_str())
        .unwrap_or(fallback);
    let name = if title.is_empty() {
        raw_name.to_string()
    } else {
        format!("{title} {raw_name}")
    };
    let rating = p.get("rating").and_then(|r| r.as_i64()).unwrap_or(1500) as i32;
    (id, name, rating)
}

impl LichessClient {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            tv_stop: Arc::new(AtomicBool::new(false)),
            event_stop: Arc::new(AtomicBool::new(false)),
            game_stop: Arc::new(AtomicBool::new(false)),
            seek_stop: Arc::new(AtomicBool::new(false)),
            token: String::new(),
            user_id: None,
            username: None,
            rapid_elo: 1500,
            blitz_elo: 1500,
            classical_elo: 1500,
        }
    }

    pub fn is_authenticated(&self) -> bool {
        !self.token.is_empty()
    }

    pub fn stop_tv(&self) {
        self.tv_stop.store(true, Ordering::Relaxed);
    }

    pub fn stop_game_stream(&self) {
        self.game_stop.store(true, Ordering::Relaxed);
    }

    pub fn cancel_seek(&self) {
        self.seek_stop.store(true, Ordering::Relaxed);
        let _ = self
            .tx
            .send(LichessEvent::SeekStatus(false, "Seek cancelled".to_string()));
    }

    pub fn sign_out(&mut self) {
        self.event_stop.store(true, Ordering::Relaxed);
        self.game_stop.store(true, Ordering::Relaxed);
        self.seek_stop.store(true, Ordering::Relaxed);
        self.token.clear();
        self.user_id = None;
        self.username = None;
        self.rapid_elo = 0;
        self.blitz_elo = 0;
        self.classical_elo = 0;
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
                    let mut board = crate::chess_core::Board::starting();
                    // Strip { ... } PGN comments properly before tokenizing moves
                    let mut cleaned = String::with_capacity(pw.game.pgn.len());
                    let mut in_brace = 0u32;
                    for ch in pw.game.pgn.chars() {
                        match ch {
                            '{' => in_brace += 1,
                            '}' => in_brace = in_brace.saturating_sub(1),
                            _ if in_brace == 0 => cleaned.push(ch),
                            _ => {}
                        }
                    }
                    let tokens: Vec<&str> = cleaned
                        .split_whitespace()
                        .filter(|s| !s.ends_with('.') && !s.starts_with('$'))
                        .collect();
                    // Lichess `initialPly` is 0-indexed ply of opponent's triggering move,
                    // so replay `initial_ply + 1` plies to reach the solver's turn!
                    let limit = (pw.puzzle.initial_ply + 1).min(tokens.len());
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
            let _ = self
                .tx
                .send(LichessEvent::Error("Paste a Lichess API token first!".into()));
            return;
        }
        let tok = self.token.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(8))
                .timeout_read(Duration::from_secs(10))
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
                let id = v
                    .get("id")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_lowercase();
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
                let classical_elo = v
                    .pointer("/perfs/classical/rating")
                    .and_then(|r| r.as_i64())
                    .unwrap_or(1500) as i32;
                let _ = tx.send(LichessEvent::Profile {
                    id,
                    username,
                    blitz_elo,
                    rapid_elo,
                    classical_elo,
                });
            }
        });
    }

    /// Persistent Lichess Board API Event Stream (`GET /api/stream/event`) — receives live `gameStart` & incoming challenges!
    pub fn start_event_stream(&mut self) {
        if self.token.is_empty() {
            return;
        }
        self.event_stop.store(true, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        self.event_stop = stop.clone();
        let tok = self.token.clone();
        let tx = self.tx.clone();

        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(10))
                .build();
            let resp = match agent
                .get("https://lichess.org/api/stream/event")
                .set("Authorization", &format!("Bearer {tok}"))
                .set("Accept", "application/x-ndjson")
                .call()
            {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!(
                        "Lichess event stream failed (check board:play scope): {e}"
                    )));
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
                    let ev_type = val.get("type").and_then(|s| s.as_str()).unwrap_or("");
                    match ev_type {
                        "gameStart" => {
                            let gid = val
                                .pointer("/game/gameId")
                                .or_else(|| val.pointer("/game/id"))
                                .and_then(|s| s.as_str())
                                .unwrap_or("")
                                .to_string();
                            if !gid.is_empty() {
                                let _ = tx.send(LichessEvent::OnlineGameStart { game_id: gid });
                            }
                        }
                        "challenge" => {
                            if let Some(ch) = val.get("challenge") {
                                let id = ch.get("id").and_then(|s| s.as_str()).unwrap_or("").to_string();
                                let challenger = ch
                                    .pointer("/challenger/name")
                                    .and_then(|s| s.as_str())
                                    .unwrap_or("Opponent")
                                    .to_string();
                                let rating = ch
                                    .pointer("/challenger/rating")
                                    .and_then(|n| n.as_i64())
                                    .unwrap_or(1500) as i32;
                                let rated = ch.get("rated").and_then(|b| b.as_bool()).unwrap_or(false);
                                let tc = ch
                                    .pointer("/timeControl/show")
                                    .and_then(|s| s.as_str())
                                    .unwrap_or("Rapid")
                                    .to_string();
                                if !id.is_empty() {
                                    let _ = tx.send(LichessEvent::IncomingChallenge(IncomingChallenge {
                                        id,
                                        challenger,
                                        rating,
                                        rated,
                                        time_control: tc,
                                    }));
                                }
                            }
                        }
                        "challengeCanceled" | "challengeDeclined" => {
                            let id = val
                                .pointer("/challenge/id")
                                .and_then(|s| s.as_str())
                                .unwrap_or("")
                                .to_string();
                            if !id.is_empty() {
                                let _ = tx.send(LichessEvent::ChallengeCanceled(id));
                            }
                        }
                        _ => {}
                    }
                }
            }
        });
    }

    /// Fetch user's currently active Lichess games (`GET /api/account/playing`)!
    pub fn fetch_ongoing_games(&self) {
        if self.token.is_empty() {
            return;
        }
        let tok = self.token.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(8))
                .timeout_read(Duration::from_secs(10))
                .build();
            let resp = match agent
                .get("https://lichess.org/api/account/playing")
                .set("Authorization", &format!("Bearer {tok}"))
                .call()
            {
                Ok(r) => r,
                Err(_) => return,
            };
            if let Ok(v) = resp.into_json::<serde_json::Value>() {
                let mut games = Vec::new();
                if let Some(arr) = v.get("nowPlaying").and_then(|a| a.as_array()) {
                    for g in arr {
                        let game_id = g
                            .get("gameId")
                            .or_else(|| g.get("fullId"))
                            .and_then(|s| s.as_str())
                            .unwrap_or("")
                            .chars()
                            .take(8)
                            .collect::<String>();
                        if game_id.is_empty() {
                            continue;
                        }
                        let opponent = g
                            .pointer("/opponent/username")
                            .and_then(|s| s.as_str())
                            .unwrap_or("Opponent")
                            .to_string();
                        let opponent_rating = g
                            .pointer("/opponent/rating")
                            .and_then(|n| n.as_i64())
                            .unwrap_or(1500) as i32;
                        let is_white = g.get("color").and_then(|s| s.as_str()).unwrap_or("white") == "white";
                        let is_my_turn = g.get("isMyTurn").and_then(|b| b.as_bool()).unwrap_or(false);
                        let speed = g
                            .get("speed")
                            .and_then(|s| s.as_str())
                            .unwrap_or("rapid")
                            .to_string();
                        let rated = g.get("rated").and_then(|b| b.as_bool()).unwrap_or(false);
                        games.push(OngoingGame {
                            game_id,
                            opponent,
                            opponent_rating,
                            is_white,
                            is_my_turn,
                            speed,
                            rated,
                        });
                    }
                }
                let _ = tx.send(LichessEvent::OngoingGames(games));
            }
        });
    }

    /// Create a Live Online Matchmaking Seek (`POST /api/board/seek`) — Rapid (10+0, 10+5, 15+10) or Classical (30+0)!
    pub fn start_seek(&mut self, minutes: u32, increment: u32, rated: bool, color: &str) {
        if self.token.is_empty() {
            let _ = self.tx.send(LichessEvent::Error(
                "Link your Lichess API token (with board:play scope) first!".into(),
            ));
            return;
        }
        self.seek_stop.store(true, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        self.seek_stop = stop.clone();
        let tok = self.token.clone();
        let col = color.to_string();
        let tx = self.tx.clone();
        let min_s = minutes.max(8).to_string(); // Lichess Board API requires >= 8 min (Rapid/Classical)
        let inc_s = increment.to_string();
        let rated_s = if rated { "true" } else { "false" }.to_string();
        let label = format!(
            "Seeking {min_s}+{inc_s} {} match...",
            if rated { "Rated" } else { "Casual" }
        );
        let _ = tx.send(LichessEvent::SeekStatus(true, label));

        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(10))
                .build();
            let resp = agent
                .post("https://lichess.org/api/board/seek")
                .set("Authorization", &format!("Bearer {tok}"))
                .send_form(&[
                    ("rated", rated_s.as_str()),
                    ("time", min_s.as_str()),
                    ("increment", inc_s.as_str()),
                    ("variant", "standard"),
                    ("color", col.as_str()),
                ]);
            match resp {
                Ok(r) => {
                    // Hold the seek connection open until matched or cancelled!
                    let reader = BufReader::new(r.into_reader());
                    for line in reader.lines() {
                        if stop.load(Ordering::Relaxed) {
                            break;
                        }
                        if line.is_err() {
                            break;
                        }
                    }
                    if !stop.load(Ordering::Relaxed) {
                        let _ = tx.send(LichessEvent::SeekStatus(
                            false,
                            "Match found or seek ended!".to_string(),
                        ));
                    }
                }
                Err(e) => {
                    let _ = tx.send(LichessEvent::SeekStatus(false, String::new()));
                    let _ = tx.send(LichessEvent::Error(format!(
                        "Lichess seek failed (needs board:play scope & Rapid/Classical): {e}"
                    )));
                }
            }
        });
    }

    /// Stream an Active Online Game (`GET /api/board/game/stream/{gameId}`) — live moves, clocks, draws & chat!
    pub fn start_game_stream(&mut self, game_id: &str) {
        if self.token.is_empty() || game_id.is_empty() {
            return;
        }
        self.game_stop.store(true, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        self.game_stop = stop.clone();
        let tok = self.token.clone();
        let gid = game_id.to_string();
        let tx = self.tx.clone();

        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(10))
                .build();
            let url = format!("https://lichess.org/api/board/game/stream/{gid}");
            let resp = match agent
                .get(&url)
                .set("Authorization", &format!("Bearer {tok}"))
                .set("Accept", "application/x-ndjson")
                .call()
            {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!(
                        "Failed to open game stream {gid}: {e}"
                    )));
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
                let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
                    continue;
                };
                let t = val.get("type").and_then(|s| s.as_str()).unwrap_or("");
                match t {
                    "gameFull" => {
                        let initial_fen = val
                            .get("initialFen")
                            .and_then(|s| s.as_str())
                            .unwrap_or("startpos")
                            .to_string();
                        let rated = val.get("rated").and_then(|b| b.as_bool()).unwrap_or(false);
                        let speed = val
                            .get("speed")
                            .and_then(|s| s.as_str())
                            .unwrap_or("rapid")
                            .to_string();
                        let (white_id, white_name, white_rating) =
                            parse_player_info(val.get("white"), "White");
                        let (black_id, black_name, black_rating) =
                            parse_player_info(val.get("black"), "Black");
                        let clock_initial_ms = val
                            .pointer("/clock/initial")
                            .and_then(|n| n.as_u64())
                            .unwrap_or(600_000);
                        let clock_inc_ms = val
                            .pointer("/clock/increment")
                            .and_then(|n| n.as_u64())
                            .unwrap_or(0);
                        let st = val.get("state");
                        let moves = st
                            .and_then(|s| s.get("moves"))
                            .and_then(|s| s.as_str())
                            .unwrap_or("")
                            .to_string();
                        let wtime_ms = st
                            .and_then(|s| s.get("wtime"))
                            .and_then(|n| n.as_u64())
                            .unwrap_or(clock_initial_ms);
                        let btime_ms = st
                            .and_then(|s| s.get("btime"))
                            .and_then(|n| n.as_u64())
                            .unwrap_or(clock_initial_ms);
                        let status = st
                            .and_then(|s| s.get("status"))
                            .and_then(|s| s.as_str())
                            .unwrap_or("started")
                            .to_string();
                        let winner = st
                            .and_then(|s| s.get("winner"))
                            .and_then(|s| s.as_str())
                            .map(|s| s.to_string());
                        let wdraw = st
                            .and_then(|s| s.get("wdraw"))
                            .and_then(|b| b.as_bool())
                            .unwrap_or(false);
                        let bdraw = st
                            .and_then(|s| s.get("bdraw"))
                            .and_then(|b| b.as_bool())
                            .unwrap_or(false);
                        let _ = tx.send(LichessEvent::OnlineGameFull {
                            game_id: gid.clone(),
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
                        });
                    }
                    "gameState" => {
                        let moves = val
                            .get("moves")
                            .and_then(|s| s.as_str())
                            .unwrap_or("")
                            .to_string();
                        let wtime_ms = val.get("wtime").and_then(|n| n.as_u64()).unwrap_or(0);
                        let btime_ms = val.get("btime").and_then(|n| n.as_u64()).unwrap_or(0);
                        let status = val
                            .get("status")
                            .and_then(|s| s.as_str())
                            .unwrap_or("started")
                            .to_string();
                        let winner = val
                            .get("winner")
                            .and_then(|s| s.as_str())
                            .map(|s| s.to_string());
                        let wdraw = val.get("wdraw").and_then(|b| b.as_bool()).unwrap_or(false);
                        let bdraw = val.get("bdraw").and_then(|b| b.as_bool()).unwrap_or(false);
                        let _ = tx.send(LichessEvent::OnlineGameState {
                            game_id: gid.clone(),
                            moves,
                            wtime_ms,
                            btime_ms,
                            status,
                            winner,
                            wdraw,
                            bdraw,
                        });
                    }
                    "chatLine" => {
                        let room = val
                            .get("room")
                            .and_then(|s| s.as_str())
                            .unwrap_or("player")
                            .to_string();
                        let username = val
                            .get("username")
                            .and_then(|s| s.as_str())
                            .unwrap_or("Player")
                            .to_string();
                        let text = val
                            .get("text")
                            .and_then(|s| s.as_str())
                            .unwrap_or("")
                            .to_string();
                        if !text.is_empty() {
                            let _ = tx.send(LichessEvent::OnlineChat {
                                game_id: gid.clone(),
                                msg: OnlineChatMsg {
                                    username,
                                    text,
                                    room,
                                },
                            });
                        }
                    }
                    _ => {}
                }
            }
        });
    }

    /// Submit a UCI move to Lichess (`POST /api/board/game/{gameId}/move/{uci}`)!
    pub fn send_move(&self, game_id: &str, uci: &str) {
        if self.token.is_empty() || game_id.is_empty() {
            return;
        }
        let tok = self.token.clone();
        let gid = game_id.to_string();
        let mv_uci = uci.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(8))
                .timeout_read(Duration::from_secs(8))
                .build();
            let url = format!("https://lichess.org/api/board/game/{gid}/move/{mv_uci}");
            if let Err(e) = agent
                .post(&url)
                .set("Authorization", &format!("Bearer {tok}"))
                .call()
            {
                let _ = tx.send(LichessEvent::OnlineMoveRejected {
                    uci: mv_uci,
                    reason: format!("{e}"),
                });
            }
        });
    }

    pub fn resign_game(&self, game_id: &str) {
        self.post_simple_action(game_id, "resign", "Resigned online game");
    }

    pub fn abort_game(&self, game_id: &str) {
        self.post_simple_action(game_id, "abort", "Aborted online game");
    }

    pub fn handle_draw(&self, game_id: &str, accept: bool) {
        let suffix = if accept { "draw/yes" } else { "draw/no" };
        let msg = if accept {
            "Sent / accepted draw offer"
        } else {
            "Declined draw offer"
        };
        self.post_simple_action(game_id, suffix, msg);
    }

    fn post_simple_action(&self, game_id: &str, suffix: &str, ok_msg: &str) {
        if self.token.is_empty() || game_id.is_empty() {
            return;
        }
        let tok = self.token.clone();
        let url = format!("https://lichess.org/api/board/game/{game_id}/{suffix}");
        let msg = ok_msg.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(8))
                .build();
            match agent
                .post(&url)
                .set("Authorization", &format!("Bearer {tok}"))
                .call()
            {
                Ok(_) => {
                    let _ = tx.send(LichessEvent::Notice(msg));
                }
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!("Action failed: {e}")));
                }
            }
        });
    }

    pub fn send_chat(&self, game_id: &str, text: &str) {
        if self.token.is_empty() || game_id.is_empty() || text.trim().is_empty() {
            return;
        }
        let tok = self.token.clone();
        let url = format!("https://lichess.org/api/board/game/{game_id}/chat");
        let body = text.trim().to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(8))
                .build();
            if let Err(e) = agent
                .post(&url)
                .set("Authorization", &format!("Bearer {tok}"))
                .send_form(&[("room", "player"), ("text", body.as_str())])
            {
                let _ = tx.send(LichessEvent::Error(format!("Chat failed: {e}")));
            }
        });
    }

    pub fn accept_challenge(&self, challenge_id: &str) {
        if self.token.is_empty() || challenge_id.is_empty() {
            return;
        }
        let tok = self.token.clone();
        let url = format!("https://lichess.org/api/challenge/{challenge_id}/accept");
        let tx = self.tx.clone();
        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(8))
                .build();
            if let Err(e) = agent
                .post(&url)
                .set("Authorization", &format!("Bearer {tok}"))
                .call()
            {
                let _ = tx.send(LichessEvent::Error(format!("Accept challenge failed: {e}")));
            }
        });
    }

    pub fn decline_challenge(&self, challenge_id: &str) {
        if self.token.is_empty() || challenge_id.is_empty() {
            return;
        }
        let tok = self.token.clone();
        let cid = challenge_id.to_string();
        let url = format!("https://lichess.org/api/challenge/{cid}/decline");
        let tx = self.tx.clone();
        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(8))
                .build();
            let _ = agent
                .post(&url)
                .set("Authorization", &format!("Bearer {tok}"))
                .call();
            let _ = tx.send(LichessEvent::ChallengeCanceled(cid));
        });
    }

    pub fn challenge_user(&self, opponent: &str, minutes: u32, increment: u32, rated: bool, color: &str) {
        if self.token.is_empty() {
            let _ = self.tx.send(LichessEvent::Error("Link your Lichess API token first!".into()));
            return;
        }
        let opp = opponent.trim().to_string();
        if opp.is_empty() {
            let _ = self.tx.send(LichessEvent::Error("Enter a Lichess username to challenge!".into()));
            return;
        }
        let tok = self.token.clone();
        let limit_s = (minutes.max(1) * 60).to_string();
        let inc_s = increment.to_string();
        let rated_s = if rated { "true" } else { "false" }.to_string();
        let col = color.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(8))
                .build();
            let url = format!("https://lichess.org/api/challenge/{opp}");
            match agent
                .post(&url)
                .set("Authorization", &format!("Bearer {tok}"))
                .send_form(&[
                    ("rated", rated_s.as_str()),
                    ("clock.limit", limit_s.as_str()),
                    ("clock.increment", inc_s.as_str()),
                    ("color", col.as_str()),
                    ("variant", "standard"),
                ]) {
                Ok(_) => {
                    let _ = tx.send(LichessEvent::Notice(format!(
                        "Challenge sent to {opp}! Waiting for acceptance..."
                    )));
                }
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!(
                        "Challenge to {opp} failed: {e}"
                    )));
                }
            }
        });
    }

    pub fn fetch_opening_book(&self, fen: String, masters: bool) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(6))
                .timeout_read(Duration::from_secs(8))
                .build();
            let base = if masters {
                "https://explorer.lichess.ovh/masters"
            } else {
                "https://explorer.lichess.ovh/lichess"
            };
            let encoded = fen.replace(' ', "%20");
            let url = format!("{base}?fen={encoded}&moves=8");
            let resp = match agent.get(&url).call() {
                Ok(r) => r,
                Err(_) => return,
            };
            if let Ok(v) = resp.into_json::<serde_json::Value>() {
                let opening_name = v
                    .pointer("/opening/name")
                    .and_then(|s| s.as_str())
                    .map(|s| s.to_string());
                let mut moves = Vec::new();
                if let Some(arr) = v.get("moves").and_then(|m| m.as_array()) {
                    for item in arr {
                        let san = item.get("san").and_then(|s| s.as_str()).unwrap_or("").to_string();
                        let uci = item.get("uci").and_then(|s| s.as_str()).unwrap_or("").to_string();
                        let white = item.get("white").and_then(|n| n.as_u64()).unwrap_or(0);
                        let draws = item.get("draws").and_then(|n| n.as_u64()).unwrap_or(0);
                        let black = item.get("black").and_then(|n| n.as_u64()).unwrap_or(0);
                        if !san.is_empty() && !uci.is_empty() {
                            moves.push(BookMove { san, uci, white, draws, black });
                        }
                    }
                }
                let _ = tx.send(LichessEvent::OpeningBook { opening_name, moves });
            }
        });
    }

    pub fn challenge_ai(&self, level: u8, color: &str, minutes: u32, increment: u32) {
        if self.token.is_empty() {
            let _ = self.tx.send(LichessEvent::Error("Link your Lichess API token first!".into()));
            return;
        }
        let tok = self.token.clone();
        let col = color.to_string();
        let lim = (minutes.max(1) * 60).to_string();
        let inc = increment.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(8))
                .build();
            let resp = agent
                .post("https://lichess.org/api/challenge/ai")
                .set("Authorization", &format!("Bearer {tok}"))
                .send_form(&[
                    ("level", &level.clamp(1, 8).to_string()),
                    ("color", &col),
                    ("clock.limit", lim.as_str()),
                    ("clock.increment", inc.as_str()),
                ]);
            match resp {
                Ok(r) => {
                    if let Ok(v) = r.into_json::<serde_json::Value>() {
                        let id = v.get("id").and_then(|s| s.as_str()).unwrap_or("").to_string();
                        let url = format!("https://lichess.org/{id}");
                        let _ = tx.send(LichessEvent::ChallengeCreated { game_id: id, url });
                    }
                }
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!("Lichess AI challenge failed: {e}")));
                }
            }
        });
    }
}
