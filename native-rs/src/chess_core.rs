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
    if b.len() < 2 {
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
        for (ri, rstr) in ranks.iter().enumerate() {
            let rank = 7 - ri as i32;
            let mut file = 0i32;
            for ch in rstr.chars() {
                if let Some(d) = ch.to_digit(10) {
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
                    squares[make_sq(file, rank) as usize] = Some(Piece { kind, color });
                    file += 1;
                }
            }
        }
        let side = match parts.get(1).copied().unwrap_or("w") {
            "b" => Color::Black,
            _ => Color::White,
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
        let ep_square = parts.get(3).and_then(|s| parse_sq(s));
        let halfmove = parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
        let fullmove = parts.get(5).and_then(|s| s.parse().ok()).unwrap_or(1);

        Some(Self {
            squares,
            side,
            castling,
            ep_square,
            halfmove,
            fullmove,
        })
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
        // Simple insufficient material check (K vs K, K+minor vs K)
        let mut minors = 0;
        let mut heavy_or_pawn = false;
        for sq in self.squares.iter().flatten() {
            match sq.kind {
                PieceKind::King => {}
                PieceKind::Knight | PieceKind::Bishop => minors += 1,
                _ => {
                    heavy_or_pawn = true;
                    break;
                }
            }
        }
        if !heavy_or_pawn && minors <= 1 {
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
        let clean = san
            .trim()
            .trim_end_matches(|c| matches!(c, '+' | '#' | '!' | '?'));
        for mv in self.legal_moves() {
            let s = self.move_to_san(mv);
            let sc = s.trim_end_matches(|c| matches!(c, '+' | '#'));
            if sc == clean {
                return Some(mv);
            }
        }
        self.parse_uci(clean)
    }

    // ==================== NATIVE RUST ALPHA-BETA + QUIESCENCE AI ====================

    pub fn evaluate_cp(&self) -> i32 {
        // Piece-Square Tables (White perspective, rank 0 = rank 1)
        const PAWN_PST: [i32; 64] = [
            0, 0, 0, 0, 0, 0, 0, 0,
            5, 10, 10, -20, -20, 10, 10, 5,
            5, -5, -10, 0, 0, -10, -5, 5,
            0, 0, 0, 24, 24, 0, 0, 0,
            5, 5, 12, 28, 28, 12, 5, 5,
            12, 12, 22, 34, 34, 22, 12, 12,
            50, 50, 50, 55, 55, 50, 50, 50,
            0, 0, 0, 0, 0, 0, 0, 0,
        ];
        const KNIGHT_PST: [i32; 64] = [
            -50, -40, -30, -30, -30, -30, -40, -50,
            -40, -20, 0, 5, 5, 0, -20, -40,
            -30, 5, 14, 18, 18, 14, 5, -30,
            -30, 5, 18, 24, 24, 18, 5, -30,
            -30, 0, 18, 24, 24, 18, 0, -30,
            -30, 5, 12, 16, 16, 12, 5, -30,
            -40, -20, 0, 5, 5, 0, -20, -40,
            -50, -40, -30, -30, -30, -30, -40, -50,
        ];
        const BISHOP_PST: [i32; 64] = [
            -20, -10, -10, -10, -10, -10, -10, -20,
            -10, 8, 0, 0, 0, 0, 8, -10,
            -10, 10, 12, 12, 12, 12, 10, -10,
            -10, 4, 12, 14, 14, 12, 4, -10,
            -10, 6, 10, 14, 14, 10, 6, -10,
            -10, 4, 8, 10, 10, 8, 4, -10,
            -10, 2, 0, 0, 0, 0, 2, -10,
            -20, -10, -10, -10, -10, -10, -10, -20,
        ];
        const ROOK_PST: [i32; 64] = [
            0, 0, 4, 10, 10, 4, 0, 0,
            -5, 0, 0, 0, 0, 0, 0, -5,
            -5, 0, 0, 0, 0, 0, 0, -5,
            -5, 0, 0, 0, 0, 0, 0, -5,
            -5, 0, 0, 0, 0, 0, 0, -5,
            -5, 0, 0, 0, 0, 0, 0, -5,
            8, 14, 14, 14, 14, 14, 14, 8,
            0, 0, 2, 6, 6, 2, 0, 0,
        ];
        const QUEEN_PST: [i32; 64] = [
            -20, -10, -10, -5, -5, -10, -10, -20,
            -10, 0, 5, 0, 0, 0, 0, -10,
            -10, 5, 6, 6, 6, 6, 0, -10,
            0, 0, 6, 8, 8, 6, 0, -5,
            -5, 0, 6, 8, 8, 6, 0, -5,
            -10, 0, 6, 6, 6, 6, 0, -10,
            -10, 0, 0, 0, 0, 0, 0, -10,
            -20, -10, -10, -5, -5, -10, -10, -20,
        ];
        const KING_PST: [i32; 64] = [
            20, 30, 10, 0, 0, 10, 30, 20,
            20, 20, 0, 0, 0, 0, 20, 20,
            -10, -20, -20, -20, -20, -20, -20, -10,
            -20, -30, -30, -40, -40, -30, -30, -20,
            -30, -40, -40, -50, -50, -40, -40, -30,
            -30, -40, -40, -50, -50, -40, -40, -30,
            -30, -40, -40, -50, -50, -40, -40, -30,
            -30, -40, -40, -50, -50, -40, -40, -30,
        ];

        let mut score = 0i32;
        for (sq, cell) in self.squares.iter().enumerate() {
            let Some(p) = cell else { continue };
            let idx = if p.color == Color::White {
                sq
            } else {
                let f = sq & 7;
                let r = 7 - (sq >> 3);
                (r << 3) | f
            };
            let pst = match p.kind {
                PieceKind::Pawn => PAWN_PST[idx],
                PieceKind::Knight => KNIGHT_PST[idx],
                PieceKind::Bishop => BISHOP_PST[idx],
                PieceKind::Rook => ROOK_PST[idx],
                PieceKind::Queen => QUEEN_PST[idx],
                PieceKind::King => KING_PST[idx],
            };
            let v = p.kind.value() + pst;
            if p.color == Color::White {
                score += v;
            } else {
                score -= v;
            }
        }
        score
    }

    pub fn search_best_move(&self, max_depth: u8, time_limit_ms: u64) -> Option<(ChessMove, i32)> {
        let mut moves = self.legal_moves();
        if moves.is_empty() {
            return None;
        }
        if moves.len() == 1 {
            return Some((moves[0], self.evaluate_cp()));
        }

        let start = Instant::now();
        let deadline = Duration::from_millis(time_limit_ms.max(80));
        let mut best_move = moves[0];
        let mut best_score = 0;

        for depth in 1..=max_depth.max(1) {
            if depth > 1 && start.elapsed() >= deadline {
                break;
            }
            // Move ordering: put previous best first, then MVV-LVA captures
            moves.sort_by_key(|m| {
                if *m == best_move {
                    -100_000
                } else if let Some(cap) = m.captured {
                    let att = self.squares[m.from as usize]
                        .map(|p| p.kind.value())
                        .unwrap_or(100);
                    -(cap.value() * 10 - att)
                } else if m.promotion.is_some() {
                    -8000
                } else {
                    0
                }
            });

            let mut alpha = -999_999;
            let beta = 999_999;
            let mut cur_best = moves[0];
            let mut cur_score = -999_999;
            let mut aborted = false;

            for &mv in &moves {
                if depth > 2 && start.elapsed() >= deadline {
                    aborted = true;
                    break;
                }
                let mut child = self.clone();
                child.make_move(mv);
                let s = -child.negamax(depth - 1, -beta, -alpha, &start, deadline);
                if s > cur_score {
                    cur_score = s;
                    cur_best = mv;
                }
                if s > alpha {
                    alpha = s;
                }
            }
            if !aborted {
                best_move = cur_best;
                best_score = if self.side == Color::White {
                    cur_score
                } else {
                    -cur_score
                };
            }
        }
        Some((best_move, best_score))
    }

    /// Multi-PV Top-N candidate move analysis for the Pro Engine Tab & Board Arrows!
    pub fn search_multi_pv(&self, max_depth: u8, top_n: usize, time_limit_ms: u64) -> Vec<(ChessMove, i32, String)> {
        let mut moves = self.legal_moves();
        if moves.is_empty() {
            return Vec::new();
        }
        let start = Instant::now();
        let deadline = Duration::from_millis(time_limit_ms.max(120));
        let depth = max_depth.clamp(1, 4);

        moves.sort_by_key(|m| {
            if let Some(cap) = m.captured {
                -(cap.value() * 10)
            } else if m.promotion.is_some() {
                -7000
            } else {
                0
            }
        });

        let mut scored: Vec<(ChessMove, i32)> = Vec::with_capacity(moves.len());
        for &mv in &moves {
            if start.elapsed() >= deadline && scored.len() >= top_n {
                break;
            }
            let mut child = self.clone();
            child.make_move(mv);
            let s = -child.negamax(depth.saturating_sub(1), -999_999, 999_999, &start, deadline);
            let white_cp = if self.side == Color::White { s } else { -s };
            scored.push((mv, white_cp));
        }

        if self.side == Color::White {
            scored.sort_by(|a, b| b.1.cmp(&a.1));
        } else {
            scored.sort_by(|a, b| a.1.cmp(&b.1));
        }

        scored
            .into_iter()
            .take(top_n)
            .map(|(mv, cp)| {
                let mut line = self.move_to_san(mv);
                let mut b2 = self.clone();
                b2.make_move(mv);
                if let Some((reply, _)) = b2.search_best_move(1, 35) {
                    line.push(' ');
                    line.push_str(&b2.move_to_san(reply));
                    b2.make_move(reply);
                    if let Some((r2, _)) = b2.search_best_move(1, 30) {
                        line.push(' ');
                        line.push_str(&b2.move_to_san(r2));
                    }
                }
                (mv, cp, line)
            })
            .collect()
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

    fn negamax(
        &self,
        depth: u8,
        mut alpha: i32,
        beta: i32,
        start: &Instant,
        deadline: Duration,
    ) -> i32 {
        if depth == 0 {
            return self.quiesce(alpha, beta, 3);
        }
        let mut moves = self.legal_moves();
        if moves.is_empty() {
            return if self.in_check(self.side) {
                -100_000 - (depth as i32) * 100
            } else {
                0
            };
        }
        moves.sort_by_key(|m| {
            if let Some(cap) = m.captured {
                -(cap.value() * 10)
            } else if m.promotion.is_some() {
                -7000
            } else {
                0
            }
        });
        let mut best = -999_999;
        for mv in moves {
            if depth >= 3 && start.elapsed() >= deadline {
                break;
            }
            let mut child = self.clone();
            child.make_move(mv);
            let s = -child.negamax(depth - 1, -beta, -alpha, start, deadline);
            if s > best {
                best = s;
            }
            if s > alpha {
                alpha = s;
            }
            if alpha >= beta {
                break;
            }
        }
        best
    }

    fn quiesce(&self, mut alpha: i32, beta: i32, ply: u8) -> i32 {
        let stand_pat = if self.side == Color::White {
            self.evaluate_cp()
        } else {
            -self.evaluate_cp()
        };
        if ply == 0 {
            return stand_pat;
        }
        if stand_pat >= beta {
            return beta;
        }
        if stand_pat > alpha {
            alpha = stand_pat;
        }
        let mut caps: Vec<ChessMove> = self
            .legal_moves()
            .into_iter()
            .filter(|m| m.captured.is_some() || m.promotion.is_some())
            .collect();
        caps.sort_by_key(|m| -m.captured.map(|c| c.value()).unwrap_or(0));
        for mv in caps {
            let mut child = self.clone();
            child.make_move(mv);
            let score = -child.quiesce(-beta, -alpha, ply - 1);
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
        rating: 1250,
        fen: "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1",
        solution: &["d1d8"],
    },
    BuiltinPuzzle {
        title: "Smothered Knight Sacrifice",
        rating: 1650,
        fen: "r1b2rk1/pppp1ppp/8/4N3/2B1P3/8/PPP2PPP/R3K2R w KQ - 0 1",
        solution: &["c4f7", "f8f7", "e5f7"],
    },
    BuiltinPuzzle {
        title: "Mason Royal Fork",
        rating: 1480,
        fen: "r2qkb1r/ppp2ppp/2n1bn2/3pp3/4P3/2NP1N2/PPP2PPP/R1BQKB1R w KQkq - 0 5",
        solution: &["e4d5", "f6d5", "c3d5"],
    },
    BuiltinPuzzle {
        title: "Siege Queen Clearance",
        rating: 1780,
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
        title: "Anastasia Corridor Mate",
        rating: 1690,
        fen: "5rk1/1p3ppp/8/4N3/8/8/5PPP/4R1K1 w - - 0 1",
        solution: &["e5d7", "f8d8", "e1e8"],
    },
    BuiltinPuzzle {
        title: "Arabian Rook & Knight",
        rating: 1580,
        fen: "7k/5Npp/8/8/8/8/6PP/5R1K w - - 0 1",
        solution: &["f1f8"],
    },
    BuiltinPuzzle {
        title: "Boden Diagonal Mate",
        rating: 1840,
        fen: "2kr3r/pp1n1ppp/2p1p3/q7/1b1P4/2NB4/PPPQ1PPP/2KR3R w - - 0 12",
        solution: &["d3a6", "b7a6", "d2d3"],
    },
    BuiltinPuzzle {
        title: "Deflection of the Guard",
        rating: 1420,
        fen: "3r2k1/5ppp/8/8/8/2Q5/5PPP/4R1K1 w - - 0 1",
        solution: &["e1e8", "d8e8", "c3g7"],
    },
    BuiltinPuzzle {
        title: "Greek Gift Assault",
        rating: 1710,
        fen: "r1bq1rk1/pppn1ppp/4pn2/3p4/1bPP4/2NBPN2/PP3PPP/R1BQK2R w KQ - 0 7",
        solution: &["d3h7", "g8h7", "f3g5"],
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
