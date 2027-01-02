// Local Tactical Chess Engine (Off-Thread 0x88 Web Worker + Fallback Alpha-Beta + Threat Radar + Material)

let aiWorker = null;
let workerFailed = false;
let workerReqId = 0;
const pendingWorkerReqs = new Map();

function getAIWorker() {
  if (workerFailed || typeof Worker === 'undefined') return null;
  if (aiWorker) return aiWorker;
  try {
    // eslint-disable-next-line no-undef
    const isBundled = typeof __CHIVALRYCHESS_BUNDLED__ !== 'undefined' && __CHIVALRYCHESS_BUNDLED__;
    aiWorker = isBundled
      ? new Worker('./ai.worker.js')
      : new Worker('./src/chess/aiWorker.js', { type: 'module' });

    aiWorker.onmessage = (e) => {
      const { id, ok, result, error } = e.data || {};
      const entry = pendingWorkerReqs.get(id);
      if (!entry) return;
      pendingWorkerReqs.delete(id);
      clearTimeout(entry.timer);
      if (ok) entry.resolve(result);
      else entry.reject(new Error(error || 'AI worker error'));
    };

    aiWorker.onerror = () => {
      workerFailed = true;
      for (const entry of pendingWorkerReqs.values()) {
        clearTimeout(entry.timer);
        entry.reject(new Error('AI worker crashed'));
      }
      pendingWorkerReqs.clear();
      try { aiWorker.terminate(); } catch { /* ignore */ }
      aiWorker = null;
    };

    return aiWorker;
  } catch {
    workerFailed = true;
    return null;
  }
}

function searchInWorker(payload, timeoutMs = 4500, type = 'search') {
  const w = getAIWorker();
  if (!w) return Promise.reject(new Error('Worker unavailable'));
  return new Promise((resolve, reject) => {
    const id = ++workerReqId;
    const timer = setTimeout(() => {
      pendingWorkerReqs.delete(id);
      reject(new Error('AI worker timeout'));
    }, timeoutMs);
    pendingWorkerReqs.set(id, { resolve, reject, timer });
    w.postMessage({ id, type, ...payload });
  });
}

const PIECE_VALUES = { p: 100, n: 320, b: 335, r: 500, q: 900, k: 20000 };

const PST = {
  p: [
    0,  0,  0,  0,  0,  0,  0,  0,
    50, 50, 50, 50, 50, 50, 50, 50,
    10, 10, 20, 30, 30, 20, 10, 10,
     5,  5, 10, 27, 27, 10,  5,  5,
     0,  0,  0, 24, 24,  0,  0,  0,
     5, -5,-10,  0,  0,-10, -5,  5,
     5, 10, 10,-22,-22, 10, 10,  5,
     0,  0,  0,  0,  0,  0,  0,  0,
  ],
  n: [
    -50,-40,-30,-30,-30,-30,-40,-50,
    -40,-20,  0,  0,  0,  0,-20,-40,
    -30,  0, 12, 16, 16, 12,  0,-30,
    -30,  5, 16, 22, 22, 16,  5,-30,
    -30,  0, 16, 22, 22, 16,  0,-30,
    -30,  5, 12, 16, 16, 12,  5,-30,
    -40,-20,  0,  5,  5,  0,-20,-40,
    -50,-40,-30,-30,-30,-30,-40,-50,
  ],
  b: [
    -20,-10,-10,-10,-10,-10,-10,-20,
    -10,  0,  0,  0,  0,  0,  0,-10,
    -10,  0,  8, 12, 12,  8,  0,-10,
    -10,  6,  6, 12, 12,  6,  6,-10,
    -10,  0, 12, 12, 12, 12,  0,-10,
    -10, 10, 10, 10, 10, 10, 10,-10,
    -10,  6,  0,  0,  0,  0,  6,-10,
    -20,-10,-10,-10,-10,-10,-10,-20,
  ],
  r: [
     0,  0,  0,  0,  0,  0,  0,  0,
     6, 12, 12, 12, 12, 12, 12,  6,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
     0,  0,  2,  8,  8,  2,  0,  0,
  ],
  q: [
    -20,-10,-10, -5, -5,-10,-10,-20,
    -10,  0,  0,  0,  0,  0,  0,-10,
    -10,  0,  5,  5,  5,  5,  0,-10,
     -5,  0,  5,  6,  6,  5,  0, -5,
      0,  0,  5,  6,  6,  5,  0, -5,
    -10,  5,  5,  5,  5,  5,  0,-10,
    -10,  0,  5,  0,  0,  0,  0,-10,
    -20,-10,-10, -5, -5,-10,-10,-20,
  ],
  k: [
    -30,-40,-40,-50,-50,-40,-40,-30,
    -30,-40,-40,-50,-50,-40,-40,-30,
    -30,-40,-40,-50,-50,-40,-40,-30,
    -30,-40,-40,-50,-50,-40,-40,-30,
    -20,-30,-30,-40,-40,-30,-30,-20,
    -10,-20,-20,-20,-20,-20,-20,-10,
     20, 20,  0,  0,  0,  0, 20, 20,
     20, 30, 10,  0,  0, 10, 30, 20,
  ],
};

