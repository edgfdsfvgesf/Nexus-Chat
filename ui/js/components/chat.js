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

// The conversation: header, timeline, turn strip and composer.

import { h, icon, iconButton, toast, copy, time } from "../dom.js";
import { S, app, api, attempt, post, put, agent, presence, avatar, openRoom, loadState } from "../store.js";
import { markdown, refersTo } from "../markdown.js";
import { viewChanges, ask } from "./overlays.js";
import { viewFile, kindOf } from "./preview.js";
import { fileIcon } from "./projectfiles.js";
import { connectAgent } from "./agents.js";
import { toggleBrowser } from "./browser.js";
import { liveWork, workRecord, handOff } from "./work.js";
import { play } from "../motion.js";

const MODES = [["structured", "Structured"], ["free", "Free talk"], ["side", "Side by side"]];

/** Unsent text, attachments and reply target, kept per chat. */
const drafts = new Map();
const rendered = new Map();
/** Replies still being written, kept so only their text is redrawn. */
const writing = new Map();
/** Live turn views, kept so their animation carries on across redraws. */
const turnViews = new Map();
let parts = null;
/** Who held the turn at the last draw, per chat. */
const held = new Map();
/** Messages already on screen, so only new ones animate in. */
let seen = null;

const base = () => `/rooms/${S.room.id}`;
const draft = () => {
  if (!drafts.has(S.room.id)) {
    // The text outlives the window, which closes to the tray.
    drafts.set(S.room.id, { text: localStorage.getItem(`nexus.draft.${S.room.id}`) ?? "", files: [], reply: null });
  }
  return drafts.get(S.room.id);
};
function keepText(text) {
  draft().text = text;
  const key = `nexus.draft.${S.room.id}`;
  if (text) localStorage.setItem(key, text);
  else localStorage.removeItem(key);
}

const author = (id) => (id === "you" ? "You" : agent(id).name);

function changesCard(message) {
  const { files, undone } = message.card;
  return h("div", { class: "card" },
    files.map((file) => h("button", { class: "card-row", onclick: () => viewChanges(S.room.id, message) },
      icon("diff"), h("span", { class: "grow file-name" }, file.path),
      file.unlocked ? h("span", { class: "chip warn", title: "Edited without locking it first" }, "No lock") : null,
      h("span", { class: "plus" }, `+${file.added}`), h("span", { class: "minus" }, `−${file.removed}`))),
    h("div", { class: "card-row" },
      h("span", { class: "grow hint" }, undone ? "Undone" : "Changed during this turn"),
      !undone && reviewable(message)
        ? h("button", { class: "btn ghost", onclick: askReview(message.author) }, icon("review", 14), "Ask for a review")
        : null,
      h("button", { class: "btn ghost", disabled: undone, onclick: () => post(`${base()}/messages/${message.id}/undo`) }, icon("undo", 14), "Undo turn")));
}

/* Whether there is another AI who can check this one's work. */
function reviewable(message) {
  return message.author !== "you" && message.author !== "system"
    && S.room.mode !== "side" && S.room.members.includes(message.author) && S.room.members.length > 1;
}

const askReview = (of) => () => post(`${base()}/control`, { action: "review", of, by: null });

function approvalCard(message) {
  const { action, detail, answer, grants_edits } = message.card;
  const reply = (allow) => () => post(`${base()}/messages/${message.id}/approval`, { allow });
  return h("div", { class: "card approval" },
    h("div", { class: "card-row" }, icon("shield"), h("span", { class: "grow", title: action }, action)),
    detail ? h("pre", {}, detail) : null,
    h("div", { class: "card-row" },
      answer === null
        ? [h("span", { class: "grow hint" }, "The chat waits for you"),
           h("button", { class: "btn ghost", onclick: reply(false) }, "Deny"),
           h("button", { class: "btn warn", onclick: reply(true) }, grants_edits ? "Allow in this chat" : "Allow once")]
        : h("span", { class: "grow hint" }, answer ? "Allowed" : "Denied")));
}

