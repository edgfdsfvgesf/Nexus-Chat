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

// Plays the app's sounds, as the settings allow. They are short recordings in
// ui/sounds; CREDITS.md there says where each came from.

import { S } from "./store.js";

const LOUDNESS = { quiet: 0.3, normal: 0.6, loud: 1 };

let context = null;
const buffers = new Map();
const loading = new Map();
const lastPlayed = new Map();

/* Browsers keep sound off until the person has touched the page once. */
function ready() {
  context ??= new AudioContext();
  if (context.state === "suspended") context.resume();
  return context;
}

/* Each sound is fetched and decoded once, the first time it is wanted. */
function load(name) {
  if (!loading.has(name)) {
    loading.set(name, fetch(`/sounds/${name}.ogg`)
      .then((response) => (response.ok ? response.arrayBuffer() : Promise.reject(response.status)))
      .then((bytes) => ready().decodeAudioData(bytes))
      .then((buffer) => {
        buffers.set(name, buffer);
        return buffer;
      })
      .catch(() => {
        loading.delete(name);
        return null;
      }));
  }
  return loading.get(name);
}

/* A mode can swap the sounds of messages for its own: name -> make(ctx, out, t). */
let replaced = null;

export function replaceSounds(table) {
  replaced = table;
}

/** Plays a sound made on the spot rather than fetched, as loud as the settings say. */
export function synthesize(name, make, delay = 0) {
  return S.data?.settings.notifications.sounds ? play(name, delay, make) : undefined;
}

function play(name, delay = 0, make = null) {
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
  const volume = audio.createGain();
  volume.gain.value = LOUDNESS[prefs.volume] ?? LOUDNESS.normal;
  volume.connect(audio.destination);
  if (make) {
    const length = make(audio, volume, audio.currentTime + delay);
    return {
      length,
      stop: (seconds = 0.25) => {
        volume.gain.setTargetAtTime(0, audio.currentTime, seconds / 4);
      },
    };
  }
  const asked = audio.currentTime;
  let source = null;
  let stopped = false;
  const start = (buffer) => {
    if (!buffer || stopped) return;
    source = audio.createBufferSource();
    source.buffer = buffer;
    source.connect(volume);
    // The start-up sound follows an animation, so if it had to be fetched
    // first it joins where it should be by now.
    const late = name === "intro" ? Math.max(0, audio.currentTime - asked) : 0;
    source.start(audio.currentTime + delay, late);
  };
  if (buffers.has(name)) start(buffers.get(name));
  else load(name).then(start);
  return {
    /** Fades the sound away. */
    stop: (seconds = 0.25) => {
      stopped = true;
      volume.gain.setTargetAtTime(0, audio.currentTime, seconds / 4);
      source?.stop(audio.currentTime + seconds);
    },
  };
}

/** Fetches a sound ahead of time, so that it starts when asked. */
export function prepare(name) {
  if (S.data?.settings.notifications.sounds) load(name);
}

/** A sound for something that happened: a message, an approval, a finished goal. */
export function chime(name) {
  // A finished goal arrives with the reply that finished it; let that play out.
  if (!S.data?.settings.notifications.sounds) return undefined;
  if (replaced?.[name]) return play(`era-${name}`, 0, replaced[name]);
  return play(name, name === "done" ? 0.3 : 0);
}

/** Ticks buttons and switches when click sounds are on. */
export function watchClicks() {
  addEventListener("keydown", ready, { once: true, capture: true });
  addEventListener("pointerdown", (event) => {
    ready();
    if (S.data?.settings.notifications.click_sounds && event.target.closest?.("button, .switch")) play("click");
  }, true);
}
