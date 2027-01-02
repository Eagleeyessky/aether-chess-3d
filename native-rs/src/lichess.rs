use serde::Deserialize;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, ErrorKind};
#[cfg(not(target_os = "android"))]
use std::io::{Read, Write};
#[cfg(not(target_os = "android"))]
use std::net::TcpListener;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc,
};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const OAUTH_CLIENT_ID: &str = "chivalrychess-native";
const OAUTH_SCOPE: &str = "board:play challenge:write follow:read";
const ANDROID_REDIRECT_URI: &str = "chivalrychess://oauth";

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
pub struct BroadcastTourney {
    pub id: String,
    pub name: String,
    pub round_id: String,
    pub round_name: String,
    pub ongoing: bool,
}

#[derive(Debug, Clone)]
pub struct BroadcastGame {
    pub white: String,
    pub black: String,
    pub white_elo: String,
    pub black_elo: String,
    pub result: String,
    pub pgn: String,
}

#[derive(Debug, Clone)]
pub struct FollowedPlayer {
    pub username: String,
    pub title: String,
    pub online: bool,
    pub playing_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LichessArchivedGame {
    pub id: String,
    pub white: String,
    pub black: String,
    pub result: String,
    pub speed: String,
    pub opening: String,
    pub pgn: String,
    pub created_at: u64,
}

#[derive(Debug, Clone)]
pub enum LichessEvent {
    TvFeatured {
        white: String,
        black: String,
        white_title: String,
        black_title: String,
        white_elo: i32,
        black_elo: i32,
        fen: String,
        wc: Option<u32>,
        bc: Option<u32>,
    },
    TvMove {
        fen: String,
        last_move: Option<String>,
        wc: Option<u32>,
        bc: Option<u32>,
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
        token: String,
        id: String,
        username: String,
        blitz_elo: i32,
        rapid_elo: i32,
        classical_elo: i32,
        bullet_elo: i32,
    },
    OAuthToken(String),
    StreamStatus(String),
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
        wtime_ms: Option<u64>,
        btime_ms: Option<u64>,
        status: String,
        winner: Option<String>,
        wdraw: bool,
        bdraw: bool,
        wtakeback: bool,
        btakeback: bool,
    },
    OnlineGameState {
        game_id: String,
        moves: String,
        wtime_ms: Option<u64>,
        btime_ms: Option<u64>,
        status: String,
        winner: Option<String>,
        wdraw: bool,
        bdraw: bool,
        wtakeback: bool,
        btakeback: bool,
    },
    OpponentGone {
        gone: bool,
        claim_win_in_secs: Option<u32>,
    },
    OnlineChat {
        game_id: String,
        msg: OnlineChatMsg,
    },
    OnlineMoveRejected {
        uci: String,
        reason: String,
    },
    // GM Broadcasts, Cloud Eval, Friends & User Archive
    BroadcastList(Vec<BroadcastTourney>),
    BroadcastGames {
        round_name: String,
        games: Vec<BroadcastGame>,
    },
    CloudEval {
        fen: String,
        depth: u8,
        knodes: u64,
        pvs: Vec<(i32, String)>,
    },
    UserArchive(Vec<LichessArchivedGame>),
    FollowingList(Vec<FollowedPlayer>),
    Notice(String),
    Error(String),
}

pub struct LichessClient {
    tx: Sender<LichessEvent>,
    pub rx: Receiver<LichessEvent>,
    agent: ureq::Agent,
    stream_agent: ureq::Agent,
    tv_stop: Arc<AtomicBool>,
    event_stop: Arc<AtomicBool>,
    game_stop: Arc<AtomicBool>,
    seek_stop: Arc<AtomicBool>,
    seek_gen: Arc<AtomicU64>,
    oauth_verifier: Option<String>,
    pub token: String,
    pub user_id: Option<String>,
    pub username: Option<String>,
    pub rapid_elo: i32,
    pub blitz_elo: i32,
    pub classical_elo: i32,
    pub bullet_elo: i32,
}

// ============================================================================
// PURE-RUST SHA-256 + BASE64URL + PKCE S256 + URL ENCODING (ZERO EXTRA CRATES)
// ============================================================================

fn sha256(data: &[u8]) -> [u8; 32] {
    const H_INIT: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let bit_len = (data.len() as u64) * 8;
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut h = H_INIT;
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn base64url_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity((input.len() * 4 + 2) / 3);
    let mut i = 0;
    while i + 3 <= input.len() {
        let n = ((input[i] as u32) << 16) | ((input[i + 1] as u32) << 8) | (input[i + 2] as u32);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
        out.push(TABLE[(n & 63) as usize] as char);
        i += 3;
    }
    match input.len() - i {
        2 => {
            let n = ((input[i] as u32) << 16) | ((input[i + 1] as u32) << 8);
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        }
        1 => {
            let n = (input[i] as u32) << 16;
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
        }
        _ => {}
    }
    out
}

fn generate_pkce_pair() -> (String, String) {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let mut seed = Vec::with_capacity(96);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    seed.extend_from_slice(&nanos.to_le_bytes());
    seed.extend_from_slice(&COUNTER.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    seed.extend_from_slice(&std::process::id().to_le_bytes());
    let inst_ref = Instant::now();
    for round in 0u64..6 {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(round);
        h.write_u128(inst_ref.elapsed().as_nanos());
        seed.extend_from_slice(&h.finish().to_le_bytes());
    }
    let entropy = sha256(&seed);
    let verifier = base64url_encode(&entropy);
    let challenge = base64url_encode(&sha256(verifier.as_bytes()));
    (verifier, challenge)
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push('%');
                let hi = (b >> 4) & 0x0f;
                let lo = b & 0x0f;
                out.push(char::from(if hi < 10 { b'0' + hi } else { b'A' + hi - 10 }));
                out.push(char::from(if lo < 10 { b'0' + lo } else { b'A' + lo - 10 }));
            }
        }
    }
    out
}

