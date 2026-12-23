// Procedural Web Audio Sound & Foley Synthesizer with Stereo Spatialization
export class SoundEngine {
  constructor() {
    this.ctx = null;
    this.muted = false;
    this.volume = 0.72;
    this.pack = 'crystalline'; // 'crystalline' | 'wood' | 'synth' | 'conquest'
    this._noiseCache = new Map();
    this.compressor = null;
  }

  ensureContext() {
    if (!this.ctx) {
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      if (!AudioCtx) return null;
      try {
        // Request Android 13 AAudio interactive low-latency audio path!
        this.ctx = new AudioCtx({ latencyHint: 'interactive' });
      } catch {
        this.ctx = new AudioCtx();
      }
      // Master DynamicsCompressor prevents speaker clipping on simultaneous Capture + Check + Promotion hits!
      if (this.ctx.createDynamicsCompressor) {
        this.compressor = this.ctx.createDynamicsCompressor();
        this.compressor.threshold.setValueAtTime(-12, this.ctx.currentTime);
        this.compressor.knee.setValueAtTime(18, this.ctx.currentTime);
        this.compressor.ratio.setValueAtTime(6, this.ctx.currentTime);
        this.compressor.attack.setValueAtTime(0.003, this.ctx.currentTime);
        this.compressor.release.setValueAtTime(0.14, this.ctx.currentTime);
        this.compressor.connect(this.ctx.destination);
      }
    }
    if (this.ctx.state === 'suspended') {
      this.ctx.resume().catch(() => {});
    }
    return this.ctx;
  }

  // Convert chess file ('a'..'h') or x (-3.5..3.5) into stereo pan (-0.65..0.65)
  fileToPan(squareOrFile) {
    if (!squareOrFile) return 0;
    const ch = typeof squareOrFile === 'string' ? squareOrFile.charCodeAt(0) - 97 : 3.5;
    return Math.max(-0.65, Math.min(0.65, ((ch - 3.5) / 3.5) * 0.65));
  }

  createChain(pan = 0) {
    const ctx = this.ensureContext();
    if (!ctx) return null;
    const master = ctx.createGain();
    master.gain.value = this.muted ? 0 : this.volume;

    const dest = this.compressor || ctx.destination;
    if (ctx.createStereoPanner) {
      const panner = ctx.createStereoPanner();
      panner.pan.value = pan;
      master.connect(panner);
      panner.connect(dest);
    } else {
      master.connect(dest);
    }
    return { ctx, out: master };
  }

  noiseBuffer(ctx, duration = 0.2) {
    const key = Math.round(duration * 100);
    if (this._noiseCache.has(key)) return this._noiseCache.get(key);
    const length = Math.floor(ctx.sampleRate * duration);
    const buf = ctx.createBuffer(1, length, ctx.sampleRate);
    const data = buf.getChannelData(0);
    for (let i = 0; i < length; i++) {
      data[i] = (Math.random() * 2 - 1) * Math.exp(-i / (length * 0.35));
    }
    this._noiseCache.set(key, buf);
    return buf;
  }

  playMove(square = 'e4', isOpponent = false) {
    if (this.muted) return;
    const chain = this.createChain(this.fileToPan(square));
    if (!chain) return;
    const { ctx, out } = chain;
    const now = ctx.currentTime;
    const jitter = 0.96 + Math.random() * 0.08;

    if (this.pack === 'wood') {
      // Crisp weighted wooden thock
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = 'triangle';
      const base = (isOpponent ? 155 : 185) * jitter;
      osc.frequency.setValueAtTime(base * 1.4, now);
      osc.frequency.exponentialRampToValueAtTime(base * 0.55, now + 0.065);
      gain.gain.setValueAtTime(0.45, now);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.08);
      osc.connect(gain);
      gain.connect(out);
      osc.start(now);
      osc.stop(now + 0.09);

      const click = ctx.createBufferSource();
      click.buffer = this.noiseBuffer(ctx, 0.045);
      const filter = ctx.createBiquadFilter();
      filter.type = 'bandpass';
      filter.frequency.value = 1100 * jitter;
      filter.Q.value = 2.2;
      const ng = ctx.createGain();
      ng.gain.setValueAtTime(0.35, now);
      ng.gain.exponentialRampToValueAtTime(0.001, now + 0.045);
      click.connect(filter);
      filter.connect(ng);
      ng.connect(out);
      click.start(now);
      return;
    }

    if (this.pack === 'synth') {
      const osc = ctx.createOscillator();
      const g = ctx.createGain();
      osc.type = 'sine';
      const f = (isOpponent ? 290 : 370) * jitter;
      osc.frequency.setValueAtTime(f * 0.7, now);
      osc.frequency.exponentialRampToValueAtTime(f * 1.15, now + 0.07);
      g.gain.setValueAtTime(0.24, now);
      g.gain.exponentialRampToValueAtTime(0.001, now + 0.14);
      osc.connect(g);
      g.connect(out);
      osc.start(now);
      osc.stop(now + 0.15);
      return;
    }

