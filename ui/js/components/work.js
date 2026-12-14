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

// What an AI is doing on its turn: a band of dots while it works, and afterwards
// a small hill of them that pours into a column beside the steps.

import { h, icon } from "../dom.js";
import { animated, expand, play } from "../motion.js";

const CELL = 3;
const PITCH = 4;
const BAND = { columns: 24, rows: 6 };
const HILL = { columns: 20, rows: 7 };
/* Where the column stands, in the space left of the steps. */
const COLUMN = 16;
const POUR = 620;

const KINDS = {
  read: ["eye", "Reading"],
  write: ["pencil", "Writing"],
  search: ["search", "Searching"],
  web: ["globe", "Browsing"],
  share: ["clip", "Sharing"],
  task: ["list", "Planning"],
  vote: ["list", "Asking for a vote"],
  ask: ["shield", "Asking you"],
  note: ["note", "Working"],
};

export function duration(ms) {
  const seconds = Math.max(1, Math.round(ms / 1000));
  return seconds < 60 ? `${seconds}s` : `${Math.floor(seconds / 60)}m ${seconds % 60}s`;
}

/** Steady pseudo-random number for a cell, so the dither does not sparkle. */
const speckle = (x, y) => {
  const n = Math.sin(x * 127.1 + y * 311.7) * 43758.5453;
  return n - Math.floor(n);
};

/** A canvas of the given size, sharp on any screen. */
function surface(canvas, width, height) {
  const scale = window.devicePixelRatio || 1;
  canvas.width = Math.ceil(width * scale);
  canvas.height = Math.ceil(height * scale);
  canvas.style.width = `${width}px`;
  canvas.style.height = `${height}px`;
  const context = canvas.getContext("2d");
  context.setTransform(scale, 0, 0, scale, 0, 0);
  return context;
}

/* The live band. One clock drives every one on screen, and stops when there are none. */
const waves = new Set();
let ticking = false;

/** Grain streaming to the right, thickest in passing swells, led by the AI's colour. */
function paint({ context, color, grain }, t) {
  const { columns, rows } = BAND;
  const shift = Math.floor(t * 11);
  context.clearRect(0, 0, columns * PITCH, rows * PITCH);
  for (let x = 0; x < columns; x++) {
    const thick = 0.22 + 0.5 * Math.max(0, Math.sin(x * 0.36 - t * 3.2)) + 0.22 * (x / columns);
    for (let y = 0; y < rows; y++) {
      const edge = x >= columns - 2;
      const on = edge ? speckle(x + shift, y) < 0.78 : speckle(x - shift, y) < thick;
      context.fillStyle = edge && on ? color : grain;
      context.globalAlpha = on ? (edge ? 1 : 0.85) : 0.1;
      context.fillRect(x * PITCH, y * PITCH, CELL, CELL);
    }
  }
  context.globalAlpha = 1;
}

function frame(millis) {
  for (const wave of waves) {
    if (!wave.canvas.isConnected) {
      waves.delete(wave);
      continue;
    }
    paint(wave, millis / 1000);
    const elapsed = duration(Date.now() - wave.since);
    if (wave.clock && wave.clock.textContent !== elapsed) wave.clock.textContent = elapsed;
  }
  ticking = waves.size > 0;
  if (ticking) requestAnimationFrame(animated() ? frame : () => setTimeout(() => frame(millis), 1000));
}

