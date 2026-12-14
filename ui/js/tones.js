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

/* One struck note: a quick rise, a long fall, and a brighter edge that fades
   first, which keeps it from sounding like a test tone. */
function note({ at = 0, pitch, to = pitch, decay, level, edge = 0.18 }) {
  return { at, pitch, to, decay, level, edge };
}

const SOUNDS = {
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
  // Six decay times is where a note can no longer be heard.
  const seconds = Math.max(...notes.map((n) => n.at + n.decay * 6));
  const out = new Float32Array(Math.ceil(seconds * RATE));
  for (const { at, pitch, to, decay, level, edge } of notes) {
    const first = Math.round(at * RATE);
    let phase = 0;
    for (let i = 0; first + i < out.length; i++) {
      const t = i / RATE;
      phase += (2 * Math.PI * (to + (pitch - to) * Math.exp(-t / decay))) / RATE;
      const rise = Math.min(1, t / 0.004);
      out[first + i] += level * rise * (Math.exp(-t / decay) * Math.sin(phase) + edge * Math.exp((-3 * t) / decay) * Math.sin(3 * phase));
    }
  }
  // End on silence, so nothing clicks.
  const tail = Math.min(out.length, RATE / 200);
  for (let i = 0; i < tail; i++) out[out.length - 1 - i] *= i / tail;
  return out;
}
