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

// Small DOM helpers and the icon set.

import { play } from "./motion.js";

/* A button whose action takes a moment shows that it is working, and cannot
   be pressed again until it has finished. */
function listen(el, type, handler) {
  if (type !== "click" || el.tagName !== "BUTTON") return el.addEventListener(type, handler);
  let working = false;
  el.addEventListener(type, (event) => {
    if (working) return;
    const result = handler(event);
    if (typeof result?.then !== "function") return;
    working = true;
    const slow = setTimeout(() => el.setAttribute("aria-busy", "true"), 200);
    result.finally(() => {
      working = false;
      clearTimeout(slow);
      el.removeAttribute("aria-busy");
    });
  });
}

/** h("button", { class: "btn", onclick: fn }, "Save") */
export function h(tag, props, ...children) {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(props || {})) {
    if (value === null || value === undefined || value === false) continue;
    if (key.startsWith("on")) listen(el, key.slice(2), value);
    else if (key === "style") el.style.cssText = value;
    else if (key === "value") continue;
    else el.setAttribute(key, value === true ? "" : value);
  }
  el.append(...children.flat(Infinity).filter((c) => c !== null && c !== undefined && c !== false && c !== ""));
  // Set after the children, so a <select> has its options.
  if (props?.value !== undefined && props.value !== null) el.value = props.value;
  return el;
}

const PATHS = {
  plus: "M12 5v14M5 12h14",
  search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4",
  grid: "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z",
  gear: "M4 7h10M18 7h2M4 17h2M10 17h10M16 4v6M8 14v6",
  send: "M12 19V5M6 11l6-6 6 6",
  clip: "M20 11l-8.5 8.5a5 5 0 0 1-7-7L13 4a3.3 3.3 0 0 1 4.7 4.7l-8.5 8.5a1.7 1.7 0 0 1-2.4-2.4L14 7.5",
  pause: "M9 5v14M15 5v14",
  play: "M7 4l12 8-12 8z",
  skip: "M5 5l9 7-9 7zM18 5v14",
  stop: "M6 6h12v12H6z",
  panel: "M4 5h16v14H4zM15 5v14",
  check: "M5 12l5 5 9-10",
  close: "M6 6l12 12M18 6L6 18",
  min: "M5 12h14",
  max: "M6 6h12v12H6z",
  file: "M7 3h7l4 4v14H7zM14 3v4h4",
  diff: "M12 4v8M8 8h8M8 17h8",
  undo: "M9 7L4 12l5 5M4 12h11a5 5 0 0 1 0 10",
  pin: "M9 4h6l-1 6 4 4H6l4-4zM12 14v6",
  reply: "M10 7L5 12l5 5M5 12h9a5 5 0 0 1 5 5v2",
  fork: "M7 4v16M17 4v4a5 5 0 0 1-5 5H7",
  thumb: "M7 10v10H4V10zM7 10l4-7a2 2 0 0 1 2 2v4h6a2 2 0 0 1 2 2.4l-1.5 7a2 2 0 0 1-2 1.6H7",
  lock: "M6 11h12v9H6zM9 11V8a3 3 0 0 1 6 0v3",
  shield: "M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6z",
  copy: "M9 9h11v11H9zM15 5V4H4v11h1",
  download: "M12 4v11M7 11l5 5 5-5M5 20h14",
  trash: "M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13",
  globe: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c2.5 2.5 3.5 5.5 3.5 9s-1 6.5-3.5 9c-2.5-2.5-3.5-5.5-3.5-9s1-6.5 3.5-9z",
  back: "M19 12H5M11 6l-6 6 6 6",
  forward: "M5 12h14M13 6l6 6-6 6",
  reload: "M19 12a7 7 0 1 1-2.1-5M19 4v4h-4",
  chevron: "M9 6l6 6-6 6",
  eye: "M3 12s3.5-6 9-6 9 6 9 6-3.5 6-9 6-9-6-9-6zM12 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5z",
  pencil: "M4 20l4-1 11-11-3-3L5 16zM14 7l3 3",
  list: "M9 7h11M9 12h11M9 17h11M4 7h1M4 12h1M4 17h1",
  note: "M5 5h14v10H9l-4 4z",
  dots: "M5 12h1M11.5 12h1M18 12h1",
  folder: "M3 6h6l2 2h10v11H3z",
  image: "M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4M15.5 9.5h.01",
  sound: "M4 10v4h4l5 4V6L8 10zM16.5 9a4.5 4.5 0 0 1 0 6M19 6.5a8 8 0 0 1 0 11",
  cube: "M12 3l8 4.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9",
  review: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4M8 11l2 2 4-4",
};

export function icon(name, size = 16) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  const attributes = {
    viewBox: "0 0 24 24", width: size, height: size, fill: "none", stroke: "currentColor",
    "stroke-width": "1.8", "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true",
  };
  for (const [key, value] of Object.entries(attributes)) svg.setAttribute(key, value);
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", PATHS[name] || "");
  svg.append(path);
  return svg;
}

/** Icon-only button with a tooltip and an accessible name. */
export function iconButton(name, label, onclick, extra = {}) {
  return h("button", { class: "icon-btn", type: "button", title: label, "aria-label": label, onclick, ...extra }, icon(name));
}

