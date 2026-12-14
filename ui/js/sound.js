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

// Plays the app's sounds, as the settings allow.

import { render, RATE } from "./tones.js";
import { S } from "./store.js";

const LOUDNESS = { quiet: 0.3, normal: 0.6, loud: 1 };

let context = null;
const buffers = new Map();
const lastPlayed = new Map();

/* Browsers keep sound off until the person has touched the page once. */
function ready() {
  context ??= new AudioContext();
  if (context.state === "suspended") context.resume();
  return context;
}

function bufferFor(name) {
  if (!buffers.has(name)) {
    const samples = render(name);
    const buffer = ready().createBuffer(1, samples.length, RATE);
    buffer.copyToChannel(samples, 0);
    buffers.set(name, buffer);
  }
  return buffers.get(name);
}

function play(name, delay = 0) {
  const prefs = S.data?.settings.notifications;
  if (!prefs) return;
  // Several messages at once should make one sound, not a pile of them.
  const now = performance.now();
  if (now - (lastPlayed.get(name) ?? -1000) < (name === "click" ? 40 : 300)) return;
  lastPlayed.set(name, now);

  const audio = ready();
  // A plain browser holds sound back until a click or a key, and a held sound
  // would play late. The desktop app lets it play at once.
  if (audio.state !== "running" && !navigator.userActivation?.hasBeenActive) return;
  const source = audio.createBufferSource();
  const volume = audio.createGain();
  source.buffer = bufferFor(name);
  volume.gain.value = LOUDNESS[prefs.volume] ?? LOUDNESS.normal;
  source.connect(volume).connect(audio.destination);
  source.start(audio.currentTime + delay);
  return {
    /** Fades the sound away. */
    stop: (seconds = 0.25) => {
      volume.gain.setTargetAtTime(0, audio.currentTime, seconds / 4);
      source.stop(audio.currentTime + seconds);
    },
  };
}

/** Builds a sound ahead of time, so that building it cannot delay a frame. */
export function prepare(name) {
  if (S.data?.settings.notifications.sounds) bufferFor(name);
}

/** A sound for something that happened: a message, an approval, a finished goal. */
export function chime(name) {
  // A finished goal arrives with the reply that finished it; let that play out.
  return S.data?.settings.notifications.sounds ? play(name, name === "done" ? 0.3 : 0) : undefined;
}

/** Ticks buttons and switches when click sounds are on. */
export function watchClicks() {
  addEventListener("keydown", ready, { once: true, capture: true });
  addEventListener("pointerdown", (event) => {
    ready();
    if (S.data?.settings.notifications.click_sounds && event.target.closest?.("button, .switch")) play("click");
  }, true);
}
