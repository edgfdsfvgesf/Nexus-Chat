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

const ORB = 150; // radius
const GRAIN = 2; // size of one dot of the orb
const SOFT = 0.12; // how gradually a dot fades in and out
const MARK = 3.4; // size of one unit of the 64-unit logo
const TIMES = { orb: 1500, gather: 950, hold: 420, leave: 420 };

/* The mark, as in brand/nexus-mark.svg. */
const SHAPES = [
  ["#b1faed", [[7, 50], [7, 22], [18, 11], [18, 39]]],
  ["#aa93ff", [[18, 11], [27, 11], [47, 36], [47, 53], [39, 53], [18, 27]]],
  ["#77dcd3", [[47, 53], [47, 24], [58, 13], [58, 42]]],
];

const inside = (x, y, points) => points.reduce((hit, [ax, ay], i) => {
  const [bx, by] = points[(i + points.length - 1) % points.length];
  return (ay > y) !== (by > y) && x < ((bx - ax) * (y - ay)) / (by - ay) + ax ? !hit : hit;
}, false);

const random = (seed) => {
  const n = Math.sin(seed * 91.73) * 43758.5453;
  return n - Math.floor(n);
};

/* The 4 by 4 pattern that turns shades into dots. */
const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5].map((v) => (v + 0.5) / 16);

const clamp = (p) => Math.min(1, Math.max(0, p));
const smooth = (a, b, x) => {
  const p = clamp((x - a) / (b - a));
  return p * p * (3 - 2 * p);
};
const glow = (x) => (x * x < 9 ? Math.exp(-x * x) : 0);

/* The body of the orb, from its top to its bottom. */
const BODY = [[70, 8, 30], [62, 14, 110], [52, 34, 140], [44, 62, 96], [62, 80, 66]];

/* The colour being mixed. Shared, so that drawing a frame allocates nothing. */
let red = 0;
let green = 0;
let blue = 0;

function toward(r, g, b, amount) {
  red += (r - red) * amount;
  green += (g - green) * amount;
  blue += (b - blue) * amount;
}

/** Mixes the colour of the orb at one point. The s arguments are the moving
    waves there: sin(3u + .6t), sin(2.4u + .8t), sin(3.2u - t), sin(4u + 1.4t). */
function tint(u, v, s1, s2, s3, s4) {
  const level = Math.min(3.999, Math.max(0, (v + 0.75 + 0.2 * s1) * 2.7));
  const band = level | 0;
  const [from, to] = [BODY[band], BODY[band + 1]];
  [red, green, blue] = from;
  toward(to[0], to[1], to[2], level - band);

  // Two thin ribbons of light, each with a wider glow.
  const first = v + 0.3 + 0.2 * u - 0.09 * s2;
  toward(200, 30, 90, 0.75 * glow(first * 9));
  toward(255, 214, 214, glow(first * 28));
  const second = v - 0.06 + 0.36 * u - 0.13 * s3;
  toward(28, 70, 214, 0.8 * glow(second * 5));
  toward(60, 220, 215, 0.9 * glow(second * 12));
  toward(236, 255, 250, glow(second * 34) * smooth(-0.6, 0.1, u));
  const third = second - 0.2 - 0.08 * s4;
  toward(50, 190, 170, 0.55 * glow(third * 11));
}

/* Wraps the flat picture round a sphere, with its bands at a slant. */
function wrap(x, y) {
  const depth = Math.sqrt(Math.max(0, 1 - x * x - y * y));
  return [(x * 0.91 - y * 0.42) / (depth + 0.6), (x * 0.42 + y * 0.91) / (depth + 0.6)];
}

/** The colour of one point of the orb, for a dot that is leaving it. */
function colourAt(x, y, t) {
  const [u, v] = wrap(x, y);
  tint(u, v, Math.sin(3 * u + 0.6 * t), Math.sin(2.4 * u + 0.8 * t), Math.sin(3.2 * u - t), Math.sin(4 * u + 1.4 * t));
  return [red, green, blue].map((c) => Math.min(255, c * 1.7));
}

/** The orb as a small picture, one pixel for each dot. What does not change
    from frame to frame is worked out once. */
