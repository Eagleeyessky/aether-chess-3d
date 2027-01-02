import { Chess } from 'chess.js';
import { THEMES, THEME_ORDER, CAMERA_PRESETS, CAMERA_ORDER } from './config/themes.js';
import { CLASSIC_GAMES } from './config/classicGames.js';
import { TACTICAL_PUZZLES } from './config/puzzles.js';
import { SoundEngine } from './audio/soundEngine.js';
import { ChessScene } from './scene/chessScene.js';
import { LichessClient } from './lichess/api.js';
import { UIController, formatClock } from './ui/uiController.js';
import {
  evaluatePosition,
  findBestLocalMove,
  analyzePositionMultiPV,
  detectTacticalXRay,
  analyzePositionStructure,
  computeMaterial,
  findKingSquare,
  findCheckers,
  findThreatenedSquares,
  computeControlHeatmap,
} from './chess/engine.js';

const SETTINGS_KEY = 'chivalry_chess_settings_v2';
const AUTOSAVE_KEY = 'chivalry_chess_autosave_v1';

class ChivalryChessApp {
  constructor() {
    this.chess = new Chess();
    this.sound = new SoundEngine();
    this.lichess = new LichessClient();
    this.ui = new UIController();

    this.settings = this.loadSettings();
    this.sound.pack = this.settings.soundPack;
    this.sound.volume = this.settings.volume;

    // Core state
    this.mode = 'play';
    this.orientation = 'w';
    this.viewPly = 0;
    this.initialFen = null;
    this.moveHistory = [];
    this.evalHistory = [0]; // centipawns per ply (index 0 = start)

    this.match = {
      source: 'local-ai',
      aiLevel: 2,
      myColor: 'w',
      lichessGameId: null,
      white: { name: 'You', rating: 'Player' },
      black: { name: 'Iron Vanguard', rating: 'Club' },
      clocks: { w: 600000, b: 600000, initialMs: 600000, incW: 0, incB: 0, active: false, lastTick: 0 },
      gameOver: false,
      aiThinking: false,
    };

    // Interactive QOL state
    this.selectedSquare = null;
    this.premoveQueue = [];
    this.pendingConfirmMove = null;
    this.pendingPromoResolve = null;
    this.altKeyDown = false;
    this.explorerDb = 'masters';
    this.explorerDebounce = null;
    this.evalDebounce = null;
    this.lowTimeWarned = { w: false, b: false };
    this.lastCloudBestUci = null;

    this.tvChannel = 'top';
    this.puzzleState = null;
    this.puzzleStreak = 0;
    this.seenPuzzleIds = new Set();
    this.localPuzzleOrder = [];
    this.blunderRetry = null;
    this.cinemaState = { playing: false, timer: null, moves: [], index: 0, speed: 1.1 };
    this.moveTimes = [];
    this.lastMoveTimestamp = performance.now();
    this.showCandidateArrows = true;
    this.engineLines = [];
    this.engineAnalyzeDebounce = null;
    this.visionState = {
      active: false,
      target: 'e4',
      score: 0,
      streak: 0,
      best: Number(localStorage.getItem('cb_vision_best') || 0),
      endMs: 0,
      timer: null,
    };

    // Initialize 3D War-Table Scene
    const container = document.getElementById('canvas-container');
    this.scene = new ChessScene(container, {
      canInteractPiece: (sq) => this.canInteractPiece(sq),
      onSquareSelect: (sq) => this.handleSquareClick(sq, true),
      onSquareClick: (sq) => this.handleSquareClick(sq, false),
      onPieceDrop: (from, to) => this.handlePieceDrop(from, to),
      onFpsUpdate: (fps) => {
        if (this.settings.showFps) {
          const hz = this.scene?.detectedHz >= 90 ? ` / ${this.scene.detectedHz}Hz` : '';
          this.ui.el.fpsPill.textContent = `${fps} FPS${hz}`;
        }
        const settingsModal = document.getElementById('modal-settings');
        if (settingsModal && !settingsModal.classList.contains('hidden')) {
          this.updateGpuProfileReadout();
        }
      },
    });

    this.applyAllSettings({ initCamera: true });
    this.bindUIEvents();
    this.bindKeyboardShortcuts();

    setInterval(() => this.tickClocks(), 100);
    this.boot();
  }

  loadSettings() {
    const defaults = {
      theme: 'celestial',
      cameraPreset: 'classic',
      animSpeed: 'cinematic',
      moveStyle: 'march',
      quality: 'ultra',
      fpsTarget: 'auto',
      bloomScale: 1.0,
      soundPack: 'crystalline',
      volume: 0.72,
      autoQueen: true,
      enablePremove: true,
      moveConfirm: false,
      showThreatRadar: false,
      showHeatmap: false,
      showXRay: false,
      blindfoldMode: false,
      pixelMode: false,
      pixelScale: 3,
      pixelOutline: 0.68,
      pixelDither: true,
      lichessMode: false,
      cameraLocked: false,
      prevThemeBeforeConquest: 'celestial',
      prevSoundBeforeConquest: 'crystalline',
      showFps: false,
      showCoords: true,
      cameraShake: true,
      haptics: true,
      autoFlip: false,
    };
    try {
      const saved = JSON.parse(localStorage.getItem(SETTINGS_KEY) || '{}');
      const merged = { ...defaults, ...saved };
      if (merged.cameraPreset === 'board2d') {
        merged.cameraPreset = 'lichess';
        merged.lichessMode = true;
      }
      return merged;
    } catch {
      return defaults;
    }
  }

  saveSettings() {
    try {
      localStorage.setItem(SETTINGS_KEY, JSON.stringify(this.settings));
    } catch {
      // Ignore storage quota
    }
  }

  saveLocalSession() {
    if (!this.match.source.startsWith('local')) return;
    try {
      localStorage.setItem(AUTOSAVE_KEY, JSON.stringify({
        pgn: this.chess.pgn(),
        source: this.match.source,
        aiLevel: this.match.aiLevel,
        myColor: this.match.myColor,
        white: this.match.white,
        black: this.match.black,
        clocks: this.match.clocks,
      }));
    } catch {
      // Ignore storage errors
    }
  }

  tryRestoreLocalSession() {
    try {
      const raw = localStorage.getItem(AUTOSAVE_KEY);
      if (!raw) return false;
      const data = JSON.parse(raw);
      if (!data.pgn) return false;
      const temp = new Chess();
      temp.loadPgn(data.pgn);
      if (temp.isGameOver() || temp.history().length === 0) return false;

      this.mode = 'play';
      this.ui.setModeUI('play');
      this.match.source = data.source || 'local-ai';
      this.match.aiLevel = data.aiLevel || 2;
      this.match.myColor = data.myColor || 'w';
      this.match.white = data.white || { name: 'You', rating: 'Commander' };
      this.match.black = data.black || { name: 'Chivalry Tactician', rating: 'Club' };
      this.match.clocks = {
        ...(data.clocks || { w: 600000, b: 600000, initialMs: 600000, incW: 0, incB: 0, active: true }),
        lastTick: performance.now(),
      };
      this.orientation = this.match.myColor;
      this.scene.setOrientation(this.orientation, true);

      this.chess = temp;
      this.initialFen = null;
      this.moveHistory = temp.history({ verbose: true });
      this.viewPly = this.moveHistory.length;
      this.rebuildEvalHistory();
      this.scene.syncPosition(this.chess.board(), { cascade: true });
      const last = this.moveHistory[this.moveHistory.length - 1];
      this.scene.setLastMove(last?.from, last?.to);
      this.scene.setCheckSquare(this.chess.inCheck() ? findKingSquare(this.chess, this.chess.turn()) : null);
      this.refreshHUD();
      this.ui.toast(`Resumed local match (Move ${Math.ceil(this.moveHistory.length / 2)})`);
      return true;
    } catch {
      return false;
    }
  }

  applyAllSettings({ initCamera = false, skipTheme = false } = {}) {
    if (!skipTheme) {
      this.scene.applyTheme(this.settings.theme, true);
    }
    this.scene.updateSettings({
      animSpeed: this.settings.animSpeed,
      moveStyle: this.settings.moveStyle || 'march',
      quality: this.settings.quality,
      fpsTarget: this.settings.fpsTarget,
      bloomScale: this.settings.bloomScale,
      showThreatRadar: this.settings.showThreatRadar,
      showHeatmap: this.settings.showHeatmap,
      showXRay: this.settings.showXRay,
      blindfoldMode: this.settings.blindfoldMode,
      pixelMode: this.settings.pixelMode,
      pixelScale: this.settings.pixelScale,
      pixelOutline: this.settings.pixelOutline,
      pixelDither: this.settings.pixelDither,
      lichessMode: this.settings.lichessMode,
      cameraLocked: this.settings.cameraLocked,
      showCoords: this.settings.showCoords,
      cameraShake: this.settings.cameraShake,
    });
    if (initCamera) {
      this.scene.setCameraPreset(this.settings.cameraPreset, true);
    }
    this.sound.pack = this.settings.soundPack;
    this.sound.volume = this.settings.volume;

    this.ui.el.lblTheme.textContent = THEMES[this.settings.theme].name.split(' ')[0];
    this.ui.el.lblCam.textContent = CAMERA_PRESETS[this.settings.cameraPreset].name.split(' ')[0];
    this.ui.el.fpsPill.classList.toggle('hidden', !this.settings.showFps);
    document.getElementById('btn-heatmap').classList.toggle('active', this.settings.showHeatmap);
    const threatQuick = document.getElementById('btn-threat-quick');
    if (threatQuick) threatQuick.classList.toggle('active', this.settings.showThreatRadar);
    const xrayQuick = document.getElementById('btn-xray-quick');
    if (xrayQuick) xrayQuick.classList.toggle('active', !!this.settings.showXRay);

    // Sync Camera Lock button & setting (compact icon on minimal pill!)
    const isCamLocked = !!(this.settings.cameraLocked || this.settings.lichessMode);
    const lockBtn = document.getElementById('btn-lock-cam');
    if (lockBtn) {
      lockBtn.classList.toggle('active', isCamLocked);
      lockBtn.textContent = isCamLocked ? '🔒' : '🔓';
    }

    // Sync 3-Way Engine Switcher: '3d' | 'hd2d' | 'lichess'
    const activeEng = this.settings.lichessMode
      ? 'lichess'
      : !this.settings.pixelMode
        ? '3d'
        : 'hd2d';
    document.querySelectorAll('#engine-switch .eng-btn').forEach((btn) => {
      btn.classList.toggle('active', btn.dataset.engine === activeEng);
    });

    document.getElementById('set-anim-speed').value = this.settings.animSpeed;
    const moveStyleEl = document.getElementById('set-move-style');
    if (moveStyleEl) moveStyleEl.value = this.settings.moveStyle || 'march';
    document.getElementById('set-quality').value = this.settings.quality;
    document.getElementById('set-fps-target').value = this.settings.fpsTarget || 'auto';
    document.getElementById('set-bloom').value = String(this.settings.bloomScale);
    document.getElementById('lbl-bloom-val').textContent = `${Math.round(this.settings.bloomScale * 100)}%`;
    document.getElementById('set-sound-pack').value = this.settings.soundPack;
    document.getElementById('set-volume').value = String(this.settings.volume);
    document.getElementById('lbl-vol-val').textContent = `${Math.round(this.settings.volume * 100)}%`;

    document.getElementById('qol-pixel').checked = this.settings.pixelMode;
    document.getElementById('qol-lichess-mode').checked = !!this.settings.lichessMode;
    document.getElementById('set-pixel-scale').value = String(this.settings.pixelScale);
    document.getElementById('set-pixel-outline').value = String(this.settings.pixelOutline);
    document.getElementById('qol-pixel-dither').checked = this.settings.pixelDither;

    document.getElementById('qol-autoqueen').checked = this.settings.autoQueen;
    document.getElementById('qol-premove').checked = this.settings.enablePremove;
    document.getElementById('qol-confirm').checked = this.settings.moveConfirm;
    document.getElementById('qol-lock-cam').checked = !!this.settings.cameraLocked;
    document.getElementById('qol-xray').checked = !!this.settings.showXRay;
    document.getElementById('qol-threat').checked = this.settings.showThreatRadar;
    document.getElementById('qol-heatmap').checked = this.settings.showHeatmap;
    document.getElementById('qol-blindfold').checked = this.settings.blindfoldMode;
    document.getElementById('qol-fps').checked = this.settings.showFps;
    document.getElementById('qol-coords').checked = this.settings.showCoords;
    document.getElementById('qol-shake').checked = this.settings.cameraShake;
    document.getElementById('qol-haptics').checked = this.settings.haptics;
    document.getElementById('qol-autoflip').checked = this.settings.autoFlip;

    this.updateGpuProfileReadout();

    this.ui.buildThemeCards(this.settings.theme, (id) => this.selectTheme(id));
  }

  updateGpuProfileReadout() {
    const gpuNote = document.getElementById('gpu-profile-note');
    if (!gpuNote || !this.scene) return;
    const hz = `${this.scene.detectedHz || 60}Hz`;
    const draws = this.scene.lastDrawCalls ? ` • ${this.scene.lastDrawCalls} draws` : '';
    if (this.scene.settings.pixelMode && this.scene.pixelRenderRes) {
      const { w, h } = this.scene.pixelRenderRes;
      const modeLabel = this.scene.settings.lichessMode
        ? 'Lichess Crisp Native 2D'
        : 'Songs of Conquest HD-2D';
      const pipe = this.scene.settings.lichessMode ? 'Native DPR • 0 Shadows' : '0× MSAA • 0 Shadows';
      gpuNote.textContent = `${modeLabel} • ${w}×${h} • ${pipe} • ${hz}${draws}`;
      return;
    }
    const desktopRuntime = typeof window !== 'undefined' ? window.ChivalryChessDesktop?.runtime : null;
    const isPcDesktop = !!(typeof window !== 'undefined' && window.ChivalryChessDesktop);
    const tier = desktopRuntime === 'rust'
      ? (this.scene.isIntegratedDesktop ? 'Chivalry Chess PC (Rust • Direct iGPU Fast-Path)' : 'Chivalry Chess PC (Rust • 4K HDR)')
      : isPcDesktop
        ? 'Chivalry Chess PC Desktop'
        : !this.scene.isMobile
          ? (this.scene.isIntegratedDesktop ? 'Desktop Direct iGPU' : 'Desktop 4K HDR')
          : this.scene.isFlagshipMobile
            ? '3D Direct 120Hz (SD870 Fast-Path)'
            : '3D Direct Mobile';
    const gpu = this.scene.gpuName ? ` • ${this.scene.gpuName.slice(0, 26)}` : '';
    const dpr = `DPR ${this.scene.renderer.getPixelRatio().toFixed(2)}×`;
    gpuNote.textContent = `${tier}${gpu} • ${hz} • ${dpr}${draws}`;
  }

  haptic(pattern) {
    if (!this.settings.haptics) return;
    if (typeof navigator !== 'undefined' && typeof navigator.vibrate === 'function') {
      try { navigator.vibrate(pattern); } catch { /* ignore */ }
    }
  }

  setVisualEngineMode(mode) {
    if (mode === '3d') {
      this.settings.pixelMode = false;
      this.settings.lichessMode = false;
      if (this.settings.cameraPreset === 'board2d' || this.settings.cameraPreset === 'lichess') {
        this.settings.cameraPreset = 'classic';
      }
      this.scene.setCameraPreset(this.settings.cameraPreset, false);
      this.ui.toast('3D Sculpted Warriors Mode');
    } else if (mode === 'hd2d') {
      this.settings.pixelMode = true;
      this.settings.lichessMode = false;
      if (this.settings.cameraPreset === 'board2d' || this.settings.cameraPreset === 'lichess') {
        this.settings.cameraPreset = 'classic';
      }
      this.scene.setCameraPreset(this.settings.cameraPreset, false);
      this.ui.toast('Songs of Conquest HD-2D Mode');
    } else if (mode === 'lichess') {
      this.settings.pixelMode = true;
      this.settings.lichessMode = true;
      this.settings.cameraPreset = 'lichess';
      this.scene.setCameraPreset('lichess', false);
      this.ui.toast('Lichess Locked Flat Mode — Board Locked Steady');
    }
    this.haptic(8);
    this.saveSettings();
    this.applyAllSettings({ skipTheme: true });
  }