function voteCard(message) {
  const { options } = message.card;
  const total = options.reduce((sum, o) => sum + o.voters.length, 0);
  return h("div", { class: "card" }, options.map((option, index) =>
    h("button", { class: "card-row", onclick: () => post(`${base()}/messages/${message.id}/vote`, { option: index }) },
      h("span", { class: "grow" }, option.label),
      option.voters.includes("you") ? h("span", { class: "chip good" }, "Your vote") : null,
      option.voters.filter((v) => v !== "you").map((v) => avatar(v, true)),
      h("span", { class: "vote-bar" }, h("i", { style: `width:${total ? (option.voters.length / total) * 100 : 0}%` })),
      h("span", { class: "hint" }, String(option.voters.length)))));
}

function attachment(id) {
  const file = S.room.files.find((f) => f.id === id);
  if (!file) return null;
  if (file.mime.startsWith("image/")) {
    return h("img", { class: "thumb", src: `/api${base()}/files/${file.id}`, alt: file.name, onclick: () => viewFile(S.room.id, file), onload: stickToBottom });
  }
  const open = () => viewFile(S.room.id, file);
  if (kindOf(file.name) === "video") {
    return h("button", { class: "thumb clip", title: file.name, onclick: open },
      h("video", { src: `/api${base()}/files/${file.id}#t=0.1`, preload: "metadata", muted: true, onloadeddata: stickToBottom }),
      icon("play", 22));
  }
  return h("button", { class: "file-chip", onclick: open }, icon(fileIcon(file.name), 14), file.name);
}

function tools(message) {
  const act = (action) => () => post(`${base()}/messages/${message.id}/${action}`);
  return h("div", { class: "msg-tools" },
    iconButton("thumb", "React", act("react")),
    iconButton("pin", message.pinned ? "Unpin" : "Pin", act("pin")),
    iconButton("reply", "Reply", () => { draft().reply = message.id; drawPending(); parts.input.focus(); }),
    iconButton("fork", "Fork chat from here", async () => {
      const made = await post(`${base()}/messages/${message.id}/fork`);
      if (!made) return;
      await loadState();
      await openRoom(made.id);
      toast("Forked. This copy is stopped until you write in it.", "fork");
    }),
    reviewable(message) ? iconButton("review", "Ask another AI to check this", askReview(message.author)) : null,
    iconButton("copy", "Copy", () => copy(message.text)));
}

function node(message) {
  if (message.author === "system") {
    return h("div", { class: "note", "data-id": message.id }, message.text, message.attachments?.map(attachment));
  }
  const mine = message.author === "you";
  const card = message.card;
  const names = S.data.agents.map((a) => a.name);
  const quoted = message.reply_to && S.messages.find((m) => m.id === message.reply_to);
  return h("div", { class: mine ? "msg you" : "msg", "data-id": message.id },
    mine ? null : avatar(message.author),
    h("div", { class: "msg-body" },
      mine ? null : h("div", { class: "msg-head" },
        h("b", {}, author(message.author)),
        h("time", {}, time(message.at)),
        message.edited ? h("span", { class: "hint" }, "edited") : null,
        message.pinned ? h("span", { class: "chip" }, "Pinned") : null),
      quoted ? h("span", { class: "quote" }, icon("reply", 12), h("span", {}, quoted.text)) : null,
      // Approval and change cards already say what the text would.
      workRecord(message),
      card && card.type !== "vote" ? null : h("div", { class: "msg-text" }, markdown(message.text, names)),
      message.attachments?.map(attachment),
      card?.type === "changes" ? changesCard(message) : null,
      card?.type === "approval" ? approvalCard(message) : null,
      card?.type === "vote" ? voteCard(message) : null,
      message.warning ? h("div", { class: "reactions" }, h("span", { class: "chip warn" }, icon("shield", 12), message.warning)) : null,
      message.reactions ? h("div", { class: "reactions" }, h("span", { class: "chip" }, icon("thumb", 12), "1")) : null),
    tools(message));
}

/** Reuses a message's element while it is unchanged, so selections survive. */
function cached(message) {
  const signature = JSON.stringify([message, message.author === "you" ? "" : agent(message.author), message.attachments?.length && S.room.files.length]);
  const hit = rendered.get(message.id);
  if (hit?.signature === signature) return hit.el;
  const el = node(message);
  rendered.set(message.id, { signature, el });
  return el;
}

