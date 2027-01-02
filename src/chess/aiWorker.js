// ChivalryChess Off-Thread 0x88 Web Worker Chess AI Engine
// Zero-allocation packed moves, Zobrist Transposition Table, Iterative Deepening,
// Quiescence Search, Null-Move Pruning, LMR, Killer/History Ordering, Tapered PeSTO MG/EG Eval & Opening Book!

const EMPTY = 0;
const WP = 1, WN = 2, WB = 3, WR = 4, WQ = 5, WK = 6;
const BP = 9, BN = 10, BB = 11, BR = 12, BQ = 13, BK = 14;
const WHITE = 0, BLACK = 8;

const FLAG_EP = 1;
const FLAG_DBL = 2;
const FLAG_CASTLE = 4;

const INF = 100000;
const MATE = 90000;

const TT_SIZE = 1 << 17; // 131,072 entries (~2MB)
const TT_MASK = TT_SIZE - 1;
const TT_EXACT = 1;
const TT_LOWER = 2;
const TT_UPPER = 3;

const FILES = 'abcdefgh';
const PROMO_CHARS = ['', '', 'n', 'b', 'r', 'q'];

const KNIGHT_DIRS = [-33, -31, -18, -14, 14, 18, 31, 33];
const BISHOP_DIRS = [-17, -15, 15, 17];
const ROOK_DIRS = [-16, -1, 1, 16];
const QUEEN_DIRS = [-17, -16, -15, -1, 1, 15, 16, 17];

// Castling rights mask per 0x88 square
const CASTLE_MASK = new Uint8Array(128);
CASTLE_MASK.fill(15);
CASTLE_MASK[0x74] = 12; // e1 clears WK|WQ
CASTLE_MASK[0x77] = 14; // h1 clears WK
CASTLE_MASK[0x70] = 13; // a1 clears WQ
CASTLE_MASK[0x04] = 3;  // e8 clears BK|BQ
CASTLE_MASK[0x07] = 11; // h8 clears BK
CASTLE_MASK[0x00] = 7;  // a8 clears BQ

// Tapered PeSTO-inspired Middlegame / Endgame Piece Values & Phase Weights
const MG_VAL = [0, 82, 337, 365, 477, 1025, 20000];
const EG_VAL = [0, 94, 281, 297, 512, 936, 20000];
const PHASE_WT = [0, 0, 1, 1, 2, 4, 0];
const MVV_VAL = [0, 100, 320, 330, 500, 900, 10000];

// Tapered Piece-Square Tables (indexed 0..63 from White's perspective, a8=0 .. h1=63)
const MG_PST = [
  null,
  [ // Pawn MG
      0,   0,   0,   0,   0,   0,   0,   0,
     98, 134,  61,  95,  68, 126,  34, -11,
     -6,   7,  26,  31,  65,  56,  25, -20,
    -14,  13,   6,  21,  23,  12,  17, -23,
    -27,  -2,  -5,  12,  17,   6,  10, -25,
    -26,  -4,  -4, -10,   3,   3,  33, -12,
    -35,  -1, -20, -23, -15,  24,  38, -22,
      0,   0,   0,   0,   0,   0,   0,   0,
  ],
  [ // Knight MG
   -167, -89, -34, -49,  61, -97, -15,-107,
    -73, -41,  72,  36,  23,  62,   7, -17,
    -47,  60,  37,  65,  84, 129,  73,  44,
     -9,  17,  19,  53,  37,  69,  18,  22,
    -13,   4,  16,  13,  28,  19,  21,  -8,
    -23,  -9,  12,  10,  19,  17,  25, -16,
    -29, -53, -12,  -3,  -1,  18, -14, -19,
   -105, -21, -58, -33, -17, -28, -19, -23,
  ],
  [ // Bishop MG
    -29,   4, -82, -37, -25, -42,   7,  -8,
    -26,  16, -18, -13,  30,  59,  18, -47,
    -16,  37,  43,  40,  35,  50,  37,  -2,
     -4,   5,  19,  50,  37,  37,   7,  -2,
     -6,  13,  13,  26,  34,  12,  10,   4,
      0,  15,  15,  15,  14,  27,  18,  10,
      4,  15,  16,   0,   7,  21,  33,   1,
    -33,  -3, -14, -21, -13, -12, -39, -21,
  ],
  [ // Rook MG
     32,  42,  32,  51,  63,   9,  31,  43,
     27,  32,  58,  62,  80,  67,  26,  44,
     -5,  19,  26,  36,  17,  45,  61,  16,
    -24, -11,   7,  26,  24,  35,  -8, -20,
    -36, -26, -12,  -1,   9,  -7,   6, -23,
    -45, -25, -16, -17,   3,   0,  -5, -33,
    -44, -16, -20,  -9,  -1,  11,  -6, -71,
    -19, -13,   1,  17,  16,   7, -37, -26,
  ],
  [ // Queen MG
    -28,   0,  29,  12,  59,  44,  43,  45,
    -24, -39,  -5,   1, -16,  57,  28,  54,
    -13, -17,   7,   8,  29,  56,  47,  57,
    -27, -27, -16, -16,  -1,  17,  -2,   1,
     -9, -26,  -9, -10,  -2,  -4,   3,  -3,
    -14,   2, -11,  -2,  -5,   2,  14,   5,
    -35,  -8,  11,   2,   8,  15,  -3,   1,
     -1, -18,  -9,  10, -15, -25, -31, -50,
  ],
  [ // King MG (encourages safe castling)
    -65,  23,  16, -15, -56, -34,   2,  13,
     29,  -1, -20,  -7,  -8,  -4, -38, -29,
     -9,  24,   2, -16, -20,   6,  22, -22,
    -17, -20, -12, -27, -30, -25, -14, -36,
    -49,  -1, -27, -39, -46, -44, -33, -51,
    -14, -14, -22, -46, -44, -30, -15, -27,
      1,   7,  -8, -64, -43, -16,   9,   8,
    -15,  36,  12, -54,   8, -28,  24,  14,
  ],
];

