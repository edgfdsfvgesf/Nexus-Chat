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

// The start-up animation: a dithered iridescent orb whose light gathers into
// the Nexus mark, then opens onto the app. A click or a key skips it.

import { chime, prepare } from "./sound.js";
import { ORB, makeOrb, particles, drawDots, drawMark, smooth, clamp } from "./orb.js";

const GRAIN = 2; // size of one dot of the orb
const TIMES = { orb: 1500, gather: 950, hold: 420, leave: 420 };

const SETTLE = "cubic-bezier(.22, 1, .36, 1)";

/** Plays over the app. `note()` gives a line to show underneath, such as an update. */
export function splash(note) {
  const canvas = document.createElement("canvas");
  const caption = document.createElement("p");
  const root = document.createElement("div");
  root.className = "splash";
  root.setAttribute("aria-hidden", "true");
  root.append(canvas, caption);
  document.body.append(root);

  const scale = Math.min(2, window.devicePixelRatio || 1);
  const size = ORB * 2 + 40;
  canvas.width = canvas.height = size * scale;
  canvas.style.width = canvas.style.height = `${size}px`;
  const context = canvas.getContext("2d");
  const dots = particles();
  // Each dot of the orb covers a whole number of screen pixels, or they shimmer.
  const orb = makeOrb(Math.round((ORB * 2 * scale) / Math.max(2, Math.round(GRAIN * scale))));
  prepare("intro");
  prepare("open");
  let sound = null;
  let leaving = false;
  let last = null;
  let ms = 0;

  const leave = () => {
    if (leaving) return;
    leaving = true;
    removeEventListener("keydown", leave, true);
    // Skipped before the mark has formed: the music goes too. Otherwise its
    // last chord rings on into the app.
    if (ms < TIMES.orb + TIMES.gather) sound?.stop();
    chime("open");
    root.animate([{ opacity: 1 }, { opacity: 0 }], { duration: TIMES.leave, fill: "forwards", easing: "ease-in-out" }).onfinish = () => root.remove();
    canvas.animate([{ transform: "none" }, { transform: "scale(1.35)", filter: "blur(6px)" }], { duration: TIMES.leave, fill: "forwards", easing: "ease-in" });
    // The app comes forward to meet it.
    document.getElementById("app").animate([{ transform: "scale(.985)" }, { transform: "none" }], { duration: TIMES.leave + 120, easing: SETTLE });
  };
  root.addEventListener("click", leave);
  addEventListener("keydown", leave, true);

  const frame = (now) => {
    if (!root.isConnected) return;
    if (last === null) {
      if (!leaving) sound = chime("intro");
      canvas.animate([{ transform: "scale(.9)" }, { transform: "none" }], { duration: 900, easing: SETTLE });
    } else {
      // A slow frame holds the motion for a moment instead of jumping ahead.
      ms += Math.min(34, now - last);
    }
    last = now;
    const t = ms / 1000;
    const gather = clamp((ms - TIMES.orb) / TIMES.gather);
    context.setTransform(scale, 0, 0, scale, (size / 2) * scale, (size / 2) * scale);
    context.clearRect(-size / 2, -size / 2, size, size);
    // The dots settle into the solid mark.
    const solid = clamp((ms - TIMES.orb - TIMES.gather) / 260);
    if (gather < 1) {
      context.imageSmoothingEnabled = false;
      context.globalAlpha = smooth(0, 450, ms) * (1 - smooth(0, 0.65, gather));
      context.drawImage(orb(t), -ORB, -ORB, ORB * 2, ORB * 2);
    }
    if (gather > 0 && solid < 1) {
      context.globalAlpha = smooth(0, 0.35, gather) * (1 - smooth(0.4, 1, solid));
      drawDots(context, dots, gather, t);
    }
    if (solid > 0) {
      context.globalAlpha = smooth(0, 1, solid);
      drawMark(context);
    }
    context.globalAlpha = 1;
    const line = note?.() ?? "";
    if (caption.textContent !== line) caption.textContent = line;
    // Stays while an update installs; the app restarts from under it.
    if (ms > TIMES.orb + TIMES.gather + TIMES.hold && (!line || ms > 30_000)) leave();
    requestAnimationFrame(frame);
  };
  // The clock starts once the app underneath has been drawn.
  requestAnimationFrame(() => requestAnimationFrame(frame));
}