function stickToBottom() {
  if (parts?.follow) parts.timeline.scrollTop = parts.timeline.scrollHeight;
}

/* A folder you typed into a chat that has none yet. */
const PATHS = /(?:\b[A-Za-z]:\\|(?<![\w.])\/(?:home|Users)\/)[^<>:"|?*\n]*/g;
const named = new Map();
const declined = new Set();

async function folderIn(text) {
  for (const found of text.match(PATHS) ?? []) {
    let path = found;
    // The sentence may go on after the path, so words come off the end.
    for (let tries = 0; path && tries < 12; tries += 1) {
      path = path.replace(/[\s.,;!?)'\]]+$/, "");
      try {
        return (await api("GET", `/folders?path=${encodeURIComponent(path)}`)).path;
      } catch {
        path = path.slice(0, Math.max(path.lastIndexOf(" "), 0));
      }
    }
  }
  return null;
}

function drawOffer() {
  const room = S.room;
  const message = !room.folder && !declined.has(room.id)
    && S.messages.findLast((m) => m.author === "you" && m.text.match(PATHS));
  const key = message && `${room.id}:${message.id}`;
  if (key && !named.has(key)) {
    named.set(key, null);
    folderIn(message.text).then((folder) => {
      named.set(key, folder);
      if (folder && S.room?.id === room.id) drawOffer();
    });
  }
  const folder = key && named.get(key);
  parts.offer.hidden = !folder;
  if (!folder) return;
  parts.offer.replaceChildren(
    icon("folder", 16),
    h("span", { class: "grow" }, "Use ", h("b", {}, folder), " as this chat's project folder?"),
    h("button", { class: "btn", type: "button", onclick: () => put(base(), { folder }) }, "Use folder"),
    iconButton("close", "Not now", () => { declined.add(room.id); drawOffer(); }));
}

/* Notices that would only repeat what is already on screen. */
function quiet(message, index) {
  if (message.author !== "system") return false;
  // The card itself shows how an approval was answered.
  if (/^The human (approved|denied) the request in #\d+\.$/.test(message.text)) return true;
  if (message.text === "Everyone has passed. Your turn.") return index !== S.messages.length - 1;
  const before = S.messages[index - 1];
  return before?.author === "system" && before.text === message.text && !message.attachments?.length;
}

function drawMessages() {
  const { stream } = parts;
  const items = [];
  for (let i = 0; i < S.messages.length; i++) {
    const message = S.messages[i];
    if (quiet(message, i)) continue;
    const apart = (m) => m && (m.private_to || m.round);
    if (!apart(message)) {
      items.push(cached(message));
      continue;
    }
    // Side-by-side answers sit next to each other.
    const group = [];
    while (apart(S.messages[i]) && S.messages[i].round === message.round) group.push(S.messages[i++]);
    i--;
    items.push(h("div", { class: "compare" }, group.map((m) =>
      h("article", { "data-id": m.id },
        h("header", {}, avatar(m.author, true), author(m.author)),
        h("div", { class: "msg-text" }, markdown(m.text)),
        m.attachments?.map(attachment)))));
  }
  items.push(...writingNodes());
  if (!items.length) items.push(h("p", { class: "empty" }, "Tell the team what you want done. Your first message starts the chat."));
  items.forEach((item, index) => {
    if (stream.children[index] !== item) stream.insertBefore(item, stream.children[index] ?? null);
  });
  const ids = S.messages.map((m) => m.id);
  if (seen) {
    for (const item of items) {
      const id = Number(item.dataset?.id);
      if (id && !seen.has(id)) play(item, [{ opacity: 0, filter: "blur(6px)", transform: "translateY(8px)" }, { opacity: 1, filter: "blur(0)", transform: "none" }], 420);
    }
  }
  seen = new Set(ids);
  while (stream.children.length > items.length) stream.lastChild.remove();
  stickToBottom();
}

/* A reply as it arrives from a model Nexus runs. */
function writingNodes() {
  for (const id of writing.keys()) {
    if (!S.writing.has(id)) writing.delete(id);
  }
  return [...S.writing].map(([id, text]) => {
    let entry = writing.get(id);
    if (!entry) {
      const body = h("div", { class: "msg-text" });
      entry = {
        text: "",
        body,
        el: h("div", { class: "msg writing" }, avatar(id),
          h("div", { class: "msg-body" },
            h("div", { class: "msg-head" }, h("b", {}, author(id)), h("span", { class: "hint" }, "writing")),
            body)),
      };
      writing.set(id, entry);
    }
    if (entry.text !== text) {
      entry.text = text;
      entry.body.replaceChildren(markdown(text, S.data.agents.map((a) => a.name)));
    }
    return entry.el;
  });
}

/** Redraws only what is being written, which changes many times a second. */
export function drawWriting() {
  if (!parts?.root.isConnected || !S.room) return;
  const { stream } = parts;
  const nodes = writingNodes();
  for (const old of stream.querySelectorAll(":scope > .writing")) {
    if (!nodes.includes(old)) old.remove();
  }
  for (const node of nodes) {
    if (!node.isConnected) {
      stream.querySelector(":scope > .empty")?.remove();
      stream.append(node);
    }
  }
  stickToBottom();
}

async function rename() {
  const room = S.room.id;
  const title = await ask("Rename chat", "Name", S.room.title);
  if (title) await put(`/rooms/${room}`, { title });
}

function drawHeader() {
  parts.header.replaceChildren(
    h("h1", {}, h("button", { class: "title", title: "Rename this chat", onclick: rename }, S.room.title)),
    h("span", { class: "spacer" }),
    h("div", { class: "seg", role: "group", "aria-label": "Conversation style" },
      MODES.map(([mode, label]) => h("button", { "aria-pressed": String(S.room.mode === mode), onclick: () => post(`${base()}/control`, { action: "mode", mode }) }, label))),
    h("a", { class: "icon-btn", href: `/api${base()}/export/md`, download: "", title: "Export as Markdown", "aria-label": "Export as Markdown" }, icon("download")),
    iconButton("globe", "Web browser", toggleBrowser, { class: S.browser ? "icon-btn on" : S.page ? "icon-btn has-page" : "icon-btn" }),
    iconButton("panel", "Show or hide the side panel", () => {
      S.panel = S.panel && !S.browser ? null : "tasks";
      S.browser = false;
      app.render();
    }, { class: S.panel && !S.browser ? "icon-btn on" : "icon-btn" }));
}

function idleText() {
  const { turn, mode } = S.room;
  if (turn.floor) return null;
  if (turn.thinking) return "Everyone is thinking at once";
  if (turn.waiting) return "Waiting for your approval";
  if (turn.stopped) return "Stopped";
  if (turn.asleep) return "Asleep. Send a message to wake it.";
  if (turn.paused) return "Paused";
  if (mode === "structured") return "Pick who speaks next";
  if (mode === "side") return turn.side_owed.length ? "Waiting for answers" : "Your turn";
  return turn.queue.length ? `Waiting for ${agent(turn.queue[0]).name}` : "Your turn";
}

function drawTurns() {
  const { turn, mode, members } = S.room;
  const control = (action) => () => post(`${base()}/control`, action);
  const people = members.map((id) => {
    const a = agent(id);
    const p = presence(id);
    const active = turn.floor === id || turn.side_owed.includes(id);
    const hint = !p.present ? `${a.name} is not connected. Click for setup.`
      : mode === "structured" ? `Give ${a.name} the next turn` : `Mention ${a.name}`;
    const click = !p.present ? () => connectAgent(id)
      : mode === "structured" ? control({ action: "give", agent: id })
      : () => { parts.input.value = `@${a.name} ${parts.input.value}`; keepText(parts.input.value); parts.input.focus(); };
    const quiet = turn.waiting ? "waiting for you" : !p.present ? "not connected" : "";
    return h("button", { class: active ? "turn active" : "turn", style: `--c:${a.color}`, title: hint, "aria-label": hint, "data-agent": id, onclick: click },
      avatar(id, false, !p.present || a.role === "lurker"),
      !active || turn.side_owed.includes(id) ? null
        : quiet ? h("span", { class: "turn-status" }, h("b", {}, a.name), ` is ${quiet}`)
        : liveWork(turnViews, { id, name: a.name, color: a.color, since: turn.floor_since, step: p.steps?.at(-1), status: p.status }));
  });
  const idle = idleText();
  const resting = turn.paused || turn.stopped || turn.asleep;
  const together = mode === "side" || members.length < 2 ? null
    : h("button", {
        class: "chip together",
        "aria-pressed": String(S.room.together),
        title: "Each new message of yours is answered by everyone at once, before they take turns",
        onclick: () => put(base(), { together: !S.room.together }),
      }, "Think together");
  parts.turns.replaceChildren(...people,
    ...[idle ? h("span", { class: "hint" }, idle) : null,
      h("span", { class: "spacer" }),
      together,
      iconButton(resting ? "play" : "pause", resting ? "Resume" : "Pause", control({ action: resting ? "resume" : "pause" })),
      iconButton("skip", turn.thinking ? "Show the takes that are in" : "Skip this turn", control({ action: "skip" })),
      iconButton("stop", "Stop all AIs (Ctrl .)", control({ action: "stop" }))].filter(Boolean));

  const before = held.get(S.room.id);
  held.set(S.room.id, turn.floor);
  if (turn.floor && before && before !== turn.floor) {
    const face = (id) => parts.turns.querySelector(`[data-agent="${id}"] .avatar`);
    handOff(face(before), face(turn.floor), agent(turn.floor).color);
  }

  const missing = members.filter((id) => !presence(id).present);
  parts.banner.replaceChildren();
  const awaited = turn.floor || turn.queue[0];
  const ready = members.filter((id) => presence(id).present && agent(id).role !== "lurker");
  if (missing.length === members.length && members.length) {
    parts.banner.append(h("div", { class: "banner" },
      h("span", {}, "No AI in this chat is connected yet."),
      missing.map((id) => h("button", { class: "btn", onclick: () => connectAgent(id) }, `Connect ${agent(id).name}`))));
  } else if (awaited && missing.includes(awaited) && ready.length && !turn.stopped && !turn.paused) {
    // The AI whose turn it is never joined, so everyone else would wait on it for good.
    const name = agent(awaited).name;
    parts.banner.append(h("div", { class: "banner" },
      h("span", {}, `${name} has not joined this chat.`),
      h("button", { class: "btn", onclick: () => connectAgent(awaited) }, `Connect ${name}`),
      h("button", { class: "btn", onclick: control({ action: "give", agent: ready[0] }) }, `Let ${agent(ready[0]).name} go first`)));
  }
}

function drawPending() {
  const d = draft();
  const quoted = d.reply && S.messages.find((m) => m.id === d.reply);
  const chips = [
    quoted ? h("span", { class: "chip reply" }, icon("reply", 11), h("span", {}, `${author(quoted.author)}: ${quoted.text.slice(0, 60)}`),
      h("button", { "aria-label": "Cancel reply", onclick: () => { d.reply = null; drawPending(); } }, icon("close", 11))) : null,
    ...d.files.map((file) => h("span", { class: "chip" }, icon("file", 11), file.name,
      h("button", { "aria-label": `Remove ${file.name}`, onclick: () => { d.files = d.files.filter((f) => f !== file); drawPending(); } }, icon("close", 11)))),
  ].filter(Boolean);
  parts.pending.replaceChildren(...chips);
}

async function upload(list) {
  const d = draft();
  const room = S.room.id;
  for (const file of list) {
    const name = file.name || "pasted.png";
    const meta = await attempt(() => api("POST", `/rooms/${room}/files?name=${encodeURIComponent(name)}`, new Blob([file])));
    if (meta) d.files.push(meta);
  }
  if (S.room.id === room) drawPending();
}

async function send() {
  const d = draft();
  const text = parts.input.value.trim();
  if (!text && !d.files.length) return;
  const payload = { text, reply_to: d.reply, attachments: d.files.map((f) => f.id) };
  const keep = { ...d };
  drafts.set(S.room.id, { text: "", files: [], reply: null });
  keepText("");
  parts.input.value = "";
  parts.input.style.height = "";
  parts.follow = true;
  drawPending();
  if (!(await post(`${base()}/messages`, payload))) {
    drafts.set(S.room.id, keep);
    keepText(keep.text);
    parts.input.value = keep.text;
    drawPending();
  }
}

export function updateChat() {
  if (!parts?.root.isConnected || !S.room) return;
  drawHeader();
  drawMessages();
  drawTurns();
  drawOffer();
}

/* Ctrl with a letter puts Markdown round the selection, or takes it off. */
const MARKS = { b: "**", i: "*", e: "`" };

function wrap(input, mark) {
  const { selectionStart: from, selectionEnd: to, value } = input;
  const marked = value.slice(from - mark.length, from) === mark && value.slice(to, to + mark.length) === mark;
  if (marked) input.setRangeText(value.slice(from, to), from - mark.length, to + mark.length, "select");
  else {
    input.setRangeText(mark + value.slice(from, to) + mark, from, to, "preserve");
    input.setSelectionRange(from + mark.length, to + mark.length);
  }
  input.dispatchEvent(new Event("input"));
}

export function mountChat() {
  rendered.clear();
  writing.clear();
  seen = null;
  const picker = h("input", { type: "file", multiple: true, style: "display:none", onchange: (e) => { upload([...e.target.files]); e.target.value = ""; } });
  const input = h("textarea", {
    rows: 1,
    value: draft().text,
    placeholder: "Message the room. @name picks who answers.",
    "aria-label": "Message the room",
    onkeydown: (event) => {
      const mark = (event.ctrlKey || event.metaKey) && MARKS[event.key.toLowerCase()];
      if (mark) { event.preventDefault(); wrap(input, mark); return; }
      if (event.key === "Enter" && !event.shiftKey && !event.isComposing) { event.preventDefault(); send(); }
    },
    oninput: () => { keepText(input.value); input.style.height = "auto"; input.style.height = `${input.scrollHeight}px`; },
    onpaste: (event) => { if (event.clipboardData.files.length) { event.preventDefault(); upload([...event.clipboardData.files]); } },
  });
  const stream = h("div", { class: "stream" });
  // New messages scroll into view only while the reader is at the bottom.
  const follow = () => { parts.follow = timeline.scrollHeight - timeline.scrollTop - timeline.clientHeight < 80; };
  const timeline = h("div", {
    class: "timeline",
    // Opening a record means reading it, so the view stays where it is.
    onclick: (event) => {
      if (!event.target.closest(".worked")) return;
      parts.follow = false;
      setTimeout(follow, 450);
    },
    onscroll: () => follow(),
  }, stream);
  const header = h("div", { class: "chat-head" });
  const turns = h("div", { class: "turns" });
  const banner = h("div", {});
  const offer = h("div", { class: "folder-offer", hidden: true });
  const pending = h("div", { class: "pending" });
  const root = h("section", {
    class: "chat",
    ondragover: (e) => { e.preventDefault(); root.classList.add("drop-target"); },
    ondragleave: (e) => { if (!root.contains(e.relatedTarget)) root.classList.remove("drop-target"); },
    ondrop: (e) => { e.preventDefault(); root.classList.remove("drop-target"); upload([...e.dataTransfer.files]); },
  },
    header,
    timeline,
    h("div", { class: "dock" }, h("div", { class: "dock-inner" },
      banner,
      offer,
      turns,
      pending,
      h("div", { class: "composer" },
        iconButton("clip", "Attach a file or image", () => picker.click()),
        picker,
        input,
        iconButton("send", "Send", send, { class: "icon-btn send" })))));
  parts = { root, header, timeline, stream, turns, banner, offer, pending, input, follow: true };
  refersTo((id) => S.messages.some((m) => m.id === id));
  // Stay at the newest message when images load or the composer grows.
  const resized = new ResizeObserver(stickToBottom);
  resized.observe(timeline);
  resized.observe(stream);
  queueMicrotask(() => { updateChat(); drawPending(); input.focus(); });
  return root;
}