const EG_PST = [
  null,
  [ // Pawn EG (strong passed/advancing pawn urge)
      0,   0,   0,   0,   0,   0,   0,   0,
    178, 173, 158, 134, 147, 132, 165, 187,
     94, 100,  85,  67,  56,  53,  82,  84,
     32,  24,  13,   5,  -2,   4,  17,  17,
     13,   9,  -3,  -7,  -7,  -8,   3,  -1,
      4,   7,  -6,   1,   0,  -5,  -1,  -8,
     13,   8,   8,  10,  13,   0,   2,  -7,
      0,   0,   0,   0,   0,   0,   0,   0,
  ],
  [ // Knight EG
    -58, -38, -13, -28, -31, -27, -63, -99,
    -25,  -8, -25,  -2,  -9, -25, -24, -52,
    -24, -20,  10,   9,  -1,  -9, -19, -41,
    -17,   3,  22,  22,  22,  11,   8, -18,
    -18,  -6,  16,  25,  16,  17,   4, -18,
    -23,  -3,  -1,  15,  10,  -3, -20, -22,
    -42, -20, -10,  -5,  -2, -20, -23, -44,
    -29, -51, -23, -15, -22, -18, -50, -64,
  ],
  [ // Bishop EG
    -14, -21, -11,  -8,  -7,  -9, -17, -24,
     -8,  -4,   7, -12,  -3, -13,  -4, -14,
      2,  -8,   0,  -1,  -2,   6,   0,   4,
     -3,   9,  12,   9,  14,  10,   3,   2,
     -6,   3,  13,  19,   7,  10,  -3,  -9,
    -12,  -3,   8,  10,  13,   3,  -7, -15,
    -14, -18,  -7,  -1,   4,  -9, -15, -27,
    -23,  -9, -23,  -5,  -9, -16,  -5, -17,
  ],
  [ // Rook EG
     13,  10,  18,  15,  12,  12,   8,   5,
     11,  13,  13,  11,  -3,   3,   8,   3,
      7,   7,   7,   5,   4,  -3,  -5,  -3,
      4,   3,  13,   1,   2,   1,  -1,   2,
      3,   5,   8,   4,  -5,  -6,  -8, -11,
     -4,   0,  -5,  -1,  -7, -12,  -8, -16,
     -6,  -6,   0,   2,  -9,  -9, -11,  -3,
     -9,   2,   3,  -1,  -5, -13,   4, -20,
  ],
  [ // Queen EG
     -9,  22,  22,  27,  27,  19,  10,  20,
    -17,  20,  32,  41,  58,  25,  30,   0,
    -20,   6,   9,  49,  47,  35,  19,   9,
      3,  22,  24,  45,  57,  40,  57,  36,
    -18,  28,  19,  47,  31,  34,  39,  23,
    -16, -27,  15,   6,   9,  17,  10,   5,
    -22, -23, -30, -16, -16, -23, -36, -32,
    -33, -28, -22, -43,  -5, -32, -20, -41,
  ],
  [ // King EG (active centralization)
    -74, -35, -18, -18, -11,  15,   4, -17,
    -12,  17,  14,  17,  17,  38,  23,  11,
     10,  17,  23,  15,  20,  45,  44,  13,
     -8,  22,  24,  27,  26,  33,  26,   3,
    -18,  -4,  21,  24,  27,  23,   9, -11,
    -19,  -3,  11,  21,  23,  16,   7,  -9,
    -27, -11,   4,  13,  14,   4,  -5, -17,
    -53, -34, -21, -11, -28, -14, -24, -43,
  ],
];

// Deterministic PRNG for Zobrist hashing
function makeRng(seed) {
  let x = seed >>> 0;
  return () => {
    x ^= x << 13;
    x ^= x >>> 17;
    x ^= x << 5;
    return x >>> 0;
  };
}
const rng = makeRng(0xC0FFEE42);
const Z_PIECE_LO = new Uint32Array(16 * 128);
const Z_PIECE_HI = new Uint32Array(16 * 128);
for (let i = 0; i < Z_PIECE_LO.length; i++) {
  Z_PIECE_LO[i] = rng();
  Z_PIECE_HI[i] = rng();
}
const Z_SIDE_LO = rng();
const Z_SIDE_HI = rng();
const Z_CASTLE_LO = new Uint32Array(16);
const Z_CASTLE_HI = new Uint32Array(16);
for (let i = 0; i < 16; i++) {
  Z_CASTLE_LO[i] = rng();
  Z_CASTLE_HI[i] = rng();
}
const Z_EP_LO = new Uint32Array(129);
const Z_EP_HI = new Uint32Array(129);
for (let i = 0; i < 129; i++) {
  Z_EP_LO[i] = rng();
  Z_EP_HI[i] = rng();
}

// Compact Master Opening Book (keyed by FEN board + turn + castling)
const OPENING_BOOK = {
  'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq': ['e2e4', 'd2d4', 'c2c4', 'g1f3'],
  // vs 1.e4
  'rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq': ['c7c5', 'e7e5', 'e7e6', 'c7c6'],
  'rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq': ['g1f3', 'f1c4', 'b1c3'],
  'rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq': ['b8c6', 'g8f6'],
  'r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq': ['f1b5', 'f1c4', 'd2d4'],
  'r1bqkbnr/pppp1ppp/2n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R b KQkq': ['a7a6', 'g8f6'],
  'r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq': ['f8c5', 'g8f6'],
  // Sicilian
  'rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq': ['g1f3', 'b1c3', 'c2c3'],
  'rnbqkbnr/pp1ppppp/8/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq': ['d7d6', 'b8c6', 'e7e6'],
  'rnbqkbnr/pp2pppp/3p4/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq': ['d2d4', 'f1b5'],
  'rnbqkbnr/pp2pppp/3p4/2p5/3PP3/5N2/PPP2PPP/RNBQKB1R b KQkq': ['c5d4'],
  'rnbqkbnr/pp2pppp/3p4/8/3pP3/5N2/PPP2PPP/RNBQKB1R w KQkq': ['f3d4'],
  'rnbqkbnr/pp2pppp/3p4/8/3NP3/8/PPP2PPP/RNBQKB1R b KQkq': ['g8f6'],
  'rnbqkb1r/pp2pppp/3p1n2/8/3NP3/8/PPP2PPP/RNBQKB1R w KQkq': ['b1c3'],
  'rnbqkb1r/pp2pppp/3p1n2/8/3NP3/2N5/PPP2PPP/R1BQKB1R b KQkq': ['a7a6', 'b8c6', 'g7g6'],
  // French & Caro-Kann
  'rnbqkbnr/pppp1ppp/4p3/8/4P3/8/PPPP1PPP/RNBQKBNR w KQkq': ['d2d4'],
  'rnbqkbnr/pppp1ppp/4p3/8/3PP3/8/PPP2PPP/RNBQKBNR b KQkq': ['d7d5'],
  'rnbqkbnr/pp1ppppp/2p5/8/4P3/8/PPPP1PPP/RNBQKBNR w KQkq': ['d2d4'],
  'rnbqkbnr/pp1ppppp/2p5/8/3PP3/8/PPP2PPP/RNBQKBNR b KQkq': ['d7d5'],
  // vs 1.d4
  'rnbqkbnr/pppppppp/8/8/3P4/8/PPP1PPPP/RNBQKBNR b KQkq': ['g8f6', 'd7d5'],
  'rnbqkbnr/ppp1pppp/8/3p4/3P4/8/PPP1PPPP/RNBQKBNR w KQkq': ['c2c4', 'g1f3', 'c1f4'],
  'rnbqkbnr/ppp1pppp/8/3p4/2PP4/8/PP2PPPP/RNBQKBNR b KQkq': ['e7e6', 'c7c6'],
  'rnbqkb1r/pppppppp/5n2/8/3P4/8/PPP1PPPP/RNBQKBNR w KQkq': ['c2c4', 'g1f3', 'c1f4'],
  'rnbqkb1r/pppppppp/5n2/8/2PP4/8/PP2PPPP/RNBQKBNR b KQkq': ['e7e6', 'g7g6'],
  'rnbqkb1r/pppp1ppp/4pn2/8/2PP4/8/PP2PPPP/RNBQKBNR w KQkq': ['b1c3', 'g1f3'],
  'rnbqkb1r/pppppp1p/5np1/8/2PP4/8/PP2PPPP/RNBQKBNR w KQkq': ['b1c3', 'g1f3'],
  // vs 1.c4 & 1.Nf3
  'rnbqkbnr/pppppppp/8/8/2P5/8/PP1PPPPP/RNBQKBNR b KQkq': ['e7e5', 'g8f6', 'c7c5'],
  'rnbqkbnr/pppppppp/8/8/8/5N2/PPPPPPPP/RNBQKB1R b KQkq': ['d7d5', 'g8f6', 'c7c5'],
  // Extended Grandmaster Repertoire (Ruy Lopez, Italian, Sicilian Najdorf/Dragon, QGD, King's Indian, French, London)
  'r1bqkbnr/pppp1ppp/2n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R b KQkq': ['a7a6', 'g8f6'],
  'r1bqkbnr/1ppp1ppp/p1n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R w KQkq': ['b5a4', 'b5c6'],
  'r1bqkbnr/1ppp1ppp/p1n5/4p3/B3P3/5N2/PPPP1PPP/RNBQK2R b KQkq': ['g8f6', 'b7b5'],
  'r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq': ['f8c5', 'g8f6'],
  'r1bqk1nr/pppp1ppp/2n5/2b1p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq': ['c2c3', 'd2d3', 'e1g1'],
  'r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq': ['d2d3', 'f3g5'],
  'rnbqkbnr/pp2pppp/3p4/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq': ['d2d4', 'f1b5'],
  'rnbqkbnr/pp2pppp/3p4/8/3NP3/8/PPP2PPP/RNBQKB1R b KQkq': ['g8f6'],
  'rnbqkb1r/pp2pppp/3p1n2/8/3NP3/2N5/PPP2PPP/R1BQKB1R b KQkq': ['a7a6', 'g7g6', 'b8c6'],
  'rnbqkb1r/1p2pppp/p2p1n2/8/3NP3/2N5/PPP2PPP/R1BQKB1R w KQkq': ['c1e3', 'f1e2', 'c1g5'],
  'rnbqkbnr/ppp2ppp/4p3/3p4/3PP3/8/PPP2PPP/RNBQKBNR w KQkq': ['b1c3', 'b1d2', 'e4e5'],
  'rnbqkbnr/ppp2ppp/4p3/3p4/3PP3/2N5/PPP2PPP/R1BQKBNR b KQkq': ['g8f6', 'f8b4'],
  'rnbqkbnr/ppp2ppp/4p3/3p4/2PP4/8/PP2PPPP/RNBQKBNR w KQkq': ['b1c3', 'g1f3'],
  'rnbqkbnr/pp2pppp/2p5/3p4/2PP4/8/PP2PPPP/RNBQKBNR w KQkq': ['g1f3', 'b1c3'],
  'rnbqkb1r/ppp1pppp/5n2/3p4/3P1B2/8/PPP1PPPP/RNBQKBNR b KQkq': ['c7c5', 'e7e6', 'c8f5'],
  'rnbqkb1r/pppppp1p/5np1/8/2PP4/2N5/PP2PPPP/R1BQKBNR b KQkq': ['f8g7', 'd7d5'],
  'rnbqk2r/ppppppbp/5np1/8/2PP4/2N5/PP2PPPP/R1BQKBNR w KQkq': ['e2e4', 'g1f3'],
  'rnbqk2r/ppppppbp/5np1/8/2PPP3/2N5/PP3PPP/R1BQKBNR b KQkq': ['d7d6', 'e8g8'],
};