// Static evaluation in centipawns (positive = White advantage)
export function evaluatePosition(chess) {
  if (chess.isCheckmate()) {
    return chess.turn() === 'w' ? -99999 : 99999;
  }
  if (chess.isDraw() || chess.isStalemate() || chess.isThreefoldRepetition()) {
    return 0;
  }

  const board = chess.board();
  let score = 0;
  let wBishops = 0;
  let bBishops = 0;

  for (let r = 0; r < 8; r++) {
    for (let f = 0; f < 8; f++) {
      const sq = board[r][f];
      if (!sq) continue;
      const base = PIECE_VALUES[sq.type] || 0;
      const idx = sq.color === 'w' ? r * 8 + f : (7 - r) * 8 + f;
      const pst = PST[sq.type] ? PST[sq.type][idx] : 0;
      if (sq.color === 'w') {
        score += base + pst;
        if (sq.type === 'b') wBishops++;
      } else {
        score -= base + pst;
        if (sq.type === 'b') bBishops++;
      }
    }
  }

  // Bishop pair bonus
  if (wBishops >= 2) score += 32;
  if (bBishops >= 2) score -= 32;

  return score;
}

function scoreMoveOrder(m) {
  let s = 0;
  if (m.captured) {
    s += 10 * (PIECE_VALUES[m.captured] || 100) - (PIECE_VALUES[m.piece] || 100);
  }
  if (m.promotion) s += 800;
  if (m.san && m.san.includes('+')) s += 45;
  return s;
}

function alphaBeta(chess, depth, alpha, beta, maximizing) {
  if (depth === 0 || chess.isGameOver()) {
    return evaluatePosition(chess);
  }

  const moves = chess.moves({ verbose: true });
  moves.sort((a, b) => scoreMoveOrder(b) - scoreMoveOrder(a));

  if (maximizing) {
    let best = -Infinity;
    for (const m of moves) {
      chess.move(m);
      const val = alphaBeta(chess, depth - 1, alpha, beta, false);
      chess.undo();
      if (val > best) best = val;
      if (val > alpha) alpha = val;
      if (beta <= alpha) break;
    }
    return best;
  } else {
    let best = Infinity;
    for (const m of moves) {
      chess.move(m);
      const val = alphaBeta(chess, depth - 1, alpha, beta, true);
      chess.undo();
      if (val < best) best = val;
      if (val < beta) beta = val;
      if (beta <= alpha) break;
    }
    return best;
  }
}