/** The live view of a turn: band, what it is doing, and how long for. */
export function liveWork(cache, { id, name, color, since, step, status }) {
  let live = cache.get(id);
  if (!live || live.since !== since) {
    const canvas = h("canvas", { class: "wave", "aria-hidden": "true" });
    const context = surface(canvas, BAND.columns * PITCH, BAND.rows * PITCH);
    const doing = h("span", { class: "doing" });
    const clock = h("span", { class: "clock" });
    live = { since, canvas, context, doing, clock, key: "", root: h("span", { class: "live-work" }, canvas, doing, clock) };
    cache.set(id, live);
  }
  const [glyph, verb] = step ? KINDS[step.kind] ?? KINDS.note : ["spark", "Thinking"];
  const text = status || (step?.kind === "note" ? step.text : verb);
  const key = `${glyph}|${text}`;
  if (live.key !== key) {
    const changed = live.key !== "";
    live.key = key;
    live.doing.replaceChildren(
      h("span", { class: `act act-${step?.kind ?? "think"}` }, icon(glyph, 13)),
      h("b", {}, name), h("span", { class: "shimmer", title: step?.text ?? "" }, text));
    if (changed) play(live.doing, [{ opacity: 0, filter: "blur(5px)" }, { opacity: 1, filter: "blur(0)" }], 320);
  }
  // Painted once here so it is never blank, then by the clock.
  queueMicrotask(() => {
    const grain = getComputedStyle(live.canvas).color;
    const wave = { canvas: live.canvas, context: live.context, color, grain, since, clock: live.clock };
    for (const other of waves) if (other.canvas === live.canvas) waves.delete(other);
    waves.add(wave);
    paint(wave, performance.now() / 1000);
    live.clock.textContent = duration(Date.now() - since);
    if (!ticking) {
      ticking = true;
      requestAnimationFrame(frame);
    }
  });
  return live.root;
}

/* The shapes the dots of a finished turn can take, as points. */

/** Two soft peaks, a little different for every message. */
function hill(seed, left, top) {
  const { columns, rows } = HILL;
  const peaks = [0.14 + 0.32 * speckle(seed, 1), 0.56 + 0.32 * speckle(seed, 2)];
  const tall = [0.35 + 0.65 * speckle(seed, 3), 0.35 + 0.65 * speckle(seed, 4)];
  const wide = [0.09 + 0.12 * speckle(seed, 5), 0.09 + 0.12 * speckle(seed, 6)];
  const points = [];
  for (let x = 0; x < columns; x++) {
    const at = x / (columns - 1);
    const height = Math.max(...peaks.map((peak, i) => tall[i] * Math.exp(-(((at - peak) / wide[i]) ** 2))));
    const filled = Math.max(1, Math.round(height * rows));
    for (let y = 0; y < filled; y++) points.push([left + x * PITCH, top + (rows - 1 - y) * PITCH]);
  }
  return points;
}

/** A waveform standing on end, as tall as the list of steps. */
function column(seed, top, height) {
  const points = [];
  for (let y = 0; y + CELL <= height; y += PITCH) {
    const swell = Math.sin(y * 0.11 + seed) * 0.5 + Math.sin(y * 0.047 + seed * 2.7) * 0.5;
    const half = 1 + Math.round(Math.abs(swell) * 3);
    for (let x = -half; x < half; x++) points.push([COLUMN + x * PITCH, top + y]);
  }
  return points;
}

/** Scattered grain where the live band was. */
function band(left, top) {
  const points = [];
  for (let x = 0; x < BAND.columns; x++) {
    for (let y = 0; y < BAND.rows; y++) {
      if (speckle(x, y) < 0.55) points.push([left + x * PITCH, top + y * PITCH]);
    }
  }
  return points;
}

/** Draws dots; `lit` is a height range shown in the highlight colour. */
function draw(canvas, context, points, lit) {
  const style = getComputedStyle(canvas);
  context.clearRect(0, 0, canvas.width, canvas.height);
  for (const [x, y] of points) {
    context.fillStyle = lit && y >= lit[0] && y < lit[1] ? style.getPropertyValue("--amber") : style.color;
    context.fillRect(x, y, CELL, CELL);
  }
}

const ease = (p) => (p < 0.5 ? 4 * p * p * p : 1 - (-2 * p + 2) ** 3 / 2);

