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

/* Looking at a file without leaving Nexus. */

import { api, attempt } from "../store.js";
import { h, icon, size } from "../dom.js";
import { markdown } from "../markdown.js";
import { readModel } from "../models3d.js";
import { dialog } from "./overlays.js";
import { viewer3d } from "./viewer3d.js";

const KINDS = {
  image: "png jpg jpeg gif webp svg bmp avif ico",
  video: "mp4 webm mov m4v ogv mkv",
  audio: "mp3 wav ogg opus m4a aac flac",
  model: "glb gltf stl obj ply",
  pdf: "pdf",
  zip: "zip",
  table: "csv tsv",
  page: "html htm",
  markdown: "md markdown",
};
/* The most text shown, and the largest file read into memory to show it. */
const SHOWN = 200_000;
const READ = 8 * 1024 * 1024;
const ROWS = 500;
const MODEL = 150 * 1024 * 1024;

export function kindOf(name) {
  const ext = name.split(".").pop().toLowerCase();
  return Object.keys(KINDS).find((kind) => KINDS[kind].split(" ").includes(ext)) ?? "text";
}

/** A file shared in a chat. */
export function viewFile(roomId, file) {
  const url = (id) => `/api/rooms/${roomId}/files/${id}`;
  show({
    name: file.name,
    bytes: file.size,
    url: url(file.id),
    // Models can point at files shared beside them.
    beside: async (name) => {
      const wanted = name.split(/[\\/]/).pop().toLowerCase();
      const found = (await api("GET", `/rooms/${roomId}`)).room.files.findLast((f) => f.name.toLowerCase() === wanted);
      if (!found) throw new Error(`${name} has not been shared`);
      return url(found.id);
    },
  });
}

export const projectUrl = (roomId, path) => `/api/rooms/${roomId}/project/file?path=${encodeURIComponent(path)}`;

/** A file in the chat's project folder. */
export function viewProjectFile(roomId, path, bytes) {
  const folder = path.includes("/") ? path.slice(0, path.lastIndexOf("/") + 1) : "";
  show({
    name: path.split("/").pop(),
    bytes,
    url: projectUrl(roomId, path),
    beside: async (name) => projectUrl(roomId, folder + name.replaceAll("\\", "/")),
  });
}

async function fetched(url, how = "arrayBuffer") {
  const response = await fetch(url);
  if (!response.ok) throw new Error("The file could not be read.");
  return response[how]();
}

const note = (words) => h("p", { class: "hint" }, words);
const UNREADABLE = "This file can't be previewed here. Save a copy to open it.";

function show(file) {
  const kind = kindOf(file.name);
  const body = h("div", { class: `preview preview-${kind}` });
  const about = h("span", { class: "hint" }, size(file.bytes));
  let cleanup = null;
  const box = dialog(file.name, body, {
    onClose: () => cleanup?.(),
    footer: [about, h("a", { class: "btn", href: file.url, download: file.name }, icon("download", 14), "Save a copy")],
  });
  if (kind !== "text" || file.bytes > 20_000) box.classList.add("wide");

  const fail = (words) => body.replaceChildren(note(words));
  const media = (tag, props) => h(tag, { src: file.url, onerror: () => fail("This format can't be played here. Save a copy to open it."), ...props });

  if (kind === "image") body.append(h("img", { src: file.url, alt: file.name }));
  else if (kind === "video") body.append(media("video", { controls: true, autoplay: true, playsinline: true }));
  else if (kind === "audio") body.append(media("audio", { controls: true, autoplay: true }));
  else if (kind === "page") page(file, body);
  else if (kind === "pdf") {
    if (navigator.pdfViewerEnabled === false) fail(UNREADABLE);
    else body.append(h("iframe", { src: file.url, title: file.name }));
  } else if (file.bytes > (kind === "model" ? MODEL : READ)) {
    fail("This file is too large to preview. Save a copy to open it.");
  } else {
    body.append(note("Opening..."));
    const draw = { model, zip, table, markdown: prose, text: plain }[kind];
    draw(file, body, (end) => { cleanup = end; }).catch((error) => fail(error.message));
  }
}