  toggleCameraLock() {
    if (this.settings.lichessMode) {
      this.ui.toast('Board is always locked steady in Lichess mode (switch to 3D / HD-2D to orbit)');
      return;
    }
    this.settings.cameraLocked = !this.settings.cameraLocked;
    this.haptic(8);
    this.saveSettings();
    this.applyAllSettings({ skipTheme: true });
    this.ui.toast(this.settings.cameraLocked ? 'Board Camera Locked — Will Not Orbit' : 'Board Camera Unlocked');
  }

  setHudCoachBadge(kind) {
    const el = document.getElementById('hud-coach-badge');
    if (!el) return;
    if (!kind) {
      el.classList.add('hidden');
      return;
    }
    const labels = { brilliant: '!!', great: '!', book: 'BOOK', enpassant: 'EP!', mistake: '?', blunder: '??' };
    el.textContent = labels[kind] || kind.toUpperCase();
    el.className = `coach-chip ${kind}`;
  }

  selectTheme(id) {
    this.settings.theme = id;
    if (THEMES[id]?.autoPixelMode && !this.settings.pixelMode && !this.settings.lichessMode) {
      this.settings.pixelMode = true;
      this.settings.soundPack = 'conquest';
    }
    this.saveSettings();
    this.scene.applyTheme(id, false);
    this.applyAllSettings({ skipTheme: true });
  }

  togglePixelConquestMode() {
    if (!this.settings.pixelMode || this.settings.lichessMode) {
      this.settings.prevThemeBeforeConquest = this.settings.theme;
      this.settings.prevSoundBeforeConquest = this.settings.soundPack;
      this.settings.pixelMode = true;
      this.settings.lichessMode = false;
      if (this.settings.cameraPreset === 'lichess') {
        this.settings.cameraPreset = 'classic';
        this.scene.setCameraPreset('classic', false);
      }
      this.settings.theme = 'conquest';
      this.settings.soundPack = 'conquest';
      this.saveSettings();
      this.scene.applyTheme('conquest', false);
      this.applyAllSettings({ skipTheme: true });
      this.ui.showBanner('SONGS OF CONQUEST', 'HD-2D Pixel Fantasy Mode Active', 1900);
      this.sound.playPromote('e4');
    } else {
      this.settings.pixelMode = false;
      this.settings.lichessMode = false;
      if (this.settings.cameraPreset === 'lichess') {
        this.settings.cameraPreset = 'classic';
        this.scene.setCameraPreset('classic', false);
      }
      if (this.settings.theme === 'conquest') {
        const restoreTheme = this.settings.prevThemeBeforeConquest && this.settings.prevThemeBeforeConquest !== 'conquest'
          ? this.settings.prevThemeBeforeConquest
          : 'celestial';
        this.settings.theme = restoreTheme;
        this.settings.soundPack = this.settings.prevSoundBeforeConquest || 'crystalline';
      }
      this.saveSettings();
      this.scene.applyTheme(this.settings.theme, false);
      this.applyAllSettings({ skipTheme: true });
      this.ui.toast(`Restored High-Res 3D (${THEMES[this.settings.theme].name})`);
    }
  }

  async boot() {
    // Native Android OAuth2 PKCE deep-link callback bridge (chivalrychess://oauth?code=...)
    window.__chivalryChessOAuthCallback = async (callbackUrl) => {
      try {
        const ok = await this.lichess.handleOAuthCallbackUrl(callbackUrl);
        if (ok && this.lichess.account) {
          this.ui.hideModal('modal-auth');
          this.onLichessConnected(this.lichess.account);
          this.ui.toast(`Signed into Lichess as ${this.lichess.account.username}`);
        }
      } catch (err) {
        this.ui.toast(`Lichess OAuth error: ${err.message}`);
      }
    };

    if (!this.tryRestoreLocalSession()) {
      this.startLocalGame({ opponent: 'ai-2', color: 'w', clockStr: '10+0', silent: true, cascade: true });
    }

    // Dismiss frame-0 boot splash immediately after the first rendered frame!
    requestAnimationFrame(() => {
      const splash = document.getElementById('boot-splash');
      if (splash) {
        splash.classList.add('fade-out');
        setTimeout(() => splash.remove(), 350);
      }
    });

    try {
      const oauthDone = await this.lichess.handleOAuthCallbackIfPresent();
      if (oauthDone && this.lichess.account) {
        this.onLichessConnected(this.lichess.account);
        this.ui.toast(`Signed into Lichess as ${this.lichess.account.username}`);
        return;
      }
      if (this.lichess.isAuthenticated) {
        const acct = await this.lichess.fetchAccount();
        if (acct) this.onLichessConnected(acct);
      }
    } catch (err) {
      this.ui.toast(`Lichess auth note: ${err.message}`);
    }
  }

  async onLichessConnected(account) {
    this.ui.updateAuthUI(account);
    this.startLichessEventStream();
    const games = await this.lichess.getOngoingGames();
    this.ui.renderOngoingGames(games, (id) => {
      this.ui.hideModal('modal-lobby');
      this.joinLichessGame(id);
    });
  }

  startLichessEventStream() {
    this.lichess.streamEvents((ev) => {
      if (ev.type === 'gameStart' && ev.game) {
        const gId = ev.game.fullId || ev.game.gameId || ev.game.id;
        this.ui.toast(`Lichess match started vs ${ev.game.opponent?.username || 'Opponent'}`, {
          actions: [{ label: 'Join Table', primary: true, onClick: () => this.joinLichessGame(gId) }],
        });
        if (this.mode === 'play' && this.match.source !== 'lichess') {
          this.ui.hideModal('modal-lobby');
          this.joinLichessGame(gId);
        }
      } else if (ev.type === 'challenge' && ev.challenge) {
        const ch = ev.challenge;
        if (ch.challenger?.id !== this.lichess.account?.id) {
          this.ui.toast(
            `Incoming challenge from ${ch.challenger?.name || 'Player'} (${ch.timeControl?.show || 'Casual'})`,
            {
              duration: 12000,
              actions: [
                { label: 'Accept', primary: true, onClick: () => this.lichess.acceptChallenge(ch.id) },
                { label: 'Decline', onClick: () => this.lichess.declineChallenge(ch.id) },
              ],
            }
          );
        }
      }
    });
  }

  // ==================== BOARD / GAME STATE SYNC ====================

  resetBoardState(fen = null, { cascade = true } = {}) {
    this.lichess.abortStream('tv');
    this.lichess.abortStream('game');
    this.stopCinemaPlayback();
    this.stopVisionBlitz();
    this.clearPremoves();
    this.pendingConfirmMove = null;
    this.ui.el.confirmBar.classList.add('hidden');

    this.initialFen = fen;
    this.chess = fen ? new Chess(fen) : new Chess();
    this.moveHistory = [];
    this.moveTimes = [];
    this.lastMoveTimestamp = performance.now();
    this.engineLines = [];
    this.evalHistory = [evaluatePosition(this.chess)];
    this.viewPly = 0;
    this.selectedSquare = null;
    this.match.gameOver = false;
    this.match.aiThinking = false;
    this.lowTimeWarned = { w: false, b: false };

    this.scene.syncPosition(this.chess.board(), { cascade });
    this.scene.setSelectedSquare(null);
    this.scene.setLastMove(null, null);
    this.scene.setCheckSquare(this.chess.inCheck() ? findKingSquare(this.chess, this.chess.turn()) : null);
    this.scene.setHintArrow(null, null);
    this.scene.setCandidateArrows([]);
    this.scene.clearAnnotations();

    this.refreshHUD();
  }

  rebuildEvalHistory() {
    const temp = this.initialFen ? new Chess(this.initialFen) : new Chess();
    this.evalHistory = [evaluatePosition(temp)];
    for (const m of this.moveHistory) {
      temp.move({ from: m.from, to: m.to, promotion: m.promotion });
      this.evalHistory.push(evaluatePosition(temp));
    }
  }

  refreshHUD() {
    const viewChess = this.getViewChess();
    const material = computeMaterial(viewChess);
    const turn = viewChess.turn();

    this.scene.setActiveTurn(turn);
    this.scene.syncCapturedRack(material.capturedByWhite, material.capturedByBlack);

    this.ui.updatePlayers({
      white: this.match.white,
      black: this.match.black,
      orientation: this.orientation,
      activeTurn: this.match.gameOver ? null : turn,
      clocks: this.match.clocks,
      material,
    });

    this.ui.renderMoveList(this.moveHistory, this.viewPly, (ply) => this.jumpToPly(ply));
    this.ui.renderSparkline(this.evalHistory, this.viewPly);
    this.ui.el.branchBtn.classList.toggle('hidden', this.viewPly >= this.moveHistory.length || this.moveHistory.length === 0);

    this.ui.el.fenBox.value = viewChess.fen();
    this.ui.el.pgnBox.value = this.buildFormattedPGN();

    let status = `${turn === 'w' ? 'White' : 'Black'} to move`;
    if (this.viewPly < this.moveHistory.length) {
      status = `Archive Ply ${this.viewPly}/${this.moveHistory.length}`;
    } else if (viewChess.isCheckmate()) {
      status = `Checkmate — ${turn === 'w' ? 'Black' : 'White'} Victorious`;
    } else if (viewChess.isStalemate()) {
      status = 'Draw by Stalemate';
    } else if (viewChess.isDraw()) {
      status = 'Draw';
    } else if (viewChess.inCheck()) {
      status = `${turn === 'w' ? 'White' : 'Black'} Sovereign in CHECK`;
    }
    this.ui.el.statusBar.textContent = status;

    // Show Floating Game-Over Quick Action Bar when a match finishes
    const goBar = document.getElementById('gameover-bar');
    const goTitle = document.getElementById('gameover-title');
    if (goBar && goTitle) {
      const ended = (this.match.gameOver || viewChess.isGameOver()) && this.mode === 'play' && this.viewPly === this.moveHistory.length;
      goBar.classList.toggle('hidden', !ended);
      if (ended) goTitle.textContent = status;
    }

    // Subtle Crimson Viewport Edge Pulse when King is in Check
    const checkVig = document.getElementById('check-vignette');
    if (checkVig) checkVig.classList.toggle('hidden', !viewChess.inCheck() || this.mode === 'vision');

    // Fair-Play guard: never allow engine Multi-PV or X-Ray cheating during an active live Lichess match!
    const fairPlayLocked = this.match.source === 'lichess' && !this.match.gameOver;

    // 3D Threat Radar, Territory Control Heatmap & Pro Tactical X-Ray Sightlines
    this.scene.setThreatSquares(!fairPlayLocked && this.settings.showThreatRadar ? findThreatenedSquares(viewChess) : []);
    this.scene.setControlHeatmap(!fairPlayLocked && this.settings.showHeatmap ? computeControlHeatmap(viewChess) : null);
    const xrayData = !fairPlayLocked ? detectTacticalXRay(viewChess) : null;
    this.scene.setTacticalXRay(this.settings.showXRay ? xrayData : null);
    this.updateProDiagnosticsUI(viewChess, xrayData);

    // Local eval immediately, then Cloud eval + Opening Explorer + Multi-PV (when Engine tab open!)
    const fen = viewChess.fen();
    const localCp = evaluatePosition(viewChess);
    if (Math.abs(localCp) > 50000) {
      this.ui.updateEvalBar(localCp, localCp > 0 ? 1 : -1, 'LOC');
    } else {
      this.ui.updateEvalBar(localCp, null, 'LOC');
    }

    this.scheduleCloudEvalAndExplorer(fen);
    if (!fairPlayLocked && this.isEngineTabOpen()) {
      this.scheduleMultiPVAnalysis(fen, 580);
    } else {
      this.scene.setCandidateArrows([]);
      if (fairPlayLocked) this.renderFairPlayEngineLock();
    }
  }