// Persistent Engine State (reused across searches for TT warm-cache!)
const board = new Int8Array(128);
let side = WHITE;
let castling = 0;
let epSq = -1;
let halfmove = 0;
let hashLo = 0;
let hashHi = 0;
const kingSq = new Int32Array(2);

// Undo stack (max 128 plies)
const MAX_PLY = 128;
const undoCap = new Int8Array(MAX_PLY);
const undoCastle = new Uint8Array(MAX_PLY);
const undoEp = new Int16Array(MAX_PLY);
const undoHalf = new Uint16Array(MAX_PLY);
const undoHashLo = new Uint32Array(MAX_PLY);
const undoHashHi = new Uint32Array(MAX_PLY);

// Move buffers per ply (zero allocation during search!)
const moveBuf = new Int32Array(MAX_PLY * 256);
const scoreBuf = new Int32Array(MAX_PLY * 256);

// Transposition Table
const ttKeyHi = new Uint32Array(TT_SIZE);
const ttScore = new Int32Array(TT_SIZE);
const ttMove = new Int32Array(TT_SIZE);
const ttDepthFlag = new Uint16Array(TT_SIZE); // (depth << 3) | flag

// Killer Moves & History Heuristic
const killer1 = new Int32Array(MAX_PLY);
const killer2 = new Int32Array(MAX_PLY);
const historyTable = new Int32Array(16 * 128);

// Search control
let nodes = 0;
let stopTime = 0;
let aborted = false;
let aggressiveMode = false;
const repSet = new Set();
const pathHashes = new Uint32Array(MAX_PLY);

function sqToAlgebraic(sq) {
  return FILES[sq & 7] + (8 - (sq >> 4));
}

function algebraicToSq(str) {
  if (!str || str.length < 2) return -1;
  const f = str.charCodeAt(0) - 97;
  const r = 8 - parseInt(str[1], 10);
  if (f < 0 || f > 7 || r < 0 || r > 7) return -1;
  return (r << 4) | f;
}

function packMove(from, to, piece, captured, promo, flags) {
  return from | (to << 7) | (piece << 14) | (captured << 18) | (promo << 22) | (flags << 26);
}

function moveToObj(m) {
  const from = m & 127;
  const to = (m >> 7) & 127;
  const promo = (m >> 22) & 15;
  const obj = { from: sqToAlgebraic(from), to: sqToAlgebraic(to) };
  if (promo) obj.promotion = PROMO_CHARS[promo & 7] || 'q';
  return obj;
}

function loadFen(fen) {
  board.fill(EMPTY);
  kingSq[0] = -1;
  kingSq[1] = -1;
  const parts = fen.trim().split(/\s+/);
  const rows = parts[0].split('/');

  const map = {
    P: WP, N: WN, B: WB, R: WR, Q: WQ, K: WK,
    p: BP, n: BN, b: BB, r: BR, q: BQ, k: BK,
  };

  for (let r = 0; r < 8; r++) {
    let f = 0;
    const row = rows[r] || '';
    for (let i = 0; i < row.length; i++) {
      const ch = row[i];
      if (ch >= '1' && ch <= '8') {
        f += parseInt(ch, 10);
      } else {
        const p = map[ch] || EMPTY;
        if (p) {
          const sq = (r << 4) | f;
          board[sq] = p;
          if (p === WK) kingSq[0] = sq;
          else if (p === BK) kingSq[1] = sq;
        }
        f++;
      }
    }
  }

  side = parts[1] === 'b' ? BLACK : WHITE;
  castling = 0;
  const cStr = parts[2] || '-';
  if (cStr.includes('K')) castling |= 1;
  if (cStr.includes('Q')) castling |= 2;
  if (cStr.includes('k')) castling |= 4;
  if (cStr.includes('q')) castling |= 8;

  epSq = parts[3] && parts[3] !== '-' ? algebraicToSq(parts[3]) : -1;
  halfmove = parseInt(parts[4] || '0', 10) || 0;

  // Compute full Zobrist hash
  hashLo = 0;
  hashHi = 0;
  for (let r = 0; r < 8; r++) {
    for (let f = 0; f < 8; f++) {
      const sq = (r << 4) | f;
      const p = board[sq];
      if (p) {
        const idx = (p << 7) | sq;
        hashLo = (hashLo ^ Z_PIECE_LO[idx]) >>> 0;
        hashHi = (hashHi ^ Z_PIECE_HI[idx]) >>> 0;
      }
    }
  }
  if (side === BLACK) {
    hashLo = (hashLo ^ Z_SIDE_LO) >>> 0;
    hashHi = (hashHi ^ Z_SIDE_HI) >>> 0;
  }
  hashLo = (hashLo ^ Z_CASTLE_LO[castling]) >>> 0;
  hashHi = (hashHi ^ Z_CASTLE_HI[castling]) >>> 0;
  if (epSq >= 0) {
    hashLo = (hashLo ^ Z_EP_LO[epSq]) >>> 0;
    hashHi = (hashHi ^ Z_EP_HI[epSq]) >>> 0;
  }
}