/* A page runs in a sealed frame: it cannot reach the network or Nexus. */
function page(file, body) {
  const run = () => h("iframe", { src: `${file.url}${file.url.includes("?") ? "&" : "?"}run=true`, title: file.name, sandbox: "allow-scripts" });
  const views = { Page: () => body.replaceChildren(tabs, run()), Source: async () => {
    const source = h("pre", { class: "code" }, (await words(file)).slice(0, SHOWN));
    body.replaceChildren(tabs, source);
  } };
  const tabs = h("div", { class: "seg" }, Object.keys(views).map((name, i) => h("button", {
    type: "button", "aria-pressed": String(!i),
    onclick: (e) => {
      for (const other of tabs.children) other.setAttribute("aria-pressed", String(other === e.currentTarget));
      attempt(views[name]);
    },
  }, name)));
  views.Page();
}

async function model(file, body, onEnd) {
  const load = async (name) => fetched(await file.beside(name));
  const read = await readModel(file.name, await fetched(file.url), load);
  if (!body.isConnected) return;
  const view = viewer3d(read);
  onEnd(view.close);
  body.replaceChildren(view.element);
}

async function words(file) {
  const text = await fetched(file.url, "text");
  if (text.slice(0, 4000).includes("\u0000")) throw new Error(UNREADABLE);
  return text;
}

async function plain(file, body) {
  let text = await words(file);
  if (file.name.endsWith(".json") && text.length < SHOWN) {
    try {
      text = JSON.stringify(JSON.parse(text), null, 2);
    } catch {
      // Shown as written.
    }
  }
  body.replaceChildren(h("pre", { class: "code" }, text.slice(0, SHOWN)),
    text.length > SHOWN ? note("Only the start of this file is shown.") : "");
}

async function prose(file, body) {
  body.replaceChildren(h("div", { class: "doc" }, markdown((await words(file)).slice(0, SHOWN))));
}

/** Comma or tab separated rows, with quoted cells. */
export function rows(text, comma) {
  const out = [];
  let row = [], cell = "", quoted = false;
  for (let i = 0; i < text.length && out.length < ROWS; i += 1) {
    const c = text[i];
    if (quoted) {
      if (c !== '"') cell += c;
      else if (text[i + 1] === '"') { cell += c; i += 1; }
      else quoted = false;
    } else if (c === '"') quoted = true;
    else if (c === comma) { row.push(cell); cell = ""; }
    else if (c === "\n") { row.push(cell); out.push(row); row = []; cell = ""; }
    else if (c !== "\r") cell += c;
  }
  if ((cell || row.length) && out.length < ROWS) out.push([...row, cell]);
  return out;
}

async function table(file, body) {
  const all = rows(await words(file), file.name.toLowerCase().endsWith(".tsv") ? "\t" : ",");
  const [head = [], ...rest] = all;
  body.replaceChildren(h("div", { class: "sheet" }, h("table", {},
    h("thead", {}, h("tr", {}, head.map((c) => h("th", {}, c)))),
    h("tbody", {}, rest.map((row) => h("tr", {}, row.map((c) => h("td", {}, c))))))),
    all.length >= ROWS ? note(`Only the first ${ROWS} rows are shown.`) : "");
}

/* A zip ends with a list of what is in it; only that is read. */
async function zip(file, body) {
  const data = new DataView(await fetched(file.url));
  let end = data.byteLength - 22;
  while (end >= 0 && data.getUint32(end, true) !== 0x06054b50) end -= 1;
  if (end < 0) throw new Error(UNREADABLE);
  let at = data.getUint32(end + 16, true);
  const names = new TextDecoder();
  const list = [];
  for (let i = 0; i < data.getUint16(end + 10, true) && at + 46 <= data.byteLength; i += 1) {
    const length = data.getUint16(at + 28, true);
    const name = names.decode(new Uint8Array(data.buffer, at + 46, length));
    if (!name.endsWith("/")) list.push([name, data.getUint32(at + 24, true)]);
    at += 46 + length + data.getUint16(at + 30, true) + data.getUint16(at + 32, true);
  }
  body.replaceChildren(h("div", { class: "card" }, list.slice(0, ROWS).map(([name, bytes]) =>
    h("div", { class: "card-row" }, icon("file"), h("span", { class: "grow file-name" }, name), h("span", { class: "hint" }, size(bytes))))),
    note(list.length > ROWS ? `The first ${ROWS} of ${list.length} files are shown.` : `${list.length} files`));
}