  buildFormattedPGN() {
    const now = new Date();
    const dateStr = `${now.getFullYear()}.${String(now.getMonth() + 1).padStart(2, '0')}.${String(now.getDate()).padStart(2, '0')}`;
    const eventName = this.match.source === 'lichess'
      ? 'Chivalry Chess Lichess Match'
      : this.mode === 'cinema'
        ? 'Chivalry Chess Cinema Archive'
        : 'Chivalry Chess Tabletop Match';
    const whiteName = (this.match.white?.name || 'White').replace(/"/g, "'");
    const blackName = (this.match.black?.name || 'Black').replace(/"/g, "'");
    let result = '*';
    if (this.chess.isCheckmate()) {
      result = this.chess.turn() === 'w' ? '0-1' : '1-0';
    } else if (this.chess.isDraw() || this.chess.isStalemate()) {
      result = '1/2-1/2';
    }
    const headers = [
      `[Event "${eventName}"]`,
      `[Site "Chivalry Chess PC / Android"]`,
      `[Date "${dateStr}"]`,
      `[Round "-"]`,
      `[White "${whiteName}"]`,
      `[Black "${blackName}"]`,
      `[Result "${result}"]`,
    ];
    if (this.initialFen) {
      headers.push(`[SetUp "1"]`, `[FEN "${this.initialFen}"]`);
    }
    const moveTokens = [];
    for (let i = 0; i < this.moveHistory.length; i++) {
      if (i % 2 === 0) moveTokens.push(`${Math.floor(i / 2) + 1}.`);
      moveTokens.push(this.moveHistory[i].san);
    }
    if (result !== '*') moveTokens.push(result);
    return `${headers.join('\n')}\n\n${moveTokens.join(' ') || '*'}`;
  }

  isEngineTabOpen() {
    if (document.body.classList.contains('ledger-closed')) return false;
    const pane = document.getElementById('tab-engine');
    return !!(pane && pane.classList.contains('active'));
  }

  renderFairPlayEngineLock() {
    const list = document.getElementById('engine-lines-list');
    const dTag = document.getElementById('engine-depth-tag');
    if (dTag) dTag.textContent = 'LOCKED';
    if (list) list.innerHTML = '<div class="muted-note">Fair-Play Shield: Engine lines & X-Ray are disabled during active live Lichess matches.</div>';
  }

  updateProDiagnosticsUI(viewChess, xrayData) {
    const phaseEl = document.getElementById('pro-phase-pill');
    const tagsEl = document.getElementById('pro-structure-tags');
    const timeEl = document.getElementById('pro-time-summary');
    if (!phaseEl || !tagsEl) return;

    const diag = analyzePositionStructure(viewChess, xrayData);
    phaseEl.textContent = diag.phase;
    tagsEl.innerHTML = '';
    if (diag.tags.length === 0) {
      const sp = document.createElement('span');
      sp.className = 'diag-chip';
      sp.textContent = 'Balanced Structure';
      tagsEl.appendChild(sp);
    } else {
      for (const tg of diag.tags) {
        const sp = document.createElement('span');
        sp.className = `diag-chip ${tg.tone || ''}`;
        sp.textContent = tg.label;
        tagsEl.appendChild(sp);
      }
    }

    if (timeEl) {
      if (this.moveTimes.length === 0) {
        timeEl.textContent = 'Move timing starts after move 1.';
      } else {
        const wTimes = this.moveTimes.filter((_, idx) => idx % 2 === 0);
        const bTimes = this.moveTimes.filter((_, idx) => idx % 2 === 1);
        const avg = (arr) => arr.length ? (arr.reduce((a, b) => a + b, 0) / arr.length / 1000).toFixed(1) : '--';
        const lastSec = (this.moveTimes[this.moveTimes.length - 1] / 1000).toFixed(1);
        timeEl.textContent = `Avg think — W: ${avg(wTimes)}s • B: ${avg(bTimes)}s • Last: ${lastSec}s`;
      }
    }
  }

  scheduleMultiPVAnalysis(fen, budgetMs = 580) {
    if (this.match.source === 'lichess' && !this.match.gameOver) {
      this.renderFairPlayEngineLock();
      this.scene.setCandidateArrows([]);
      return;
    }
    if (this.engineAnalyzeDebounce) clearTimeout(this.engineAnalyzeDebounce);
    const dTag = document.getElementById('engine-depth-tag');
    if (dTag) dTag.textContent = 'Thinking...';

    this.engineAnalyzeDebounce = setTimeout(async () => {
      try {
        const res = await analyzePositionMultiPV(Chess, fen, { multiPV: 3, timeBudgetMs: budgetMs });
        if (this.getViewChess().fen() !== fen) return;
        this.engineLines = res.lines || [];
        if (dTag) dTag.textContent = `D${res.depth || 0} • ${res.nodes >= 1000 ? `${(res.nodes / 1000).toFixed(1)}k` : res.nodes}`;
        this.renderEngineLines(this.engineLines);
        this.scene.setCandidateArrows(this.showCandidateArrows && this.isEngineTabOpen() ? this.engineLines : []);
      } catch {
        if (dTag) dTag.textContent = 'Ready';
      }
    }, 180);
  }

  renderEngineLines(lines) {
    const list = document.getElementById('engine-lines-list');
    if (!list) return;
    list.innerHTML = '';
    if (!lines || lines.length === 0) {
      list.innerHTML = '<div class="muted-note">No legal moves in this position.</div>';
      return;
    }
    lines.forEach((ln, idx) => {
      const row = document.createElement('div');
      row.className = 'pv-row';
      const rank = document.createElement('span');
      rank.className = `pv-rank r${idx + 1}`;
      rank.textContent = `#${idx + 1}`;

      const score = document.createElement('span');
      score.className = 'pv-score';
      if (ln.mate != null) {
        score.textContent = `${ln.mate > 0 ? '+' : '-'}M${Math.abs(ln.mate)}`;
      } else {
        const p = (ln.evalCp || 0) / 100;
        score.textContent = `${p > 0 ? '+' : ''}${p.toFixed(1)}`;
      }

      const sans = document.createElement('span');
      sans.className = 'pv-sans';
      sans.textContent = (ln.sanLine || []).join(' ');

      row.append(rank, score, sans);
      row.addEventListener('mouseenter', () => this.scene.setHintArrow(ln.from, ln.to, idx === 0 ? 0xf5c451 : idx === 1 ? 0x4cc9f0 : 0xc77dff));
      row.addEventListener('mouseleave', () => this.scene.setHintArrow(null, null));
      row.addEventListener('click', () => {
        if (this.mode === 'sandbox' || (this.mode === 'play' && this.match.source !== 'lichess')) {
          this.attemptUserMove(ln.from, ln.to, ln.promotion || null);
        }
      });
      list.appendChild(row);
    });
  }

  // ==================== PRO COORDINATE VISION BLITZ TRAINER ====================
  startVisionMode() {
    if (this.blunderRetry) this.exitBlunderRetry();
    this.mode = 'vision';
    this.ui.setModeUI('vision');
    this.resetBoardState(null, { cascade: false });
    this.match.source = 'vision';
    this.match.white = { name: 'Vision Blitz', rating: '30s Drill' };
    this.match.black = { name: 'Best Score', rating: String(this.visionState.best) };
    document.getElementById('vision-best').textContent = String(this.visionState.best);
    document.getElementById('vision-score').textContent = '0';
    document.getElementById('vision-timer').textContent = '30.0s';
    document.getElementById('btn-vision-start').textContent = 'Start 30s';
    this.pickNextVisionSquare();
    this.refreshHUD();
  }

  pickNextVisionSquare() {
    const files = 'abcdefgh';
    let sq = this.visionState.target;
    while (sq === this.visionState.target) {
      sq = files[Math.floor(Math.random() * 8)] + (1 + Math.floor(Math.random() * 8));
    }
    this.visionState.target = sq;
    const el = document.getElementById('vision-target-sq');
    if (el) el.textContent = sq;
  }

  beginVisionBlitz() {
    if (this.visionState.active) {
      this.stopVisionBlitz();
      return;
    }
    this.visionState.active = true;
    this.visionState.score = 0;
    this.visionState.streak = 0;
    this.visionState.endMs = performance.now() + 30000;
    document.getElementById('vision-score').textContent = '0';
    document.getElementById('btn-vision-start').textContent = 'Stop';
    this.pickNextVisionSquare();
    this.sound.playSelect();

    this.visionState.timer = setInterval(() => {
      const rem = Math.max(0, this.visionState.endMs - performance.now());
      const tEl = document.getElementById('vision-timer');
      if (tEl) tEl.textContent = `${(rem / 1000).toFixed(1)}s`;
      if (rem <= 0) {
        const finalScore = this.visionState.score;
        this.stopVisionBlitz();
        if (finalScore > this.visionState.best) {
          this.visionState.best = finalScore;
          try { localStorage.setItem('cb_vision_best', String(finalScore)); } catch { /* ignore */ }
          document.getElementById('vision-best').textContent = String(finalScore);
          this.ui.showBanner('NEW RECORD!', `Vision Blitz: ${finalScore} Squares`, 2400);
          this.sound.playGameOver(true);
        } else {
          this.ui.showBanner('TIME UP', `Vision Score: ${finalScore}`, 2000);
          this.sound.playSelect();
        }
      }
    }, 100);
  }

  stopVisionBlitz() {
    this.visionState.active = false;
    if (this.visionState.timer) {
      clearInterval(this.visionState.timer);
      this.visionState.timer = null;
    }
    const btn = document.getElementById('btn-vision-start');
    if (btn) btn.textContent = 'Start 30s';
  }

  handleVisionTap(sq) {
    if (!this.visionState.active) {
      this.beginVisionBlitz();
    }
    if (sq === this.visionState.target) {
      this.visionState.score++;
      this.visionState.streak++;
      document.getElementById('vision-score').textContent = String(this.visionState.score);
      this.scene.flashSquare(sq, 0x48e5c2);
      this.sound.playMove(sq, false);
      this.haptic(8);
      this.pickNextVisionSquare();
    } else {
      this.visionState.streak = 0;
      this.scene.flashSquare(sq, 0xff335c);
      this.sound.playIllegal();
      this.haptic([18, 22]);
    }
  }

  scheduleCloudEvalAndExplorer(fen) {
    if (this.evalDebounce) clearTimeout(this.evalDebounce);
    this.evalDebounce = setTimeout(async () => {
      try {
        const cloud = await this.lichess.fetchCloudEval(fen);
        if (cloud && cloud.pvs && cloud.pvs[0] && this.getViewChess().fen() === fen) {
          const pv = cloud.pvs[0];
          this.ui.updateEvalBar(pv.cp ?? 0, pv.mate ?? null, 'CLOUD');
          this.lastCloudBestUci = pv.moves ? pv.moves.split(' ')[0] : null;
          // Refine current ply eval in sparkline with Cloud Eval!
          if (typeof pv.cp === 'number' && this.evalHistory[this.viewPly] !== undefined) {
            this.evalHistory[this.viewPly] = pv.cp;
            this.ui.renderSparkline(this.evalHistory, this.viewPly);
          }
        } else {
          this.lastCloudBestUci = null;
        }
      } catch {
        this.lastCloudBestUci = null;
      }
    }, 320);

    if (this.explorerDebounce) clearTimeout(this.explorerDebounce);
    this.explorerDebounce = setTimeout(async () => {
      try {
        const data = await this.lichess.fetchOpeningExplorer(fen, this.explorerDb);
        if (this.getViewChess().fen() !== fen) return;
        const openEl = document.getElementById('hud-opening-text');
        if (openEl) {
          openEl.textContent = data?.opening?.name || (this.moveHistory.length === 0 ? 'Starting Position' : openEl.textContent);
        }
        this.ui.renderExplorer(
          data,
          (uci) => {
            if (!uci) this.scene.setHintArrow(null, null);
            else this.scene.setHintArrow(uci.slice(0, 2), uci.slice(2, 4), 0x4cc9f0);
          },
          (uci) => {
            if (this.mode === 'sandbox' || (this.mode === 'play' && this.match.source !== 'lichess')) {
              this.attemptUserMove(uci.slice(0, 2), uci.slice(2, 4), uci[4]);
            }
          }
        );
      } catch {
        // Offline / rate-limited silently ignored
      }
    }, 380);
  }

  getViewChess() {
    if (this.viewPly === this.moveHistory.length) return this.chess;
    const temp = this.initialFen ? new Chess(this.initialFen) : new Chess();
    for (let i = 0; i < this.viewPly; i++) {
      const m = this.moveHistory[i];
      temp.move({ from: m.from, to: m.to, promotion: m.promotion });
    }
    return temp;
  }

  jumpToPly(ply) {
    const clamped = Math.max(0, Math.min(this.moveHistory.length, ply));
    if (clamped === this.viewPly) return;
    this.viewPly = clamped;
    this.selectedSquare = null;
    this.scene.setSelectedSquare(null);
    this.scene.setHintArrow(null, null);

    const viewChess = this.getViewChess();
    this.scene.syncPosition(viewChess.board(), { cascade: false });
    const last = clamped > 0 ? this.moveHistory[clamped - 1] : null;
    this.scene.setLastMove(last?.from, last?.to);
    this.scene.setCheckSquare(viewChess.inCheck() ? findKingSquare(viewChess, viewChess.turn()) : null);
    this.sound.playSelect();
    this.refreshHUD();
  }

  // ==================== MOVE EXECUTION & WARRIOR CHOREOGRAPHY ====================

  applyMoveAnimated(moveInput, { fromRemote = false, isOpponent = false, silentBanner = false } = {}) {
    if (this.viewPly < this.moveHistory.length) {
      this.viewPly = this.moveHistory.length;
      this.scene.syncPosition(this.chess.board(), { cascade: false });
    }

    let move;
    try {
      move = this.chess.move(moveInput);
    } catch {
      return null;
    }
    if (!move) return null;

    const nowMs = performance.now();
    const thinkMs = Math.max(50, Math.min(600000, nowMs - (this.lastMoveTimestamp || nowMs)));
    this.lastMoveTimestamp = nowMs;
    this.moveTimes.push(thinkMs);

    const prevEval = this.evalHistory[this.evalHistory.length - 1] ?? 0;
    const newEval = evaluatePosition(this.chess);
    this.moveHistory.push(move);
    this.evalHistory.push(newEval);
    this.viewPly = this.moveHistory.length;
    this.selectedSquare = null;
    this.scene.setSelectedSquare(null);
    this.scene.setHintArrow(null, null);

    // Floating 3D Internet-Chess Move Classification Badges (!! Brilliant, ! Great, EP!, ??, ?)
    const moverSign = move.color === 'w' ? 1 : -1;
    const evalDelta = (newEval - prevEval) * moverSign;
    const isEnPassant = !!(move.flags && move.flags.includes('e'));
    const isUnderpromo = !!(move.promotion && move.promotion !== 'q');

    if (isEnPassant) {
      setTimeout(() => this.scene.spawnMoveBadge(move.to, 'enpassant'), 240);
      this.setHudCoachBadge('enpassant');
      if (!silentBanner) this.ui.showBanner('EN PASSANT!', 'Holy Hell — Spectral Capture', 1800);
    } else if (this.chess.isCheckmate() || (evalDelta >= 260 && (move.piece === 'q' || move.piece === 'r' || move.san.includes('+')))) {
      setTimeout(() => this.scene.spawnMoveBadge(move.to, 'brilliant'), 280);
      this.setHudCoachBadge('brilliant');
    } else if (evalDelta >= 165 || isUnderpromo) {
      setTimeout(() => this.scene.spawnMoveBadge(move.to, 'great'), 260);
      this.setHudCoachBadge('great');
    } else if (evalDelta <= -310 && this.moveHistory.length > 4) {
      setTimeout(() => this.scene.spawnMoveBadge(move.to, 'blunder'), 280);
      this.setHudCoachBadge('blunder');
    } else if (evalDelta <= -175 && this.moveHistory.length > 6) {
      setTimeout(() => this.scene.spawnMoveBadge(move.to, 'mistake'), 280);
      this.setHudCoachBadge('mistake');
    } else if (this.moveHistory.length <= 8) {
      this.setHudCoachBadge('book');
    } else {
      this.setHudCoachBadge(null);
    }

    if (this.match.clocks.active && this.match.source.startsWith('local')) {
      if (move.color === 'w') this.match.clocks.w += this.match.clocks.incW;
      else this.match.clocks.b += this.match.clocks.incB;
      this.match.clocks.lastTick = performance.now();
    }

    const isCheck = this.chess.inCheck();
    const isCheckmate = this.chess.isCheckmate();
    const isDraw = this.chess.isDraw() || this.chess.isStalemate();
    const kingSquare = isCheck ? findKingSquare(this.chess, this.chess.turn()) : null;
    const checkers = isCheck ? findCheckers(this.chess) : [];

    this.scene.animateMove(move, {
      isCheck,
      isCheckmate,
      kingSquare,
      attackerSquares: checkers,
      onStep: () => {
        this.sound.playSelect();
      },
      onImpact: (kind) => {
        if (kind === 'capture') {
          this.sound.playCapture(move.to);
          this.haptic([22, 24, 36]);
        } else if (move.flags.includes('k') || move.flags.includes('q')) {
          this.sound.playCastle(move.to);
          this.haptic([14, 28, 14]);
        } else {
          this.sound.playMove(move.to, isOpponent);
          this.haptic(10);
        }
      },
    });

    if (move.promotion) {
      this.sound.playPromote(move.to);
      if (!silentBanner) this.ui.showBanner('ASCENSION', `Crowned ${move.promotion.toUpperCase()}`, 1700);
    }

    if (isCheckmate) {
      this.match.gameOver = true;
      this.match.clocks.active = false;
      const winner = move.color === 'w' ? 'WHITE VANGUARD' : 'BLACK LEGION';
      this.sound.playGameOver(true);
      this.haptic([28, 30, 28, 30, 65]);
      if (!silentBanner) this.ui.showBanner('CHECKMATE', `${winner} VICTORIOUS`, 3600);
    } else if (isCheck) {
      setTimeout(() => { this.sound.playCheck(kingSquare || move.to); this.haptic([16, 20, 38]); }, 210);
      if (!silentBanner) this.ui.showBanner('CHECK', `${this.chess.turn() === 'w' ? 'White' : 'Black'} Sovereign Under Siege`, 1250);
    } else if (isDraw) {
      this.match.gameOver = true;
      this.match.clocks.active = false;
      if (!silentBanner) this.ui.showBanner('STALEMATE / DRAW', 'Honors Even', 2500);
    }

    if (this.match.source === 'local-human' && this.settings.autoFlip && !this.match.gameOver) {
      this.orientation = this.chess.turn();
      this.scene.setOrientation(this.orientation, false);
    }

    this.saveLocalSession();
    this.refreshHUD();

    if (fromRemote || isOpponent) {
      this.tryExecuteQueuedPremove();
    }

    return move;
  }

  // ==================== INTERACTION, PREMOVES & CONFIRMATION ====================

  isPlayersTurn() {
    if (this.match.gameOver) return false;
    if (this.viewPly < this.moveHistory.length) return false;
    if (this.mode === 'tv' || this.mode === 'cinema') return false;
    if (this.mode === 'sandbox' || this.match.source === 'local-human') return true;
    return this.chess.turn() === this.match.myColor;
  }

  canPremoveNow() {
    if (!this.settings.enablePremove) return false;
    if (this.match.gameOver || this.viewPly < this.moveHistory.length) return false;
    if (this.mode !== 'play') return false;
    if (this.match.source === 'local-human') return false;
    return this.chess.turn() !== this.match.myColor;
  }

  canInteractPiece(sq) {
    if (this.mode === 'tv' || this.mode === 'cinema' || this.mode === 'vision') return false;
    if (this.match.gameOver || this.viewPly < this.moveHistory.length) return false;
    const piece = this.chess.get(sq);
    if (!piece) return false;
    if (this.isPlayersTurn()) return piece.color === this.chess.turn();
    if (this.canPremoveNow()) return piece.color === this.match.myColor;
    return false;
  }

  handleSquareClick(sq, isPieceDown = false) {
    if (this.mode === 'vision') {
      this.handleVisionTap(sq);
      return;
    }
    if (this.mode === 'tv' || this.mode === 'cinema') return;
    if (this.viewPly < this.moveHistory.length) {
      this.jumpToPly(this.moveHistory.length);
      return;
    }

    const piece = this.chess.get(sq);

    if (this.canPremoveNow()) {
      if (this.selectedSquare) {
        if (this.selectedSquare === sq && !isPieceDown) {
          this.selectedSquare = null;
          this.scene.setSelectedSquare(null);
          return;
        }
        if (piece && piece.color === this.match.myColor) {
          this.selectedSquare = sq;
          this.scene.setSelectedSquare(sq, []);
          this.sound.playSelect();
          return;
        }
        this.queuePremove(this.selectedSquare, sq);
        this.selectedSquare = null;
        this.scene.setSelectedSquare(null);
        return;
      }
      if (piece && piece.color === this.match.myColor) {
        this.selectedSquare = sq;
        this.scene.setSelectedSquare(sq, []);
        this.sound.playSelect();
      }
      return;
    }

    if (!this.isPlayersTurn()) return;

    if (piece && piece.color === this.chess.turn()) {
      if (this.selectedSquare === sq && !isPieceDown) {
        this.selectedSquare = null;
        this.scene.setSelectedSquare(null);
        return;
      }
      this.selectedSquare = sq;
      const legal = this.chess.moves({ square: sq, verbose: true });
      this.scene.setSelectedSquare(sq, legal);
      this.sound.playSelect();
      this.haptic(8);
      return;
    }

    if (this.selectedSquare) {
      this.attemptUserMove(this.selectedSquare, sq);
    }
  }

  handlePieceDrop(fromSq, toSq) {
    if (this.canPremoveNow()) {
      this.queuePremove(fromSq, toSq);
      this.selectedSquare = null;
      this.scene.setSelectedSquare(null);
      return false;
    }
    if (!this.isPlayersTurn()) return false;
    const prevPly = this.moveHistory.length;
    const ok = this.attemptUserMove(fromSq, toSq);
    return ok && (this.moveHistory.length > prevPly || !!this.pendingPromoResolve);
  }

  queuePremove(from, to) {
    this.premoveQueue.push({ from, to });
    this.scene.setPremoves(this.premoveQueue);
    this.ui.el.premoveCount.textContent = String(this.premoveQueue.length);
    this.ui.el.premoveBar.classList.remove('hidden');
    this.sound.playPremove();
  }

  clearPremoves() {
    this.premoveQueue = [];
    this.scene.setPremoves([]);
    this.ui.el.premoveBar.classList.add('hidden');
  }

  tryExecuteQueuedPremove() {
    if (this.premoveQueue.length === 0 || !this.isPlayersTurn()) return;
    const next = this.premoveQueue.shift();
    this.scene.setPremoves(this.premoveQueue);
    if (this.premoveQueue.length === 0) {
      this.ui.el.premoveBar.classList.add('hidden');
    } else {
      this.ui.el.premoveCount.textContent = String(this.premoveQueue.length);
    }

    setTimeout(() => {
      const ok = this.attemptUserMove(next.from, next.to, 'q', true);
      if (!ok) {
        this.clearPremoves();
        this.sound.playIllegal();
      }
    }, 90);
  }

  attemptUserMove(from, to, forcedPromo = null, skipConfirm = false) {
    const legal = this.chess.moves({ square: from, verbose: true }).filter((m) => m.to === to);
    if (legal.length === 0) {
      this.sound.playIllegal();
      this.selectedSquare = null;
      this.scene.setSelectedSquare(null);
      return false;
    }

    const isPromotion = legal.some((m) => !!m.promotion);
    const finalize = (promoPiece) => {
      const chosen = legal.find((m) => !isPromotion || m.promotion === promoPiece) || legal[0];

      if (this.settings.moveConfirm && !skipConfirm && this.mode === 'play') {
        this.pendingConfirmMove = chosen;
        this.ui.el.confirmSan.textContent = chosen.san;
        this.ui.el.confirmBar.classList.remove('hidden');
        this.scene.setHintArrow(chosen.from, chosen.to, 0xf7c948);
        return;
      }

      this.commitUserMove(chosen);
    };

    if (isPromotion) {
      if (forcedPromo) finalize(forcedPromo);
      else if (this.settings.autoQueen && !this.altKeyDown) finalize('q');
      else this.promptPromotion().then((p) => finalize(p));
      return true;
    }

    finalize(null);
    return true;
  }

  promptPromotion() {
    return new Promise((resolve) => {
      this.pendingPromoResolve = resolve;
      this.ui.showModal('modal-promo');
    });
  }

  async commitUserMove(moveObj) {
    this.pendingConfirmMove = null;
    this.ui.el.confirmBar.classList.add('hidden');

    if (this.mode === 'puzzle') {
      this.handlePuzzleUserMove(moveObj);
      return;
    }

    if (this.blunderRetry && this.blunderRetry.active) {
      this.handleBlunderRetryMove(moveObj);
      return;
    }

    if (this.match.source === 'lichess' && this.match.lichessGameId) {
      const uci = moveObj.from + moveObj.to + (moveObj.promotion || '');
      const localApplied = this.applyMoveAnimated({
        from: moveObj.from,
        to: moveObj.to,
        promotion: moveObj.promotion,
      });
      if (!localApplied) return;
      try {
        await this.lichess.makeBoardMove(this.match.lichessGameId, uci);
      } catch (err) {
        this.ui.toast(`Lichess rejected move: ${err.message}`);
        this.chess.undo();
        this.moveHistory.pop();
        this.moveTimes.pop();
        this.evalHistory.pop();
        this.viewPly = this.moveHistory.length;
        this.scene.syncPosition(this.chess.board(), { cascade: false });
        this.refreshHUD();
      }
      return;
    }

    const applied = this.applyMoveAnimated({
      from: moveObj.from,
      to: moveObj.to,
      promotion: moveObj.promotion,
    });
    if (!applied) return;

    if (this.match.source === 'local-ai' && !this.match.gameOver && this.chess.turn() !== this.match.myColor) {
      this.triggerLocalAIMove();
    }
  }

  async triggerLocalAIMove() {
    if (this.match.aiThinking || this.match.gameOver) return;
    this.match.aiThinking = true;
    const fen = this.chess.fen();
    const minDelay = this.settings.animSpeed === 'instant' ? 90 : 240;

    // Collect recent FENs so the off-thread AI detects & avoids unwanted threefold repetitions!
    const recentFens = [];
    if (this.moveHistory.length > 0) {
      const replay = this.initialFen ? new Chess(this.initialFen) : new Chess();
      recentFens.push(replay.fen());
      const start = Math.max(0, this.moveHistory.length - 16);
      for (let i = 0; i < this.moveHistory.length; i++) {
        replay.move(this.moveHistory[i]);
        if (i >= start) recentFens.push(replay.fen());
      }
    }

    try {
      const [res] = await Promise.all([
        findBestLocalMove(Chess, fen, this.match.aiLevel, { recentFens, useBook: true }),
        new Promise((r) => setTimeout(r, minDelay)),
      ]);
      if (this.chess.fen() !== fen || this.match.gameOver) return;
      if (res && res.move) {
        this.applyMoveAnimated(res.move, { isOpponent: true });
      }
    } finally {
      this.match.aiThinking = false;
    }
  }

  // ==================== GAME MODES ====================

  startLocalGame({ opponent = 'ai-2', color = 'w', clockStr = '10+0', silent = false, cascade = true }) {
    if (this.blunderRetry) this.exitBlunderRetry();
    this.mode = 'play';
    this.ui.setModeUI('play');

    const resolvedColor = color === 'random' ? (Math.random() < 0.5 ? 'w' : 'b') : color;
    const [mins, inc] = clockStr.split('+').map(Number);
    const hasClock = mins > 0;

    const aiLabels = {
      'ai-1': { name: 'Squire', rating: 'Casual', level: 1 },
      'ai-2': { name: 'Iron Vanguard', rating: 'Club', level: 2 },
      'ai-3': { name: 'Grand Marshal', rating: 'Master', level: 3 },
      'ai-4': { name: 'Berserker', rating: 'Gambit', level: 4 },
    };

    const isHuman = opponent === 'human';
    this.match.source = isHuman ? 'local-human' : 'local-ai';
    this.match.aiLevel = isHuman ? 2 : aiLabels[opponent].level;
    this.match.myColor = resolvedColor;
    this.match.lichessGameId = null;

    const myName = this.lichess.account?.username || 'You';
    const oppInfo = isHuman ? { name: 'Commander II', rating: 'Local' } : aiLabels[opponent];

    this.match.white = resolvedColor === 'w' ? { name: myName, rating: 'Commander' } : oppInfo;
    this.match.black = resolvedColor === 'b' ? { name: myName, rating: 'Commander' } : oppInfo;
    const initMs = hasClock ? mins * 60000 : null;
    this.match.clocks = {
      w: initMs,
      b: initMs,
      initialMs: initMs || 600000,
      incW: (inc || 0) * 1000,
      incB: (inc || 0) * 1000,
      active: hasClock,
      lastTick: performance.now(),
    };

    this.orientation = resolvedColor;
    this.scene.setOrientation(this.orientation, silent);
    this.resetBoardState(null, { cascade });
    localStorage.removeItem(AUTOSAVE_KEY);

    if (!silent) {
      this.ui.showBanner('DEPLOYED', `${this.match.white.name} vs ${this.match.black.name}`, 1800);
    }

    if (this.match.source === 'local-ai' && this.match.myColor === 'b') {
      this.triggerLocalAIMove();
    }
  }

  // ==================== LICHESS LIVE BOARD API ====================

  joinLichessGame(gameId) {
    if (this.blunderRetry) this.exitBlunderRetry();
    this.mode = 'play';
    this.ui.setModeUI('play');
    this.resetBoardState(null, { cascade: true });

    this.match.source = 'lichess';
    this.match.lichessGameId = gameId;
    this.ui.el.chatLog.innerHTML = '';
    this.ui.toast(`Connecting to Lichess match ${gameId}...`);

    this.lichess.streamBoardGame(
      gameId,
      (ev) => this.handleLichessGameEvent(ev),
      (err) => {
        if (err) this.ui.toast(`Lichess game stream closed: ${err.message}`);
      }
    );
  }

  handleLichessGameEvent(ev) {
    if (ev.type === 'gameFull') {
      const myId = this.lichess.account?.id?.toLowerCase();
      const bId = ev.black?.id?.toLowerCase();
      this.match.myColor = bId === myId ? 'b' : 'w';
      this.orientation = this.match.myColor;
      this.scene.setOrientation(this.orientation, false);

      this.match.white = {
        name: ev.white?.name || (ev.white?.aiLevel ? `Stockfish Lv.${ev.white.aiLevel}` : 'White'),
        rating: ev.white?.rating ? String(ev.white.rating) : 'Lichess',
      };
      this.match.black = {
        name: ev.black?.name || (ev.black?.aiLevel ? `Stockfish Lv.${ev.black.aiLevel}` : 'Black'),
        rating: ev.black?.rating ? String(ev.black.rating) : 'Lichess',
      };

      const startFen = ev.initialFen && ev.initialFen !== 'startpos' ? ev.initialFen : null;
      this.initialFen = startFen;
      this.chess = startFen ? new Chess(startFen) : new Chess();
      this.moveHistory = [];

      const uciList = (ev.state?.moves || '').trim().split(/\s+/).filter(Boolean);
      for (const uci of uciList) {
        const mv = this.chess.move({ from: uci.slice(0, 2), to: uci.slice(2, 4), promotion: uci[4] });
        if (mv) this.moveHistory.push(mv);
      }
      this.viewPly = this.moveHistory.length;
      this.rebuildEvalHistory();
      this.scene.syncPosition(this.chess.board(), { cascade: true });
      const last = this.moveHistory[this.moveHistory.length - 1];
      this.scene.setLastMove(last?.from, last?.to);
      this.scene.setCheckSquare(this.chess.inCheck() ? findKingSquare(this.chess, this.chess.turn()) : null);

      this.match.clocks.initialMs = ev.clock?.initial || 600000;
      this.syncLichessStateClocks(ev.state);
      this.ui.showBanner('LICHESS LIVE', `${this.match.white.name} vs ${this.match.black.name}`, 2000);
      this.refreshHUD();
    } else if (ev.type === 'gameState') {
      const uciList = (ev.moves || '').trim().split(/\s+/).filter(Boolean);
      for (let i = this.moveHistory.length; i < uciList.length; i++) {
        const uci = uciList[i];
        const isOpp = this.chess.turn() !== this.match.myColor;
        this.applyMoveAnimated(
          { from: uci.slice(0, 2), to: uci.slice(2, 4), promotion: uci[4] },
          { fromRemote: true, isOpponent: isOpp }
        );
      }
      this.syncLichessStateClocks(ev);

      if (ev.status && ev.status !== 'started') {
        this.match.gameOver = true;
        this.match.clocks.active = false;
        const winText = ev.winner ? `${ev.winner.toUpperCase()} WINS (${ev.status})` : ev.status.toUpperCase();
        this.ui.showBanner('MATCH CONCLUDED', winText, 3500);
        this.sound.playGameOver(ev.winner === (this.match.myColor === 'w' ? 'white' : 'black'));
      }
      this.refreshHUD();
    } else if (ev.type === 'chatLine') {
      this.ui.appendChat(ev.username || 'System', ev.text || '');
    }
  }

  syncLichessStateClocks(state) {
    if (!state) return;
    this.match.clocks.w = typeof state.wtime === 'number' ? state.wtime : null;
    this.match.clocks.b = typeof state.btime === 'number' ? state.btime : null;
    this.match.clocks.incW = state.winc || 0;
    this.match.clocks.incB = state.binc || 0;
    this.match.clocks.active = state.status === 'started' && this.match.clocks.w != null;
    this.match.clocks.lastTick = performance.now();
  }

  // ==================== ZERO-AUTH LICHESS TV ====================

  async startLichessTV(channel = 'top') {
    if (this.blunderRetry) this.exitBlunderRetry();
    this.mode = 'tv';
    this.tvChannel = channel;
    this.ui.setModeUI('tv');
    this.resetBoardState(null, { cascade: false });
    this.match.source = 'tv';

    document.querySelectorAll('#tv-channel-chips .seg-btn').forEach((c) => {
      c.classList.toggle('active', c.dataset.channel === channel);
    });
    this.ui.el.tvStatus.textContent = `Tuning into Lichess ${channel.toUpperCase()}...`;

    try {
      const channels = await this.lichess.fetchTVChannels();
      const chData = channels[channel] || channels.top || channels.blitz;
      if (chData && chData.gameId) {
        this.ui.el.tvStatus.textContent = `Streaming ${channel.toUpperCase()} #${chData.gameId}`;
        this.streamTVGameById(chData.gameId);
        return;
      }
    } catch {
      // Fallback to /api/tv/feed
    }

    this.lichess.streamTVFeed(
      (ev) => this.handleTVFeedEvent(ev),
      (err) => {
        if (err) this.ui.el.tvStatus.textContent = `TV interrupted: ${err.message}`;
      }
    );
  }

  streamTVGameById(gameId) {
    let initialized = false;
    this.lichess.streamPublicGame(
      gameId,
      (ev) => {
        if (!initialized && ev.players) {
          initialized = true;
          const w = ev.players.white;
          const b = ev.players.black;
          this.match.white = {
            name: `${w?.user?.title ? w.user.title + ' ' : ''}${w?.user?.name || 'White'}`,
            rating: w?.rating ? String(w.rating) : 'GM',
          };
          this.match.black = {
            name: `${b?.user?.title ? b.user.title + ' ' : ''}${b?.user?.name || 'Black'}`,
            rating: b?.rating ? String(b.rating) : 'GM',
          };
          this.chess = ev.fen ? new Chess(ev.fen) : new Chess();
          this.initialFen = ev.fen || null;
          this.moveHistory = [];
          this.evalHistory = [evaluatePosition(this.chess)];
          this.viewPly = 0;
          this.scene.syncPosition(this.chess.board(), { cascade: true });
          this.ui.el.tvStatus.textContent = `${this.match.white.name} vs ${this.match.black.name}`;
          this.ui.showBanner('LICHESS TV', `${this.match.white.name} vs ${this.match.black.name}`, 2000);
          this.refreshHUD();
        } else if (ev.lm) {
          const uci = ev.lm;
          const applied = this.applyMoveAnimated(
            { from: uci.slice(0, 2), to: uci.slice(2, 4), promotion: uci[4] },
            { isOpponent: true, silentBanner: false }
          );
          if (!applied && ev.fen) {
            this.chess = new Chess(ev.fen);
            this.scene.syncPosition(this.chess.board(), { cascade: false });
            this.refreshHUD();
          }
          if (typeof ev.wc === 'number' && typeof ev.bc === 'number') {
            this.match.clocks.w = ev.wc * 1000;
            this.match.clocks.b = ev.bc * 1000;
            this.match.clocks.initialMs = Math.max(this.match.clocks.initialMs || 180000, this.match.clocks.w, this.match.clocks.b);
            this.match.clocks.active = true;
            this.match.clocks.lastTick = performance.now();
          }
        }
        if (ev.status && ev.status.id >= 30) {
          this.ui.el.tvStatus.textContent = 'Match concluded — rotating feed...';
          setTimeout(() => {
            if (this.mode === 'tv') this.startLichessTV(this.tvChannel);
          }, 4200);
        }
      },
      () => {
        if (this.mode === 'tv') {
          setTimeout(() => {
            if (this.mode === 'tv') this.startLichessTV(this.tvChannel);
          }, 2500);
        }
      }
    );
  }

  handleTVFeedEvent(ev) {
    if (ev.t === 'featured' && ev.d) {
      const d = ev.d;
      const w = d.players?.[0];
      const b = d.players?.[1];
      this.match.white = { name: w?.user?.name || 'White', rating: String(w?.rating || '') };
      this.match.black = { name: b?.user?.name || 'Black', rating: String(b?.rating || '') };
      this.chess = new Chess(d.fen);
      this.initialFen = d.fen;
      this.moveHistory = [];
      this.evalHistory = [evaluatePosition(this.chess)];
      this.viewPly = 0;
      this.scene.syncPosition(this.chess.board(), { cascade: true });
      this.ui.el.tvStatus.textContent = `${this.match.white.name} vs ${this.match.black.name}`;
      this.refreshHUD();
    } else if (ev.t === 'fen' && ev.d) {
      const uci = ev.d.lm;
      if (uci) {
        const ok = this.applyMoveAnimated(
          { from: uci.slice(0, 2), to: uci.slice(2, 4), promotion: uci[4] },
          { isOpponent: true }
        );
        if (!ok && ev.d.fen) {
          this.chess = new Chess(ev.d.fen);
          this.scene.syncPosition(this.chess.board(), { cascade: false });
          this.refreshHUD();
        }
      }
      if (typeof ev.d.wc === 'number') {
        this.match.clocks.w = ev.d.wc * 1000;
        this.match.clocks.b = ev.d.bc * 1000;
        this.match.clocks.active = true;
        this.match.clocks.lastTick = performance.now();
      }
    }
  }

  // ==================== OFFICIAL LICHESS PUZZLES ====================

  pickNextLocalPuzzle() {
    if (this.localPuzzleOrder.length === 0) {
      this.localPuzzleOrder = TACTICAL_PUZZLES.map((_, i) => i);
      for (let i = this.localPuzzleOrder.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1));
        [this.localPuzzleOrder[i], this.localPuzzleOrder[j]] = [this.localPuzzleOrder[j], this.localPuzzleOrder[i]];
      }
    }
    const idx = this.localPuzzleOrder.pop();
    return TACTICAL_PUZZLES[idx];
  }