function isSquareAttacked(sq, byColor) {
  // 1. Pawn attacks
  if (byColor === WHITE) {
    const p1 = sq + 15;
    if ((p1 & 0x88) === 0 && board[p1] === WP) return true;
    const p2 = sq + 17;
    if ((p2 & 0x88) === 0 && board[p2] === WP) return true;
  } else {
    const p1 = sq - 15;
    if ((p1 & 0x88) === 0 && board[p1] === BP) return true;
    const p2 = sq - 17;
    if ((p2 & 0x88) === 0 && board[p2] === BP) return true;
  }

  // 2. Knight attacks
  const knight = byColor | 2;
  for (let i = 0; i < 8; i++) {
    const t = sq + KNIGHT_DIRS[i];
    if ((t & 0x88) === 0 && board[t] === knight) return true;
  }

  // 3. King attacks
  const king = byColor | 6;
  for (let i = 0; i < 8; i++) {
    const t = sq + QUEEN_DIRS[i];
    if ((t & 0x88) === 0 && board[t] === king) return true;
  }

  // 4. Diagonal sliders (Bishop / Queen)
  const bishop = byColor | 3;
  const queen = byColor | 5;
  for (let i = 0; i < 4; i++) {
    const d = BISHOP_DIRS[i];
    let t = sq + d;
    while ((t & 0x88) === 0) {
      const p = board[t];
      if (p) {
        if (p === bishop || p === queen) return true;
        break;
      }
      t += d;
    }
  }

  // 5. Orthogonal sliders (Rook / Queen)
  const rook = byColor | 4;
  for (let i = 0; i < 4; i++) {
    const d = ROOK_DIRS[i];
    let t = sq + d;
    while ((t & 0x88) === 0) {
      const p = board[t];
      if (p) {
        if (p === rook || p === queen) return true;
        break;
      }
      t += d;
    }
  }

  return false;
}

function generatePseudoMoves(ply, capturesOnly) {
  const base = ply << 8;
  let count = 0;
  const us = side;
  const them = us ^ 8;

  for (let r = 0; r < 8; r++) {
    const rowBase = r << 4;
    for (let f = 0; f < 8; f++) {
      const sq = rowBase | f;
      const p = board[sq];
      if (!p || (p & 8) !== us) continue;
      const type = p & 7;

      if (type === 1) {
        // Pawn
        const dir = us === WHITE ? -16 : 16;
        const startRank = us === WHITE ? 6 : 1;
        const promoRank = us === WHITE ? 0 : 7;
        const one = sq + dir;

        // Forward push
        if ((one & 0x88) === 0 && board[one] === EMPTY) {
          if ((one >> 4) === promoRank) {
            moveBuf[base + count++] = packMove(sq, one, p, 0, us | 5, 0);
            if (!capturesOnly) {
              moveBuf[base + count++] = packMove(sq, one, p, 0, us | 2, 0);
              moveBuf[base + count++] = packMove(sq, one, p, 0, us | 4, 0);
              moveBuf[base + count++] = packMove(sq, one, p, 0, us | 3, 0);
            }
          } else if (!capturesOnly) {
            moveBuf[base + count++] = packMove(sq, one, p, 0, 0, 0);
            if (r === startRank) {
              const two = one + dir;
              if (board[two] === EMPTY) {
                moveBuf[base + count++] = packMove(sq, two, p, 0, 0, FLAG_DBL);
              }
            }
          }
        }

        // Diagonal captures & en passant
        for (let ci = 0; ci < 2; ci++) {
          const capSq = sq + dir + (ci === 0 ? -1 : 1);
          if ((capSq & 0x88) !== 0) continue;
          const target = board[capSq];
          if (target && (target & 8) === them) {
            if ((capSq >> 4) === promoRank) {
              moveBuf[base + count++] = packMove(sq, capSq, p, target, us | 5, 0);
              moveBuf[base + count++] = packMove(sq, capSq, p, target, us | 2, 0);
              if (!capturesOnly) {
                moveBuf[base + count++] = packMove(sq, capSq, p, target, us | 4, 0);
                moveBuf[base + count++] = packMove(sq, capSq, p, target, us | 3, 0);
              }
            } else {
              moveBuf[base + count++] = packMove(sq, capSq, p, target, 0, 0);
            }
          } else if (capSq === epSq) {
            const epPawn = them | 1;
            moveBuf[base + count++] = packMove(sq, capSq, p, epPawn, 0, FLAG_EP);
          }
        }
      } else if (type === 2) {
        // Knight
        for (let i = 0; i < 8; i++) {
          const to = sq + KNIGHT_DIRS[i];
          if ((to & 0x88) !== 0) continue;
          const target = board[to];
          if (!target) {
            if (!capturesOnly) moveBuf[base + count++] = packMove(sq, to, p, 0, 0, 0);
          } else if ((target & 8) === them) {
            moveBuf[base + count++] = packMove(sq, to, p, target, 0, 0);
          }
        }
      } else if (type === 6) {
        // King
        for (let i = 0; i < 8; i++) {
          const to = sq + QUEEN_DIRS[i];
          if ((to & 0x88) !== 0) continue;
          const target = board[to];
          if (!target) {
            if (!capturesOnly) moveBuf[base + count++] = packMove(sq, to, p, 0, 0, 0);
          } else if ((target & 8) === them) {
            moveBuf[base + count++] = packMove(sq, to, p, target, 0, 0);
          }
        }
        // Castling
        if (!capturesOnly) {
          if (us === WHITE && sq === 0x74) {
            if ((castling & 1) && board[0x75] === EMPTY && board[0x76] === EMPTY && board[0x77] === WR) {
              if (!isSquareAttacked(0x74, BLACK) && !isSquareAttacked(0x75, BLACK) && !isSquareAttacked(0x76, BLACK)) {
                moveBuf[base + count++] = packMove(0x74, 0x76, WK, 0, 0, FLAG_CASTLE);
              }
            }
            if ((castling & 2) && board[0x73] === EMPTY && board[0x72] === EMPTY && board[0x71] === EMPTY && board[0x70] === WR) {
              if (!isSquareAttacked(0x74, BLACK) && !isSquareAttacked(0x73, BLACK) && !isSquareAttacked(0x72, BLACK)) {
                moveBuf[base + count++] = packMove(0x74, 0x72, WK, 0, 0, FLAG_CASTLE);
              }
            }
          } else if (us === BLACK && sq === 0x04) {
            if ((castling & 4) && board[0x05] === EMPTY && board[0x06] === EMPTY && board[0x07] === BR) {
              if (!isSquareAttacked(0x04, WHITE) && !isSquareAttacked(0x05, WHITE) && !isSquareAttacked(0x06, WHITE)) {
                moveBuf[base + count++] = packMove(0x04, 0x06, BK, 0, 0, FLAG_CASTLE);
              }
            }
            if ((castling & 8) && board[0x03] === EMPTY && board[0x02] === EMPTY && board[0x01] === EMPTY && board[0x00] === BR) {
              if (!isSquareAttacked(0x04, WHITE) && !isSquareAttacked(0x03, WHITE) && !isSquareAttacked(0x02, WHITE)) {
                moveBuf[base + count++] = packMove(0x04, 0x02, BK, 0, 0, FLAG_CASTLE);
              }
            }
          }
        }
      } else {
        // Sliders: Bishop (3), Rook (4), Queen (5)
        const dirs = type === 3 ? BISHOP_DIRS : type === 4 ? ROOK_DIRS : QUEEN_DIRS;
        for (let i = 0; i < dirs.length; i++) {
          const d = dirs[i];
          let to = sq + d;
          while ((to & 0x88) === 0) {
            const target = board[to];
            if (!target) {
              if (!capturesOnly) moveBuf[base + count++] = packMove(sq, to, p, 0, 0, 0);
            } else {
              if ((target & 8) === them) {
                moveBuf[base + count++] = packMove(sq, to, p, target, 0, 0);
              }
              break;
            }
            to += d;
          }
        }
      }
    }
  }
  return count;
}

