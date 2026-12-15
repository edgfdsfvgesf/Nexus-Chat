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

import { h, icon, copy, toast, count } from "../dom.js";
import { S, api, attempt, post, put, del, agent, presence, loadState, app } from "../store.js";
import { dialog, close, confirm } from "./overlays.js";

export const CLIENTS = [
  ["Claude Code", "coding-agent", "Claude"],
  ["Codex", "coding-agent", "Codex"],
  ["Claude Desktop", "chat-app", "Desktop"],
  ["ChatGPT", "chat-app", "ChatGPT"],
  ["Gemini CLI", "coding-agent", "Gemini"],
  ["Cursor", "coding-agent", "Cursor"],
  ["Other", "coding-agent", "Helper"],
];

/* Models Nexus runs itself: preset, name in the chat, server address. */
const MODELS = [
  ["Ollama", "Local", "http://localhost:11434/v1"],
  ["LM Studio", "Local", "http://localhost:1234/v1"],
  ["OpenAI API", "GPT", "https://api.openai.com/v1"],
  ["Anthropic API", "Claude", "https://api.anthropic.com/v1"],
  ["Gemini API", "Gemini", "https://generativelanguage.googleapis.com/v1beta/openai"],
  ["OpenRouter", "Router", "https://openrouter.ai/api/v1"],
  ["Other model server", "Model", ""],
];

const SIDE = 128;

/* The middle square of a chosen image, shrunk to the size avatars need. */
async function shrink(file) {
  const image = await createImageBitmap(file);
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = SIDE;
  const side = Math.min(image.width, image.height);
  const context = canvas.getContext("2d");
  context.imageSmoothingQuality = "high";
  context.drawImage(image, (image.width - side) / 2, (image.height - side) / 2, side, side, 0, 0, SIDE, SIDE);
  return canvas.toDataURL("image/webp", 0.9);
}

/* The picture row of the form. `value()` is what to save. */
function pictureField(initial, letter) {
  let picture = initial;
  const preview = h("span", { class: "avatar large" });
  const choose = h("button", { class: "btn", type: "button", onclick: () => file.click() }, "Choose picture");
  const remove = h("button", { class: "btn", type: "button", onclick: () => { picture = ""; show(); } }, "Remove picture");
  const show = () => {
    preview.replaceChildren(picture ? h("img", { src: picture, alt: "" }) : letter());
    remove.hidden = !picture;
  };
  const file = h("input", {
    type: "file", accept: "image/png,image/jpeg,image/webp,image/gif", hidden: true,
    onchange: async () => {
      const [chosen] = file.files;
      file.value = "";
      if (!chosen) return;
      try {
        picture = await shrink(chosen);
        show();
      } catch {
        toast("That file is not a picture Nexus can read.");
      }
    },
  });
  show();
  return { row: h("div", { class: "picture-field" }, preview, choose, remove, file), value: () => picture, refresh: show };
}