  loadLocalTacticalPuzzle(p) {
    this.initialFen = p.fen;
    this.chess = new Chess(p.fen);
    this.moveHistory = [];
    this.evalHistory = [evaluatePosition(this.chess)];
    this.viewPly = 0;
    this.scene.syncPosition(this.chess.board(), { cascade: false });

    const solverColor = this.chess.turn();
    this.match.myColor = solverColor;
    this.orientation = solverColor;
    this.scene.setOrientation(solverColor, false);

    this.match.white = { name: solverColor === 'w' ? 'You (Tactician)' : 'Defender', rating: String(p.rating) };
    this.match.black = { name: solverColor === 'b' ? 'You (Tactician)' : 'Defender', rating: String(p.rating) };
    this.match.clocks = { w: null, b: null, initialMs: 600000, incW: 0, incB: 0, active: false, lastTick: 0 };

    this.puzzleState = {
      id: p.id,
      rating: p.rating,
      solution: p.solution,
      step: 0,
      solved: false,
    };
    this.seenPuzzleIds.add(p.id);

    this.ui.el.puzzleMeta.textContent = `${p.title} • Elo ${p.rating}`;
    this.ui.el.puzzleThemes.innerHTML = (p.themes || [])
      .slice(0, 5)
      .map((t) => `<span class="theme-tag">${t}</span>`)
      .join('');
    this.ui.el.puzzlePrompt.textContent = `Find the winning strike for ${solverColor === 'w' ? 'White' : 'Black'}.`;
    this.refreshHUD();
  }