function makeMove(m, ply) {
  const from = m & 127;
  const to = (m >> 7) & 127;
  const piece = (m >> 14) & 15;
  const cap = (m >> 18) & 15;
  const promo = (m >> 22) & 15;
  const flags = (m >> 26) & 7;

  undoCap[ply] = cap;
  undoCastle[ply] = castling;
  undoEp[ply] = epSq;
  undoHalf[ply] = halfmove;
  undoHashLo[ply] = hashLo;
  undoHashHi[ply] = hashHi;

  // XOR out old EP & castling
  if (epSq >= 0) {
    hashLo = (hashLo ^ Z_EP_LO[epSq]) >>> 0;
    hashHi = (hashHi ^ Z_EP_HI[epSq]) >>> 0;
  }
  hashLo = (hashLo ^ Z_CASTLE_LO[castling]) >>> 0;
  hashHi = (hashHi ^ Z_CASTLE_HI[castling]) >>> 0;

  // Remove moving piece from origin
  board[from] = EMPTY;
  const fIdx = (piece << 7) | from;
  hashLo = (hashLo ^ Z_PIECE_LO[fIdx]) >>> 0;
  hashHi = (hashHi ^ Z_PIECE_HI[fIdx]) >>> 0;

  // Remove captured piece
  if (cap) {
    const capSq = (flags & FLAG_EP) ? (side === WHITE ? to + 16 : to - 16) : to;
    board[capSq] = EMPTY;
    const cIdx = (cap << 7) | capSq;
    hashLo = (hashLo ^ Z_PIECE_LO[cIdx]) >>> 0;
    hashHi = (hashHi ^ Z_PIECE_HI[cIdx]) >>> 0;
  }

  // Place moving (or promoted) piece
  const placed = promo || piece;
  board[to] = placed;
  const tIdx = (placed << 7) | to;
  hashLo = (hashLo ^ Z_PIECE_LO[tIdx]) >>> 0;
  hashHi = (hashHi ^ Z_PIECE_HI[tIdx]) >>> 0;

  // Update king square & rook if castling
  if ((piece & 7) === 6) {
    kingSq[side === WHITE ? 0 : 1] = to;
    if (flags & FLAG_CASTLE) {
      let rFrom = 0, rTo = 0;
      const rook = side | 4;
      if (to === 0x76) { rFrom = 0x77; rTo = 0x75; }
      else if (to === 0x72) { rFrom = 0x70; rTo = 0x73; }
      else if (to === 0x06) { rFrom = 0x07; rTo = 0x05; }
      else if (to === 0x02) { rFrom = 0x00; rTo = 0x03; }
      board[rFrom] = EMPTY;
      board[rTo] = rook;
      const rfIdx = (rook << 7) | rFrom;
      const rtIdx = (rook << 7) | rTo;
      hashLo = (hashLo ^ Z_PIECE_LO[rfIdx] ^ Z_PIECE_LO[rtIdx]) >>> 0;
      hashHi = (hashHi ^ Z_PIECE_HI[rfIdx] ^ Z_PIECE_HI[rtIdx]) >>> 0;
    }
  }

  // Update castling, EP, halfmove & side
  castling &= CASTLE_MASK[from] & CASTLE_MASK[to];
  hashLo = (hashLo ^ Z_CASTLE_LO[castling]) >>> 0;
  hashHi = (hashHi ^ Z_CASTLE_HI[castling]) >>> 0;

  epSq = (flags & FLAG_DBL) ? ((from + to) >> 1) : -1;
  if (epSq >= 0) {
    hashLo = (hashLo ^ Z_EP_LO[epSq]) >>> 0;
    hashHi = (hashHi ^ Z_EP_HI[epSq]) >>> 0;
  }

  halfmove = (cap || (piece & 7) === 1) ? 0 : halfmove + 1;
  const movedSide = side;
  side ^= 8;
  hashLo = (hashLo ^ Z_SIDE_LO) >>> 0;
  hashHi = (hashHi ^ Z_SIDE_HI) >>> 0;

  // Verify moving side's King is not left in check!
  const kSq = kingSq[movedSide === WHITE ? 0 : 1];
  if (kSq >= 0 && isSquareAttacked(kSq, side)) {
    unmakeMove(m, ply);
    return false;
  }
  return true;
}

function unmakeMove(m, ply) {
  side ^= 8;
  const from = m & 127;
  const to = (m >> 7) & 127;
  const piece = (m >> 14) & 15;
  const cap = undoCap[ply];
  const flags = (m >> 26) & 7;

  board[from] = piece;
  board[to] = EMPTY;

  if (cap) {
    const capSq = (flags & FLAG_EP) ? (side === WHITE ? to + 16 : to - 16) : to;
    board[capSq] = cap;
  }

  if ((piece & 7) === 6) {
    kingSq[side === WHITE ? 0 : 1] = from;
    if (flags & FLAG_CASTLE) {
      const rook = side | 4;
      if (to === 0x76) { board[0x77] = rook; board[0x75] = EMPTY; }
      else if (to === 0x72) { board[0x70] = rook; board[0x73] = EMPTY; }
      else if (to === 0x06) { board[0x07] = rook; board[0x05] = EMPTY; }
      else if (to === 0x02) { board[0x00] = rook; board[0x03] = EMPTY; }
    }
  }

  castling = undoCastle[ply];
  epSq = undoEp[ply];
  halfmove = undoHalf[ply];
  hashLo = undoHashLo[ply];
  hashHi = undoHashHi[ply];
}

// Tapered PeSTO Middlegame + Endgame Evaluation with Pawn Structure, Passed Pawns, Rooks & King Safety
const wPawnFiles = new Int8Array(8);
const bPawnFiles = new Int8Array(8);
const wPawnMinRank = new Int8Array(8); // smallest r (closest to promotion rank 0)
const bPawnMaxRank = new Int8Array(8); // largest r (closest to promotion rank 7)

