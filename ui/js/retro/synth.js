//  _____                                                                  _____
// ( ___ )                                                                ( ___ )
//  |   |~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~|   |
//  |   |      ***** *     **                                              |   |
//  |   |   ******  **    **** *                                           |   |
//  |   |  **   *  * **    ****                                            |   |
//  |   | *    *  *  **    * *                                             |   |
//  |   |     *  *    **   *           ***    ***  **   ****       ****    |   |
//  |   |    ** **    **   *    ***   * ***  **** * **    ***  *  * **** * |   |
//  |   |    ** **     **  *   * ***     *** *****  **     ****  **  ****  |   |
//  |   |    ** **     **  *  *   ***     ***  **   **      **  ****       |   |
//  |   |    ** **      ** * **    ***     ***      **      **    ***      |   |
//  |   |    ** **      ** * ********     * ***     **      **      ***    |   |
//  |   |    *  **       *** *******     *   ***    **      **        ***  |   |
//  |   |       *        *** **         *     ***   **      **   ****  **  |   |
//  |   |   ****          ** ****    * *       *** * ******* ** * **** *   |   |
//  |   |  *  *****           ******* *         ***   *****   **   ****    |   |
//  |   | *     **             *****                                       |   |
//  |   | *                                                                |   |
//  |   |  **                                                              |   |
//  |___|~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~|___|
// (_____)                                                                (_____)
//                                 Put your AIs in the same room

// The sounds of Nexus 96, made from oscillators and noise. Nothing is recorded.
//
// Each function schedules its sound on any audio context, starting at `t`, and
// returns how long it lasts. A page plays them live; a test renders them to a
// file with an OfflineAudioContext and listens to the numbers.

/* A small seeded generator, so a sound is the same every time. */
function seeded(seed) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) | 0;
    let n = Math.imul(state ^ (state >>> 15), 1 | state);
    n ^= n + Math.imul(n ^ (n >>> 7), 61 | n);
    return ((n ^ (n >>> 14)) >>> 0) / 4294967296;
  };
}

const noises = new WeakMap();

function noise(ctx, seed) {
  const cache = noises.get(ctx) ?? new Map();
  noises.set(ctx, cache);
  if (!cache.has(seed)) {
    const rand = seeded(seed);
    const buffer = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * 3), ctx.sampleRate);
    const data = buffer.getChannelData(0);
    for (let i = 0; i < data.length; i++) data[i] = rand() * 2 - 1;
    cache.set(seed, buffer);
  }
  return cache.get(seed);
}

/* A gain that rises, holds and falls. */
function envelope(ctx, t, length, peak, attack, release) {
  const gain = ctx.createGain();
  gain.gain.setValueAtTime(0, t);
  gain.gain.linearRampToValueAtTime(peak, t + attack);
  gain.gain.setValueAtTime(peak, Math.max(t + attack, t + length - release));
  gain.gain.linearRampToValueAtTime(0, t + length);
  return gain;
}

/** A burst of filtered noise. */
function hiss(ctx, out, t, length, { gain, type = "bandpass", freq, to = freq, q = 1, seed = 1, attack = 0.004, release = 0.01 }) {
  const source = ctx.createBufferSource();
  source.buffer = noise(ctx, seed);
  source.loop = true;
  const filter = ctx.createBiquadFilter();
  filter.type = type;
  filter.Q.value = q;
  filter.frequency.setValueAtTime(freq, t);
  if (to !== freq) filter.frequency.exponentialRampToValueAtTime(to, t + length);
  const env = envelope(ctx, t, length, gain, attack, release);
  source.connect(filter).connect(env).connect(out);
  source.start(t, (seed * 0.37) % 1.5);
  source.stop(t + length + 0.02);
}

/** A steady or gliding tone. */
function tone(ctx, out, t, length, freq, gain, { type = "sine", to = freq, attack = 0.004, release = 0.012 } = {}) {
  const osc = ctx.createOscillator();
  osc.type = type;
  osc.frequency.setValueAtTime(freq, t);
  if (to !== freq) osc.frequency.exponentialRampToValueAtTime(to, t + length);
  const env = envelope(ctx, t, length, gain, attack, release);
  osc.connect(env).connect(out);
  osc.start(t);
  osc.stop(t + length + 0.02);
}

