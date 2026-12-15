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
import { S, app, post, del, avatar, loadState, openRoom, presence } from "../store.js";
import { editAgent, connectAgent } from "../components/agents.js";
import { ask } from "../components/overlays.js";
import { pickFolder } from "../components/folders.js";
import { found } from "../components/found.js";

const MODES = [["structured", "Structured"], ["free", "Free talk"], ["side", "Side by side"]];
const EXAMPLES = [
  "Plan a small website with me, then build it",
  "Review this project and list what could break",
  "Help me name my app, and argue about the options",
];

let form = null;
let picks = null;
let readiness = null;
let teams = null;
let styles = null;
let thinking = null;
let discovered = null;
let empty = false;

const chosen = () => S.data.agents.filter((a) => form.members.has(a.id)).map((a) => a.id);
const sameTeam = (team) => team.mode === form.mode && [...team.members].sort().join() === chosen().sort().join();

function drawPicks() {
  picks.replaceChildren(
    ...S.data.agents.map((a) => h("button", {
      class: "pick",
      type: "button",
      "aria-pressed": String(form.members.has(a.id)),
      onclick: () => {
        if (!form.members.delete(a.id)) form.members.add(a.id);
        drawPicks();
        drawTeams();
      },
    }, avatar(a.id, true), a.name, presence(a.id).present ? h("i", { class: "ready", title: "Connected and waiting" }) : null)),
    h("button", { class: "pick", type: "button", onclick: () => editAgent(undefined, (id) => form.members.add(id)) }, icon("plus", 14), "Add an AI"));
  drawReadiness();
  drawThinking();
}

/* Which of the chosen AIs would not hear about this chat yet. */
function drawReadiness() {
  if (!readiness) return;
  const away = S.data.agents.filter((a) => form.members.has(a.id) && !presence(a.id).present);
  readiness.hidden = !away.length;
  readiness.replaceChildren(
    h("span", {}, `${away.map((a) => a.name).join(" and ")} ${away.length > 1 ? "are" : "is"} not connected. ${away.length > 1 ? "Each needs" : "It needs"} the setup prompt before it can take part.`),
    ...away.map((a) => h("button", { class: "btn", type: "button", onclick: () => connectAgent(a.id) }, `Set up ${a.name}`)));
}

/* Only means something with two or more AIs that take turns. */
function drawThinking() {
  if (!thinking) return;
  thinking.hidden = form.mode === "side" || form.members.size < 2;
  thinking.lastElementChild.setAttribute("aria-checked", String(form.together));
}

async function saveTeam() {
  const name = await ask("Save as a team", "Team name", "", "Save team");
  if (!name) return;
  await post("/teams", { name, members: chosen(), mode: form.mode });
  await loadState();
  drawTeams();
}

/* Teams saved before, one press to pick the same AIs and style. */
function drawTeams() {
  const saved = S.data.teams;
  const known = saved.some(sameTeam);
  const offer = form.members.size > 1 && !known;
  teams.hidden = !saved.length && !offer;
  teams.replaceChildren(
    h("span", {}, saved.length ? "Teams" : ""),
    ...saved.map((team) => h("span", { class: "team" },
      h("button", {
        class: "pick", type: "button", "aria-pressed": String(sameTeam(team)),
        onclick: () => {
          form.members = new Set(team.members);
          form.mode = team.mode;
          drawPicks();
          drawTeams();
          drawStyle();
        },
      }, team.name),
      h("button", {
        class: "icon-btn", type: "button", title: `Delete the team ${team.name}`, "aria-label": `Delete the team ${team.name}`,
        onclick: async () => {
          await del(`/teams/${team.id}`);
          await loadState();
          drawTeams();
        },
      }, icon("close", 12)))),
    ...(offer ? [h("button", { class: "btn ghost", type: "button", onclick: saveTeam }, "Save these as a team")] : []));
}

function drawStyle() {
  styles.replaceChildren(...MODES.map(([mode, label]) => h("button", {
    type: "button",
    "aria-pressed": String(mode === form.mode),
    onclick: () => {
      form.mode = mode;
      drawStyle();
      drawTeams();
      drawThinking();
    },
  }, label)));
}

async function start() {
  if (!form.members.size) return toast(S.data.agents.length ? "Pick at least one AI" : "Add an AI first", "shield");
  const made = await post("/rooms", { goal: form.goal, mode: form.mode, members: chosen(), folder: form.folder, together: form.together });
  if (!made) return;
  form = null;
  await loadState();
  await openRoom(made.id);
}

export function updateNewChat() {
  if (!picks?.isConnected && !discovered?.isConnected) return;
  // The first AI changes what this screen is for.
  if (empty !== !S.data.agents.length) return app.render();
  if (empty) return discovered.redraw();
  drawPicks();
  drawTeams();
}

export function mountNewChat() {
  form ??= {
    goal: "",
    folder: S.data.settings.general.default_folder,
    mode: S.data.settings.conversation.default_mode,
    members: new Set(S.data.agents.map((a) => a.id)),
    together: S.data.settings.conversation.think_together,
  };
  const add = (id) => form.members.add(id);
  empty = !S.data.agents.length;
  if (empty) {
    picks = null;
    discovered = found(add);
    return h("div", { class: "fresh" }, h("div", { class: "fresh-box" },
      h("h1", {}, "Add your first AI to begin"),
      h("p", { class: "hint" }, "Nexus looked for the ones already on this computer."),
      discovered));
  }
  discovered = null;
  const goal = h("textarea", {
    placeholder: "What should the team do? Leave empty and they will ask.", "aria-label": "Goal", value: form.goal,
    oninput: () => { form.goal = goal.value; },
    onkeydown: (e) => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) start(); },
  });
  // Until an AI has answered somewhere, offer something to try.
  const examples = S.data.rooms.some((r) => r.answered) ? null : h("div", { class: "examples" },
    EXAMPLES.map((text) => h("button", { type: "button", class: "chip", onclick: () => { goal.value = form.goal = text; goal.focus(); } }, text)));
  const folder = h("input", { type: "text", value: form.folder, placeholder: "Optional: full path to the project", "aria-label": "Project folder", oninput: () => { form.folder = folder.value; } });
  const browse = async () => {
    const path = await pickFolder(form.folder);
    if (path) folder.value = form.folder = path;
  };
  styles = h("div", { class: "seg" });
  drawStyle();
  thinking = h("div", { class: "choice" },
    h("div", {}, "Think together first", h("small", {}, "Everyone answers your message at once, then they discuss it in turns.")),
    h("button", {
      class: "switch", type: "button", role: "switch", "aria-label": "Think together first",
      onclick: () => {
        form.together = !form.together;
        drawThinking();
      },
    }));
  picks = h("div", { class: "picks" });
  readiness = h("div", { class: "readiness hint" });
  drawPicks();
  teams = h("div", { class: "field teams" });
  drawTeams();
  return h("div", { class: "fresh" }, h("div", { class: "fresh-box" },
    h("h1", {}, "Start a chat with your team"),
    goal,
    examples,
    picks,
    readiness,
    teams,
    h("div", { class: "field" }, h("span", {}, "Style"), styles),
    thinking,
    h("div", { class: "field" }, h("span", {}, "Folder"), folder, h("button", { class: "btn", type: "button", onclick: browse }, "Browse")),
    h("div", { class: "field", style: "justify-content:flex-end" }, h("button", { class: "btn primary", onclick: start }, "Start chat"))));
}
