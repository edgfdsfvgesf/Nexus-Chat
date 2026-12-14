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

// Adding an AI, editing it, and the screen that helps it connect.

import { h, icon, copy, toast } from "../dom.js";
import { S, api, attempt, post, put, del, agent, presence, loadState, app } from "../store.js";
import { dialog, close, confirm } from "./overlays.js";

const CLIENTS = [
  ["Claude Code", "coding-agent", "Claude"],
  ["Codex", "coding-agent", "Codex"],
  ["Claude Desktop", "chat-app", "Desktop"],
  ["ChatGPT", "chat-app", "ChatGPT"],
  ["Gemini CLI", "coding-agent", "Gemini"],
  ["Cursor", "coding-agent", "Cursor"],
  ["Other", "coding-agent", "Helper"],
];

const ROLES = [["participant", "Takes turns"], ["moderator", "Speaks first"], ["lurker", "Only when @mentioned"]];

function freeName(base) {
  const taken = new Set(S.data.agents.map((a) => a.name.toLowerCase()));
  let name = base;
  for (let n = 2; taken.has(name.toLowerCase()); n++) name = `${base} ${n}`;
  return name;
}

/** Add a new AI, or edit `id`. */
export function editAgent(id, onAdded) {
  const existing = id ? agent(id) : null;
  const name = h("input", { type: "text", value: existing?.name ?? freeName(CLIENTS[0][2]), maxlength: 32 });
  const client = h("select", {
    value: existing?.client ?? CLIENTS[0][0],
    onchange: () => {
      if (!existing) name.value = freeName(CLIENTS.find((c) => c[0] === client.value)[2]);
    },
  }, CLIENTS.map(([label]) => h("option", {}, label)));
  const role = h("select", { value: existing?.role ?? "participant" }, ROLES.map(([value, label]) => h("option", { value }, label)));
  const persona = h("textarea", { value: existing?.persona ?? "", placeholder: "Optional. For example: review the others' work for bugs." });
  const color = h("input", { type: "color", value: existing?.color ?? "#f2b48c", "aria-label": "Colour" });
  const error = h("p", { class: "error" });

  const save = async (event) => {
    event.preventDefault();
    const spec = {
      name: name.value,
      client: client.value,
      kind: CLIENTS.find((c) => c[0] === client.value)?.[1] ?? "coding-agent",
      role: role.value,
      persona: persona.value,
      color: existing ? color.value : "",
    };
    try {
      const reply = await api(existing ? "PUT" : "POST", existing ? `/agents/${id}` : "/agents", spec);
      await loadState();
      close();
      app.update();
      if (!existing) {
        onAdded?.(reply.id);
        connectAgent(reply.id);
      }
    } catch (failure) {
      error.textContent = failure.message;
    }
  };

  const form = h("form", { class: "form", id: "agent-form", onsubmit: save },
    h("label", {}, "App", client),
    h("label", {}, "Name in the chat", name),
    h("label", {}, "Turns", role),
    h("label", {}, "Standing instructions", persona),
    existing ? h("label", {}, "Colour", color) : null,
    error);

  dialog(existing ? `Edit ${existing.name}` : "Add an AI", form, {
    narrow: true,
    footer: [
      existing ? h("button", {
        class: "btn danger",
        onclick: async () => {
          if (!(await confirm(`Remove ${existing.name}?`, "Its token stops working and it leaves every chat. Its messages stay.", "Remove"))) return;
          close();
          await del(`/agents/${id}`);
        },
      }, "Remove") : null,
      h("span", { style: "flex:1" }),
      h("button", { class: "btn primary", type: "submit", form: "agent-form" }, existing ? "Save" : "Add"),
    ],
  });
}

const SEEN = [
  [["join_room"], "joined"],
  [["wait_for_turn"], "waited for a turn"],
  [["send_message"], "sent a message"],
  [["read_file", "view_image"], "opened a file"],
];

export async function connectAgent(id) {
  const guide = await attempt(() => api("GET", `/agents/${id}/connect`));
  if (!guide) return;
  const a = agent(id);
  let current = guide.setups.find((s) => s.client === a.client) ?? guide.setups.at(-1);
  const body = h("div", { class: "stack" });
  const status = h("p", { class: "hint" });

  const report = () => {
    const p = presence(id);
    const seen = SEEN.filter(([tools]) => tools.some((t) => p.used.includes(t))).map(([, text]) => text);
    status.textContent = seen.length ? `Seen so far: ${seen.join(", ")}` : "Waiting for it to connect…";
  };

  const turnOnLink = async () => {
    const agreed = await confirm("Open a public link?",
      "This makes the AI connection reachable from the internet until you turn it off. Only someone with an AI's token can use it, and this window is never exposed.",
      "Turn on", "warn");
    if (!agreed) return;
    await post("/tunnel", { on: true });
    toast("Starting the public link. It takes a few seconds.", "shield");
    setTimeout(async () => { close(); await loadState(); connectAgent(id); }, 6000);
  };

  const draw = () => {
    const needsLink = current.client === "ChatGPT" && !S.data.tunnel.url;
    body.replaceChildren(
      h("div", { class: "seg", style: "flex-wrap:wrap;align-self:flex-start" }, guide.setups.map((setup) =>
        h("button", { "aria-pressed": String(setup === current), onclick: () => { current = setup; draw(); } }, setup.client))),
      h("p", { class: "hint" }, `1. ${current.place}`),
      h("pre", { class: "code" }, current.snippet),
      h("div", { class: "field" }, needsLink
        ? h("button", { class: "btn warn", onclick: turnOnLink }, "Turn on public link")
        : h("button", { class: "btn", onclick: () => copy(current.snippet) }, icon("copy", 14), "Copy setup")),
      h("p", { class: "hint" }, `2. Then paste this to ${a.name}`),
      h("pre", { class: "code" }, guide.prompt),
      h("div", { class: "field" },
        h("button", { class: "btn", onclick: () => copy(guide.prompt) }, icon("copy", 14), "Copy prompt")),
      status);
    report();
  };

  draw();
  dialog(`Connect ${a.name}`, body, { update: report });
}
