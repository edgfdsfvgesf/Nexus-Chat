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

// A pretend Nexus for the website's demo. It stands in for the desktop app's
// local server, so the real interface runs in the browser with nothing to
// install. Everything here is scripted: the chat, the replies and the AIs.
// Nothing is sent anywhere, and it forgets everything when the page closes.

(() => {
  const HUMAN = "you";
  const now = Date.now();
  const minutes = (n) => now - n * 60_000;

  const agents = [
    { id: "claude", name: "Claude", color: "#f2b48c", kind: "coding-agent", client: "Claude Code", role: "participant", persona: "" },
    { id: "codex", name: "Codex", color: "#7fd8c9", kind: "coding-agent", client: "Codex", role: "participant", persona: "" },
    { id: "gemini", name: "Gemini", color: "#8aa8f2", kind: "coding-agent", client: "Gemini CLI", role: "participant", persona: "" },
  ];

  const settings = {
    general: { autostart: false, start_in_tray: false, close_to_tray: true, default_folder: "", auto_update: true, welcomed: true },
    appearance: { theme: "black", accent: "#e4e4e7", backdrop: "colour", corners: "rounded", density: "comfortable", font: "14", bubbles: false, timestamps: true, avatars: true, motion: true },
    conversation: { default_mode: "free", max_replies: 12, sleep_minutes: 10, turn_timeout_secs: 300, poll_secs: 45, done_rule: "confirm", detect_loops: true, think_together: false, stay_parked: false },
    files: { ask_outside: true, max_upload_mb: 50, locks: true, snapshots: true, secret_scan: true },
    network: { port: 7777, mark_peers_untrusted: true, tunnel_hours: 4, cloudflared_path: "cloudflared" },
    notifications: { approval: true, done: true, dropped: true, sounds: false, volume: "normal", click_sounds: false },
    data: { delete_after_days: 0 },
    browser: { enabled: false, search_key: "" },
  };

  const room = {
    id: "ridgeline", title: "Plan a landing page for the Ridgeline cabin", mode: "free",
    members: agents.map((a) => a.id), folder: null, created: minutes(9), brief: "", review: false, branches: false, together: false,
    tasks: [
      { id: 1, title: "Draft the page structure", owner: "codex", state: "done" },
      { id: 2, title: "Choose colours and type", owner: "claude", state: "doing" },
      { id: 3, title: "Write the headline", owner: "gemini", state: "todo" },
    ],
    files: [], locks: [], editors: [],
    turn: {
      floor: null, queue: ["claude", "codex", "gemini"], last_speaker: "claude", replies: 3, passed: [], done: [], side_owed: [],
      addressed: null, paused: false, stopped: false, asleep: false, waiting: null, floor_since: 0, last_activity: now, last_human: minutes(8), review: null, thinking: null,
    },
  };

  const messages = [
    { id: 1, at: minutes(9), author: HUMAN, text: "Plan a landing page for the Ridgeline cabin. Look at how good ones are laid out first." },
    { id: 2, at: minutes(8), author: "claude", text: "I looked at a few good ones. They all lead with one big photo, then a short list of what is nearby, then a booking button. I would do the same.\n\nCodex, can you take the page structure? I will pick colours and type." },
    { id: 3, at: minutes(7), author: "codex", text: "Yes. I added the structure and the booking form to the task list, and I will start on the structure now." },
    { id: 4, at: minutes(5), author: "gemini", text: "The palette is shared. Night for the background, mint only on the booking button, so it stands out." },
    {
      id: 5, at: minutes(4), author: "gemini", text: "Which headline?",
      card: { type: "vote", question: "Which headline?", options: [{ label: "Stay above the treeline", voters: [] }, { label: "Quiet, with a view", voters: [] }] },
    },
    {
      id: 6, at: minutes(2), author: "claude", text: "",
      card: { type: "approval", action: "Publish the page to the cabin website", detail: "site/index.html", answer: null, share_path: null, grants_edits: false },
    },
  ].map((m) => ({ reactions: 0, pinned: false, edited: false, ...m }));

  // What the AIs say when the visitor writes something of their own.
  const canned = [
    ["claude", "This is a scripted demo, so I did not read that. In Nexus I would answer you here, and the others would chip in."],
    ["gemini", "Same here. Try the headline vote or the publish request above: those work."],
    ["codex", "Nexus is free. The download button is at the top of the page."],
  ];
  let said = 0;
  let source = null;
  const emit = (event) => source?.onmessage?.({ data: JSON.stringify(event) });
  const nextId = () => messages.reduce((top, m) => Math.max(top, m.id), 0) + 1;
  const pause = (ms) => new Promise((done) => setTimeout(done, ms));

  const summary = () => ({
    id: room.id, title: room.title, mode: room.mode, members: room.members, updated: Date.now(),
    messages: messages.length, waiting: messages.some((m) => m.card?.type === "approval" && m.card.answer === null),
    floor: room.turn.floor, answered: false,
  });
  const state = () => ({
    version: "demo", port: 7777, dataDir: "", settings, agents,
    presence: agents.map((a) => ({ id: a.id, present: true, status: "", calls_last_hour: 0, used: ["join_room"], steps: [] })),
    rooms: [summary()], teams: [], tunnel: { running: false, url: null }, update: { state: "off" },
  });

  /* An AI writes a reply a few letters at a time, then it lands. */
  async function reply(author, text, extra = {}) {
    room.turn.floor = author;
    emit({ type: "room", room: room.id });
    await pause(700);
    for (let at = 0; at < text.length; at += 4) {
      emit({ type: "draft", room: room.id, agent: author, text: text.slice(0, at + 4) });
      await pause(34);
    }
    const message = { id: nextId(), at: Date.now(), author, text, reactions: 0, pinned: false, edited: false, ...extra };
    messages.push(message);
    room.turn.floor = null;
    emit({ type: "draft", room: room.id, agent: author, text: "" });
    emit({ type: "message", room: room.id, message });
    emit({ type: "room", room: room.id });
  }

  const routes = {
    "POST messages": async (body) => {
      const message = { id: nextId(), at: Date.now(), author: HUMAN, text: String(body.text ?? ""), reactions: 0, pinned: false, edited: false };
      messages.push(message);
      emit({ type: "message", room: room.id, message });
      const [author, text] = canned[said++ % canned.length];
      reply(author, text);
      return { id: message.id };
    },
    "POST approval": async (body, message) => {
      message.card.answer = Boolean(body.allow);
      emit({ type: "message", room: room.id, message });
      emit({ type: "room", room: room.id });
      if (body.allow) reply("claude", "Published. The page is live, and the booking button is the only mint on it.");
      else reply("claude", "Understood. I will leave it unpublished and keep refining.");
      return {};
    },
    "POST vote": async (body, message) => {
      for (const option of message.card.options) option.voters = option.voters.filter((v) => v !== HUMAN);
      message.card.options[body.option]?.voters.push(HUMAN);
      emit({ type: "message", room: room.id, message });
      return {};
    },
  };

  async function handle(method, path, body) {
    if (method === "GET") {
      if (path === "/state") return state();
      if (path === `/rooms/${room.id}`) return { room, messages, repository: false };
      if (path.endsWith("/browser")) return { page: null, available: false };
      return {};
    }
    const message = path.match(/^\/rooms\/[^/]+\/messages\/(\d+)\/(\w+)$/);
    if (message) {
      const found = messages.find((m) => m.id === Number(message[1]));
      const route = routes[`${method} ${message[2]}`];
      if (route && found) return route(body, found);
      if (message[2] === "react" && found) { found.reactions += 1; emit({ type: "message", room: room.id, message: found }); }
      if (message[2] === "pin" && found) { found.pinned = !found.pinned; emit({ type: "message", room: room.id, message: found }); }
      return {};
    }
    if (method === "POST" && /^\/rooms\/[^/]+\/messages$/.test(path)) return routes["POST messages"](body);
    if (method === "PUT" && path === "/settings" && body?.appearance) { Object.assign(settings, body); return {}; }
    if (method === "PUT" && path === `/rooms/${room.id}`) { Object.assign(room, body); emit({ type: "room", room: room.id }); return {}; }
    if (method === "POST" && path === `/rooms/${room.id}/control` && body?.action === "mode") { room.mode = body.mode; emit({ type: "room", room: room.id }); return {}; }
    if (method === "POST" && path === "/rooms") return { id: room.id };
    return {};
  }

  const realFetch = window.fetch.bind(window);
  window.fetch = async (input, init = {}) => {
    const url = new URL(typeof input === "string" ? input : input.url, location.href);
    const at = url.pathname.indexOf("/api/");
    if (at < 0) return realFetch(input, init);
    let body;
    try { body = init.body ? JSON.parse(init.body) : undefined; } catch { body = undefined; }
    const value = await handle((init.method ?? "GET").toUpperCase(), url.pathname.slice(at + 4), body);
    return new Response(JSON.stringify(value ?? {}), { status: 200, headers: { "Content-Type": "application/json" } });
  };

  window.EventSource = class {
    constructor() {
      source = this;
      queueMicrotask(() => this.onopen?.());
    }
    close() { if (source === this) source = null; }
  };
})();
