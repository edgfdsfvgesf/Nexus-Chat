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

// Every AI and every chat at a glance.

import { h, icon, iconButton, toast, count } from "../dom.js";
import { S, app, del, agent, presence, avatar, openRoom, loadState } from "../store.js";
import { editAgent, connectAgent } from "../components/agents.js";

let content = null;

export function agentList() {
  if (!S.data.agents.length) return h("p", { class: "hint" }, "No AIs yet. Add one to start a chat.");
  return h("div", { class: "list" }, S.data.agents.map((a) => {
    const p = presence(a.id);
    return h("div", { class: "line" }, avatar(a.id),
      h("div", { class: "grow" }, a.name, h("small", {}, [
        a.client || "AI",
        p.status || (p.present ? "connected" : "not connected"),
        a.usage?.calls ? `${count(a.usage.input + a.usage.output)} tokens this month` : null,
      ].filter(Boolean).join(", "))),
      p.present ? h("span", { class: "chip good" }, "Here") : null,
      a.kind === "model" ? null : h("button", { class: "btn", onclick: () => connectAgent(a.id) }, "Setup"),
      h("button", { class: "btn ghost", onclick: () => editAgent(a.id) }, "Edit"));
  }));
}

/** Hides the chat at once and deletes it when the chance to undo has passed. */
async function remove(room) {
  S.hidden.add(room.id);
  if (S.room?.id === room.id) {
    S.room = null;
    S.messages = [];
  }
  const refresh = async () => {
    await loadState();
    app.update();
  };
  await refresh();
  toast(`Deleted "${room.title.slice(0, 40)}"`, "trash", {
    ms: 6000,
    undo: () => { S.hidden.delete(room.id); refresh(); },
    after: async () => {
      await del(`/rooms/${room.id}`);
      S.hidden.delete(room.id);
    },
  });
}

function draw() {
  content.replaceChildren(
    h("div", { class: "page-head" }, h("h1", {}, "Dashboard"), h("span", { class: "spacer" }),
      h("button", { class: "btn", onclick: () => editAgent() }, icon("plus", 14), "Add an AI")),
    agentList(),
    h("h1", { style: "font-size:15px" }, "Chats"),
    S.data.rooms.length
      ? h("div", { class: "list" }, S.data.rooms.map((room) => h("div", { class: "line" },
          h("div", { class: "grow" }, room.title,
            h("small", {}, `${room.members.map((id) => agent(id).name).join(", ")} · ${room.messages} messages · ${new Date(room.updated).toLocaleDateString()}`)),
          room.waiting ? h("span", { class: "chip warn" }, "Needs you") : null,
          h("button", { class: "btn ghost", onclick: () => openRoom(room.id) }, "Open"),
          h("a", { class: "icon-btn", href: `/api/rooms/${room.id}/export/json`, download: "", title: "Export", "aria-label": `Export ${room.title}` }, icon("download")),
          iconButton("trash", "Delete chat", () => remove(room)))))
      : h("p", { class: "hint" }, "No chats yet."));
}

export function updateDashboard() {
  if (content?.isConnected) draw();
}

export function mountDashboard() {
  content = h("div", { class: "page-inner" });
  draw();
  return h("div", { class: "page" }, content);
}
