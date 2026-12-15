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

// The settings page. Every control here changes something real.

import { h, icon, toast, splitButton } from "../dom.js";
import { S, post, put, del, api, attempt, saveSettings, loadState, openRoom, go, THEME_ACCENT } from "../store.js";
import { confirm } from "../components/overlays.js";
import { chime } from "../sound.js";
import { editAgent } from "../components/agents.js";
import { pickFolder } from "../components/folders.js";
import { startTour, queueChatTour } from "../components/tour.js";
import { agentList } from "./dashboard.js";

let content = null;
let search = null;

const value = (section, key) => S.data.settings[section][key];
const change = (section, key, next) => saveSettings((s) => { s[section][key] = next; });

/* Row builders. Each returns a line with its control on the right. */
export const line = (label, help, control) =>
  h("div", { class: "line" }, h("div", { class: "grow" }, label, help ? h("small", {}, help) : null), control);
export const list = (...rows) => h("div", { class: "list" }, rows);
const heading = (text) => h("h1", { style: "font-size:15px" }, text);

export const toggle = (label, help, section, key) => line(label, help, h("button", {
  class: "switch", role: "switch", "aria-label": label, "aria-checked": String(value(section, key)),
  onclick: () => change(section, key, !value(section, key)),
}));

const number = (label, help, section, key) => line(label, help, h("input", {
  type: "number", "aria-label": label, value: value(section, key),
  onchange: (e) => change(section, key, Math.max(0, Math.round(Number(e.target.value) || 0))),
}));

const textbox = (label, help, section, key, placeholder, type = "text") => line(label, help, h("input", {
  type, "aria-label": label, placeholder, value: value(section, key), autocomplete: "off",
  onchange: (e) => change(section, key, e.target.value.trim()),
}));

const choice = (label, help, section, key, options, numeric) => line(label, help, h("select", {
  "aria-label": label, value: String(value(section, key)),
  onchange: (e) => change(section, key, numeric ? Number(e.target.value) : e.target.value),
}, options.map(([v, text]) => h("option", { value: v }, text))));

export const segment = (label, section, key, options) => line(label, null, h("div", { class: "seg", role: "group", "aria-label": label },
  options.map(([v, text]) => h("button", { "aria-pressed": String(value(section, key) === v), onclick: () => change(section, key, v) }, text))));

/* A colour picker that sends its value once it is let go, not on every drag. */
function colourInput(label, current, onpick) {
  const input = h("input", { type: "color", class: "colour", value: current, "aria-label": label, title: label });
  input.addEventListener("change", () => onpick(input.value));
  return input;
}

