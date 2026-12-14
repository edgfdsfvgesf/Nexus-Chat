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

// The orb of light and the mark it gathers into. Used by the start-up
// animation and by the website.

export const ORB = 150; // radius
const SOFT = 0.12; // how gradually a dot fades in and out
const MARK = 3.5; // size of one unit of the 48-unit mark

/* The mark, as in brand/nexus-mark.svg: two folded strips of steel, each shaded
   from one point to another. */
const SHAPES = [
  {
    points: [[0, 46], [0, 11], [11, 0], [17, 0], [31, 19], [22, 27], [12, 14.17], [12, 35]],
    shade: { from: [0, 0], to: [30, 40], light: "#d5dbe2", dark: "#87949f" },
  },
  {
    points: [[48, 0], [48, 37], [37, 48], [31, 48], [21, 34], [30, 26], [36, 35], [36, 12]],
    shade: { from: [26, 8], to: [48, 44], light: "#7e8c9a", dark: "#445364" },
  },
];
const RIM = "rgb(170 182 194 / .55)";
/* Which way each strip sits when the two are held apart. */
const AWAY = [-1, 1];

const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));

/* The colour of a shape's shading at one point of it. */
function shadeAt({ from, to, light, dark }, x, y) {
  const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
  const along = clamp(((x - from[0]) * dx + (y - from[1]) * dy) / (dx * dx + dy * dy));
  const end = rgb(dark);
  return rgb(light).map((c, i) => c + (end[i] - c) * along);
}

/* Mark units to canvas units, with the mark's middle on the origin. */
const place = ([x, y]) => [(x - 24) * MARK, (y - 24) * MARK];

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

export const clamp = (p) => Math.min(1, Math.max(0, p));
export const smooth = (a, b, x) => {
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
export function makeOrb(count) {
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

  // `turn` is where the shadow sits. Left alone it circles the orb.
  return (t, turn = t * 0.7 + 1.9) => {
    // The shadow breaks the orb into dots.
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
export function particles() {
  const list = [];
  const step = 4 / MARK;
  for (let y = 0; y < 48; y += step) {
    for (let x = 0; x < 48; x += step) {
      const part = SHAPES.findIndex(({ points }) => inside(x + step / 2, y + step / 2, points));
      if (part < 0) continue;
      const shape = SHAPES[part];
      const n = list.length;
      const angle = random(n) * Math.PI * 2;
      const reach = Math.sqrt(random(n + 0.5)) * ORB * 0.95;
      list.push({
        part,
        to: place([x, y]),
        from: [Math.cos(angle) * reach, Math.sin(angle) * reach],
        color: shadeAt(shape.shade, x + step / 2, y + step / 2),
        late: random(n + 0.9) * 0.3,
      });
    }
  }
  return list;
}


const ease = (p) => (p < 0.5 ? 4 * p * p * p : 1 - (-2 * p + 2) ** 3 / 2);

/** The dots on their way from the orb to the mark, `gather` of the way there.
    The context's origin is the centre of the orb. `apart` leaves that much
    room between the two strips. */
export function drawDots(context, dots, gather, t, apart = 0) {
  for (const dot of dots) {
    const p = ease(clamp((gather - dot.late) / (1 - dot.late)));
    const swirl = (1 - p) * 1.6;
    const [fx, fy] = dot.from;
    const shift = AWAY[dot.part] * apart;
    const x = (fx * Math.cos(swirl) - fy * Math.sin(swirl)) * (1 - p) + (dot.to[0] + shift) * p;
    const y = (fx * Math.sin(swirl) + fy * Math.cos(swirl)) * (1 - p) + (dot.to[1] + shift) * p;
    // Each dot leaves with the orb's colour and turns into the mark's.
    dot.lit ??= colourAt(fx / ORB, fy / ORB, t);
    const change = smooth(0.35, 0.95, p);
    context.fillStyle = `rgb(${dot.lit.map((c, i) => c + (dot.color[i] - c) * change).join(" ")})`;
    const grow = 2 + p * 2.1;
    context.fillRect(x, y, grow, grow);
  }
}

function trace(context, points, shift) {
  context.beginPath();
  points.forEach((point, i) => {
    const [x, y] = place(point);
    context[i ? "lineTo" : "moveTo"](x + shift, y + shift);
  });
  context.closePath();
}

/** The finished mark, solid, where the dots come to rest. `shine` from 0 to 1
    carries a band of light across the steel. */
export function drawMark(context, apart = 0, shine = 0) {
  context.lineWidth = 0.6 * MARK;
  context.lineJoin = "round";
  context.strokeStyle = RIM;
  SHAPES.forEach(({ points, shade }, part) => {
    const shift = AWAY[part] * apart;
    const [fx, fy] = place(shade.from);
    const [tx, ty] = place(shade.to);
    const fill = context.createLinearGradient(fx + shift, fy + shift, tx + shift, ty + shift);
    fill.addColorStop(0, shade.light);
    fill.addColorStop(1, shade.dark);
    context.fillStyle = fill;
    trace(context, points, shift);
    context.fill();
    context.stroke();
    if (shine <= 0 || shine >= 1) return;
    const at = -130 + 260 * shine;
    const light = context.createLinearGradient(at - 34, at - 34, at + 34, at + 34);
    light.addColorStop(0, "rgb(255 255 255 / 0)");
    light.addColorStop(0.5, "rgb(255 255 255 / .75)");
    light.addColorStop(1, "rgb(255 255 255 / 0)");
    context.fillStyle = light;
    context.fill();
  });
}
