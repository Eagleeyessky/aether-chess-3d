import { THEMES, THEME_ORDER } from '../config/themes.js';
import { CLASSIC_GAMES } from '../config/classicGames.js';

const UNICODE_WHITE = { q: '♕', r: '♖', b: '♗', n: '♘', p: '♙' };
const UNICODE_BLACK = { q: '♛', r: '♜', b: '♝', n: '♞', p: '♟' };

export function formatClock(ms) {
  if (ms == null || ms < 0 || !Number.isFinite(ms)) return '--:--';
  const totalSec = Math.max(0, ms / 1000);
  if (totalSec < 20) {
    const s = Math.floor(totalSec);
    const tenths = Math.floor((totalSec - s) * 10);
    return `0:${String(s).padStart(2, '0')}.${tenths}`;
  }
  const mins = Math.floor(totalSec / 60);
  const secs = Math.floor(totalSec % 60);
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}

export class UIController {
  constructor() {
    this.el = {
      banner: document.getElementById('cinematic-banner'),
      bannerTitle: document.getElementById('cinematic-banner-title'),
      bannerSub: document.getElementById('cinematic-banner-sub'),
      toasts: document.getElementById('toast-container'),
      modeTabs: document.querySelectorAll('.mode-link'),
      rightTabs: document.querySelectorAll('.right-tab'),
      lblTheme: document.getElementById('lbl-theme-short'),
      lblCam: document.getElementById('lbl-cam-short'),
      fpsPill: document.getElementById('fps-pill'),
      authDot: document.getElementById('auth-dot'),
      authLabel: document.getElementById('auth-label'),
      evalScore: document.getElementById('eval-score-top'),
      evalFill: document.getElementById('eval-fill-white'),
      evalSource: document.getElementById('eval-source'),
      sparkArea: document.getElementById('spark-area'),
      sparkLine: document.getElementById('spark-line'),
      sparkMarker: document.getElementById('spark-marker'),
      sparkSvg: document.getElementById('eval-sparkline'),
      branchBtn: document.getElementById('btn-branch-here'),
      playerTop: document.getElementById('player-top'),
      playerBottom: document.getElementById('player-bottom'),
      dotTop: document.getElementById('dot-top'),
      dotBottom: document.getElementById('dot-bottom'),
      nameTop: document.getElementById('name-top'),
      nameBottom: document.getElementById('name-bottom'),
      ratingTop: document.getElementById('rating-top'),
      ratingBottom: document.getElementById('rating-bottom'),
      clockTop: document.getElementById('clock-top'),
      clockBottom: document.getElementById('clock-bottom'),
      clockBarTop: document.getElementById('clock-bar-top'),
      clockBarBottom: document.getElementById('clock-bar-bottom'),
      capTop: document.getElementById('cap-top'),
      capBottom: document.getElementById('cap-bottom'),
      matTop: document.getElementById('mat-top'),
      matBottom: document.getElementById('mat-bottom'),
      moveList: document.getElementById('move-list'),
      statusBar: document.getElementById('game-status-bar'),
      openingName: document.getElementById('opening-name'),
      explorerMoves: document.getElementById('explorer-moves'),
      fenBox: document.getElementById('fen-box'),
      pgnBox: document.getElementById('pgn-box'),
      chatLog: document.getElementById('chat-log'),
      chatBadge: document.getElementById('chat-badge'),
      confirmBar: document.getElementById('confirm-move-bar'),
      confirmSan: document.getElementById('confirm-move-san'),
      premoveBar: document.getElementById('premove-bar'),
      premoveCount: document.getElementById('premove-count'),
      themeGrid: document.getElementById('theme-picker-grid'),
      cinemaSelect: document.getElementById('cinema-select'),
      cinemaDesc: document.getElementById('cinema-desc'),
      puzzleMeta: document.getElementById('puzzle-meta'),
      puzzleThemes: document.getElementById('puzzle-themes'),
      puzzlePrompt: document.getElementById('puzzle-prompt'),
      puzzleStreak: document.getElementById('puzzle-streak'),
      tvStatus: document.getElementById('tv-status-text'),
      ongoingWrap: document.getElementById('ongoing-games-wrap'),
      ongoingList: document.getElementById('ongoing-games-list'),
      cmdSearch: document.getElementById('cmd-search'),
      cmdList: document.getElementById('cmd-list'),
      iconSoundOn: document.getElementById('icon-sound-on'),
      iconSoundOff: document.getElementById('icon-sound-off'),
    };

    this.bannerTimer = null;
    this.unreadChats = 0;
    this.cmdItems = [];
    this.cmdFiltered = [];
    this.cmdSelectedIdx = 0;

    this.initStaticMenus();
  }