export async function findBestLocalMove(ChessCtor, fen, level = 2, opts = {}) {
  const chess = new ChessCtor(fen);
  const legalMoves = chess.moves({ verbose: true });
  if (legalMoves.length === 0) return null;

  // Primary path: Ultra-fast off-thread 0x88 Web Worker (0ms main-thread stutter at 120Hz!)
  try {
    const wRes = await searchInWorker({
      fen,
      level,
      timeBudgetMs: opts.timeBudgetMs || null,
      recentFens: opts.recentFens || [],
      useBook: opts.useBook !== false,
    });
    if (wRes && wRes.move) {
      const matched = legalMoves.find(
        (m) =>
          m.from === wRes.move.from &&
          m.to === wRes.move.to &&
          (!m.promotion || m.promotion === (wRes.move.promotion || 'q'))
      );
      if (matched) {
        return {
          move: matched,
          evalCp: wRes.evalCp,
          depth: wRes.depth,
          nodes: wRes.nodes,
          book: !!wRes.book,
          offThread: true,
        };
      }
    }
  } catch {
    // Graceful fallback to in-thread alpha-beta if Worker unavailable
  }

  return new Promise((resolve) => {
    setTimeout(() => {
      const depth = level === 1 ? 1 : 2;
      const maximizing = chess.turn() === 'w';
      const moves = legalMoves.slice();
      moves.sort((a, b) => scoreMoveOrder(b) - scoreMoveOrder(a));

      const scored = [];
      let alpha = -Infinity;
      let beta = Infinity;

      for (const m of moves) {
        chess.move(m);
        let val = alphaBeta(chess, depth - 1, alpha, beta, !maximizing);
        chess.undo();

        if (level === 4) {
          const bonus = (m.captured ? 120 : 0) + (m.san.includes('+') ? 85 : 0);
          val += maximizing ? bonus : -bonus;
        } else if (level === 1) {
          val += (Math.random() - 0.5) * 140;
        } else {
          val += (Math.random() - 0.5) * 14;
        }

        scored.push({ move: m, val });
        if (maximizing && val > alpha) alpha = val;
        if (!maximizing && val < beta) beta = val;
      }

      scored.sort((a, b) => (maximizing ? b.val - a.val : a.val - b.val));
      resolve({ move: scored[0].move, evalCp: scored[0].val, depth, offThread: false });
    }, 20);
  });
}

const START_COUNTS = { p: 8, n: 2, b: 2, r: 2, q: 1 };
const MAT_WEIGHTS = { p: 1, n: 3, b: 3, r: 5, q: 9 };

export function computeMaterial(chess) {
  const board = chess.board();
  const present = {
    w: { p: 0, n: 0, b: 0, r: 0, q: 0 },
    b: { p: 0, n: 0, b: 0, r: 0, q: 0 },
  };
  let wScore = 0;
  let bScore = 0;

  for (let r = 0; r < 8; r++) {
    for (let f = 0; f < 8; f++) {
      const cell = board[r][f];
      if (!cell || cell.type === 'k') continue;
      present[cell.color][cell.type]++;
      if (cell.color === 'w') wScore += MAT_WEIGHTS[cell.type];
      else bScore += MAT_WEIGHTS[cell.type];
    }
  }

  // Pieces captured by White (missing from Black) & captured by Black (missing from White)
  const capturedByWhite = [];
  const capturedByBlack = [];
  for (const t of ['q', 'r', 'b', 'n', 'p']) {
    const missingB = Math.max(0, START_COUNTS[t] - present.b[t]);
    const missingW = Math.max(0, START_COUNTS[t] - present.w[t]);
    for (let i = 0; i < missingB; i++) capturedByWhite.push(t);
    for (let i = 0; i < missingW; i++) capturedByBlack.push(t);
  }

  return {
    capturedByWhite,
    capturedByBlack,
    diff: wScore - bScore, // >0 White ahead, <0 Black ahead
  };
}

export function findKingSquare(chess, color) {
  const board = chess.board();
  const files = 'abcdefgh';
  for (let r = 0; r < 8; r++) {
    for (let f = 0; f < 8; f++) {
      const cell = board[r][f];
      if (cell && cell.type === 'k' && cell.color === color) {
        return files[f] + (8 - r);
      }
    }
  }
  return null;
}

