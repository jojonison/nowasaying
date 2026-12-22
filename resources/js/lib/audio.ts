const MUTE_STORAGE_KEY = 'nowasaying:muted';

let audioContext: AudioContext | null = null;
let cachedMuted: boolean | null = null;

function readStoredMute(): boolean {
    if (typeof window === 'undefined') {
        return false;
    }

    try {
        return window.localStorage.getItem(MUTE_STORAGE_KEY) === 'true';
    } catch {
        return false;
    }
}

export function isMuted(): boolean {
    if (cachedMuted === null) {
        cachedMuted = readStoredMute();
    }

    return cachedMuted;
}

export function setMuted(muted: boolean): void {
    cachedMuted = muted;

    if (typeof window === 'undefined') {
        return;
    }

    try {
        window.localStorage.setItem(MUTE_STORAGE_KEY, String(muted));
    } catch {
        // Storage can be unavailable in private browsing or strict sandboxes.
    }
}

export function toggleMuted(): boolean {
    const next = !isMuted();
    setMuted(next);
    return next;
}

function getContext(): AudioContext | null {
    if (typeof window === 'undefined' || isMuted()) {
        return null;
    }

    const AudioCtx =
        window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) {
        return null;
    }

    if (!audioContext) {
        audioContext = new AudioCtx();
    }

    if (audioContext.state === 'suspended') {
        void audioContext.resume().catch(() => {});
    }

    return audioContext;
}

export function playCountdownTick(urgent = false): void {
    const ctx = getContext();
    if (!ctx) return;

    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();

    osc.type = 'triangle';
    osc.frequency.setValueAtTime(urgent ? 1046 : 740, now);
    osc.frequency.exponentialRampToValueAtTime(urgent ? 660 : 480, now + 0.045);

    gain.gain.setValueAtTime(urgent ? 0.16 : 0.1, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.06);

    osc.connect(gain);
    gain.connect(ctx.destination);
    osc.start(now);
    osc.stop(now + 0.065);
}

export function playBuzzer(): void {
    const ctx = getContext();
    if (!ctx) return;

    const now = ctx.currentTime;
    const gain = ctx.createGain();
    gain.gain.setValueAtTime(0.14, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.42);
    gain.connect(ctx.destination);

    for (const freq of [196, 207.65]) {
        const osc = ctx.createOscillator();
        osc.type = 'sawtooth';
        osc.frequency.setValueAtTime(freq, now);
        osc.connect(gain);
        osc.start(now);
        osc.stop(now + 0.44);
    }
}

export function playCardSnap(): void {
    const ctx = getContext();
    if (!ctx) return;

    const now = ctx.currentTime;
    const duration = 0.055;
    const sampleCount = Math.floor(ctx.sampleRate * duration);
    const buffer = ctx.createBuffer(1, sampleCount, ctx.sampleRate);
    const data = buffer.getChannelData(0);

    for (let i = 0; i < sampleCount; i++) {
        data[i] = (Math.random() * 2 - 1) * Math.exp(-i / (sampleCount * 0.28));
    }

    const noise = ctx.createBufferSource();
    noise.buffer = buffer;

    const filter = ctx.createBiquadFilter();
    filter.type = 'bandpass';
    filter.frequency.setValueAtTime(1600, now);
    filter.Q.setValueAtTime(1.1, now);

    const gain = ctx.createGain();
    gain.gain.setValueAtTime(0.28, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + duration);

    noise.connect(filter);
    filter.connect(gain);
    gain.connect(ctx.destination);
    noise.start(now);

    const thump = ctx.createOscillator();
    const thumpGain = ctx.createGain();
    thump.type = 'sine';
    thump.frequency.setValueAtTime(220, now);
    thump.frequency.exponentialRampToValueAtTime(85, now + 0.045);
    thumpGain.gain.setValueAtTime(0.12, now);
    thumpGain.gain.exponentialRampToValueAtTime(0.001, now + 0.05);
    thump.connect(thumpGain);
    thumpGain.connect(ctx.destination);
    thump.start(now);
    thump.stop(now + 0.055);
}

export function playTurnChime(): void {
    const ctx = getContext();
    if (!ctx) return;

    const now = ctx.currentTime;
    const notes: Array<[number, number]> = [
        [523.25, 0],
        [659.25, 0.09],
    ];

    for (const [freq, delay] of notes) {
        const start = now + delay;
        const osc = ctx.createOscillator();
        const gain = ctx.createGain();

        osc.type = 'sine';
        osc.frequency.setValueAtTime(freq, start);

        gain.gain.setValueAtTime(0.001, start);
        gain.gain.linearRampToValueAtTime(0.14, start + 0.015);
        gain.gain.exponentialRampToValueAtTime(0.001, start + 0.28);

        osc.connect(gain);
        gain.connect(ctx.destination);
        osc.start(start);
        osc.stop(start + 0.3);
    }
}
