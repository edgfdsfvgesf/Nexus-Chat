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

// The parts of the Nexus 96 desktop: taskbar, menu, roster, balloons, dialogs
// and tips.

import { h } from "../dom.js";
import { S, go, agent, presence } from "../store.js";
import { synthesize } from "../sound.js";
import { doorClose, doorOpen } from "./synth.js";

const TIPS = [
  ["Press Ctrl K to search every chat you have had."],
  ["Type @ and a name to give one AI the floor."],
  ["Drop a file on the chat to share it. Pictures, videos, sounds, PDFs and 3D models open right in the room."],
  ["Switch on Think together and every AI gives a first take at once, before they build on each other."],
  ["Press Ctrl . to stop everyone at once."],
  ["Open a project folder in a chat and the AIs can read and change the files in it."],
];

const fromMarkup = (markup) => {
  const span = document.createElement("span");
  span.innerHTML = markup;
  return span.firstElementChild;
};

const DOOR = {
  shut: '<svg viewBox="0 0 16 16" width="16" height="16" shape-rendering="crispEdges"><rect x="3.5" y="1.5" width="9" height="13" fill="#b07a30" stroke="#000"/><rect x="5" y="3" width="6" height="4" fill="#cf9f55"/><rect x="5" y="8" width="6" height="5" fill="#cf9f55"/><rect x="10" y="7" width="1" height="2" fill="#ffe14d"/></svg>',
  open: '<svg viewBox="0 0 16 16" width="16" height="16" shape-rendering="crispEdges"><rect x="3.5" y="1.5" width="9" height="13" fill="#1c1c1c" stroke="#000"/><polygon points="3.5,1.5 8,3.5 8,12.5 3.5,14.5" fill="#b07a30" stroke="#000"/><rect x="6" y="7" width="1" height="2" fill="#ffe14d"/></svg>',
};
const door = (open) => fromMarkup(open ? DOOR.open : DOOR.shut);

/* A window of the era: title bar, body, a row of buttons. */
export function frame(title, body, footer, { close } = {}) {
  return h("div", { class: "era-window", role: "dialog", "aria-label": title },
    h("header", {}, h("b", {}, title),
      close ? h("button", { class: "era-btn tiny", "aria-label": "Close", onclick: close }, "x") : null),
    h("div", { class: "content" }, body),
    footer ?? null);
}

function modal(title, body, buttons) {
  const veil = h("div", { class: "era-veil" });
  const shut = () => { veil.remove(); removeEventListener("keydown", keys, true); };
  const keys = (event) => { if (event.key === "Escape") { event.stopPropagation(); shut(); } };
  const row = h("footer", {}, buttons.map(({ label, run, fallback, stay }) =>
    h("button", { class: fallback ? "era-btn default" : "era-btn", onclick: () => { if (!stay) shut(); run?.(); } }, label)));
  veil.append(frame(title, body, row, { close: shut }));
  document.body.append(veil);
  addEventListener("keydown", keys, true);
  row.querySelector(".default")?.focus();
  return shut;
}

/* Tip of the day. At start-up it can be told not to come back. */
export function showTip(startup = false) {
  if (startup && localStorage.getItem("nexus.era.tips") === "off") return;
  let at = Number(localStorage.getItem("nexus.era.tip") ?? 0) % TIPS.length;
  const text = h("p", {}, TIPS[at][0]);
  const never = h("input", { type: "checkbox", id: "era-never" });
  never.checked = localStorage.getItem("nexus.era.tips") !== "off";
  never.onchange = () => localStorage.setItem("nexus.era.tips", never.checked ? "on" : "off");
  const body = h("div", { class: "era-tip" },
    h("span", { class: "era-bulb", "aria-hidden": "true" }),
    h("div", {}, h("h3", {}, "Welcome to Nexus 96"), h("p", { class: "era-hint" }, "Did you know…"), text,
      h("label", { class: "era-check" }, never, "Show this tip when Nexus 96 starts")));
  const next = () => {
    at = (at + 1) % TIPS.length;
    localStorage.setItem("nexus.era.tip", String(at));
    text.textContent = TIPS[at][0];
  };
  localStorage.setItem("nexus.era.tip", String((at + 1) % TIPS.length));
  return modal("Tip of the day", body, [{ label: "Next tip", run: next, stay: true }, { label: "Close", fallback: true }]);
}

