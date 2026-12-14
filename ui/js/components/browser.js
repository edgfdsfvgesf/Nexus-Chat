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

// The chat's web browser: a live picture of the page the AIs are using, which
// you can click, scroll and type in yourself.

import { h, icon, iconButton } from "../dom.js";
import { S, app, api, post } from "../store.js";

const WIDTH = 1280;
const HEIGHT = 800;
const SPECIAL = new Set(["Enter", "Tab", "Escape", "Backspace", "Delete", "ArrowLeft", "ArrowUp", "ArrowRight",
  "ArrowDown", "PageUp", "PageDown", "Home", "End"]);
/** Chats where the person shut the browser, so it does not pop back up. */
const dismissed = new Set();

let parts = null;
let stream = null;

/** Where the hub says its result pages live. */
const RESULTS = "https://search.nexus.invalid/";
const base = () => `/rooms/${S.room.id}/browser`;
const send = (input) => post(base(), input);

function stop() {
  stream?.source.close();
  stream = null;
}

/** Keeps the live picture running only while there is something to show. */
function connect() {
  const room = S.room?.id;
  if (!parts?.root.isConnected || !room || !S.page) return stop();
  if (stream?.room === room && stream.source.readyState !== EventSource.CLOSED) return;
  stop();
  const source = new EventSource(`/api/rooms/${room}/browser/stream`);
  source.onmessage = (event) => {
    if (parts) {
      parts.screen.src = `data:image/jpeg;base64,${event.data}`;
      parts.view.classList.add("live");
    }
  };
  stream = { source, room };
}

function draw() {
  if (!parts?.root.isConnected || !S.room) return;
  const page = S.page;
  if (document.activeElement !== parts.address) parts.address.value = shown(page?.url ?? "");
  parts.back.disabled = parts.forward.disabled = parts.reload.disabled = parts.drop.disabled = !page;
  parts.bar.classList.toggle("busy", !!page?.busy);
  parts.status.textContent = page?.busy ? `${page.by} is browsing` : !page ? "" : page.url.startsWith(RESULTS) ? "Search results" : page.title || "Loading";
  parts.view.hidden = !page;
  parts.empty.hidden = !!page;
  if (!page) {
    parts.view.classList.remove("live");
    parts.screen.removeAttribute("src");
    parts.hint.textContent = !S.data.settings.browser.enabled ? "The browser is turned off in Settings."
      : !S.browserAvailable ? "The browser needs Microsoft Edge or Chrome, and neither was found."
      : "Type an address or a search above, or ask the AIs to look something up.";
  }
  connect();
}

/** A result page shows the words searched for, not the address it lives at. */
function shown(url) {
  return url.startsWith(RESULTS) ? new URL(url).searchParams.get("q") ?? url : url;
}

/** Fetches what the chat's browser is showing. */
export async function loadPage() {
  const room = S.room?.id;
  if (!room) return;
  const state = await api("GET", `/rooms/${room}/browser`).catch(() => null);
  if (!state || room !== S.room?.id) return;
  const opened = !S.page && state.page;
  S.page = state.page;
  S.browserAvailable = state.available;
  // Show it the first time an AI starts using it, if there is room.
  if (opened && state.page.busy && !S.browser && !dismissed.has(room) && window.innerWidth > 1000 && S.view === "chat") {
    S.browser = true;
    app.render();
  } else {
    draw();
  }
}

export function toggleBrowser() {
  S.browser = !S.browser;
  if (S.browser) dismissed.delete(S.room.id);
  else dismissed.add(S.room.id);
  app.render();
}

/** Where on the real page a point of the picture is. */
function point(event) {
  const box = parts.screen.getBoundingClientRect();
  return {
    x: ((event.clientX - box.left) / box.width) * WIDTH,
    y: ((event.clientY - box.top) / box.height) * HEIGHT,
  };
}

export function mountBrowser() {
  stop();
  const address = h("input", { type: "text", placeholder: "Search or type an address", "aria-label": "Address", spellcheck: "false" });
  const go = h("form", {
    class: "address",
    onsubmit: (event) => {
      event.preventDefault();
      if (!address.value.trim()) return;
      send({ action: "open", url: address.value });
      address.blur();
    },
  }, icon("globe", 14), address);

  const back = iconButton("back", "Back", () => send({ action: "back" }));
  const forward = iconButton("forward", "Forward", () => send({ action: "forward" }));
  const reload = iconButton("reload", "Reload", () => send({ action: "reload" }));
  const drop = iconButton("trash", "Close this page", () => send({ action: "close" }));
  const bar = h("div", { class: "browser-bar" }, back, forward, reload, go, drop,
    iconButton("close", "Hide the browser", toggleBrowser));

  let scrolled = 0;
  let scrolling = 0;
  const screen = h("img", { alt: "The page", draggable: "false" });
  const view = h("div", {
    class: "browser-view", tabindex: "0", "aria-label": "Live page. Click and type to use it.",
    onclick: (event) => { view.focus(); send({ action: "click", ...point(event) }); },
    onwheel: (event) => {
      event.preventDefault();
      scrolled += event.deltaY;
      const at = point(event);
      scrolling ||= setTimeout(() => {
        send({ action: "scroll", ...at, dy: scrolled });
        scrolled = 0;
        scrolling = 0;
      }, 80);
    },
    onkeydown: (event) => {
      if (event.ctrlKey || event.metaKey || event.altKey) return;
      if (SPECIAL.has(event.key)) send({ action: "key", key: event.key });
      else if (event.key.length === 1) send({ action: "text", text: event.key });
      else return;
      event.preventDefault();
      event.stopPropagation();
    },
    onpaste: (event) => send({ action: "text", text: event.clipboardData.getData("text") }),
  }, screen);

  const hint = h("p", {});
  const empty = h("div", { class: "browser-empty" }, icon("globe", 30), hint);
  const status = h("div", { class: "browser-status" });
  const root = h("aside", { class: "browser", "aria-label": "Web browser" }, bar, h("div", { class: "browser-body" }, view, empty), status);
  parts = { root, bar, address, back, forward, reload, drop, view, screen, empty, hint, status };
  queueMicrotask(() => { draw(); loadPage(); });
  return root;
}

export function unmountBrowser() {
  stop();
  parts = null;
}