/** An oscillator whose pitch and loudness follow lists of values. */
function wander(ctx, out, t, length, pitches, loudness, { type = "sawtooth", filter: [center, q] = [1000, 4] }) {
  const osc = ctx.createOscillator();
  osc.type = type;
  osc.frequency.setValueCurveAtTime(Float32Array.from(pitches), t, length);
  const band = ctx.createBiquadFilter();
  band.type = "bandpass";
  band.frequency.value = center;
  band.Q.value = q;
  const gain = ctx.createGain();
  gain.gain.setValueAtTime(0, t);
  gain.gain.setValueCurveAtTime(Float32Array.from(loudness), t, length);
  osc.connect(band).connect(gain).connect(out);
  osc.start(t);
  osc.stop(t + length + 0.02);
}

/* Short sounds sit quietly beside long ones, so each is lifted to match. */
function louder(ctx, out, factor) {
  const gain = ctx.createGain();
  gain.gain.value = factor;
  gain.connect(out);
  return gain;
}

const DIGITS = {
  0: [941, 1336], 1: [697, 1209], 5: [770, 1336], 6: [770, 1477], 9: [852, 1477],
};

/** What the screen says, and when. Seconds from the start. */
export const DIAL_STEPS = [
  { at: 0.2, text: "Dialing 555-0196", log: "ATDT5550196" },
  { at: 2.4, text: "Waiting for the other side", log: "RING" },
  { at: 3.8, text: "Agreeing on a speed", log: "CARRIER 28800" },
  { at: 6.0, text: "Checking your name and password", log: "PROTOCOL: LAPM" },
  { at: 8.4, text: "Joining the room", log: "CONNECT 28800/ARQ/V34/LAPM" },
];
export const DIAL_LENGTH = 10.8;

/** Pick up, dial, answer, squeal, settle. About ten seconds. */
export function dialUp(ctx, out, t = 0) {
  const rand = seeded(96);
  out = louder(ctx, out, 1.8);

  hiss(ctx, out, t, 0.03, { gain: 0.25, type: "highpass", freq: 2500, seed: 3 });
  for (const freq of [350, 440]) tone(ctx, out, t + 0.2, 0.8, freq, 0.07);

  let at = t + 1.2;
  for (const digit of "5550196") {
    for (const freq of DIGITS[digit]) tone(ctx, out, at, 0.085, freq, 0.09);
    at += 0.17;
  }

  // A quiet line while the other side picks up.
  hiss(ctx, out, at, 1.35, { gain: 0.012, type: "lowpass", freq: 1400, seed: 5, attack: 0.1, release: 0.2 });
  hiss(ctx, out, at + 0.5, 0.025, { gain: 0.12, type: "highpass", freq: 1800, seed: 7 });

  // The answer, then a short exchange of chirps.
  at += 1.4;
  tone(ctx, out, at, 0.9, 2100, 0.1, { attack: 0.03, release: 0.05 });
  at += 1.0;
  const chirps = [1300, 1650, 980, 1180];
  for (let i = 0; i < 12; i++) tone(ctx, out, at + i * 0.08, 0.055, chirps[i % 4], 0.08, { type: "triangle" });
  at += 1.0;

  // Training: tones that step too fast to follow.
  for (let i = 0; i < 46; i++) {
    const freq = 500 + Math.floor(rand() * 12) * 210;
    const step = at + i * 0.052;
    tone(ctx, out, step, 0.05, freq, 0.05, { type: "square", attack: 0.002, release: 0.006 });
    hiss(ctx, out, step, 0.05, { gain: 0.05, freq: freq * 1.3, q: 3, seed: 11 + i, attack: 0.002, release: 0.006 });
  }
  at += 2.5;

  // The long squeal: a pitch wandering upward under a rising wash of noise.
  const points = 240;
  const length = 2.4;
  const pitches = [];
  const loudness = [];
  let drift = 0;
  for (let i = 0; i < points; i++) {
    const k = i / (points - 1);
    drift = drift * 0.85 + (rand() - 0.5) * 140;
    pitches.push(1500 + 1300 * k + drift + Math.sin(k * 40) * 90);
    loudness.push(0.045 + 0.09 * Math.sin(Math.PI * Math.min(1, k * 1.15)) * (0.8 + 0.2 * rand()));
  }
  wander(ctx, out, at, length, pitches, loudness, { filter: [2300, 0.9] });
  wander(ctx, out, at, length, pitches.map((f) => f * 0.5), loudness.map((g) => g * 0.7), { type: "triangle", filter: [1200, 1.2] });
  hiss(ctx, out, at, length, { gain: 0.1, freq: 1800, to: 2800, q: 0.8, seed: 13, attack: 0.4, release: 0.3 });
  at += length;

  // It lets go: a last rush of static, then a blip and silence.
  hiss(ctx, out, at, 0.9, { gain: 0.09, type: "lowpass", freq: 5000, to: 700, seed: 17, attack: 0.02, release: 0.5 });
  tone(ctx, out, at + 0.95, 0.05, 1800, 0.07);
  return DIAL_LENGTH;
}

