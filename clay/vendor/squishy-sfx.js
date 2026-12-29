// Procedural Web Audio API synthesizer for Japanese slow-rise squishies & claymation games.
// Zero external audio assets; 100% offline; automatically muted in headless verify mode.

let ctx = null;
let muted = false;
let noiseBuffer = null;

function ensureCtx() {
    if (muted) return null;
    if (typeof window === 'undefined') return null;
    const AC = window.AudioContext || window.webkitAudioContext;
    if (!AC) return null;
    if (!ctx) ctx = new AC();
    if (ctx.state === 'suspended') {
        ctx.resume().catch(() => {});
    }
    if (!noiseBuffer) {
        const len = Math.floor(ctx.sampleRate * 0.5);
        noiseBuffer = ctx.createBuffer(1, len, ctx.sampleRate);
        const data = noiseBuffer.getChannelData(0);
        let b0 = 0;
        for (let i = 0; i < len; i++) {
            const white = Math.random() * 2 - 1;
            b0 = 0.96 * b0 + white * 0.04;
            data[i] = b0 * 3.5;
        }
    }
    return ctx;
}

export function setMuted(flag) {
    muted = Boolean(flag);
}

// Rubbery "pffft-squelch" when pressing a squishy flat
export function playSquish(sizeIndex = 0) {
    const ac = ensureCtx();
    if (!ac) return;
    const now = ac.currentTime;
    const pitch = Math.max(0.55, 1.15 - sizeIndex * 0.16);

    // 1. Airy foam "pffft" burst through sweeping bandpass
    const src = ac.createBufferSource();
    src.buffer = noiseBuffer;
    const bp = ac.createBiquadFilter();
    bp.type = 'bandpass';
    bp.frequency.setValueAtTime(1400 * pitch, now);
    bp.frequency.exponentialRampToValueAtTime(340 * pitch, now + 0.18);
    bp.Q.value = 3.2;
    const nGain = ac.createGain();
    nGain.gain.setValueAtTime(0.001, now);
    nGain.gain.linearRampToValueAtTime(0.32, now + 0.02);
    nGain.gain.exponentialRampToValueAtTime(0.001, now + 0.22);
    src.connect(bp).connect(nGain).connect(ac.destination);
    src.start(now);
    src.stop(now + 0.24);

    // 2. Rubbery downward "squelch-bloop"
    const osc = ac.createOscillator();
    osc.type = 'triangle';
    osc.frequency.setValueAtTime(310 * pitch, now);
    osc.frequency.exponentialRampToValueAtTime(92 * pitch, now + 0.16);
    const oGain = ac.createGain();
    oGain.gain.setValueAtTime(0.001, now);
    oGain.gain.linearRampToValueAtTime(0.22, now + 0.015);
    oGain.gain.exponentialRampToValueAtTime(0.001, now + 0.19);
    osc.connect(oGain).connect(ac.destination);
    osc.start(now);
    osc.stop(now + 0.21);
}

// Bubbly upward "bloooop-pop!" when a slow-rise squishy finishes puffing back up
export function playRisePop(idx = 0) {
    const ac = ensureCtx();
    if (!ac) return;
    const now = ac.currentTime;
    const pentatonic = [293.66, 329.63, 392.0, 440.0, 523.25];
    const target = pentatonic[idx % pentatonic.length];

    const osc = ac.createOscillator();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(target * 0.58, now);
    osc.frequency.exponentialRampToValueAtTime(target * 1.12, now + 0.09);
    osc.frequency.exponentialRampToValueAtTime(target, now + 0.18);

    const g = ac.createGain();
    g.gain.setValueAtTime(0.001, now);
    g.gain.linearRampToValueAtTime(0.22, now + 0.02);
    g.gain.exponentialRampToValueAtTime(0.001, now + 0.24);

    osc.connect(g).connect(ac.destination);
    osc.start(now);
    osc.stop(now + 0.26);
}

// Warm pentatonic harmony chord when squishies finish rising together
export function playHarmonyChord(isGrandWin = false) {
    const ac = ensureCtx();
    if (!ac) return;
    const now = ac.currentTime;
    const notes = isGrandWin
        ? [293.66, 329.63, 392.0, 440.0, 493.88, 587.33, 659.25]
        : [293.66, 392.0, 440.0, 587.33];

    notes.forEach((freq, i) => {
        const t = now + i * (isGrandWin ? 0.065 : 0.045);
        const osc = ac.createOscillator();
        osc.type = 'triangle';
        osc.frequency.setValueAtTime(freq, t);
        const g = ac.createGain();
        g.gain.setValueAtTime(0.001, t);
        g.gain.linearRampToValueAtTime(0.18, t + 0.015);
        g.gain.exponentialRampToValueAtTime(0.001, t + 0.55);
        osc.connect(g).connect(ac.destination);
        osc.start(t);
        osc.stop(t + 0.58);
    });
}

// Comical rubbery "bwomp-boing" on miss
export function playMissBoing() {
    const ac = ensureCtx();
    if (!ac) return;
    const now = ac.currentTime;
    const osc = ac.createOscillator();
    osc.type = 'sawtooth';
    osc.frequency.setValueAtTime(210, now);
    osc.frequency.exponentialRampToValueAtTime(115, now + 0.14);
    osc.frequency.exponentialRampToValueAtTime(155, now + 0.22);
    osc.frequency.exponentialRampToValueAtTime(95, now + 0.34);

    const lp = ac.createBiquadFilter();
    lp.type = 'lowpass';
    lp.frequency.value = 650;

    const g = ac.createGain();
    g.gain.setValueAtTime(0.001, now);
    g.gain.linearRampToValueAtTime(0.18, now + 0.02);
    g.gain.exponentialRampToValueAtTime(0.001, now + 0.36);

    osc.connect(lp).connect(g).connect(ac.destination);
    osc.start(now);
    osc.stop(now + 0.38);
}

// Gelatinous mochi "plop-squish" when landing on the stack
export function playPlop(stackHeight = 1) {
    const ac = ensureCtx();
    if (!ac) return;
    const now = ac.currentTime;
    const base = 180 + stackHeight * 38;

    const osc = ac.createOscillator();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(base * 1.45, now);
    osc.frequency.exponentialRampToValueAtTime(base * 0.72, now + 0.07);
    osc.frequency.exponentialRampToValueAtTime(base * 1.08, now + 0.15);

    const g = ac.createGain();
    g.gain.setValueAtTime(0.001, now);
    g.gain.linearRampToValueAtTime(0.26, now + 0.012);
    g.gain.exponentialRampToValueAtTime(0.001, now + 0.22);

    osc.connect(g).connect(ac.destination);
    osc.start(now);
    osc.stop(now + 0.24);
}

// Comical "splat-boing" when mochi tower tips over
export function playSplatTopple() {
    playSquish(3);
    setTimeout(() => playMissBoing(), 90);
}