fn url_decode_param(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = |c: u8| -> Option<u8> {
                match c {
                    b'0'..=b'9' => Some(c - b'0'),
                    b'a'..=b'f' => Some(c - b'a' + 10),
                    b'A'..=b'F' => Some(c - b'A' + 10),
                    _ => None,
                }
            };
            if let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn extract_query_param(url_or_path: &str, key: &str) -> Option<String> {
    let query = url_or_path.split_once('?')?.1;
    let query = query.split('#').next().unwrap_or(query);
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(url_decode_param(v));
            }
        }
    }
    None
}

fn exchange_oauth_code(
    agent: ureq::Agent,
    tx: Sender<LichessEvent>,
    code: String,
    verifier: String,
    redirect_uri: String,
) {
    let resp = agent
        .post("https://lichess.org/api/token")
        .send_form(&[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("code_verifier", verifier.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("client_id", OAUTH_CLIENT_ID),
        ]);
    match resp {
        Ok(r) => match r.into_json::<serde_json::Value>() {
            Ok(v) => {
                if let Some(tok) = v.get("access_token").and_then(|s| s.as_str()) {
                    if !tok.is_empty() {
                        let _ = tx.send(LichessEvent::OAuthToken(tok.to_string()));
                        return;
                    }
                }
                let err_msg = v
                    .get("error_description")
                    .or_else(|| v.get("error"))
                    .and_then(|s| s.as_str())
                    .unwrap_or("Missing access_token in OAuth response");
                let _ = tx.send(LichessEvent::Error(format!("Lichess OAuth failed: {err_msg}")));
            }
            Err(e) => {
                let _ = tx.send(LichessEvent::Error(format!(
                    "Lichess OAuth response parse error: {e}"
                )));
            }
        },
        Err(e) => {
            let _ = tx.send(LichessEvent::Error(format!(
                "Lichess OAuth token exchange failed: {e}"
            )));
        }
    }
}

fn sleep_interruptible(secs: u64, stop: &AtomicBool) -> bool {
    let ticks = secs.saturating_mul(5);
    for _ in 0..ticks {
        if stop.load(Ordering::Relaxed) {
            return false;
        }
        thread::sleep(Duration::from_millis(200));
    }
    !stop.load(Ordering::Relaxed)
}

fn is_non_retryable_http(err: &ureq::Error) -> bool {
    matches!(err, ureq::Error::Status(401 | 403 | 404, _))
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

fn parse_broadcast_tourney(val: &serde_json::Value) -> Option<BroadcastTourney> {
    let tour = val.get("tour")?;
    let id = tour.get("id").and_then(|s| s.as_str())?.to_string();
    let name = tour
        .get("name")
        .and_then(|s| s.as_str())
        .unwrap_or("GM Broadcast")
        .to_string();
    let rounds = val.get("rounds").and_then(|r| r.as_array())?;
    let chosen = rounds
        .iter()
        .rev()
        .find(|r| r.get("ongoing").and_then(|b| b.as_bool()).unwrap_or(false))
        .or_else(|| rounds.last())?;
    let round_id = chosen.get("id").and_then(|s| s.as_str())?.to_string();
    let round_name = chosen
        .get("name")
        .and_then(|s| s.as_str())
        .unwrap_or("Round")
        .to_string();
    let ongoing = chosen
        .get("ongoing")
        .and_then(|b| b.as_bool())
        .unwrap_or(false);
    Some(BroadcastTourney {
        id,
        name,
        round_id,
        round_name,
        ongoing,
    })
}

fn extract_pgn_tag(pgn: &str, tag: &str) -> Option<String> {
    let prefix = format!("[{tag} \"");
    for line in pgn.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(&prefix) {
            if let Some(end) = rest.rfind("\"]") {
                return Some(rest[..end].to_string());
            }
        }
    }
    None
}

fn split_multi_game_pgn(raw: &str) -> Vec<BroadcastGame> {
    let mut chunks: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut seen_moves = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        let is_header = trimmed.starts_with('[') && trimmed.ends_with(']');
        if is_header && (seen_moves || (trimmed.starts_with("[Event ") && !current.trim().is_empty())) {
            let finished = current.trim().to_string();
            if !finished.is_empty() {
                chunks.push(finished);
            }
            current.clear();
            seen_moves = false;
        }
        if !trimmed.is_empty() && !is_header {
            seen_moves = true;
        }
        current.push_str(line);
        current.push('\n');
    }
    let tail = current.trim().to_string();
    if !tail.is_empty() {
        chunks.push(tail);
    }

    let mut games = Vec::new();
    for pgn in chunks {
        let white = extract_pgn_tag(&pgn, "White").unwrap_or_default();
        let black = extract_pgn_tag(&pgn, "Black").unwrap_or_default();
        if white.is_empty() && black.is_empty() {
            continue;
        }
        let white_elo = extract_pgn_tag(&pgn, "WhiteElo").unwrap_or_default();
        let black_elo = extract_pgn_tag(&pgn, "BlackElo").unwrap_or_default();
        let result = extract_pgn_tag(&pgn, "Result").unwrap_or_else(|| "*".to_string());
        games.push(BroadcastGame {
            white: if white.is_empty() { "White".to_string() } else { white },
            black: if black.is_empty() { "Black".to_string() } else { black },
            white_elo,
            black_elo,
            result,
            pgn,
        });
    }
    games
}

fn extract_playing_game_id(val: &serde_json::Value) -> Option<String> {
    if let Some(pid) = val.get("playingId").and_then(|s| s.as_str()) {
        let id: String = pid.chars().take(8).collect();
        if !id.is_empty() {
            return Some(id);
        }
    }
    if let Some(url) = val.get("playing").and_then(|s| s.as_str()) {
        // Format: "https://lichess.org/AbCdEfGh/white" or game ID directly
        let stripped = url
            .strip_prefix("https://lichess.org/")
            .or_else(|| url.strip_prefix("http://lichess.org/"))
            .unwrap_or(url);
        let seg = stripped.split('/').next().unwrap_or("");
        let id: String = seg.chars().take(8).collect();
        if !id.is_empty() {
            return Some(id);
        }
    }
    None
}