// Find squares of pieces currently giving check to the side-to-move's King
export function findCheckers(chess) {
  if (!chess.inCheck()) return [];
  const victimColor = chess.turn();
  const attackerColor = victimColor === 'w' ? 'b' : 'w';
  const kingSq = findKingSquare(chess, victimColor);
  if (!kingSq) return [];

  const board = chess.board();
  const files = 'abcdefgh';
  const attackers = [];
  const kFile = kingSq.charCodeAt(0) - 97;
  const kRank = parseInt(kingSq[1], 10) - 1;

  for (let r = 0; r < 8; r++) {
    for (let f = 0; f < 8; f++) {
      const cell = board[r][f];
      if (!cell || cell.color !== attackerColor) continue;
      const sq = files[f] + (8 - r);
      const rank = 7 - r;
      const df = kFile - f;
      const dr = kRank - rank;

      if (cell.type === 'n') {
        if ((Math.abs(df) === 1 && Math.abs(dr) === 2) || (Math.abs(df) === 2 && Math.abs(dr) === 1)) {
          attackers.push(sq);
        }
      } else if (cell.type === 'p') {
        const dir = attackerColor === 'w' ? 1 : -1;
        if (dr === dir && Math.abs(df) === 1) attackers.push(sq);
      } else if (cell.type === 'b' || cell.type === 'r' || cell.type === 'q') {
        const isDiag = Math.abs(df) === Math.abs(dr) && df !== 0;
        const isOrtho = (df === 0 || dr === 0) && (df !== 0 || dr !== 0);
        if ((cell.type === 'b' && !isDiag) || (cell.type === 'r' && !isOrtho)) continue;
        if (cell.type === 'q' && !isDiag && !isOrtho) continue;

        const sf = Math.sign(df);
        const sr = Math.sign(dr);
        let cf = f + sf;
        let cr = rank + sr;
        let blocked = false;
        while (cf !== kFile || cr !== kRank) {
          if (board[7 - cr][cf]) {
            blocked = true;
            break;
          }
          cf += sf;
          cr += sr;
        }
        if (!blocked) attackers.push(sq);
      }
    }
  }
  return attackers;
}

// Find pieces belonging to side-to-move (or perspectiveColor) that are currently under attack
export function findThreatenedSquares(chess) {
  const board = chess.board();
  const files = 'abcdefgh';
  const side = chess.turn();
  const enemy = side === 'w' ? 'b' : 'w';
  const threatened = [];

  for (let r = 0; r < 8; r++) {
    for (let f = 0; f < 8; f++) {
      const cell = board[r][f];
      if (!cell || cell.color !== side) continue;
      const sq = files[f] + (8 - r);
      if (typeof chess.isAttacked === 'function' && chess.isAttacked(sq, enemy)) {
        threatened.push(sq);
      }
    }
  }
  return threatened;
}

// Compute 64-square territory control map: 'w' | 'b' | 'contested' | null
export function computeControlHeatmap(chess) {
  if (typeof chess.isAttacked !== 'function') return {};
  const files = 'abcdefgh';
  const map = {};
  for (let r = 1; r <= 8; r++) {
    for (let f = 0; f < 8; f++) {
      const sq = files[f] + r;
      const wAtt = chess.isAttacked(sq, 'w');
      const bAtt = chess.isAttacked(sq, 'b');
      if (wAtt && bAtt) map[sq] = 'contested';
      else if (wAtt) map[sq] = 'w';
      else if (bAtt) map[sq] = 'b';
    }
  }
  return map;
}

// ==================== PRO MULTI-PV ENGINE ANALYSIS ====================
export async function analyzePositionMultiPV(ChessCtor, fen, { multiPV = 3, timeBudgetMs = 640 } = {}) {
  const baseChess = new ChessCtor(fen);
  const legal = baseChess.moves({ verbose: true });
  if (legal.length === 0) return { depth: 0, nodes: 0, lines: [] };

  const formatPvToSan = (pvObjs) => {
    const tmp = new ChessCtor(fen);
    const sans = [];
    for (const o of pvObjs) {
      try {
        const mv = tmp.move({ from: o.from, to: o.to, promotion: o.promotion });
        if (!mv) break;
        sans.push(mv.san);
      } catch {
        break;
      }
    }
    return sans;
  };

  try {
    const wRes = await searchInWorker({ fen, multiPV, timeBudgetMs }, 5500, 'analyze');
    if (wRes && Array.isArray(wRes.lines) && wRes.lines.length > 0) {
      return {
        depth: wRes.depth || 1,
        nodes: wRes.nodes || 0,
        lines: wRes.lines.map((ln) => ({
          from: ln.move.from,
          to: ln.move.to,
          promotion: ln.move.promotion,
          evalCp: ln.evalCp,
          mate: ln.mate,
          sanLine: formatPvToSan(ln.pv && ln.pv.length ? ln.pv : [ln.move]),
        })),
      };
    }
  } catch {
    // Fallback to quick 2-ply synchronous Multi-PV if worker unavailable
  }

  const maximizing = baseChess.turn() === 'w';
  const scored = [];
  for (const m of legal) {
    baseChess.move(m);
    const cp = alphaBeta(baseChess, 1, -Infinity, Infinity, !maximizing);
    baseChess.undo();
    scored.push({ from: m.from, to: m.to, promotion: m.promotion, evalCp: cp, mate: null, sanLine: [m.san] });
  }
  scored.sort((a, b) => (maximizing ? b.evalCp - a.evalCp : a.evalCp - b.evalCp));
  return { depth: 2, nodes: scored.length * 20, lines: scored.slice(0, multiPV) };
}

