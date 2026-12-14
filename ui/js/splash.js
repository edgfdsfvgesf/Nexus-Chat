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

const ORB = 150; // radius
const GRAIN = 2; // size of one dot of the orb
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

const mix = (a, b, p) => a.map((v, i) => v + (b[i] - v) * p);
const smooth = (a, b, x) => {
  const p = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return p * p * (3 - 2 * p);
};
/* The body of the orb, from its top to its bottom. */
const BODY = [[70, 8, 30], [62, 14, 110], [52, 34, 140], [44, 62, 96], [62, 80, 66]];

/** The colour of the orb at one point, or null where the dots leave it dark. */
function shade(x, y, t, threshold) {
  const d = Math.hypot(x, y);
  if (d > 1) return null;
  // Wrapping the picture round a sphere.
  const depth = Math.sqrt(1 - d * d);
  // The bands lie at a slant.
  const u = (x * 0.91 - y * 0.42) / (depth + 0.6);
  const v = (x * 0.42 + y * 0.91) / (depth + 0.6);

  const level = Math.min(3.999, Math.max(0, (v + 0.75 + 0.2 * Math.sin(3 * u + t * 0.6)) * 2.7));
  let color = mix(BODY[Math.floor(level)], BODY[Math.floor(level) + 1], level % 1);

  // Two thin ribbons of light, each with a wider glow.
  const first = v + 0.3 + 0.2 * u - 0.09 * Math.sin(2.4 * u + t * 0.8);
  color = mix(color, [200, 30, 90], 0.75 * Math.exp(-((first * 9) ** 2)));
  color = mix(color, [255, 214, 214], Math.exp(-((first * 28) ** 2)));
  const second = v - 0.06 + 0.36 * u - 0.13 * Math.sin(3.2 * u - t);
  color = mix(color, [28, 70, 214], 0.8 * Math.exp(-((second * 5) ** 2)));
  color = mix(color, [60, 220, 215], 0.9 * Math.exp(-((second * 12) ** 2)));
  color = mix(color, [236, 255, 250], Math.exp(-((second * 34) ** 2)) * smooth(-0.6, 0.1, u));
  const third = second - 0.2 - 0.08 * Math.sin(4 * u + t * 1.4);
  color = mix(color, [50, 190, 170], 0.55 * Math.exp(-((third * 11) ** 2)));

  // A shadow that circles the orb and breaks it into dots.
  const turn = t * 0.7 + 1.9;
  const dark = smooth(0.05, 0.95, x * Math.cos(turn) + y * Math.sin(turn));
  if (threshold < dark) return null;
  if (threshold < 0.2 * smooth(0.82, 1, d)) return null;
  // A fine grain over everything, as in print.
  const grain = threshold < 0.3 ? 0.62 : 1;
  return color.map((c) => c * grain * (1 - 0.45 * dark));
}

/** Paints the orb into a small picture, one pixel for each dot. */
function orb(picture, t) {
  const { width, data } = picture;
  const half = width / 2;
  for (let py = 0; py < width; py++) {
    for (let px = 0; px < width; px++) {
      const at = (py * width + px) * 4;
      const color = shade((px + 0.5 - half) / half, (py + 0.5 - half) / half, t, BAYER[(py % 4) * 4 + (px % 4)]);
      data[at + 3] = color ? 255 : 0;
      if (!color) continue;
      [data[at], data[at + 1], data[at + 2]] = color;
    }
  }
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
        color: shape[0],
        late: random(n + 0.9) * 0.3,
      });
    }
  }
  return list;
}

const ease = (p) => (p < 0.5 ? 4 * p * p * p : 1 - (-2 * p + 2) ** 3 / 2);
const clamp = (p) => Math.min(1, Math.max(0, p));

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
  const small = document.createElement("canvas");
  small.width = small.height = (ORB * 2) / GRAIN;
  const paint = small.getContext("2d");
  const picture = paint.createImageData(small.width, small.height);
  const started = performance.now();
  let leaving = false;

  const leave = () => {
    if (leaving) return;
    leaving = true;
    removeEventListener("keydown", leave, true);
    root.animate([{ opacity: 1 }, { opacity: 0 }], { duration: TIMES.leave, fill: "forwards" }).onfinish = () => root.remove();
    canvas.animate([{ transform: "none" }, { transform: "scale(1.35)", filter: "blur(6px)" }], { duration: TIMES.leave, fill: "forwards", easing: "ease-in" });
  };
  root.addEventListener("click", leave);
  addEventListener("keydown", leave, true);

  const frame = (now) => {
    if (!root.isConnected) return;
    const ms = now - started;
    const t = ms / 1000;
    const gather = clamp((ms - TIMES.orb) / TIMES.gather);
    context.setTransform(scale, 0, 0, scale, (size / 2) * scale, (size / 2) * scale);
    context.clearRect(-size / 2, -size / 2, size, size);
    if (gather < 1) {
      orb(picture, t);
      paint.putImageData(picture, 0, 0);
      context.imageSmoothingEnabled = false;
      context.globalAlpha = clamp(ms / 350) * (1 - clamp(gather * 1.6));
      context.drawImage(small, -ORB, -ORB, ORB * 2, ORB * 2);
      context.globalAlpha = 1;
    }
    if (gather > 0) {
      for (const dot of dots) {
        const p = ease(clamp((gather - dot.late) / (1 - dot.late)));
        const swirl = (1 - p) * 1.6;
        const [fx, fy] = dot.from;
        const x = (fx * Math.cos(swirl) - fy * Math.sin(swirl)) * (1 - p) + dot.to[0] * p;
        const y = (fx * Math.sin(swirl) + fy * Math.cos(swirl)) * (1 - p) + dot.to[1] * p;
        // Each dot keeps the orb's colour where it left, then takes the mark's.
        dot.lit ??= shade(fx / ORB, fy / ORB, t, 1)?.map((c) => Math.min(255, c * 1.7)) ?? [120, 130, 200];
        context.fillStyle = p > 0.75 ? dot.color : `rgb(${dot.lit.join(" ")})`;
        context.globalAlpha = clamp(gather * 3);
        const grow = 2 + p * 2.1;
        context.fillRect(x, y, grow, grow);
      }
      context.globalAlpha = 1;
    }
    // The dots settle into the solid mark.
    const solid = clamp((ms - TIMES.orb - TIMES.gather) / 220);
    if (solid > 0) {
      context.globalAlpha = solid;
      for (const [color, points] of SHAPES) {
        context.fillStyle = color;
        context.beginPath();
        points.forEach(([x, y], i) => context[i ? "lineTo" : "moveTo"]((x - 32.5) * MARK + 2, (y - 32) * MARK + 2));
        context.fill();
      }
      context.globalAlpha = 1;
    }
    const line = note?.() ?? "";
    if (caption.textContent !== line) caption.textContent = line;
    // Stays while an update installs; the app restarts from under it.
    if (ms > TIMES.orb + TIMES.gather + TIMES.hold && (!line || ms > 30_000)) leave();
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
}
