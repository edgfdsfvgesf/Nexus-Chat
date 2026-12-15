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

// Choosing a project folder by looking for it.

import { h, icon, iconButton } from "../dom.js";
import { api } from "../store.js";
import { open, close } from "./overlays.js";

/** Resolves to the chosen path, or to null if the person changed their mind. */
export function pickFolder(start = "", title = "Choose a project folder") {
  return new Promise((resolve) => {
    let answer = null;
    let current = "";

    const path = h("input", { type: "text", class: "file-name", "aria-label": "Folder path", spellcheck: "false" });
    const up = iconButton("back", "Up one folder", () => show(up.dataset.to), { type: "button" });
    const places = h("nav", { class: "places", "aria-label": "Places" });
    const list = h("div", { class: "folders" });
    const note = h("span", { class: "hint grow" });
    const use = h("button", {
      class: "btn primary",
      type: "button",
      onclick: () => { answer = current; close(); },
    }, "Use this folder");

    async function show(target) {
      let listing;
      try {
        listing = await api("GET", `/folders?path=${encodeURIComponent(target ?? "")}`);
      } catch (error) {
        // A folder that has gone, or a half-typed path: start from home.
        if (!current) return show("");
        note.textContent = error.message;
        return;
      }
      current = listing.path;
      path.value = current;
      up.disabled = !listing.parent;
      up.dataset.to = listing.parent ?? "";
      note.textContent = listing.git ? "A git repository" : "";
      places.replaceChildren(...listing.places.map((place) =>
        h("button", { type: "button", class: place.path === current ? "nav active" : "nav", onclick: () => show(place.path) }, place.name)));
      list.replaceChildren(...(listing.folders.length
        ? listing.folders.map((folder) =>
            h("button", { type: "button", class: "folder", onclick: () => show(folder.path) }, icon("folder", 15), h("span", {}, folder.name)))
        : [h("p", { class: "empty" }, "No folders in here.")]));
      list.scrollTop = 0;
    }

    const go = (event) => { event.preventDefault(); show(path.value); };
    const box = h("div", { class: "dialog picker", role: "dialog", "aria-modal": "true", "aria-label": title },
      h("header", {}, h("b", {}, title), iconButton("close", "Close", close)),
      h("div", { class: "content" },
        h("form", { class: "path-bar", onsubmit: go }, up, path),
        h("div", { class: "browse" }, places, list)),
      h("footer", {}, note, h("button", { class: "btn ghost", type: "button", onclick: close }, "Cancel"), use));
    open(box);
    use.focus();
    show(start);
    new MutationObserver((_, watcher) => {
      if (box.isConnected) return;
      watcher.disconnect();
      resolve(answer);
    }).observe(document.getElementById("layer"), { childList: true });
  });
}
