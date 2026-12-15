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

/* The project folder, listed in the side panel so what the AIs make can be opened. */

import { api } from "../store.js";
import { h, icon, size } from "../dom.js";
import { kindOf, viewProjectFile } from "./preview.js";

const FRESH_MS = 4000;
const ICONS = { image: "image", video: "play", audio: "sound", model: "cube" };

/* Where each chat's list is, and what was last seen there. */
const seen = new Map();

export const fileIcon = (name) => ICONS[kindOf(name)] ?? "file";

export function projectFiles(roomId) {
  if (!seen.has(roomId)) seen.set(roomId, { path: "", entries: null, at: 0 });
  const state = seen.get(roomId);
  const element = h("div", { class: "project-files" });

  const go = (path) => {
    Object.assign(state, { path, entries: null, at: 0 });
    refresh();
  };

  const draw = () => {
    const parts = state.path.split("/").filter(Boolean);
    element.replaceChildren(
      parts.length
        ? h("button", { class: "btn ghost up", onclick: () => go(parts.slice(0, -1).join("/")) }, icon("back", 14), parts.join(" / "))
        : "",
      !state.entries ? h("p", { class: "hint" }, "Looking...")
        : !state.entries.length ? h("p", { class: "hint" }, "Nothing here yet.")
          : h("div", { class: "card" }, state.entries.map((entry) => {
            const path = state.path ? `${state.path}/${entry.name}` : entry.name;
            return h("button", { class: "card-row", onclick: () => entry.folder ? go(path) : viewProjectFile(roomId, path, entry.size) },
              icon(entry.folder ? "folder" : fileIcon(entry.name)),
              h("span", { class: "grow file-name" }, entry.name),
              entry.folder ? null : h("span", { class: "hint" }, size(entry.size)));
          })));
  };

  const refresh = async () => {
    draw();
    if (Date.now() - state.at < FRESH_MS) return;
    state.at = Date.now();
    const path = state.path;
    try {
      const entries = await api("GET", `/rooms/${roomId}/project?path=${encodeURIComponent(path)}`);
      if (state.path !== path) return;
      state.entries = entries;
    } catch {
      // The folder was moved or removed.
      state.entries = [];
      state.path = "";
    }
    // The panel may have redrawn while this was loading.
    document.querySelector(".project-files")?.replaceWith(projectFiles(roomId));
  };

  draw();
  if (Date.now() - state.at >= FRESH_MS) queueMicrotask(refresh);
  return element;
}
