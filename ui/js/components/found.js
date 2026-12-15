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

// What is already on this computer, ready to be added with one press.

import { h } from "../dom.js";
import { S, api, attempt, loadState, app } from "../store.js";
import { CLIENTS, freeName, editAgent, connectAgent } from "./agents.js";

let looked = null;

async function add(spec, onAdded) {
  const made = await attempt(() => api("POST", "/agents", { kind: "coding-agent", role: "participant", persona: "", color: "", picture: "", ...spec }));
  if (!made) return undefined;
  await loadState();
  onAdded?.(made.id);
  app.update();
  return made.id;
}

function appRow(client, onAdded) {
  const [, kind, name] = CLIENTS.find((c) => c[0] === client);
  const added = S.data.agents.some((a) => a.client === client);
  return h("div", { class: "line" },
    h("div", { class: "grow" }, client, h("small", {}, "An app on this computer")),
    added
      ? h("span", { class: "chip good" }, "Added")
      : h("button", {
          class: "btn",
          type: "button",
          onclick: async () => {
            const id = await add({ name: freeName(name), client, kind }, onAdded);
            if (id) connectAgent(id);
          },
        }, "Add"));
}

function serverRow(server, onAdded) {
  // One server can bring several AIs, one for each of its models.
  const used = new Set(S.data.agents.filter((a) => a.model?.url === server.url).map((a) => a.model.name));
  const rest = server.models.filter((m) => !used.has(m));
  const models = h("select", { "aria-label": `${server.name} model` }, rest.map((m) => h("option", {}, m)));
  const spec = () => ({ name: freeName("Local"), client: server.name, kind: "model", model: { url: server.url, name: models.value } });
  return h("div", { class: "line" },
    h("div", { class: "grow" }, server.name,
      h("small", {}, server.models.length ? "Running on this computer, free to use" : "Running, but it has no models yet")),
    used.size ? h("span", { class: "chip good" }, used.size === 1 ? "Added" : `${used.size} added`) : null,
    rest.length ? models : null,
    rest.length ? h("button", { class: "btn", type: "button", onclick: () => add(spec(), onAdded) }, "Add") : null);
}

/** A list that fills in once the computer has been looked over. `onAdded` is
    told the new AI's id. Call `redraw` on it after the AIs change. */
export function found(onAdded) {
  const root = h("div", { class: "found" });
  let result = null;
  const draw = () => {
    if (!result) return;
    // Don't rebuild under an open list.
    if (root.contains(document.activeElement) && document.activeElement.matches("select")) return;
    const rows = [
      ...result.apps.map((client) => appRow(client, onAdded)),
      ...result.servers.map((server) => serverRow(server, onAdded)),
    ];
    root.replaceChildren(
      rows.length
        ? h("div", { class: "list" }, rows)
        : h("p", { class: "hint" }, "No AI apps or local model servers were found. You can still add any AI yourself."),
      h("div", { class: "field" },
        h("button", { class: "btn ghost", type: "button", onclick: () => editAgent(undefined, onAdded) }, "Add a different AI"),
        h("button", { class: "btn ghost", type: "button", onclick: () => { looked = null; look(); } }, "Look again")));
  };
  const look = () => {
    looked ??= api("GET", "/discover");
    root.replaceChildren(h("p", { class: "hint" }, "Looking for AI apps on this computer…"));
    looked.then(
      (value) => { result = value; draw(); },
      () => { looked = null; result = { apps: [], servers: [] }; draw(); });
  };
  root.redraw = draw;
  look();
  return root;
}