/* The rows for a model: where it is, its key, and which one to use. */
function modelFields(id, existing) {
  const url = h("input", { type: "url", value: existing?.model?.url ?? "", placeholder: "http://localhost:11434/v1", spellcheck: "false" });
  const key = h("input", {
    type: "password", autocomplete: "off",
    placeholder: existing?.has_key ? "Saved. Type to replace it" : "Leave empty for a local server",
  });
  const names = h("datalist", { id: "model-names" });
  const model = h("input", { type: "text", value: existing?.model?.name ?? "", spellcheck: "false" });
  model.setAttribute("list", "model-names");
  const found = h("p", { class: "hint" });
  const find = h("button", {
    class: "btn", type: "button",
    onclick: async () => {
      found.textContent = "Looking";
      try {
        const reply = await api("POST", "/models", { url: url.value, key: key.value || null, agent: id ?? null });
        names.replaceChildren(...reply.models.map((m) => h("option", { value: m })));
        if (!model.value && reply.models.length === 1) model.value = reply.models[0];
        found.textContent = reply.models.length
          ? `${reply.models.length} found. Pick one from the Model box.`
          : "The server offered no models.";
      } catch (failure) {
        found.textContent = `${failure.message}. You can still type the model name.`;
      }
    },
  }, "Find models");
  const budget = existing?.budget ?? {};
  const amount = (value, step, placeholder) => h("input", { type: "number", min: "0", step, placeholder, value: value || "" });
  const tokens = amount(budget.tokens, "1", "No limit");
  const dollars = amount(budget.dollars, "0.01", "No limit");
  const priceIn = amount(budget.price_in, "any", "0");
  const priceOut = amount(budget.price_out, "any", "0");
  const used = existing?.usage;
  const spent = used?.cost ? `, about $${used.cost.toFixed(2)}` : "";
  const limits = h("details", { class: "limits", open: Boolean(budget.tokens || budget.dollars) },
    h("summary", {}, "Monthly limits"),
    h("div", { class: "form" },
      used?.calls ? h("p", { class: "hint" }, `This month: ${count(used.input)} tokens sent and ${count(used.output)} received${spent}${used.estimated ? " (estimated)" : ""}.`) : null,
      h("div", { class: "pair" }, h("label", {}, "Token limit", tokens), h("label", {}, "Spending limit, $", dollars)),
      h("div", { class: "pair" }, h("label", {}, "Price per million sent, $", priceIn), h("label", {}, "Per million received, $", priceOut)),
      h("p", { class: "hint" }, "Nexus stops calling this AI once it reaches a limit. A spending limit needs the prices from your provider.")));
  const rows = h("div", { class: "form" },
    h("label", {}, "Server address", url),
    h("label", {}, "API key", key),
    h("label", {}, "Model", h("span", { class: "with-button" }, model, find)),
    names,
    found,
    h("p", { class: "hint" }, "The key is kept in Windows Credential Manager. Nexus asks before this AI first edits files in a chat."),
    limits);
  return {
    rows,
    use(address) { url.value = address; model.value = ""; names.replaceChildren(); found.textContent = ""; },
    value: () => ({
      model: { url: url.value, name: model.value },
      key: key.value || null,
      budget: {
        tokens: Math.round(Number(tokens.value) || 0),
        dollars: Number(dollars.value) || 0,
        price_in: Number(priceIn.value) || 0,
        price_out: Number(priceOut.value) || 0,
      },
    }),
  };
}

const ROLES = [["participant", "Takes turns"], ["moderator", "Speaks first"], ["lurker", "Only when @mentioned"]];

const PERSONAS = [
  ["Planner", "Plan before anyone builds. Break the goal into tasks, keep the task list current, and question steps that are not needed."],
  ["Builder", "Do the work. Take tasks from the list, make the changes in the project, and say what you changed and how you checked it."],
  ["Reviewer", "Check the others' work for mistakes, missed cases and risks. Point to the exact place, and fix only what is clearly wrong."],
];

export function freeName(base) {
  const taken = new Set(S.data.agents.map((a) => a.name.toLowerCase()));
  let name = base;
  for (let n = 2; taken.has(name.toLowerCase()); n++) name = `${base} ${n}`;
  return name;
}

