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

// The side panel: tasks, pinned brief, files and team.

import { h, icon, iconButton, count } from "../dom.js";
import { S, post, put, agent, presence, avatar } from "../store.js";
import { viewFile } from "./preview.js";
import { projectFiles, fileIcon } from "./projectfiles.js";
import { connectAgent, editAgent } from "./agents.js";
import { pickFolder } from "./folders.js";

const TABS = [["tasks", "Tasks"], ["brief", "Brief"], ["files", "Files"], ["team", "Team"]];
const NEXT = { todo: "doing", doing: "done", done: "todo" };

let root = null;
let body = null;

const base = () => `/rooms/${S.room.id}`;

/** A ring with one arc per task, filling as they are done. */
function progress(list) {
  const done = list.filter((t) => t.state === "done").length;
  const all = done === list.length;
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 36 36");
  svg.setAttribute("aria-hidden", "true");
  const around = 2 * Math.PI * 15;
  const part = around / list.length;
  const gap = list.length > 1 && !all ? Math.min(5, part * 0.45) : 0;
  list.forEach((_, i) => {
    const arc = document.createElementNS(ns, "circle");
    for (const [key, value] of Object.entries({ cx: 18, cy: 18, r: 15 })) arc.setAttribute(key, value);
    arc.setAttribute("stroke-dasharray", `${part - gap} ${around - part + gap}`);
    arc.setAttribute("stroke-dashoffset", String(-i * part));
    if (i < done) arc.setAttribute("class", "filled");
    svg.append(arc);
  });
  return h("div", { class: "progress" },
    h("span", {}, h("b", {}, all ? "All done" : "Progress"), h("small", {}, `${done} of ${list.length} done`)), svg);
}

function tasks() {
  const input = h("input", { type: "text", placeholder: "Add a task", "aria-label": "Add a task" });
  const add = (event) => {
    event.preventDefault();
    if (!input.value.trim()) return;
    post(`${base()}/tasks`, { title: input.value });
    input.value = "";
    input.blur();
  };
  return [
    S.room.tasks.length ? progress(S.room.tasks) : h("p", { class: "hint" }, "The AIs add tasks here as they plan. You can add your own."),
    S.room.tasks.map((task) => h("div", { class: `task ${task.state}`, "data-flip": `task-${S.room.id}-${task.id}` },
      h("button", { class: "box", "aria-label": `Change status of ${task.title}`, onclick: () => put(`${base()}/tasks/${task.id}`, { state: NEXT[task.state] }) },
        task.state === "done" ? icon("check", 12) : null),
      h("span", { class: "title" }, task.title),
      task.owner ? avatar(task.owner, true) : h("span", { class: "chip" }, "Open"),
      iconButton("close", "Remove task", () => put(`${base()}/tasks/${task.id}`, { state: null }), { class: "icon-btn remove" }))),
    h("form", { class: "add-row", onsubmit: add }, input, h("button", { class: "btn", type: "submit", "aria-label": "Add" }, icon("plus", 14))),
  ];
}

function brief() {
  const pins = S.messages.filter((m) => m.pinned);
  return [
    h("p", { class: "hint" }, "Every AI reads this on each of its turns."),
    h("textarea", {
      class: "brief", "aria-label": "Pinned brief", value: S.room.brief,
      placeholder: "Goals, decisions, rules to remember.",
      onchange: (e) => put(`${base()}/brief`, { text: e.target.value }),
    }),
    pins.length ? h("h2", {}, "Pinned messages") : null,
    pins.map((m) => h("button", {
      class: "pinned",
      onclick: () => document.querySelector(`[data-id="${m.id}"]`)?.scrollIntoView({ block: "center" }),
    }, icon("pin", 14), h("span", {}, m.text.slice(0, 90)))),
  ];
}

function files() {
  const list = [...S.room.files].reverse();
  return [
    list.length
      ? h("div", { class: "card" }, list.map((file) =>
          h("button", { class: "card-row", onclick: () => viewFile(S.room.id, file) },
            icon(fileIcon(file.name)), h("span", { class: "grow file-name" }, file.name),
            file.by === "you" ? h("span", { class: "hint" }, "You") : avatar(file.by, true))))
      : h("p", { class: "hint" }, "Files you or the AIs share appear here. Drop one on the chat to add it."),
    h("h2", {}, "Project folder"),
    S.room.folder
      ? [h("p", { class: "file-name", style: "overflow-wrap:anywhere" }, S.room.folder),
         projectFiles(S.room.id),
         h("p", { class: "hint" }, "Files outside this folder need your approval before an AI can share them.")]
      : [h("p", { class: "hint" }, "This chat has no project folder, so there are no change records or undo."),
         h("button", {
           class: "btn",
           onclick: async () => {
             const path = await pickFolder(S.data.settings.general.default_folder);
             if (path) await put(base(), { folder: path });
           },
         }, "Choose a folder")],
  ];
}

