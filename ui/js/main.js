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

// The window frame, sidebar, view switching and live updates.

import { h, icon, toast, MAC, CTRL } from "./dom.js";
import { S, app, post, go, openRoom, loadState, loadRoom } from "./store.js";
import { mountChat, updateChat } from "./components/chat.js";
import { mountPanel, updatePanel } from "./components/panel.js";
import { mountBrowser, unmountBrowser, loadPage } from "./components/browser.js";
import { close, updateOverlays } from "./components/overlays.js";
import { palette } from "./components/palette.js";
import { watchSliders, glide, play, animated } from "./motion.js";
import { splash } from "./splash.js";
import { chime, watchClicks } from "./sound.js";
import { mountNewChat, updateNewChat } from "./views/newchat.js";
import { mountDashboard, updateDashboard } from "./views/dashboard.js";
import { mountSettings, updateSettings } from "./views/settings.js";

const titlebar = h("header", { class: "titlebar", "data-tauri-drag-region": true });
const side = h("nav", { class: "side", "aria-label": "Main" });
const main = h("main", { class: "workspace" });
document.getElementById("app").append(titlebar, h("div", { class: "body" }, side, main));
// Room for the three buttons macOS draws over the desktop window.
if (MAC && window.__TAURI__) titlebar.classList.add("traffic");

function windowButtons() {
  const tauri = window.__TAURI__;
  if (!tauri || MAC) return null;
  const current = tauri.window.getCurrentWindow();
  const button = (name, label, action, cls) =>
    h("button", { class: cls, title: label, "aria-label": label, onclick: action }, icon(name, 13));
  return h("div", { class: "win" },
    button("min", "Minimise", () => current.minimize()),
    button("max", "Maximise", () => current.toggleMaximize()),
    button("close", "Close", () => current.close(), "close"));
}

function updateChip() {
  const { state, version, percent } = S.data.update;
  if (state === "installing") return h("span", { class: "chip" }, `Updating to ${version}, ${percent}%`);
  if (state !== "available") return null;
  return h("button", { class: "chip good", title: "Restarts Nexus", onclick: () => post("/update") }, `Update to ${version}`);
}

function drawFrame() {
  const where = { chat: S.room?.title ?? "Nexus", new: "New chat", dashboard: "Dashboard", settings: "Settings" }[S.view];
  titlebar.replaceChildren(...[
    h("img", { src: "/brand/nexus-mark.svg", alt: "", "data-tauri-drag-region": true }),
    h("span", { class: "crumb", "data-tauri-drag-region": true }, where),
    S.data.tunnel.running ? h("span", { class: "chip bad" }, "Exposed") : null,
    updateChip(),
    S.offline ? h("span", { class: "chip warn" }, "Reconnecting") : null,
    h("span", { class: "spacer", "data-tauri-drag-region": true }),
    windowButtons(),
  ].filter(Boolean));

  const nav = (label, name, onclick, active, extra) =>
    h("button", { class: active ? "nav active" : "nav", title: label, "aria-label": label, onclick }, icon(name), h("span", { class: "label" }, label), extra);
  side.replaceChildren(
    h("img", { class: "wordmark", src: "/brand/nexus-wordmark.svg", alt: "Nexus" }),
    h("img", { class: "wordmark-small", src: "/brand/nexus-mark.svg", alt: "Nexus" }),
    h("button", { class: "nav primary", title: "New chat", "aria-label": "New chat", onclick: () => go("new") }, icon("plus"), h("span", { class: "label" }, "New chat")),
    nav("Search", "search", palette, false, h("kbd", {}, `${CTRL} K`)),
    nav("Dashboard", "grid", () => go("dashboard"), S.view === "dashboard"),
    h("div", { class: "side-title" }, S.data.rooms.length ? "Recent" : ""),
    h("div", { class: "recents" }, S.data.rooms.slice(0, 30).map((room) => {
      const open = room.id === S.room?.id && S.view === "chat";
      return h("button", { class: open ? "nav active" : "nav", title: room.title, onclick: () => openRoom(room.id) },
        h("span", { class: "label" }, room.title), room.waiting && !open ? h("span", { class: "unread", title: "Needs you" }) : null);
    })),
    h("div", { class: "push" }),
    nav("Settings", "gear", () => go("settings"), S.view === "settings"));
}

/* Chats elsewhere that are waiting on the person, stacked in the corner. */
const needs = h("div", { class: "needs", "aria-live": "polite" });
document.body.append(needs);

function drawNeeds() {
  const waiting = S.data.rooms.filter((r) => r.waiting && !(r.id === S.room?.id && S.view === "chat")).slice(0, 3);
  const key = waiting.map((r) => r.id).join();
  if (needs.dataset.key === key) return;
  const before = new Set((needs.dataset.key ?? "").split(","));
  needs.dataset.key = key;
  needs.replaceChildren(...waiting.map((room, i) => h("button", { class: "need", style: `--i:${i}`, onclick: () => openRoom(room.id) },
    icon("shield"), h("span", {}, h("b", {}, "Needs your approval"), h("small", {}, room.title)), icon("chevron", 13))));
  [...needs.children].forEach((card, i) => {
    if (!before.has(waiting[i].id)) play(card, [{ opacity: 0, transform: "translateX(40px) scale(.9)" }, {}], 380);
  });
}