    if (this.pack === 'conquest') {
      // Crisp medieval-fantasy lute/harp pluck + carved stone tile tap
      const tap = ctx.createOscillator();
      const tg = ctx.createGain();
      tap.type = 'triangle';
      tap.frequency.setValueAtTime((isOpponent ? 150 : 175) * jitter, now);
      tap.frequency.exponentialRampToValueAtTime(58, now + 0.065);
      tg.gain.setValueAtTime(0.36, now);
      tg.gain.exponentialRampToValueAtTime(0.001, now + 0.08);
      tap.connect(tg);
      tg.connect(out);
      tap.start(now);
      tap.stop(now + 0.09);

      const scale = isOpponent ? [293.66, 349.23, 440.0] : [329.63, 392.0, 493.88];
      const pluck = ctx.createOscillator();
      const pg = ctx.createGain();
      pluck.type = 'triangle';
      pluck.frequency.setValueAtTime(scale[Math.floor(Math.random() * scale.length)] * jitter, now);
      pg.gain.setValueAtTime(0.14, now);
      pg.gain.exponentialRampToValueAtTime(0.001, now + 0.22);
      pluck.connect(pg);
      pg.connect(out);
      pluck.start(now);
      pluck.stop(now + 0.24);
      return;
    }

    // Default: Crystalline Obsidian (deep marble impact + delicate glass harmonic)
    const thud = ctx.createOscillator();
    const tg = ctx.createGain();
    thud.type = 'sine';
    thud.frequency.setValueAtTime((isOpponent ? 140 : 165) * jitter, now);
    thud.frequency.exponentialRampToValueAtTime(52, now + 0.09);
    tg.gain.setValueAtTime(0.42, now);
    tg.gain.exponentialRampToValueAtTime(0.001, now + 0.11);
    thud.connect(tg);
    tg.connect(out);
    thud.start(now);
    thud.stop(now + 0.12);

