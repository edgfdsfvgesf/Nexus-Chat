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

// The first-run setup: a few choices, each applied as it is made, then an
// optional tour. Every step can be skipped and changed later in Settings.

import { h, icon } from "../dom.js";
import { S, saveSettings, go, avatar } from "../store.js";
import { themePicker, swatches, segment, toggle, volumeLine, list, line } from "./settings.js";
import { found } from "../components/found.js";
import { pickFolder } from "../components/folders.js";
import { startTour, queueChatTour } from "../components/tour.js";
import { play } from "../motion.js";

const STEPS = ["hello", "look", "talk", "window", "team", "ready"];

const STYLES = [
  ["free", "Free talk", "The AIs take turns on their own and you step in whenever you like.", "M4 12a8 8 0 0 1 14-5.3M18 3v4h-4M20 12a8 8 0 0 1-14 5.3M6 21v-4h4"],
  ["structured", "Structured", "You say who speaks next. Nobody talks until you pick them.", "M5 4l12 7-5 1-2 5zM14 15l5 5"],
  ["side", "Side by side", "Everyone answers you without seeing the others, so you can compare.", "M5 4v16M12 4v16M19 4v16"],
];

let at = 0;
let stage = null;
let bar = null;
let foot = null;
let team = null;

function drawing(path) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  for (const [key, value] of Object.entries({ viewBox: "0 0 24 24", width: 28, height: 28, fill: "none", stroke: "currentColor", "stroke-width": "1.5", "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true" })) {
    svg.setAttribute(key, value);
  }
  const line = document.createElementNS(ns, "path");
  line.setAttribute("d", path);
  svg.append(line);
  return svg;
}

const heading = (title, text) => [h("h1", {}, title), h("p", { class: "lead" }, text)];

async function finish(tour) {
  await saveSettings((s) => { s.general.welcomed = true; });
  go("new");
  if (!tour) return;
  queueChatTour();
  startTour("app");
}

function folderLine() {
  const current = S.data.settings.general.default_folder;
  const choose = async () => {
    const path = await pickFolder(current, "Where do your projects live?");
    if (path) saveSettings((s) => { s.general.default_folder = path; });
  };
  return line("Project folder", current || "Optional. New chats start in this folder, and AIs can work in it.",
    h("div", { class: "field" },
      current ? h("button", { class: "btn ghost", onclick: () => saveSettings((s) => { s.general.default_folder = ""; }) }, "Clear") : null,
      h("button", { class: "btn", onclick: choose }, "Browse")));
}