/** A soft two-note rise: the line is up. */
export function connected(ctx, out, t = 0) {
  out = louder(ctx, out, 1.5);
  for (const [freq, delay] of [[659.3, 0], [987.8, 0.2]]) {
    tone(ctx, out, t + delay, 0.9, freq, 0.12, { attack: 0.006, release: 0.85 });
    tone(ctx, out, t + delay, 0.5, freq * 2, 0.03, { attack: 0.006, release: 0.45 });
  }
  return 1.1;
}

/* One stick-slip creak: pitch and loudness jump about like a hinge under load. */
function creak(ctx, out, t, length, from, to, peak, seed) {
  const rand = seeded(seed);
  const points = Math.round(length * 90);
  const pitches = [];
  const loudness = [];
  let slip = 0.6;
  for (let i = 0; i < points; i++) {
    const k = i / (points - 1);
    if (i % 4 === 0) slip = 0.25 + rand() * 0.75;
    pitches.push(from + (to - from) * k + (rand() - 0.5) * 28 * slip);
    const shape = Math.sin(Math.PI * k) ** 0.8;
    loudness.push(peak * shape * slip);
  }
  wander(ctx, out, t, length, pitches, loudness, { filter: [from * 9, 5] });
  wander(ctx, out, t, length, pitches.map((f) => f * 2.02), loudness.map((g) => g * 0.35), { type: "square", filter: [from * 14, 3] });
}

/** A latch lifting: two small clicks. */
function latch(ctx, out, t, gain) {
  hiss(ctx, out, t, 0.012, { gain, type: "highpass", freq: 1800, seed: 21, attack: 0.001, release: 0.006 });
  tone(ctx, out, t, 0.008, 1400, gain * 0.5, { type: "triangle", attack: 0.001, release: 0.004 });
  hiss(ctx, out, t + 0.045, 0.01, { gain: gain * 0.6, type: "highpass", freq: 2400, seed: 23, attack: 0.001, release: 0.005 });
}

/** Someone comes in: the latch, a slow creak, the door resting against the wall. */
export function doorOpen(ctx, out, t = 0) {
  out = louder(ctx, out, 1.8);
  latch(ctx, out, t, 0.22);
  creak(ctx, out, t + 0.12, 0.72, 92, 168, 0.5, 31);
  tone(ctx, out, t + 0.86, 0.16, 85, 0.1, { to: 52, release: 0.14 });
  hiss(ctx, out, t + 0.86, 0.09, { gain: 0.08, type: "lowpass", freq: 400, seed: 41, release: 0.07 });
  return 1.1;
}

/** Someone leaves: a quicker creak, the thud of the door, the latch catching. */
export function doorClose(ctx, out, t = 0) {
  creak(ctx, out, t, 0.46, 160, 96, 0.38, 37);
  tone(ctx, out, t + 0.46, 0.3, 120, 0.34, { to: 42, release: 0.28 });
  hiss(ctx, out, t + 0.46, 0.14, { gain: 0.26, type: "lowpass", freq: 600, to: 200, seed: 43, release: 0.12 });
  latch(ctx, out, t + 0.52, 0.18);
  return 0.9;
}

/** Someone answers: two light knocks. */
export function knock(ctx, out, t = 0) {
  out = louder(ctx, out, 1.6);
  for (const delay of [0, 0.12]) {
    tone(ctx, out, t + delay, 0.07, 240, 0.22, { to: 130, attack: 0.001, release: 0.06 });
    hiss(ctx, out, t + delay, 0.04, { gain: 0.12, type: "lowpass", freq: 1200, seed: 51, attack: 0.001, release: 0.03 });
  }
  return 0.3;
}

/** A message leaves: a short slide of air. */
export function slide(ctx, out, t = 0) {
  out = louder(ctx, out, 3);
  hiss(ctx, out, t, 0.11, { gain: 0.1, freq: 3200, to: 900, q: 1.4, seed: 61, attack: 0.01, release: 0.08 });
  return 0.15;
}

/** Going back to the present: three notes stepping down. */
export function shutdown(ctx, out, t = 0) {
  out = louder(ctx, out, 1.4);
  [[440, 0], [330, 0.28], [220, 0.56]].forEach(([freq, delay]) => {
    tone(ctx, out, t + delay, 0.7, freq, 0.11, { attack: 0.01, release: 0.65 });
    tone(ctx, out, t + delay, 0.4, freq * 2, 0.025, { attack: 0.01, release: 0.35 });
  });
  return 1.4;
}