// ==================== PRO TACTICAL X-RAY DETECTOR (PINS, FORKS & HANGING PIECES) ====================
const TACTIC_VAL = { p: 1, n: 3, b: 3, r: 5, q: 9, k: 100 };

export function detectTacticalXRay(chess) {
  const board = chess.board();
  const files = 'abcdefgh';
  const toSq = (f, r) => files[f] + (8 - r);
  const inBounds = (f, r) => f >= 0 && f < 8 && r >= 0 && r < 8;

  const pins = [];
  const forks = [];
  const hanging = [];

  const diagDirs = [[-1, -1], [1, -1], [-1, 1], [1, 1]];
  const orthoDirs = [[0, -1], [0, 1], [-1, 0], [1, 0]];
  const knightSteps = [[-2, -1], [-2, 1], [-1, -2], [-1, 2], [1, -2], [1, 2], [2, -1], [2, 1]];

  for (let r = 0; r < 8; r++) {
    for (let f = 0; f < 8; f++) {
      const cell = board[r][f];
      if (!cell) continue;
      const sq = toSq(f, r);
      const enemy = cell.color === 'w' ? 'b' : 'w';
      const myVal = TACTIC_VAL[cell.type] || 1;

      // 1. Undefended Hanging Pieces under active enemy attack
      if (cell.type !== 'k' && typeof chess.isAttacked === 'function') {
        const attacked = chess.isAttacked(sq, enemy);
        const defended = chess.isAttacked(sq, cell.color);
        if (attacked && !defended) {
          hanging.push({ sq, color: cell.color, type: cell.type });
        }
      }

      // 2. Ray-Cast Sliders for Absolute & High-Value Relative Pins
      if (cell.type === 'b' || cell.type === 'r' || cell.type === 'q') {
        const dirs = cell.type === 'b' ? diagDirs : cell.type === 'r' ? orthoDirs : [...diagDirs, ...orthoDirs];
        for (const [df, dr] of dirs) {
          let cf = f + df;
          let cr = r + dr;
          let firstEnemy = null;
          while (inBounds(cf, cr)) {
            const hit = board[cr][cf];
            if (hit) {
              if (hit.color === cell.color) break;
              if (!firstEnemy) {
                firstEnemy = { sq: toSq(cf, cr), type: hit.type, val: TACTIC_VAL[hit.type] || 1 };
              } else {
                const behindVal = TACTIC_VAL[hit.type] || 1;
                if (hit.type === 'k' || behindVal > firstEnemy.val) {
                  pins.push({
                    attacker: sq,
                    pinned: firstEnemy.sq,
                    target: toSq(cf, cr),
                    isAbsolute: hit.type === 'k',
                    color: cell.color,
                  });
                }
                break;
              }
            }
            cf += df;
            cr += dr;
          }
        }
      }

      // 3. Detect Active Forks / Double Attacks (piece hitting 2+ high-value or undefended enemy pieces!)
      const targets = [];
      if (cell.type === 'n') {
        for (const [df, dr] of knightSteps) {
          const cf = f + df;
          const cr = r + dr;
          if (!inBounds(cf, cr)) continue;
          const hit = board[cr][cf];
          if (hit && hit.color === enemy && (TACTIC_VAL[hit.type] >= 3 || hit.type === 'k')) {
            targets.push(toSq(cf, cr));
          }
        }
      } else if (cell.type === 'p') {
        const dr = cell.color === 'w' ? -1 : 1;
        for (const df of [-1, 1]) {
          const cf = f + df;
          const cr = r + dr;
          if (!inBounds(cf, cr)) continue;
          const hit = board[cr][cf];
          if (hit && hit.color === enemy && TACTIC_VAL[hit.type] >= 3) {
            targets.push(toSq(cf, cr));
          }
        }
      } else if (cell.type === 'b' || cell.type === 'r' || cell.type === 'q') {
        const dirs = cell.type === 'b' ? diagDirs : cell.type === 'r' ? orthoDirs : [...diagDirs, ...orthoDirs];
        for (const [df, dr] of dirs) {
          let cf = f + df;
          let cr = r + dr;
          while (inBounds(cf, cr)) {
            const hit = board[cr][cf];
            if (hit) {
              if (hit.color === enemy) {
                const hv = TACTIC_VAL[hit.type] || 1;
                const undef = typeof chess.isAttacked === 'function' && !chess.isAttacked(toSq(cf, cr), enemy);
                if (hit.type === 'k' || hv > myVal || (hv >= 3 && undef)) {
                  targets.push(toSq(cf, cr));
                }
              }
              break;
            }
            cf += df;
            cr += dr;
          }
        }
      }
      if (targets.length >= 2) {
        forks.push({ attacker: sq, targets: targets.slice(0, 3), color: cell.color });
      }
    }
  }

  return { pins, forks, hanging };
}

