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

// Dialogs and the file and change viewers. Dialogs stack; Escape closes the top one.

import { h, icon, iconButton, size } from "../dom.js";
import { api, attempt, post } from "../store.js";
import { markdown } from "../markdown.js";
import { play } from "../motion.js";

const layer = () => document.getElementById("layer");
const stack = [];

export function close() {
  const top = stack.pop();
  if (!top) return false;
  const gone = play(top.veil, [{ opacity: 1 }, { opacity: 0 }], 140);
  if (gone) {
    top.veil.style.pointerEvents = "none";
    gone.finished.then(() => top.veil.remove());
  } else {
    top.veil.remove();
  }
  top.returnFocus?.focus?.();
  return true;
}

/** Shows `box` over a veil. `update` is called when the hub reports a change. */
/* Where the last click landed, so a dialog can grow out of it. */
let origin = null;
addEventListener("pointerdown", (e) => { origin = { x: e.clientX, y: e.clientY }; }, true);

export function open(box, { top = false, update } = {}) {
  const veil = h("div", { class: top ? "veil top" : "veil", onclick: (e) => e.target === veil && close() }, box);
  stack.push({ veil, update, returnFocus: document.activeElement });
  layer().append(veil);
  play(veil, [{ opacity: 0 }, { opacity: 1 }], 180);
  const at = box.getBoundingClientRect();
  if (origin) box.style.transformOrigin = `${origin.x - at.left}px ${origin.y - at.top}px`;
  play(box, [{ transform: "scale(.82)", opacity: 0 }, { transform: "none", opacity: 1 }], 320);
}

export function updateOverlays() {
  stack.forEach((entry) => entry.update?.());
}

export function dialog(title, content, { footer, narrow, update } = {}) {
  const box = h("div", { class: narrow ? "dialog narrow" : "dialog", role: "dialog", "aria-modal": "true", "aria-label": title },
    h("header", {}, h("b", {}, title), iconButton("close", "Close", close)),
    h("div", { class: "content" }, content),
    footer ? h("footer", {}, footer) : h("span"));
  open(box, { update });
  (box.querySelector(".content input, .content textarea, .content select") || box.querySelector("button")).focus();
  return box;
}

export function confirm(title, text, label, style = "danger") {
  return new Promise((resolve) => {
    let answer = false;
    const done = (value) => () => { answer = value; close(); };
    const box = h("div", { class: "dialog narrow", role: "alertdialog", "aria-modal": "true", "aria-label": title },
      h("header", {}, h("b", {}, title)),
      h("div", { class: "content" }, h("p", {}, text)),
      h("footer", {},
        h("button", { class: "btn ghost", onclick: done(false) }, "Cancel"),
        h("button", { class: `btn ${style}`, onclick: done(true) }, label)));
    open(box);
    box.querySelector("button").focus();
    // Resolves however the dialog is dismissed.
    new MutationObserver((_, watcher) => {
      if (box.isConnected && stack.some((entry) => entry.veil.contains(box))) return;
      watcher.disconnect();
      resolve(answer);
    }).observe(layer(), { childList: true });
  });
}

export function viewFile(roomId, file) {
  const url = `/api/rooms/${roomId}/files/${file.id}`;
  const body = h("div", {});
  dialog(file.name, body, {
    footer: [
      h("span", { class: "hint" }, `${size(file.size)}`),
      h("a", { class: "btn", href: url, download: file.name }, icon("download", 14), "Save a copy"),
    ],
  });
  if (file.mime.startsWith("image/")) {
    body.append(h("img", { src: url, alt: file.name }));
  } else if (file.size > 400_000 || /^(video|audio)\/|\/(pdf|zip|octet-stream)$/.test(file.mime)) {
    body.append(h("p", { class: "hint" }, "This file can't be previewed here. Save a copy to open it."));
  } else {
    attempt(async () => {
      const text = await (await fetch(url)).text();
      body.append(file.mime === "text/markdown" ? h("div", { class: "doc" }, markdown(text)) : h("pre", { class: "code" }, text));
    });
  }
}

export async function viewChanges(roomId, message) {
  const lines = await attempt(() => api("GET", `/rooms/${roomId}/messages/${message.id}/diff`));
  if (!lines) return;
  const undone = message.card.undone;
  dialog("Changes made during this turn",
    h("div", { class: "diff" }, lines.map(([kind, text]) => h("div", { class: kind }, text))),
    {
      footer: [
        undone ? h("span", { class: "hint" }, "Already undone")
          : h("button", { class: "btn danger", onclick: () => { close(); post(`/rooms/${roomId}/messages/${message.id}/undo`); } }, icon("undo", 14), "Undo turn"),
        h("button", { class: "btn primary", onclick: close }, "Close"),
      ],
    });
}