  async startPuzzleMode(next = false) {
    if (this.blunderRetry) this.exitBlunderRetry();
    this.mode = 'puzzle';
    this.ui.setModeUI('puzzle');
    this.resetBoardState(null, { cascade: false });
    this.match.source = 'puzzle';
    this.ui.el.puzzleMeta.textContent = 'Preparing tactical trial...';
    this.ui.el.puzzlePrompt.textContent = 'Loading puzzle...';

    try {
      let data = null;
      if (next) {
        const candidate = await this.lichess.fetchNextPuzzle();
        if (candidate?.puzzle?.id && !this.seenPuzzleIds.has(candidate.puzzle.id)) {
          data = candidate;
        }
      } else if (!this.seenPuzzleIds.has('__daily_done__')) {
        try {
          const daily = await this.lichess.fetchDailyPuzzle();
          if (daily?.puzzle?.id && !this.seenPuzzleIds.has(daily.puzzle.id)) {
            data = daily;
            this.seenPuzzleIds.add('__daily_done__');
          }
        } catch {
          data = null;
        }
      }

      // If unauthenticated, offline, or Lichess returned an already-seen puzzle -> serve fresh curated tactical puzzle!
      if (!data || !data.puzzle) {
        const localP = this.pickNextLocalPuzzle();
        this.loadLocalTacticalPuzzle(localP);
        return;
      }

      const { game, puzzle } = data;
      this.seenPuzzleIds.add(puzzle.id);

      const temp = new Chess();
      const tokens = (game.pgn || '').trim().split(/\s+/).filter(Boolean);
      const targetPly = puzzle.initialPly;
      const preMoves = [];
      for (let i = 0; i <= targetPly && i < tokens.length; i++) {
        const mv = temp.move(tokens[i]);
        if (mv) preMoves.push(mv);
      }

      const setupMove = preMoves.pop();
      const setupChess = new Chess();
      for (const m of preMoves) setupChess.move(m);

      this.initialFen = setupChess.fen();
      this.chess = new Chess(this.initialFen);
      this.moveHistory = [];
      this.evalHistory = [evaluatePosition(this.chess)];
      this.viewPly = 0;
      this.scene.syncPosition(this.chess.board(), { cascade: true });

      const solverColor = temp.turn();
      this.match.myColor = solverColor;
      this.orientation = solverColor;
      this.scene.setOrientation(solverColor, false);

      this.match.white = { name: game.players?.[0]?.name || 'White', rating: String(game.players?.[0]?.rating || '') };
      this.match.black = { name: game.players?.[1]?.name || 'Black', rating: String(game.players?.[1]?.rating || '') };
      this.match.clocks = { w: null, b: null, initialMs: 600000, incW: 0, incB: 0, active: false, lastTick: 0 };

      this.puzzleState = {
        id: puzzle.id,
        rating: puzzle.rating,
        solution: puzzle.solution,
        step: 0,
        solved: false,
      };

      this.ui.el.puzzleMeta.textContent = `Lichess #${puzzle.id} • Elo ${puzzle.rating}`;
      this.ui.el.puzzleThemes.innerHTML = (puzzle.themes || [])
        .slice(0, 5)
        .map((t) => `<span class="theme-tag">${t}</span>`)
        .join('');
      this.ui.el.puzzlePrompt.textContent = `Find the winning strike for ${solverColor === 'w' ? 'White' : 'Black'}.`;

      if (setupMove) {
        setTimeout(() => {
          this.applyMoveAnimated(
            { from: setupMove.from, to: setupMove.to, promotion: setupMove.promotion },
            { isOpponent: true, silentBanner: true }
          );
        }, 620);
      }
      this.refreshHUD();
    } catch {
      this.loadLocalTacticalPuzzle(this.pickNextLocalPuzzle());
    }
  }

  handlePuzzleUserMove(moveObj) {
    if (!this.puzzleState || this.puzzleState.solved) return;
    const expectedUci = this.puzzleState.solution[this.puzzleState.step];
    const playedUci = moveObj.from + moveObj.to + (moveObj.promotion || '');

    const testChess = new Chess(this.chess.fen());
    testChess.move({ from: moveObj.from, to: moveObj.to, promotion: moveObj.promotion });
    const isExact = playedUci === expectedUci || testChess.isCheckmate();

    if (!isExact) {
      this.sound.playIllegal();
      this.puzzleStreak = 0;
      this.ui.el.puzzleStreak.textContent = '0';
      this.ui.el.puzzlePrompt.textContent = `${moveObj.san} misses the tactical blow — look deeper.`;
      this.scene.triggerShake(0.18);
      return;
    }

    this.applyMoveAnimated({ from: moveObj.from, to: moveObj.to, promotion: moveObj.promotion });
    this.puzzleState.step++;

    if (this.puzzleState.step >= this.puzzleState.solution.length || this.chess.isCheckmate()) {
      this.puzzleState.solved = true;
      this.puzzleStreak++;
      this.ui.el.puzzleStreak.textContent = String(this.puzzleStreak);
      this.ui.el.puzzlePrompt.textContent = '✦ Decisive Victory! Trial Solved.';
      this.ui.showBanner('TRIAL SOLVED', `Elo ${this.puzzleState.rating} • Streak ${this.puzzleStreak}`, 2800);
      this.sound.playGameOver(true);
      this.scene.vfx.spawnVictoryFireworks();
      return;
    }

    this.ui.el.puzzlePrompt.textContent = 'Sharp! Press the advantage...';
    const replyUci = this.puzzleState.solution[this.puzzleState.step];
    this.puzzleState.step++;
    setTimeout(() => {
      if (this.mode !== 'puzzle') return;
      this.applyMoveAnimated(
        { from: replyUci.slice(0, 2), to: replyUci.slice(2, 4), promotion: replyUci[4] },
        { isOpponent: true, silentBanner: true }
      );
    }, 560);
  }

  // ==================== CINEMA IMMORTAL ARCHIVES ====================

  startCinemaMode(gameId = null) {
    if (this.blunderRetry) this.exitBlunderRetry();
    this.mode = 'cinema';
    this.ui.setModeUI('cinema');
    const game = CLASSIC_GAMES.find((g) => g.id === gameId) || CLASSIC_GAMES[0];
    this.ui.el.cinemaSelect.value = game.id;
    this.ui.el.cinemaDesc.textContent = `${game.white} vs ${game.black} (${game.result}) — ${game.description}`;
    this.loadPGNForCinema(game.pgn, game.white, game.black, game.title);
  }

  loadPGNForCinema(pgnText, whiteName = 'White', blackName = 'Black', title = '3D Cinema Replay') {
    const parser = new Chess();
    try {
      parser.loadPgn(pgnText);
    } catch (err) {
      this.ui.toast(`Invalid PGN: ${err.message}`);
      return;
    }

    const moves = parser.history({ verbose: true });
    this.resetBoardState(null, { cascade: true });
    this.match.source = 'cinema';
    this.match.white = { name: whiteName, rating: 'Legend' };
    this.match.black = { name: blackName, rating: 'Legend' };
    this.match.clocks = { w: null, b: null, initialMs: 600000, incW: 0, incB: 0, active: false, lastTick: 0 };

    this.cinemaState = {
      playing: false,
      timer: null,
      moves,
      index: 0,
      speed: parseFloat(document.getElementById('cinema-speed').value) || 1.1,
    };
    this.ui.showBanner(title.toUpperCase(), `${whiteName} vs ${blackName}`, 2200);
    this.refreshHUD();
    setTimeout(() => {
      if (this.mode === 'cinema') this.toggleCinemaPlayback(true);
    }, 650);
  }

  toggleCinemaPlayback(forcePlay = null) {
    const shouldPlay = forcePlay !== null ? forcePlay : !this.cinemaState.playing;
    if (!shouldPlay) {
      this.stopCinemaPlayback();
      return;
    }

    if (this.cinemaState.index >= this.cinemaState.moves.length) {
      this.resetBoardState(null, { cascade: false });
      this.cinemaState.index = 0;
    }

    this.cinemaState.playing = true;
    document.getElementById('btn-cinema-play').textContent = '⏸ Pause';

    const step = () => {
      if (!this.cinemaState.playing || this.mode !== 'cinema') return;
      if (this.cinemaState.index >= this.cinemaState.moves.length) {
        this.stopCinemaPlayback();
        return;
      }
      const mv = this.cinemaState.moves[this.cinemaState.index++];
      this.applyMoveAnimated({ from: mv.from, to: mv.to, promotion: mv.promotion });
      const intervalMs = Math.max(380, Math.round(1350 / this.cinemaState.speed));
      this.cinemaState.timer = setTimeout(step, intervalMs);
    };

    step();
  }

  stopCinemaPlayback() {
    this.cinemaState.playing = false;
    if (this.cinemaState.timer) {
      clearTimeout(this.cinemaState.timer);
      this.cinemaState.timer = null;
    }
    const btn = document.getElementById('btn-cinema-play');
    if (btn) btn.textContent = '▶ Auto-Play';
  }

  // ==================== SANDBOX & BRANCHING ====================

  startSandboxMode(fen = null, cascade = true, { keepBlunder = false } = {}) {
    if (!keepBlunder && this.blunderRetry) this.exitBlunderRetry();
    this.mode = 'sandbox';
    this.ui.setModeUI('sandbox');
    this.match.source = 'sandbox';
    this.match.white = { name: 'White (Free)', rating: 'Sandbox' };
    this.match.black = { name: 'Black (Free)', rating: 'Sandbox' };
    this.match.clocks = { w: null, b: null, initialMs: 600000, incW: 0, incB: 0, active: false, lastTick: 0 };
    this.resetBoardState(fen, { cascade });
  }

  branchFromCurrentPly() {
    const fen = this.getViewChess().fen();
    this.startSandboxMode(fen, false);
    this.ui.toast(`Branched into Sandbox from Ply ${this.viewPly}`);
  }

  // ==================== POST-GAME ACCURACY REPORT & BLUNDER TRAINER ====================

  computeGameAnalysis() {
    const winPct = (cp) => 50 + 50 * (2 / (1 + Math.exp(-0.00368208 * Math.max(-1500, Math.min(1500, cp)))) - 1);
    const stats = {
      w: { accSum: 0, count: 0, great: 0, good: 0, inacc: 0, mistake: 0, blunder: 0 },
      b: { accSum: 0, count: 0, great: 0, good: 0, inacc: 0, mistake: 0, blunder: 0 },
    };
    const blunders = [];
    const replay = this.initialFen ? new Chess(this.initialFen) : new Chess();

    for (let i = 0; i < this.moveHistory.length; i++) {
      const mv = this.moveHistory[i];
      const fenBefore = replay.fen();
      replay.move({ from: mv.from, to: mv.to, promotion: mv.promotion });

      const cpBefore = this.evalHistory[i] ?? 0;
      const cpAfter = this.evalHistory[i + 1] ?? cpBefore;
      const side = mv.color;
      const wBefore = side === 'w' ? winPct(cpBefore) : 100 - winPct(cpBefore);
      const wAfter = side === 'w' ? winPct(cpAfter) : 100 - winPct(cpAfter);
      const winDrop = Math.max(0, wBefore - wAfter);
      const cpDrop = side === 'w' ? (cpBefore - cpAfter) : (cpAfter - cpBefore);

      const moveAcc = Math.max(0, Math.min(100, 103.1668 * Math.exp(-0.04354 * winDrop) - 3.1669));
      const s = stats[side];
      s.accSum += moveAcc;
      s.count++;

      let kind = 'good';
      if (winDrop >= 18 || cpDrop >= 260) {
        s.blunder++;
        kind = 'blunder';
      } else if (winDrop >= 10 || cpDrop >= 145) {
        s.mistake++;
        kind = 'mistake';
      } else if (winDrop >= 5.5 || cpDrop >= 75) {
        s.inacc++;
        kind = 'inacc';
      } else if (wAfter - wBefore >= 6 && i >= 4) {
        s.great++;
        kind = 'great';
      } else {
        s.good++;
      }

      if (kind === 'blunder' || kind === 'mistake') {
        blunders.push({
          ply: i + 1,
          moveNo: Math.floor(i / 2) + 1,
          side,
          san: mv.san,
          from: mv.from,
          to: mv.to,
          kind,
          cpBefore,
          cpAfter,
          cpDrop: Math.round(cpDrop),
          fenBefore,
        });
      }
    }

    return {
      whiteAcc: stats.w.count ? Math.round((stats.w.accSum / stats.w.count) * 10) / 10 : 100,
      blackAcc: stats.b.count ? Math.round((stats.b.accSum / stats.b.count) * 10) / 10 : 100,
      stats,
      blunders,
    };
  }