const PAGES = {
  hello: () => [
    h("img", { class: "welcome-mark", src: "/brand/nexus-mark.svg", alt: "" }),
    ...heading("Welcome to Nexus", "Put your AIs in the same room. A few choices get it feeling like yours, and you can change every one of them later."),
    h("div", { class: "welcome-actions" },
      h("button", { class: "btn primary large", onclick: () => move(1) }, "Set it up"),
      h("button", { class: "btn ghost large", onclick: () => finish(false) }, "Use the defaults")),
  ],
  look: () => [
    ...heading("Choose how it looks", "Pick anything. It changes as you click."),
    list(
      themePicker(),
      swatches(),
      segment("Text size", "appearance", "font", [["13", "Small"], ["14", "Medium"], ["16", "Large"]]),
      segment("Spacing", "appearance", "density", [["compact", "Compact"], ["comfortable", "Comfortable"]]),
      toggle("Animation", null, "appearance", "motion")),
  ],
  talk: () => [
    ...heading("How should your AIs talk?", "This is where new chats start. Any chat can switch at any time."),
    h("div", { class: "styles", role: "radiogroup", "aria-label": "Conversation style" }, STYLES.map(([mode, name, text, path]) =>
      h("button", {
        class: "style-card", role: "radio", "aria-checked": String(S.data.settings.conversation.default_mode === mode),
        onclick: () => saveSettings((s) => { s.conversation.default_mode = mode; }),
      }, drawing(path), h("b", {}, name), h("span", {}, text)))),
    list(
      toggle("Think together first", "Everyone answers your message at once, without seeing the others, then they discuss it.", "conversation", "think_together"),
      folderLine()),
  ],
  window: () => [
    ...heading("Sound and window", "How much Nexus should get your attention."),
    list(
      toggle("Sounds", "Soft notes for messages, approvals and finished goals.", "notifications", "sounds"),
      volumeLine(),
      toggle("Tell me when an AI needs approval", "A notification from the desktop app.", "notifications", "approval"),
      toggle("Closing the window keeps Nexus running", "Your AIs stay connected in the background.", "general", "close_to_tray"),
      toggle("Start with Windows", "Desktop app only.", "general", "autostart")),
  ],
  team: () => {
    team ??= found();
    return [
      ...heading("Bring in your AIs", "Add the ones you use. Apps connect to Nexus, and local models run through it."),
      team,
      S.data.agents.length
        ? h("div", { class: "joined" }, h("span", { class: "hint" }, "In your team"),
            S.data.agents.map((a) => h("span", { class: "chip" }, avatar(a.id, true), a.name)))
        : null,
    ];
  },
  ready: () => [
    ...heading("You're set", S.data.agents.length
      ? "Say what you want done and your AIs take it from there."
      : "Add an AI when you're ready, then say what you want done."),
    h("p", { class: "lead" }, "The tour points at the main parts of the screen. It takes under a minute."),
    h("div", { class: "welcome-actions" },
      h("button", { class: "btn primary large", onclick: () => finish(true) }, "Show me around"),
      h("button", { class: "btn ghost large", onclick: () => finish(false) }, "Start using Nexus")),
  ],
};

function drawStage() {
  const name = STEPS[at];
  // A choice redraws the page, and the keyboard should stay where it was.
  const buttons = () => [...stage.querySelectorAll("button, select, input")];
  const held = stage.contains(document.activeElement) ? buttons().indexOf(document.activeElement) : -1;
  stage.dataset.step = name;
  stage.firstElementChild.replaceChildren(...PAGES[name]().flat().filter(Boolean));
  if (held >= 0) buttons()[held]?.focus();
  if (name === "team") team.redraw();
}

function drawFrame() {
  const middle = at > 0 && at < STEPS.length - 1;
  const steps = STEPS.length - 2;
  bar.replaceChildren(...(middle
    ? [h("div", { class: "welcome-steps", role: "progressbar", "aria-label": "Setup", "aria-valuemin": "1", "aria-valuemax": String(steps), "aria-valuenow": String(at) },
        Array.from({ length: steps }, (_, i) => h("i", { class: i < at ? "done" : null }))),
       h("button", { class: "btn ghost", onclick: () => finish(false) }, "Skip setup")]
    : []));
  foot.replaceChildren(...(middle
    ? [h("button", { class: "btn ghost", onclick: () => move(-1) }, icon("back", 14), "Back"),
       h("button", { class: "btn primary", onclick: () => move(1) }, "Continue")]
    : []));
}

function move(by) {
  at = Math.min(Math.max(at + by, 0), STEPS.length - 1);
  drawFrame();
  drawStage();
  stage.scrollTop = 0;
  play(stage.firstElementChild, [{ opacity: 0, transform: `translateX(${by * 28}px)` }, { opacity: 1, transform: "none" }], 320);
  (foot.querySelector(".primary") ?? stage.querySelector(".primary"))?.focus({ preventScroll: true });
}

export function updateWelcome() {
  if (stage?.isConnected) drawStage();
}

export function mountWelcome() {
  at = 0;
  team = null;
  bar = h("header", { class: "welcome-bar" });
  stage = h("div", { class: "welcome-stage" }, h("div", { class: "welcome-page" }));
  foot = h("footer", { class: "welcome-foot" });
  drawFrame();
  drawStage();
  queueMicrotask(() => stage.querySelector(".primary")?.focus());
  return h("section", { class: "welcome", "aria-label": "Set up Nexus" }, bar, stage, foot);
}