/* One bar for every passing message. A new one reshapes the bar that is there. */
let bar = null;

/** Takes the bar down, running what was waiting on it unless it was undone. */
function settle(undone) {
  if (!bar) return;
  clearTimeout(bar.timer);
  const { after } = bar;
  bar.after = null;
  if (!undone) after?.();
}

export function toast(text, iconName = "check", { undo, after, ms = 3500 } = {}) {
  settle(false);
  const host = document.getElementById("toasts");
  const fresh = !bar?.el.isConnected;
  const el = fresh ? h("div", { class: "toast" }) : bar.el;
  const was = fresh ? 0 : el.offsetWidth;
  const drop = () => play(el, [{}, { opacity: 0, transform: "translateY(8px) scale(.96)" }], 180)?.finished.then(() => el.remove()) ?? el.remove();
  const button = undo && h("button", { class: "undo", onclick: () => { settle(true); undo(); drop(); } }, "Undo");
  el.replaceChildren(...[icon(iconName), h("span", { class: "say" }, text), button,
    undo && h("i", { class: "countdown", style: `animation-duration:${ms}ms` })].filter(Boolean));
  if (fresh) host.append(el);
  if (fresh) play(el, [{ opacity: 0, transform: "translateY(12px) scale(.94)" }, { opacity: 1, transform: "none" }], 320);
  else play(el, [{ width: `${was}px` }, { width: `${el.offsetWidth}px` }], 320);
  bar = { el, after, timer: setTimeout(() => { settle(false); drop(); }, ms) };
}

export async function copy(text) {
  // The button that was pressed answers for itself.
  const button = document.activeElement?.closest?.("button");
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    return toast("Couldn't copy. Select the text and copy it yourself.", "close");
  }
  if (!button || button.dataset.done) return toast("Copied", "copy");
  const content = [...button.childNodes];
  const labelled = button.textContent.trim().length > 0;
  button.dataset.done = "1";
  button.replaceChildren(...[icon("check", 14), labelled ? "Copied" : null].filter(Boolean));
  play(button.firstChild, [{ transform: "scale(.4)", opacity: 0 }, { transform: "scale(1.2)" }, { transform: "scale(1)", opacity: 1 }], 300);
  setTimeout(() => {
    button.replaceChildren(...content);
    delete button.dataset.done;
  }, 1300);
}

/** Draws two drops parting from where one button of `width` was. */
function pourApart(root, width, buttons) {
  if (!play(root, [], 0)) return;
  gooFilter();
  const goo = h("span", { class: "goo", "aria-hidden": "true" });
  root.append(goo);
  // The row is as wide as both, so the old button's middle is found from its end.
  const middle = root.offsetWidth - width / 2;
  for (const button of buttons) {
    const drop = h("i", {});
    goo.append(drop);
    const from = { left: `${middle - width / 2}px`, width: `${width}px` };
    const to = { left: `${button.offsetLeft}px`, width: `${button.offsetWidth}px` };
    play(drop, [from, to], 460, { fill: "forwards" });
    play(button, [{ opacity: 0, filter: "blur(6px)" }, { opacity: 0, filter: "blur(6px)", offset: 0.25 }, { opacity: 1, filter: "blur(0)" }], 460);
  }
  root.classList.add("pouring");
  setTimeout(() => {
    goo.remove();
    root.classList.remove("pouring");
  }, 470);
}

/** The filter that lets nearby shapes run together like drops of water. */
function gooFilter() {
  if (document.getElementById("goo")) return;
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("width", "0");
  svg.setAttribute("height", "0");
  svg.setAttribute("style", "position:absolute");
  svg.innerHTML = '<filter id="goo"><feGaussianBlur in="SourceGraphic" stdDeviation="6"/>'
    + '<feColorMatrix values="1 0 0 0 0  0 1 0 0 0  0 0 1 0 0  0 0 0 22 -10"/></filter>';
  document.body.append(svg);
}

/** A button that pours apart into the action and Cancel, for things that hurt. */
export function splitButton(label, run, cls = "btn danger") {
  const start = h("button", { class: cls, type: "button" }, label);
  const root = h("span", { class: "split" }, start);
  let timer = 0;
  const join = () => {
    clearTimeout(timer);
    removeEventListener("click", outside, true);
    root.classList.remove("open");
    root.replaceChildren(start);
  };
  const outside = (event) => { if (!root.contains(event.target)) join(); };
  start.addEventListener("click", () => {
    const no = h("button", { class: "btn", type: "button", onclick: join }, "Cancel");
    const yes = h("button", { class: cls, type: "button", onclick: () => { join(); run(); } }, `Yes, ${label.toLowerCase()}`);
    const width = start.offsetWidth;
    root.classList.add("open");
    root.replaceChildren(yes, no);
    pourApart(root, width, [yes, no]);
    no.focus();
    addEventListener("click", outside, true);
    timer = setTimeout(join, 5000);
  });
  return root;
}

export function time(millis) {
  return new Date(millis).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
}

/** 950, 12.4k, 3.1M. */
export function count(n) {
  if (n < 1000) return String(n);
  if (n < 1_000_000) return `${(n / 1000).toFixed(n < 10_000 ? 1 : 0)}k`;
  return `${(n / 1_000_000).toFixed(1)}M`;
}

export function size(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}
