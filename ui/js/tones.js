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

// The app's sounds, built from a few sine notes so there are no audio files to
// ship. Plain numbers in, samples out: nothing here needs a browser.

export const RATE = 48000;

/* One note: a rise (quick unless said), a long fall, and a brighter edge that
   fades first, which keeps it from sounding like a test tone. */
function note({ at = 0, pitch, to = pitch, decay, level, edge = 0.18, rise = 0.004 }) {
  return { at, pitch, to, decay, level, edge, rise };
}

const SOUNDS = {
  // The start-up animation, note for note: a low swell under the orb, five
  // steps up while the dots gather, then a chord as the mark settles.
  intro: [
    note({ pitch: 130.8, rise: 1.3, decay: 0.45, level: 0.16, edge: 0.05 }),
    note({ pitch: 196, rise: 1.4, decay: 0.4, level: 0.11, edge: 0.05 }),
    ...[523.3, 659.3, 784, 987.8, 1174.7].map((pitch, i) => note({ at: 1.5 + i * 0.17, pitch, rise: 0.03, decay: 0.12, level: 0.085 + i * 0.012, edge: 0.06 })),
    note({ at: 2.42, pitch: 130.8, rise: 0.02, decay: 0.3, level: 0.2 }),
    note({ at: 2.42, pitch: 523.3, rise: 0.02, decay: 0.32, level: 0.15 }),
    note({ at: 2.44, pitch: 784, rise: 0.02, decay: 0.34, level: 0.13 }),
    note({ at: 2.46, pitch: 1318.5, rise: 0.02, decay: 0.36, level: 0.09 }),
  ],
  // The app opening.
  open: [
    note({ pitch: 280, to: 1040, rise: 0.09, decay: 0.09, level: 0.11, edge: 0 }),
    note({ at: 0.06, pitch: 1568, rise: 0.04, decay: 0.14, level: 0.05, edge: 0 }),
  ],
  // Your message left.
  send: [note({ pitch: 430, to: 690, decay: 0.05, level: 0.32, edge: 0.08 })],
  // An AI answered.
  reply: [
    note({ pitch: 659.3, decay: 0.11, level: 0.3 }),
    note({ at: 0.085, pitch: 987.8, decay: 0.16, level: 0.24 }),
  ],
  // Something is waiting for your yes.
  approval: [
    note({ pitch: 784, decay: 0.16, level: 0.36 }),
    note({ at: 0.12, pitch: 987.8, decay: 0.16, level: 0.36 }),
    note({ at: 0.24, pitch: 1174.7, decay: 0.34, level: 0.4 }),
  ],
  // The goal is finished.
  done: [
    note({ pitch: 523.3, decay: 0.2, level: 0.26 }),
    note({ at: 0.075, pitch: 659.3, decay: 0.22, level: 0.26 }),
    note({ at: 0.15, pitch: 784, decay: 0.26, level: 0.26 }),
    note({ at: 0.225, pitch: 1046.5, decay: 0.45, level: 0.28 }),
  ],
  // An AI went quiet.
  dropped: [
    note({ pitch: 392, decay: 0.14, level: 0.3 }),
    note({ at: 0.14, pitch: 293.7, decay: 0.22, level: 0.3 }),
  ],
  // A button or switch.
  click: [note({ pitch: 1650, to: 1100, decay: 0.007, level: 0.22, edge: 0 })],
};

export const NAMES = Object.keys(SOUNDS);

/** The samples of one sound, between -1 and 1. */
export function render(name) {
  const notes = SOUNDS[name];
  // Six decay times after its peak, a note can no longer be heard.
  const seconds = Math.max(...notes.map((n) => n.at + n.rise + n.decay * 6));
  const out = new Float32Array(Math.ceil(seconds * RATE));
  for (const { at, pitch, to, decay, level, edge, rise } of notes) {
    const first = Math.round(at * RATE);
    const length = Math.min(out.length - first, Math.ceil((rise + decay * 7) * RATE));
    // Both falls are multiplied down sample by sample, which is far quicker
    // than working out an exponential each time.
    const step = Math.exp(-1 / (decay * RATE));
    // A slow note holds off its fall until it has arrived.
    const hold = Math.round((rise - 0.004) * RATE);
    let glide = 1;
    let fall = 1;
    let phase = 0;
    for (let i = 0; i < length; i++) {
      phase += (2 * Math.PI * (to + (pitch - to) * glide)) / RATE;
      const wave = Math.sin(phase);
      // The third harmonic, got from the wave itself.
      const bright = wave * (3 - 4 * wave * wave);
      out[first + i] += level * Math.min(1, i / (rise * RATE)) * (fall * wave + edge * fall * fall * fall * bright);
      glide *= step;
      if (i >= hold) fall *= step;
    }
  }
  // End on silence, so nothing clicks.
  const tail = Math.min(out.length, RATE / 200);
  for (let i = 0; i < tail; i++) out[out.length - 1 - i] *= i / tail;
  return out;
}