  openGameSummary() {
    if (this.moveHistory.length === 0) {
      this.ui.toast('Play a few moves first to generate an Accuracy Report.');
      return;
    }
    const report = this.computeGameAnalysis();
    const { whiteAcc, blackAcc, stats, blunders } = report;

    document.getElementById('sum-white-name').textContent = this.match.white.name || 'White';
    document.getElementById('sum-black-name').textContent = this.match.black.name || 'Black';
    document.getElementById('sum-white-acc').textContent = `${whiteAcc.toFixed(1)}%`;
    document.getElementById('sum-black-acc').textContent = `${blackAcc.toFixed(1)}%`;
    document.getElementById('sum-white-bar').style.width = `${whiteAcc}%`;
    document.getElementById('sum-black-bar').style.width = `${blackAcc}%`;

    const rows = [
      ['Great / Sharp (!)', stats.w.great, stats.b.great, 'great'],
      ['Good Moves', stats.w.good, stats.b.good, ''],
      ['Inaccuracies (?!)', stats.w.inacc, stats.b.inacc, 'inacc'],
      ['Mistakes (?)', stats.w.mistake, stats.b.mistake, 'mistake'],
      ['Blunders (??)', stats.w.blunder, stats.b.blunder, 'blunder'],
    ];
    document.getElementById('sum-breakdown').innerHTML = rows
      .map(([lbl, wv, bv, cls]) => `<span class="sum-val-l">${wv}</span><span class="sum-lbl ${cls}">${lbl}</span><span class="sum-val-r">${bv}</span>`)
      .join('');

    const myColor = this.match.source === 'local-human' ? null : this.match.myColor;
    const myBlunders = myColor ? blunders.filter((b) => b.side === myColor) : blunders;
    const listEl = document.getElementById('sum-blunders-list');
    listEl.innerHTML = '';

    if (blunders.length === 0) {
      listEl.innerHTML = '<div class="muted-note">Clean game! No major mistakes or blunders detected.</div>';
    } else {
      for (const b of blunders.slice(0, 8)) {
        const row = document.createElement('div');
        row.className = 'ongoing-item';
        const tag = b.kind === 'blunder' ? '??' : '?';
        row.innerHTML = `<span>${b.moveNo}.${b.side === 'b' ? '..' : ''} <strong>${b.san}${tag}</strong> (${b.side === 'w' ? 'White' : 'Black'})</span><span style="color:var(--danger)">-${(b.cpDrop / 100).toFixed(1)}</span>`;
        row.addEventListener('click', () => {
          this.ui.hideModal('modal-summary');
          this.jumpToPly(b.ply);
        });
        listEl.appendChild(row);
      }
    }

    const retryBtn = document.getElementById('btn-retry-blunders');
    if (myBlunders.length > 0) {
      retryBtn.disabled = false;
      retryBtn.textContent = `Retry My Blunders (${myBlunders.length})`;
      retryBtn.onclick = () => {
        this.ui.hideModal('modal-summary');
        this.startBlunderRetry(myBlunders);
      };
    } else {
      retryBtn.disabled = true;
      retryBtn.textContent = 'No Blunders to Retry!';
      retryBtn.onclick = null;
    }

    this.ui.showModal('modal-summary');
  }

  startBlunderRetry(items) {
    if (!items || items.length === 0) return;
    this.blunderRetry = { active: true, items, index: 0, fixed: 0, checking: false };
    document.getElementById('gameover-bar').classList.add('hidden');
    this.loadBlunderDrillStep();
  }

  loadBlunderDrillStep() {
    if (!this.blunderRetry || !this.blunderRetry.active) return;
    const { items, index, fixed } = this.blunderRetry;
    if (index >= items.length) {
      this.exitBlunderRetry();
      this.ui.showBanner('DRILL COMPLETE', `Repaired ${fixed}/${items.length} Blunders!`, 2600);
      this.sound.playGameOver(true);
      this.scene.vfx.spawnVictoryFireworks();
      return;
    }
    const cur = items[index];
    this.mode = 'sandbox';
    this.ui.setModeUI('sandbox');
    this.match.source = 'sandbox';
    this.resetBoardState(cur.fenBefore, { cascade: false });
    this.orientation = cur.side;
    this.scene.setOrientation(cur.side, false);
    this.scene.setHintArrow(null, null);

    const bar = document.getElementById('blunder-bar');
    const prompt = document.getElementById('blunder-prompt');
    bar.classList.remove('hidden');
    prompt.textContent = `Blunder ${index + 1}/${items.length}: You played ${cur.san} — Find a stronger move!`;
    this.ui.toast(`Move ${cur.moveNo}: Avoid ${cur.san} and find a stronger strike!`);
  }

  async handleBlunderRetryMove(moveObj) {
    if (!this.blunderRetry || this.blunderRetry.checking) return;
    const cur = this.blunderRetry.items[this.blunderRetry.index];
    if (moveObj.from === cur.from && moveObj.to === cur.to) {
      this.sound.playIllegal();
      this.ui.toast(`That was your original ${cur.san} — try a better move!`);
      this.scene.triggerShake(0.15);
      return;
    }

    this.blunderRetry.checking = true;
    const prevFen = this.chess.fen();
    this.applyMoveAnimated({ from: moveObj.from, to: moveObj.to, promotion: moveObj.promotion });

    try {
      const reply = await findBestLocalMove(Chess, this.chess.fen(), 3, { timeBudgetMs: 360, useBook: false });
      const evalAfter = reply && typeof reply.evalCp === 'number' ? reply.evalCp : evaluatePosition(this.chess);
      const improved = cur.side === 'w'
        ? evalAfter >= cur.cpAfter + 90 || evalAfter >= cur.cpBefore - 85
        : evalAfter <= cur.cpAfter - 90 || evalAfter <= cur.cpBefore + 85;

      if (improved) {
        this.blunderRetry.fixed++;
        this.sound.playPromote(moveObj.to);
        this.ui.showBanner('BLUNDER FIXED!', `${moveObj.san} saves the position!`, 1400);
        this.blunderRetry.index++;
        setTimeout(() => {
          if (this.blunderRetry) {
            this.blunderRetry.checking = false;
            this.loadBlunderDrillStep();
          }
        }, 1100);
      } else {
        this.sound.playIllegal();
        this.ui.toast(`${moveObj.san} still loses advantage — try another move or tap Hint!`);
        setTimeout(() => {
          if (!this.blunderRetry) return;
          this.chess = new Chess(prevFen);
          this.moveHistory = [];
          this.viewPly = 0;
          this.scene.syncPosition(this.chess.board(), { cascade: false });
          this.refreshHUD();
          this.blunderRetry.checking = false;
        }, 700);
      }
    } catch {
      this.blunderRetry.checking = false;
    }
  }

  exitBlunderRetry() {
    this.blunderRetry = null;
    document.getElementById('blunder-bar').classList.add('hidden');
  }

  // ==================== COMMAND PALETTE ====================

  openCommandPalette() {
    const cmds = [
      { label: 'New Match / Open Lichess Lobby', category: 'Arena', run: () => this.ui.showModal('modal-lobby') },
      { label: 'Watch Lichess TV (Top Rated)', category: 'Lichess', run: () => this.startLichessTV('top') },
      { label: 'Watch Lichess TV (Bullet)', category: 'Lichess', run: () => this.startLichessTV('bullet') },
      { label: 'Watch Lichess TV (Blitz)', category: 'Lichess', run: () => this.startLichessTV('blitz') },
      { label: 'Solve Official Lichess Daily Puzzle', category: 'Lichess', run: () => this.startPuzzleMode(false) },
      { label: 'Connect / Manage Lichess Account', category: 'Lichess', run: () => this.ui.showModal('modal-auth') },
      { label: 'Post-Game Accuracy Report & Blunder Trainer', category: 'Analysis', run: () => this.openGameSummary() },
      { label: 'Open Pro Multi-PV Engine Lines [E]', category: 'Pro', run: () => this.openEngineTab() },
      { label: 'Toggle Tactical X-Ray Sightlines (Pins / Forks) [G]', category: 'Pro', run: () => this.toggleXRay() },
      { label: 'Coordinate Vision Blitz (30s Speed Trainer) [N]', category: 'Pro', run: () => this.startVisionMode() },
      { label: 'Lichess Locked Flat Mode (Board Never Moves)', category: 'View', run: () => this.setVisualEngineMode('lichess') },
      { label: 'Lock / Unlock Board Camera [L]', category: 'View', run: () => this.toggleCameraLock() },
      { label: 'Songs of Conquest — Toggle HD-2D Pixel Mode [X]', category: 'HD-2D', run: () => this.togglePixelConquestMode() },
      { label: 'Toggle Raw HD-2D Pixel Shader (Keep Current Theme)', category: 'HD-2D', run: () => this.toggleSetting('pixelMode', 'HD-2D Pixel Shader') },
      { label: 'Pixel Scale: Fine 2px (High Detail)', category: 'HD-2D', run: () => { this.settings.pixelMode = true; this.settings.pixelScale = 2; this.saveSettings(); this.applyAllSettings(); this.ui.toast('Pixel Scale: Fine 2px'); } },
      { label: 'Pixel Scale: Classic Conquest 3px', category: 'HD-2D', run: () => { this.settings.pixelMode = true; this.settings.pixelScale = 3; this.saveSettings(); this.applyAllSettings(); this.ui.toast('Pixel Scale: Conquest 3px'); } },
      { label: 'Pixel Scale: Tactical Retro 4px', category: 'HD-2D', run: () => { this.settings.pixelMode = true; this.settings.pixelScale = 4; this.saveSettings(); this.applyAllSettings(); this.ui.toast('Pixel Scale: Retro 4px'); } },
      { label: 'Move Animation: Chivalry March (Walk & Gallop)', category: 'Anim', run: () => this.setMoveStyle('march') },
      { label: 'Move Animation: Square-by-Square (1 Square at a Time)', category: 'Anim', run: () => this.setMoveStyle('step') },
      { label: 'Move Animation: Heroic Vault (High Parabolic Leap)', category: 'Anim', run: () => this.setMoveStyle('heroic') },
      { label: 'Move Animation: Royal Glide (Smooth Tabletop Slide)', category: 'Anim', run: () => this.setMoveStyle('glide') },
      { label: 'Move Animation: Arcane Blink (Portal Teleport)', category: 'Anim', run: () => this.setMoveStyle('blink') },
      { label: 'Flip Board Perspective [F]', category: 'Board', run: () => this.flipBoard() },
      { label: 'Show Best-Move 3D Arrow Hint [H]', category: 'Analysis', run: () => this.showBestMoveHint() },
      { label: 'Toggle Territory Control Heatmap [V]', category: 'QOL', run: () => this.toggleHeatmap() },
      { label: 'Toggle Blindfold Memory Training [B]', category: 'QOL', run: () => this.toggleBlindfold() },
      { label: 'Toggle 3D Hanging-Piece Threat Radar', category: 'QOL', run: () => this.toggleSetting('showThreatRadar', 'Threat Radar') },
      { label: 'Toggle Live FPS Telemetry', category: 'Perf', run: () => this.toggleSetting('showFps', 'FPS Telemetry') },
      { label: 'Toggle Zen Pure-3D Mode [Z]', category: 'View', run: () => this.toggleZen() },
      { label: 'Toggle Fullscreen [F11]', category: 'View', run: () => this.toggleFullscreen() },
      { label: 'Toggle Notation & Opening Ledger [Tab]', category: 'View', run: () => this.toggleLedger() },
      { label: 'Toggle Audio Mute [M]', category: 'Audio', run: () => this.toggleMute() },
      { label: 'Open Atelier Settings', category: 'Settings', run: () => this.ui.showModal('modal-settings') },
      { label: 'Copy Current FEN to Clipboard', category: 'Export', run: () => { navigator.clipboard?.writeText(this.getViewChess().fen()); this.ui.toast('FEN copied'); } },
      { label: 'Copy Game PGN to Clipboard', category: 'Export', run: () => { navigator.clipboard?.writeText(this.buildFormattedPGN()); this.ui.toast('PGN copied'); } },
      ...THEME_ORDER.map((id) => ({
        label: `Realm Theme: ${THEMES[id].name}`,
        category: 'Theme',
        run: () => { this.selectTheme(id); this.ui.toast(`Realm: ${THEMES[id].name}`); },
      })),
      ...CAMERA_ORDER.map((id) => ({
        label: `Camera Angle: ${CAMERA_PRESETS[id].name}`,
        category: 'Camera',
        run: () => {
          this.settings.cameraPreset = id;
          this.settings.lichessMode = id === 'lichess';
          if (id === 'lichess' && !this.settings.pixelMode) this.settings.pixelMode = true;
          this.saveSettings();
          this.scene.setCameraPreset(id, false);
          this.applyAllSettings({ skipTheme: true });
          this.ui.toast(`Camera: ${CAMERA_PRESETS[id].name}`);
        },
      })),
      ...CLASSIC_GAMES.map((g) => ({
        label: `Cinema Replay: ${g.title}`,
        category: 'Cinema',
        run: () => this.startCinemaMode(g.id),
      })),
    ];
    this.ui.openCommandPalette(cmds);
  }

  toggleSetting(key, label) {
    this.settings[key] = !this.settings[key];
    this.saveSettings();
    this.applyAllSettings();
    this.refreshHUD();
    this.ui.toast(`${label}: ${this.settings[key] ? 'ON' : 'OFF'}`);
  }

  toggleHeatmap() {
    this.toggleSetting('showHeatmap', 'Territory Control Heatmap');
  }

  toggleXRay() {
    this.toggleSetting('showXRay', 'Tactical X-Ray Sightlines');
  }

  openEngineTab() {
    this.toggleLedger(true);
    const engTab = document.querySelector('.right-tab[data-tab="engine"]');
    if (engTab) engTab.click();
    this.scheduleMultiPVAnalysis(this.getViewChess().fen(), 640);
  }

  toggleBlindfold() {
    this.toggleSetting('blindfoldMode', 'Blindfold Training');
  }

  toggleLedger(force = null) {
    const currentlyClosed = document.body.classList.contains('ledger-closed');
    const shouldClose = force !== null ? !force : !currentlyClosed;
    document.body.classList.toggle('ledger-closed', shouldClose);
    if (shouldClose) {
      this.scene.setCandidateArrows([]);
    } else if (this.isEngineTabOpen()) {
      this.scheduleMultiPVAnalysis(this.getViewChess().fen(), 580);
    }
  }

  // ==================== CLOCKS & HINT ====================

  tickClocks() {
    if (!this.match.clocks.active || this.match.gameOver) return;
    const now = performance.now();
    const dt = now - (this.match.clocks.lastTick || now);
    this.match.clocks.lastTick = now;

    const turn = this.chess.turn();
    if (turn === 'w' && this.match.clocks.w != null) {
      this.match.clocks.w = Math.max(0, this.match.clocks.w - dt);
      if (this.match.clocks.w < 15000 && this.match.clocks.w > 0 && !this.lowTimeWarned.w) {
        this.lowTimeWarned.w = true;
        this.sound.playLowTime();
      }
      if (this.match.clocks.w === 0 && this.match.source.startsWith('local')) {
        this.match.gameOver = true;
        this.match.clocks.active = false;
        this.ui.showBanner('FLAG FALLEN', 'BLACK WINS ON TIME', 3200);
        this.sound.playGameOver(this.match.myColor === 'b');
        this.refreshHUD();
      }
    } else if (turn === 'b' && this.match.clocks.b != null) {
      this.match.clocks.b = Math.max(0, this.match.clocks.b - dt);
      if (this.match.clocks.b < 15000 && this.match.clocks.b > 0 && !this.lowTimeWarned.b) {
        this.lowTimeWarned.b = true;
        this.sound.playLowTime();
      }
      if (this.match.clocks.b === 0 && this.match.source.startsWith('local')) {
        this.match.gameOver = true;
        this.match.clocks.active = false;
        this.ui.showBanner('FLAG FALLEN', 'WHITE WINS ON TIME', 3200);
        this.sound.playGameOver(this.match.myColor === 'w');
        this.refreshHUD();
      }
    }

    const topIsBlack = this.orientation === 'w';
    const topMs = topIsBlack ? this.match.clocks.b : this.match.clocks.w;
    const botMs = topIsBlack ? this.match.clocks.w : this.match.clocks.b;
    const maxMs = this.match.clocks.initialMs || 600000;

    // Zero-reflow GPU compositor updates: skip DOM writes when displayed string/ratio hasn't changed!
    const topStr = formatClock(topMs);
    const botStr = formatClock(botMs);
    if (topStr !== this._lastClockTopStr) {
      this._lastClockTopStr = topStr;
      this.ui.el.clockTop.textContent = topStr;
    }
    if (botStr !== this._lastClockBotStr) {
      this._lastClockBotStr = botStr;
      this.ui.el.clockBottom.textContent = botStr;
    }
    const topScale = topMs == null ? 1 : Math.max(0, Math.min(1, topMs / maxMs));
    const botScale = botMs == null ? 1 : Math.max(0, Math.min(1, botMs / maxMs));
    const topQ = Math.round(topScale * 500);
    const botQ = Math.round(botScale * 500);
    if (topQ !== this._lastClockTopQ) {
      this._lastClockTopQ = topQ;
      this.ui.el.clockBarTop.style.transform = `scaleX(${(topQ / 500).toFixed(4)})`;
    }
    if (botQ !== this._lastClockBotQ) {
      this._lastClockBotQ = botQ;
      this.ui.el.clockBarBottom.style.transform = `scaleX(${(botQ / 500).toFixed(4)})`;
    }
  }

