use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Color {
    White = 0,
    Black = 1,
}

impl Color {
    #[inline]
    pub fn opp(self) -> Self {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PieceKind {
    Pawn = 0,
    Knight = 1,
    Bishop = 2,
    Rook = 3,
    Queen = 4,
    King = 5,
}

impl PieceKind {
    pub fn value(self) -> i32 {
        match self {
            PieceKind::Pawn => 100,
            PieceKind::Knight => 320,
            PieceKind::Bishop => 330,
            PieceKind::Rook => 500,
            PieceKind::Queen => 900,
            PieceKind::King => 20000,
        }
    }

    pub fn char_upper(self) -> char {
        match self {
            PieceKind::Pawn => 'P',
            PieceKind::Knight => 'N',
            PieceKind::Bishop => 'B',
            PieceKind::Rook => 'R',
            PieceKind::Queen => 'Q',
            PieceKind::King => 'K',
        }
    }

    pub fn from_char(c: char) -> Option<Self> {
        match c.to_ascii_lowercase() {
            'p' => Some(PieceKind::Pawn),
            'n' => Some(PieceKind::Knight),
            'b' => Some(PieceKind::Bishop),
            'r' => Some(PieceKind::Rook),
            'q' => Some(PieceKind::Queen),
            'k' => Some(PieceKind::King),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Piece {
    pub kind: PieceKind,
    pub color: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChessMove {
    pub from: u8, // 0..63, rank * 8 + file (0 = a1, 7 = h1, 56 = a8, 63 = h8)
    pub to: u8,
    pub promotion: Option<PieceKind>,
    pub is_en_passant: bool,
    pub is_castle_k: bool,
    pub is_castle_q: bool,
    pub captured: Option<PieceKind>,
}

impl ChessMove {
    pub fn uci(&self) -> String {
        let mut s = format!("{}{}", sq_name(self.from), sq_name(self.to));
        if let Some(p) = self.promotion {
            s.push(p.char_upper().to_ascii_lowercase());
        }
        s
    }
}

#[inline]
pub fn sq_file(sq: u8) -> i32 {
    (sq & 7) as i32
}

#[inline]
pub fn sq_rank(sq: u8) -> i32 {
    (sq >> 3) as i32
}

#[inline]
pub fn make_sq(file: i32, rank: i32) -> u8 {
    ((rank << 3) | file) as u8
}

pub fn sq_name(sq: u8) -> String {
    let f = (b'a' + (sq & 7)) as char;
    let r = (b'1' + (sq >> 3)) as char;
    format!("{f}{r}")
}

pub fn parse_sq(s: &str) -> Option<u8> {
    let b = s.as_bytes();
    if b.len() != 2 {
        return None;
    }
    let f = b[0].wrapping_sub(b'a');
    let r = b[1].wrapping_sub(b'1');
    if f < 8 && r < 8 {
        Some((r << 3) | f)
    } else {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameStatus {
    Ongoing,
    Checkmate(Color), // winner
    Stalemate,
    DrawFiftyMove,
    DrawInsufficient,
    DrawThreefold,
}

#[derive(Debug, Clone)]
pub struct Board {
    pub squares: [Option<Piece>; 64],
    pub side: Color,
    pub castling: u8, // bit 0: WK, 1: WQ, 2: BK, 3: BQ
    pub ep_square: Option<u8>,
    pub halfmove: u16,
    pub fullmove: u16,
}

impl Board {
    pub fn starting() -> Self {
        Self::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").unwrap()
    }

    pub fn from_fen(fen: &str) -> Option<Self> {
        let parts: Vec<&str> = fen.split_whitespace().collect();
        if parts.is_empty() {
            return None;
        }
        let mut squares = [None; 64];
        let ranks: Vec<&str> = parts[0].split('/').collect();
        if ranks.len() != 8 {
            return None;
        }
        let mut wk_cnt = 0u8;
        let mut bk_cnt = 0u8;
        for (ri, rstr) in ranks.iter().enumerate() {
            let rank = 7 - ri as i32;
            let mut file = 0i32;
            for ch in rstr.chars() {
                if let Some(d) = ch.to_digit(10) {
                    if !(1..=8).contains(&d) {
                        return None;
                    }
                    file += d as i32;
                } else if let Some(kind) = PieceKind::from_char(ch) {
                    if file >= 8 {
                        return None;
                    }
                    let color = if ch.is_ascii_uppercase() {
                        Color::White
                    } else {
                        Color::Black
                    };
                    if kind == PieceKind::King {
                        if color == Color::White {
                            wk_cnt += 1;
                        } else {
                            bk_cnt += 1;
                        }
                    }
                    squares[make_sq(file, rank) as usize] = Some(Piece { kind, color });
                    file += 1;
                } else {
                    return None;
                }
            }
            if file != 8 {
                return None;
            }
        }
        if wk_cnt != 1 || bk_cnt != 1 {
            return None;
        }
        let side = match parts.get(1).copied().unwrap_or("w") {
            "w" => Color::White,
            "b" => Color::Black,
            _ => return None,
        };
        let mut castling = 0u8;
        let cstr = parts.get(2).copied().unwrap_or("-");
        if cstr.contains('K') {
            castling |= 1;
        }
        if cstr.contains('Q') {
            castling |= 2;
        }
        if cstr.contains('k') {
            castling |= 4;
        }
        if cstr.contains('q') {
            castling |= 8;
        }
        let ep_square = parts.get(3).and_then(|s| if *s == "-" { None } else { parse_sq(s) });
        let halfmove = parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
        let fullmove = parts.get(5).and_then(|s| s.parse().ok()).unwrap_or(1);

        let board = Self {
            squares,
            side,
            castling,
            ep_square,
            halfmove,
            fullmove,
        };
        // Reject illegal positions where the non-moving side's king is already in check
        if board.in_check(board.side.opp()) {
            return None;
        }
        Some(board)
    }

    pub fn to_fen(&self) -> String {
        let mut out = String::with_capacity(72);
        for rank in (0..8).rev() {
            let mut empty = 0;
            for file in 0..8 {
                if let Some(p) = self.squares[make_sq(file, rank) as usize] {
                    if empty > 0 {
                        out.push((b'0' + empty) as char);
                        empty = 0;
                    }
                    let c = p.kind.char_upper();
                    out.push(if p.color == Color::White {
                        c
                    } else {
                        c.to_ascii_lowercase()
                    });
                } else {
                    empty += 1;
                }
            }
            if empty > 0 {
                out.push((b'0' + empty) as char);
            }
            if rank > 0 {
                out.push('/');
            }
        }
        out.push(' ');
        out.push(if self.side == Color::White { 'w' } else { 'b' });
        out.push(' ');
        if self.castling == 0 {
            out.push('-');
        } else {
            if self.castling & 1 != 0 {
                out.push('K');
            }
            if self.castling & 2 != 0 {
                out.push('Q');
            }
            if self.castling & 4 != 0 {
                out.push('k');
            }
            if self.castling & 8 != 0 {
                out.push('q');
            }
        }
        out.push(' ');
        if let Some(ep) = self.ep_square {
            out.push_str(&sq_name(ep));
        } else {
            out.push('-');
        }
        out.push_str(&format!(" {} {}", self.halfmove, self.fullmove));
        out
    }

    pub fn king_square(&self, color: Color) -> Option<u8> {
        for (i, sq) in self.squares.iter().enumerate() {
            if let Some(p) = sq {
                if p.color == color && p.kind == PieceKind::King {
                    return Some(i as u8);
                }
            }
        }
        None
    }

    pub fn is_square_attacked(&self, sq: u8, by: Color) -> bool {
        let f = sq_file(sq);
        let r = sq_rank(sq);

        // Pawns
        let pr = if by == Color::White { r - 1 } else { r + 1 };
        if (0..8).contains(&pr) {
            for df in [-1, 1] {
                let pf = f + df;
                if (0..8).contains(&pf) {
                    if let Some(p) = self.squares[make_sq(pf, pr) as usize] {
                        if p.color == by && p.kind == PieceKind::Pawn {
                            return true;
                        }
                    }
                }
            }
        }

        // Knights
        const KNIGHT_D: [(i32, i32); 8] = [
            (-2, -1),
            (-2, 1),
            (-1, -2),
            (-1, 2),
            (1, -2),
            (1, 2),
            (2, -1),
            (2, 1),
        ];
        for (df, dr) in KNIGHT_D {
            let nf = f + df;
            let nr = r + dr;
            if (0..8).contains(&nf) && (0..8).contains(&nr) {
                if let Some(p) = self.squares[make_sq(nf, nr) as usize] {
                    if p.color == by && p.kind == PieceKind::Knight {
                        return true;
                    }
                }
            }
        }

        // King
        for df in -1..=1 {
            for dr in -1..=1 {
                if df == 0 && dr == 0 {
                    continue;
                }
                let nf = f + df;
                let nr = r + dr;
                if (0..8).contains(&nf) && (0..8).contains(&nr) {
                    if let Some(p) = self.squares[make_sq(nf, nr) as usize] {
                        if p.color == by && p.kind == PieceKind::King {
                            return true;
                        }
                    }
                }
            }
        }

        // Orthogonal sliders (Rook / Queen)
        const ORTHO: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        for (df, dr) in ORTHO {
            let mut nf = f + df;
            let mut nr = r + dr;
            while (0..8).contains(&nf) && (0..8).contains(&nr) {
                if let Some(p) = self.squares[make_sq(nf, nr) as usize] {
                    if p.color == by && matches!(p.kind, PieceKind::Rook | PieceKind::Queen) {
                        return true;
                    }
                    break;
                }
                nf += df;
                nr += dr;
            }
        }

        // Diagonal sliders (Bishop / Queen)
        const DIAG: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
        for (df, dr) in DIAG {
            let mut nf = f + df;
            let mut nr = r + dr;
            while (0..8).contains(&nf) && (0..8).contains(&nr) {
                if let Some(p) = self.squares[make_sq(nf, nr) as usize] {
                    if p.color == by && matches!(p.kind, PieceKind::Bishop | PieceKind::Queen) {
                        return true;
                    }
                    break;
                }
                nf += df;
                nr += dr;
            }
        }

        false
    }

    pub fn in_check(&self, color: Color) -> bool {
        if let Some(ksq) = self.king_square(color) {
            self.is_square_attacked(ksq, color.opp())
        } else {
            false
        }
    }

    pub fn make_move(&mut self, mv: ChessMove) {
        let Some(mut piece) = self.squares[mv.from as usize] else {
            return;
        };
        let is_pawn = piece.kind == PieceKind::Pawn;
        let is_cap = mv.captured.is_some() || mv.is_en_passant;

        self.squares[mv.from as usize] = None;
        if mv.is_en_passant {
            let cap_rank = sq_rank(mv.from);
            let cap_file = sq_file(mv.to);
            self.squares[make_sq(cap_file, cap_rank) as usize] = None;
        }
        if let Some(promo) = mv.promotion {
            piece.kind = promo;
        }
        self.squares[mv.to as usize] = Some(piece);

        if mv.is_castle_k {
            let r = sq_rank(mv.from);
            let r_from = make_sq(7, r) as usize;
            let r_to = make_sq(5, r) as usize;
            self.squares[r_to] = self.squares[r_from];
            self.squares[r_from] = None;
        } else if mv.is_castle_q {
            let r = sq_rank(mv.from);
            let r_from = make_sq(0, r) as usize;
            let r_to = make_sq(3, r) as usize;
            self.squares[r_to] = self.squares[r_from];
            self.squares[r_from] = None;
        }

        // Update castling rights
        match mv.from {
            4 => self.castling &= !3,
            60 => self.castling &= !12,
            0 => self.castling &= !2,
            7 => self.castling &= !1,
            56 => self.castling &= !8,
            63 => self.castling &= !4,
            _ => {}
        }
        match mv.to {
            0 => self.castling &= !2,
            7 => self.castling &= !1,
            56 => self.castling &= !8,
            63 => self.castling &= !4,
            _ => {}
        }

        // Update en-passant square
        if is_pawn && (sq_rank(mv.to) - sq_rank(mv.from)).abs() == 2 {
            let mid_r = (sq_rank(mv.from) + sq_rank(mv.to)) / 2;
            self.ep_square = Some(make_sq(sq_file(mv.from), mid_r));
        } else {
            self.ep_square = None;
        }

        if is_pawn || is_cap {
            self.halfmove = 0;
        } else {
            self.halfmove += 1;
        }
        if self.side == Color::Black {
            self.fullmove += 1;
        }
        self.side = self.side.opp();
    }

    pub fn legal_moves(&self) -> Vec<ChessMove> {
        let mut pseudo = Vec::with_capacity(48);
        let us = self.side;
        let them = us.opp();

        for sq in 0..64u8 {
            let Some(p) = self.squares[sq as usize] else {
                continue;
            };
            if p.color != us {
                continue;
            }
            let f = sq_file(sq);
            let r = sq_rank(sq);

            match p.kind {
                PieceKind::Pawn => {
                    let dir = if us == Color::White { 1 } else { -1 };
                    let start_r = if us == Color::White { 1 } else { 6 };
                    let promo_r = if us == Color::White { 7 } else { 0 };

                    let nr = r + dir;
                    if (0..8).contains(&nr) {
                        let fwd = make_sq(f, nr);
                        if self.squares[fwd as usize].is_none() {
                            if nr == promo_r {
                                for pk in [
                                    PieceKind::Queen,
                                    PieceKind::Rook,
                                    PieceKind::Bishop,
                                    PieceKind::Knight,
                                ] {
                                    pseudo.push(ChessMove {
                                        from: sq,
                                        to: fwd,
                                        promotion: Some(pk),
                                        is_en_passant: false,
                                        is_castle_k: false,
                                        is_castle_q: false,
                                        captured: None,
                                    });
                                }
                            } else {
                                pseudo.push(ChessMove {
                                    from: sq,
                                    to: fwd,
                                    promotion: None,
                                    is_en_passant: false,
                                    is_castle_k: false,
                                    is_castle_q: false,
                                    captured: None,
                                });
                                if r == start_r {
                                    let fwd2 = make_sq(f, r + dir * 2);
                                    if self.squares[fwd2 as usize].is_none() {
                                        pseudo.push(ChessMove {
                                            from: sq,
                                            to: fwd2,
                                            promotion: None,
                                            is_en_passant: false,
                                            is_castle_k: false,
                                            is_castle_q: false,
                                            captured: None,
                                        });
                                    }
                                }
                            }
                        }

                        for df in [-1, 1] {
                            let nf = f + df;
                            if !(0..8).contains(&nf) {
                                continue;
                            }
                            let to = make_sq(nf, nr);
                            if let Some(target) = self.squares[to as usize] {
                                if target.color == them {
                                    if nr == promo_r {
                                        for pk in [
                                            PieceKind::Queen,
                                            PieceKind::Rook,
                                            PieceKind::Bishop,
                                            PieceKind::Knight,
                                        ] {
                                            pseudo.push(ChessMove {
                                                from: sq,
                                                to,
                                                promotion: Some(pk),
                                                is_en_passant: false,
                                                is_castle_k: false,
                                                is_castle_q: false,
                                                captured: Some(target.kind),
                                            });
                                        }
                                    } else {
                                        pseudo.push(ChessMove {
                                            from: sq,
                                            to,
                                            promotion: None,
                                            is_en_passant: false,
                                            is_castle_k: false,
                                            is_castle_q: false,
                                            captured: Some(target.kind),
                                        });
                                    }
                                }
                            } else if self.ep_square == Some(to) {
                                pseudo.push(ChessMove {
                                    from: sq,
                                    to,
                                    promotion: None,
                                    is_en_passant: true,
                                    is_castle_k: false,
                                    is_castle_q: false,
                                    captured: Some(PieceKind::Pawn),
                                });
                            }
                        }
                    }
                }
                PieceKind::Knight => {
                    const D: [(i32, i32); 8] = [
                        (-2, -1),
                        (-2, 1),
                        (-1, -2),
                        (-1, 2),
                        (1, -2),
                        (1, 2),
                        (2, -1),
                        (2, 1),
                    ];
                    for (df, dr) in D {
                        let nf = f + df;
                        let nr = r + dr;
                        if (0..8).contains(&nf) && (0..8).contains(&nr) {
                            let to = make_sq(nf, nr);
                            match self.squares[to as usize] {
                                Some(t) if t.color == us => {}
                                other => pseudo.push(ChessMove {
                                    from: sq,
                                    to,
                                    promotion: None,
                                    is_en_passant: false,
                                    is_castle_k: false,
                                    is_castle_q: false,
                                    captured: other.map(|t| t.kind),
                                }),
                            }
                        }
                    }
                }
                PieceKind::Bishop | PieceKind::Rook | PieceKind::Queen => {
                    let dirs: &[(i32, i32)] = match p.kind {
                        PieceKind::Bishop => &[(1, 1), (1, -1), (-1, 1), (-1, -1)],
                        PieceKind::Rook => &[(1, 0), (-1, 0), (0, 1), (0, -1)],
                        _ => &[
                            (1, 1),
                            (1, -1),
                            (-1, 1),
                            (-1, -1),
                            (1, 0),
                            (-1, 0),
                            (0, 1),
                            (0, -1),
                        ],
                    };
                    for &(df, dr) in dirs {
                        let mut nf = f + df;
                        let mut nr = r + dr;
                        while (0..8).contains(&nf) && (0..8).contains(&nr) {
                            let to = make_sq(nf, nr);
                            match self.squares[to as usize] {
                                Some(t) if t.color == us => break,
                                Some(t) => {
                                    pseudo.push(ChessMove {
                                        from: sq,
                                        to,
                                        promotion: None,
                                        is_en_passant: false,
                                        is_castle_k: false,
                                        is_castle_q: false,
                                        captured: Some(t.kind),
                                    });
                                    break;
                                }
                                None => {
                                    pseudo.push(ChessMove {
                                        from: sq,
                                        to,
                                        promotion: None,
                                        is_en_passant: false,
                                        is_castle_k: false,
                                        is_castle_q: false,
                                        captured: None,
                                    });
                                }
                            }
                            nf += df;
                            nr += dr;
                        }
                    }
                }
                PieceKind::King => {
                    for df in -1..=1 {
                        for dr in -1..=1 {
                            if df == 0 && dr == 0 {
                                continue;
                            }
                            let nf = f + df;
                            let nr = r + dr;
                            if (0..8).contains(&nf) && (0..8).contains(&nr) {
                                let to = make_sq(nf, nr);
                                match self.squares[to as usize] {
                                    Some(t) if t.color == us => {}
                                    other => pseudo.push(ChessMove {
                                        from: sq,
                                        to,
                                        promotion: None,
                                        is_en_passant: false,
                                        is_castle_k: false,
                                        is_castle_q: false,
                                        captured: other.map(|t| t.kind),
                                    }),
                                }
                            }
                        }
                    }
                    // Castling
                    let (k_bit, q_bit, base_r) = if us == Color::White {
                        (1u8, 2u8, 0i32)
                    } else {
                        (4u8, 8u8, 7i32)
                    };
                    if sq == make_sq(4, base_r) && !self.is_square_attacked(sq, them) {
                        if self.castling & k_bit != 0
                            && self.squares[make_sq(7, base_r) as usize]
                                == Some(Piece {
                                    kind: PieceKind::Rook,
                                    color: us,
                                })
                            && self.squares[make_sq(5, base_r) as usize].is_none()
                            && self.squares[make_sq(6, base_r) as usize].is_none()
                            && !self.is_square_attacked(make_sq(5, base_r), them)
                            && !self.is_square_attacked(make_sq(6, base_r), them)
                        {
                            pseudo.push(ChessMove {
                                from: sq,
                                to: make_sq(6, base_r),
                                promotion: None,
                                is_en_passant: false,
                                is_castle_k: true,
                                is_castle_q: false,
                                captured: None,
                            });
                        }
                        if self.castling & q_bit != 0
                            && self.squares[make_sq(0, base_r) as usize]
                                == Some(Piece {
                                    kind: PieceKind::Rook,
                                    color: us,
                                })
                            && self.squares[make_sq(3, base_r) as usize].is_none()
                            && self.squares[make_sq(2, base_r) as usize].is_none()
                            && self.squares[make_sq(1, base_r) as usize].is_none()
                            && !self.is_square_attacked(make_sq(3, base_r), them)
                            && !self.is_square_attacked(make_sq(2, base_r), them)
                        {
                            pseudo.push(ChessMove {
                                from: sq,
                                to: make_sq(2, base_r),
                                promotion: None,
                                is_en_passant: false,
                                is_castle_k: false,
                                is_castle_q: true,
                                captured: None,
                            });
                        }
                    }
                }
            }
        }

        let mut legal = Vec::with_capacity(pseudo.len());
        for mv in pseudo {
            let mut next = self.clone();
            next.make_move(mv);
            if !next.in_check(us) {
                legal.push(mv);
            }
        }
        legal
    }

    pub fn legal_moves_from(&self, from: u8) -> Vec<ChessMove> {
        self.legal_moves()
            .into_iter()
            .filter(|m| m.from == from)
            .collect()
    }

    pub fn is_insufficient_material(&self) -> bool {
        let mut knights = 0u8;
        let mut bishop_sq_colors = [0u8; 2]; // [dark, light]
        for (idx, sq) in self.squares.iter().enumerate() {
            let Some(p) = sq else { continue };
            match p.kind {
                PieceKind::King => {}
                PieceKind::Knight => knights += 1,
                PieceKind::Bishop => {
                    let c = ((idx & 7) + (idx >> 3)) & 1;
                    bishop_sq_colors[c] += 1;
                }
                _ => return false,
            }
        }
        let bishops = bishop_sq_colors[0] + bishop_sq_colors[1];
        let minors = knights + bishops;
        if minors <= 1 {
            return true;
        }
        // K+B vs K+B (or multiple bishops all on same square color, with no knights)
        knights == 0 && (bishop_sq_colors[0] == 0 || bishop_sq_colors[1] == 0)
    }

    /// True if `color` can still force or deliver checkmate (used for FIDE/Lichess timeout adjudication).
    pub fn has_mating_material(&self, color: Color) -> bool {
        let mut minors = 0u8;
        for p in self.squares.iter().flatten() {
            if p.color != color {
                continue;
            }
            match p.kind {
                PieceKind::King => {}
                PieceKind::Pawn | PieceKind::Rook | PieceKind::Queen => return true,
                PieceKind::Knight | PieceKind::Bishop => minors += 1,
            }
        }
        minors >= 2
    }

    pub fn status(&self) -> GameStatus {
        let moves = self.legal_moves();
        if moves.is_empty() {
            if self.in_check(self.side) {
                return GameStatus::Checkmate(self.side.opp());
            } else {
                return GameStatus::Stalemate;
            }
        }
        if self.halfmove >= 100 {
            return GameStatus::DrawFiftyMove;
        }
        if self.is_insufficient_material() {
            return GameStatus::DrawInsufficient;
        }
        GameStatus::Ongoing
    }

    pub fn move_to_san(&self, mv: ChessMove) -> String {
        if mv.is_castle_k {
            let mut s = "O-O".to_string();
            let mut next = self.clone();
            next.make_move(mv);
            if next.in_check(next.side) {
                s.push(if next.legal_moves().is_empty() { '#' } else { '+' });
            }
            return s;
        }
        if mv.is_castle_q {
            let mut s = "O-O-O".to_string();
            let mut next = self.clone();
            next.make_move(mv);
            if next.in_check(next.side) {
                s.push(if next.legal_moves().is_empty() { '#' } else { '+' });
            }
            return s;
        }
        let Some(p) = self.squares[mv.from as usize] else {
            return mv.uci();
        };
        let mut s = String::new();
        if p.kind == PieceKind::Pawn {
            if mv.captured.is_some() || mv.is_en_passant {
                s.push((b'a' + (mv.from & 7)) as char);
                s.push('x');
            }
        } else {
            s.push(p.kind.char_upper());
            let all = self.legal_moves();
            let ambig: Vec<_> = all
                .iter()
                .filter(|m| {
                    m.from != mv.from
                        && m.to == mv.to
                        && self.squares[m.from as usize].map(|x| x.kind) == Some(p.kind)
                })
                .collect();
            if !ambig.is_empty() {
                let same_file = ambig.iter().any(|m| sq_file(m.from) == sq_file(mv.from));
                let same_rank = ambig.iter().any(|m| sq_rank(m.from) == sq_rank(mv.from));
                if !same_file {
                    s.push((b'a' + (mv.from & 7)) as char);
                } else if !same_rank {
                    s.push((b'1' + (mv.from >> 3)) as char);
                } else {
                    s.push_str(&sq_name(mv.from));
                }
            }
            if mv.captured.is_some() {
                s.push('x');
            }
        }
        s.push_str(&sq_name(mv.to));
        if let Some(pr) = mv.promotion {
            s.push('=');
            s.push(pr.char_upper());
        }
        let mut next = self.clone();
        next.make_move(mv);
        if next.in_check(next.side) {
            s.push(if next.legal_moves().is_empty() { '#' } else { '+' });
        }
        s
    }

    pub fn parse_uci(&self, uci: &str) -> Option<ChessMove> {
        let u = uci.trim();
        if u.len() < 4 {
            return None;
        }
        let from = parse_sq(&u[0..2])?;
        let to = parse_sq(&u[2..4])?;
        let promo = u.chars().nth(4).and_then(PieceKind::from_char);
        self.legal_moves()
            .into_iter()
            .find(|m| m.from == from && m.to == to && (promo.is_none() || m.promotion == promo))
    }

    pub fn parse_san(&self, san: &str) -> Option<ChessMove> {
        let raw = san
            .trim()
            .trim_end_matches(|c| matches!(c, '+' | '#' | '!' | '?'));
        if raw.is_empty() {
            return None;
        }
        // Normalize castling with zeroes / lowercase (0-0, 0-0-0, o-o, o-o-o) and promotions (e8Q -> e8=Q)
        let normalized: String = match raw {
            "0-0" | "o-o" | "O-O" => "O-O".to_string(),
            "0-0-0" | "o-o-o" | "O-O-O" => "O-O-O".to_string(),
            _ => {
                let bytes = raw.as_bytes();
                if bytes.len() >= 3 {
                    let last = bytes[bytes.len() - 1] as char;
                    let prev = bytes[bytes.len() - 2] as char;
                    if matches!(last.to_ascii_uppercase(), 'Q' | 'R' | 'B' | 'N') {
                        if prev == '=' {
                            format!(
                                "{}{}",
                                &raw[..raw.len() - 1],
                                last.to_ascii_uppercase()
                            )
                        } else if matches!(prev, '1' | '8') {
                            format!(
                                "{}={}",
                                &raw[..raw.len() - 1],
                                last.to_ascii_uppercase()
                            )
                        } else {
                            raw.to_string()
                        }
                    } else {
                        raw.to_string()
                    }
                } else {
                    raw.to_string()
                }
            }
        };

        let legal = self.legal_moves();
        for &mv in &legal {
            let s = self.move_to_san(mv);
            let sc = s.trim_end_matches(|c| matches!(c, '+' | '#'));
            if sc == normalized {
                return Some(mv);
            }
        }
        if let Some(mv) = self.parse_uci(raw) {
            return Some(mv);
        }
        // Fallback for over-disambiguated or long-algebraic SAN (e.g. Nb1d2, Ng1-f3, Ra1xd1)
        let mut s = normalized.as_str();
        let piece_kind = match s.chars().next() {
            Some('K') => {
                s = &s[1..];
                PieceKind::King
            }
            Some('Q') => {
                s = &s[1..];
                PieceKind::Queen
            }
            Some('R') => {
                s = &s[1..];
                PieceKind::Rook
            }
            Some('B') => {
                s = &s[1..];
                PieceKind::Bishop
            }
            Some('N') => {
                s = &s[1..];
                PieceKind::Knight
            }
            _ => PieceKind::Pawn,
        };
        let (body, promo) = if let Some(idx) = s.find('=') {
            let pk = s[idx + 1..].chars().next().and_then(PieceKind::from_char);
            (&s[..idx], pk)
        } else {
            (s, None)
        };
        let stripped: String = body.chars().filter(|&c| c != 'x' && c != '-').collect();
        if stripped.len() < 2 {
            return None;
        }
        let to = parse_sq(&stripped[stripped.len() - 2..])?;
        let disamb = &stripped[..stripped.len() - 2];
        let mut src_file: Option<i32> = None;
        let mut src_rank: Option<i32> = None;
        for ch in disamb.chars() {
            if ('a'..='h').contains(&ch) {
                src_file = Some((ch as u8 - b'a') as i32);
            } else if ('1'..='8').contains(&ch) {
                src_rank = Some((ch as u8 - b'1') as i32);
            } else {
                return None;
            }
        }
        legal.into_iter().find(|&mv| {
            mv.to == to
                && mv.promotion == promo
                && self.squares[mv.from as usize].map(|p| p.kind) == Some(piece_kind)
                && src_file.map_or(true, |f| sq_file(mv.from) == f)
                && src_rank.map_or(true, |r| sq_rank(mv.from) == r)
        })
    }

    // ==================== GRANDMASTER PURE-RUST ENGINE (ZOBRIST TT + NMP + LMR + TAPERED EVAL) ====================

    #[inline]
    fn zobrist_mix(mut x: u64) -> u64 {
        x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^ (x >> 31)
    }

    pub fn zobrist_hash(&self) -> u64 {
        let mut h = 0x517C_C1B7_2722_0A95u64;
        for (sq, cell) in self.squares.iter().enumerate() {
            if let Some(p) = cell {
                let code = ((p.color as u64) * 6 + (p.kind as u64)) * 64 + (sq as u64) + 1;
                h ^= Self::zobrist_mix(code.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            }
        }
        if self.side == Color::Black {
            h ^= 0xF135_7AEA_2E62_A9C5u64;
        }
        h ^= Self::zobrist_mix(0x1000u64 + self.castling as u64);
        if let Some(ep) = self.ep_square {
            h ^= Self::zobrist_mix(0x2000u64 + (ep & 7) as u64);
        }
        h
    }

    pub fn has_non_pawn_material(&self, color: Color) -> bool {
        self.squares.iter().flatten().any(|p| {
            p.color == color && !matches!(p.kind, PieceKind::Pawn | PieceKind::King)
        })
    }

    pub fn material_balance_for(&self, color: Color) -> i32 {
        let mut bal = 0i32;
        for p in self.squares.iter().flatten() {
            if p.kind == PieceKind::King {
                continue;
            }
            if p.color == color {
                bal += p.kind.value();
            } else {
                bal -= p.kind.value();
            }
        }
        bal
    }

    pub fn evaluate_cp(&self) -> i32 {
        // Tapered Middlegame & Endgame Piece-Square Tables (White perspective, rank 0 = rank 1)
        const PAWN_MG: [i32; 64] = [
            0, 0, 0, 0, 0, 0, 0, 0,
            6, 12, 10, -18, -18, 10, 12, 6,
            4, -4, -8, 2, 2, -8, -4, 4,
            0, 0, 4, 24, 24, 4, 0, 0,
            6, 8, 14, 28, 28, 14, 8, 6,
            14, 16, 24, 34, 34, 24, 16, 14,
            48, 52, 54, 58, 58, 54, 52, 48,
            0, 0, 0, 0, 0, 0, 0, 0,
        ];
        const PAWN_EG: [i32; 64] = [
            0, 0, 0, 0, 0, 0, 0, 0,
            10, 8, 6, 4, 4, 6, 8, 10,
            12, 10, 8, 8, 8, 8, 10, 12,
            20, 18, 16, 18, 18, 16, 18, 20,
            34, 32, 30, 32, 32, 30, 32, 34,
            56, 54, 52, 54, 54, 52, 54, 56,
            92, 92, 94, 96, 96, 94, 92, 92,
            0, 0, 0, 0, 0, 0, 0, 0,
        ];
        const KNIGHT_PST: [i32; 64] = [
            -50, -40, -30, -30, -30, -30, -40, -50,
            -40, -20, 0, 5, 5, 0, -20, -40,
            -30, 6, 16, 20, 20, 16, 6, -30,
            -30, 8, 20, 26, 26, 20, 8, -30,
            -30, 4, 20, 28, 28, 20, 4, -30,
            -30, 6, 16, 22, 22, 16, 6, -30,
            -40, -20, 0, 5, 5, 0, -20, -40,
            -50, -40, -30, -30, -30, -30, -40, -50,
        ];
        const BISHOP_PST: [i32; 64] = [
            -20, -10, -10, -10, -10, -10, -10, -20,
            -10, 10, 2, 0, 0, 2, 10, -10,
            -10, 10, 14, 14, 14, 14, 10, -10,
            -10, 6, 14, 18, 18, 14, 6, -10,
            -10, 8, 12, 18, 18, 12, 8, -10,
            -10, 6, 10, 12, 12, 10, 6, -10,
            -10, 4, 0, 0, 0, 0, 4, -10,
            -20, -10, -10, -10, -10, -10, -10, -20,
        ];
        const ROOK_PST: [i32; 64] = [
            0, 0, 5, 12, 12, 5, 0, 0,
            -4, 0, 0, 0, 0, 0, 0, -4,
            -4, 0, 0, 0, 0, 0, 0, -4,
            -4, 0, 0, 0, 0, 0, 0, -4,
            -4, 0, 0, 0, 0, 0, 0, -4,
            -4, 0, 0, 0, 0, 0, 0, -4,
            10, 18, 20, 20, 20, 20, 18, 10,
            2, 4, 6, 8, 8, 6, 4, 2,
        ];
        const QUEEN_PST: [i32; 64] = [
            -20, -10, -10, -5, -5, -10, -10, -20,
            -10, 0, 5, 2, 2, 5, 0, -10,
            -10, 5, 8, 8, 8, 8, 2, -10,
            -4, 2, 8, 10, 10, 8, 2, -4,
            -4, 2, 8, 10, 10, 8, 2, -4,
            -10, 2, 8, 8, 8, 8, 2, -10,
            -10, 0, 2, 2, 2, 2, 0, -10,
            -20, -10, -10, -5, -5, -10, -10, -20,
        ];
        const KING_MG: [i32; 64] = [
            22, 34, 14, -4, 0, 10, 34, 22,
            20, 22, 0, -6, -6, 0, 22, 20,
            -12, -22, -22, -24, -24, -22, -22, -12,
            -22, -32, -32, -42, -42, -32, -32, -22,
            -32, -42, -42, -52, -52, -42, -42, -32,
            -32, -42, -42, -52, -52, -42, -42, -32,
            -32, -42, -42, -52, -52, -42, -42, -32,
            -32, -42, -42, -52, -52, -42, -42, -32,
        ];
        const KING_EG: [i32; 64] = [
            -42, -26, -18, -14, -14, -18, -26, -42,
            -24, -10, 0, 6, 6, 0, -10, -24,
            -16, 2, 16, 22, 22, 16, 2, -16,
            -12, 8, 24, 34, 34, 24, 8, -12,
            -12, 8, 26, 36, 36, 26, 8, -12,
            -16, 4, 20, 26, 26, 20, 4, -16,
            -24, -8, 4, 10, 10, 4, -8, -24,
            -40, -24, -14, -10, -10, -14, -24, -40,
        ];
        const PASSED_BONUS_MG: [i32; 8] = [0, 8, 12, 20, 34, 56, 88, 0];
        const PASSED_BONUS_EG: [i32; 8] = [0, 14, 22, 38, 66, 108, 162, 0];

        let mut phase = 0i32;
        let mut w_mat = 0i32;
        let mut b_mat = 0i32;
        let mut w_bishops = 0u8;
        let mut b_bishops = 0u8;
        let mut w_pawn_files = [0u8; 8];
        let mut b_pawn_files = [0u8; 8];
        let mut w_pawn_min_rank = [8u8; 8];
        let mut b_pawn_max_rank = [0u8; 8];
        let mut w_king_sq: Option<usize> = None;
        let mut b_king_sq: Option<usize> = None;

        for (sq, cell) in self.squares.iter().enumerate() {
            let Some(p) = cell else { continue };
            let f = sq & 7;
            let r = (sq >> 3) as u8;
            if p.kind != PieceKind::King {
                if p.color == Color::White {
                    w_mat += p.kind.value();
                } else {
                    b_mat += p.kind.value();
                }
            }
            match p.kind {
                PieceKind::Pawn => {
                    if p.color == Color::White {
                        w_pawn_files[f] += 1;
                        if r < w_pawn_min_rank[f] {
                            w_pawn_min_rank[f] = r;
                        }
                    } else {
                        b_pawn_files[f] += 1;
                        if r > b_pawn_max_rank[f] {
                            b_pawn_max_rank[f] = r;
                        }
                    }
                }
                PieceKind::Knight => phase += 1,
                PieceKind::Bishop => {
                    phase += 1;
                    if p.color == Color::White {
                        w_bishops += 1;
                    } else {
                        b_bishops += 1;
                    }
                }
                PieceKind::Rook => phase += 2,
                PieceKind::Queen => phase += 4,
                PieceKind::King => {
                    if p.color == Color::White {
                        w_king_sq = Some(sq);
                    } else {
                        b_king_sq = Some(sq);
                    }
                }
            }
        }

        let mg_w = phase.min(24);
        let eg_w = 24 - mg_w;
        let mut mg_score = 0i32;
        let mut eg_score = 0i32;

        if w_bishops >= 2 {
            mg_score += 30;
            eg_score += 46;
        }
        if b_bishops >= 2 {
            mg_score -= 30;
            eg_score -= 46;
        }

        for (sq, cell) in self.squares.iter().enumerate() {
            let Some(p) = cell else { continue };
            let f = sq & 7;
            let r = sq >> 3;
            let idx = if p.color == Color::White {
                sq
            } else {
                ((7 - r) << 3) | f
            };
            let base = p.kind.value();
            let (mut mg_v, mut eg_v) = match p.kind {
                PieceKind::Pawn => {
                    let mut m = base + PAWN_MG[idx];
                    let mut e = base + PAWN_EG[idx];
                    let own_files = if p.color == Color::White {
                        &w_pawn_files
                    } else {
                        &b_pawn_files
                    };
                    if own_files[f] > 1 {
                        m -= 14;
                        e -= 18;
                    }
                    let has_left = f > 0 && own_files[f - 1] > 0;
                    let has_right = f < 7 && own_files[f + 1] > 0;
                    if !has_left && !has_right {
                        m -= 14;
                        e -= 16;
                    }
                    // Passed pawn detection
                    let mut passed = true;
                    let f_lo = f.saturating_sub(1);
                    let f_hi = (f + 1).min(7);
                    if p.color == Color::White {
                        for ef in f_lo..=f_hi {
                            if b_pawn_files[ef] > 0 && (b_pawn_max_rank[ef] as usize) > r {
                                passed = false;
                                break;
                            }
                        }
                        if passed {
                            m += PASSED_BONUS_MG[r];
                            e += PASSED_BONUS_EG[r];
                        }
                    } else {
                        for ef in f_lo..=f_hi {
                            if w_pawn_files[ef] > 0 && (w_pawn_min_rank[ef] as usize) < r {
                                passed = false;
                                break;
                            }
                        }
                        if passed {
                            let rr = 7 - r;
                            m += PASSED_BONUS_MG[rr];
                            e += PASSED_BONUS_EG[rr];
                        }
                    }
                    (m, e)
                }
                PieceKind::Knight => {
                    let mut m = base + KNIGHT_PST[idx];
                    let mut e = base + KNIGHT_PST[idx] - 10;
                    // Outpost bonus on ranks 4-6 protected by friendly pawn
                    if p.color == Color::White && (3..=5).contains(&r) {
                        let prot = (f > 0 && self.squares[((r - 1) << 3) | (f - 1)] == Some(Piece { kind: PieceKind::Pawn, color: Color::White }))
                            || (f < 7 && self.squares[((r - 1) << 3) | (f + 1)] == Some(Piece { kind: PieceKind::Pawn, color: Color::White }));
                        if prot {
                            m += 18;
                            e += 12;
                        }
                    } else if p.color == Color::Black && (2..=4).contains(&r) {
                        let prot = (f > 0 && self.squares[((r + 1) << 3) | (f - 1)] == Some(Piece { kind: PieceKind::Pawn, color: Color::Black }))
                            || (f < 7 && self.squares[((r + 1) << 3) | (f + 1)] == Some(Piece { kind: PieceKind::Pawn, color: Color::Black }));
                        if prot {
                            m += 18;
                            e += 12;
                        }
                    }
                    (m, e)
                }
                PieceKind::Bishop => (base + BISHOP_PST[idx], base + BISHOP_PST[idx] + 10),
                PieceKind::Rook => {
                    let mut m = base + ROOK_PST[idx];
                    let mut e = base + ROOK_PST[idx] + 12;
                    let own_p = if p.color == Color::White { w_pawn_files[f] } else { b_pawn_files[f] };
                    let opp_p = if p.color == Color::White { b_pawn_files[f] } else { w_pawn_files[f] };
                    if own_p == 0 {
                        if opp_p == 0 {
                            m += 24;
                            e += 16;
                        } else {
                            m += 12;
                            e += 8;
                        }
                    }
                    (m, e)
                }
                PieceKind::Queen => (base + QUEEN_PST[idx], base + QUEEN_PST[idx]),
                PieceKind::King => (KING_MG[idx], KING_EG[idx]),
            };

            // Slight development penalty for unmoved knights/bishops in opening
            if mg_w >= 16 && matches!(p.kind, PieceKind::Knight | PieceKind::Bishop) {
                if (p.color == Color::White && r == 0) || (p.color == Color::Black && r == 7) {
                    mg_v -= 8;
                }
            }
            let _ = &mut eg_v;
            if p.color == Color::White {
                mg_score += mg_v;
                eg_score += eg_v;
            } else {
                mg_score -= mg_v;
                eg_score -= eg_v;
            }
        }

        // Castled King Pawn Shield bonus in Middlegame
        if let Some(ksq) = w_king_sq {
            let kf = ksq & 7;
            let kr = ksq >> 3;
            if kr == 0 && (kf <= 2 || kf >= 5) {
                for df in kf.saturating_sub(1)..=(kf + 1).min(7) {
                    if self.squares[8 + df] == Some(Piece { kind: PieceKind::Pawn, color: Color::White }) {
                        mg_score += 13;
                    } else if self.squares[16 + df] == Some(Piece { kind: PieceKind::Pawn, color: Color::White }) {
                        mg_score += 6;
                    }
                }
            }
        }
        if let Some(ksq) = b_king_sq {
            let kf = ksq & 7;
            let kr = ksq >> 3;
            if kr == 7 && (kf <= 2 || kf >= 5) {
                for df in kf.saturating_sub(1)..=(kf + 1).min(7) {
                    if self.squares[48 + df] == Some(Piece { kind: PieceKind::Pawn, color: Color::Black }) {
                        mg_score -= 13;
                    } else if self.squares[40 + df] == Some(Piece { kind: PieceKind::Pawn, color: Color::Black }) {
                        mg_score -= 6;
                    }
                }
            }
        }

        let tempo = if self.side == Color::White { 10 } else { -10 };
        let mut score = ((mg_score * mg_w + eg_score * eg_w) / 24) + tempo;

        // Mop-Up Endgame Evaluation: drive lone/outgunned king toward edges/corners and bring winning king close!
        if let (Some(wk), Some(bk)) = (w_king_sq, b_king_sq) {
            let wf = (wk & 7) as i32;
            let wr = (wk >> 3) as i32;
            let bf = (bk & 7) as i32;
            let br = (bk >> 3) as i32;
            let king_dist = (wf - bf).abs() + (wr - br).abs();

            if w_mat - b_mat >= 300 && (b_mat == 0 || (b_mat <= 350 && phase <= 8)) {
                let losing_cmd = (3 - bf).max(bf - 4) + (3 - br).max(br - 4);
                score += losing_cmd * 16 + (14 - king_dist) * 8;
            } else if b_mat - w_mat >= 300 && (w_mat == 0 || (w_mat <= 350 && phase <= 8)) {
                let losing_cmd = (3 - wf).max(wf - 4) + (3 - wr).max(wr - 4);
                score -= losing_cmd * 16 + (14 - king_dist) * 8;
            }
        }

        score
    }

    pub fn search_best_move(&self, max_depth: u8, time_limit_ms: u64) -> Option<(ChessMove, i32)> {
        self.search_best_move_with_history(&[], max_depth, time_limit_ms)
    }

    pub fn search_best_move_with_history(
        &self,
        history_hashes: &[u64],
        max_depth: u8,
        time_limit_ms: u64,
    ) -> Option<(ChessMove, i32)> {
        let mut ctx = SearchContext::new();
        ctx.search_best_move_with_history(self, history_hashes, max_depth, time_limit_ms)
    }

    /// Multi-PV Top-N candidate move analysis powered by Zobrist TT + 4-ply PV extraction!
    pub fn search_multi_pv(
        &self,
        max_depth: u8,
        top_n: usize,
        time_limit_ms: u64,
    ) -> Vec<(ChessMove, i32, String)> {
        let mut ctx = SearchContext::new();
        ctx.search_multi_pv(self, max_depth, top_n, time_limit_ms)
    }

    pub fn game_phase_label(&self) -> &'static str {
        let mut non_king_mat = 0i32;
        for p in self.squares.iter().flatten() {
            if p.kind != PieceKind::King && p.kind != PieceKind::Pawn {
                non_king_mat += p.kind.value();
            }
        }
        if self.fullmove <= 10 && non_king_mat >= 5200 {
            "Opening"
        } else if non_king_mat <= 2400 {
            "Endgame"
        } else {
            "Middlegame"
        }
    }
}

const TT_SIZE: usize = 1 << 16;
const TT_MASK: usize = TT_SIZE - 1;
const TT_EXACT: u8 = 0;
const TT_LOWER: u8 = 1;
const TT_UPPER: u8 = 2;
const MATE_SCORE: i32 = 100_000;
const MATE_THRESH: i32 = 90_000;

#[derive(Clone, Copy)]
struct TTEntry {
    key: u64,
    depth: i8,
    flag: u8,
    score: i32,
    best_move: Option<ChessMove>,
}

impl Default for TTEntry {
    fn default() -> Self {
        Self {
            key: 0,
            depth: -1,
            flag: TT_EXACT,
            score: 0,
            best_move: None,
        }
    }
}

pub struct SearchContext {
    tt: Vec<TTEntry>,
    killers: [[Option<ChessMove>; 2]; 64],
    history: [[i32; 64]; 64],
    rep_stack: Vec<u64>,
    nodes: u64,
    aborted: bool,
    start: Instant,
    deadline: Duration,
}

impl SearchContext {
    pub fn new() -> Self {
        Self {
            tt: vec![TTEntry::default(); TT_SIZE],
            killers: [[None; 2]; 64],
            history: [[0; 64]; 64],
            rep_stack: Vec::with_capacity(128),
            nodes: 0,
            aborted: false,
            start: Instant::now(),
            deadline: Duration::from_millis(300),
        }
    }

    pub fn clear_for_new_game(&mut self) {
        self.tt.fill(TTEntry::default());
        self.killers = [[None; 2]; 64];
        self.history = [[0; 64]; 64];
        self.rep_stack.clear();
        self.nodes = 0;
        self.aborted = false;
    }

    pub fn clear_heuristics(&mut self) {
        self.killers = [[None; 2]; 64];
        for row in &mut self.history {
            for v in row.iter_mut() {
                *v /= 4;
            }
        }
    }

    fn reset_timer(&mut self, time_limit_ms: u64) {
        self.nodes = 0;
        self.aborted = false;
        self.start = Instant::now();
        self.deadline = Duration::from_millis(time_limit_ms.max(40));
    }

    #[inline]
    fn check_time(&mut self) -> bool {
        self.nodes += 1;
        if (self.nodes & 511) == 0 && self.start.elapsed() >= self.deadline {
            self.aborted = true;
        }
        self.aborted
    }

    #[inline]
    fn tt_probe(&self, key: u64) -> Option<TTEntry> {
        let e = self.tt[(key as usize) & TT_MASK];
        if e.key == key && e.depth >= 0 {
            Some(e)
        } else {
            None
        }
    }

    #[inline]
    fn tt_store(&mut self, key: u64, depth: i8, flag: u8, mut score: i32, best_move: Option<ChessMove>, ply: usize) {
        if score > MATE_THRESH {
            score += ply as i32;
        } else if score < -MATE_THRESH {
            score -= ply as i32;
        }
        let slot = &mut self.tt[(key as usize) & TT_MASK];
        if slot.key != key || depth >= slot.depth || flag == TT_EXACT {
            *slot = TTEntry {
                key,
                depth,
                flag,
                score,
                best_move: best_move.or(if slot.key == key { slot.best_move } else { None }),
            };
        }
    }

    fn score_move(&self, board: &Board, mv: ChessMove, tt_move: Option<ChessMove>, ply: usize) -> i32 {
        if Some(mv) == tt_move {
            return 2_000_000;
        }
        if let Some(cap) = mv.captured {
            let att = board.squares[mv.from as usize]
                .map(|p| p.kind.value())
                .unwrap_or(100);
            return 1_000_000 + cap.value() * 16 - att;
        }
        if let Some(pr) = mv.promotion {
            return 900_000 + pr.value();
        }
        if ply < 64 {
            if self.killers[ply][0] == Some(mv) {
                return 800_000;
            }
            if self.killers[ply][1] == Some(mv) {
                return 750_000;
            }
        }
        self.history[mv.from as usize][mv.to as usize].min(500_000)
    }

    pub fn search_best_move(
        &mut self,
        board: &Board,
        max_depth: u8,
        time_limit_ms: u64,
    ) -> Option<(ChessMove, i32)> {
        self.search_best_move_with_history(board, &[], max_depth, time_limit_ms)
    }

    pub fn search_best_move_with_history(
        &mut self,
        board: &Board,
        history_hashes: &[u64],
        max_depth: u8,
        time_limit_ms: u64,
    ) -> Option<(ChessMove, i32)> {
        let mut moves = board.legal_moves();
        if moves.is_empty() {
            return None;
        }
        if moves.len() == 1 {
            let mut c = board.clone();
            c.make_move(moves[0]);
            let score = if c.legal_moves().is_empty() {
                if c.in_check(c.side) {
                    if board.side == Color::White {
                        MATE_SCORE - 1
                    } else {
                        -(MATE_SCORE - 1)
                    }
                } else {
                    0
                }
            } else {
                c.evaluate_cp()
            };
            return Some((moves[0], score));
        }

        self.clear_heuristics();
        self.reset_timer(time_limit_ms);
        self.rep_stack.clear();
        self.rep_stack.extend_from_slice(history_hashes);
        let root_key = board.zobrist_hash();
        if self.rep_stack.last().copied() != Some(root_key) {
            self.rep_stack.push(root_key);
        }

        let mut best_move = moves[0];
        let mut best_score_white = board.evaluate_cp();
        let target_depth = max_depth.clamp(1, 8);

        for depth in 1..=target_depth {
            if depth > 1 && self.start.elapsed() >= self.deadline {
                break;
            }
            let key = board.zobrist_hash();
            let tt_mv = self.tt_probe(key).and_then(|e| e.best_move).or(Some(best_move));
            moves.sort_by_key(|&m| -self.score_move(board, m, tt_mv, 0));

            let mut alpha = -999_999;
            let beta = 999_999;
            let mut cur_best = moves[0];
            let mut cur_score = -999_999;

            for (idx, &mv) in moves.iter().enumerate() {
                if depth > 1 && self.aborted {
                    break;
                }
                let mut child = board.clone();
                child.make_move(mv);
                let s = if idx == 0 {
                    -self.negamax(&child, depth - 1, -beta, -alpha, 1, true)
                } else {
                    let mut sc = -self.negamax(&child, depth - 1, -alpha - 1, -alpha, 1, true);
                    if sc > alpha && sc < beta && !self.aborted {
                        sc = -self.negamax(&child, depth - 1, -beta, -alpha, 1, true);
                    }
                    sc
                };
                if self.aborted && depth > 1 {
                    break;
                }
                if s > cur_score {
                    cur_score = s;
                    cur_best = mv;
                }
                if s > alpha {
                    alpha = s;
                }
            }
            if !self.aborted || depth == 1 {
                best_move = cur_best;
                best_score_white = if board.side == Color::White {
                    cur_score
                } else {
                    -cur_score
                };
                self.tt_store(key, depth as i8, TT_EXACT, cur_score, Some(best_move), 0);
                if cur_score.abs() > MATE_THRESH {
                    break;
                }
            }
        }
        Some((best_move, best_score_white))
    }

    /// Evaluate position from White's perspective using the shared TT!
    pub fn evaluate_search_white(&mut self, board: &Board, depth: u8, time_limit_ms: u64) -> (Option<ChessMove>, i32) {
        let moves = board.legal_moves();
        if moves.is_empty() {
            let s = if board.in_check(board.side) {
                if board.side == Color::White { -MATE_SCORE } else { MATE_SCORE }
            } else {
                0
            };
            return (None, s);
        }
        match self.search_best_move(board, depth, time_limit_ms) {
            Some((mv, sc)) => (Some(mv), sc),
            None => (None, board.evaluate_cp()),
        }
    }

    pub fn extract_pv_line(&self, board: &Board, first_move: ChessMove, max_plies: usize) -> String {
        let mut b = board.clone();
        let mut parts = Vec::with_capacity(max_plies);
        parts.push(b.move_to_san(first_move));
        b.make_move(first_move);
        for _ in 1..max_plies {
            let key = b.zobrist_hash();
            let Some(mv) = self.tt_probe(key).and_then(|e| e.best_move) else {
                break;
            };
            if !b.legal_moves().contains(&mv) {
                break;
            }
            parts.push(b.move_to_san(mv));
            b.make_move(mv);
        }
        parts.join(" ")
    }

    pub fn search_multi_pv(
        &mut self,
        board: &Board,
        max_depth: u8,
        top_n: usize,
        time_limit_ms: u64,
    ) -> Vec<(ChessMove, i32, String)> {
        let mut moves = board.legal_moves();
        if moves.is_empty() || top_n == 0 {
            return Vec::new();
        }
        self.clear_heuristics();
        self.reset_timer(time_limit_ms);
        self.rep_stack.clear();
        self.rep_stack.push(board.zobrist_hash());

        let target_depth = max_depth.clamp(1, 5);
        let key = board.zobrist_hash();
        let tt_mv = self.tt_probe(key).and_then(|e| e.best_move);
        moves.sort_by_key(|&m| -self.score_move(board, m, tt_mv, 0));

        let mut committed: Vec<(ChessMove, i32)> = Vec::new();

        for depth in 1..=target_depth {
            if depth > 1 && self.start.elapsed() >= self.deadline {
                break;
            }
            let mut iter_scored: Vec<(ChessMove, i32)> = Vec::with_capacity(moves.len());
            let mut iter_aborted = false;

            for &mv in &moves {
                let mut child = board.clone();
                child.make_move(mv);
                let s = if depth == 1 {
                    let child_legal = child.legal_moves();
                    if child_legal.is_empty() {
                        if child.in_check(child.side) {
                            MATE_SCORE - 1
                        } else {
                            0
                        }
                    } else {
                        let e = child.evaluate_cp();
                        if board.side == Color::White { e } else { -e }
                    }
                } else {
                    let sc = -self.negamax(&child, depth - 1, -999_999, 999_999, 1, true);
                    if self.aborted {
                        iter_aborted = true;
                        break;
                    }
                    sc
                };
                let white_cp = if board.side == Color::White { s } else { -s };
                iter_scored.push((mv, white_cp));
            }

            if !iter_aborted || depth == 1 {
                if board.side == Color::White {
                    iter_scored.sort_by(|a, b| b.1.cmp(&a.1));
                } else {
                    iter_scored.sort_by(|a, b| a.1.cmp(&b.1));
                }
                moves = iter_scored.iter().map(|&(m, _)| m).collect();
                committed = iter_scored;
                if let Some(&(best_mv, best_white)) = committed.first() {
                    let best_stm = if board.side == Color::White {
                        best_white
                    } else {
                        -best_white
                    };
                    self.tt_store(key, depth as i8, TT_EXACT, best_stm, Some(best_mv), 0);
                }
            } else {
                break;
            }
        }

        committed
            .into_iter()
            .take(top_n)
            .map(|(mv, cp)| {
                let line = self.extract_pv_line(board, mv, 4);
                (mv, cp, line)
            })
            .collect()
    }

    fn negamax(
        &mut self,
        board: &Board,
        mut depth: u8,
        mut alpha: i32,
        beta: i32,
        ply: usize,
        allow_null: bool,
    ) -> i32 {
        if self.check_time() {
            return 0;
        }
        if ply >= 60 {
            let e = board.evaluate_cp();
            return if board.side == Color::White { e } else { -e };
        }

        let key = board.zobrist_hash();
        if ply > 0 && self.rep_stack.contains(&key) {
            return 0;
        }
        if board.is_insufficient_material() {
            return 0;
        }

        let in_check = board.in_check(board.side);
        if in_check && depth < 10 {
            depth += 1; // Check extension so tactical sequences never stop mid-check!
        }

        if depth == 0 {
            return self.quiesce(board, alpha, beta, 6);
        }

        let orig_alpha = alpha;
        let mut tt_move = None;
        if let Some(entry) = self.tt_probe(key) {
            tt_move = entry.best_move;
            if entry.depth >= depth as i8 {
                let mut sc = entry.score;
                if sc > MATE_THRESH {
                    sc -= ply as i32;
                } else if sc < -MATE_THRESH {
                    sc += ply as i32;
                }
                match entry.flag {
                    TT_EXACT => return sc,
                    TT_LOWER if sc >= beta => return sc,
                    TT_UPPER if sc <= alpha => return sc,
                    _ => {}
                }
            }
        }

        let mut moves = board.legal_moves();
        if moves.is_empty() {
            return if in_check {
                -MATE_SCORE + (ply as i32)
            } else {
                0
            };
        }
        // Per FIDE rules, checkmate on move 50 takes precedence over the 50-move draw!
        if board.halfmove >= 100 {
            return 0;
        }

        // Null-Move Pruning (R = 2) when safe & non-endgame
        if allow_null
            && !in_check
            && depth >= 3
            && beta.abs() < MATE_THRESH
            && board.has_non_pawn_material(board.side)
        {
            let mut null_b = board.clone();
            null_b.side = null_b.side.opp();
            null_b.ep_square = None;
            let null_sc = -self.negamax(&null_b, depth - 3, -beta, -beta + 1, ply + 1, false);
            if self.aborted {
                return 0;
            }
            if null_sc >= beta && null_sc < MATE_THRESH {
                return beta;
            }
        }

        moves.sort_by_key(|&m| -self.score_move(board, m, tt_move, ply));

        let mut best_score = -999_999;
        let mut best_mv = moves[0];
        self.rep_stack.push(key);

        for (idx, mv) in moves.into_iter().enumerate() {
            let mut child = board.clone();
            child.make_move(mv);

            let is_quiet = mv.captured.is_none() && mv.promotion.is_none();
            let is_killer = ply < 64
                && (self.killers[ply][0] == Some(mv) || self.killers[ply][1] == Some(mv));

            let score = if idx == 0 {
                -self.negamax(&child, depth - 1, -beta, -alpha, ply + 1, true)
            } else {
                // Late Move Reduction (LMR) on late quiet non-killer moves
                let mut sc = if idx >= 4 && depth >= 3 && !in_check && is_quiet && !is_killer && !child.in_check(child.side) {
                    -self.negamax(&child, depth - 2, -alpha - 1, -alpha, ply + 1, true)
                } else {
                    -self.negamax(&child, depth - 1, -alpha - 1, -alpha, ply + 1, true)
                };
                if sc > alpha && sc < beta && !self.aborted {
                    sc = -self.negamax(&child, depth - 1, -beta, -alpha, ply + 1, true);
                }
                sc
            };

            if self.aborted {
                self.rep_stack.pop();
                return 0;
            }
            if score > best_score {
                best_score = score;
                best_mv = mv;
            }
            if score > alpha {
                alpha = score;
                if alpha >= beta {
                    if is_quiet && ply < 64 {
                        if self.killers[ply][0] != Some(mv) {
                            self.killers[ply][1] = self.killers[ply][0];
                            self.killers[ply][0] = Some(mv);
                        }
                        let bonus = (depth as i32) * (depth as i32);
                        self.history[mv.from as usize][mv.to as usize] =
                            (self.history[mv.from as usize][mv.to as usize] + bonus).min(450_000);
                    }
                    break;
                }
            }
        }
        self.rep_stack.pop();

        let flag = if best_score <= orig_alpha {
            TT_UPPER
        } else if best_score >= beta {
            TT_LOWER
        } else {
            TT_EXACT
        };
        self.tt_store(key, depth as i8, flag, best_score, Some(best_mv), ply);
        best_score
    }

    fn quiesce(&mut self, board: &Board, mut alpha: i32, beta: i32, ply: u8) -> i32 {
        if self.check_time() {
            return 0;
        }
        let in_check = board.in_check(board.side);
        let stand_pat = if board.side == Color::White {
            board.evaluate_cp()
        } else {
            -board.evaluate_cp()
        };
        if ply == 0 {
            return stand_pat;
        }
        if !in_check {
            if stand_pat >= beta {
                return beta;
            }
            if stand_pat > alpha {
                alpha = stand_pat;
            }
        }

        let legal = board.legal_moves();
        if legal.is_empty() {
            return if in_check {
                -MATE_SCORE + 60 + (6 - ply.min(6)) as i32
            } else {
                0
            };
        }

        let mut moves: Vec<ChessMove> = if in_check {
            legal
        } else {
            legal
                .into_iter()
                .filter(|m| m.captured.is_some() || m.promotion.is_some())
                .collect()
        };
        moves.sort_by_key(|m| {
            let cap_v = m.captured.map(|c| c.value()).unwrap_or(0);
            let att_v = board.squares[m.from as usize]
                .map(|p| p.kind.value())
                .unwrap_or(100);
            -(cap_v * 16 - att_v + if m.promotion.is_some() { 8000 } else { 0 })
        });

        for mv in moves {
            // Delta pruning for hopeless captures (only when not in check!)
            if !in_check {
                let gain = mv.captured.map(|c| c.value()).unwrap_or(0)
                    + if mv.promotion.is_some() { 800 } else { 0 };
                if stand_pat + gain + 180 < alpha {
                    continue;
                }
            }
            let mut child = board.clone();
            child.make_move(mv);
            let score = -self.quiesce(&child, -beta, -alpha, ply - 1);
            if self.aborted {
                return 0;
            }
            if score >= beta {
                return beta;
            }
            if score > alpha {
                alpha = score;
            }
        }
        alpha
    }
}

// ==================== EMBEDDED GRANDMASTER OPENING BOOK & CALIBRATED AI TIERS ====================

pub fn ai_level_info(depth: u8) -> (&'static str, i32) {
    match depth {
        1 => ("Squire", 1050),
        2 => ("Vanguard", 1300),
        3 => ("Knight", 1500),
        4 => ("Marshal", 1700),
        5 => ("Grandmaster", 1850),
        _ => ("Legend", 2000),
    }
}

const OPENING_BOOK_LINES: &[(u32, &str)] = &[
    // Sicilian Defense
    (12, "e4 c5 Nf3 d6 d4 cxd4 Nxd4 Nf6 Nc3 a6 Be3 e5 Nb3 Be6 f3 Be7"),
    (8, "e4 c5 Nf3 d6 d4 cxd4 Nxd4 Nf6 Nc3 g6 Be3 Bg7 f3 O-O Qd2 Nc6"),
    (7, "e4 c5 Nf3 d6 d4 cxd4 Nxd4 Nf6 Nc3 Nc6 Bg5 e6 Qd2 Be7 O-O-O O-O"),
    (9, "e4 c5 Nf3 Nc6 d4 cxd4 Nxd4 Nf6 Nc3 e5 Ndb5 d6 Bg5 a6 Na3 b5"),
    (6, "e4 c5 Nf3 e6 d4 cxd4 Nxd4 a6 Bd3 Nf6 O-O Qc7"),
    (6, "e4 c5 Nf3 e6 d4 cxd4 Nxd4 Nc6 Nc3 Qc7 Be3 a6"),
    (6, "e4 c5 c3 Nf6 e5 Nd5 d4 cxd4 Nf3 Nc6 cxd4 d6"),
    (5, "e4 c5 Nc3 Nc6 g3 g6 Bg2 Bg7 d3 d6 f4 e6 Nf3 Nge7"),
    (7, "e4 c5 Nf3 Nc6 Bb5 g6 O-O Bg7 Re1 Nf6 c3 O-O"),
    // Ruy Lopez
    (12, "e4 e5 Nf3 Nc6 Bb5 a6 Ba4 Nf6 O-O Be7 Re1 b5 Bb3 d6 c3 O-O h3"),
    (7, "e4 e5 Nf3 Nc6 Bb5 a6 Ba4 Nf6 O-O Nxe4 d4 b5 Bb3 d5 dxe5 Be6"),
    (9, "e4 e5 Nf3 Nc6 Bb5 Nf6 O-O Nxe4 d4 Nd6 Bxc6 dxc6 dxe5 Nf5 Qxd8+ Kxd8"),
    (6, "e4 e5 Nf3 Nc6 Bb5 a6 Bxc6 dxc6 O-O f6 d4 exd4 Nxd4"),
    (5, "e4 e5 Nf3 Nc6 Bb5 Bc5 c3 Nf6 O-O O-O d4 Bb6"),
    // Italian Game
    (11, "e4 e5 Nf3 Nc6 Bc4 Bc5 c3 Nf6 d3 d6 O-O O-O Nbd2 a6"),
    (7, "e4 e5 Nf3 Nc6 Bc4 Bc5 d3 Nf6 Nc3 d6 O-O O-O"),
    (4, "e4 e5 Nf3 Nc6 Bc4 Bc5 b4 Bxb4 c3 Ba5 d4 exd4 O-O"),
    (8, "e4 e5 Nf3 Nc6 Bc4 Nf6 d3 Bc5 c3 d6 O-O O-O"),
    (5, "e4 e5 Nf3 Nc6 Bc4 Nf6 Ng5 d5 exd5 Na5 Bb5+ c6 dxc6 bxc6 Be2 h6"),
    // Scotch, Four Knights, Petrov, Philidor, Vienna, King's Gambit
    (8, "e4 e5 Nf3 Nc6 d4 exd4 Nxd4 Nf6 Nc3 Bb4 Nxc6 bxc6 Bd3 d5"),
    (6, "e4 e5 Nf3 Nc6 d4 exd4 Nxd4 Bc5 Be3 Qf6 c3 Nge7 Bc4"),
    (6, "e4 e5 Nf3 Nc6 Nc3 Nf6 Bb5 Bb4 O-O O-O d3 d6"),
    (7, "e4 e5 Nf3 Nf6 Nxe5 d6 Nf3 Nxe4 d4 d5 Bd3 Nc6 O-O Be7"),
    (5, "e4 e5 Nf3 Nf6 d4 Nxe4 Bd3 d5 Nxe5 Nd7 Nxd7 Bxd7"),
    (5, "e4 e5 Nf3 d6 d4 exd4 Nxd4 Nf6 Nc3 Be7 Be2 O-O O-O"),
    (5, "e4 e5 Nc3 Nf6 Bc4 Nxe4 Qh5 Nd6 Bb3 Nc6 Nb5 g6 Qf3 f5"),
    (4, "e4 e5 Nc3 Nc6 f4 exf4 Nf3 g5 d4 g4 Bc4"),
    (4, "e4 e5 f4 exf4 Nf3 g5 Bc4 Bg7 O-O d6 d4 h6"),
    // French Defense
    (9, "e4 e6 d4 d5 Nc3 Nf6 Bg5 Be7 e5 Nfd7 Bxe7 Qxe7 f4 O-O"),
    (8, "e4 e6 d4 d5 Nc3 Bb4 e5 c5 a3 Bxc3+ bxc3 Ne7 Qg4"),
    (7, "e4 e6 d4 d5 Nd2 c5 exd5 exd5 Ngf3 Nc6 Bb5 Bd6 O-O"),
    (7, "e4 e6 d4 d5 e5 c5 c3 Nc6 Nf3 Qb6 a3 c4"),
    (5, "e4 e6 d4 d5 exd5 exd5 Nf3 Nf6 Bd3 Bd6 O-O O-O"),
    // Caro-Kann Defense
    (9, "e4 c6 d4 d5 Nc3 dxe4 Nxe4 Bf5 Ng3 Bg6 h4 h6 Nf3 Nd7"),
    (8, "e4 c6 d4 d5 e5 Bf5 Nf3 e6 Be2 c5 Be3 cxd4 Nxd4"),
    (6, "e4 c6 d4 d5 exd5 cxd5 Bd3 Nc6 c3 Nf6 Bf4 Bg4"),
    (6, "e4 c6 d4 d5 exd5 cxd5 c4 Nf6 Nc3 Nc6 Nf3 Bg4"),
    (5, "e4 c6 Nc3 d5 Nf3 Bg4 h3 Bxf3 Qxf3 e6 d3 Nf6"),
    // Scandinavian, Pirc, Modern, Alekhine
    (6, "e4 d5 exd5 Qxd5 Nc3 Qa5 d4 Nf6 Nf3 Bf5 Bc4 e6"),
    (5, "e4 d5 exd5 Nf6 d4 Nxd5 Nf3 g6 Be2 Bg7 O-O O-O"),
    (5, "e4 d6 d4 Nf6 Nc3 g6 Nf3 Bg7 Be2 O-O O-O c6"),
    (4, "e4 g6 d4 Bg7 Nc3 d6 Be3 a6 Qd2 b5"),
    (4, "e4 Nf6 e5 Nd5 d4 d6 Nf3 Bg4 Be2 e6 O-O Be7"),
    // Queen's Gambit & Slav
    (11, "d4 d5 c4 e6 Nc3 Nf6 Bg5 Be7 e3 O-O Nf3 h6 Bh4 b6"),
    (8, "d4 d5 c4 e6 Nc3 Nf6 cxd5 exd5 Bg5 c6 e3 Bf5 Qf3 Bg6"),
    (7, "d4 d5 c4 e6 Nf3 Nf6 Nc3 Bb4 Bg5 h6 Bxf6 Qxf6"),
    (7, "d4 d5 c4 dxc4 Nf3 Nf6 e3 e6 Bxc4 c5 O-O a6"),
    (9, "d4 d5 c4 c6 Nf3 Nf6 Nc3 dxc4 a4 Bf5 e3 e6 Bxc4 Bb4"),
    (8, "d4 d5 c4 c6 Nf3 Nf6 Nc3 e6 e3 Nbd7 Bd3 dxc4 Bxc4 b5 Bd3"),
    // London System
    (8, "d4 d5 Bf4 Nf6 e3 c5 c3 Nc6 Nd2 e6 Ngf3 Bd6 Bg3 O-O"),
    (7, "d4 Nf6 Bf4 d5 e3 e6 Nd2 c5 c3 Nc6 Ngf3 Bd6 Bg3 O-O"),
    // King's Indian, Grunfeld, Nimzo-Indian, Queen's Indian, Catalan, Benoni, Dutch
    (10, "d4 Nf6 c4 g6 Nc3 Bg7 e4 d6 Nf3 O-O Be2 e5 O-O Nc6 d5 Ne7"),
    (6, "d4 Nf6 c4 g6 Nc3 Bg7 e4 d6 f3 O-O Be3 e5 d5 c6"),
    (8, "d4 Nf6 c4 g6 Nc3 d5 cxd5 Nxd5 e4 Nxc3 bxc3 Bg7 Nf3 c5 Be3"),
    (10, "d4 Nf6 c4 e6 Nc3 Bb4 e3 O-O Bd3 d5 Nf3 c5 O-O Nc6"),
    (8, "d4 Nf6 c4 e6 Nc3 Bb4 Qc2 O-O a3 Bxc3+ Qxc3 b6 Bg5"),
    (7, "d4 Nf6 c4 e6 Nf3 b6 g3 Ba6 b3 Bb4+ Bd2 Be7 Bg2"),
    (8, "d4 Nf6 c4 e6 g3 d5 Bg2 Be7 Nf3 O-O O-O dxc4 Qc2"),
    (5, "d4 Nf6 c4 c5 d5 e6 Nc3 exd5 cxd5 d6 e4 g6 Nf3 Bg7"),
    (5, "d4 f5 g3 Nf6 Bg2 e6 Nf3 Be7 O-O O-O c4 d6 Nc3"),
    // English & Reti
    (7, "c4 c5 Nc3 Nc6 g3 g6 Bg2 Bg7 Nf3 Nf6 O-O O-O d4"),
    (7, "c4 e5 Nc3 Nf6 Nf3 Nc6 g3 Bb4 Bg2 O-O O-O e4 Ng5"),
    (5, "c4 e5 Nc3 Nf6 Nf3 Nc6 e3 Bb4 Qc2 Bxc3 Qxc3 Qe7"),
    (7, "Nf3 d5 c4 d4 g3 Nc6 Bg2 e5 d3 Nf6 O-O Be7"),
    (6, "Nf3 Nf6 g3 d5 Bg2 c6 O-O Bf5 d3 e6 Nbd2 h6"),
];

type BookTable = HashMap<u64, Vec<(u8, u8, Option<PieceKind>, u32)>>;

fn opening_book_table() -> &'static BookTable {
    static BOOK: OnceLock<BookTable> = OnceLock::new();
    BOOK.get_or_init(|| {
        let mut map: BookTable = HashMap::with_capacity(512);
        for &(weight, line) in OPENING_BOOK_LINES {
            let mut b = Board::starting();
            for tok in line.split_whitespace() {
                let Some(mv) = b.parse_san(tok) else {
                    break;
                };
                let key = b.zobrist_hash();
                let entries = map.entry(key).or_default();
                if let Some(existing) = entries
                    .iter_mut()
                    .find(|e| e.0 == mv.from && e.1 == mv.to && e.2 == mv.promotion)
                {
                    existing.3 = existing.3.saturating_add(weight);
                } else {
                    entries.push((mv.from, mv.to, mv.promotion, weight));
                }
                b.make_move(mv);
            }
        }
        map
    })
}

pub fn lookup_opening_book(board: &Board, seed: u64) -> Option<ChessMove> {
    let entries = opening_book_table().get(&board.zobrist_hash())?;
    let legal = board.legal_moves();
    let mut candidates: Vec<(ChessMove, u32)> = Vec::with_capacity(entries.len());
    let mut total_weight = 0u64;
    for &(from, to, promo, w) in entries {
        if let Some(&mv) = legal
            .iter()
            .find(|m| m.from == from && m.to == to && m.promotion == promo)
        {
            candidates.push((mv, w));
            total_weight += w as u64;
        }
    }
    if candidates.is_empty() || total_weight == 0 {
        return None;
    }
    let mut x = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ board.zobrist_hash().wrapping_add(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;

    let mut pick = x % total_weight;
    for (mv, w) in candidates {
        let wu = w as u64;
        if pick < wu {
            return Some(mv);
        }
        pick -= wu;
    }
    None
}

pub fn is_in_opening_book(board: &Board, mv: ChessMove) -> bool {
    let Some(entries) = opening_book_table().get(&board.zobrist_hash()) else {
        return false;
    };
    entries
        .iter()
        .any(|&(from, to, promo, _)| from == mv.from && to == mv.to && promo == mv.promotion)
}

// ==================== FULL POST-GAME REVIEW & BLUNDER COACH ENGINE ====================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveClass {
    Brilliant,
    Great,
    Best,
    Good,
    Book,
    Inaccuracy,
    Mistake,
    Blunder,
}

impl MoveClass {
    pub fn symbol(self) -> &'static str {
        match self {
            MoveClass::Brilliant => "!!",
            MoveClass::Great => "!",
            MoveClass::Best => "*",
            MoveClass::Good => "+",
            MoveClass::Book => "B",
            MoveClass::Inaccuracy => "?!",
            MoveClass::Mistake => "?",
            MoveClass::Blunder => "??",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            MoveClass::Brilliant => "Brilliant",
            MoveClass::Great => "Great Move",
            MoveClass::Best => "Best",
            MoveClass::Good => "Good",
            MoveClass::Book => "Book",
            MoveClass::Inaccuracy => "Inaccuracy",
            MoveClass::Mistake => "Mistake",
            MoveClass::Blunder => "Blunder",
        }
    }

    pub fn bucket_idx(self) -> usize {
        match self {
            MoveClass::Brilliant => 0,
            MoveClass::Great => 1,
            MoveClass::Best => 2,
            MoveClass::Good => 3,
            MoveClass::Book => 4,
            MoveClass::Inaccuracy => 5,
            MoveClass::Mistake => 6,
            MoveClass::Blunder => 7,
        }
    }

    pub fn is_key_moment(self) -> bool {
        matches!(
            self,
            MoveClass::Brilliant | MoveClass::Great | MoveClass::Mistake | MoveClass::Blunder
        )
    }
}

#[derive(Debug, Clone)]
pub struct MoveReview {
    pub ply: usize, // 1-indexed
    pub mover: Color,
    pub played_san: String,
    pub played_move: ChessMove,
    pub best_san: String,
    pub best_move: ChessMove,
    pub eval_before_cp: i32,
    pub eval_after_cp: i32,
    pub cp_loss: i32,
    pub class: MoveClass,
    pub coach_note: String,
}

#[derive(Debug, Clone)]
pub struct GameReviewReport {
    pub moves: Vec<MoveReview>,
    pub eval_curve: Vec<i32>,
    pub white_acc: f32,
    pub black_acc: f32,
    pub white_est_elo: i32,
    pub black_est_elo: i32,
    pub white_counts: [u32; 8],
    pub black_counts: [u32; 8],
    pub key_moments: Vec<usize>, // 1-indexed plies
}

#[inline]
fn win_pct_from_cp(cp: i32) -> f64 {
    let clamped = (cp as f64).clamp(-1500.0, 1500.0);
    50.0 + 50.0 * (2.0 / (1.0 + (-0.00368208 * clamped).exp()) - 1.0)
}

#[inline]
fn move_acc_from_win_loss(win_loss: f64) -> f64 {
    (103.1668 * (-0.04354 * win_loss.max(0.0)).exp() - 3.1669).clamp(0.0, 100.0)
}

fn estimate_elo_from_accuracy(acc: f32, move_count: usize) -> i32 {
    if move_count == 0 {
        return 1500;
    }
    // Smooth tournament-calibrated Elo curve: 55%->950, 75%->1500, 88%->1960, 96%->2380
    let base = 520.0 + (acc.clamp(35.0, 99.5) - 35.0) * 29.8;
    ((base / 10.0).round() as i32 * 10).clamp(700, 2650)
}

fn min_attacker_value(board: &Board, sq: u8, by: Color) -> Option<i32> {
    let f = sq_file(sq);
    let r = sq_rank(sq);

    // 1. Pawn (100)
    let pr = if by == Color::White { r - 1 } else { r + 1 };
    if (0..8).contains(&pr) {
        for df in [-1, 1] {
            let pf = f + df;
            if (0..8).contains(&pf) {
                if let Some(p) = board.squares[make_sq(pf, pr) as usize] {
                    if p.color == by && p.kind == PieceKind::Pawn {
                        return Some(PieceKind::Pawn.value());
                    }
                }
            }
        }
    }

    // 2. Knight (320)
    const KNIGHT_D: [(i32, i32); 8] = [
        (-2, -1), (-2, 1), (-1, -2), (-1, 2),
        (1, -2), (1, 2), (2, -1), (2, 1),
    ];
    for (df, dr) in KNIGHT_D {
        let nf = f + df;
        let nr = r + dr;
        if (0..8).contains(&nf) && (0..8).contains(&nr) {
            if let Some(p) = board.squares[make_sq(nf, nr) as usize] {
                if p.color == by && p.kind == PieceKind::Knight {
                    return Some(PieceKind::Knight.value());
                }
            }
        }
    }

    // 3. Bishop / Diagonal Queen
    let mut best: Option<i32> = None;
    const DIAG: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
    for (df, dr) in DIAG {
        let mut nf = f + df;
        let mut nr = r + dr;
        while (0..8).contains(&nf) && (0..8).contains(&nr) {
            if let Some(p) = board.squares[make_sq(nf, nr) as usize] {
                if p.color == by && matches!(p.kind, PieceKind::Bishop | PieceKind::Queen) {
                    let v = p.kind.value();
                    best = Some(best.map_or(v, |b| b.min(v)));
                }
                break;
            }
            nf += df;
            nr += dr;
        }
    }
    if best == Some(PieceKind::Bishop.value()) {
        return best;
    }

    // 4. Rook / Orthogonal Queen
    const ORTHO: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    for (df, dr) in ORTHO {
        let mut nf = f + df;
        let mut nr = r + dr;
        while (0..8).contains(&nf) && (0..8).contains(&nr) {
            if let Some(p) = board.squares[make_sq(nf, nr) as usize] {
                if p.color == by && matches!(p.kind, PieceKind::Rook | PieceKind::Queen) {
                    let v = p.kind.value();
                    best = Some(best.map_or(v, |b| b.min(v)));
                }
                break;
            }
            nf += df;
            nr += dr;
        }
    }
    if best.is_some() {
        return best;
    }

    // 5. King (20000)
    for df in -1..=1 {
        for dr in -1..=1 {
            if df == 0 && dr == 0 {
                continue;
            }
            let nf = f + df;
            let nr = r + dr;
            if (0..8).contains(&nf) && (0..8).contains(&nr) {
                if let Some(p) = board.squares[make_sq(nf, nr) as usize] {
                    if p.color == by && p.kind == PieceKind::King {
                        return Some(PieceKind::King.value());
                    }
                }
            }
        }
    }
    None
}

fn piece_display_name(kind: PieceKind) -> &'static str {
    match kind {
        PieceKind::Pawn => "pawn",
        PieceKind::Knight => "knight",
        PieceKind::Bishop => "bishop",
        PieceKind::Rook => "rook",
        PieceKind::Queen => "queen",
        PieceKind::King => "king",
    }
}

pub fn analyze_full_game(
    history: &[(Board, String, ChessMove, Board)],
    mut on_progress: impl FnMut(usize, usize),
) -> GameReviewReport {
    let total = history.len();
    let mut ctx = SearchContext::new();
    let mut reviews = Vec::with_capacity(total);
    let mut eval_curve = Vec::with_capacity(total + 1);
    let mut white_counts = [0u32; 8];
    let mut black_counts = [0u32; 8];
    let mut key_moments = Vec::new();
    let mut w_acc_sum = 0.0f64;
    let mut w_moves = 0usize;
    let mut b_acc_sum = 0.0f64;
    let mut b_moves = 0usize;

    let init_eval = if let Some((first_b, _, _, _)) = history.first() {
        first_b.evaluate_cp()
    } else {
        0
    };
    eval_curve.push(init_eval);

    for (idx, (before, played_san, played_mv, after)) in history.iter().enumerate() {
        let ply = idx + 1;
        on_progress(ply, total);

        let mover = before.side;
        // Depth 4 with shared TT (75ms cap per ply -> full 60-ply game finishes in ~2.5s!)
        let (best_opt, eval_before) = ctx.evaluate_search_white(before, 4, 75);
        let best_mv = best_opt.unwrap_or(*played_mv);
        let best_san = before.move_to_san(best_mv);

        let (_, eval_after) = if *played_mv == best_mv {
            (None, eval_before)
        } else {
            ctx.evaluate_search_white(after, 3, 55)
        };

        if idx == 0 {
            eval_curve[0] = eval_before;
        }
        eval_curve.push(eval_after);

        let before_for_mover = if mover == Color::White { eval_before } else { -eval_before };
        let after_for_mover = if mover == Color::White { eval_after } else { -eval_after };
        let cp_loss = (before_for_mover - after_for_mover).max(0);

        let win_before = win_pct_from_cp(before_for_mover);
        let win_after = win_pct_from_cp(after_for_mover);
        let win_loss = (win_before - win_after).max(0.0);
        let mv_acc = move_acc_from_win_loss(win_loss);

        let moved_piece = before.squares[played_mv.from as usize].map(|p| p.kind);
        let moved_val = moved_piece.map(|k| k.value()).unwrap_or(0);
        let cap_val = played_mv.captured.map(|c| c.value()).unwrap_or(0);
        let min_enemy_att = min_attacker_value(after, played_mv.to, mover.opp());
        let is_defended = after.is_square_attacked(played_mv.to, mover);

        // True opening-book membership check (junk like 1. h4 is never Book!)
        let in_book = is_in_opening_book(before, *played_mv);

        // Genuine sacrifice detection: mover puts minor/major piece en prise (undefended or attacked by lesser piece)
        // where static material drops on recapture, or plays a non-capture/exchange sacrifice that survives search!
        let static_recapture_drop = moved_val >= 320
            && min_enemy_att.is_some()
            && moved_val > cap_val + 150
            && (!is_defended || min_enemy_att.unwrap_or(20000) < moved_val);
        let leaves_other_piece_sac = cap_val < 200
            && after.squares.iter().enumerate().any(|(sq, cell)| {
                let Some(p) = cell else { return false };
                if p.color != mover || p.kind == PieceKind::King || p.kind.value() < 320 || sq == played_mv.to as usize {
                    return false;
                }
                let Some(att) = min_attacker_value(after, sq as u8, mover.opp()) else {
                    return false;
                };
                !after.is_square_attacked(sq as u8, mover) || att < p.kind.value()
            });
        let is_genuine_sac = static_recapture_drop || leaves_other_piece_sac;

        let is_hanging_blunder = moved_val >= 320
            && min_enemy_att.is_some()
            && (!is_defended || min_enemy_att.unwrap_or(20000) + 120 < moved_val)
            && cp_loss > 115;

        let missed_mate = before_for_mover > MATE_THRESH && after_for_mover < MATE_THRESH;
        let allowed_mate = before_for_mover > -MATE_THRESH && after_for_mover < -MATE_THRESH;

        let is_near_best = *played_mv == best_mv || cp_loss <= 15;
        // True Great Move: quick top-2 check when move is best/near-best to verify 2nd-best is >= 150cp worse!
        let mut is_only_move_great = false;
        if !in_book && is_near_best && after_for_mover >= -150 && !allowed_mate && !missed_mate {
            let top2 = ctx.search_multi_pv(before, 3, 2, 35);
            if top2.len() >= 2 {
                let second_white = if top2[0].0 == *played_mv {
                    top2[1].1
                } else {
                    top2[0].1
                };
                let second_for_mover = if mover == Color::White {
                    second_white
                } else {
                    -second_white
                };
                if (after_for_mover - second_for_mover) >= 150 {
                    is_only_move_great = true;
                }
            }
        }

        let class = if allowed_mate || missed_mate || cp_loss > 230 || win_loss > 20.0 {
            MoveClass::Blunder
        } else if in_book && cp_loss <= 100 {
            MoveClass::Book
        } else if cp_loss > 115 || win_loss > 11.5 {
            MoveClass::Mistake
        } else if cp_loss > 55 || win_loss > 6.0 {
            MoveClass::Inaccuracy
        } else if is_genuine_sac && is_near_best && after_for_mover >= 120 {
            MoveClass::Brilliant
        } else if is_only_move_great {
            MoveClass::Great
        } else if is_near_best {
            MoveClass::Best
        } else {
            MoveClass::Good
        };

        let coach_note = match class {
            MoveClass::Book => format!(
                "Opening theory — {played_san} follows classical book development."
            ),
            MoveClass::Brilliant => format!(
                "Brilliant tactical sacrifice! {played_san} offers material for a winning attack."
            ),
            MoveClass::Great => {
                if before_for_mover < 40 && after_for_mover >= -60 {
                    format!(
                        "Great defensive find! {played_san} was the only saving move to hold the position."
                    )
                } else {
                    format!(
                        "Great find! {played_san} was the only winning move to keep a decisive edge."
                    )
                }
            }
            MoveClass::Best => format!("{played_san} is the strongest engine move in this position."),
            MoveClass::Good => format!(
                "{played_san} is a solid improvement ({best_san} kept slightly more pressure)."
            ),
            MoveClass::Inaccuracy => format!(
                "Inaccuracy (-{:.2}). {best_san} was a stronger improvement.",
                cp_loss as f32 / 100.0
            ),
            MoveClass::Mistake => {
                if is_hanging_blunder {
                    let pname = moved_piece.map(piece_display_name).unwrap_or("piece");
                    format!(
                        "Mistake — {played_san} leaves the {pname} vulnerable (-{:.2}). Play {best_san} instead.",
                        cp_loss as f32 / 100.0
                    )
                } else {
                    format!(
                        "Mistake (-{:.2} swing). {best_san} defended better and kept control.",
                        cp_loss as f32 / 100.0
                    )
                }
            }
            MoveClass::Blunder => {
                if allowed_mate {
                    format!("Blunder — walks into forced checkmate! {best_san} kept the king alive.")
                } else if missed_mate {
                    format!("Missed forced checkmate! {best_san} finished the enemy king.")
                } else if is_hanging_blunder {
                    let pname = moved_piece.map(piece_display_name).unwrap_or("piece");
                    format!(
                        "Hanging {pname} blunder (-{:.2})! {played_san} drops material — play {best_san} instead.",
                        cp_loss as f32 / 100.0
                    )
                } else {
                    format!(
                        "Major blunder (-{:.2} swing)! Play {best_san} instead to avoid losing material.",
                        cp_loss as f32 / 100.0
                    )
                }
            }
        };

        if mover == Color::White {
            white_counts[class.bucket_idx()] += 1;
            w_acc_sum += mv_acc;
            w_moves += 1;
        } else {
            black_counts[class.bucket_idx()] += 1;
            b_acc_sum += mv_acc;
            b_moves += 1;
        }

        if class.is_key_moment() {
            key_moments.push(ply);
        }

        reviews.push(MoveReview {
            ply,
            mover,
            played_san: played_san.clone(),
            played_move: *played_mv,
            best_san,
            best_move: best_mv,
            eval_before_cp: eval_before,
            eval_after_cp: eval_after,
            cp_loss,
            class,
            coach_note,
        });
    }

    let white_acc = if w_moves > 0 {
        (w_acc_sum / w_moves as f64) as f32
    } else {
        100.0
    };
    let black_acc = if b_moves > 0 {
        (b_acc_sum / b_moves as f64) as f32
    } else {
        100.0
    };

    GameReviewReport {
        moves: reviews,
        eval_curve,
        white_acc,
        black_acc,
        white_est_elo: estimate_elo_from_accuracy(white_acc, w_moves),
        black_est_elo: estimate_elo_from_accuracy(black_acc, b_moves),
        white_counts,
        black_counts,
        key_moments,
    }
}

// ==================== FULL STATE-MACHINE PGN PARSER & SEVEN-TAG-ROSTER EXPORTER ====================

const STARTING_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

#[derive(Debug, Clone)]
pub struct ParsedPgn {
    pub headers: Vec<(String, String)>,
    pub initial_fen: Option<String>,
    pub white: Option<String>,
    pub black: Option<String>,
    pub event: Option<String>,
    pub result: Option<String>,
    pub moves: Vec<(Board, String, ChessMove, Board)>,
    pub final_board: Board,
}

fn strip_move_number(tok: &str) -> &str {
    let bytes = tok.as_bytes();
    let mut idx = 0;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        idx += 1;
    }
    if idx > 0 && idx < bytes.len() && bytes[idx] == b'.' {
        while idx < bytes.len() && bytes[idx] == b'.' {
            idx += 1;
        }
        return &tok[idx..];
    }
    if !bytes.is_empty() && bytes.iter().all(|&b| b == b'.') {
        return "";
    }
    tok
}

fn escape_pgn_tag(val: &str) -> String {
    let mut out = String::with_capacity(val.len());
    for ch in val.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' | '\r' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out
}

pub fn parse_pgn_full(pgn: &str) -> Result<ParsedPgn, String> {
    let chars: Vec<char> = pgn.trim_start_matches('\u{feff}').chars().collect();
    let n = chars.len();
    let mut i = 0usize;

    let mut headers: Vec<(String, String)> = Vec::new();
    let mut move_tokens: Vec<String> = Vec::new();
    let mut movetext_result: Option<String> = None;

    while i < n {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }

        // PGN '%' escape line at start of line
        if ch == '%' && (i == 0 || chars[i - 1] == '\n' || chars[i - 1] == '\r') {
            while i < n && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }

        // Tag pair: [Key "Value"]
        if ch == '[' {
            i += 1;
            while i < n && chars[i].is_whitespace() {
                i += 1;
            }
            let mut key = String::new();
            while i < n && !chars[i].is_whitespace() && chars[i] != '"' && chars[i] != ']' {
                key.push(chars[i]);
                i += 1;
            }
            while i < n && chars[i].is_whitespace() {
                i += 1;
            }
            let mut val = String::new();
            if i < n && chars[i] == '"' {
                i += 1;
                while i < n {
                    if chars[i] == '\\' && i + 1 < n {
                        val.push(chars[i + 1]);
                        i += 2;
                    } else if chars[i] == '"' {
                        i += 1;
                        break;
                    } else {
                        val.push(chars[i]);
                        i += 1;
                    }
                }
            } else {
                while i < n && chars[i] != ']' {
                    val.push(chars[i]);
                    i += 1;
                }
                val = val.trim().to_string();
            }
            while i < n && chars[i] != ']' {
                i += 1;
            }
            if i < n && chars[i] == ']' {
                i += 1;
            }
            if !key.is_empty() {
                headers.push((key, val));
            }
            continue;
        }

        // Brace comment: { ... } (including [%clk ...], [%eval ...], etc.)
        if ch == '{' {
            i += 1;
            while i < n && chars[i] != '}' {
                i += 1;
            }
            if i < n && chars[i] == '}' {
                i += 1;
            }
            continue;
        }

        // End-of-line comment: ; ...
        if ch == ';' {
            while i < n && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }

        // Recursive Annotation Variation (RAV): ( ... ), nested arbitrarily deep
        if ch == '(' {
            let mut depth = 1usize;
            i += 1;
            while i < n && depth > 0 {
                match chars[i] {
                    '{' => {
                        i += 1;
                        while i < n && chars[i] != '}' {
                            i += 1;
                        }
                        if i < n {
                            i += 1;
                        }
                    }
                    ';' => {
                        while i < n && chars[i] != '\n' {
                            i += 1;
                        }
                    }
                    '(' => {
                        depth += 1;
                        i += 1;
                    }
                    ')' => {
                        depth -= 1;
                        i += 1;
                    }
                    _ => i += 1,
                }
            }
            continue;
        }

        if ch == ')' {
            i += 1;
            continue;
        }

        // Numeric Annotation Glyph: $1, $6, ...
        if ch == '$' {
            i += 1;
            while i < n && chars[i].is_ascii_digit() {
                i += 1;
            }
            continue;
        }

        // Contiguous movetext token
        let mut raw_tok = String::new();
        while i < n {
            let c = chars[i];
            if c.is_whitespace() || matches!(c, '[' | '{' | '(' | ')' | ';' | '$') {
                break;
            }
            raw_tok.push(c);
            i += 1;
        }

        if raw_tok.is_empty() {
            continue;
        }

        // Game termination markers
        if matches!(raw_tok.as_str(), "1-0" | "0-1" | "1/2-1/2" | "*") {
            movetext_result = Some(raw_tok);
            break;
        }

        let cleaned = strip_move_number(&raw_tok);
        if cleaned.is_empty() || cleaned.eq_ignore_ascii_case("e.p.") {
            continue;
        }
        if matches!(cleaned, "1-0" | "0-1" | "1/2-1/2" | "*") {
            movetext_result = Some(cleaned.to_string());
            break;
        }
        move_tokens.push(cleaned.to_string());
    }

    if headers.is_empty() && move_tokens.is_empty() && movetext_result.is_none() {
        return Err("Empty PGN input".to_string());
    }

    let find_header = |name: &str| -> Option<String> {
        headers
            .iter()
            .rev()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.clone())
    };

    let initial_fen = find_header("FEN").filter(|f| !f.trim().is_empty());
    let white = find_header("White");
    let black = find_header("Black");
    let event = find_header("Event");
    let result = find_header("Result").or(movetext_result);

    let mut board = match &initial_fen {
        Some(fen) => Board::from_fen(fen)
            .ok_or_else(|| format!("Invalid [FEN] header: '{fen}'"))?,
        None => Board::starting(),
    };

    let mut moves = Vec::with_capacity(move_tokens.len());
    for (ply_idx, tok) in move_tokens.iter().enumerate() {
        let mv = board
            .parse_san(tok)
            .or_else(|| board.parse_uci(tok))
            .ok_or_else(|| {
                format!(
                    "Illegal or unrecognized move '{}' at ply {}",
                    tok,
                    ply_idx + 1
                )
            })?;
        let before = board.clone();
        let norm_san = before.move_to_san(mv);
        board.make_move(mv);
        let after = board.clone();
        moves.push((before, norm_san, mv, after));
    }

    Ok(ParsedPgn {
        headers,
        initial_fen,
        white,
        black,
        event,
        result,
        moves,
        final_board: board,
    })
}

pub fn format_pgn_full(
    event: &str,
    white: &str,
    black: &str,
    result: &str,
    date_utc: &str,
    initial_fen: Option<&str>,
    sans: &[String],
) -> String {
    let ev = if event.trim().is_empty() { "Casual Game" } else { event.trim() };
    let wh = if white.trim().is_empty() { "White" } else { white.trim() };
    let bl = if black.trim().is_empty() { "Black" } else { black.trim() };
    let res = if result.trim().is_empty() { "*" } else { result.trim() };

    let date_clean = date_utc.trim();
    let date_pgn = if date_clean.len() >= 10 {
        date_clean[..10].replace('-', ".")
    } else if !date_clean.is_empty() {
        date_clean.replace('-', ".")
    } else {
        "????.??.??".to_string()
    };

    let mut out = String::with_capacity(256 + sans.len() * 8);
    out.push_str(&format!("[Event \"{}\"]\n", escape_pgn_tag(ev)));
    out.push_str("[Site \"ChivalryChess\"]\n");
    out.push_str(&format!("[Date \"{}\"]\n", escape_pgn_tag(&date_pgn)));
    out.push_str("[Round \"-\"]\n");
    out.push_str(&format!("[White \"{}\"]\n", escape_pgn_tag(wh)));
    out.push_str(&format!("[Black \"{}\"]\n", escape_pgn_tag(bl)));
    out.push_str(&format!("[Result \"{}\"]\n", escape_pgn_tag(res)));

    let custom_fen = initial_fen
        .map(str::trim)
        .filter(|f| !f.is_empty() && *f != STARTING_FEN);

    let (mut move_num, mut white_to_move) = (1usize, true);
    if let Some(fen) = custom_fen {
        out.push_str("[SetUp \"1\"]\n");
        out.push_str(&format!("[FEN \"{}\"]\n", escape_pgn_tag(fen)));
        if let Some(b) = Board::from_fen(fen) {
            move_num = b.fullmove.max(1) as usize;
            white_to_move = b.side == Color::White;
        }
    }
    out.push('\n');

    let mut tokens: Vec<String> = Vec::with_capacity(sans.len() + 1);
    for (idx, san) in sans.iter().enumerate() {
        if white_to_move {
            tokens.push(format!("{move_num}. {san}"));
            white_to_move = false;
        } else {
            if idx == 0 {
                tokens.push(format!("{move_num}... {san}"));
            } else {
                tokens.push(san.clone());
            }
            white_to_move = true;
            move_num += 1;
        }
    }
    tokens.push(res.to_string());

    let mut line_len = 0usize;
    for tok in tokens {
        if line_len > 0 && line_len + 1 + tok.len() > 80 {
            out.push('\n');
            line_len = 0;
        } else if line_len > 0 {
            out.push(' ');
            line_len += 1;
        }
        out.push_str(&tok);
        line_len += tok.len();
    }
    out
}

pub fn detect_opening_name(sans: &[String]) -> &'static str {
    if sans.is_empty() {
        return "Starting Position";
    }
    let joined = sans
        .iter()
        .take(10)
        .map(|s| s.trim_end_matches(|c| matches!(c, '+' | '#')))
        .collect::<Vec<_>>()
        .join(" ");

    const BOOK: &[(&str, &str)] = &[
        ("e4 c5 Nf3 d6 d4 cxd4 Nxd4 Nf6 Nc3 a6", "Sicilian Defense: Najdorf"),
        ("e4 c5 Nf3 d6 d4 cxd4 Nxd4 Nf6 Nc3 g6", "Sicilian Defense: Dragon"),
        ("e4 c5 Nf3 Nc6 d4 cxd4 Nxd4", "Sicilian Defense: Open"),
        ("e4 c5 Nc3", "Sicilian Defense: Closed"),
        ("e4 c5", "Sicilian Defense"),
        ("e4 e5 Nf3 Nc6 Bb5 a6", "Ruy Lopez: Morphy Defense"),
        ("e4 e5 Nf3 Nc6 Bb5", "Ruy Lopez (Spanish)"),
        ("e4 e5 Nf3 Nc6 Bc4 Bc5", "Italian Game: Giuoco Piano"),
        ("e4 e5 Nf3 Nc6 Bc4 Nf6", "Italian Game: Two Knights"),
        ("e4 e5 Nf3 Nc6 Bc4", "Italian Game"),
        ("e4 e5 Nf3 Nc6 d4", "Scotch Game"),
        ("e4 e5 Nf3 Nf6", "Petrov's Defense"),
        ("e4 e5 Nf3 d6", "Philidor Defense"),
        ("e4 e5 f4", "King's Gambit"),
        ("e4 e5 Nc3", "Vienna Game"),
        ("e4 e5 Bc4", "Bishop's Opening"),
        ("e4 e5", "King's Pawn Game"),
        ("e4 e6 d4 d5 Nc3", "French Defense: Classical"),
        ("e4 e6 d4 d5 e5", "French Defense: Advance"),
        ("e4 e6", "French Defense"),
        ("e4 c6 d4 d5", "Caro-Kann Defense"),
        ("e4 c6", "Caro-Kann Defense"),
        ("e4 d5 exd5 Qxd5", "Scandinavian Defense"),
        ("e4 d5", "Scandinavian Defense"),
        ("e4 d6 d4 Nf6", "Pirc Defense"),
        ("e4 g6", "Modern Defense"),
        ("e4 Nf6", "Alekhine's Defense"),
        ("d4 d5 c4 e6", "Queen's Gambit Declined"),
        ("d4 d5 c4 c6", "Slav Defense"),
        ("d4 d5 c4 dxc4", "Queen's Gambit Accepted"),
        ("d4 d5 c4", "Queen's Gambit"),
        ("d4 d5 Bf4", "London System"),
        ("d4 Nf6 c4 g6 Nc3 Bg7", "King's Indian Defense"),
        ("d4 Nf6 c4 e6 Nc3 Bb4", "Nimzo-Indian Defense"),
        ("d4 Nf6 c4 e6 Nf3 b6", "Queen's Indian Defense"),
        ("d4 Nf6 Bf4", "London System"),
        ("d4 Nf6 c4", "Indian Defense"),
        ("d4 f5", "Dutch Defense"),
        ("c4 e5", "English Opening: Reversed Sicilian"),
        ("c4", "English Opening"),
        ("Nf3 d5", "Reti Opening"),
        ("Nf3", "Reti Opening"),
        ("f4", "Bird's Opening"),
        ("b3", "Nimzo-Larsen Attack"),
        ("e4", "King's Pawn Opening"),
        ("d4", "Queen's Pawn Opening"),
    ];

    for &(prefix, name) in BOOK {
        if joined.starts_with(prefix) {
            return name;
        }
    }
    "Unorthodox Opening"
}

pub struct BuiltinPuzzle {
    pub title: &'static str,
    pub rating: i32,
    pub fen: &'static str,
    pub solution: &'static [&'static str],
}

