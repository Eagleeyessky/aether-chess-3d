// Full Lichess.org API Client (OAuth2 PKCE + PAT, Board API, Live TV, Daily Puzzles, Explorer, Cloud Eval)

const LICHESS_HOST = 'https://lichess.org';
const EXPLORER_HOST = 'https://explorer.lichess.ovh';
const STORAGE_TOKEN_KEY = 'aether_lichess_token';
const STORAGE_PKCE_KEY = 'aether_lichess_pkce_verifier';
const CLIENT_ID = 'crownbreaker-3d-client';
const SCOPES = 'board:play challenge:read challenge:write puzzle:read';

function base64UrlEncode(buffer) {
  const bytes = new Uint8Array(buffer);
  let str = '';
  for (const b of bytes) str += String.fromCharCode(b);
  return btoa(str).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

async function generatePKCE() {
  const randomBytes = new Uint8Array(32);
  crypto.getRandomValues(randomBytes);
  const verifier = base64UrlEncode(randomBytes);
  const data = new TextEncoder().encode(verifier);
  const digest = await crypto.subtle.digest('SHA-256', data);
  const challenge = base64UrlEncode(digest);
  return { verifier, challenge };
}

export class LichessClient {
  constructor() {
    this.token = localStorage.getItem(STORAGE_TOKEN_KEY) || '';
    this.account = null;
    this.activeControllers = new Map();
  }

  get isAuthenticated() {
    return !!this.token;
  }

  headers(extra = {}) {
    const h = { ...extra };
    if (this.token) {
      h['Authorization'] = `Bearer ${this.token}`;
    }
    return h;
  }

  setToken(token) {
    this.token = (token || '').trim();
    if (this.token) {
      localStorage.setItem(STORAGE_TOKEN_KEY, this.token);
    } else {
      localStorage.removeItem(STORAGE_TOKEN_KEY);
      this.account = null;
    }
  }

  logout() {
    this.abortAllStreams();
    this.setToken('');
    this.account = null;
  }

  getOAuthRedirectUri() {
    const isNative = !!(typeof window !== 'undefined' && (window.CrownbreakerNative || window.Capacitor));
    return isNative ? 'crownbreaker://oauth' : `${window.location.origin}${window.location.pathname}`;
  }

  // OAuth2 PKCE Redirect Login (uses native system browser + crownbreaker://oauth deep link on Android!)
  async startOAuthLogin() {
    const { verifier, challenge } = await generatePKCE();
    try { localStorage.setItem(STORAGE_PKCE_KEY, verifier); } catch { /* ignore */ }
    try { sessionStorage.setItem(STORAGE_PKCE_KEY, verifier); } catch { /* ignore */ }
    const redirectUri = this.getOAuthRedirectUri();
    const params = new URLSearchParams({
      response_type: 'code',
      client_id: CLIENT_ID,
      redirect_uri: redirectUri,
      scope: SCOPES,
      code_challenge_method: 'S256',
      code_challenge: challenge,
    });
    const authUrl = `${LICHESS_HOST}/oauth?${params.toString()}`;
    if (window.CrownbreakerNative && typeof window.CrownbreakerNative.openExternalUrl === 'function') {
      window.CrownbreakerNative.openExternalUrl(authUrl);
    } else {
      window.location.href = authUrl;
    }
  }

  // Handle OAuth2 redirect callback (?code=...) from either web URL or Android deep-link URL
  async handleOAuthCallbackUrl(rawUrl) {
    const url = new URL(rawUrl);
    const code = url.searchParams.get('code');
    if (!code) return false;

    const verifier = localStorage.getItem(STORAGE_PKCE_KEY) || sessionStorage.getItem(STORAGE_PKCE_KEY);
    if (!verifier) return false;

    const redirectUri = rawUrl.startsWith('crownbreaker://')
      ? 'crownbreaker://oauth'
      : `${url.origin}${url.pathname}`;

    if (!rawUrl.startsWith('crownbreaker://')) {
      url.searchParams.delete('code');
      url.searchParams.delete('state');
      window.history.replaceState({}, document.title, url.toString());
    }

    const body = new URLSearchParams({
      grant_type: 'authorization_code',
      code,
      code_verifier: verifier,
      redirect_uri: redirectUri,
      client_id: CLIENT_ID,
    });

    const resp = await fetch(`${LICHESS_HOST}/api/token`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
      body,
    });
    if (!resp.ok) {
      throw new Error(`Lichess OAuth exchange failed (${resp.status})`);
    }
    const data = await resp.json();
    if (data.access_token) {
      this.setToken(data.access_token);
      try { localStorage.removeItem(STORAGE_PKCE_KEY); } catch { /* ignore */ }
      try { sessionStorage.removeItem(STORAGE_PKCE_KEY); } catch { /* ignore */ }
      await this.fetchAccount();
      return true;
    }
    return false;
  }

  async handleOAuthCallbackIfPresent() {
    return this.handleOAuthCallbackUrl(window.location.href);
  }

  async fetchAccount() {
    if (!this.token) return null;
    const resp = await fetch(`${LICHESS_HOST}/api/account`, {
      headers: this.headers({ Accept: 'application/json' }),
    });
    if (!resp.ok) {
      if (resp.status === 401) {
        this.setToken('');
      }
      throw new Error(`Account verification failed (${resp.status})`);
    }
    this.account = await resp.json();
    return this.account;
  }

  async getOngoingGames() {
    if (!this.token) return [];
    const resp = await fetch(`${LICHESS_HOST}/api/account/playing`, {
      headers: this.headers({ Accept: 'application/json' }),
    });
    if (!resp.ok) return [];
    const data = await resp.json();
    return data.nowPlaying || [];
  }

  // Generic NDJSON stream reader with clean AbortController lifecycle
  abortStream(name) {
    const ctrl = this.activeControllers.get(name);
    if (ctrl) {
      ctrl.abort();
      this.activeControllers.delete(name);
    }
  }

  abortAllStreams() {
    for (const ctrl of this.activeControllers.values()) {
      ctrl.abort();
    }
    this.activeControllers.clear();
  }

  async readNDJSONStream(streamName, url, options, onMessage, onClose) {
    this.abortStream(streamName);
    const controller = new AbortController();
    this.activeControllers.set(streamName, controller);

    try {
      const resp = await fetch(url, {
        ...options,
        signal: controller.signal,
      });
      if (!resp.ok) {
        throw new Error(`Stream ${streamName} HTTP ${resp.status}`);
      }
      const reader = resp.body.getReader();
      const decoder = new TextDecoder('utf-8');
      let buffer = '';

      while (true) {
        const { value, done } = await reader.read();
        if (done) break;
        buffer += decoder.decode(value, { stream: true });
        let idx;
        while ((idx = buffer.indexOf('\n')) >= 0) {
          const line = buffer.slice(0, idx).trim();
          buffer = buffer.slice(idx + 1);
          if (!line) continue;
          try {
            const parsed = JSON.parse(line);
            if (onMessage) onMessage(parsed);
          } catch {
            // Ignore malformed keepalive fragments
          }
        }
      }
      if (onClose) onClose(null);
    } catch (err) {
      if (err.name === 'AbortError') return;
      if (onClose) onClose(err);
    } finally {
      if (this.activeControllers.get(streamName) === controller) {
        this.activeControllers.delete(streamName);
      }
    }
  }

  // Event stream for incoming games & challenges (requires auth)
  streamEvents(onEvent, onClose) {
    if (!this.token) return;
    this.readNDJSONStream(
      'events',
      `${LICHESS_HOST}/api/stream/event`,
      { headers: this.headers({ Accept: 'application/x-ndjson' }) },
      onEvent,
      onClose
    );
  }

  // Stream a Board API game you are playing (requires auth)
  streamBoardGame(gameId, onEvent, onClose) {
    this.readNDJSONStream(
      'game',
      `${LICHESS_HOST}/api/board/game/stream/${gameId}`,
      { headers: this.headers({ Accept: 'application/x-ndjson' }) },
      onEvent,
      onClose
    );
  }

  // Zero-Auth Lichess TV Channels list
  async fetchTVChannels() {
    const resp = await fetch(`${LICHESS_HOST}/api/tv/channels`, {
      headers: { Accept: 'application/json' },
    });
    if (!resp.ok) throw new Error(`TV channels HTTP ${resp.status}`);
    return await resp.json();
  }

  // Zero-Auth live Lichess TV feed (or specific public game stream)
  streamTVFeed(onEvent, onClose) {
    this.readNDJSONStream(
      'tv',
      `${LICHESS_HOST}/api/tv/feed`,
      { headers: { Accept: 'application/x-ndjson' } },
      onEvent,
      onClose
    );
  }

  streamPublicGame(gameId, onEvent, onClose) {
    this.readNDJSONStream(
      'tv',
      `${LICHESS_HOST}/api/stream/game/${gameId}`,
      { headers: { Accept: 'application/x-ndjson' } },
      onEvent,
      onClose
    );
  }

  // Board API gameplay actions
  async makeBoardMove(gameId, uci, offeringDraw = false) {
    const q = offeringDraw ? '?offeringDraw=true' : '';
    const resp = await fetch(`${LICHESS_HOST}/api/board/game/${gameId}/move/${uci}${q}`, {
      method: 'POST',
      headers: this.headers(),
    });
    if (!resp.ok) {
      const txt = await resp.text().catch(() => '');
      throw new Error(txt || `Move rejected (${resp.status})`);
    }
    return true;
  }

  async sendChat(gameId, text, room = 'player') {
    const body = new URLSearchParams({ room, text });
    const resp = await fetch(`${LICHESS_HOST}/api/board/game/${gameId}/chat`, {
      method: 'POST',
      headers: this.headers({ 'Content-Type': 'application/x-www-form-urlencoded' }),
      body,
    });
    return resp.ok;
  }

  async resignGame(gameId) {
    const resp = await fetch(`${LICHESS_HOST}/api/board/game/${gameId}/resign`, {
      method: 'POST',
      headers: this.headers(),
    });
    return resp.ok;
  }

  async abortGame(gameId) {
    const resp = await fetch(`${LICHESS_HOST}/api/board/game/${gameId}/abort`, {
      method: 'POST',
      headers: this.headers(),
    });
    return resp.ok;
  }

  async handleDraw(gameId, accept = true) {
    const resp = await fetch(`${LICHESS_HOST}/api/board/game/${gameId}/draw/${accept ? 'yes' : 'no'}`, {
      method: 'POST',
      headers: this.headers(),
    });
    return resp.ok;
  }

  async handleTakeback(gameId, accept = true) {
    const resp = await fetch(`${LICHESS_HOST}/api/board/game/${gameId}/takeback/${accept ? 'yes' : 'no'}`, {
      method: 'POST',
      headers: this.headers(),
    });
    return resp.ok;
  }

  // Challenges & Matchmaking
  async challengeAI({ level = 3, clockLimit = 600, clockIncrement = 5, color = 'random' } = {}) {
    const body = new URLSearchParams({
      level: String(level),
      color,
    });
    if (clockLimit > 0) {
      body.set('clock.limit', String(clockLimit));
      body.set('clock.increment', String(clockIncrement));
    }
    const resp = await fetch(`${LICHESS_HOST}/api/challenge/ai`, {
      method: 'POST',
      headers: this.headers({ 'Content-Type': 'application/x-www-form-urlencoded', Accept: 'application/json' }),
      body,
    });
    if (!resp.ok) {
      const txt = await resp.text().catch(() => '');
      throw new Error(txt || `AI challenge failed (${resp.status})`);
    }
    return await resp.json();
  }

  async challengeUser(username, { rated = false, clockLimit = 600, clockIncrement = 5, color = 'random' } = {}) {
    const body = new URLSearchParams({
      rated: rated ? 'true' : 'false',
      color,
      'clock.limit': String(clockLimit),
      'clock.increment': String(clockIncrement),
    });
    const resp = await fetch(`${LICHESS_HOST}/api/challenge/${encodeURIComponent(username.trim())}`, {
      method: 'POST',
      headers: this.headers({ 'Content-Type': 'application/x-www-form-urlencoded', Accept: 'application/json' }),
      body,
    });
    if (!resp.ok) {
      const txt = await resp.text().catch(() => '');
      throw new Error(txt || `Challenge to ${username} failed (${resp.status})`);
    }
    return await resp.json();
  }

  async acceptChallenge(challengeId) {
    const resp = await fetch(`${LICHESS_HOST}/api/challenge/${challengeId}/accept`, {
      method: 'POST',
      headers: this.headers(),
    });
    return resp.ok;
  }

  async declineChallenge(challengeId) {
    const resp = await fetch(`${LICHESS_HOST}/api/challenge/${challengeId}/decline`, {
      method: 'POST',
      headers: this.headers(),
    });
    return resp.ok;
  }

  // Public Seek via Board API (supports Rapid/Classical >= 8m or correspondence)
  async createBoardSeek({ rated = false, time = 10, increment = 0, color = 'random' } = {}, onEnd) {
    this.abortStream('seek');
    const controller = new AbortController();
    this.activeControllers.set('seek', controller);

    const body = new URLSearchParams({
      rated: rated ? 'true' : 'false',
      time: String(time),
      increment: String(increment),
      color,
    });

    try {
      const resp = await fetch(`${LICHESS_HOST}/api/board/seek`, {
        method: 'POST',
        headers: this.headers({ 'Content-Type': 'application/x-www-form-urlencoded' }),
        body,
        signal: controller.signal,
      });
      if (!resp.ok) {
        const txt = await resp.text().catch(() => '');
        throw new Error(txt || `Seek rejected (${resp.status}). Board API requires Rapid/Classical (>= 8+0).`);
      }
      // Keep reading until Lichess closes the seek (meaning paired!)
      const reader = resp.body.getReader();
      while (true) {
        const { done } = await reader.read();
        if (done) break;
      }
      if (onEnd) onEnd(null);
    } catch (err) {
      if (err.name === 'AbortError') return;
      if (onEnd) onEnd(err);
    } finally {
      if (this.activeControllers.get('seek') === controller) {
        this.activeControllers.delete('seek');
      }
    }
  }

  cancelSeek() {
    this.abortStream('seek');
  }

  // Daily & Next Puzzles (returns null on unauthenticated/failed next so caller serves fresh tactical deck!)
  async fetchDailyPuzzle() {
    const resp = await fetch(`${LICHESS_HOST}/api/puzzle/daily`, {
      headers: { Accept: 'application/json' },
    });
    if (!resp.ok) throw new Error(`Daily puzzle HTTP ${resp.status}`);
    return await resp.json();
  }

  async fetchNextPuzzle() {
    if (!this.token) return null;
    try {
      const resp = await fetch(`${LICHESS_HOST}/api/puzzle/next`, {
        headers: this.headers({ Accept: 'application/json' }),
      });
      if (!resp.ok) return null;
      return await resp.json();
    } catch {
      return null;
    }
  }

  // Opening Explorer (Masters or Lichess)
  async fetchOpeningExplorer(fen, db = 'masters') {
    const endpoint = db === 'lichess' ? `${EXPLORER_HOST}/lichess` : `${EXPLORER_HOST}/masters`;
    const params = new URLSearchParams({ fen, moves: '8' });
    if (db === 'lichess') {
      params.set('ratings', '2000,2200,2500');
      params.set('speeds', 'blitz,rapid,classical');
    }
    const resp = await fetch(`${endpoint}?${params.toString()}`, {
      headers: { Accept: 'application/json' },
    });
    if (!resp.ok) return null;
    return await resp.json();
  }

  // Cloud Stockfish Evaluation
  async fetchCloudEval(fen) {
    const params = new URLSearchParams({ fen, multiPv: '1' });
    const resp = await fetch(`${LICHESS_HOST}/api/cloud-eval?${params.toString()}`, {
      headers: { Accept: 'application/json' },
    });
    if (!resp.ok) return null;
    return await resp.json();
  }
}