export function swatches() {
  const accent = value("appearance", "accent");
  const preset = [THEME_ACCENT, "#aa93ff", "#77dcd3", "#8fb6ff", "#ffcf7d", "#f29bb2"];
  return line("Accent colour", null, h("div", { class: "field" },
    preset.map((color) =>
      h("button", {
        class: "swatch", style: `background:${color === THEME_ACCENT ? "var(--theme-accent)" : color}`,
        "aria-label": color === THEME_ACCENT ? "The theme's own accent" : `Accent ${color}`,
        title: color === THEME_ACCENT ? "The theme's own" : null,
        "aria-pressed": String(accent === color),
        onclick: () => change("appearance", "accent", color),
      })),
    colourInput("Pick any accent colour", /^#[0-9a-f]{6}$/i.test(accent) && accent !== THEME_ACCENT ? accent : "#aa93ff", (color) => change("appearance", "accent", color))));
}

/* What Liquid glass floats over: its picture, black, white, or a colour you pick. */
function backdropLine() {
  const now = value("appearance", "backdrop");
  const named = ["colour", "black", "white"].includes(now);
  const options = [["colour", "Colourful"], ["black", "Black"], ["white", "White"]];
  return line("Glass background", "A plain colour is easier on the eyes than the bright picture.", h("div", { class: "field" },
    h("div", { class: "seg", role: "group", "aria-label": "Glass background" }, options.map(([id, text]) =>
      h("button", { "aria-pressed": String(now === id), onclick: () => change("appearance", "backdrop", id) }, text))),
    colourInput("Pick any background colour", named ? "#1d2233" : now, (color) => change("appearance", "backdrop", color))));
}

const THEMES = [
  ["black", "Black"], ["grey", "Grey"], ["dusk", "Dusk"], ["glass", "Liquid glass"],
  ["mocha", "Catppuccin Mocha"], ["tokyo", "Tokyo Night"], ["dracula", "Dracula"], ["nord", "Nord"],
  ["gruvbox", "Gruvbox"], ["rose", "Rosé Pine"], ["onedark", "One Dark"], ["latte", "Catppuccin Latte"],
  ["solarized", "Solarized Light"], ["github", "GitHub Light"],
];

/* Each card is drawn in its own theme's colours. */
export function themePicker() {
  return h("div", { class: "themes", role: "group", "aria-label": "Theme" }, THEMES.map(([id, name]) =>
    h("button", {
      class: "theme-card", "aria-pressed": String(value("appearance", "theme") === id),
      onclick: () => change("appearance", "theme", id),
    },
      h("span", { class: "theme-art", "data-theme": id }, h("i"), h("span", {}, h("i"), h("i"), h("i"))),
      h("span", { class: "theme-name" }, name))));
}

/* Picking a level plays it, so it can be judged by ear. */
export function volumeLine() {
  const levels = [["quiet", "Quiet"], ["normal", "Normal"], ["loud", "Loud"]];
  return line("Volume", null, h("div", { class: "seg", role: "group", "aria-label": "Volume" }, levels.map(([level, text]) =>
    h("button", {
      "aria-pressed": String(value("notifications", "volume") === level),
      onclick: async () => {
        await change("notifications", "volume", level);
        chime("reply");
      },
    }, text))));
}

function tunnelLine() {
  const { running, url } = S.data.tunnel;
  const toggleLink = async () => {
    if (!running && !(await confirm("Open a public link?",
      "This makes the AI connection reachable from the internet until you turn it off. Only someone with an AI's token can use it, and this window is never exposed.",
      "Turn on", "warn"))) return;
    await post("/tunnel", { on: !running });
    await attempt(loadState);
    draw();
  };
  return line("Public link for ChatGPT", url || (running ? "Starting…" : "Only the AI connection is reachable, never this window. Needs cloudflared."),
    h("div", { class: "field" },
      running ? h("span", { class: "chip bad" }, "Exposed to the internet") : null,
      h("button", { class: running ? "btn danger" : "btn", onclick: toggleLink }, running ? "Turn off" : "Turn on")));
}

function updateLine() {
  const update = S.data.update;
  const says = {
    off: "Updates are handled by the desktop app.",
    checking: "Looking for a new version…",
    current: "You have the latest version.",
    available: `Version ${update.version} is ready to install.`,
    installing: `Installing version ${update.version}. Nexus will restart.`,
    failed: "Could not check. Nexus tries again the next time you open it.",
  }[update.state];
  const busy = update.state === "checking" || update.state === "installing";
  return line("Updates", says, update.state === "off" ? h("span", {})
    : h("button", { class: "btn", disabled: busy, onclick: () => post("/update") },
        update.state === "available" ? "Restart and update" : "Check now"));
}

function defaultFolder() {
  const row = textbox("Default project folder", "Filled in for new chats.", "general", "default_folder", "Full path");
  row.append(h("button", {
    class: "btn",
    onclick: async () => {
      const path = await pickFolder(value("general", "default_folder"));
      if (path) await change("general", "default_folder", path);
    },
  }, "Browse"));
  return row;
}

function setupLine() {
  return line("Setup and tour", "Run the first-time setup again, or be shown around.", h("div", { class: "field" },
    h("button", { class: "btn", onclick: () => go("welcome") }, "Run setup"),
    h("button", {
      class: "btn",
      onclick: () => {
        go("new");
        queueChatTour();
        startTour("app");
      },
    }, "Take the tour")));
}

function importChat() {
  const picker = h("input", {
    type: "file", accept: ".json,application/json", style: "display:none",
    onchange: async (e) => {
      const file = e.target.files[0];
      if (!file) return;
      const made = await attempt(async () => api("POST", "/import", await file.text()));
      if (!made) return;
      await loadState();
      await openRoom(made.id);
    },
  });
  return line("Import a chat", "From a JSON export.", h("div", {}, picker, h("button", { class: "btn", onclick: () => picker.click() }, "Choose file")));
}

const TABS = {
  General: () => [list(
    toggle("Start with Windows", "Desktop app only.", "general", "autostart"),
    toggle("Start in the tray", "Opens quietly. Click the tray icon to show it.", "general", "start_in_tray"),
    toggle("Closing the window keeps Nexus running", "AIs stay connected in the background.", "general", "close_to_tray"),
    toggle("Update automatically", "Desktop app only. Looks for a new version each time Nexus is opened.", "general", "auto_update"),
    defaultFolder())],
  Appearance: () => [list(
    themePicker(),
    value("appearance", "theme") === "glass" ? backdropLine() : null,
    swatches(),
    segment("Corners", "appearance", "corners", [["sharp", "Sharp"], ["rounded", "Rounded"], ["soft", "Soft"]]),
    segment("Spacing", "appearance", "density", [["compact", "Compact"], ["comfortable", "Comfortable"]]),
    segment("Text size", "appearance", "font", [["13", "Small"], ["14", "Medium"], ["16", "Large"]]),
    toggle("Message bubbles", null, "appearance", "bubbles"),
    toggle("Timestamps", null, "appearance", "timestamps"),
    toggle("Avatars", null, "appearance", "avatars"),
    toggle("Animation", null, "appearance", "motion"))],
  AIs: () => [
    h("div", { class: "field" }, h("button", { class: "btn primary", onclick: () => editAgent() }, icon("plus", 14), "Add an AI")),
    agentList()],
  Conversations: () => [list(
    choice("Default style", null, "conversation", "default_mode", [["free", "Free talk"], ["structured", "Structured"], ["side", "Side by side"]]),
    toggle("Think together first", "In new chats, everyone answers your message at once before taking turns.", "conversation", "think_together"),
    number("Replies per message from you", "A hard stop for runaway loops.", "conversation", "max_replies"),
    number("Sleep after quiet minutes", "Tells every AI to stop looping so they don't use your plan.", "conversation", "sleep_minutes"),
    toggle("Keep AIs waiting between chats", "After a chat stops or sleeps they keep waiting and join your next one without being asked. They use a little of their plan while they wait.", "conversation", "stay_parked"),
    number("Skip a silent AI after seconds", "Applies to the AI holding the turn.", "conversation", "turn_timeout_secs"),
    number("Longest single wait, seconds", "Lower it if an app gives up on wait_for_turn.", "conversation", "poll_secs"),
    choice("A goal is finished when", null, "conversation", "done_rule", [["confirm", "One AI says so and I check"], ["all", "Every AI agrees"]]),
    toggle("Catch repeating loops", "Pauses the chat if AIs keep saying the same thing.", "conversation", "detect_loops"))],
  "Files & folders": () => [list(
    toggle("Ask before sharing files outside the project", "Off means such files can't be shared at all.", "files", "ask_outside"),
    number("Largest upload, MB", null, "files", "max_upload_mb"),
    toggle("File locks", "An AI claims a file before editing it.", "files", "locks"),
    toggle("Change records and undo", "Keeps the earlier copy of every changed file.", "files", "snapshots"),
    toggle("Warn about passwords and keys", null, "files", "secret_scan"))],
  "Network & security": () => [list(
    toggle("Web browser for AIs", "Gives each chat a private browser. It cannot reach this computer or your network, and downloads nothing.", "browser", "enabled"),
    textbox("Search key", "Optional. Search works without one. A key from your own exa.ai account gives you your own allowance.", "browser", "search_key", "None", "password"),
    number("Port", "Restart Nexus to apply. AI setups use this number.", "network", "port"),
    tunnelLine(),
    number("Turn the public link off after hours", null, "network", "tunnel_hours"),
    textbox("cloudflared program", "Leave as is if it is on your PATH.", "network", "cloudflared_path", "cloudflared"),
    toggle("Mark messages from other AIs as suggestions", "Helps stop one AI from ordering another around.", "network", "mark_peers_untrusted"),
    line("Revoke every token", "Disconnects all AIs. You'll need to set each up again.", splitButton("Revoke all", async () => {
      await post("/agents/revoke");
      toast("All tokens replaced", "shield");
    })))],
  Notifications: () => [
    heading("Sounds"),
    list(
      toggle("Sounds", "Soft notes at start-up and for messages, approvals and finished goals.", "notifications", "sounds"),
      volumeLine(),
      toggle("Click sounds", "A quiet tick on buttons and switches.", "notifications", "click_sounds")),
    heading("Tell me when"),
    list(
      toggle("An AI needs my approval", "A notification in the desktop app, and a sound.", "notifications", "approval"),
      toggle("The goal is finished", null, "notifications", "done"),
      toggle("An AI drops out", null, "notifications", "dropped"))],
  Shortcuts: () => [list([
    ["Search and commands", "Ctrl K"], ["New chat", "Ctrl N"], ["Bold, italic, code", "Ctrl B, I, E"], ["Show or hide Nexus (desktop app)", "Ctrl Alt N"],
    ["Stop all AIs", "Ctrl ."], ["Send", "Enter"], ["New line", "Shift Enter"], ["Close a dialog", "Esc"],
  ].map(([label, keys]) => line(label, null, h("kbd", {}, keys))))],
  "Data & privacy": () => [list(
    line("Where your chats live", null, h("span", { class: "file-name", style: "overflow-wrap:anywhere" }, S.data.dataDir)),
    choice("Delete old chats", "Checked when Nexus starts.", "data", "delete_after_days", [["0", "Never"], ["90", "After 90 days"], ["365", "After a year"]], true),
    importChat(),
    line("Delete all chats", "Every chat and shared file, for good. AIs and settings stay.", splitButton("Delete all", () => del("/rooms"))),
    line("Telemetry", "Nexus collects and sends nothing about you. It asks GitHub for updates, sends the words you or your AIs search for to a search service, and visits the pages you open.", h("span", { class: "chip good" }, "None")))],
  Advanced: () => [
    heading("Scripting"),
    h("p", { class: "hint" }, "While Nexus is running, these work from any terminal."),
    h("pre", { class: "code" }, 'nexus-cli chats\nnexus-cli say <chat> "Run the tests and report back"\nnexus-cli serve --port 7777')],
  About: () => [list(
    line("Nexus", `Version ${S.data.version}`, h("img", { src: "/brand/nexus-icon.png", alt: "", style: "width:34px;border-radius:var(--r-s)" })),
    updateLine(),
    setupLine(),
    line("Videos", "Short clips and setup walkthroughs.", h("a", { class: "btn", href: "https://www.youtube.com/@BuildWithNexus", target: "_blank", rel: "noreferrer noopener" }, "Open YouTube")),
    line("Licence", null, h("span", {}, "MIT")))],
};

function draw() {
  const query = search.value.trim().toLowerCase();
  if (!query) return content.replaceChildren(h("h1", {}, S.settingsTab), ...TABS[S.settingsTab]());
  // Search every tab's rows, not just the open one.
  const hits = Object.entries(TABS).flatMap(([tab, build]) => build().flatMap((block) =>
    [...block.querySelectorAll(".line")].filter((row) => `${tab} ${row.textContent}`.toLowerCase().includes(query))));
  content.replaceChildren(h("h1", {}, "Results"), hits.length ? list(hits) : h("p", { class: "hint" }, "No setting matches that."));
}

export function updateSettings() {
  if (!content?.isConnected) return;
  // Don't rebuild under someone's cursor.
  const focused = document.activeElement;
  if (content.contains(focused) && focused.matches("input[type=text], input[type=number]")) return;
  draw();
}

export function mountSettings() {
  content = h("div", { class: "page-inner" });
  search = h("input", { type: "text", placeholder: "Find a setting", "aria-label": "Find a setting", oninput: draw });
  const tabs = Object.keys(TABS).map((tab) => h("button", {
    class: tab === S.settingsTab ? "nav active" : "nav",
    onclick: (e) => {
      S.settingsTab = tab;
      search.value = "";
      tabs.forEach((b) => b.classList.toggle("active", b === e.currentTarget));
      draw();
    },
  }, h("span", { class: "label" }, tab)));
  draw();
  return h("div", { class: "settings" },
    h("nav", { class: "settings-nav", "aria-label": "Settings sections" }, search, tabs),
    h("div", { class: "page" }, content));
}