  initStaticMenus() {
    this.el.cinemaSelect.innerHTML = CLASSIC_GAMES.map(
      (g) => `<option value="${g.id}">${g.title}</option>`
    ).join('');

    this.el.rightTabs.forEach((btn) => {
      btn.addEventListener('click', () => {
        const target = btn.dataset.tab;
        this.el.rightTabs.forEach((b) => b.classList.toggle('active', b === btn));
        document.querySelectorAll('.tab-pane').forEach((p) => p.classList.toggle('active', p.id === `tab-${target}`));
        if (target === 'chat') {
          this.unreadChats = 0;
          this.el.chatBadge.classList.add('hidden');
        }
      });
    });

    document.querySelectorAll('[data-close]').forEach((btn) => {
      btn.addEventListener('click', () => this.hideModal(btn.dataset.close));
    });
    document.querySelectorAll('.modal-backdrop').forEach((backdrop) => {
      backdrop.addEventListener('click', (e) => {
        if (e.target === backdrop && backdrop.id !== 'modal-promo') {
          backdrop.classList.add('hidden');
        }
      });
    });

    // Command palette keyboard nav & filtering
    this.el.cmdSearch.addEventListener('input', () => this.renderCommandList());
    this.el.cmdSearch.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        this.cmdSelectedIdx = Math.min(this.cmdFiltered.length - 1, this.cmdSelectedIdx + 1);
        this.highlightCmdSelection();
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        this.cmdSelectedIdx = Math.max(0, this.cmdSelectedIdx - 1);
        this.highlightCmdSelection();
      } else if (e.key === 'Enter' && this.cmdFiltered[this.cmdSelectedIdx]) {
        e.preventDefault();
        const item = this.cmdFiltered[this.cmdSelectedIdx];
        this.hideModal('modal-cmd');
        item.run();
      }
    });
  }

  openCommandPalette(commands) {
    this.cmdItems = commands;
    this.el.cmdSearch.value = '';
    this.cmdSelectedIdx = 0;
    this.showModal('modal-cmd');
    this.renderCommandList();
    setTimeout(() => this.el.cmdSearch.focus(), 20);
  }

  renderCommandList() {
    const q = this.el.cmdSearch.value.trim().toLowerCase();
    this.cmdFiltered = this.cmdItems.filter(
      (c) => !q || c.label.toLowerCase().includes(q) || c.category.toLowerCase().includes(q)
    );
    this.cmdSelectedIdx = 0;
    this.el.cmdList.innerHTML = '';

    for (let i = 0; i < this.cmdFiltered.length; i++) {
      const c = this.cmdFiltered[i];
      const div = document.createElement('div');
      div.className = `cmd-item ${i === 0 ? 'selected' : ''}`;
      div.innerHTML = `<span>${c.label}</span><span class="cmd-cat">${c.category}</span>`;
      div.addEventListener('click', () => {
        this.hideModal('modal-cmd');
        c.run();
      });
      this.el.cmdList.appendChild(div);
    }
  }

  highlightCmdSelection() {
    const nodes = this.el.cmdList.querySelectorAll('.cmd-item');
    nodes.forEach((n, idx) => n.classList.toggle('selected', idx === this.cmdSelectedIdx));
    if (nodes[this.cmdSelectedIdx]) {
      nodes[this.cmdSelectedIdx].scrollIntoView({ block: 'nearest' });
    }
  }

  buildThemeCards(activeThemeId, onSelect) {
    this.el.themeGrid.innerHTML = '';
    for (const id of THEME_ORDER) {
      const t = THEMES[id];
      const btn = document.createElement('button');
      btn.className = `theme-card ${id === activeThemeId ? 'active' : ''}`;
      btn.innerHTML = `
        <div class="theme-swatches">
          <span class="swatch" style="background:${t.accentHex}"></span>
          <span class="swatch" style="background:${t.accentSecondaryHex}"></span>
        </div>
        <div class="theme-card-title">${t.name}</div>
        <div class="theme-card-sub">${t.subtitle}</div>
      `;
      btn.addEventListener('click', () => onSelect(id));
      this.el.themeGrid.appendChild(btn);
    }
  }

  showModal(id) {
    const m = document.getElementById(id);
    if (m) m.classList.remove('hidden');
  }

  hideModal(id) {
    const m = document.getElementById(id);
    if (m) m.classList.add('hidden');
  }

  hideAllModals() {
    document.querySelectorAll('.modal-backdrop').forEach((m) => m.classList.add('hidden'));
  }

  setModeUI(mode) {
    this.el.modeTabs.forEach((b) => b.classList.toggle('active', b.dataset.mode === mode));
    const modeLbl = document.getElementById('lbl-mode-active');
    if (modeLbl) {
      const names = { play: 'Play', tv: 'TV', puzzle: 'Puzzle', vision: 'Vision', cinema: 'Cinema', sandbox: 'Sandbox' };
      modeLbl.textContent = names[mode] || 'Play';
    }
    const tray = document.getElementById('context-tray');
    if (tray) tray.classList.toggle('hidden', mode === 'play');
    ['tv', 'puzzle', 'vision', 'cinema', 'sandbox'].forEach((m) => {
      const el = document.getElementById(`ctrl-${m}`);
      if (el) el.classList.toggle('hidden', m !== mode);
    });
  }

  showBanner(title, subtitle = '', durationMs = 2000) {
    if (this.bannerTimer) clearTimeout(this.bannerTimer);
    this.el.bannerTitle.textContent = title;
    this.el.bannerSub.textContent = subtitle;
    this.el.banner.classList.remove('hidden');
    this.el.banner.style.animation = 'none';
    void this.el.banner.offsetWidth;
    this.el.banner.style.animation = '';

    this.bannerTimer = setTimeout(() => {
      this.el.banner.classList.add('hidden');
    }, durationMs);
  }

  toast(message, opts = {}) {
    const div = document.createElement('div');
    div.className = 'toast';
    const span = document.createElement('span');
    span.textContent = message;
    div.appendChild(span);

    if (opts.actions) {
      for (const act of opts.actions) {
        const btn = document.createElement('button');
        btn.className = act.primary ? 'mini-key accent-key' : 'mini-key';
        btn.textContent = act.label;
        btn.addEventListener('click', () => {
          act.onClick();
          div.remove();
        });
        div.appendChild(btn);
      }
    }

    this.el.toasts.appendChild(div);
    const ttl = opts.duration ?? 3400;
    if (ttl > 0) setTimeout(() => div.remove(), ttl);
    return div;
  }

  updateEvalBar(cp, mate = null, source = 'LOC') {
    let label = '0.0';
    let whitePct = 50;

    if (mate !== null && mate !== undefined) {
      label = `${mate > 0 ? '+' : '-'}M${Math.abs(mate)}`;
      whitePct = mate > 0 ? 96 : 4;
    } else if (typeof cp === 'number' && Number.isFinite(cp)) {
      const pawns = cp / 100;
      label = `${pawns > 0 ? '+' : ''}${pawns.toFixed(1)}`;
      whitePct = 50 + 45 * Math.tanh(cp / 420);
    }

    this.el.evalScore.textContent = label;
    this.el.evalFill.style.height = `${Math.max(4, Math.min(96, whitePct))}%`;
    this.el.evalSource.textContent = source === 'CLOUD' ? 'CLD' : 'LOC';
  }

  // Render Live Advantage Momentum Sparkline SVG
  renderSparkline(evalHistory, viewPly) {
    if (!evalHistory || evalHistory.length === 0) {
      this.el.sparkLine.setAttribute('d', 'M 0 22 L 260 22');
      this.el.sparkArea.setAttribute('d', '');
      this.el.sparkMarker.classList.add('hidden');
      return;
    }

    const w = 260;
    const h = 44;
    const n = evalHistory.length;
    const pts = evalHistory.map((cp, idx) => {
      const x = n === 1 ? w / 2 : (idx / (n - 1)) * w;
      const norm = Math.tanh((cp || 0) / 420); // -1..1
      const y = h / 2 - norm * (h / 2 - 4);
      return [x, y];
    });

    const lineD = pts.map(([x, y], i) => `${i === 0 ? 'M' : 'L'} ${x.toFixed(1)} ${y.toFixed(1)}`).join(' ');
    const areaD = `${lineD} L ${pts[pts.length - 1][0].toFixed(1)} 22 L ${pts[0][0].toFixed(1)} 22 Z`;
    this.el.sparkLine.setAttribute('d', lineD);
    this.el.sparkArea.setAttribute('d', areaD);

    const clampedIdx = Math.max(0, Math.min(n - 1, viewPly));
    if (pts[clampedIdx]) {
      this.el.sparkMarker.setAttribute('cx', pts[clampedIdx][0].toFixed(1));
      this.el.sparkMarker.setAttribute('cy', pts[clampedIdx][1].toFixed(1));
      this.el.sparkMarker.classList.remove('hidden');
    }
  }

  updatePlayers({ white, black, orientation, activeTurn, clocks, material }) {
    const topIsBlack = orientation === 'w';
    const topPlayer = topIsBlack ? black : white;
    const botPlayer = topIsBlack ? white : black;
    const topColor = topIsBlack ? 'b' : 'w';
    const botColor = topIsBlack ? 'w' : 'b';

    this.el.dotTop.className = `stone ${topColor === 'w' ? 'white' : 'black'}`;
    this.el.dotBottom.className = `stone ${botColor === 'w' ? 'white' : 'black'}`;

    this.el.nameTop.textContent = topPlayer.name;
    this.el.ratingTop.textContent = topPlayer.rating || '';
    this.el.nameBottom.textContent = botPlayer.name;
    this.el.ratingBottom.textContent = botPlayer.rating || '';

    this.el.playerTop.classList.toggle('active-turn', activeTurn === topColor);
    this.el.playerBottom.classList.toggle('active-turn', activeTurn === botColor);

    const topMs = topColor === 'w' ? clocks.w : clocks.b;
    const botMs = botColor === 'w' ? clocks.w : clocks.b;
    const maxMs = clocks.initialMs || 600000;

    this.el.clockTop.textContent = formatClock(topMs);
    this.el.clockBottom.textContent = formatClock(botMs);
    this.el.clockTop.classList.toggle('low-time', topMs != null && topMs > 0 && topMs < 15000);
    this.el.clockBottom.classList.toggle('low-time', botMs != null && botMs > 0 && botMs < 15000);

    if (this.el.clockBarTop && this.el.clockBarBottom) {
      const topRatio = topMs == null ? 1 : Math.max(0, Math.min(1, topMs / maxMs));
      const botRatio = botMs == null ? 1 : Math.max(0, Math.min(1, botMs / maxMs));
      this.el.clockBarTop.style.transform = `scaleX(${topRatio.toFixed(4)})`;
      this.el.clockBarBottom.style.transform = `scaleX(${botRatio.toFixed(4)})`;
    }

    if (material) {
      const topCaps = topColor === 'w' ? material.capturedByWhite : material.capturedByBlack;
      const botCaps = botColor === 'w' ? material.capturedByWhite : material.capturedByBlack;
      const topSet = topColor === 'w' ? UNICODE_BLACK : UNICODE_WHITE;
      const botSet = botColor === 'w' ? UNICODE_BLACK : UNICODE_WHITE;

      this.el.capTop.textContent = topCaps.map((t) => topSet[t]).join('');
      this.el.capBottom.textContent = botCaps.map((t) => botSet[t]).join('');

      const topAdv = topColor === 'w' ? material.diff : -material.diff;
      const botAdv = botColor === 'w' ? material.diff : -material.diff;
      this.el.matTop.textContent = topAdv > 0 ? `+${topAdv}` : '';
      this.el.matBottom.textContent = botAdv > 0 ? `+${botAdv}` : '';
    }
  }

  renderMoveList(history, viewPly, onSelectPly) {
    this.el.moveList.innerHTML = '';
    for (let i = 0; i < history.length; i += 2) {
      const moveNo = Math.floor(i / 2) + 1;
      const numEl = document.createElement('div');
      numEl.className = 'move-num';
      numEl.textContent = `${moveNo}.`;
      this.el.moveList.appendChild(numEl);

      const makeCell = (mv, ply) => {
        const cell = document.createElement('div');
        cell.className = `move-cell ${viewPly === ply ? 'active' : ''}`;
        if (!mv) {
          cell.style.pointerEvents = 'none';
          return cell;
        }
        const badge = mv.san.includes('#') ? '#' : mv.san.includes('+') ? '+' : mv.captured ? '×' : '';
        cell.innerHTML = `<span>${mv.san}</span>${badge ? `<span class="move-glyph">${badge}</span>` : ''}`;
        cell.addEventListener('click', () => onSelectPly(ply));
        return cell;
      };

      this.el.moveList.appendChild(makeCell(history[i], i + 1));
      this.el.moveList.appendChild(makeCell(history[i + 1], i + 2));
    }
    this.el.moveList.scrollTop = this.el.moveList.scrollHeight;
  }

  renderExplorer(data, onHoverMove, onClickMove) {
    if (!data) {
      this.el.explorerMoves.innerHTML = '<div class="muted-note">Out of opening codex.</div>';
      return;
    }
    if (data.opening && data.opening.name) {
      this.el.openingName.textContent = `${data.opening.eco} — ${data.opening.name}`;
    }
    const moves = data.moves || [];
    if (moves.length === 0) {
      this.el.explorerMoves.innerHTML = '<div class="muted-note">Uncharted territory.</div>';
      return;
    }

    this.el.explorerMoves.innerHTML = '';
    for (const m of moves.slice(0, 7)) {
      const total = (m.white || 0) + (m.draws || 0) + (m.black || 0);
      if (total === 0) continue;
      const wp = ((m.white / total) * 100).toFixed(1);
      const dp = ((m.draws / total) * 100).toFixed(1);
      const bp = ((m.black / total) * 100).toFixed(1);

      const row = document.createElement('div');
      row.className = 'exp-row';
      const sanEl = document.createElement('span');
      sanEl.className = 'exp-san';
      sanEl.textContent = m.san || '';
      const cntEl = document.createElement('span');
      cntEl.className = 'exp-count';
      cntEl.textContent = total >= 1000 ? `${(total / 1000).toFixed(1)}k` : String(total);
      const bar = document.createElement('div');
      bar.className = 'wdl-bar';
      bar.title = `W ${wp}% / D ${dp}% / B ${bp}%`;
      bar.innerHTML = `<div class="wdl-w" style="width:${wp}%"></div><div class="wdl-d" style="width:${dp}%"></div><div class="wdl-b" style="width:${bp}%"></div>`;
      row.append(sanEl, cntEl, bar);
      row.addEventListener('mouseenter', () => onHoverMove && onHoverMove(m.uci));
      row.addEventListener('mouseleave', () => onHoverMove && onHoverMove(null));
      row.addEventListener('click', () => onClickMove && onClickMove(m.uci));
      this.el.explorerMoves.appendChild(row);
    }
  }

  appendChat(user, text) {
    const div = document.createElement('div');
    div.className = 'chat-msg';
    const strong = document.createElement('strong');
    strong.textContent = user;
    const span = document.createElement('span');
    span.textContent = text;
    div.appendChild(strong);
    div.appendChild(span);
    this.el.chatLog.appendChild(div);
    this.el.chatLog.scrollTop = this.el.chatLog.scrollHeight;

    const chatPane = document.getElementById('tab-chat');
    if (!chatPane.classList.contains('active')) {
      this.unreadChats++;
      this.el.chatBadge.textContent = String(this.unreadChats);
      this.el.chatBadge.classList.remove('hidden');
    }
  }

  updateAuthUI(account) {
    const disc = document.getElementById('auth-disconnected-view');
    const conn = document.getElementById('auth-connected-view');
    const hint = document.getElementById('lobby-auth-hint');

    if (account) {
      this.el.authDot.className = 'pip online';
      this.el.authLabel.textContent = account.username;
      disc.classList.add('hidden');
      conn.classList.remove('hidden');
      document.getElementById('acct-username').textContent = account.username;
      const perfs = account.perfs || {};
      const parts = ['bullet', 'blitz', 'rapid', 'puzzle']
        .filter((k) => perfs[k])
        .map((k) => `${k[0].toUpperCase() + k.slice(1)}: ${perfs[k].rating}`);
      document.getElementById('acct-ratings').textContent = parts.join(' • ') || 'Connected via Lichess API';
      hint.textContent = `Authenticated as ${account.username}. Ready for Lichess Board API matches.`;
    } else {
      this.el.authDot.className = 'pip offline';
      this.el.authLabel.textContent = 'Lichess';
      disc.classList.remove('hidden');
      conn.classList.add('hidden');
      hint.textContent = 'Connect Lichess to challenge Stockfish, bots (maia5), or online opponents.';
      this.el.ongoingWrap.classList.add('hidden');
    }
  }

  renderOngoingGames(games, onSelectGame) {
    if (!games || games.length === 0) {
      this.el.ongoingWrap.classList.add('hidden');
      return;
    }
    this.el.ongoingWrap.classList.remove('hidden');
    this.el.ongoingList.innerHTML = '';
    for (const g of games) {
      const div = document.createElement('div');
      div.className = 'ongoing-item';
      const left = document.createElement('span');
      left.append('vs ');
      const opp = document.createElement('strong');
      opp.textContent = g.opponent?.username || 'Opponent';
      left.append(opp, ` (${g.color || '?'})`);
      const right = document.createElement('span');
      right.style.color = 'var(--accent)';
      right.textContent = g.isMyTurn ? 'Your turn →' : 'Resume →';
      div.append(left, right);
      div.addEventListener('click', () => onSelectGame(g.fullId || g.gameId));
      this.el.ongoingList.appendChild(div);
    }
  }
}