  async showBestMoveHint() {
    if (this.match.source === 'lichess' && !this.match.gameOver) {
      this.ui.toast('Tactical hints are disabled during live Lichess matches (Fair Play).');
      return;
    }
    if (this.mode === 'puzzle' && this.puzzleState && !this.puzzleState.solved) {
      const uci = this.puzzleState.solution[this.puzzleState.step];
      if (uci) {
        this.scene.setHintArrow(uci.slice(0, 2), uci.slice(2, 4), 0xffe066);
        this.sound.playSelect();
        return;
      }
    }
    if (this.lastCloudBestUci) {
      this.scene.setHintArrow(this.lastCloudBestUci.slice(0, 2), this.lastCloudBestUci.slice(2, 4), 0x48e5c2);
      this.sound.playSelect();
      return;
    }
    const res = await findBestLocalMove(Chess, this.getViewChess().fen(), 3, {
      timeBudgetMs: 480,
      useBook: true,
    });
    if (res && res.move) {
      this.scene.setHintArrow(res.move.from, res.move.to, 0x48e5c2);
      this.sound.playSelect();
      if (res.depth) {
        this.ui.toast(`Hint: ${res.move.san} (Depth ${res.depth}${res.book ? ' • Book' : ''})`);
      }
    }
  }

  // ==================== UI & KEYBOARD WIRING ====================