    const chime = ctx.createOscillator();
    const cg = ctx.createGain();
    chime.type = 'triangle';
    const note = (isOpponent ? 587.33 : 659.25) * jitter;
    chime.frequency.setValueAtTime(note, now);
    chime.frequency.exponentialRampToValueAtTime(note * 1.02, now + 0.12);
    cg.gain.setValueAtTime(0.11, now);
    cg.gain.exponentialRampToValueAtTime(0.001, now + 0.18);
    chime.connect(cg);
    cg.connect(out);
    chime.start(now);
    chime.stop(now + 0.19);
  }

  playCapture(square = 'e4') {
    if (this.muted) return;
    const chain = this.createChain(this.fileToPan(square));
    if (!chain) return;
    const { ctx, out } = chain;
    const now = ctx.currentTime;

    // Sub-bass impact drop
    const sub = ctx.createOscillator();
    const sg = ctx.createGain();
    sub.type = 'sine';
    sub.frequency.setValueAtTime(160, now);
    sub.frequency.exponentialRampToValueAtTime(34, now + 0.24);
    sg.gain.setValueAtTime(0.65, now);
    sg.gain.exponentialRampToValueAtTime(0.001, now + 0.28);
    sub.connect(sg);
    sg.connect(out);
    sub.start(now);
    sub.stop(now + 0.3);

    // Crystalline shatter / crackle burst
    const noise = ctx.createBufferSource();
    noise.buffer = this.noiseBuffer(ctx, 0.26);
    const bp = ctx.createBiquadFilter();
    bp.type = 'highpass';
    bp.frequency.setValueAtTime(this.pack === 'wood' ? 900 : 1800, now);
    const ng = ctx.createGain();
    ng.gain.setValueAtTime(0.42, now);
    ng.gain.exponentialRampToValueAtTime(0.001, now + 0.25);
    noise.connect(bp);
    bp.connect(ng);
    ng.connect(out);
    noise.start(now);

    // Metallic/glass shard pings
    const freqs = this.pack === 'synth'
      ? [880, 1320, 1760]
      : this.pack === 'conquest'
        ? [587.33, 880, 1174.66, 1567.98]
        : [1180, 1740, 2420, 3150];
    freqs.forEach((f, idx) => {
      const osc = ctx.createOscillator();
      const g = ctx.createGain();
      osc.type = 'sine';
      const t = now + idx * 0.018;
      osc.frequency.setValueAtTime(f * (0.94 + Math.random() * 0.12), t);
      g.gain.setValueAtTime(0.085, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.16);
      osc.connect(g);
      g.connect(out);
      osc.start(t);
      osc.stop(t + 0.17);
    });
  }

  playCastle(square = 'g1') {
    if (this.muted) return;
    this.playMove(square, false);
    setTimeout(() => this.playMove(square, true), 110);
    const chain = this.createChain(this.fileToPan(square));
    if (!chain) return;
    const { ctx, out } = chain;
    const now = ctx.currentTime;
    [392, 523.25, 659.25].forEach((freq, idx) => {
      const osc = ctx.createOscillator();
      const g = ctx.createGain();
      osc.type = 'triangle';
      const t = now + idx * 0.055;
      osc.frequency.setValueAtTime(freq, t);
      g.gain.setValueAtTime(0.11, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.25);
      osc.connect(g);
      g.connect(out);
      osc.start(t);
      osc.stop(t + 0.26);
    });
  }

  playCheck(square = 'e8') {
    if (this.muted) return;
    const chain = this.createChain(this.fileToPan(square));
    if (!chain) return;
    const { ctx, out } = chain;
    const now = ctx.currentTime;

    // Electric strike + tense tritone pulse
    const freqs = [220, 311.13, 622.25];
    freqs.forEach((f) => {
      const osc = ctx.createOscillator();
      const g = ctx.createGain();
      osc.type = 'sawtooth';
      const filter = ctx.createBiquadFilter();
      filter.type = 'lowpass';
      filter.frequency.setValueAtTime(2200, now);
      filter.frequency.exponentialRampToValueAtTime(340, now + 0.38);

      osc.frequency.setValueAtTime(f, now);
      g.gain.setValueAtTime(0.14, now);
      g.gain.exponentialRampToValueAtTime(0.001, now + 0.42);
      osc.connect(filter);
      filter.connect(g);
      g.connect(out);
      osc.start(now);
      osc.stop(now + 0.44);
    });

    // Lightning crack
    const crack = ctx.createBufferSource();
    crack.buffer = this.noiseBuffer(ctx, 0.12);
    const g = ctx.createGain();
    g.gain.setValueAtTime(0.32, now);
    g.gain.exponentialRampToValueAtTime(0.001, now + 0.12);
    crack.connect(g);
    g.connect(out);
    crack.start(now);
  }

  playPromote(square = 'e8') {
    if (this.muted) return;
    const chain = this.createChain(this.fileToPan(square));
    if (!chain) return;
    const { ctx, out } = chain;
    const now = ctx.currentTime;

    const arpeggio = [523.25, 659.25, 783.99, 1046.5, 1318.5];
    arpeggio.forEach((freq, idx) => {
      const osc = ctx.createOscillator();
      const g = ctx.createGain();
      osc.type = 'triangle';
      const t = now + idx * 0.065;
      osc.frequency.setValueAtTime(freq, t);
      g.gain.setValueAtTime(0.16, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.48);
      osc.connect(g);
      g.connect(out);
      osc.start(t);
      osc.stop(t + 0.5);
    });
  }

  playGameOver(victory = true) {
    if (this.muted) return;
    const chain = this.createChain(0);
    if (!chain) return;
    const { ctx, out } = chain;
    const now = ctx.currentTime;

    const notes = victory
      ? [261.63, 329.63, 392.0, 523.25, 659.25, 783.99]
      : [392.0, 369.99, 311.13, 261.63];

    notes.forEach((freq, idx) => {
      const osc = ctx.createOscillator();
      const g = ctx.createGain();
      osc.type = victory ? 'triangle' : 'sine';
      const t = now + idx * (victory ? 0.08 : 0.14);
      osc.frequency.setValueAtTime(freq, t);
      g.gain.setValueAtTime(0.16, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.95);
      osc.connect(g);
      g.connect(out);
      osc.start(t);
      osc.stop(t + 1.0);
    });
  }

  playSelect() {
    if (this.muted) return;
    const chain = this.createChain(0);
    if (!chain) return;
    const { ctx, out } = chain;
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const g = ctx.createGain();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(740, now);
    osc.frequency.exponentialRampToValueAtTime(980, now + 0.035);
    g.gain.setValueAtTime(0.06, now);
    g.gain.exponentialRampToValueAtTime(0.001, now + 0.045);
    osc.connect(g);
    g.connect(out);
    osc.start(now);
    osc.stop(now + 0.05);
  }

  playPremove() {
    if (this.muted) return;
    const chain = this.createChain(0);
    if (!chain) return;
    const { ctx, out } = chain;
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const g = ctx.createGain();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(520, now);
    osc.frequency.exponentialRampToValueAtTime(420, now + 0.06);
    g.gain.setValueAtTime(0.09, now);
    g.gain.exponentialRampToValueAtTime(0.001, now + 0.08);
    osc.connect(g);
    g.connect(out);
    osc.start(now);
    osc.stop(now + 0.09);
  }

  playLowTime() {
    if (this.muted) return;
    const chain = this.createChain(0);
    if (!chain) return;
    const { ctx, out } = chain;
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const g = ctx.createGain();
    osc.type = 'square';
    osc.frequency.setValueAtTime(880, now);
    g.gain.setValueAtTime(0.05, now);
    g.gain.exponentialRampToValueAtTime(0.001, now + 0.045);
    osc.connect(g);
    g.connect(out);
    osc.start(now);
    osc.stop(now + 0.05);
  }

  playIllegal() {
    if (this.muted) return;
    const chain = this.createChain(0);
    if (!chain) return;
    const { ctx, out } = chain;
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const g = ctx.createGain();
    osc.type = 'sawtooth';
    osc.frequency.setValueAtTime(140, now);
    osc.frequency.linearRampToValueAtTime(110, now + 0.12);
    g.gain.setValueAtTime(0.09, now);
    g.gain.exponentialRampToValueAtTime(0.001, now + 0.14);
    osc.connect(g);
    g.connect(out);
    osc.start(now);
    osc.stop(now + 0.15);
  }
}
