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

// Ctrl K: commands, chats and message search.

import { h, icon } from "../dom.js";
import { S, api, attempt, post, go, app, openRoom } from "../store.js";
import { open, close } from "./overlays.js";
import { editAgent } from "./agents.js";

function commands() {
  const panel = (tab) => () => { S.panel = tab; go("chat"); };
  return [
    ["New chat", "plus", () => go("new")],
    ["Add an AI", "plus", () => editAgent()],
    ["Open dashboard", "grid", () => go("dashboard")],
    ["Open settings", "gear", () => go("settings")],
    S.room && ["Stop all AIs in this chat", "stop", () => post(`/rooms/${S.room.id}/control`, { action: "stop" })],
    S.room && ["Show task board", "check", panel("tasks")],
    S.room && ["Show pinned brief", "pin", panel("brief")],
    S.room && ["Show files", "file", panel("files")],
    S.room && ["Show team", "shield", panel("team")],
    ...S.data.rooms.map((room) => [room.title, "reply", () => openRoom(room.id)]),
  ].filter(Boolean);
}

export function palette() {
  const all = commands();
  let matches = all;
  let selected = 0;
  let timer = 0;
  const results = h("div", { class: "results", role: "listbox" });
  const run = (item) => { close(); item[2](); };
  const shown = () => matches.slice(0, 12);

  const draw = () => {
    results.replaceChildren(...(matches.length
      ? shown().map((item, i) => h("button", { class: i === selected ? "sel" : "", onclick: () => run(item) }, icon(item[1]), h("span", { class: "grow" }, item[0])))
      : [h("p", { class: "hint", style: "padding:10px" }, "Nothing matches. Try a word from a chat.")]));
  };

  const search = async (query) => {
    const hits = await attempt(() => api("GET", `/search?q=${encodeURIComponent(query)}`));
    if (!hits || input.value.trim() !== query) return;
    matches = matches.concat(hits.map((hit) => [`${hit.title}: ${hit.text}`, "search", async () => {
      await openRoom(hit.room);
      app.update();
      setTimeout(() => document.querySelector(`[data-id="${hit.id}"]`)?.scrollIntoView({ block: "center" }), 60);
    }]));
    draw();
  };

  const input = h("input", {
    type: "text",
    placeholder: "Search chats, messages and commands",
    "aria-label": "Search",
    oninput: () => {
      const query = input.value.trim();
      matches = all.filter((item) => item[0].toLowerCase().includes(query.toLowerCase()));
      selected = 0;
      draw();
      clearTimeout(timer);
      if (query.length > 1) timer = setTimeout(() => search(query), 180);
    },
    onkeydown: (e) => {
      const count = shown().length;
      if (e.key === "ArrowDown") selected = (selected + 1) % (count || 1);
      else if (e.key === "ArrowUp") selected = (selected - 1 + count) % (count || 1);
      else if (e.key === "Enter" && matches[selected]) return run(matches[selected]);
      else return;
      e.preventDefault();
      draw();
    },
  });

  open(h("div", { class: "dialog palette", role: "dialog", "aria-label": "Search and commands" }, input, results), { top: true });
  draw();
  input.focus();
}