function evaluate() {
  let mg = 0;
  let eg = 0;
  let phase = 0;
  let wBishops = 0;
  let bBishops = 0;

  wPawnFiles.fill(0);
  bPawnFiles.fill(0);
  wPawnMinRank.fill(8);
  bPawnMaxRank.fill(-1);

  for (let r = 0; r < 8; r++) {
    const rowBase = r << 4;
    for (let f = 0; f < 8; f++) {
      const p = board[rowBase | f];
      if (!p) continue;
      const type = p & 7;
      const isW = (p & 8) === 0;
      const idx = isW ? (r << 3) | f : ((7 - r) << 3) | f;

      phase += PHASE_WT[type];
      if (isW) {
        mg += MG_VAL[type] + MG_PST[type][idx];
        eg += EG_VAL[type] + EG_PST[type][idx];
        if (type === 1) {
          wPawnFiles[f]++;
          if (r < wPawnMinRank[f]) wPawnMinRank[f] = r;
        } else if (type === 3) {
          wBishops++;
        }
      } else {
        mg -= MG_VAL[type] + MG_PST[type][idx];
        eg -= EG_VAL[type] + EG_PST[type][idx];
        if (type === 1) {
          bPawnFiles[f]++;
          if (r > bPawnMaxRank[f]) bPawnMaxRank[f] = r;
        } else if (type === 3) {
          bBishops++;
        }
      }
    }
  }

  // Bishop pair bonus
  if (wBishops >= 2) { mg += 32; eg += 48; }
  if (bBishops >= 2) { mg -= 32; eg -= 48; }

  // Pawn structure: doubled, isolated, and passed pawns!
  const passedEgBonus = [0, 115, 72, 42, 24, 14, 8, 0];
  for (let f = 0; f < 8; f++) {
    const wp = wPawnFiles[f];
    const bp = bPawnFiles[f];
    if (wp > 1) { mg -= (wp - 1) * 14; eg -= (wp - 1) * 22; }
    if (bp > 1) { mg += (bp - 1) * 14; eg += (bp - 1) * 22; }

    if (wp > 0) {
      const hasNeighbor = (f > 0 && wPawnFiles[f - 1] > 0) || (f < 7 && wPawnFiles[f + 1] > 0);
      if (!hasNeighbor) { mg -= 14; eg -= 18; }
      const r = wPawnMinRank[f];
      const blockedAhead =
        (bPawnMaxRank[f] >= 0 && bPawnMaxRank[f] < r) ||
        (f > 0 && bPawnMaxRank[f - 1] >= 0 && bPawnMaxRank[f - 1] < r) ||
        (f < 7 && bPawnMaxRank[f + 1] >= 0 && bPawnMaxRank[f + 1] < r);
      if (!blockedAhead) {
        mg += passedEgBonus[r] >> 1;
        eg += passedEgBonus[r];
      }
    }
    if (bp > 0) {
      const hasNeighbor = (f > 0 && bPawnFiles[f - 1] > 0) || (f < 7 && bPawnFiles[f + 1] > 0);
      if (!hasNeighbor) { mg += 14; eg += 18; }
      const r = bPawnMaxRank[f];
      const blockedAhead =
        (wPawnMinRank[f] < 8 && wPawnMinRank[f] > r) ||
        (f > 0 && wPawnMinRank[f - 1] < 8 && wPawnMinRank[f - 1] > r) ||
        (f < 7 && wPawnMinRank[f + 1] < 8 && wPawnMinRank[f + 1] > r);
      if (!blockedAhead) {
        const invR = 7 - r;
        mg -= passedEgBonus[invR] >> 1;
        eg -= passedEgBonus[invR];
      }
    }
  }

  // Rooks on open / semi-open files + King pawn shield (MG)
  const wk = kingSq[0];
  const bk = kingSq[1];
  if (wk >= 0 && (wk >> 4) >= 6) {
    const kf = wk & 7;
    if (kf >= 5 || kf <= 2) {
      for (let df = -1; df <= 1; df++) {
        const sf = kf + df;
        if (sf >= 0 && sf < 8 && wPawnFiles[sf] > 0 && wPawnMinRank[sf] >= 5) mg += 12;
      }
    }
  }
  if (bk >= 0 && (bk >> 4) <= 1) {
    const kf = bk & 7;
    if (kf >= 5 || kf <= 2) {
      for (let df = -1; df <= 1; df++) {
        const sf = kf + df;
        if (sf >= 0 && sf < 8 && bPawnFiles[sf] > 0 && bPawnMaxRank[sf] <= 2) mg -= 12;
      }
    }
  }

  // Rook open/semi-open file bonus
  for (let r = 0; r < 8; r++) {
    const rowBase = r << 4;
    for (let f = 0; f < 8; f++) {
      const p = board[rowBase | f];
      if (p === WR) {
        if (wPawnFiles[f] === 0) mg += bPawnFiles[f] === 0 ? 22 : 11;
      } else if (p === BR) {
        if (bPawnFiles[f] === 0) mg -= wPawnFiles[f] === 0 ? 22 : 11;
      }
    }
  }

  // Berserker personality: reward pushing pieces aggressively toward enemy King!
  if (aggressiveMode && wk >= 0 && bk >= 0) {
    const wkR = wk >> 4, wkF = wk & 7;
    const bkR = bk >> 4, bkF = bk & 7;
    let attack = 0;
    for (let r = 0; r < 8; r++) {
      const rowBase = r << 4;
      for (let f = 0; f < 8; f++) {
        const p = board[rowBase | f];
        if (!p) continue;
        const t = p & 7;
        if (t === 1 || t === 6) continue;
        if ((p & 8) === 0) {
          attack += (7 - (Math.abs(r - bkR) + Math.abs(f - bkF)) * 0.5) * (t === 5 ? 4 : 2);
        } else {
          attack -= (7 - (Math.abs(r - wkR) + Math.abs(f - wkF)) * 0.5) * (t === 5 ? 4 : 2);
        }
      }
    }
    mg += attack | 0;
  }

  const pClamped = phase > 24 ? 24 : phase;
  const total = ((mg * pClamped + eg * (24 - pClamped)) / 24) | 0;
  return side === WHITE ? total : -total;
}

function scoreMoves(ply, count, ttBest) {
  const base = ply << 8;
  const k1 = killer1[ply];
  const k2 = killer2[ply];
  for (let i = 0; i < count; i++) {
    const m = moveBuf[base + i];
    if (m === ttBest) {
      scoreBuf[base + i] = 2000000;
      continue;
    }
    const cap = (m >> 18) & 15;
    const promo = (m >> 22) & 15;
    if (cap) {
      const piece = (m >> 14) & 15;
      scoreBuf[base + i] = 1000000 + MVV_VAL[cap & 7] * 10 - MVV_VAL[piece & 7];
    } else if (promo) {
      scoreBuf[base + i] = 950000 + MVV_VAL[promo & 7];
    } else if (m === k1) {
      scoreBuf[base + i] = 850000;
    } else if (m === k2) {
      scoreBuf[base + i] = 800000;
    } else {
      const piece = (m >> 14) & 15;
      const to = (m >> 7) & 127;
      scoreBuf[base + i] = historyTable[(piece << 7) | to];
    }
  }
}

function pickBestMove(base, start, count) {
  let bestIdx = start;
  let bestScore = scoreBuf[base + start];
  for (let i = start + 1; i < count; i++) {
    const s = scoreBuf[base + i];
    if (s > bestScore) {
      bestScore = s;
      bestIdx = i;
    }
  }
  if (bestIdx !== start) {
    const tm = moveBuf[base + start];
    moveBuf[base + start] = moveBuf[base + bestIdx];
    moveBuf[base + bestIdx] = tm;
    const ts = scoreBuf[base + start];
    scoreBuf[base + start] = scoreBuf[base + bestIdx];
    scoreBuf[base + bestIdx] = ts;
  }
  return moveBuf[base + start];
}

function quiescence(alpha, beta, ply, qDepth) {
  nodes++;
  if ((nodes & 2047) === 0 && performance.now() >= stopTime) {
    aborted = true;
    return 0;
  }

  const standPat = evaluate();
  if (standPat >= beta) return beta;
  if (standPat > alpha) alpha = standPat;
  if (qDepth <= 0 || ply >= MAX_PLY - 2) return alpha;

  const count = generatePseudoMoves(ply, true);
  if (count === 0) return alpha;
  scoreMoves(ply, count, 0);

  const base = ply << 8;
  for (let i = 0; i < count; i++) {
    const m = pickBestMove(base, i, count);
    // Delta pruning: skip hopeless captures far below alpha
    const cap = (m >> 18) & 15;
    const promo = (m >> 22) & 15;
    if (!promo && cap && standPat + MVV_VAL[cap & 7] + 180 < alpha) continue;

    if (!makeMove(m, ply)) continue;
    const score = -quiescence(-beta, -alpha, ply + 1, qDepth - 1);
    unmakeMove(m, ply);

    if (aborted) return 0;
    if (score >= beta) return beta;
    if (score > alpha) alpha = score;
  }
  return alpha;
}

function hasNonPawnMaterial() {
  for (let r = 0; r < 8; r++) {
    const rowBase = r << 4;
    for (let f = 0; f < 8; f++) {
      const p = board[rowBase | f];
      if (p && (p & 8) === side) {
        const t = p & 7;
        if (t >= 2 && t <= 5) return true;
      }
    }
  }
  return false;
}