function makeOrb(count) {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = count;
  const context = canvas.getContext("2d");
  const picture = context.createImageData(count, count);
  const { data } = picture;
  const pixels = [];
  const half = count / 2;
  for (let py = 0; py < count; py++) {
    for (let px = 0; px < count; px++) {
      const x = (px + 0.5 - half) / half;
      const y = (py + 0.5 - half) / half;
      const d = Math.hypot(x, y);
      if (d > 1) continue;
      const [u, v] = wrap(x, y);
      pixels.push({
        at: (py * count + px) * 4, x, y, u, v,
        threshold: BAYER[(py % 4) * 4 + (px % 4)],
        rim: 0.2 * smooth(0.82, 1, d),
        waves: [3, 2.4, 3.2, 4].flatMap((k) => [Math.sin(k * u), Math.cos(k * u)]),
      });
    }
  }

  return (t) => {
    // A shadow that circles the orb and breaks it into dots.
    const turn = t * 0.7 + 1.9;
    const [tx, ty] = [Math.cos(turn), Math.sin(turn)];
    // sin(ku + wt) from the parts, so no pixel needs a sine of its own.
    const [a, b, c, d] = [0.6 * t, 0.8 * t, -t, 1.4 * t].map((w) => [Math.cos(w), Math.sin(w)]);
    for (const p of pixels) {
      const dark = smooth(0.05, 0.95, p.x * tx + p.y * ty);
      const show = clamp((p.threshold - Math.max(dark, p.rim)) / SOFT + 1);
      data[p.at + 3] = show * 255;
      if (!show) continue;
      const w = p.waves;
      tint(p.u, p.v,
        w[0] * a[0] + w[1] * a[1], w[2] * b[0] + w[3] * b[1],
        w[4] * c[0] + w[5] * c[1], w[6] * d[0] + w[7] * d[1]);
      // A fine grain over everything, as in print.
      const depth = (p.threshold < 0.3 ? 0.62 : 1) * (1 - 0.45 * dark);
      data[p.at] = red * depth;
      data[p.at + 1] = green * depth;
      data[p.at + 2] = blue * depth;
    }
    context.putImageData(picture, 0, 0);
    return canvas;
  };
}

/** One particle per dot of the finished mark, each with a start inside the orb. */
function particles() {
  const list = [];
  const step = 4 / MARK;
  for (let y = 11; y < 53; y += step) {
    for (let x = 7; x < 58; x += step) {
      const shape = SHAPES.find(([, points]) => inside(x + step / 2, y + step / 2, points));
      if (!shape) continue;
      const n = list.length;
      const angle = random(n) * Math.PI * 2;
      const reach = Math.sqrt(random(n + 0.5)) * ORB * 0.95;
      list.push({
        to: [(x - 32.5) * MARK, (y - 32) * MARK],
        from: [Math.cos(angle) * reach, Math.sin(angle) * reach],
        color: [1, 3, 5].map((i) => parseInt(shape[0].slice(i, i + 2), 16)),
        late: random(n + 0.9) * 0.3,
      });
    }
  }
  return list;
}

const ease = (p) => (p < 0.5 ? 4 * p * p * p : 1 - (-2 * p + 2) ** 3 / 2);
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
      for (const dot of dots) {
        const p = ease(clamp((gather - dot.late) / (1 - dot.late)));
        const swirl = (1 - p) * 1.6;
        const [fx, fy] = dot.from;
        const x = (fx * Math.cos(swirl) - fy * Math.sin(swirl)) * (1 - p) + dot.to[0] * p;
        const y = (fx * Math.sin(swirl) + fy * Math.cos(swirl)) * (1 - p) + dot.to[1] * p;
        // Each dot leaves with the orb's colour and turns into the mark's.
        dot.lit ??= colourAt(fx / ORB, fy / ORB, t);
        const change = smooth(0.35, 0.95, p);
        context.fillStyle = `rgb(${dot.lit.map((c, i) => c + (dot.color[i] - c) * change).join(" ")})`;
        const grow = 2 + p * 2.1;
        context.fillRect(x, y, grow, grow);
      }
    }
    if (solid > 0) {
      context.globalAlpha = smooth(0, 1, solid);
      for (const [color, points] of SHAPES) {
        context.fillStyle = color;
        context.beginPath();
        points.forEach(([x, y], i) => context[i ? "lineTo" : "moveTo"]((x - 32.5) * MARK, (y - 32) * MARK));
        context.fill();
      }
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
