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

// Nexus 96: the secret era. The Konami code dials in over a modem, and the
// app comes up as a desktop program of 1996 until it is shut down again.
//
// The skin is css/retro.css, loaded the first time it is wanted. The sounds in
// synth.js are made on the spot. Nothing here changes a chat or a setting.

import { h } from "../dom.js";
import { animated } from "../motion.js";
import { replaceSounds, synthesize } from "../sound.js";
import { DIAL_LENGTH, DIAL_STEPS, connected, dialUp, knock, shutdown, slide } from "./synth.js";
import { desk, frame, showTip } from "./desk.js";

const KEY = "nexus.era";
let on = false;
let busy = false;

export const active = () => on;

function stylesheet() {
  let link = document.getElementById("era-css");
  if (link) return Promise.resolve();
  link = h("link", { id: "era-css", rel: "stylesheet", href: "/css/retro.css" });
  return new Promise((done) => {
    link.onload = link.onerror = done;
    document.head.append(link);
  });
}

async function enter() {
  await stylesheet();
  document.documentElement.dataset.era = "96";
  replaceSounds({ reply: knock, send: slide });
  localStorage.setItem(KEY, "96");
  desk.mount(goBack);
  on = true;
}

function leave() {
  desk.unmount();
  replaceSounds(null);
  delete document.documentElement.dataset.era;
  document.getElementById("era-css")?.remove();
  localStorage.removeItem(KEY);
  on = false;
}

/* The dial-up dialog: the call, a bar of blocks that fills, and the modem's own log. */
function connecting() {
  const status = h("p", { class: "era-status" }, "Starting the modem");
  const blocks = Array.from({ length: 24 }, () => h("i"));
  const log = h("pre", { class: "era-log" }, "ATZ\nOK\n");
  const hint = h("p", { class: "era-hint" }, "Press Enter to skip the wait.");
  const body = h("div", { class: "era-call" },
    h("span", { class: "era-modem", "aria-hidden": "true" }),
    h("div", {},
      status,
      h("div", { class: "era-blocks", role: "progressbar", "aria-label": "Connecting" }, blocks),
      log, hint));
  return { status, blocks, log, body };
}

async function dial() {
  busy = true;
  await stylesheet();
  const screen = h("div", { class: "era-boot" });
  const call = connecting();
  let timer = 0;
  let sound = null;
  let stopped = false;

  const cancel = () => {
    if (stopped) return;
    stopped = true;
    clearInterval(timer);
    sound?.stop(0.1);
    screen.remove();
    removeEventListener("keydown", keys, true);
    if (!on) document.getElementById("era-css")?.remove();
    busy = false;
  };

  const finish = async () => {
    if (stopped) return;
    stopped = true;
    clearInterval(timer);
    sound?.stop(0.12);
    removeEventListener("keydown", keys, true);
    call.status.textContent = "Connected at 28,800 bps";
    call.blocks.forEach((b) => b.classList.add("on"));
    synthesize("era-up", connected, 0.15);
    await new Promise((done) => setTimeout(done, 1100));
    await enter();
    screen.remove();
    busy = false;
    showTip(true);
  };

  const keys = (event) => {
    if (event.key === "Enter") { event.preventDefault(); event.stopPropagation(); finish(); }
    else if (event.key === "Escape") { event.stopPropagation(); cancel(); }
  };

  const start = () => {
    const began = performance.now();
    sound = synthesize("era-dial", dialUp);
    let shown = 0;
    timer = setInterval(() => {
      const seconds = (performance.now() - began) / 1000;
      call.blocks.forEach((b, i) => b.classList.toggle("on", i < (seconds / DIAL_LENGTH) * call.blocks.length));
      while (shown < DIAL_STEPS.length && seconds >= DIAL_STEPS[shown].at) {
        call.status.textContent = `${DIAL_STEPS[shown].text}…`;
        call.log.textContent += `${DIAL_STEPS[shown].log}\n`;
        call.log.scrollTop = call.log.scrollHeight;
        shown++;
      }
      if (seconds >= DIAL_LENGTH) finish();
    }, 80);
  };

  const connect = h("button", { class: "era-btn default", onclick: () => begin() }, "Connect");
  const abort = h("button", { class: "era-btn", onclick: cancel }, "Cancel");
  const first = h("div", { class: "era-call" },
    h("span", { class: "era-modem", "aria-hidden": "true" }),
    h("div", { class: "era-fields" },
      h("label", {}, "User name:", h("input", { type: "text", value: "you", readonly: true })),
      h("label", {}, "Phone number:", h("input", { type: "text", value: "555-0196", readonly: true })),
      h("p", { class: "era-hint" }, "Dialing from: Default location")));
  const buttons = h("footer", {}, connect, abort);
  const window95 = frame("Connect to Nexus", first, buttons);
  window95.classList.add("era-connect");
  screen.append(window95);
  document.body.append(screen);
  addEventListener("keydown", keys, true);

  function begin() {
    if (stopped || connect.disabled) return;
    connect.disabled = true;
    window95.querySelector("header b").textContent = "Connecting to Nexus";
    first.replaceWith(call.body);
    buttons.replaceChildren(h("button", { class: "era-btn", onclick: cancel }, "Cancel"));
    start();
  }
  // The call places itself, a moment after the dialog appears.
  setTimeout(() => { if (!stopped) { connect.classList.add("down"); setTimeout(begin, 160); } }, 900);
}

/* "Saving your settings", a falling chord, and the present again. */
function goBack() {
  busy = true;
  const screen = h("div", { class: "era-boot dark" }, h("p", {}, "Saving your settings…"));
  document.body.append(screen);
  synthesize("era-down", shutdown);
  setTimeout(() => {
    leave();
    screen.classList.add("fading");
    setTimeout(() => { screen.remove(); busy = false; }, 500);
  }, 1700);
}

/** Konami: dial in, or, from inside, ask to leave. */
export function toggle() {
  if (busy) return;
  if (on) desk.shutDownDialog(goBack);
  else if (!animated()) enter().then(() => showTip(true));
  else dial();
}

/** Brings the era back when the app was left in it. No call this time. */
export async function resume() {
  await enter();
}