/* What one AI has been doing, in a line. */
function doing(a, p) {
  const used = a.usage;
  if (!used?.calls) return `${a.client || "AI"}, ${p.calls_last_hour} calls this hour`;
  const cost = used.cost ? `, about $${used.cost.toFixed(2)}` : "";
  return `${count(used.input + used.output)} tokens this month${cost}`;
}

function person(id) {
  const a = agent(id);
  const p = presence(id);
  const members = S.room.members;
  return h("div", { class: "person" },
    avatar(id),
    h("div", {}, a.name, h("small", {}, doing(a, p))),
    a.usage?.blocked
      ? h("button", { class: "btn", title: "It has reached its monthly limit", onclick: () => editAgent(id) }, "At its limit")
      : p.present
        ? h("span", { class: "chip good" }, a.role === "lurker" ? "Lurking" : "Here")
        : h("button", { class: "btn", onclick: () => connectAgent(id) }, "Connect"),
    members.length > 1
      ? iconButton("close", `Take ${a.name} out of this chat`, () => put(base(), { members: members.filter((m) => m !== id) }), { class: "icon-btn remove" })
      : h("span", {}));
}

function choice(label, help, on, change, unavailable) {
  return h("div", { class: "choice" },
    h("div", {}, label, h("small", {}, help)),
    h("button", { class: "switch", role: "switch", "aria-label": label, "aria-checked": String(on), disabled: unavailable, onclick: change }));
}

function team() {
  const { conversation } = S.data.settings;
  const others = S.data.agents.filter((a) => !S.room.members.includes(a.id));
  return [
    h("h2", {}, "In this chat"),
    S.room.members.map(person),
    others.length
      ? h("div", { class: "picks" }, others.map((a) =>
          h("button", {
            class: "pick", type: "button", title: `Add ${a.name} to this chat`,
            onclick: () => put(base(), { members: [...S.room.members, a.id] }),
          }, icon("plus", 12), a.name)))
      : null,
    h("h2", {}, "Working together"),
    choice("Check each other's changes",
      S.room.folder ? "After an AI changes files, another looks them over." : "Needs a project folder.",
      S.room.review, () => put(base(), { review: !S.room.review }),
      !S.room.review && (!S.room.folder || S.room.members.length < 2)),
    choice("A branch for each task",
      S.repository ? "Saves the project to a git branch when a task is done. What you have checked out is not touched." : "Needs a project folder that is a git repository.",
      S.room.branches, () => put(base(), { branches: !S.room.branches }),
      !S.room.branches && !S.repository),
    h("h2", {}, "Limits"),
    h("p", { class: "hint" }, `Up to ${conversation.max_replies} replies per message from you. The chat sleeps after ${conversation.sleep_minutes} quiet minutes, so idle AIs stop using your plan.`),
    h("h2", {}, "File locks"),
    S.room.locks.length
      ? S.room.locks.map((l) => h("div", { class: "pinned" }, icon("lock", 14), h("span", { class: "file-name", style: "flex:1" }, l.path), avatar(l.owner, true)))
      : h("p", { class: "hint" }, "No files are locked."),
  ];
}

const VIEWS = { tasks, brief, files, team };

export function updatePanel() {
  if (!body?.isConnected || !S.panel || !S.room) return;
  root.querySelectorAll(".panel-tabs button").forEach((b) => b.setAttribute("aria-selected", String(b.dataset.tab === S.panel)));
  // Don't rebuild under someone's cursor.
  const focused = document.activeElement;
  if (body.contains(focused) && focused.matches("input, textarea") && (focused.value || focused.tagName === "TEXTAREA")) return;
  body.replaceChildren(...VIEWS[S.panel]().flat(Infinity).filter(Boolean));
}

export function mountPanel() {
  body = h("div", { class: "panel-body" });
  root = h("aside", { class: "panel", "aria-label": "Chat details" },
    h("div", { class: "panel-tabs", role: "tablist" }, TABS.map(([id, label]) =>
      h("button", { role: "tab", "data-tab": id, onclick: () => { S.panel = id; document.activeElement.blur(); updatePanel(); } }, label))),
    body);
  queueMicrotask(updatePanel);
  return root;
}