function isRepetition(ply) {
  if (halfmove >= 100) return true;
  const h = hashLo;
  for (let i = ply - 2; i >= 0; i -= 2) {
    if (pathHashes[i] === h) return true;
  }
  if (ply > 0 && repSet.has(h)) return true;
  return false;
}

function negamax(depth, alpha, beta, ply, allowNull) {
  nodes++;
  if ((nodes & 2047) === 0 && performance.now() >= stopTime) {
    aborted = true;
    return 0;
  }

  if (ply > 0 && isRepetition(ply)) return 0;

  const inCheck = isSquareAttacked(kingSq[side === WHITE ? 0 : 1], side ^ 8);
  if (inCheck && ply < MAX_PLY - 4) depth++; // Check extension!

  if (depth <= 0 || ply >= MAX_PLY - 2) {
    return quiescence(alpha, beta, ply, 10);
  }

  // Transposition Table Probe
  const ttIdx = hashLo & TT_MASK;
  let ttBest = 0;
  if (ttKeyHi[ttIdx] === hashHi) {
    ttBest = ttMove[ttIdx];
    const df = ttDepthFlag[ttIdx];
    const ttD = df >> 3;
    const flag = df & 7;
    if (ttD >= depth && ply > 0) {
      let s = ttScore[ttIdx];
      if (s > MATE - 200) s -= ply;
      else if (s < -MATE + 200) s += ply;
      if (flag === TT_EXACT) return s;
      if (flag === TT_LOWER && s >= beta) return s;
      if (flag === TT_UPPER && s <= alpha) return s;
    }
  }

  pathHashes[ply] = hashLo;

  // Null-Move Pruning (skips turn when safely ahead to prune cut-nodes!)
  if (allowNull && !inCheck && depth >= 3 && ply > 0 && hasNonPawnMaterial()) {
    const savedEp = epSq;
    const savedLo = hashLo;
    const savedHi = hashHi;
    if (epSq >= 0) {
      hashLo = (hashLo ^ Z_EP_LO[epSq]) >>> 0;
      hashHi = (hashHi ^ Z_EP_HI[epSq]) >>> 0;
      epSq = -1;
    }
    side ^= 8;
    hashLo = (hashLo ^ Z_SIDE_LO) >>> 0;
    hashHi = (hashHi ^ Z_SIDE_HI) >>> 0;

    const R = depth >= 6 ? 3 : 2;
    const nullScore = -negamax(depth - 1 - R, -beta, -beta + 1, ply + 1, false);

    side ^= 8;
    epSq = savedEp;
    hashLo = savedLo;
    hashHi = savedHi;

    if (aborted) return 0;
    if (nullScore >= beta) return beta;
  }

  const count = generatePseudoMoves(ply, false);
  scoreMoves(ply, count, ttBest);

  const origAlpha = alpha;
  const base = ply << 8;
  let legalMoves = 0;
  let bestMove = 0;
  let bestScore = -INF;

  for (let i = 0; i < count; i++) {
    const m = pickBestMove(base, i, count);
    if (!makeMove(m, ply)) continue;
    legalMoves++;

    const cap = (m >> 18) & 15;
    const promo = (m >> 22) & 15;
    let score;

    if (legalMoves === 1) {
      score = -negamax(depth - 1, -beta, -alpha, ply + 1, true);
    } else {
      // Late Move Reductions (LMR) on quiet late moves
      let reduction = 0;
      if (depth >= 3 && legalMoves >= 4 && !inCheck && !cap && !promo) {
        reduction = legalMoves >= 10 && depth >= 5 ? 2 : 1;
      }
      score = -negamax(depth - 1 - reduction, -alpha - 1, -alpha, ply + 1, true);
      if (score > alpha && reduction > 0) {
        score = -negamax(depth - 1, -alpha - 1, -alpha, ply + 1, true);
      }
      if (score > alpha && score < beta) {
        score = -negamax(depth - 1, -beta, -alpha, ply + 1, true);
      }
    }

    unmakeMove(m, ply);
    if (aborted) return 0;

    if (score > bestScore) {
      bestScore = score;
      bestMove = m;
      if (score > alpha) {
        alpha = score;
        if (alpha >= beta) {
          // Quiet beta cutoff -> update Killer Moves & History Heuristic
          if (!cap && !promo) {
            if (killer1[ply] !== m) {
              killer2[ply] = killer1[ply];
              killer1[ply] = m;
            }
            const piece = (m >> 14) & 15;
            const to = (m >> 7) & 127;
            const hIdx = (piece << 7) | to;
            historyTable[hIdx] = Math.min(500000, historyTable[hIdx] + depth * depth);
          }
          break;
        }
      }
    }
  }

  if (legalMoves === 0) {
    return inCheck ? -MATE + ply : 0;
  }

  // Store in Transposition Table
  let storeScore = bestScore;
  if (storeScore > MATE - 200) storeScore += ply;
  else if (storeScore < -MATE + 200) storeScore -= ply;
  const flag = bestScore <= origAlpha ? TT_UPPER : bestScore >= beta ? TT_LOWER : TT_EXACT;
  ttKeyHi[ttIdx] = hashHi;
  ttScore[ttIdx] = storeScore;
  ttMove[ttIdx] = bestMove;
  ttDepthFlag[ttIdx] = (depth << 3) | flag;

  return bestScore;
}