function about() {
  modal("About Nexus 96", h("div", { class: "era-about" },
    h("img", { src: "/brand/nexus-mark.svg", alt: "", width: 48, height: 48 }),
    h("div", {},
      h("h3", {}, "Nexus 96"),
      h("p", {}, "Put your AIs in the same room."),
      h("p", { class: "era-hint" }, "Memory: 640K, which ought to be enough."),
      h("p", { class: "era-hint" }, "Modem: 28.8 Kbps, error correcting."),
      h("p", { class: "era-hint" }, "This copy is licensed to you."),
      h("p", { class: "era-hint" }, "No actual 1996 was harmed."))),
    [{ label: "OK", fallback: true }]);
}

function shutDownDialog(confirm) {
  const choice = (id, label, checked) => h("label", { class: "era-check" },
    h("input", { type: "radio", name: "era-leave", id, checked }), label);
  const stay = choice("stay", "Stay in 1996", false);
  const back = choice("back", "Return to the present", true);
  modal("Shut down Nexus 96", h("div", { class: "era-tip" },
    h("span", { class: "era-bulb off", "aria-hidden": "true" }),
    h("div", {}, h("p", {}, "What do you want to do?"), back, stay)),
    [{ label: "OK", fallback: true, run: () => { if (back.querySelector("input").checked) confirm(); } }, { label: "Cancel" }]);
}

/* ---- Taskbar, tray and menu ---- */

let bar = null;
let roster = null;
let tray = null;
let clock = null;
let balloon = null;
let balloonTimer = 0;
let tick = 0;
let menu = null;
let seen = { room: null, here: new Set() };
let rosterKey = "";
let pulse = null;
let leaveNow = null;

function say(title, text) {
  balloon?.remove();
  balloon = h("button", { class: "era-balloon", onclick: () => balloon.remove() }, h("b", {}, title), h("span", {}, text));
  document.body.append(balloon);
  clearTimeout(balloonTimer);
  balloonTimer = setTimeout(() => balloon?.remove(), 5000);
}

function closeMenu() {
  menu?.remove();
  menu = null;
}

function openMenu(anchor) {
  if (menu) return closeMenu();
  const item = (label, run) => h("button", { class: "era-item", onclick: () => { closeMenu(); run(); } }, label);
  menu = h("div", { class: "era-menu", role: "menu" },
    h("div", { class: "stripe" }, h("span", {}, h("b", {}, "Nexus"), " 96")),
    h("div", { class: "items" },
      item("New chat", () => go("new")),
      item("Dashboard", () => go("dashboard")),
      item("Settings", () => go("settings")),
      h("hr"),
      item(roster?.hidden ? "Show the roster" : "Hide the roster", () => { roster.hidden = !roster.hidden; }),
      item("Tip of the day…", () => showTip()),
      item("About Nexus 96…", about),
      h("hr"),
      item("Shut down…", () => shutDownDialog(leaveNow))));
  document.body.append(menu);
  const away = (event) => {
    if (menu && !menu.contains(event.target) && !anchor.contains(event.target)) closeMenu();
    if (!menu) removeEventListener("pointerdown", away, true);
  };
  addEventListener("pointerdown", away, true);
}

function time() {
  return new Date().toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
}

/* The roster: who is in the room. Double-click a name to speak to them. */
function drawRoster() {
  const room = S.view === "chat" ? S.room : null;
  const members = room?.members ?? [];
  const key = JSON.stringify(members.map((id) => [id, presence(id).present, agent(id).name]));
  if (key === rosterKey) return;
  rosterKey = key;
  const rows = members.map((id) => {
    const here = presence(id).present;
    const row = h("button", { class: here ? "person here" : "person", title: here ? `Speak to ${agent(id).name}` : `${agent(id).name} is not connected`,
      ondblclick: () => mention(agent(id).name) }, door(here), h("span", {}, agent(id).name), h("small", {}, here ? "" : "away"));
    return row;
  });
  roster.querySelector("b").textContent = `Roster (${members.filter((id) => presence(id).present).length})`;
  roster.querySelector(".list").replaceChildren(...(rows.length ? rows : [h("p", { class: "era-hint" }, "Nobody is in a room.")]));
}