let shown = "";

/** Builds the current view from scratch. */
app.render = () => {
  if (S.view === "chat" && !S.room) S.view = "new";
  drawFrame();
  drawNeeds();
  const chat = S.view === "chat";
  main.style.gridTemplateColumns = chat ? "" : "minmax(0,1fr)";
  const views = { dashboard: mountDashboard, settings: mountSettings, new: mountNewChat };
  if (!(chat && S.browser)) unmountBrowser();
  // The browser and the side panel share the space on the right.
  const beside = () => (S.browser ? mountBrowser() : S.panel ? mountPanel() : null);
  main.replaceChildren(...(chat ? [mountChat(), beside()].filter(Boolean) : [views[S.view]()]));
  if (chat && !S.browser) loadPage();
  const view = `${S.view}:${S.room?.id}`;
  if (view !== shown) play(main, [{ opacity: 0, transform: "translateY(6px)" }, { opacity: 1, transform: "none" }], 260);
  shown = view;
};

/** Refreshes what is on screen without throwing away anything being typed. */
app.update = () => {
  drawFrame();
  drawNeeds();
  ({ chat: () => { updateChat(); updatePanel(); }, new: updateNewChat, dashboard: updateDashboard, settings: updateSettings })[S.view]();
  glide(document.body);
  updateOverlays();
};

/* Live updates. Messages arrive whole; other changes are fetched again, at most
   a few times a second. */
let wanted = { state: false, room: false };
let timer = 0;

function refresh(part) {
  wanted[part] = true;
  timer ||= setTimeout(async () => {
    const { state, room } = wanted;
    wanted = { state: false, room: false };
    timer = 0;
    const before = JSON.stringify(S.data);
    try {
      if (state) await loadState();
      if (room && S.room) await loadRoom(S.room.id);
    } catch {
      // The chat was deleted, or the hub is restarting.
      if (S.room && !S.data.rooms.some((r) => r.id === S.room.id)) {
        S.room = null;
        S.messages = [];
        return app.render();
      }
    }
    // A redraw moves focus and hover, so skip it when nothing is new.
    if (room || JSON.stringify(S.data) !== before) app.update();
  }, 120);
}

/* A message seen for the first time. Approvals have their own sound. */
function announce(message) {
  if (message.author === "you") chime("send");
  else if (message.author !== "system" && message.card?.type !== "approval") chime("reply");
}

function onEvent(event) {
  if (event.type === "message") {
    if (event.room === S.room?.id) {
      const at = S.messages.findIndex((m) => m.id === event.message.id);
      if (at < 0) {
        S.messages.push(event.message);
        announce(event.message);
      } else {
        S.messages[at] = event.message;
      }
      app.update();
    }
    refresh("state");
  } else if (event.type === "room") {
    refresh("state");
    if (event.room === S.room?.id) refresh("room");
  } else if (event.type === "rooms") {
    refresh("state");
    if (S.room) refresh("room");
  } else if (event.type === "browser") {
    if (event.room === S.room?.id) loadPage();
  } else if (event.type === "notify") {
    toast(event.body, "shield");
    chime(event.kind);
  } else {
    refresh("state");
    if (event.type === "reload") refresh("room");
  }
}

function listen() {
  const source = new EventSource("/api/events");
  source.onmessage = (e) => onEvent(JSON.parse(e.data));
  source.onopen = () => { if (S.offline) { S.offline = false; refresh("state"); refresh("room"); } };
  source.onerror = () => { S.offline = true; drawFrame(); };
}

document.addEventListener("keydown", (event) => {
  const ctrl = event.ctrlKey || event.metaKey;
  if (event.key === "Escape") close();
  else if (ctrl && event.key.toLowerCase() === "k") { event.preventDefault(); palette(); }
  else if (ctrl && event.key.toLowerCase() === "n") { event.preventDefault(); go("new"); }
  else if (ctrl && event.key === "." && S.room) { event.preventDefault(); post(`/rooms/${S.room.id}/control`, { action: "stop" }); }
});

async function start() {
  const intro = new URLSearchParams(location.search).has("intro");
  if (intro) history.replaceState(null, "", "/");
  try {
    await loadState();
  } catch (error) {
    document.getElementById("app").replaceChildren(h("p", { class: "empty" }, error.message));
    return;
  }
  const last = localStorage.getItem("nexus.room");
  const room = S.data.rooms.find((r) => r.id === last) ?? S.data.rooms[0];
  if (room) await loadRoom(room.id);
  app.render();
  // In the same task as the first render, so the app never shows before it.
  if (intro && animated()) {
    splash(() => (S.data.update.state === "installing" ? `Updating to ${S.data.update.version}…` : ""));
  }
  watchSliders();
  watchClicks();
  listen();
  // Presence fades without any event, so look now and then.
  setInterval(() => refresh("state"), 15_000);
}

start();