function searchBestMove({ fen, level = 2, timeBudgetMs = null, recentFens = [], useBook = true }) {
  loadFen(fen);

  // Build repetition set from recent positions
  repSet.clear();
  if (recentFens && recentFens.length > 0) {
    const savedFen = fen;
    for (let i = Math.max(0, recentFens.length - 20); i < recentFens.length; i++) {
      loadFen(recentFens[i]);
      repSet.add(hashLo);
    }
    loadFen(savedFen);
  }

  // Opening Book lookup (instant 0ms varied GM responses on Levels 2/3/4!)
  if (useBook && level >= 2) {
    const keyParts = fen.trim().split(/\s+/);
    const bookKey = `${keyParts[0]} ${keyParts[1]} ${keyParts[2] || '-'}`;
    const choices = OPENING_BOOK[bookKey];
    if (choices && choices.length > 0) {
      const pick = choices[Math.floor(Math.random() * choices.length)];
      return {
        move: { from: pick.slice(0, 2), to: pick.slice(2, 4), promotion: pick[4] || undefined },
        evalCp: 0,
        depth: 0,
        nodes: 1,
        book: true,
      };
    }
  }

  // Configure personality & iterative deepening budget by level:
  // 1: Squire (Casual ~900), 2: Iron Vanguard (Club ~1450), 3: Grand Marshal (Master ~2050+), 4: Berserker (Aggressive ~1800)
  aggressiveMode = level === 4;
  const maxDepth = level === 1 ? 2 : level === 2 ? 5 : level === 4 ? 6 : 8;
  const budget = timeBudgetMs || (level === 1 ? 110 : level === 2 ? 320 : level === 4 ? 520 : 850);

  // Decay history table slightly between moves
  for (let i = 0; i < historyTable.length; i++) historyTable[i] >>= 2;
  killer1.fill(0);
  killer2.fill(0);

  nodes = 0;
  aborted = false;
  stopTime = performance.now() + budget;

  // Gather all legal root moves first
  const pseudoCount = generatePseudoMoves(0, false);
  const rootMoves = [];
  for (let i = 0; i < pseudoCount; i++) {
    const m = moveBuf[i];
    if (makeMove(m, 0)) {
      rootMoves.push(m);
      unmakeMove(m, 0);
    }
  }
  if (rootMoves.length === 0) return null;
  if (rootMoves.length === 1) {
    return { move: moveToObj(rootMoves[0]), evalCp: evaluate() * (side === WHITE ? 1 : -1), depth: 1, nodes: 1 };
  }

  let bestMove = rootMoves[0];
  let bestEval = 0;
  let completedDepth = 0;
  pathHashes[0] = hashLo;

  // Iterative Deepening with clean root PV ordering
  for (let d = 1; d <= maxDepth; d++) {
    let alpha = -INF;
    const beta = INF;
    let iterBest = rootMoves[0];
    let iterBestScore = -INF;
    let iterAborted = false;

    // Order previous PV best move first at root
    const pvIdx = rootMoves.indexOf(bestMove);
    if (pvIdx > 0) {
      const tmp = rootMoves[0];
      rootMoves[0] = rootMoves[pvIdx];
      rootMoves[pvIdx] = tmp;
    }

    for (let i = 0; i < rootMoves.length; i++) {
      const m = rootMoves[i];
      if (!makeMove(m, 0)) continue;
      let sc;
      if (i === 0) {
        sc = -negamax(d - 1, -beta, -alpha, 1, true);
      } else {
        sc = -negamax(d - 1, -alpha - 1, -alpha, 1, true);
        if (sc > alpha && !aborted) {
          sc = -negamax(d - 1, -beta, -alpha, 1, true);
        }
      }
      unmakeMove(m, 0);

      if (aborted) {
        iterAborted = true;
        break;
      }

      // Level 1 Casual adds human-like inaccuracy noise so beginners can beat Squire
      if (level === 1 && d === maxDepth) {
        sc += ((Math.random() - 0.5) * 190) | 0;
      } else if (level === 2 && d >= 4) {
        sc += ((Math.random() - 0.5) * 28) | 0;
      }

      if (sc > iterBestScore) {
        iterBestScore = sc;
        iterBest = m;
      }
      if (sc > alpha) alpha = sc;
    }

    if (!iterAborted) {
      bestMove = iterBest;
      bestEval = iterBestScore;
      completedDepth = d;
      // Stop early if forced checkmate found
      if (Math.abs(bestEval) > MATE - 200) break;
    } else {
      break;
    }

    // Don't start another deep ply if >55% of time budget is already consumed
    if (performance.now() >= stopTime - budget * 0.45 && d >= 2) break;
  }

  // Convert evalCp to White's perspective (positive = White advantage)
  const whiteCp = side === WHITE ? bestEval : -bestEval;
  return {
    move: moveToObj(bestMove),
    evalCp: whiteCp,
    depth: completedDepth,
    nodes,
  };
}

// Extract Principal Variation (PV) up to maxLen plies from Transposition Table
function extractPVSafe(rootMove, maxLen = 5) {
  const rawMoves = [];
  const objs = [];
  const seen = new Set();
  let curMove = rootMove;
  let ply = 0;

  while (curMove && ply < maxLen) {
    if (!makeMove(curMove, ply)) break;
    rawMoves.push(curMove);
    objs.push(moveToObj(curMove));
    if (seen.has(hashLo)) {
      ply++;
      break;
    }
    seen.add(hashLo);
    ply++;
    const ttIdx = hashLo & TT_MASK;
    const nextMove = ttKeyHi[ttIdx] === hashHi ? ttMove[ttIdx] : 0;
    if (!nextMove) break;
    const pCount = generatePseudoMoves(ply, false);
    const base = ply << 8;
    let found = false;
    for (let i = 0; i < pCount; i++) {
      if (moveBuf[base + i] === nextMove) {
        found = true;
        break;
      }
    }
    curMove = found ? nextMove : 0;
  }

  for (let i = rawMoves.length - 1; i >= 0; i--) {
    unmakeMove(rawMoves[i], i);
  }
  return objs;
}

// Pro Multi-PV Off-Thread Analysis (Top-K Candidate Lines with Depth, Centipawns, Mate Distance & PV!)
function analyzeMultiPV({ fen, multiPV = 3, timeBudgetMs = 620 }) {
  loadFen(fen);
  repSet.clear();
  aggressiveMode = false;

  for (let i = 0; i < historyTable.length; i++) historyTable[i] >>= 2;
  killer1.fill(0);
  killer2.fill(0);

  nodes = 0;
  aborted = false;
  const budget = Math.max(180, Math.min(2400, timeBudgetMs || 620));
  stopTime = performance.now() + budget;

  const pseudoCount = generatePseudoMoves(0, false);
  const rootMoves = [];
  for (let i = 0; i < pseudoCount; i++) {
    const m = moveBuf[i];
    if (makeMove(m, 0)) {
      rootMoves.push(m);
      unmakeMove(m, 0);
    }
  }
  if (rootMoves.length === 0) return { depth: 0, nodes: 0, lines: [] };

  const k = Math.min(Math.max(1, multiPV), rootMoves.length);
  const maxDepth = 6;
  let completedDepth = 0;
  let bestLines = [];
  pathHashes[0] = hashLo;

  for (let d = 1; d <= maxDepth; d++) {
    const scored = [];
    let iterAborted = false;

    for (let i = 0; i < rootMoves.length; i++) {
      const m = rootMoves[i];
      if (!makeMove(m, 0)) continue;
      let sc;
      if (i < k || d <= 2) {
        // Full-window search for top K candidate moves so their exact centipawn scores stay accurate
        sc = -negamax(d - 1, -INF, INF, 1, true);
      } else {
        // Fast Multi-PV scout pruning: skip deep subtrees proven worse than the current K-th best line!
        scored.sort((a, b) => b.sc - a.sc);
        const kthScore = scored[k - 1].sc;
        sc = -negamax(d - 1, -(kthScore + 1), -kthScore, 1, true);
        if (!aborted && sc > kthScore) {
          sc = -negamax(d - 1, -INF, -kthScore, 1, true);
        }
      }
      unmakeMove(m, 0);
      if (aborted) {
        iterAborted = true;
        break;
      }
      scored.push({ m, sc });
    }

    if (!iterAborted) {
      scored.sort((a, b) => b.sc - a.sc);
      // Re-order rootMoves by latest scores for faster next-depth cutoffs
      for (let i = 0; i < scored.length; i++) rootMoves[i] = scored[i].m;
      completedDepth = d;
      bestLines = scored.slice(0, k).map(({ m, sc }) => {
        const whiteScore = side === WHITE ? sc : -sc;
        let mate = null;
        if (Math.abs(sc) > MATE - 200) {
          const plies = Math.max(1, MATE - Math.abs(sc));
          const movesToMate = Math.ceil(plies / 2);
          mate = whiteScore > 0 ? movesToMate : -movesToMate;
        }
        const pv = extractPVSafe(m, 5);
        return {
          move: moveToObj(m),
          evalCp: whiteScore,
          mate,
          pv,
        };
      });
    } else {
      break;
    }

    if (performance.now() >= stopTime - budget * 0.42 && d >= 2) break;
  }

  return { depth: completedDepth, nodes, lines: bestLines };
}

// Worker Message Listener
self.onmessage = (e) => {
  const { id, type, fen, level, timeBudgetMs, recentFens, useBook, multiPV } = e.data || {};
  try {
    if (type === 'analyze') {
      const result = analyzeMultiPV({ fen, multiPV, timeBudgetMs });
      self.postMessage({ id, ok: true, result });
      return;
    }
    if (type !== 'search') return;
    const result = searchBestMove({ fen, level, timeBudgetMs, recentFens, useBook });
    self.postMessage({ id, ok: true, result });
  } catch (err) {
    self.postMessage({ id, ok: false, error: String(err?.message || err) });
  }
};