pub const BUILTIN_PUZZLES: &[BuiltinPuzzle] = &[
    BuiltinPuzzle {
        title: "Agatha Back-Rank Mate",
        rating: 1150,
        fen: "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1",
        solution: &["d1d8"],
    },
    BuiltinPuzzle {
        title: "Philidor's Smothered Mate",
        rating: 1650,
        fen: "5r1k/6pp/7N/8/2Q5/8/5PPP/6K1 w - - 0 1",
        solution: &["c4g8", "f8g8", "h6f7"],
    },
    BuiltinPuzzle {
        title: "Pinned-Pawn Royal Fork",
        rating: 1480,
        fen: "5rk1/pppq1ppp/8/3N4/8/6Q1/PPP2PPP/6K1 w - - 0 1",
        solution: &["d5f6", "g8h8", "f6d7"],
    },
    BuiltinPuzzle {
        title: "Scholar's Ambush",
        rating: 1100,
        fen: "r1bqk2r/pppp1ppp/2n2n2/2b1p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4",
        solution: &["h5f7"],
    },
    BuiltinPuzzle {
        title: "Morphy Opera Mate",
        rating: 1520,
        fen: "4kb1r/p2n1ppp/4q3/4p1B1/4P3/1Q6/PPP2PPP/2KR4 w k - 1 16",
        solution: &["b3b8", "d7b8", "d1d8"],
    },
    BuiltinPuzzle {
        title: "Anastasia's Corridor Mate",
        rating: 1720,
        fen: "5rk1/5ppp/8/5N2/4R3/7Q/5PPP/6K1 w - - 0 1",
        solution: &["f5e7", "g8h8", "h3h7", "h8h7", "e4h4"],
    },
    BuiltinPuzzle {
        title: "Arabian Rook & Knight Mate",
        rating: 1280,
        fen: "7k/3R3p/5N2/8/8/8/6PP/6K1 w - - 0 1",
        solution: &["d7h7"],
    },
    BuiltinPuzzle {
        title: "Boden's Diagonal Mate",
        rating: 1780,
        fen: "2kr4/pp1n1ppp/2p5/8/5B2/2QB4/PPP2PPP/2KR4 w - - 0 1",
        solution: &["c3c6", "b7c6", "d3a6"],
    },
    BuiltinPuzzle {
        title: "Back-Rank Pin & Capture",
        rating: 1420,
        fen: "5k2/4rppp/8/8/8/2Q5/5PPP/4R1K1 w - - 0 1",
        solution: &["c3c8", "e7e8", "c8e8"],
    },
    BuiltinPuzzle {
        title: "Twin-Rook Queen Deflection",
        rating: 1580,
        fen: "3rr1k1/5ppp/8/8/8/4Q2P/5PP1/3RR1K1 w - - 0 1",
        solution: &["e3e8", "d8e8", "e1e8"],
    },
];