impl LichessClient {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(8))
            .timeout_read(Duration::from_secs(12))
            .build();
        let stream_agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout_read(Duration::from_secs(25))
            .build();
        Self {
            tx,
            rx,
            agent,
            stream_agent,
            tv_stop: Arc::new(AtomicBool::new(false)),
            event_stop: Arc::new(AtomicBool::new(false)),
            game_stop: Arc::new(AtomicBool::new(false)),
            seek_stop: Arc::new(AtomicBool::new(false)),
            seek_gen: Arc::new(AtomicU64::new(0)),
            oauth_verifier: None,
            token: String::new(),
            user_id: None,
            username: None,
            rapid_elo: 1500,
            blitz_elo: 1500,
            classical_elo: 1500,
            bullet_elo: 1500,
        }
    }

    pub fn is_authenticated(&self) -> bool {
        !self.token.is_empty()
    }

    pub fn set_verified_token(&mut self, token: String) {
        self.token = token.trim().to_string();
    }

    pub fn stop_tv(&self) {
        self.tv_stop.store(true, Ordering::Relaxed);
    }

    pub fn stop_game_stream(&self) {
        self.game_stop.store(true, Ordering::Relaxed);
    }

    pub fn cancel_seek(&self) {
        self.seek_gen.fetch_add(1, Ordering::SeqCst);
        self.seek_stop.store(true, Ordering::SeqCst);
        let _ = self
            .tx
            .send(LichessEvent::SeekStatus(false, "Seek cancelled".to_string()));
    }

    pub fn sign_out(&mut self) {
        self.event_stop.store(true, Ordering::Relaxed);
        self.game_stop.store(true, Ordering::Relaxed);
        self.seek_gen.fetch_add(1, Ordering::SeqCst);
        self.seek_stop.store(true, Ordering::SeqCst);
        self.oauth_verifier = None;
        self.token.clear();
        self.user_id = None;
        self.username = None;
        self.rapid_elo = 0;
        self.blitz_elo = 0;
        self.classical_elo = 0;
        self.bullet_elo = 0;
    }

    /// Initiate Native OAuth2 PKCE S256 login flow. Returns the browser `auth_url` for `app.rs` to open.
    pub fn start_oauth_login(&mut self) -> String {
        let (verifier, challenge) = generate_pkce_pair();
        self.oauth_verifier = Some(verifier.clone());

        #[cfg(not(target_os = "android"))]
        {
            let listener = match TcpListener::bind("127.0.0.1:0") {
                Ok(l) => l,
                Err(e) => {
                    let _ = self.tx.send(LichessEvent::Error(format!(
                        "Failed to start local OAuth callback server: {e}"
                    )));
                    return String::new();
                }
            };
            let port = match listener.local_addr() {
                Ok(addr) => addr.port(),
                Err(e) => {
                    let _ = self.tx.send(LichessEvent::Error(format!(
                        "Failed to inspect OAuth callback port: {e}"
                    )));
                    return String::new();
                }
            };
            let redirect_uri = format!("http://127.0.0.1:{port}/oauth");
            let auth_url = format!(
                "https://lichess.org/oauth?response_type=code&client_id={}&redirect_uri={}&code_challenge_method=S256&code_challenge={}&scope={}",
                url_encode(OAUTH_CLIENT_ID),
                url_encode(&redirect_uri),
                url_encode(&challenge),
                url_encode(OAUTH_SCOPE),
            );

            let agent = self.agent.clone();
            let tx = self.tx.clone();
            thread::spawn(move || {
                let _ = listener.set_nonblocking(true);
                let deadline = Instant::now() + Duration::from_secs(180);
                while Instant::now() < deadline {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                            let mut buf = [0u8; 4096];
                            let n = stream.read(&mut buf).unwrap_or(0);
                            if n == 0 {
                                continue;
                            }
                            let req = String::from_utf8_lossy(&buf[..n]);
                            let first_line = req.lines().next().unwrap_or("");
                            let target = first_line.split_whitespace().nth(1).unwrap_or("");
                            if !target.starts_with("/oauth") {
                                let _ = stream.write_all(
                                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                                );
                                let _ = stream.flush();
                                continue;
                            }
                            let code_opt = extract_query_param(target, "code");
                            let err_opt = extract_query_param(target, "error");
                            let body = if code_opt.is_some() {
                                "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>ChivalryChess</title></head>\
                                <body style=\"font-family:system-ui,sans-serif;background:#12151d;color:#f2e8cf;display:flex;align-items:center;justify-content:center;height:100vh;margin:0\">\
                                <div style=\"text-align:center;padding:32px;border:1px solid #d4af37;border-radius:12px;background:#1b202c\">\
                                <h2>Signed in to ChivalryChess</h2>\
                                <p>You can close this tab and return to ChivalryChess!</p>\
                                </div></body></html>"
                            } else {
                                "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>ChivalryChess</title></head>\
                                <body style=\"font-family:system-ui,sans-serif;background:#12151d;color:#f2e8cf;display:flex;align-items:center;justify-content:center;height:100vh;margin:0\">\
                                <div style=\"text-align:center;padding:32px;border:1px solid #c94a4a;border-radius:12px;background:#1b202c\">\
                                <h2>Lichess Sign-In Cancelled</h2>\
                                <p>You can close this tab and return to ChivalryChess.</p>\
                                </div></body></html>"
                            };
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                body.len(),
                                body
                            );
                            let _ = stream.write_all(resp.as_bytes());
                            let _ = stream.flush();

                            if let Some(code) = code_opt {
                                exchange_oauth_code(agent, tx, code, verifier, redirect_uri);
                            } else {
                                let msg = err_opt.unwrap_or_else(|| "OAuth cancelled".to_string());
                                let _ = tx.send(LichessEvent::Error(format!(
                                    "Lichess OAuth not completed: {msg}"
                                )));
                            }
                            return;
                        }
                        Err(ref e) if e.kind() == ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(100));
                        }
                        Err(e) => {
                            let _ = tx.send(LichessEvent::Error(format!(
                                "OAuth callback listener error: {e}"
                            )));
                            return;
                        }
                    }
                }
                let _ = tx.send(LichessEvent::Error(
                    "Lichess OAuth sign-in timed out (180s)".to_string(),
                ));
            });

            auth_url
        }

        #[cfg(target_os = "android")]
        {
            format!(
                "https://lichess.org/oauth?response_type=code&client_id={}&redirect_uri={}&code_challenge_method=S256&code_challenge={}&scope={}",
                url_encode(OAUTH_CLIENT_ID),
                url_encode(ANDROID_REDIRECT_URI),
                url_encode(&challenge),
                url_encode(OAUTH_SCOPE),
            )
        }
    }

    /// Complete Android deep-link OAuth2 PKCE callback (`chivalrychess://oauth?code=...`).
    pub fn complete_oauth_callback(&mut self, callback_url: &str) {
        let Some(code) = extract_query_param(callback_url, "code") else {
            let err = extract_query_param(callback_url, "error")
                .unwrap_or_else(|| "Missing OAuth authorization code".to_string());
            let _ = self
                .tx
                .send(LichessEvent::Error(format!("Lichess OAuth failed: {err}")));
            return;
        };
        let Some(verifier) = self.oauth_verifier.take() else {
            let _ = self.tx.send(LichessEvent::Error(
                "No pending Lichess OAuth session — start sign-in again".to_string(),
            ));
            return;
        };
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            exchange_oauth_code(
                agent,
                tx,
                code,
                verifier,
                ANDROID_REDIRECT_URI.to_string(),
            );
        });
    }

    pub fn start_tv_stream(&mut self, channel: &str) {
        self.tv_stop.store(true, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        self.tv_stop = stop.clone();
        let tx = self.tx.clone();
        let agent = self.stream_agent.clone();
        let ch = channel.to_string();

        thread::spawn(move || {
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
                            let mut white_title = String::new();
                            let mut black_title = String::new();
                            let mut w_elo = 2600;
                            let mut b_elo = 2600;
                            let mut wc = d.get("wc").and_then(|v| v.as_u64()).map(|s| s as u32);
                            let mut bc = d.get("bc").and_then(|v| v.as_u64()).map(|s| s as u32);
                            if let Some(players) = d.get("players").and_then(|v| v.as_array()) {
                                for p in players {
                                    let col = p.get("color").and_then(|v| v.as_str()).unwrap_or("");
                                    let name = p
                                        .pointer("/user/name")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("GM")
                                        .to_string();
                                    let title = p
                                        .pointer("/user/title")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string();
                                    let rating =
                                        p.get("rating").and_then(|v| v.as_i64()).unwrap_or(2500)
                                            as i32;
                                    let secs = p
                                        .get("seconds")
                                        .and_then(|v| v.as_u64())
                                        .map(|s| s as u32);
                                    if col == "white" {
                                        white = name;
                                        white_title = title;
                                        w_elo = rating;
                                        if secs.is_some() {
                                            wc = secs;
                                        }
                                    } else if col == "black" {
                                        black = name;
                                        black_title = title;
                                        b_elo = rating;
                                        if secs.is_some() {
                                            bc = secs;
                                        }
                                    }
                                }
                            }
                            if !fen.is_empty() {
                                let _ = tx.send(LichessEvent::TvFeatured {
                                    white,
                                    black,
                                    white_title,
                                    black_title,
                                    white_elo: w_elo,
                                    black_elo: b_elo,
                                    fen,
                                    wc,
                                    bc,
                                });
                            }
                        } else if t == "fen" {
                            if let Some(fen) = d.get("fen").and_then(|v| v.as_str()) {
                                let lm = d
                                    .get("lm")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string());
                                let wc = d.get("wc").and_then(|v| v.as_u64()).map(|s| s as u32);
                                let bc = d.get("bc").and_then(|v| v.as_u64()).map(|s| s as u32);
                                let _ = tx.send(LichessEvent::TvMove {
                                    fen: fen.to_string(),
                                    last_move: lm,
                                    wc,
                                    bc,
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
        let agent = self.agent.clone();
        thread::spawn(move || {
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

    /// Verify token against `GET /api/account` BEFORE overwriting `self.token`!
    /// On HTTP 200, emits `LichessEvent::Profile { token, ... }` so `app.rs` calls `set_verified_token(token)`.
    pub fn verify_token(&mut self, token: String) {
        let tok = token.trim().to_string();
        if tok.is_empty() {
            let _ = self
                .tx
                .send(LichessEvent::Error("Paste a Lichess API token first!".into()));
            return;
        }
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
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
            match resp.into_json::<serde_json::Value>() {
                Ok(v) => {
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
                    let bullet_elo = v
                        .pointer("/perfs/bullet/rating")
                        .and_then(|r| r.as_i64())
                        .unwrap_or(1500) as i32;
                    let _ = tx.send(LichessEvent::Profile {
                        token: tok,
                        id,
                        username,
                        blitz_elo,
                        rapid_elo,
                        classical_elo,
                        bullet_elo,
                    });
                }
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!(
                        "Lichess account parse error: {e}"
                    )));
                }
            }
        });
    }

    /// Persistent Lichess Board API Event Stream (`GET /api/stream/event`) with exponential-backoff auto-reconnect!
    pub fn start_event_stream(&mut self) {
        if self.token.is_empty() {
            return;
        }
        self.event_stop.store(true, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        self.event_stop = stop.clone();
        let tok = self.token.clone();
        let agent = self.stream_agent.clone();
        let tx = self.tx.clone();

        thread::spawn(move || {
            const MAX_RETRIES: u32 = 5;
            let mut retries: u32 = 0;

            while !stop.load(Ordering::Relaxed) {
                let resp = match agent
                    .get("https://lichess.org/api/stream/event")
                    .set("Authorization", &format!("Bearer {tok}"))
                    .set("Accept", "application/x-ndjson")
                    .call()
                {
                    Ok(r) => r,
                    Err(e) => {
                        if stop.load(Ordering::Relaxed) {
                            return;
                        }
                        if is_non_retryable_http(&e) {
                            let _ = tx.send(LichessEvent::Error(format!(
                                "Lichess event stream failed (check board:play scope): {e}"
                            )));
                            return;
                        }
                        retries += 1;
                        if retries > MAX_RETRIES {
                            let _ = tx.send(LichessEvent::StreamStatus(
                                "Event stream disconnected".to_string(),
                            ));
                            let _ = tx.send(LichessEvent::Error(format!(
                                "Lichess event stream lost after {MAX_RETRIES} retries: {e}"
                            )));
                            return;
                        }
                        let delay_secs = (1u64 << retries.min(3)).max(2);
                        let _ = tx.send(LichessEvent::StreamStatus(format!(
                            "Reconnecting event stream ({retries}/{MAX_RETRIES}) in {delay_secs}s..."
                        )));
                        if !sleep_interruptible(delay_secs, &stop) {
                            return;
                        }
                        continue;
                    }
                };

                let _ = tx.send(LichessEvent::StreamStatus(
                    "Event stream connected".to_string(),
                ));
                let reader = BufReader::new(resp.into_reader());
                for line in reader.lines() {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let Ok(line) = line else { break };
                    retries = 0;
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
                                    let id = ch
                                        .get("id")
                                        .and_then(|s| s.as_str())
                                        .unwrap_or("")
                                        .to_string();
                                    let challenger = ch
                                        .pointer("/challenger/name")
                                        .and_then(|s| s.as_str())
                                        .unwrap_or("Opponent")
                                        .to_string();
                                    let rating = ch
                                        .pointer("/challenger/rating")
                                        .and_then(|n| n.as_i64())
                                        .unwrap_or(1500) as i32;
                                    let rated =
                                        ch.get("rated").and_then(|b| b.as_bool()).unwrap_or(false);
                                    let tc = ch
                                        .pointer("/timeControl/show")
                                        .and_then(|s| s.as_str())
                                        .unwrap_or("Rapid")
                                        .to_string();
                                    if !id.is_empty() {
                                        let _ = tx.send(LichessEvent::IncomingChallenge(
                                            IncomingChallenge {
                                                id,
                                                challenger,
                                                rating,
                                                rated,
                                                time_control: tc,
                                            },
                                        ));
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

                if stop.load(Ordering::Relaxed) {
                    return;
                }
                retries += 1;
                if retries > MAX_RETRIES {
                    let _ = tx.send(LichessEvent::StreamStatus(
                        "Event stream disconnected".to_string(),
                    ));
                    return;
                }
                let delay_secs = (1u64 << retries.min(3)).max(2);
                let _ = tx.send(LichessEvent::StreamStatus(format!(
                    "Event stream dropped — reconnecting ({retries}/{MAX_RETRIES}) in {delay_secs}s..."
                )));
                if !sleep_interruptible(delay_secs, &stop) {
                    return;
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
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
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
                        let is_white =
                            g.get("color").and_then(|s| s.as_str()).unwrap_or("white") == "white";
                        let is_my_turn =
                            g.get("isMyTurn").and_then(|b| b.as_bool()).unwrap_or(false);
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

    /// Create a Live Online Matchmaking Seek (`POST /api/board/seek`) — Rapid/Classical (>= 8 min per Board API)!
    pub fn start_seek(&mut self, minutes: u32, increment: u32, rated: bool, color: &str) {
        if self.token.is_empty() {
            let _ = self.tx.send(LichessEvent::Error(
                "Link your Lichess API token (with board:play scope) first!".into(),
            ));
            return;
        }
        let my_gen = self.seek_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.seek_stop.store(true, Ordering::SeqCst);
        let stop = Arc::new(AtomicBool::new(false));
        self.seek_stop = stop.clone();
        let seek_gen = self.seek_gen.clone();

        let tok = self.token.clone();
        let col = color.to_string();
        let tx = self.tx.clone();
        let min_s = minutes.clamp(8, 180).to_string(); // Lichess Board API requires >= 8 min (Rapid/Classical)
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
                .timeout_read(Duration::from_secs(12))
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
            let is_cancelled = || {
                stop.load(Ordering::SeqCst) || seek_gen.load(Ordering::SeqCst) != my_gen
            };
            match resp {
                Ok(r) => {
                    if is_cancelled() {
                        drop(r);
                        return;
                    }
                    // Hold the seek connection open until matched or cancelled!
                    let mut reader = BufReader::new(r.into_reader());
                    let mut line = String::new();
                    let mut consecutive_timeouts = 0u32;
                    loop {
                        if is_cancelled() {
                            break;
                        }
                        line.clear();
                        match reader.read_line(&mut line) {
                            Ok(0) => break, // EOF — server closed seek (matched or expired)
                            Ok(_) => {
                                consecutive_timeouts = 0;
                                if is_cancelled() {
                                    break;
                                }
                            }
                            Err(ref e)
                                if e.kind() == ErrorKind::TimedOut
                                    || e.kind() == ErrorKind::WouldBlock =>
                            {
                                if is_cancelled() {
                                    break;
                                }
                                consecutive_timeouts += 1;
                                // Cap open seek at ~3 minutes without keepalives
                                if consecutive_timeouts >= 15 {
                                    break;
                                }
                            }
                            Err(_) => break,
                        }
                    }
                    if !is_cancelled() {
                        let _ = tx.send(LichessEvent::SeekStatus(
                            false,
                            "Match found or seek ended!".to_string(),
                        ));
                    }
                }
                Err(e) => {
                    if !is_cancelled() {
                        let _ = tx.send(LichessEvent::SeekStatus(false, String::new()));
                        let _ = tx.send(LichessEvent::Error(format!(
                            "Lichess seek failed (needs board:play scope & Rapid/Classical): {e}"
                        )));
                    }
                }
            }
        });
    }

    /// Stream an Active Online Game (`GET /api/board/game/stream/{gameId}`) with auto-reconnect, takebacks & opponentGone!
    pub fn start_game_stream(&mut self, game_id: &str) {
        if self.token.is_empty() || game_id.is_empty() {
            return;
        }
        self.game_stop.store(true, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        self.game_stop = stop.clone();
        let tok = self.token.clone();
        let gid = game_id.to_string();
        let agent = self.stream_agent.clone();
        let tx = self.tx.clone();

        thread::spawn(move || {
            const MAX_RETRIES: u32 = 5;
            let mut retries: u32 = 0;
            let mut has_clock = true;
            let mut game_finished = false;
            let url = format!("https://lichess.org/api/board/game/stream/{gid}");

            while !stop.load(Ordering::Relaxed) && !game_finished {
                let resp = match agent
                    .get(&url)
                    .set("Authorization", &format!("Bearer {tok}"))
                    .set("Accept", "application/x-ndjson")
                    .call()
                {
                    Ok(r) => r,
                    Err(e) => {
                        if stop.load(Ordering::Relaxed) {
                            return;
                        }
                        if is_non_retryable_http(&e) {
                            let _ = tx.send(LichessEvent::Error(format!(
                                "Failed to open game stream {gid}: {e}"
                            )));
                            return;
                        }
                        retries += 1;
                        if retries > MAX_RETRIES {
                            let _ = tx.send(LichessEvent::StreamStatus(
                                "Game stream disconnected".to_string(),
                            ));
                            let _ = tx.send(LichessEvent::Error(format!(
                                "Game stream {gid} lost after {MAX_RETRIES} retries: {e}"
                            )));
                            return;
                        }
                        let delay_secs = (1u64 << retries.min(3)).max(2);
                        let _ = tx.send(LichessEvent::StreamStatus(format!(
                            "Reconnecting game stream ({retries}/{MAX_RETRIES}) in {delay_secs}s..."
                        )));
                        if !sleep_interruptible(delay_secs, &stop) {
                            return;
                        }
                        continue;
                    }
                };

                let _ = tx.send(LichessEvent::StreamStatus(
                    "Game stream connected".to_string(),
                ));
                let reader = BufReader::new(resp.into_reader());
                for line in reader.lines() {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let Ok(line) = line else { break };
                    retries = 0;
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
                                .unwrap_or(0);
                            let clock_inc_ms = val
                                .pointer("/clock/increment")
                                .and_then(|n| n.as_u64())
                                .unwrap_or(0);
                            has_clock = clock_initial_ms > 0;
                            let st = val.get("state");
                            let moves = st
                                .and_then(|s| s.get("moves"))
                                .and_then(|s| s.as_str())
                                .unwrap_or("")
                                .to_string();
                            let wtime_ms = if has_clock {
                                st.and_then(|s| s.get("wtime"))
                                    .and_then(|n| n.as_u64())
                                    .or(Some(clock_initial_ms))
                            } else {
                                None
                            };
                            let btime_ms = if has_clock {
                                st.and_then(|s| s.get("btime"))
                                    .and_then(|n| n.as_u64())
                                    .or(Some(clock_initial_ms))
                            } else {
                                None
                            };
                            let status = st
                                .and_then(|s| s.get("status"))
                                .and_then(|s| s.as_str())
                                .unwrap_or("started")
                                .to_string();
                            if status != "created" && status != "started" {
                                game_finished = true;
                            }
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
                            let wtakeback = st
                                .and_then(|s| s.get("wtakeback"))
                                .and_then(|b| b.as_bool())
                                .unwrap_or(false);
                            let btakeback = st
                                .and_then(|s| s.get("btakeback"))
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
                                wtakeback,
                                btakeback,
                            });
                        }
                        "gameState" => {
                            let moves = val
                                .get("moves")
                                .and_then(|s| s.as_str())
                                .unwrap_or("")
                                .to_string();
                            let wtime_ms = if has_clock {
                                val.get("wtime").and_then(|n| n.as_u64())
                            } else {
                                None
                            };
                            let btime_ms = if has_clock {
                                val.get("btime").and_then(|n| n.as_u64())
                            } else {
                                None
                            };
                            let status = val
                                .get("status")
                                .and_then(|s| s.as_str())
                                .unwrap_or("started")
                                .to_string();
                            if status != "created" && status != "started" {
                                game_finished = true;
                            }
                            let winner = val
                                .get("winner")
                                .and_then(|s| s.as_str())
                                .map(|s| s.to_string());
                            let wdraw = val.get("wdraw").and_then(|b| b.as_bool()).unwrap_or(false);
                            let bdraw = val.get("bdraw").and_then(|b| b.as_bool()).unwrap_or(false);
                            let wtakeback = val
                                .get("wtakeback")
                                .and_then(|b| b.as_bool())
                                .unwrap_or(false);
                            let btakeback = val
                                .get("btakeback")
                                .and_then(|b| b.as_bool())
                                .unwrap_or(false);
                            let _ = tx.send(LichessEvent::OnlineGameState {
                                game_id: gid.clone(),
                                moves,
                                wtime_ms,
                                btime_ms,
                                status,
                                winner,
                                wdraw,
                                bdraw,
                                wtakeback,
                                btakeback,
                            });
                        }
                        "opponentGone" => {
                            let gone = val.get("gone").and_then(|b| b.as_bool()).unwrap_or(false);
                            let claim_win_in_secs = val
                                .get("claimWinInSeconds")
                                .and_then(|n| n.as_u64())
                                .map(|s| s as u32);
                            let _ = tx.send(LichessEvent::OpponentGone {
                                gone,
                                claim_win_in_secs,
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

                if stop.load(Ordering::Relaxed) || game_finished {
                    return;
                }
                retries += 1;
                if retries > MAX_RETRIES {
                    let _ = tx.send(LichessEvent::StreamStatus(
                        "Game stream disconnected".to_string(),
                    ));
                    return;
                }
                let delay_secs = (1u64 << retries.min(3)).max(2);
                let _ = tx.send(LichessEvent::StreamStatus(format!(
                    "Game stream dropped — reconnecting ({retries}/{MAX_RETRIES}) in {delay_secs}s..."
                )));
                if !sleep_interruptible(delay_secs, &stop) {
                    return;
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
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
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

    pub fn handle_takeback(&self, game_id: &str, accept: bool) {
        let suffix = if accept { "takeback/yes" } else { "takeback/no" };
        let msg = if accept {
            "Proposed / accepted takeback"
        } else {
            "Declined takeback"
        };
        self.post_simple_action(game_id, suffix, msg);
    }

    pub fn claim_victory(&self, game_id: &str) {
        self.post_simple_action(
            game_id,
            "claim-victory",
            "Claimed victory on opponent disconnect",
        );
    }

    fn post_simple_action(&self, game_id: &str, suffix: &str, ok_msg: &str) {
        if self.token.is_empty() || game_id.is_empty() {
            return;
        }
        let tok = self.token.clone();
        let url = format!("https://lichess.org/api/board/game/{game_id}/{suffix}");
        let msg = ok_msg.to_string();
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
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
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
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
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            if let Err(e) = agent
                .post(&url)
                .set("Authorization", &format!("Bearer {tok}"))
                .call()
            {
                let _ = tx.send(LichessEvent::Error(format!(
                    "Accept challenge failed: {e}"
                )));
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
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = agent
                .post(&url)
                .set("Authorization", &format!("Bearer {tok}"))
                .call();
            let _ = tx.send(LichessEvent::ChallengeCanceled(cid));
        });
    }

    pub fn challenge_user(
        &self,
        opponent: &str,
        minutes: u32,
        increment: u32,
        rated: bool,
        color: &str,
    ) {
        if self.token.is_empty() {
            let _ = self
                .tx
                .send(LichessEvent::Error("Link your Lichess API token first!".into()));
            return;
        }
        let opp = opponent.trim().to_string();
        if opp.is_empty() {
            let _ = self.tx.send(LichessEvent::Error(
                "Enter a Lichess username to challenge!".into(),
            ));
            return;
        }
        let tok = self.token.clone();
        let limit_s = (minutes.clamp(1, 180) * 60).to_string();
        let inc_s = increment.to_string();
        let rated_s = if rated { "true" } else { "false" }.to_string();
        let col = color.to_string();
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let url = format!("https://lichess.org/api/challenge/{}", url_encode(&opp));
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
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let base = if masters {
                "https://explorer.lichess.ovh/masters"
            } else {
                "https://explorer.lichess.ovh/lichess"
            };
            let encoded = url_encode(&fen);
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
                        let san = item
                            .get("san")
                            .and_then(|s| s.as_str())
                            .unwrap_or("")
                            .to_string();
                        let uci = item
                            .get("uci")
                            .and_then(|s| s.as_str())
                            .unwrap_or("")
                            .to_string();
                        let white = item.get("white").and_then(|n| n.as_u64()).unwrap_or(0);
                        let draws = item.get("draws").and_then(|n| n.as_u64()).unwrap_or(0);
                        let black = item.get("black").and_then(|n| n.as_u64()).unwrap_or(0);
                        if !san.is_empty() && !uci.is_empty() {
                            moves.push(BookMove {
                                san,
                                uci,
                                white,
                                draws,
                                black,
                            });
                        }
                    }
                }
                let _ = tx.send(LichessEvent::OpeningBook {
                    opening_name,
                    moves,
                });
            }
        });
    }

    pub fn challenge_ai(&self, level: u8, color: &str, minutes: u32, increment: u32) {
        if self.token.is_empty() {
            let _ = self
                .tx
                .send(LichessEvent::Error("Link your Lichess API token first!".into()));
            return;
        }
        let tok = self.token.clone();
        let col = color.to_string();
        let lim = (minutes.clamp(1, 180) * 60).to_string();
        let inc = increment.to_string();
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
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
                        let id = v
                            .get("id")
                            .and_then(|s| s.as_str())
                            .unwrap_or("")
                            .to_string();
                        let url = format!("https://lichess.org/{id}");
                        let _ = tx.send(LichessEvent::ChallengeCreated { game_id: id, url });
                    }
                }
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!(
                        "Lichess AI challenge failed: {e}"
                    )));
                }
            }
        });
    }

    /// Fetch live & recent GM Broadcast tournaments (`GET /api/broadcast?nb=12`).
    pub fn fetch_broadcasts(&self) {
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let resp = match agent
                .get("https://lichess.org/api/broadcast?nb=12")
                .set("Accept", "application/x-ndjson")
                .call()
            {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!(
                        "GM broadcasts unreachable: {e}"
                    )));
                    return;
                }
            };
            let body = match resp.into_string() {
                Ok(s) => s,
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!(
                        "Broadcast read error: {e}"
                    )));
                    return;
                }
            };
            let mut list = Vec::new();
            let trimmed = body.trim();
            if trimmed.starts_with('[') {
                if let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(trimmed) {
                    for val in arr {
                        if let Some(bt) = parse_broadcast_tourney(&val) {
                            list.push(bt);
                        }
                    }
                }
            } else {
                for line in trimmed.lines() {
                    let l = line.trim();
                    if l.is_empty() {
                        continue;
                    }
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(l) {
                        if let Some(bt) = parse_broadcast_tourney(&val) {
                            list.push(bt);
                        }
                    }
                }
            }
            let _ = tx.send(LichessEvent::BroadcastList(list));
        });
    }

    /// Fetch all games in a GM Broadcast round (`GET /api/broadcast/round/{round_id}.pgn`).
    pub fn fetch_broadcast_round(&self, round_id: &str, round_name: String) {
        if round_id.trim().is_empty() {
            return;
        }
        let rid = round_id.trim().to_string();
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let url = format!("https://lichess.org/api/broadcast/round/{rid}.pgn");
            let resp = match agent.get(&url).call() {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!(
                        "Failed to load broadcast round: {e}"
                    )));
                    return;
                }
            };
            match resp.into_string() {
                Ok(pgn_text) => {
                    let games = split_multi_game_pgn(&pgn_text);
                    let _ = tx.send(LichessEvent::BroadcastGames { round_name, games });
                }
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!(
                        "Broadcast round PGN read error: {e}"
                    )));
                }
            }
        });
    }

    /// Fetch Lichess Cloud Evaluation (`GET /api/cloud-eval?fen=...&multiPv=3`).
    pub fn fetch_cloud_eval(&self, fen: String) {
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let url = format!(
                "https://lichess.org/api/cloud-eval?fen={}&multiPv=3",
                url_encode(&fen)
            );
            let resp = match agent.get(&url).call() {
                Ok(r) => r,
                Err(ureq::Error::Status(404, _)) => {
                    let _ = tx.send(LichessEvent::CloudEval {
                        fen,
                        depth: 0,
                        knodes: 0,
                        pvs: Vec::new(),
                    });
                    return;
                }
                Err(_) => return,
            };
            if let Ok(v) = resp.into_json::<serde_json::Value>() {
                let depth = v.get("depth").and_then(|n| n.as_u64()).unwrap_or(0) as u8;
                let knodes = v.get("knodes").and_then(|n| n.as_u64()).unwrap_or(0);
                let mut pvs = Vec::new();
                if let Some(arr) = v.get("pvs").and_then(|a| a.as_array()) {
                    for pv in arr {
                        let moves = pv
                            .get("moves")
                            .and_then(|s| s.as_str())
                            .unwrap_or("")
                            .to_string();
                        if moves.is_empty() {
                            continue;
                        }
                        let score = if let Some(mate) = pv.get("mate").and_then(|n| n.as_i64()) {
                            if mate >= 0 {
                                99_000
                            } else {
                                -99_000
                            }
                        } else {
                            pv.get("cp").and_then(|n| n.as_i64()).unwrap_or(0) as i32
                        };
                        pvs.push((score, moves));
                    }
                }
                let _ = tx.send(LichessEvent::CloudEval {
                    fen,
                    depth,
                    knodes,
                    pvs,
                });
            }
        });
    }

    /// Fetch recent Lichess games for a user (`GET /api/games/user/{username}?max=25&pgnInJson=true&opening=true`).
    pub fn fetch_user_games(&self, username: &str) {
        let user = username.trim().to_string();
        if user.is_empty() {
            return;
        }
        let tok = self.token.clone();
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let url = format!(
                "https://lichess.org/api/games/user/{}?max=25&pgnInJson=true&opening=true",
                url_encode(&user)
            );
            let mut req = agent.get(&url).set("Accept", "application/x-ndjson");
            if !tok.is_empty() {
                req = req.set("Authorization", &format!("Bearer {tok}"));
            }
            let resp = match req.call() {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!(
                        "Failed to fetch games for {user}: {e}"
                    )));
                    return;
                }
            };
            let reader = BufReader::new(resp.into_reader());
            let mut games = Vec::new();
            for line in reader.lines() {
                let Ok(line) = line else { break };
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
                    continue;
                };
                let id = val
                    .get("id")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_string();
                if id.is_empty() {
                    continue;
                }
                let player_label = |side: &str, fallback: &str| -> String {
                    let p = val.pointer(&format!("/players/{side}"));
                    if let Some(name) = p.and_then(|x| x.pointer("/user/name")).and_then(|s| s.as_str()) {
                        name.to_string()
                    } else if let Some(lvl) = p.and_then(|x| x.get("aiLevel")).and_then(|n| n.as_i64()) {
                        format!("Stockfish Lvl {lvl}")
                    } else {
                        fallback.to_string()
                    }
                };
                let white = player_label("white", "White");
                let black = player_label("black", "Black");
                let result = match val.get("winner").and_then(|s| s.as_str()) {
                    Some("white") => "1-0".to_string(),
                    Some("black") => "0-1".to_string(),
                    _ => {
                        let st = val.get("status").and_then(|s| s.as_str()).unwrap_or("");
                        if st == "draw" || st == "stalemate" {
                            "1/2-1/2".to_string()
                        } else {
                            "*".to_string()
                        }
                    }
                };
                let speed = val
                    .get("speed")
                    .and_then(|s| s.as_str())
                    .unwrap_or("rapid")
                    .to_string();
                let opening = val
                    .pointer("/opening/name")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_string();
                let pgn = val
                    .get("pgn")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_string();
                let created_at = val
                    .get("createdAt")
                    .and_then(|n| n.as_u64())
                    .unwrap_or(0);
                games.push(LichessArchivedGame {
                    id,
                    white,
                    black,
                    result,
                    speed,
                    opening,
                    pgn,
                    created_at,
                });
            }
            let _ = tx.send(LichessEvent::UserArchive(games));
        });
    }

    /// Fetch followed friends & live online/playing status (`GET /api/rel/following`).
    pub fn fetch_following(&self) {
        if self.token.is_empty() {
            let _ = self.tx.send(LichessEvent::Error(
                "Sign in to Lichess to view followed players!".into(),
            ));
            return;
        }
        let tok = self.token.clone();
        let agent = self.agent.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let resp = match agent
                .get("https://lichess.org/api/rel/following")
                .set("Authorization", &format!("Bearer {tok}"))
                .set("Accept", "application/x-ndjson")
                .call()
            {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.send(LichessEvent::Error(format!(
                        "Failed to load followed players (needs follow:read scope): {e}"
                    )));
                    return;
                }
            };
            let reader = BufReader::new(resp.into_reader());
            let mut players: Vec<FollowedPlayer> = Vec::new();
            let mut ids: Vec<String> = Vec::new();
            for line in reader.lines() {
                let Ok(line) = line else { break };
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
                    continue;
                };
                let id = val
                    .get("id")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_lowercase();
                let username = val
                    .get("username")
                    .and_then(|s| s.as_str())
                    .unwrap_or(&id)
                    .to_string();
                if username.is_empty() {
                    continue;
                }
                let title = val
                    .get("title")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_string();
                let online = val.get("online").and_then(|b| b.as_bool()).unwrap_or(false);
                let playing_id = extract_playing_game_id(&val);
                if !id.is_empty() && ids.len() < 100 {
                    ids.push(id);
                }
                players.push(FollowedPlayer {
                    username,
                    title,
                    online,
                    playing_id,
                });
            }

            // Enrich with real-time online & playingId status via `/api/users/status`
            if !ids.is_empty() {
                let status_url = format!(
                    "https://lichess.org/api/users/status?ids={}&withGameIds=true",
                    ids.join(",")
                );
                if let Ok(sr) = agent.get(&status_url).call() {
                    if let Ok(arr) = sr.into_json::<Vec<serde_json::Value>>() {
                        for st in arr {
                            let sid = st
                                .get("id")
                                .and_then(|s| s.as_str())
                                .unwrap_or("")
                                .to_lowercase();
                            let on = st.get("online").and_then(|b| b.as_bool()).unwrap_or(false);
                            let pid = extract_playing_game_id(&st);
                            if let Some(fp) = players
                                .iter_mut()
                                .find(|p| p.username.eq_ignore_ascii_case(&sid))
                            {
                                fp.online = on;
                                if pid.is_some() {
                                    fp.playing_id = pid;
                                }
                            }
                        }
                    }
                }
            }

            let _ = tx.send(LichessEvent::FollowingList(players));
        });
    }
}
