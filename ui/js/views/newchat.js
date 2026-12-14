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

// The new chat screen.

import { h, icon, toast } from "../dom.js";
import { S, post, avatar, loadState, openRoom } from "../store.js";
import { editAgent } from "../components/agents.js";

let form = null;
let picks = null;

function drawPicks() {
  picks.replaceChildren(
    ...S.data.agents.map((a) => h("button", {
      class: "pick",
      type: "button",
      "aria-pressed": String(form.members.has(a.id)),
      onclick: () => {
        if (!form.members.delete(a.id)) form.members.add(a.id);
        drawPicks();
      },
    }, avatar(a.id, true), a.name)),
    h("button", { class: "pick", type: "button", onclick: () => editAgent(undefined, (id) => form.members.add(id)) }, icon("plus", 14), "Add an AI"));
}

async function start() {
  if (!form.members.size) return toast(S.data.agents.length ? "Pick at least one AI" : "Add an AI first", "shield");
  const made = await post("/rooms", {
    goal: form.goal,
    mode: form.mode,
    members: S.data.agents.filter((a) => form.members.has(a.id)).map((a) => a.id),
    folder: form.folder,
  });
  if (!made) return;
  form = null;
  await loadState();
  await openRoom(made.id);
}

export function updateNewChat() {
  if (picks?.isConnected) drawPicks();
}

export function mountNewChat() {
  form ??= {
    goal: "",
    folder: S.data.settings.general.default_folder,
    mode: S.data.settings.conversation.default_mode,
    members: new Set(S.data.agents.map((a) => a.id)),
  };
  const goal = h("textarea", {
    placeholder: "What should the team do? Leave empty and they will ask.", "aria-label": "Goal", value: form.goal,
    oninput: () => { form.goal = goal.value; },
    onkeydown: (e) => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) start(); },
  });
  const folder = h("input", { type: "text", value: form.folder, placeholder: "Optional: full path to the project", "aria-label": "Project folder", oninput: () => { form.folder = folder.value; } });
  const style = h("div", { class: "seg" }, [["structured", "Structured"], ["free", "Free talk"], ["side", "Side by side"]].map(([mode, text]) =>
    h("button", {
      type: "button",
      "aria-pressed": String(mode === form.mode),
      onclick: (e) => {
        form.mode = mode;
        style.querySelectorAll("button").forEach((b) => b.setAttribute("aria-pressed", String(b === e.currentTarget)));
      },
    }, text)));
  picks = h("div", { class: "picks" });
  drawPicks();
  return h("div", { class: "fresh" }, h("div", { class: "fresh-box" },
    h("h1", {}, S.data.agents.length ? "Start a chat with your team" : "Add your first AI to begin"),
    goal,
    picks,
    h("div", { class: "field" }, h("span", {}, "Style"), style),
    h("div", { class: "field" }, h("span", {}, "Folder"), folder),
    h("div", { class: "field", style: "justify-content:flex-end" }, h("button", { class: "btn primary", onclick: start }, "Start chat"))));
}