/** Moves the dots from one shape to the other along curling paths. */
function pour(canvas, context, from, to) {
  const count = Math.max(from.length, to.length);
  const color = getComputedStyle(canvas).color;
  const started = performance.now();
  const mine = (canvas.pouring = {});
  const step = (now) => {
    if (canvas.pouring !== mine || !canvas.isConnected) return;
    const all = Math.min(1, (now - started) / POUR);
    context.clearRect(0, 0, canvas.width, canvas.height);
    context.fillStyle = color;
    for (let i = 0; i < count; i++) {
      const late = (i / count) * 0.35;
      const p = ease(Math.min(1, Math.max(0, (all - late) / 0.65)));
      const a = from[Math.floor((i * from.length) / count)];
      const b = to[Math.floor((i * to.length) / count)];
      const curl = Math.sin(p * Math.PI) * Math.sin((i / count) * Math.PI * 5) * 14;
      context.fillRect(a[0] + (b[0] - a[0]) * p + curl, a[1] + (b[1] - a[1]) * p, CELL, CELL);
    }
    if (all < 1) requestAnimationFrame(step);
    else canvas.pouring = null;
  };
  requestAnimationFrame(step);
}

const opened = new Set();
/* Messages whose hill has already formed. */
const formed = new Set();

/** "Worked for 12s", opening into what happened. */
export function workRecord(message) {
  const { work, id, at } = message;
  if (!work || (work.ms < 1500 && !work.steps.length)) return null;
  const key = `${at}-${id}`;
  const rows = work.steps.map((step, i) => {
    const [, verb] = KINDS[step.kind] ?? KINDS.note;
    return h("li", { style: `--i:${i}` },
      h("b", { title: step.text }, step.text),
      h("small", {}, `${verb}, ${duration(step.at)} in`));
  });
  const items = h("ol", {}, rows.length ? rows : h("li", { class: "quiet" }, "Nexus saw no tool calls, only the reply."));
  const list = h("div", { class: "steps" }, items);
  const spacer = h("span", { class: "hill", "aria-hidden": "true" });
  const chip = h("button", { class: "worked", type: "button", "aria-expanded": String(opened.has(key)) },
    spacer, h("span", {}, `Worked for ${duration(work.ms)}`), icon("chevron", 12));
  const canvas = h("canvas", { class: "dots", "aria-hidden": "true" });
  const root = h("div", { class: "work" }, chip, list, canvas);

  let context = null;
  const shape = (open) => open
    ? column(id, list.offsetTop + 4, items.scrollHeight - 8)
    : hill(id, spacer.offsetLeft, spacer.offsetTop);
  const fit = () => {
    context = surface(canvas, HILL.columns * PITCH + 24, list.offsetTop + items.scrollHeight + 4);
  };
  const still = (lit) => draw(canvas, context, shape(opened.has(key)), lit);

  chip.onclick = () => {
    const open = !opened.has(key);
    fit();
    const from = shape(!open);
    if (open) opened.add(key);
    else opened.delete(key);
    chip.setAttribute("aria-expanded", String(open));
    expand(list, open);
    if (animated()) pour(canvas, context, from, shape(open));
    else still();
  };
  for (const row of rows) {
    row.onmouseenter = () => still([row.offsetTop, row.offsetTop + row.offsetHeight]);
    row.onmouseleave = () => still();
  }
  expand(list, opened.has(key));

  // Measured once it is on the page.
  requestAnimationFrame(() => {
    if (!root.isConnected) return;
    fit();
    const fresh = !formed.has(key) && Date.now() - at < 4000;
    formed.add(key);
    if (fresh && animated() && !opened.has(key)) pour(canvas, context, band(spacer.offsetLeft, spacer.offsetTop), shape(false));
    else still();
  });
  return root;
}

/** A dot in the AI's colour passing the turn along. */
export function handOff(from, to, color) {
  if (!animated() || !from?.isConnected || !to?.isConnected) return;
  const [a, b] = [from, to].map((el) => el.getBoundingClientRect());
  const dot = h("i", { class: "baton", style: `--c:${color}` });
  document.body.append(dot);
  const at = (box, scale) => `translate(${box.left + box.width / 2 - 5}px, ${box.top + box.height / 2 - 5}px) scale(${scale})`;
  const lift = { left: (a.left + b.left) / 2, top: Math.min(a.top, b.top) - 22, width: a.width, height: a.height };
  dot.animate([{ transform: at(a, 0.6) }, { transform: at(lift, 1.2) }, { transform: at(b, 0.6), opacity: 0.2 }],
    { duration: 620, easing: "cubic-bezier(.45, 0, .25, 1)" }).onfinish = () => dot.remove();
}