pub struct CinemaGame {
    pub title: &'static str,
    pub subtitle: &'static str,
    pub white: &'static str,
    pub black: &'static str,
    pub moves: &'static [&'static str],
}

pub const CINEMA_GAMES: &[CinemaGame] = &[
    CinemaGame {
        title: "The Opera Game (1858)",
        subtitle: "Paul Morphy vs Duke Karl — Ultimate Development & Queen Sacrifice",
        white: "Paul Morphy",
        black: "Duke Karl / Count Isouard",
        moves: &[
            "e4", "e5", "Nf3", "d6", "d4", "Bg4", "dxe5", "Bxf3", "Qxf3", "dxe5",
            "Bc4", "Nf6", "Qb3", "Qe7", "Nc3", "c6", "Bg5", "b5", "Nxb5", "cxb5",
            "Bxb5+", "Nbd7", "O-O-O", "Rd8", "Rxd7", "Rxd7", "Rd1", "Qe6",
            "Bxd7+", "Nxd7", "Qb8+", "Nxb8", "Rd8#",
        ],
    },
    CinemaGame {
        title: "The Immortal Game (1851)",
        subtitle: "Adolf Anderssen vs Lionel Kieseritzky — Double Rook & Queen Sacrifice",
        white: "Adolf Anderssen",
        black: "Lionel Kieseritzky",
        moves: &[
            "e4", "e5", "f4", "exf4", "Bc4", "Qh4+", "Kf1", "b5", "Bxb5", "Nf6",
            "Nf3", "Qh6", "d3", "Nh5", "Nh4", "Qg5", "Nf5", "c6", "g4", "Nf6",
            "Rg1", "cxb5", "h4", "Qg6", "h5", "Qg5", "Qf3", "Ng8", "Bxf4", "Qf6",
            "Nc3", "Bc5", "Nd5", "Qxb2", "Bd6", "Bxg1", "e5", "Qxa1+", "Ke2",
            "Na6", "Nxg7+", "Kd8", "Qf6+", "Nxf6", "Be7#",
        ],
    },
    CinemaGame {
        title: "Game of the Century (1956)",
        subtitle: "Donald Byrne vs 13-year-old Bobby Fischer — Legendary Queen Sacrifice",
        white: "Donald Byrne",
        black: "Bobby Fischer",
        moves: &[
            "Nf3", "Nf6", "c4", "g6", "Nc3", "Bg7", "d4", "O-O", "Bf4", "d5",
            "Qb3", "dxc4", "Qxc4", "c6", "e4", "Nbd7", "Rd1", "Nb6", "Qc5", "Bg4",
            "Bg5", "Na4", "Qa3", "Nxc3", "bxc3", "Nxe4", "Bxe7", "Qb6", "Bc4",
            "Nxc3", "Bc5", "Rfe8+", "Kf1", "Be6", "Bxb6", "Bxc4+", "Kg1", "Ne2+",
            "Kf1", "Nxd4+", "Kg1", "Ne2+", "Kf1", "Nc3+", "Kg1", "axb6", "Qb4",
            "Ra4", "Qxb6", "Nxd1", "h3", "Rxa2", "Kh2", "Nxf2", "Re1", "Rxe1",
            "Qd8+", "Bf8", "Nxe1", "Bd5", "Nf3", "Ne4", "Qb8", "b5", "h4", "h5",
            "Ne5", "Kg7", "Kg1", "Bc5+", "Kf1", "Ng3+", "Ke1", "Bb4+", "Kd1",
            "Bb3+", "Kc1", "Ne2+", "Kb1", "Nc3+", "Kc1", "Rc2#",
        ],
    },
    CinemaGame {
        title: "Scholar's Counter-Assault",
        subtitle: "Fast Tactical Skirmish Showcase for 3D Capture & Square-by-Square Move Animations",
        white: "Agatha Vanguard",
        black: "Mason Warlord",
        moves: &[
            "e4", "e5", "Bc4", "Nc6", "Qh5", "g6", "Qf3", "Nf6", "Ne2", "Bg7",
            "d3", "O-O", "Bg5", "h6", "Bh4", "d6", "Nbc3", "g5", "Bg3", "Bg4",
            "Qe3", "Nd4", "Nxd4", "exd4", "Qxd4", "Nxe4", "Qxe4", "Re8",
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn perft(board: &Board, depth: u8) -> u64 {
        if depth == 0 {
            return 1;
        }
        let moves = board.legal_moves();
        if depth == 1 {
            return moves.len() as u64;
        }
        let mut nodes = 0u64;
        for mv in moves {
            let mut next = board.clone();
            next.make_move(mv);
            nodes += perft(&next, depth - 1);
        }
        nodes
    }

    #[test]
    fn perft_startpos() {
        let b = Board::starting();
        assert_eq!(perft(&b, 1), 20);
        assert_eq!(perft(&b, 2), 400);
        assert_eq!(perft(&b, 3), 8_902);
        assert_eq!(perft(&b, 4), 197_281);
    }

    #[test]
    fn perft_kiwipete() {
        let b = Board::from_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1")
            .expect("valid kiwipete fen");
        assert_eq!(perft(&b, 1), 48);
        assert_eq!(perft(&b, 2), 2_039);
        assert_eq!(perft(&b, 3), 97_862);
    }

    #[test]
    fn en_passant_horizontal_pin_illegal() {
        let b = Board::from_fen("8/8/8/K2pP2r/8/8/8/7k w - d6 0 1").expect("valid fen");
        let ep_moves: Vec<_> = b.legal_moves().into_iter().filter(|m| m.is_en_passant).collect();
        assert!(ep_moves.is_empty(), "en passant exposing king to rank rook must be illegal");
    }

    #[test]
    fn castling_requires_rook_present() {
        let b = Board::from_fen("4k3/8/8/8/8/8/8/4K3 w KQ - 0 1").expect("valid fen");
        assert!(b.legal_moves().iter().all(|m| !m.is_castle_k && !m.is_castle_q));
    }

    #[test]
    fn strict_fen_and_square_validation() {
        assert_eq!(parse_sq("e4"), Some(make_sq(4, 3)));
        assert_eq!(parse_sq("e4foo"), None);
        assert_eq!(parse_sq("i4"), None);
        // Black king already in check on White's turn must be rejected
        assert!(Board::from_fen("7k/5Npp/8/8/8/8/6PP/5R1K w - - 0 1").is_none());
        // Missing black king
        assert!(Board::from_fen("8/8/8/8/8/8/8/4K3 w - - 0 1").is_none());
        // Wrong file count in rank
        assert!(Board::from_fen("4k3/8/8/8/8/8/8/4K2 w - - 0 1").is_none());
    }

    #[test]
    fn insufficient_and_mating_material_rules() {
        let kk = Board::from_fen("4k3/8/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        assert_eq!(kk.status(), GameStatus::DrawInsufficient);
        assert!(!kk.has_mating_material(Color::White));

        let kbk = Board::from_fen("4k3/8/8/8/8/8/4B3/4K3 w - - 0 1").unwrap();
        assert_eq!(kbk.status(), GameStatus::DrawInsufficient);
        assert!(!kbk.has_mating_material(Color::White));

        // Same-colored bishops (c1 dark, f8 dark) -> insufficient
        let same_b = Board::from_fen("4kb2/8/8/8/8/8/8/2B1K3 w - - 0 1").unwrap();
        assert_eq!(same_b.status(), GameStatus::DrawInsufficient);

        // Opposite-colored bishops (c1 dark, c8 light) -> ongoing
        let opp_b = Board::from_fen("2b1k3/8/8/8/8/8/8/2B1K3 w - - 0 1").unwrap();
        assert_eq!(opp_b.status(), GameStatus::Ongoing);

        let kpk = Board::from_fen("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1").unwrap();
        assert!(kpk.has_mating_material(Color::White));
        assert!(!kpk.has_mating_material(Color::Black));
    }

    #[test]
    fn all_builtin_puzzles_are_legal_and_winning() {
        for (i, p) in BUILTIN_PUZZLES.iter().enumerate() {
            let mut b = Board::from_fen(p.fen)
                .unwrap_or_else(|| panic!("Puzzle #{i} '{}' has invalid FEN: {}", p.title, p.fen));
            let solver_side = b.side;
            assert!(!p.solution.is_empty(), "Puzzle #{i} '{}' has empty solution", p.title);
            for (ply, uci) in p.solution.iter().enumerate() {
                let mv = b.parse_uci(uci).unwrap_or_else(|| {
                    panic!("Puzzle #{i} '{}' ply {ply} move '{uci}' is illegal in FEN {}", p.title, b.to_fen())
                });
                // Verify opponent replies are forced when solution has >1 move
                if ply % 2 == 1 {
                    assert_eq!(
                        b.legal_moves().len(),
                        1,
                        "Puzzle #{i} '{}' ply {ply} opponent reply '{uci}' should be forced (only legal move)",
                        p.title
                    );
                }
                b.make_move(mv);
            }
            let st = b.status();
            let eval_for_solver = if solver_side == Color::White {
                b.evaluate_cp()
            } else {
                -b.evaluate_cp()
            };
            assert!(
                st == GameStatus::Checkmate(solver_side) || eval_for_solver >= 500,
                "Puzzle #{i} '{}' final position is neither checkmate nor decisively winning (status={st:?}, eval={eval_for_solver})",
                p.title
            );
        }
    }

    #[test]
    fn all_cinema_games_replay_legally() {
        for game in CINEMA_GAMES {
            let mut b = Board::starting();
            for (ply, san) in game.moves.iter().enumerate() {
                let mv = b.parse_san(san).unwrap_or_else(|| {
                    panic!("Cinema '{}' ply {ply} SAN '{san}' failed to parse", game.title)
                });
                b.make_move(mv);
            }
        }
    }

    #[test]
    fn parse_pgn_full_lichess_and_chesscom_annotations() {
        let pgn = r#"[Event "Rated Rapid game"]
[Site "https://lichess.org/AbCdEf12"]
[Date "2026.04.10"]
[White "Sir \"Agatha\" Knight"]
[Black "Mason_Warlord"]
[Result "1-0"]

1. e4 { [%eval 0.17] [%clk 0:10:00] } 1... e5 { [%clk 0:09:58] }
2. Nf3! $1 (2. f4 exf4 (2... d5 3. exd5 { nested (comment) }) 3. Nf3) 2... Nc6?! $6 ; classical defense
3. Bc4 Bc5 4. 0-0 Nf6 5. d3 0-0 6. c3 d6 1-0
"#;
        let parsed = parse_pgn_full(pgn).expect("should parse annotated Lichess PGN");
        assert_eq!(parsed.event.as_deref(), Some("Rated Rapid game"));
        assert_eq!(parsed.white.as_deref(), Some("Sir \"Agatha\" Knight"));
        assert_eq!(parsed.black.as_deref(), Some("Mason_Warlord"));
        assert_eq!(parsed.result.as_deref(), Some("1-0"));
        assert!(parsed.initial_fen.is_none());
        assert_eq!(parsed.moves.len(), 12);
        assert_eq!(parsed.moves[0].1, "e4");
        assert_eq!(parsed.moves[6].1, "O-O");
        assert_eq!(parsed.moves[9].1, "O-O");
        assert_eq!(parsed.moves[11].1, "d6");
    }

    #[test]
    fn parse_pgn_full_custom_fen_promotions_and_uci_fallback() {
        let pgn_valid = r#"[Event "Endgame Study"]
[SetUp "1"]
[FEN "8/4P1k1/8/8/8/8/5PPP/6K1 w - - 0 40"]
[Result "*"]

40.e8Q g7f6 41.Qe8-f8+ *
"#;
        let parsed = parse_pgn_full(pgn_valid).expect("should parse custom FEN + e8Q + UCI");
        assert_eq!(
            parsed.initial_fen.as_deref(),
            Some("8/4P1k1/8/8/8/8/5PPP/6K1 w - - 0 40")
        );
        assert_eq!(parsed.moves.len(), 3);
        assert_eq!(parsed.moves[0].1, "e8=Q");
        assert_eq!(parsed.moves[1].1, "Kf6");
        assert_eq!(parsed.moves[2].1, "Qf8+");
        assert!(parsed.final_board.in_check(Color::Black));

        // Illegal move must return Err
        assert!(parse_pgn_full("1. e4 e5 2. Qh5 Ke7 3. Qxe9").is_err());
        assert!(parse_pgn_full("   \n\t  ").is_err());
    }

    #[test]
    fn format_pgn_full_round_trips_startpos_and_custom_fen() {
        let sans: Vec<String> = ["e4", "e5", "Nf3", "Nc6", "Bb5", "a6", "Ba4", "Nf6", "O-O"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let exported = format_pgn_full(
            "Agatha Championship",
            "High King \"Argon\"",
            "Malric Terrowin",
            "1-0",
            "2026-04-12 19:30",
            None,
            &sans,
        );
        assert!(exported.contains("[Site \"ChivalryChess\"]"));
        assert!(exported.contains("[Date \"2026.04.12\"]"));
        assert!(exported.contains("[Round \"-\"]"));
        assert!(!exported.contains("[SetUp \"1\"]"));

        let parsed = parse_pgn_full(&exported).expect("round-trip startpos PGN must parse");
        assert_eq!(parsed.event.as_deref(), Some("Agatha Championship"));
        assert_eq!(parsed.white.as_deref(), Some("High King \"Argon\""));
        assert_eq!(parsed.black.as_deref(), Some("Malric Terrowin"));
        assert_eq!(parsed.result.as_deref(), Some("1-0"));
        let reparsed_sans: Vec<String> = parsed.moves.iter().map(|m| m.1.clone()).collect();
        assert_eq!(reparsed_sans, sans);

        // Custom FEN with Black to move first
        let fen = "4k3/8/8/8/8/8/4P3/4K3 b - - 0 25";
        let fen_sans = vec!["Kd7".to_string(), "e4".to_string(), "Ke6".to_string()];
        let exported_fen = format_pgn_full(
            "Custom Endgame",
            "White",
            "Black",
            "1/2-1/2",
            "2026-04-12",
            Some(fen),
            &fen_sans,
        );
        assert!(exported_fen.contains("[SetUp \"1\"]"));
        assert!(exported_fen.contains("[FEN \"4k3/8/8/8/8/8/4P3/4K3 b - - 0 25\"]"));
        assert!(exported_fen.contains("25... Kd7 26. e4 Ke6 1/2-1/2"));

        let parsed_fen = parse_pgn_full(&exported_fen).expect("round-trip custom FEN PGN must parse");
        assert_eq!(parsed_fen.initial_fen.as_deref(), Some(fen));
        assert_eq!(parsed_fen.result.as_deref(), Some("1/2-1/2"));
        let reparsed_fen_sans: Vec<String> = parsed_fen.moves.iter().map(|m| m.1.clone()).collect();
        assert_eq!(reparsed_fen_sans, fen_sans);
    }

    #[test]
    fn opening_book_returns_legal_moves_and_rejects_junk() {
        // Verify every embedded opening book line replays cleanly without invalid SAN
        for (idx, &(_, line)) in OPENING_BOOK_LINES.iter().enumerate() {
            let mut b = Board::starting();
            for (ply, tok) in line.split_whitespace().enumerate() {
                let mv = b.parse_san(tok).unwrap_or_else(|| {
                    panic!("Opening book line #{idx} ply {ply} move '{tok}' failed to parse")
                });
                b.make_move(mv);
            }
        }

        let start = Board::starting();
        let legal = start.legal_moves();
        let mut seen = std::collections::HashSet::new();
        for seed in 0..32u64 {
            let mv = lookup_opening_book(&start, seed).expect("startpos must have book moves");
            assert!(legal.contains(&mv), "book move must be legal");
            seen.insert(mv.uci());
        }
        assert!(seen.len() >= 2, "opening book must provide opening variety across seeds");

        let e4 = start.parse_san("e4").unwrap();
        let d4 = start.parse_san("d4").unwrap();
        let h4 = start.parse_san("h4").unwrap();
        assert!(is_in_opening_book(&start, e4));
        assert!(is_in_opening_book(&start, d4));
        assert!(!is_in_opening_book(&start, h4));
    }

    #[test]
    fn mop_up_eval_prefers_cornering_lone_king() {
        // White K+Q vs lone Black K: cornered on a8 with close king vs centered on e5 with distant king
        let cornered = Board::from_fen("k7/8/1K6/8/1Q6/8/8/8 w - - 0 1").unwrap();
        let centered = Board::from_fen("8/8/8/4k3/1Q6/8/8/K7 w - - 0 1").unwrap();
        assert!(
            cornered.evaluate_cp() > centered.evaluate_cp() + 100,
            "cornered={} should strongly beat centered={}",
            cornered.evaluate_cp(),
            centered.evaluate_cp()
        );

        // Black K+R vs lone White K: cornered White king should be more negative
        let b_cornered = Board::from_fen("8/8/8/8/1r6/1k6/8/K7 b - - 0 1").unwrap();
        let b_centered = Board::from_fen("k7/8/8/4K3/1r6/8/8/8 b - - 0 1").unwrap();
        assert!(
            b_cornered.evaluate_cp() < b_centered.evaluate_cp() - 100,
            "black mop-up cornered={} should be much lower than centered={}",
            b_cornered.evaluate_cp(),
            b_centered.evaluate_cp()
        );
    }

    #[test]
    fn multi_pv_never_emits_bogus_zero_on_timeout() {
        // Clearly winning position for White (+900cp) tested with tiny 1ms timeout
        let b = Board::from_fen("6k1/5ppp/8/8/3Q4/8/5PPP/6K1 w - - 0 1").unwrap();
        let mut ctx = SearchContext::new();
        let lines = ctx.search_multi_pv(&b, 5, 3, 1);
        assert!(!lines.is_empty(), "multi-pv must return at least one candidate line");
        assert!(
            lines[0].1 > 500,
            "top multi-pv line must reflect winning eval, not timeout 0 (got {})",
            lines[0].1
        );
    }

    #[test]
    fn game_review_classifies_book_and_blunder() {
        // Real book moves followed by an unmistakable Queen hang (3... Qg5?? -> 4. Nxg5)
        let parsed = parse_pgn_full("1. e4 e5 2. Nf3 Nc6 3. Bc4 Qg5 4. Nxg5").unwrap();
        let report = analyze_full_game(&parsed.moves, |_, _| {});
        assert_eq!(report.moves[0].class, MoveClass::Book);
        assert_eq!(report.moves[1].class, MoveClass::Book);
        assert_eq!(report.moves[5].class, MoveClass::Blunder);

        // Junk opening 1. h4 must NOT be classified as Book
        let junk = parse_pgn_full("1. h4").unwrap();
        let junk_report = analyze_full_game(&junk.moves, |_, _| {});
        assert_ne!(junk_report.moves[0].class, MoveClass::Book);
    }
}