  bindUIEvents() {
    // Minimal Mode Dropdown Menu Toggle
    const modeBtn = document.getElementById('btn-mode-menu');
    const modeWrap = modeBtn ? modeBtn.closest('.mode-dropdown-wrap') : null;
    if (modeBtn && modeWrap) {
      modeBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        modeWrap.classList.toggle('open');
      });
      document.addEventListener('click', (e) => {
        if (!modeWrap.contains(e.target)) modeWrap.classList.remove('open');
      });
    }

    this.ui.el.modeTabs.forEach((btn) => {
      btn.addEventListener('click', () => {
        const m = btn.dataset.mode;
        if (modeWrap) modeWrap.classList.remove('open');
        const lbl = document.getElementById('lbl-mode-active');
        if (lbl) lbl.textContent = btn.textContent;
        if (m === 'play') {
          this.stopVisionBlitz();
          this.mode = 'play';
          this.ui.setModeUI('play');
          this.ui.showModal('modal-lobby');
        } else if (m === 'tv') {
          this.startLichessTV(this.tvChannel);
        } else if (m === 'puzzle') {
          this.startPuzzleMode(false);
        } else if (m === 'vision') {
          this.startVisionMode();
        } else if (m === 'cinema') {
          this.startCinemaMode(this.ui.el.cinemaSelect.value);
        } else if (m === 'sandbox') {
          this.startSandboxMode(this.chess.fen(), false);
        }
      });
    });

    // Clickable Eval Sparkline time-travel
    this.ui.el.sparkSvg.addEventListener('click', (e) => {
      if (this.evalHistory.length <= 1) return;
      const rect = this.ui.el.sparkSvg.getBoundingClientRect();
      const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
      const targetPly = Math.round(ratio * (this.evalHistory.length - 1));
      this.jumpToPly(targetPly);
    });

    document.getElementById('btn-branch-here').addEventListener('click', () => this.branchFromCurrentPly());
    document.getElementById('btn-cmd-palette').addEventListener('click', () => this.openCommandPalette());
    document.getElementById('btn-toggle-ledger').addEventListener('click', () => this.toggleLedger());
    document.getElementById('btn-close-ledger').addEventListener('click', () => this.toggleLedger(false));

    // 3-Way Visual Engine Switcher: 3D | HD-2D | Flat 2D
    document.querySelectorAll('#engine-switch .eng-btn').forEach((btn) => {
      btn.addEventListener('click', () => this.setVisualEngineMode(btn.dataset.engine));
    });

    // Collapsible Match Card + Live Opening Book Pill + Clickable FPS Toggle
    document.getElementById('btn-collapse-hud').addEventListener('click', () => {
      document.getElementById('left-panel').classList.toggle('collapsed');
      this.haptic(6);
    });
    document.getElementById('hud-opening-pill').addEventListener('click', () => {
      this.toggleLedger(true);
      const bookTab = document.querySelector('.right-tab[data-tab="book"]');
      if (bookTab) bookTab.click();
    });
    document.getElementById('fps-pill').addEventListener('click', () => {
      this.settings.showFps = !this.settings.showFps;
      this.saveSettings();
      this.applyAllSettings({ skipTheme: true });
    });

    // Bottom Dock 2.0 QOL Controls: Quick Undo, Recenter Camera, More Tools Shelf, Quick Threat Radar
    document.getElementById('btn-undo-dock').addEventListener('click', () => {
      document.getElementById('btn-takeback').click();
    });
    document.getElementById('btn-lock-cam').addEventListener('click', () => this.toggleCameraLock());
    document.getElementById('btn-recenter').addEventListener('click', () => {
      this.scene.recenterCamera();
      this.haptic(8);
      this.ui.toast('Camera centered');
    });
    document.getElementById('btn-more-tools').addEventListener('click', () => {
      const dock = document.getElementById('bottom-dock');
      const open = dock.classList.toggle('tools-open');
      document.getElementById('btn-more-tools').classList.toggle('active', open);
    });
    document.getElementById('btn-threat-quick').addEventListener('click', () => {
      this.settings.showThreatRadar = !this.settings.showThreatRadar;
      this.saveSettings();
      this.applyAllSettings({ skipTheme: true });
      this.refreshHUD();
      this.ui.toast(`Threat Radar ${this.settings.showThreatRadar ? 'ON' : 'OFF'}`);
    });
    document.getElementById('btn-xray-quick').addEventListener('click', () => this.toggleXRay());
    document.getElementById('btn-engine-xray').addEventListener('click', () => this.toggleXRay());
    document.getElementById('btn-engine-recalc').addEventListener('click', () => {
      this.scheduleMultiPVAnalysis(this.getViewChess().fen(), 1450);
    });
    document.getElementById('btn-toggle-pv-arrows').addEventListener('click', (e) => {
      this.showCandidateArrows = !this.showCandidateArrows;
      e.currentTarget.classList.toggle('active', this.showCandidateArrows);
      this.scene.setCandidateArrows(this.showCandidateArrows && this.isEngineTabOpen() ? this.engineLines : []);
    });
    document.getElementById('eval-bar-wrap').addEventListener('click', () => this.openEngineTab());
    document.getElementById('btn-vision-start').addEventListener('click', () => this.beginVisionBlitz());

    // Trigger Multi-PV immediately when clicking the Engine Ledger tab
    document.querySelectorAll('.right-tab').forEach((tab) => {
      tab.addEventListener('click', () => {
        if (tab.dataset.tab === 'engine') {
          this.scheduleMultiPVAnalysis(this.getViewChess().fen(), 620);
        } else {
          this.scene.setCandidateArrows([]);
        }
      });
    });

    // Floating Game-Over Action Bar (Accuracy Report / Instant Rematch / Review / New Match)
    document.getElementById('btn-game-summary').addEventListener('click', () => this.openGameSummary());
    document.getElementById('btn-ledger-summary').addEventListener('click', () => this.openGameSummary());
    document.getElementById('btn-blunder-hint').addEventListener('click', () => this.showBestMoveHint());
    document.getElementById('btn-blunder-skip').addEventListener('click', () => {
      if (this.blunderRetry) {
        this.blunderRetry.index++;
        this.blunderRetry.checking = false;
        this.loadBlunderDrillStep();
      }
    });
    document.getElementById('btn-blunder-exit').addEventListener('click', () => {
      this.exitBlunderRetry();
      this.ui.toast('Exited Blunder Trainer');
    });
    document.getElementById('btn-rematch').addEventListener('click', () => {
      const opp = this.match.source === 'local-human' ? 'human' : `ai-${this.match.aiLevel || 2}`;
      const nextColor = this.match.myColor === 'w' ? 'b' : 'w';
      const isUntimed = this.match.clocks.w == null && this.match.clocks.b == null;
      const mins = isUntimed ? 0 : Math.round((this.match.clocks.initialMs || 600000) / 60000);
      const inc = isUntimed ? 0 : Math.round((this.match.clocks.incW || 0) / 1000);
      this.startLocalGame({ opponent: opp, color: nextColor, clockStr: `${mins}+${inc}`, cascade: true });
      this.ui.toast('Rematch — Sides Swapped!');
    });
    document.getElementById('btn-review-game').addEventListener('click', () => {
      this.toggleLedger(true);
      const movesTab = document.querySelector('.right-tab[data-tab="moves"]');
      if (movesTab) movesTab.click();
      this.jumpToPly(0);
    });
    document.getElementById('btn-gameover-new').addEventListener('click', () => this.ui.showModal('modal-lobby'));

    // 3-Tab Settings Modal Switcher + Live Sound Preview
    document.querySelectorAll('.settings-tab').forEach((tab) => {
      tab.addEventListener('click', () => {
        const target = tab.dataset.stab;
        document.querySelectorAll('.settings-tab').forEach((b) => b.classList.toggle('active', b === tab));
        document.querySelectorAll('.settings-pane').forEach((p) => p.classList.toggle('active', p.id === `stab-${target}`));
      });
    });
    document.getElementById('btn-test-sound').addEventListener('click', () => {
      this.sound.playCapture('e4');
      this.haptic([18, 22, 28]);
    });

    document.getElementById('btn-theme-cycle').addEventListener('click', () => this.cycleTheme());
    document.getElementById('btn-cam-cycle').addEventListener('click', () => this.cycleCamera());
    document.getElementById('btn-flip').addEventListener('click', () => this.flipBoard());
    document.getElementById('btn-heatmap').addEventListener('click', () => this.toggleHeatmap());
    document.getElementById('btn-hint').addEventListener('click', () => this.showBestMoveHint());
    document.getElementById('btn-mute').addEventListener('click', () => this.toggleMute());
    document.getElementById('btn-zen').addEventListener('click', () => this.toggleZen());
    document.getElementById('btn-exit-zen').addEventListener('click', () => this.toggleZen(false));
    document.getElementById('btn-settings').addEventListener('click', () => {
      this.updateGpuProfileReadout();
      this.ui.showModal('modal-settings');
    });
    document.getElementById('btn-shortcuts').addEventListener('click', () => this.ui.showModal('modal-shortcuts'));
    document.getElementById('btn-lichess-auth').addEventListener('click', () => this.ui.showModal('modal-auth'));

    document.getElementById('btn-new-game').addEventListener('click', () => this.ui.showModal('modal-lobby'));
    document.getElementById('btn-takeback').addEventListener('click', async () => {
      if (this.match.source === 'lichess' && this.match.lichessGameId) {
        await this.lichess.handleTakeback(this.match.lichessGameId, true);
        this.ui.toast('Takeback requested on Lichess.');
      } else if (this.moveHistory.length > 0) {
        const steps = this.match.source === 'local-ai' && this.moveHistory.length >= 2 ? 2 : 1;
        for (let i = 0; i < steps; i++) {
          this.chess.undo();
          this.moveHistory.pop();
          this.moveTimes.pop();
          this.evalHistory.pop();
        }
        this.viewPly = this.moveHistory.length;
        this.match.gameOver = false;
        this.selectedSquare = null;
        this.scene.setSelectedSquare(null);
        this.scene.setHintArrow(null, null);
        this.scene.syncPosition(this.chess.board(), { cascade: false });
        const last = this.moveHistory[this.moveHistory.length - 1];
        this.scene.setLastMove(last?.from, last?.to);
        this.scene.setCheckSquare(this.chess.inCheck() ? findKingSquare(this.chess, this.chess.turn()) : null);
        this.saveLocalSession();
        this.refreshHUD();
      }
    });

    document.getElementById('btn-draw').addEventListener('click', async () => {
      if (this.match.source === 'lichess' && this.match.lichessGameId) {
        await this.lichess.handleDraw(this.match.lichessGameId, true);
        this.ui.toast('Draw offer sent.');
      } else {
        this.match.gameOver = true;
        this.match.clocks.active = false;
        this.ui.showBanner('DRAW AGREED', 'Match Concluded', 2400);
        this.refreshHUD();
      }
    });

    document.getElementById('btn-resign').addEventListener('click', async () => {
      if (this.match.source === 'lichess' && this.match.lichessGameId) {
        if (this.moveHistory.length < 2) {
          await this.lichess.abortGame(this.match.lichessGameId);
          this.ui.toast('Game aborted.');
        } else {
          await this.lichess.resignGame(this.match.lichessGameId);
          this.ui.toast('You resigned.');
        }
      } else {
        this.match.gameOver = true;
        this.match.clocks.active = false;
        this.ui.showBanner('RESIGNATION', 'Match Ended', 2400);
        this.sound.playGameOver(false);
        this.refreshHUD();
      }
    });

    document.getElementById('btn-confirm-yes').addEventListener('click', () => {
      if (this.pendingConfirmMove) this.commitUserMove(this.pendingConfirmMove);
    });
    document.getElementById('btn-confirm-no').addEventListener('click', () => {
      this.pendingConfirmMove = null;
      this.ui.el.confirmBar.classList.add('hidden');
      this.scene.setHintArrow(null, null);
    });
    document.getElementById('btn-clear-premove').addEventListener('click', () => this.clearPremoves());

    document.querySelectorAll('#tv-channel-chips .seg-btn').forEach((chip) => {
      chip.addEventListener('click', () => this.startLichessTV(chip.dataset.channel));
    });

    document.getElementById('btn-puzzle-hint').addEventListener('click', () => this.showBestMoveHint());
    document.getElementById('btn-puzzle-solution').addEventListener('click', () => {
      if (!this.puzzleState) return;
      const playRest = () => {
        if (this.mode !== 'puzzle' || this.puzzleState.step >= this.puzzleState.solution.length) return;
        const uci = this.puzzleState.solution[this.puzzleState.step++];
        this.applyMoveAnimated({ from: uci.slice(0, 2), to: uci.slice(2, 4), promotion: uci[4] });
        setTimeout(playRest, 650);
      };
      this.puzzleState.solved = true;
      playRest();
    });
    document.getElementById('btn-puzzle-next').addEventListener('click', () => this.startPuzzleMode(true));

    this.ui.el.cinemaSelect.addEventListener('change', (e) => this.startCinemaMode(e.target.value));
    document.getElementById('btn-cinema-play').addEventListener('click', () => this.toggleCinemaPlayback());
    document.getElementById('cinema-speed').addEventListener('input', (e) => {
      this.cinemaState.speed = parseFloat(e.target.value);
    });

    document.getElementById('btn-sandbox-reset').addEventListener('click', () => this.startSandboxMode(null, true));
    document.getElementById('btn-sandbox-ai-move').addEventListener('click', () => this.triggerLocalAIMove());

    document.querySelectorAll('.mini-btn').forEach((btn) => {
      btn.addEventListener('click', () => {
        this.explorerDb = btn.dataset.db;
        document.querySelectorAll('.mini-btn').forEach((b) => b.classList.toggle('active', b === btn));
        this.scheduleCloudEvalAndExplorer(this.getViewChess().fen());
      });
    });

    document.getElementById('nav-first').addEventListener('click', () => this.jumpToPly(0));
    document.getElementById('nav-prev').addEventListener('click', () => this.jumpToPly(this.viewPly - 1));
    document.getElementById('nav-next').addEventListener('click', () => this.jumpToPly(this.viewPly + 1));
    document.getElementById('nav-last').addEventListener('click', () => this.jumpToPly(this.moveHistory.length));

    document.getElementById('san-form').addEventListener('submit', (e) => {
      e.preventDefault();
      const input = document.getElementById('san-input');
      const raw = input.value.trim();
      if (!raw) return;
      if (!this.isPlayersTurn()) {
        this.ui.toast('Wait for your turn to enter a SAN strike.');
        return;
      }
      const probe = new Chess(this.chess.fen());
      let parsed = null;
      try {
        parsed = probe.move(raw);
      } catch {
        parsed = null;
      }
      if (!parsed) {
        this.sound.playIllegal();
        this.ui.toast(`Illegal SAN move: ${raw}`);
        return;
      }
      input.value = '';
      this.attemptUserMove(parsed.from, parsed.to, parsed.promotion || null);
    });

    document.getElementById('chat-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      const input = document.getElementById('chat-input');
      const text = input.value.trim();
      if (!text) return;
      if (this.match.source !== 'lichess' || !this.match.lichessGameId) {
        this.ui.toast('Comms active during live Lichess games.');
        return;
      }
      input.value = '';
      await this.lichess.sendChat(this.match.lichessGameId, text, 'player');
    });

    document.getElementById('btn-copy-fen').addEventListener('click', () => {
      navigator.clipboard?.writeText(this.ui.el.fenBox.value);
      this.ui.toast('FEN copied to clipboard');
    });
    document.getElementById('btn-load-fen').addEventListener('click', () => {
      const fen = this.ui.el.fenBox.value.trim();
      try {
        new Chess(fen);
        this.startSandboxMode(fen, true);
        this.ui.toast('Custom FEN deployed');
      } catch {
        this.ui.toast('Invalid FEN string.');
      }
    });
    document.getElementById('btn-copy-pgn').addEventListener('click', () => {
      navigator.clipboard?.writeText(this.ui.el.pgnBox.value);
      this.ui.toast('PGN copied to clipboard');
    });
    document.getElementById('btn-load-pgn').addEventListener('click', () => {
      const pgn = this.ui.el.pgnBox.value.trim();
      if (!pgn) return;
      this.mode = 'cinema';
      this.ui.setModeUI('cinema');
      this.loadPGNForCinema(pgn, 'White', 'Black', 'Custom PGN Archive');
    });
    document.getElementById('btn-open-lichess').addEventListener('click', () => {
      const fen = encodeURIComponent(this.getViewChess().fen()).replace(/%20/g, '_');
      const url = `https://lichess.org/analysis/${fen}`;
      if (window.ChivalryChessNative && typeof window.ChivalryChessNative.openExternalUrl === 'function') {
        window.ChivalryChessNative.openExternalUrl(url);
      } else {
        window.open(url, '_blank', 'noopener');
      }
    });

    // Lobby buttons
    document.getElementById('btn-start-local').addEventListener('click', () => {
      this.ui.hideModal('modal-lobby');
      this.startLocalGame({
        opponent: document.getElementById('local-opponent').value,
        color: document.getElementById('local-color').value,
        clockStr: document.getElementById('local-clock').value,
        cascade: true,
      });
    });

    document.getElementById('btn-li-ai').addEventListener('click', async () => {
      if (!this.lichess.isAuthenticated) {
        this.ui.showModal('modal-auth');
        return;
      }
      try {
        const level = parseInt(document.getElementById('li-ai-level').value, 10);
        const color = document.getElementById('li-ai-color').value;
        const res = await this.lichess.challengeAI({ level, color, clockLimit: 600, clockIncrement: 5 });
        this.ui.hideModal('modal-lobby');
        this.joinLichessGame(res.fullId || res.id);
      } catch (err) {
        this.ui.toast(`Lichess AI error: ${err.message}`);
      }
    });

    document.getElementById('btn-li-challenge').addEventListener('click', async () => {
      if (!this.lichess.isAuthenticated) {
        this.ui.showModal('modal-auth');
        return;
      }
      const target = document.getElementById('li-user-target').value.trim();
      if (!target) {
        this.ui.toast('Enter a Lichess username or bot (e.g. maia5).');
        return;
      }
      const [limit, inc] = document.getElementById('li-user-clock').value.split('+').map(Number);
      try {
        await this.lichess.challengeUser(target, { clockLimit: limit, clockIncrement: inc });
        this.ui.toast(`Challenge sent to ${target}`);
      } catch (err) {
        this.ui.toast(`Challenge failed: ${err.message}`);
      }
    });

    document.querySelectorAll('.seek-btn').forEach((btn) => {
      btn.addEventListener('click', () => {
        if (!this.lichess.isAuthenticated) {
          this.ui.showModal('modal-auth');
          return;
        }
        const time = parseInt(btn.dataset.time, 10);
        const increment = parseInt(btn.dataset.inc, 10);
        const statusEl = document.getElementById('seek-status');
        statusEl.classList.remove('hidden');
        statusEl.textContent = `Seeking ${time}+${increment} match on Lichess...`;
        this.lichess.createBoardSeek({ time, increment, rated: false }, (err) => {
          statusEl.classList.add('hidden');
          if (err) this.ui.toast(`Seek notice: ${err.message}`);
        });
      });
    });

    // Auth Modal
    document.getElementById('btn-oauth-pkce').addEventListener('click', () => this.lichess.startOAuthLogin());
    document.getElementById('btn-pat-save').addEventListener('click', async () => {
      const token = document.getElementById('pat-input').value.trim();
      if (!token) return;
      this.lichess.setToken(token);
      try {
        const acct = await this.lichess.fetchAccount();
        this.onLichessConnected(acct);
        document.getElementById('pat-input').value = '';
        this.ui.hideModal('modal-auth');
        this.ui.toast(`Connected to Lichess as ${acct.username}`);
      } catch (err) {
        this.ui.toast(`Token rejected: ${err.message}`);
      }
    });
    document.getElementById('btn-refresh-ongoing').addEventListener('click', async () => {
      const games = await this.lichess.getOngoingGames();
      this.ui.renderOngoingGames(games, (id) => {
        this.ui.hideModal('modal-auth');
        this.ui.hideModal('modal-lobby');
        this.joinLichessGame(id);
      });
      this.ui.toast(`Found ${games.length} active Lichess match(es)`);
    });
    document.getElementById('btn-logout').addEventListener('click', () => {
      this.lichess.logout();
      this.ui.updateAuthUI(null);
      this.ui.hideModal('modal-auth');
      this.ui.toast('Disconnected from Lichess');
    });

    // Promotion modal
    document.querySelectorAll('.promo-btn').forEach((btn) => {
      btn.addEventListener('click', () => {
        this.ui.hideModal('modal-promo');
        if (this.pendingPromoResolve) {
          const fn = this.pendingPromoResolve;
          this.pendingPromoResolve = null;
          fn(btn.dataset.piece);
        }
      });
    });

    // Settings bindings
    const bindSetting = (id, key, transform = (v) => v) => {
      document.getElementById(id).addEventListener('change', (e) => {
        const val = e.target.type === 'checkbox' ? e.target.checked : transform(e.target.value);
        this.settings[key] = val;
        this.saveSettings();
        this.applyAllSettings();
        this.refreshHUD();
      });
    };

    bindSetting('set-anim-speed', 'animSpeed');
    bindSetting('set-move-style', 'moveStyle');
    bindSetting('set-quality', 'quality');
    bindSetting('set-fps-target', 'fpsTarget');
    bindSetting('set-sound-pack', 'soundPack');
    bindSetting('qol-autoqueen', 'autoQueen');
    bindSetting('qol-premove', 'enablePremove');
    bindSetting('qol-confirm', 'moveConfirm');
    bindSetting('qol-lock-cam', 'cameraLocked');
    bindSetting('qol-xray', 'showXRay');
    bindSetting('qol-threat', 'showThreatRadar');
    bindSetting('qol-heatmap', 'showHeatmap');
    bindSetting('qol-blindfold', 'blindfoldMode');
    document.getElementById('qol-pixel').addEventListener('change', (e) => {
      this.setVisualEngineMode(e.target.checked ? 'hd2d' : '3d');
    });
    document.getElementById('qol-lichess-mode').addEventListener('change', (e) => {
      this.setVisualEngineMode(e.target.checked ? 'lichess' : '3d');
    });
    bindSetting('set-pixel-scale', 'pixelScale', Number);
    bindSetting('set-pixel-outline', 'pixelOutline', Number);
    bindSetting('qol-pixel-dither', 'pixelDither');
    bindSetting('qol-fps', 'showFps');
    bindSetting('qol-coords', 'showCoords');
    bindSetting('qol-shake', 'cameraShake');
    bindSetting('qol-haptics', 'haptics');
    bindSetting('qol-autoflip', 'autoFlip');

    document.getElementById('set-bloom').addEventListener('input', (e) => {
      this.settings.bloomScale = parseFloat(e.target.value);
      document.getElementById('lbl-bloom-val').textContent = `${Math.round(this.settings.bloomScale * 100)}%`;
      this.scene.updateSettings({ bloomScale: this.settings.bloomScale });
      this.saveSettings();
    });

    document.getElementById('set-volume').addEventListener('input', (e) => {
      this.settings.volume = parseFloat(e.target.value);
      document.getElementById('lbl-vol-val').textContent = `${Math.round(this.settings.volume * 100)}%`;
      this.sound.volume = this.settings.volume;
      this.saveSettings();
    });

    // Android 13 Predictive Back bridge: close open modals / Ledger drawer / selection cleanly before allowing exit!
    window.__chivalryChessHandleBack = () => {
      const openModal = document.querySelector('.modal-backdrop:not(.hidden)');
      if (openModal) {
        this.ui.hideAllModals();
        return true;
      }
      const dock = document.getElementById('bottom-dock');
      if (dock && dock.classList.contains('tools-open')) {
        dock.classList.remove('tools-open');
        document.getElementById('btn-more-tools').classList.remove('active');
        return true;
      }
      if (!document.body.classList.contains('ledger-closed')) {
        this.toggleLedger(false);
        return true;
      }
      if (document.body.classList.contains('zen-mode')) {
        this.toggleZen(false);
        return true;
      }
      if (this.selectedSquare) {
        this.selectedSquare = null;
        this.scene.setSelectedSquare(null, []);
        return true;
      }
      return false;
    };
  }

  bindKeyboardShortcuts() {
    window.addEventListener('keydown', (e) => {
      if (e.key === 'Alt') this.altKeyDown = true;

      // Global Command Palette shortcut (Ctrl+K or Cmd+K)
      if ((e.ctrlKey || e.metaKey) && (e.key === 'k' || e.key === 'K')) {
        e.preventDefault();
        this.openCommandPalette();
        return;
      }

      const tag = document.activeElement?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') {
        if (e.key === 'Escape') {
          document.activeElement.blur();
          this.ui.hideAllModals();
        }
        return;
      }

      if (e.key === 'F11') {
        e.preventDefault();
        this.toggleFullscreen();
        return;
      }

      if (e.key === '/') {
        e.preventDefault();
        document.getElementById('san-input').focus();
      } else if (e.key === 'f' || e.key === 'F') {
        this.flipBoard();
      } else if (e.key === 'r' || e.key === 'R') {
        this.scene.recenterCamera();
      } else if (e.key === 'c' || e.key === 'C') {
        this.cycleCamera();
      } else if (e.key === 't' || e.key === 'T') {
        this.cycleTheme();
      } else if (e.key === 'y' || e.key === 'Y') {
        this.cycleMoveStyle();
      } else if (e.key === 'x' || e.key === 'X') {
        this.togglePixelConquestMode();
      } else if (e.key === 'l' || e.key === 'L') {
        this.toggleCameraLock();
      } else if (e.key === 'g' || e.key === 'G') {
        this.toggleXRay();
      } else if (e.key === 'e' || e.key === 'E') {
        this.openEngineTab();
      } else if (e.key === 'n' || e.key === 'N') {
        this.startVisionMode();
      } else if (e.key === 'v' || e.key === 'V') {
        this.toggleHeatmap();
      } else if (e.key === 'b' || e.key === 'B') {
        this.toggleBlindfold();
      } else if (e.key === 'Tab') {
        e.preventDefault();
        this.toggleLedger();
      } else if (e.key === 'z' || e.key === 'Z') {
        this.toggleZen();
      } else if (e.key === 'h' || e.key === 'H') {
        this.showBestMoveHint();
      } else if (e.key === 'm' || e.key === 'M') {
        this.toggleMute();
      } else if (e.key === '?') {
        this.ui.showModal('modal-shortcuts');
      } else if (e.key === 'ArrowLeft') {
        this.jumpToPly(this.viewPly - 1);
      } else if (e.key === 'ArrowRight') {
        this.jumpToPly(this.viewPly + 1);
      } else if (e.key === 'ArrowUp') {
        this.jumpToPly(0);
      } else if (e.key === 'ArrowDown') {
        this.jumpToPly(this.moveHistory.length);
      } else if (e.key === ' ' && this.mode === 'cinema') {
        e.preventDefault();
        this.toggleCinemaPlayback();
      } else if (e.key === 'Escape') {
        this.selectedSquare = null;
        this.scene.setSelectedSquare(null);
        this.scene.clearAnnotations();
        this.scene.setHintArrow(null, null);
        this.clearPremoves();
        this.ui.hideAllModals();
      }
    });

    window.addEventListener('keyup', (e) => {
      if (e.key === 'Alt') this.altKeyDown = false;
    });
  }

  cycleTheme() {
    const idx = THEME_ORDER.indexOf(this.settings.theme);
    const next = THEME_ORDER[(idx + 1) % THEME_ORDER.length];
    this.selectTheme(next);
    this.ui.toast(`Realm: ${THEMES[next].name}`);
  }

  setMoveStyle(style) {
    const names = {
      march: 'Chivalry March (Walk & Gallop)',
      step: 'Square-by-Square (1 Square at a Time)',
      heroic: 'Heroic Vault (High Leap)',
      glide: 'Royal Glide (Tabletop Slide)',
      blink: 'Arcane Blink (Portal Teleport)',
    };
    this.settings.moveStyle = names[style] ? style : 'march';
    this.saveSettings();
    this.applyAllSettings({ skipTheme: true });
    this.ui.toast(`Move Style: ${names[this.settings.moveStyle]}`);
  }

  cycleMoveStyle() {
    const order = ['march', 'step', 'heroic', 'glide', 'blink'];
    const idx = order.indexOf(this.settings.moveStyle || 'march');
    this.setMoveStyle(order[(idx + 1) % order.length]);
  }

  cycleCamera() {
    const idx = CAMERA_ORDER.indexOf(this.settings.cameraPreset);
    const next = CAMERA_ORDER[(idx + 1) % CAMERA_ORDER.length];
    const wasLichess = !!this.settings.lichessMode;
    this.settings.cameraPreset = next;
    this.settings.lichessMode = next === 'lichess';
    if (next === 'lichess') {
      this.settings.pixelMode = true;
    } else if (wasLichess) {
      this.settings.pixelMode = false;
    }
    this.saveSettings();
    this.scene.setCameraPreset(next, false);
    this.applyAllSettings({ skipTheme: true });
    this.ui.toast(`Camera: ${CAMERA_PRESETS[next].name}`);
  }

  flipBoard() {
    this.orientation = this.orientation === 'w' ? 'b' : 'w';
    this.scene.setOrientation(this.orientation, false);
    this.refreshHUD();
  }

  toggleMute() {
    this.sound.muted = !this.sound.muted;
    this.ui.el.iconSoundOn.classList.toggle('hidden', this.sound.muted);
    this.ui.el.iconSoundOff.classList.toggle('hidden', !this.sound.muted);
    this.ui.toast(this.sound.muted ? 'Audio Muted' : 'Audio Enabled');
  }

  toggleZen(force = null) {
    const on = force !== null ? force : !document.body.classList.contains('zen-mode');
    document.body.classList.toggle('zen-mode', on);
    document.getElementById('btn-exit-zen').classList.toggle('hidden', !on);
  }

  toggleFullscreen() {
    if (window.ChivalryChessDesktop && typeof window.ChivalryChessDesktop.toggleFullscreen === 'function') {
      window.ChivalryChessDesktop.toggleFullscreen();
      return;
    }
    if (!document.fullscreenElement) {
      document.documentElement.requestFullscreen?.().catch(() => {});
    } else {
      document.exitFullscreen?.().catch(() => {});
    }
  }
}

window.chivalryChessApp = new ChivalryChessApp();

if ('serviceWorker' in navigator && !window.Capacitor && !window.ChivalryChessDesktop && (location.protocol === 'https:' || location.hostname === 'localhost')) {
  navigator.serviceWorker.register('./sw.js').catch(() => {});
}