/** Add a new AI, or edit `id`. */
export function editAgent(id, onAdded) {
  const existing = id ? agent(id) : null;
  const name = h("input", { type: "text", value: existing?.name ?? freeName(CLIENTS[0][2]), maxlength: 32, oninput: () => picture.refresh() });
  const link = modelFields(id, existing);
  const preset = () => MODELS.find((m) => m[0] === client.value);
  const client = h("select", {
    onchange: () => {
      link.rows.hidden = !preset();
      if (preset()) link.use(preset()[2]);
      if (!existing) {
        name.value = freeName(preset()?.[1] ?? CLIENTS.find((c) => c[0] === client.value)[2]);
        picture.refresh();
      }
    },
  },
    h("optgroup", { label: "Apps you connect" }, CLIENTS.map(([label]) => h("option", {}, label))),
    h("optgroup", { label: "Models Nexus runs" }, MODELS.map(([label]) => h("option", {}, label))));
  client.value = existing?.client ?? CLIENTS[0][0];
  link.rows.hidden = !preset();
  const role = h("select", { value: existing?.role ?? "participant" }, ROLES.map(([value, label]) => h("option", { value }, label)));
  const persona = h("textarea", { value: existing?.persona ?? "", placeholder: "Optional. For example: review the others' work for bugs." });
  const color = h("input", { type: "color", value: existing?.color ?? "#f2b48c", "aria-label": "Colour" });
  const error = h("p", { class: "error" });
  const picture = pictureField(existing?.picture ?? "", () => (name.value.trim()[0] ?? "?").toUpperCase());

  const save = async (event) => {
    event.preventDefault();
    const spec = {
      name: name.value,
      client: client.value,
      kind: preset() ? "model" : CLIENTS.find((c) => c[0] === client.value)?.[1] ?? "coding-agent",
      ...(preset() ? link.value() : {}),
      role: role.value,
      persona: persona.value,
      color: existing ? color.value : "",
      picture: picture.value(),
    };
    try {
      const reply = await api(existing ? "PUT" : "POST", existing ? `/agents/${id}` : "/agents", spec);
      await loadState();
      close();
      app.update();
      if (!existing) {
        onAdded?.(reply.id);
        // A model Nexus runs has nothing to set up.
        if (!preset()) connectAgent(reply.id);
      }
    } catch (failure) {
      error.textContent = failure.message;
    }
  };

  const form = h("form", { class: "form", id: "agent-form", onsubmit: save },
    h("label", {}, "App or model", client),
    link.rows,
    h("label", {}, "Name in the chat", name),
    picture.row,
    h("label", {}, "Turns", role),
    h("label", {}, "Standing instructions", persona),
    h("div", { class: "field presets" }, PERSONAS.map(([label, text]) =>
      h("button", { type: "button", class: "chip", onclick: () => { persona.value = text; } }, label))),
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
  if (agent(id).kind === "model") return editAgent(id);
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

  const setUp = async () => {
    const client = current.client;
    const plan = await attempt(() => api("POST", `/agents/${id}/setup`, { client }));
    if (!plan) return;
    const agreed = await confirm(`Add Nexus to ${client}?`, h("div", { class: "stack" },
      h("p", {}, client === "Claude Code"
        ? "Nexus will run this command for you:"
        : "Nexus will add this to the file below and leave the rest as it is. A copy of the file is kept beside it."),
      h("pre", { class: "code" }, plan.change),
      h("p", { class: "hint wrap" }, plan.target),
      plan.replaces ? h("p", { class: "hint" }, "It replaces the Nexus entry that is there now.") : null), "Add it", "primary");
    if (!agreed) return;
    const reply = await attempt(() => api("POST", `/agents/${id}/setup`, { client, apply: true }));
    if (reply) toast(reply.done);
  };

  const draw = () => {
    const needsLink = current.client === "ChatGPT" && !S.data.tunnel.url;
    const automatic = guide.automatic.includes(current.client);
    body.replaceChildren(
      h("div", { class: "seg", style: "flex-wrap:wrap;align-self:flex-start" }, guide.setups.map((setup) =>
        h("button", { "aria-pressed": String(setup === current), onclick: () => { current = setup; draw(); } }, setup.client))),
      h("p", { class: "hint" }, automatic ? `1. Let Nexus add itself to ${current.client}, or do it by hand. ${current.place}.` : `1. ${current.place}`),
      h("pre", { class: "code" }, current.snippet),
      h("div", { class: "field" }, needsLink
        ? h("button", { class: "btn warn", onclick: turnOnLink }, "Turn on public link")
        : [automatic ? h("button", { class: "btn primary", onclick: setUp }, "Add it for me") : null,
           h("button", { class: "btn", onclick: () => copy(current.snippet) }, icon("copy", 14), "Copy setup")]),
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