// ==================== PRO POSITION STRUCTURE & PHASE DIAGNOSTICS ====================
export function analyzePositionStructure(chess, xray = null) {
  const board = chess.board();
  const files = 'abcdefgh';
  let minorMajorVal = 0;
  const pawnsByFile = { w: Array(8).fill(0), b: Array(8).fill(0) };
  const pawnRows = { w: [], b: [] };
  let wBishops = 0;
  let bBishops = 0;

  for (let r = 0; r < 8; r++) {
    for (let f = 0; f < 8; f++) {
      const c = board[r][f];
      if (!c) continue;
      if (c.type === 'p') {
        pawnsByFile[c.color][f]++;
        pawnRows[c.color].push({ f, r, sq: files[f] + (8 - r) });
      } else if (c.type !== 'k') {
        minorMajorVal += TACTIC_VAL[c.type] || 0;
        if (c.type === 'b') {
          if (c.color === 'w') wBishops++;
          else bBishops++;
        }
      }
    }
  }

  const moveNo = typeof chess.moveNumber === 'function' ? chess.moveNumber() : 1;
  const phase = minorMajorVal <= 22 ? 'Endgame' : moveNo <= 10 && minorMajorVal >= 54 ? 'Opening' : 'Middlegame';

  const tags = [];
  if (wBishops >= 2 && bBishops < 2) tags.push({ label: 'White Bishop Pair', tone: 'good' });
  if (bBishops >= 2 && wBishops < 2) tags.push({ label: 'Black Bishop Pair', tone: 'good' });

  // Detect Passed Pawns & Open Files
  for (const col of ['w', 'b']) {
    const opp = col === 'w' ? 'b' : 'w';
    for (const p of pawnRows[col]) {
      const blocked = pawnRows[opp].some((op) =>
        Math.abs(op.f - p.f) <= 1 && (col === 'w' ? op.r < p.r : op.r > p.r)
      );
      if (!blocked && ((col === 'w' && p.r <= 4) || (col === 'b' && p.r >= 3))) {
        tags.push({ label: `${col === 'w' ? 'W' : 'B'} Passed Pawn ${p.sq}`, tone: 'gold' });
        break;
      }
    }
    const doubled = pawnsByFile[col].filter((n) => n >= 2).length;
    if (doubled > 0) tags.push({ label: `${col === 'w' ? 'W' : 'B'} Doubled Pawns`, tone: 'warn' });
  }

  for (let f = 0; f < 8; f++) {
    if (pawnsByFile.w[f] === 0 && pawnsByFile.b[f] === 0) {
      tags.push({ label: `Open ${files[f].toUpperCase()}-File`, tone: 'info' });
      break;
    }
  }

  const t = xray || detectTacticalXRay(chess);
  if (t.pins.length > 0) tags.push({ label: `${t.pins.length} Pin${t.pins.length > 1 ? 's' : ''} Active`, tone: 'gold' });
  if (t.forks.length > 0) tags.push({ label: 'Fork Threat!', tone: 'danger' });
  if (t.hanging.length > 0) tags.push({ label: `${t.hanging.length} Hanging`, tone: 'danger' });

  return { phase, tags: tags.slice(0, 6) };
}