function mention(name) {
  const box = document.querySelector(".composer textarea");
  if (!box) return;
  box.value = `${box.value}${box.value && !box.value.endsWith(" ") ? " " : ""}@${name} `;
  box.dispatchEvent(new Event("input", { bubbles: true }));
  box.focus();
}

/* A door for everyone who comes in or goes out. */
function doors() {
  const room = S.view === "chat" ? S.room : null;
  const here = new Set((room?.members ?? []).filter((id) => presence(id).present));
  if ((room?.id ?? null) !== seen.room) {
    // Opening a chat: whoever is in already walks in, one after another.
    [...here].slice(0, 3).forEach((id, i) => setTimeout(() => synthesize(`era-door-${i}`, doorOpen), i * 600));
    if (here.size) say("Roster", [...here].map((id) => agent(id).name).join(", ") + (here.size > 1 ? " are here." : " is here."));
    seen = { room: room?.id ?? null, here };
    return;
  }
  for (const id of here) {
    if (!seen.here.has(id)) { synthesize("era-door-in", doorOpen); say("Roster", `${agent(id).name} came in.`); }
  }
  for (const id of seen.here) {
    if (!here.has(id)) { synthesize("era-door-out", doorClose); say("Roster", `${agent(id).name} left.`); }
  }
  seen.here = here;
}

function drawBar() {
  const title = S.view === "chat" ? S.room?.title ?? "Nexus" : { new: "New chat", dashboard: "Dashboard", settings: "Settings", welcome: "Setup" }[S.view] ?? "Nexus";
  bar.querySelector(".task span").textContent = title;
  clock.textContent = time();
}

/* The modem's two lights flicker when anything moves. */
function flicker() {
  tray.classList.add("busy");
  clearTimeout(flicker.timer);
  flicker.timer = setTimeout(() => tray.classList.remove("busy"), 700);
}

function mount(leave) {
  leaveNow = leave;
  const start = h("button", { class: "era-start", onclick: (event) => openMenu(event.currentTarget) },
    h("img", { src: "/brand/nexus-mark.svg", alt: "", width: 16, height: 16 }), h("b", {}, "Menu"));
  clock = h("span", { class: "clock" }, time());
  tray = h("div", { class: "tray" },
    h("span", { class: "lights", title: "Modem" }, h("i"), h("i")),
    h("button", { class: "era-btn flat", title: "Roster", onclick: () => { roster.hidden = !roster.hidden; } }, door(true)),
    clock);
  bar = h("footer", { class: "era-bar" }, start, h("div", { class: "task" }, h("span", {}, "Nexus")), tray);

  const head = h("header", {}, h("b", {}, "Roster"),
    h("button", { class: "era-btn tiny", "aria-label": "Hide", onclick: () => { roster.hidden = true; } }, "x"));
  roster = h("aside", { class: "era-roster", "aria-label": "Roster" }, head, h("div", { class: "list" }));
  drag(roster, head);

  document.body.append(bar, roster);
  pulse = flicker;
  document.addEventListener("nexus:event", pulse);
  seen = { room: undefined, here: new Set() };
  rosterKey = "";
  drawBar();
  drawRoster();
  doors();
  tick = setInterval(() => { drawBar(); drawRoster(); doors(); }, 1000);
}

function unmount() {
  clearInterval(tick);
  clearTimeout(balloonTimer);
  document.removeEventListener("nexus:event", pulse);
  closeMenu();
  for (const part of [bar, roster, balloon, ...document.querySelectorAll(".era-veil")]) part?.remove();
  bar = roster = tray = clock = balloon = null;
}

/* Moves a window by its title bar, and keeps it on the screen. */
function drag(box, handle) {
  handle.addEventListener("pointerdown", (event) => {
    if (event.target.closest("button")) return;
    const at = box.getBoundingClientRect();
    const grab = { x: event.clientX - at.left, y: event.clientY - at.top };
    handle.setPointerCapture(event.pointerId);
    const move = (e) => {
      box.style.left = `${Math.min(innerWidth - 60, Math.max(0, e.clientX - grab.x))}px`;
      box.style.top = `${Math.min(innerHeight - 60, Math.max(0, e.clientY - grab.y))}px`;
      box.style.right = box.style.bottom = "auto";
    };
    const stop = () => { handle.removeEventListener("pointermove", move); handle.removeEventListener("pointerup", stop); };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", stop);
  });
}

export const desk = {
  mount,
  unmount,
  shutDownDialog,
};
